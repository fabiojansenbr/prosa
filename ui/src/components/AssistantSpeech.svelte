<script lang="ts">
  import { onMount } from 'svelte'
  import type { Speech } from '../lib/assistente.svelte'
  import { LANGS } from '../lib/langs'
  import { bytes, fits, percent } from '../lib/local'
  import { motor } from '../lib/motor.svelte'
  import { t } from '../lib/texto'

  let { speech = $bindable() }: { speech: Speech } = $props()
  const models = $derived(motor.status?.models ?? [])
  const current = $derived(models.find(m=>speech.model ? m.id===speech.model : m.chosen))
  const cards = $derived(motor.status?.devices.filter(d=>d.id!=='cpu') ?? [])
  const precise = $derived(models.find(m=>m.id==='large-v3-turbo-q8_0'))
  const small = $derived(models.find(m=>m.id==='small-q8_0'))
  const suggested = $derived(cards.length && speech.device!=='cpu' && !motor.status?.fell_back ? precise : small)
  const missing = $derived(speech.model && motor.status && !current?.installed)
  const progress = $derived(motor.progress)
  let advanced = $state(false)
  const gpu = $derived(cards.find(d=>d.id===speech.device) ?? (speech.device==='auto' ? cards[0] : undefined))
  const recommend = $derived(suggested && suggested.id!==current?.id &&
    (current?.id==='base-q8_0' || missing || !current || (suggested===precise && current.id.startsWith('small'))))
  onMount(()=>{void motor.refresh()})
</script>

<div class="pilha">
  <div class="linha">
    <span class="cresce">{current?.name || t('Padrão')} · {motor.status?.fell_back ? t('Processador') : gpu?.name || (speech.device==='auto' ? t('Automático') : speech.device==='cpu' ? t('Processador') : t('Dispositivo indisponível'))}</span>
    {#if recommend && suggested && !progress}
      {#if suggested.installed}
        <button class="botao" onclick={()=>{if(suggested) speech.model=suggested.id}}>{t('Usar {nome}',{nome:suggested.name})}</button>
      {:else if fits(motor.status?.free ?? null,suggested.size,suggested.partial)}
        <button class="botao" disabled={motor.busy} onclick={()=>{const model=suggested; if(model) void motor.download(model,async()=>{speech.model=model.id})}}>
          {t('Melhorar precisão')} · {bytes(suggested.size)}
        </button>
      {:else}
        <small>{t('Espaço insuficiente para baixar o modelo.')}</small>
      {/if}
    {/if}
  </div>
  {#if missing}<small class="erro">{t('Modelo indisponível')}</small>{/if}
  {#if motor.status?.fell_back}<small class="erro">{t('O Whisper voltou ao processador. Confira a placa em Modelos.')}</small>{/if}
  {#if progress}
    <div class="linha">
      <progress class="cresce" max="100" value={percent(progress)} aria-label={t('Modelos')}></progress>
      <span>{percent(progress)}%</span>
      <button class="texto" disabled={motor.cancelling} onclick={()=>motor.cancel()}>{t('Cancelar')}</button>
    </div>
  {/if}
  {#if motor.failure || motor.unavailable}<small class="erro">{motor.failure || motor.unavailable}</small>{/if}
  <details bind:open={advanced}>
  <summary>{t('Opções avançadas')}{speech.language ? ' · ' + speech.language : ''}</summary>
  <div class="pilha">
  <div class="linha">
    <label class="cresce">{t('Idioma falado')}
      <select bind:value={speech.language}>
        <option value="">{t('Automático')}</option>
        {#each LANGS as lang}<option value={lang.code}>{lang.name}</option>{/each}
      </select>
    </label>
    <label class="cresce">{t('Whisper do Assistente')}
      <select bind:value={speech.model} disabled={!!progress}>
        <option value="">{t('Padrão')} · {models.find(m=>m.chosen)?.name || t('Modelos')}</option>
        {#if missing}<option value={speech.model} disabled>{t('Modelo indisponível')}</option>{/if}
        {#each models.filter(m=>m.installed) as model}
          <option value={model.id}>{model.name}</option>
        {/each}
      </select>
    </label>
  </div>
  <label>{t('Onde rodar')}
    <select bind:value={speech.device}>
      <option value="auto">{t('Automático')} · {cards[0]?.name || t('Processador')}</option>
      {#if !['auto','cpu'].includes(speech.device) && !cards.some(d=>d.id===speech.device)}
        <option value={speech.device} disabled>{speech.device} · {t('Dispositivo indisponível')}</option>
      {/if}
      {#each cards as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
      <option value="cpu">{t('Só o processador')}</option>
    </select>
  </label>
  <label>{t('Nomes e termos esperados')}
    <input bind:value={speech.terms} maxlength="600" placeholder={t('Separe por vírgulas, como Prosa, WebRTC, TLS')} />
  </label>
  <small>{t('Escolha o idioma do áudio original. As dicas orientam o Whisper local sem alterar o ditado.')}</small>
  </div>
  </details>
</div>

<style>
  summary { cursor:pointer; color:var(--tinta-3); font-size:.92rem; }
  details[open] summary { margin-bottom:.8rem; }
  label { display:grid; gap:.35rem; min-width:0; }
  select,input { width:100%; min-width:0; }
  .linha label { flex-basis:13rem; }
  small:not(.erro) { color:var(--tinta-3); }
</style>
