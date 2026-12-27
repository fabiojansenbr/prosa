<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { Assistant, type Device } from '../lib/assistente.svelte'
  import { markdown, origin } from '../lib/assistant'
  import { isLoopback } from '../lib/address'
  import { app } from '../lib/app.svelte'
  import { inTauri, saveFile, type Config } from '../lib/api'
  import { clock } from '../lib/format'
  import { t } from '../lib/texto'

  let { config }: { config: Config } = $props()
  const session = new Assistant()
  const s = $derived(session.status)
  let devices = $state<Device[]>([])
  let output = $state('')
  let meeting = $state(false)
  let note = $state('')
  let include = $state(false)
  let confirmDiscard = $state(false)
  const ai = $derived(config.llm.kind === 'ollama' && (!config.llm.base_url.trim() || isLoopback(config.llm.base_url)) && !config.llm.model.toLowerCase().includes('cloud'))
  const data = $derived(session.content)
  const lines = $derived([...data.lines].reverse())
  async function download() {
    try {
      await saveFile('prosa.md', new Blob([markdown(data, include)], { type: 'text/markdown' }))
    } catch (e) { app.fail(e) }
  }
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
    return session.watch(true)
  })
</script>

<div class="pilha">
  <div class="linha"><h1 class="cresce">{t('Assistente')}</h1><strong>{session.label}</strong></div>
  {#if session.failure}<p class="erro" role="alert">{session.failure}</p>{/if}
  {#if s?.phase === 'idle'}
    <p>{t('Acompanhe um vídeo ou uma reunião pelo áudio do computador.')}</p>
    <div class="linha">
      <button class="botao" aria-pressed={!meeting} onclick={() => meeting = false}>{t('Vídeo ou aula')}</button>
      <button class="botao" aria-pressed={meeting} onclick={() => meeting = true}>{t('Reunião')}</button>
    </div>
    <div class="linha">
      <label for="output">{t('Saída de áudio')}</label>
      <select id="output" bind:value={output} disabled={!devices.length} class="cresce">
        {#each devices as d}<option value={d.id}>{d.name}</option>{/each}
      </select>
      <button class="texto" onclick={refresh}>{t('Atualizar')}</button>
    </div>
    {#if loaded && !devices.length}<p role="alert">{t('Nenhuma saída compatível encontrada.')}</p>{/if}
    <p class="fraco">{t('Outros aplicativos e notificações também podem ser ouvidos. Avise os participantes e obtenha autorização antes de iniciar.')}</p>
    {#if config.stt.kind !== 'local'}
      <button class="texto" onclick={() => app.page = 'modelos'}>{t('Selecione o Whisper local em Modelos para começar.')}</button>
    {/if}
    <p class="miudo">{ai ? t('Whisper e Ollama locais. Notas e resumo automáticos.') : t('Transcrição local e notas manuais. Para gerar resumos e respostas, configure o Ollama local.')}</p>
    <div><button class="botao cheio" disabled={!output || config.stt.kind !== 'local'} onclick={() => session.act({ start: { output, meeting } })}>{t('Iniciar escuta')}</button></div>
  {:else if s}
    <div class="linha">
      <strong class="numeros">{clock(s.elapsed)}</strong>
      <meter min="0" max="1" value={Math.min(1, s.level * 6)} aria-label={t('Saída de áudio')}></meter>
      {#if session.active}
        <button class="botao" onclick={() => session.act(session.paused ? 'resume' : 'pause')}>{session.paused ? t('Retomar') : t('Pausar')}</button>
      {/if}
      {#if s.phase === 'review'}
        <button class="botao perigo" onclick={() => confirmDiscard = true}>{t('Descartar')}</button>
      {:else}
        <button class="botao perigo" disabled={s.phase === 'stopping' || s.phase === 'pausing'} onclick={() => session.act('stop')}>{t('Encerrar')}</button>
      {/if}
    </div>
    {#if confirmDiscard}
      <div class="linha">
        <p>{t('Descartar a sessão e todas as notas não exportadas?')}</p>
        <button class="botao perigo" onclick={() => { confirmDiscard = false; note = ''; void session.act('discard') }}>{t('Descartar')}</button>
        <button class="botao" onclick={() => confirmDiscard = false}>{t('Cancelar')}</button>
      </div>
    {/if}
    {#if s.error}<p class="erro" role="alert">{s.error}</p>{/if}
    {#if s.gap}<p class="erro">{t('Houve uma perda de áudio durante a sessão.')}</p>{/if}
    {#if data.warning}
      <p class="erro">{data.warning}</p>
      {#if s.phase === 'review'}<button class="texto" onclick={() => session.act('summarize')}>{t('Tentar de novo')}</button>{/if}
    {/if}
    {#if s.phase === 'review'}
      <div class="linha">
        <label class="linha"><input type="checkbox" bind:checked={include} />{t('Incluir transcrição')}</label>
        <button class="botao cheio" onclick={download}>{t('Exportar Markdown')}</button>
      </div>
      <p class="fraco miudo">{t('A sessão fica na memória até você descartá-la ou sair do Prosa.')}</p>
    {/if}
    {#if data.writing}<p aria-live="polite">{t('Atualizando resumo…')}</p>{/if}
    {#if data.summary}<article><h2>{t('Resumo')}</h2><p>{data.summary}</p></article>{/if}
    <form class="linha" onsubmit={(event) => { event.preventDefault(); void session.act({mark: {text: note}}); note = '' }}>
      <input class="cresce" maxlength="2000" aria-label={t('Nota')} placeholder={t('Anote algo ou marque o momento atual')} bind:value={note} />
      <button class="botao">{note.trim() ? t('Anotar') : t('Marcar trecho')}</button>
    </form>
    {#if data.notes.length}
      <article><h2>{t('Notas')}</h2>
        <div class="lista">
          {#each [...data.notes].reverse() as item}
            <p><small>{clock(item.at)} · {origin(item)}</small> {item.text}</p>
          {/each}
        </div>
      </article>
    {/if}
    <article>
      <h2>{t('Transcrição')}</h2>
      {#if s.partial}<p class="fraco escrita">{s.partial}</p>{/if}
      <div class="lista">
        {#each lines as line}
          <p><small>{clock(line.at)} · {origin(line)}</small> {line.text}</p>
        {:else}
          <p class="fraco">{t('Ainda não há falas confirmadas.')}</p>
        {/each}
      </div>
    </article>
  {/if}
</div>

<style>
  [aria-pressed="true"] { border-color: var(--acafrao-texto); background: var(--marca); color: var(--sobre-marca); }
  article { background: var(--folha); border: 1px solid var(--pauta); border-radius: 8px; padding: 1rem; }
  article p { white-space: pre-wrap; overflow-wrap: anywhere; margin-top: .6rem; }
  small { color: var(--tinta-3); font-variant-numeric: tabular-nums; margin-right: .4rem; }
  .lista { max-height: 19rem; overflow: auto; }
</style>
