<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { Assistant, type Device } from '../lib/assistente.svelte'
  import { inTauri, type Config } from '../lib/api'
  import { clock } from '../lib/format'
  import { t } from '../lib/texto'

  let { config: _config }: { config: Config } = $props()
  const session = new Assistant()
  const s = $derived(session.status)
  let devices = $state<Device[]>([])
  let output = $state('')
  let loaded = $state(false)
  async function refresh() {
    try {
      devices = await invoke<Device[]>('assistant_outputs')
      if (!devices.some(d => d.id === output)) output = devices[0]?.id ?? ''
      loaded = true
    } catch (e) { session.failure = String(e) }
  }
  onMount(() => {
    if (inTauri) void refresh()
    return session.watch()
  })
</script>

<div class="pilha">
  <div class="linha"><h1 class="cresce">{t('Assistente')}</h1><strong>{session.label}</strong></div>
  {#if session.failure}<p class="erro" role="alert">{session.failure}</p>{/if}
  {#if s?.phase === 'idle'}
    <p>{t('Acompanhe um vídeo ou uma reunião pelo áudio do computador.')}</p>
    <div class="linha">
      <label for="output">{t('Saída de áudio')}</label>
      <select id="output" bind:value={output} disabled={!devices.length} class="cresce">
        {#each devices as d}<option value={d.id}>{d.name}</option>{/each}
      </select>
      <button class="texto" onclick={refresh}>{t('Atualizar')}</button>
    </div>
    {#if loaded && !devices.length}<p role="alert">{t('Nenhuma saída compatível encontrada.')}</p>{/if}
    <p class="fraco">{t('Outros aplicativos e notificações também podem ser ouvidos. Avise os participantes e obtenha autorização antes de iniciar.')}</p>
    <div><button class="botao cheio" disabled={!output} onclick={() => session.act({ start: { output } })}>{t('Iniciar escuta')}</button></div>
  {:else if s}
    <div class="linha">
      <strong class="numeros">{clock(s.elapsed)}</strong>
      <meter min="0" max="1" value={Math.min(1, s.level * 6)} aria-label={t('Saída de áudio')}></meter>
      {#if session.active}
        <button class="botao" onclick={() => session.act(session.paused ? 'resume' : 'pause')}>{session.paused ? t('Retomar') : t('Pausar')}</button>
      {/if}
      {#if s.phase === 'review'}
        <button class="botao" onclick={() => session.act('discard')}>{t('Descartar')}</button>
      {:else}
        <button class="botao perigo" disabled={s.phase === 'stopping' || s.phase === 'pausing'} onclick={() => session.act('stop')}>{t('Encerrar')}</button>
      {/if}
    </div>
    {#if s.error}<p class="erro" role="alert">{s.error}</p>{/if}
    {#if s.gap}<p class="erro">{t('Houve uma perda de áudio durante a sessão.')}</p>{/if}
  {/if}
</div>
