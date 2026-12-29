<script lang="ts">
  import { onDestroy, tick } from 'svelte'
  import { call, type ProjectBatch, type ProjectPreview, type ProjectTerm } from '../lib/api'
  import { app, wordBin } from '../lib/app.svelte'
  import { errorText } from '../lib/format'
  import { fold } from '../lib/langs'
  import { n, t } from '../lib/texto'
  import Confirmar from './Confirmar.svelte'

  let { removing = $bindable() }: { removing: boolean } = $props()
  let batches = $state.raw<ProjectBatch[]>([])
  let error = $state('')
  let busy = $state<'pick' | 'apply' | 'remove'>()
  let preview = $state.raw<ProjectPreview | null>(null)
  let query = $state('')
  let kind = $state<ProjectTerm['kind'] | 'all'>('all')
  let picked = $state.raw<string[]>([])
  let removal = $state.raw<ProjectBatch>()
  let confirm: Confirmar
  let dialog: HTMLDialogElement
  let left = false
  const id = $props.id()
  const matches = $derived(fold(query.trim()))
  const shown = $derived(preview?.terms.filter((item) => (kind === 'all' || item.kind === kind) && fold(item.word).includes(matches)) ?? [])
  const selected = $derived(new Set(picked))
  const visible = $derived(shown.filter((item) => selected.has(item.word)).length)
  const hidden = $derived(picked.length - visible)

  $effect(() => {
    void app.wordsRev
    let current = true
    error = ''
    call('project_words_list').then((result) => {
      if (current) batches = result
    }).catch((e) => {
      if (current) error = errorText(e)
    })
    return () => { current = false }
  })

  function discard(token: string) {
    void call('project_words_discard', { token }).catch((e) => { if (!left) app.fail(e) })
  }
  function clear() {
    if (preview && busy !== 'apply') discard(preview.token)
    preview = null
    picked = []
    query = ''
    kind = 'all'
  }
  function leave() {
    left = true
    clear()
  }
  onDestroy(leave)

  async function pick() {
    if (busy || preview) return
    busy = 'pick'
    try {
      const result = await call('project_words_pick')
      if (!result) return
      if (left) return discard(result.token)
      preview = result
      // A busca precisa estar habilitada quando o diálogo escolher o foco inicial.
      busy = undefined
      await tick()
      if (!left) dialog.showModal()
    } catch (e) {
      clear()
      if (!left) app.fail(e)
    } finally {
      busy = undefined
    }
  }

  function toggle(words: string[], checked: boolean) {
    const next = new Set(picked)
    for (const word of words) {
      if (checked) next.add(word)
      else next.delete(word)
    }
    picked = [...next]
  }

  async function apply() {
    if (!preview || busy || !picked.length) return
    const token = preview.token
    busy = 'apply'
    try {
      const { added, skipped } = await call('project_words_apply', { token, words: picked })
      const result = n(added, '{n} palavra nova.', '{n} palavras novas.')
      app.say(skipped ? result + ' ' + n(skipped, '{n} termo ignorado.', '{n} termos ignorados.') : result)
      app.wordsRev++
    } catch (e) {
      discard(token)
      app.fail(e)
    } finally {
      clear()
      if (!left) dialog.close()
      busy = undefined
    }
  }

  async function remove() {
    if (!removal || busy || wordBin.pending) return
    busy = 'remove'
    removing = true
    try {
      const count = await call('project_words_remove', { id: removal.id })
      app.say(n(count, '{n} palavra apagada.', '{n} palavras apagadas.'))
      app.wordsRev++
    } catch (e) {
      app.fail(e)
    } finally {
      removing = false
      busy = undefined
    }
  }
</script>

<svelte:window onpagehide={leave} />

<section aria-labelledby={id}>
  <div class="linha">
    <h2 {id} class="cresce">{t('Vocabulário do projeto')}</h2>
    <button class="botao" disabled={!!busy} onclick={pick}>{busy === 'pick' ? t('Lendo pasta…') : t('Escolher pasta')}</button>
  </div>
  <p class="miudo medio">{t('O Prosa lê a pasta uma vez neste computador. Confira as sugestões antes de importar. Os filtros podem deixar passar dados sensíveis.')}</p>
  {#if error}
    <p class="erro miudo" role="alert">{error} <button class="texto" onclick={() => app.wordsRev++}>{t('Tentar de novo')}</button></p>
  {:else if batches.length}
    <details>
      <summary>{n(batches.length, '{n} importação de pasta', '{n} importações de pastas')}</summary>
      {#each batches as batch (batch.id)}
        <div class="linha lote">
          <div class="cresce miudo">
            <strong>{t('Importação {id}', { id: batch.id })}</strong> · {n(batch.count, '{n} termo', '{n} termos')}
            <p class="medio">{batch.examples.join(' · ')}</p>
          </div>
          <button class="texto perigo miudo" disabled={!!busy || wordBin.pending} aria-label={t('Remover importação {id}', { id: batch.id })}
            onclick={() => { removal = batch; confirm.ask() }}>{t('Remover')}</button>
        </div>
      {/each}
    </details>
  {/if}
</section>

<dialog bind:this={dialog} aria-labelledby="{id}-titulo" oncancel={(e) => { if (busy === 'apply') e.preventDefault() }} onclose={clear}>
  {#if preview}
    <div class="pilha">
      <header>
        <h2 id="{id}-titulo">{t('Sugestões de {pasta}', { pasta: preview.name })}</h2>
        <p class="miudo medio">
          {n(preview.files, '{n} arquivo lido.', '{n} arquivos lidos.')}
          {n(preview.terms.length, '{n} sugestão nova.', '{n} sugestões novas.')}
          {#if preview.existing}{n(preview.existing, '{n} termo já está no dicionário.', '{n} termos já estão no dicionário.')}{/if}
        </p>
        {#if preview.limited}<p class="miudo">{t('A leitura atingiu o limite. Escolha uma subpasta para ver outras sugestões.')}</p>{/if}
      </header>
      {#if preview.terms.length}
        <div class="linha">
          <input class="cresce" type="search" aria-label={t('Buscar nas sugestões')} placeholder={t('Buscar nas sugestões')} bind:value={query} disabled={!!busy} />
          <select aria-label={t('Tipo de termo')} bind:value={kind} disabled={!!busy}>
            <option value="all">{t('Todos os tipos')}</option>
            <option value="identifier">{t('Identificadores')}</option>
            <option value="library">{t('Bibliotecas')}</option>
          </select>
        </div>
        <label class="linha miudo">
          <input type="checkbox" disabled={!!busy || !shown.length} checked={shown.length > 0 && visible === shown.length} indeterminate={visible > 0 && visible < shown.length}
            onchange={(e) => toggle(shown.map((item) => item.word), e.currentTarget.checked)} />
          {t('Selecionar termos visíveis')}
        </label>
        <ul aria-label={t('Sugestões')}>
          {#each shown as term (term.word)}
            <li>
              <label class="linha">
                <input type="checkbox" checked={selected.has(term.word)} disabled={!!busy} onchange={(e) => toggle([term.word], e.currentTarget.checked)} />
                <span class="escrita cresce">{term.word}</span>
                <span class="miudo medio">{term.kind === 'library' ? t('Biblioteca') : t('Identificador')} · {n(term.count, '{n} ocorrência', '{n} ocorrências')}</span>
              </label>
            </li>
          {:else}
            <li class="miudo medio">{t('Nenhum termo corresponde aos filtros.')}</li>
          {/each}
        </ul>
        <p class="miudo medio">{t('Os termos selecionados entram no dicionário geral e podem ser enviados aos provedores de transcrição e revisão conforme seus ajustes.')}</p>
        <div class="linha miudo">
          <p class="cresce" role="status">
            {n(picked.length, '{n} selecionado.', '{n} selecionados.')}
            {#if hidden}{n(hidden, '{n} oculto pelos filtros.', '{n} ocultos pelos filtros.')}{/if}
          </p>
          {#if picked.length}<button class="texto" disabled={!!busy} onclick={() => picked = []}>{t('Limpar seleção')}</button>{/if}
        </div>
      {:else}
        <p>{t('Nenhuma sugestão nova nesta pasta. O dicionário continua igual.')}</p>
      {/if}
      <footer class="linha">
        <button class="botao" disabled={!!busy} onclick={() => dialog.close()}>{preview.terms.length ? t('Cancelar') : t('Fechar')}</button>
        {#if preview.terms.length}
          <button class="botao cheio" disabled={!!busy || !picked.length} onclick={apply}>{t('Importar seleção')}</button>
        {/if}
      </footer>
    </div>
  {/if}
</dialog>

<Confirmar bind:this={confirm} title={t('Remover importação {id}?', { id: removal?.id ?? '' })} action={t('Remover')} onconfirm={remove}
  text={n(removal?.count ?? 0, 'Apagar {n} termo desta importação? Termos editados ou anteriores serão mantidos.', 'Apagar {n} termos desta importação? Termos editados ou anteriores serão mantidos.')} />

<style>
  section { display: grid; gap: 0.5rem; margin-top: 1rem; padding: 1rem 0; border-block: 1px solid var(--pauta); }
  summary, label { cursor: pointer; }
  .lote { border-top: 1px solid var(--pauta); margin-top: 0.5rem; padding-top: 0.5rem; }
  .lote p, h2 { overflow-wrap: anywhere; }
  dialog { width: min(36rem, calc(100vw - 2rem)); max-height: calc(100vh - 2rem); overflow: auto; padding: 1.15rem; }
  header p { margin-top: 0.3rem; }
  ul { list-style: none; overflow: auto; max-height: min(35vh, 18rem); border-block: 1px solid var(--pauta); }
  li { padding: 0.5rem 0.25rem; }
  li + li { border-top: 1px solid var(--pauta); }
  li:hover, li:focus-within { background: var(--folha); }
  footer { justify-content: flex-end; }
</style>
