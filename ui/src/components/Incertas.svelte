<script lang="ts">
  import { tick } from 'svelte'
  import { call, type Entry, type Uncertain } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { t } from '../lib/texto'

  let { entry, onchange, busy = $bindable(), last = $bindable(), pickWord }: {
    entry: Entry
    onchange: (next: Entry) => void
    busy: boolean
    last: { token: string; learned: boolean; index: number } | undefined
    pickWord: (node: HTMLElement) => () => void
  } = $props()
  const id = $props.id()
  let terms = $state.raw<Uncertain[]>([])
  let chosen = $state.raw<Uncertain>()
  let word = $state('')
  let learn = $state(true)
  let box: HTMLDivElement
  let undo = $state<HTMLButtonElement>()
  let editor = $state<HTMLFormElement>()
  let restore = $state<number>()
  const learning = $derived(!!app.config?.learn_words && app.config.retention !== 'never')
  function after(term?: Uncertain) {
    return term ? term.start + term.word.length : 0
  }
  function escape(event: KeyboardEvent) {
    if (chosen && !busy && event.key === 'Escape' && editor?.contains(document.activeElement)) {
      event.preventDefault()
      event.stopPropagation()
      void cancel()
    }
  }
  const applicable = $derived(word.trim() !== chosen?.word && /^\p{L}[\p{L}\p{M}]{1,39}$/u.test(word.trim().normalize('NFC')))

  $effect(() => {
    const { id, text: expected } = entry
    let current = true
    terms = []
    chosen = undefined
    call('history_uncertain', { id, expected }).then(async (found) => {
      if (!current) return
      terms = found
      await tick()
      if (current && restore !== undefined) {
        box.querySelector<HTMLButtonElement>(`[data-index="${restore}"]`)?.focus()
        restore = undefined
      }
    }).catch((e) => { if (current) app.fail(e) })
    return () => { current = false }
  })

  async function choose(term: Uncertain) {
    if (busy) return
    chosen = term
    word = term.word
    await tick()
    editor?.querySelector<HTMLElement>('button, input[type=text]')?.focus()
  }
  async function cancel() {
    const index = chosen?.index
    chosen = undefined
    await tick()
    box.querySelector<HTMLButtonElement>(`[data-index="${index}"]`)?.focus()
  }
  async function correct(value: string) {
    if (!chosen || busy || !value.trim()) return
    busy = true
    try {
      const { index } = chosen
      const change = await call('history_correct', { id: entry.id, expected: entry.text, index, word: value.trim(), learn: learn && learning })
      last = { token: change.undo, learned: change.learned, index }
      if (change.learned) app.wordsRev++
      onchange(change.entry)
      chosen = undefined
      busy = false
      await tick()
      undo?.focus()
    } catch (e) {
      app.fail(e)
    } finally {
      busy = false
    }
  }
  async function revert() {
    if (!last || busy) return
    busy = true
    try {
      const corrected = await call('history_uncorrect', { id: entry.id, token: last.token })
      if (last.learned) app.wordsRev++
      restore = last.index
      last = undefined
      onchange(corrected)
      app.say(t('Correção desfeita.'))
    } catch (e) {
      app.fail(e)
    } finally {
      busy = false
    }
  }
</script>

<svelte:window onkeydown={escape} />

<!-- svelte-ignore a11y_no_noninteractive_tabindex (texto rolável com acesso por teclado) -->
<div class="escrita integra" bind:this={box} {@attach pickWord} tabindex="0" role="region" aria-label={t('Texto completo')}>{#each terms as term, i (term.index)}{entry.text.slice(after(terms[i - 1]), term.start)}<button class="incerta" disabled={busy} data-index={term.index} aria-label={t('Revisar palavra incerta “{palavra}”', { palavra: term.word })} aria-expanded={chosen?.index === term.index} onclick={() => choose(term)}>{term.word}</button>{/each}{entry.text.slice(after(terms.at(-1)))}</div>
{#if terms.length}
  <p class="miudo medio">{t('O Whisper teve dúvida nas palavras sublinhadas. Escolha uma para corrigir apenas no histórico.')}</p>
{/if}
{#if chosen}
  <form class="opcoes" bind:this={editor} aria-labelledby={id}
    onsubmit={(e) => { e.preventDefault(); if (applicable) void correct(word) }}>
    <strong id={id}>{t('Revisar “{palavra}”', { palavra: chosen.word })}</strong>
    {#if learning}
      <label class="miudo"><input type="checkbox" disabled={busy} bind:checked={learn} /> {t('Aprender esta correção no dicionário')}</label>
      {#if learn}<p class="miudo medio">{t('O termo pode chegar aos provedores configurados. A troca automática exige duas correções no mesmo app.')}</p>{/if}
    {/if}
    {#if chosen.alternatives.length}
      <div class="linha">
        <span class="miudo">{t('Grafias do dicionário')}</span>
        {#each chosen.alternatives as choice (choice)}
          <button class="botao" type="button" disabled={busy} onclick={() => correct(choice)}>{choice}</button>
        {/each}
      </div>
    {/if}
    <div class="linha">
      <input type="text" class="cresce" aria-label={t('Grafia correta')} bind:value={word} maxlength="80" disabled={busy} />
      <button class="botao" disabled={busy || !applicable}>{t('Corrigir')}</button>
      <button type="button" class="texto" disabled={busy} onclick={cancel}>{t('Cancelar')}</button>
    </div>
    <p class="miudo medio">{t('Use uma palavra de 2 a 40 letras.')}</p>
  </form>
{/if}
{#if last}
  <div class="linha">
    <span role="status" class="miudo">{last.learned ? t('Histórico atualizado e correção registrada.') : t('Correção salva apenas no histórico.')}</span>
    <button type="button" class="texto" bind:this={undo} disabled={busy} onclick={revert}>{t('Desfazer correção')}</button>
  </div>
{/if}

<style>
  .integra { white-space: pre-wrap; font-size: 1.08rem; line-height: 1.6; max-width: 40rem; max-height: 60vh; overflow: auto; }
  .incerta { color: inherit; font: inherit; padding: 0; border: none; background: none; text-decoration: underline wavy; text-decoration-color: var(--acafrao); text-underline-offset: 0.2em; }
  .incerta:hover, .incerta[aria-expanded=true] { background: var(--marca); color: var(--sobre-marca); }
  .opcoes { display: grid; gap: 0.5rem; border-left: 2px solid var(--acafrao); padding-left: 0.8rem; overflow-wrap: anywhere; }
  .opcoes input[type=checkbox] { vertical-align: middle; }
  .opcoes input[type=text] { min-width: 0; }
  .opcoes button { overflow-wrap: anywhere; }
</style>
