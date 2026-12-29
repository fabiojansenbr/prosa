<script lang="ts">
  import { n, t } from '../lib/texto'
  import { call, UNDER_WAY, type Entry } from '../lib/api'
  import { app, historyBin } from '../lib/app.svelte'
  import { clock, DONE, errorText, hour } from '../lib/format'
  import { langName } from '../lib/langs'
  import { plain, withoutBold } from '../lib/markdown'
  import { providerName } from '../lib/providers'
  import { cancelled } from '../lib/sobre'
  import Escolha from './Escolha.svelte'
  import Incertas from './Incertas.svelte'
  import Marcas from './Marcas.svelte'

  let { entry, open, ontoggle, onchange }: {
    entry: Entry
    open: boolean
    ontoggle: () => void
    onchange: (e: Entry) => void
  } = $props()
  const id = $props.id()

  let view = $state<'final' | 'raw' | 'marks'>('final')
  let busy = $state(false)
  let last = $state<{ token: string; learned: boolean; index: number }>()
  const waiting = $derived(entry.error === UNDER_WAY)
  const failed = $derived(entry.status === 'failed' && !waiting)
  const dropped = $derived(failed && cancelled(entry.error))
  const ask = $derived(entry.mode === 'ask')
  const both = $derived(!!entry.raw && !!entry.text && entry.raw !== entry.text)
  const text = $derived(ask ? withoutBold(entry.text) : entry.text)
  const shown = $derived(view === 'raw' && both ? entry.raw : text || entry.raw)

  let word = $state('')
  function pickWord(node: HTMLElement) {
    word = ''
    function pick() {
      const selection = window.getSelection()
      if (!selection || !node.contains(selection.anchorNode) || !node.contains(selection.focusNode)) return
      const value = selection.toString().trim()
      if (value && value.length <= 100 && !value.includes('\n')) word = value
    }
    document.addEventListener('selectionchange', pick)
    return () => document.removeEventListener('selectionchange', pick)
  }

  async function addWord(event: SubmitEvent) {
    event.preventDefault()
    const value = word.trim()
    if (!value) return
    try {
      const added = await call('word_add', { word: value })
      app.say(added === null ? t('“{palavra}” já está no dicionário.', { palavra: value }) : t('“{palavra}” entrou no dicionário.', { palavra: value }))
      if (word.trim() === value) word = ''
    } catch (e) {
      app.fail(e)
    }
  }

  async function retry() {
    busy = true
    try {
      onchange(await call('history_retry', { id: entry.id }))
      last = undefined
    } catch (e) {
      app.fail(e)
    }
    busy = false
  }
  async function exportAudio() {
    try {
      const path = await call('history_export_audio', { id: entry.id })
      if (path) app.say(t('Áudio salvo em {caminho}.', { caminho: path }))
    } catch (e) {
      app.say(errorText(e), { bad: true })
    }
  }
</script>

<article class={{ open }} aria-busy={busy}>
  <button class="cabeca" aria-expanded={open} aria-controls={id} onclick={ontoggle}>
    <span class="hora numeros">{hour(entry.created_at)}</span>
    <span class="corpo">
      {#if !open}
        <span class={['resumo', { escrita: !!shown }]}>
          {#if shown}{ask && entry.text ? plain(shown) : shown}{:else}<span class={dropped || waiting ? 'fraco' : 'erro'}>{dropped ? t('Descartado antes de virar texto') : waiting ? t('Em andamento') : (entry.error ?? t('Não virou texto'))}</span>{/if}
        </span>
      {/if}
      <span class="origem miudo fraco">{entry.app ? t('{modo} em {app}', { modo: DONE[entry.mode], app: entry.app }) : DONE[entry.mode]}{open && entry.title ? `, ${entry.title}` : ''}{#if failed}&ensp;<span class={['selo', { ruim: !dropped }]}>{dropped ? t('Descartado') : t('Falhou')}</span>{/if}</span>
    </span>
  </button>
  {#if open}
    <div {id} class="aberto">
      {#if entry.error}<p class={failed && !dropped ? 'erro' : 'medio'}>{dropped ? t('Você cancelou. Dá para repetir enquanto o áudio existir.') : waiting ? t('Em andamento') : entry.error}</p>{/if}
      {#if both}
        <Escolha bind:value={view} label={t('Versão do texto')} options={ask ? [['final', t('Resposta')], ['raw', t('Pergunta')]] : [['final', t('Revisado')], ['raw', t('Bruto')], ['marks', t('O que mudou')]]} />
      {/if}
      {#if shown}
        {#if (entry.uncertain || last) && entry.mode === 'dictate' && !failed && !waiting && (!both || view === 'final')}
          <Incertas {entry} {onchange} {pickWord} bind:busy bind:last />
        {:else}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (rola, então precisa do teclado) -->
          <div class="escrita integra" {@attach pickWord} tabindex="0" role="region" aria-label={t('Texto completo')}>{#if view === 'marks' && both}<Marcas before={entry.raw} after={entry.text} />{:else}{shown}{/if}</div>
        {/if}
        <form class="linha" onsubmit={addWord}>
          <input class="cresce" aria-label={t('Palavra para o dicionário')} placeholder={t('Selecione no texto ou digite um nome')} maxlength="100" bind:value={word} />
          <button class="botao" disabled={!word.trim()}>{t('Adicionar ao dicionário')}</button>
        </form>
      {/if}
      {#if entry.selection}
        <details class="miudo">
          <summary>{t('Trecho que estava selecionado')}</summary>
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (rola, então precisa do teclado) -->
          <div class="escrita trecho" tabindex="0" role="region" aria-label={t('Trecho selecionado')}>{entry.selection.trim()}</div>
        </details>
      {/if}
      <p class="miudo fraco numeros">
        {t('{tempo} de fala', { tempo: clock(entry.duration_ms) })}{entry.words ? `, ${n(entry.words, '{n} palavra', '{n} palavras')}` : ''}{entry.language ? `, ${langName(entry.language, true)}` : ''}{entry.provider ? `, ${t('por {nome}', { nome: providerName(entry.provider) })}` : ''}
      </p>
      <div class="linha">
        {#if shown}<button class="botao" onclick={() => app.copy(shown)}>{view === 'raw' && both && !ask ? t('Copiar bruto') : t('Copiar')}</button>{/if}
        {#if entry.audio}
          {#if !entry.local_command}<button class="botao" disabled={busy || waiting} onclick={retry}>{busy ? t('Repetindo…') : t('Repetir')}</button>{/if}
          <button class="botao" onclick={exportAudio}>{t('Salvar áudio')}</button>
        {:else}<span class="miudo fraco">{t('Sem áudio guardado')}</span>{/if}
        <button class="texto miudo fraco" onclick={() => app.report(failed ? entry.error : undefined)}>{t('Relatar um problema')}</button>
        <button class="texto perigo" onclick={() => historyBin.drop([entry.id], t('Item apagado.'))}>{t('Apagar')}</button>
      </div>
    </div>
  {/if}
</article>

<style>
  article { --hora: 3rem; border-bottom: 1px solid var(--pauta); }
  /* 12:50 AM */
  article:lang(en) { --hora: 4.6rem; }
  .cabeca { display: grid; grid-template-columns: var(--hora) minmax(0, 1fr); gap: 0.75rem; width: 100%; padding: 0.65rem 0; border: 0; background: none; text-align: left; }
  .cabeca:hover .hora { text-decoration: underline; text-decoration-color: var(--acafrao); text-decoration-thickness: 2px; text-underline-offset: 0.3em; }
  .hora { color: var(--tinta-2); white-space: nowrap; }
  .corpo { display: grid; gap: 0.15rem; min-width: 0; }
  .resumo { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
  .origem { overflow-wrap: anywhere; }
  .open .hora { font-weight: 650; color: var(--tinta); }
  .selo { padding: 0 0.35rem; border: 1px solid var(--borda); border-radius: 3px; color: var(--tinta-2); }
  .ruim { border-color: var(--erro); color: var(--erro); }
  .aberto { display: grid; gap: 0.7rem; padding: 0 0 1rem calc(var(--hora) + 0.75rem); }
  .integra { white-space: pre-wrap; font-size: 1.08rem; line-height: 1.6; max-width: 40rem; max-height: 60vh; overflow: auto; }
  summary { width: fit-content; cursor: pointer; color: var(--tinta-2); }
  .trecho { margin-top: 0.4rem; padding-left: 0.8rem; border-left: 2px solid var(--borda); white-space: pre-wrap; max-width: 40rem; max-height: 12rem; overflow: auto; }
  @container pagina (max-width: 32rem) {
    .aberto { padding-left: 0; }
  }
</style>
