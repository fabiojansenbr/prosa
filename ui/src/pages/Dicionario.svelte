<script lang="ts">
  import { n, t } from '../lib/texto'
  import Chave from '../components/Chave.svelte'
  import Escolha from '../components/Escolha.svelte'
  import Pacotes from '../components/Pacotes.svelte'
  import Vocabulario from '../components/Vocabulario.svelte'
  import Estado from '../components/Estado.svelte'
  import { call, saveFile, type Config, type Word, type WordFilter } from '../lib/api'
  import { app, wordBin } from '../lib/app.svelte'
  import { errorText, wordsGoTo } from '../lib/format'

  let { config = $bindable() }: { config: Config } = $props()
  let filter = $state<WordFilter>('all')
  let query = $state('')
  let words = $state.raw<Word[]>()
  let error = $state('')
  let fresh = $state('')
  let addError = $state('')
  let picked = $state<number[]>([])
  let removing = $state(false)
  let editing = $state<number>()
  let draft = $state('')
  let editError = $state('')
  let file: HTMLInputElement
  let turn = 0
  const deleted = $derived(new Set(wordBin.ids))
  const selected = $derived(new Set(picked))
  const shown = $derived(words?.filter((w) => !deleted.has(w.id)) ?? [])

  async function load() {
    const mine = ++turn
    error = ''
    try {
      const list = await call('words_list', { filter, query: query.trim() })
      if (mine === turn) {
        words = list
        if (picked.length) {
          const ids = new Set(list.map((w) => w.id))
          picked = picked.filter((id) => ids.has(id))
        }
      }
    } catch (e) {
      if (mine === turn) error = errorText(e)
    }
  }
  let timer = 0
  const search = () => {
    clearTimeout(timer)
    timer = window.setTimeout(() => void load(), 150)
  }
  $effect(() => {
    void app.wordsRev
    void filter
    void load()
  })

  async function add(e: SubmitEvent) {
    e.preventDefault()
    const word = fresh.trim()
    if (!word) return
    addError = ''
    try {
      const id = await call('word_add', { word })
      if (id === null) return void (addError = t('“{palavra}” já está no dicionário.', { palavra: word }))
      fresh = ''
      await load()
    } catch (err) {
      addError = errorText(err)
    }
  }
  async function save(w: Word) {
    const word = draft.trim()
    if (!word || word === w.word) return void (editing = undefined)
    try {
      await call('word_update', { id: w.id, word })
      editing = undefined
      app.wordsRev++
    } catch (e) {
      editError = errorText(e)
    }
  }
  async function importCsv(e: Event & { currentTarget: HTMLInputElement }) {
    const chosen = e.currentTarget.files?.[0]
    e.currentTarget.value = ''
    if (!chosen) return
    try {
      const { added, skipped } = await call('words_import', { csv: await chosen.text() })
      const message = n(added, '{n} palavra nova.', '{n} palavras novas.')
      app.say(skipped ? message + ' ' + n(skipped, '{n} linha ignorada: repetidas, vazias ou longas demais.', '{n} linhas ignoradas: repetidas, vazias ou longas demais.') : message)
      await load()
    } catch (err) {
      app.fail(err)
    }
  }
  async function exportCsv() {
    try {
      const all = await call('words_list', { filter: 'all', query: '' })
      const cell = (s: string) => (/[",;\n]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s)
      const path = await saveFile('prosa-dicionario.csv', new Blob([['palavra', ...all.map((w) => cell(w.word))].join('\n')], { type: 'text/csv' }))
      if (path) app.say(t('Dicionário salvo em {caminho}.', { caminho: path }))
    } catch (e) {
      app.fail(e)
    }
  }
  function drop() {
    const ids = shown.filter((w) => selected.has(w.id)).map((w) => w.id)
    wordBin.drop(ids, n(ids.length, '{n} palavra apagada.', '{n} palavras apagadas.'))
    picked = []
  }
  const focus = (node: HTMLInputElement) => node.select()
</script>

<header>
  <h1>{t('Dicionário')}</h1>
  <p class="medio">{t('Nomes e termos que a transcrição precisa acertar.')}</p>
  <p class="miudo medio destino">{wordsGoTo(config)} <button class="texto miudo" onclick={() => (app.page = 'modelos')}>{t('Mudar')}</button></p>
</header>

<form class="linha" onsubmit={add}>
  <input class="cresce" aria-label={t('Palavra nova')} maxlength="100" placeholder={t('Nome, sigla ou termo')} bind:value={fresh}
    aria-invalid={!!addError} aria-describedby="erro-palavra" oninput={() => (addError = '')} />
  <button class="botao cheio" disabled={!fresh.trim()}>{t('Adicionar')}</button>
  <button type="button" class="botao" onclick={() => file.click()}>{t('Importar CSV')}</button>
  <button type="button" class="botao" disabled={!words?.length} onclick={exportCsv}>{t('Exportar')}</button>
  <input type="file" accept=".csv,.tsv,.txt,text/csv" hidden bind:this={file} onchange={importCsv} />
</form>
<p id="erro-palavra" class="erro miudo" role="alert">{addError}</p>
<Chave bind:checked={config.learn_words} label={t('Aprender com as minhas correções')} hint={t('Depois de colar, o Prosa tenta ler o campo por até dois minutos. Você pode desfazer a inclusão pelo aviso. Com histórico, a revisão pode aplicar uma grafia após duas correções no mesmo app. Edite ou apague a palavra para esquecer as associações.')} />

<Vocabulario bind:removing />
<Pacotes />

<div class="barra">
  <input type="search" class="cresce" aria-label={t('Buscar no dicionário')} placeholder={t('Buscar')} bind:value={query} oninput={search} />
  <Escolha bind:value={filter} label={t('Filtrar')} options={[['all', t('Todas')], ['manual', t('Escritas por mim')], ['auto', t('Aprendidas')], ['project', t('De projetos')]]} />
</div>

{#if !words || error}
  <Estado loading={!error} {error} retry={load} />
{:else if !shown.length}
  <p class="vazio medio">
    {query.trim() ? t('Nenhuma palavra com “{busca}”.', { busca: query.trim() }) : filter === 'auto' ? t('Nenhuma palavra aprendida ainda.') : filter === 'project' ? t('Nenhum termo de projeto ainda.') : t('Comece pelos nomes de pessoas e projetos que você mais fala.')}
  </p>
{:else}
  <div class="linha selecao">
    <label class="linha">
      <input type="checkbox" checked={picked.length > 0 && shown.every((w) => selected.has(w.id))}
        indeterminate={picked.length > 0 && !shown.every((w) => selected.has(w.id))}
        onchange={(e) => (picked = e.currentTarget.checked ? shown.map((w) => w.id) : [])} />
      <span class="numeros">{picked.length ? n(picked.length, '{n} escolhida', '{n} escolhidas') : n(shown.length, '{n} palavra', '{n} palavras')}</span>
    </label>
    {#if picked.length}<button class="texto perigo" disabled={removing} onclick={drop}>{t('Apagar')}</button>{/if}
  </div>
  <ul>
    {#each shown as w (w.id)}
      <li class={{ picked: selected.has(w.id) }}>
        <input type="checkbox" aria-label={t('Escolher {nome}', { nome: w.word })} value={w.id} bind:group={picked} />
        {#if editing === w.id}
          <form onsubmit={(e) => { e.preventDefault(); void save(w) }}>
            <input class="escrita" aria-label={t('Corrigir {nome}', { nome: w.word })} maxlength="100" bind:value={draft} {@attach focus} aria-invalid={!!editError}
              onkeydown={(e) => e.key === 'Escape' && (editing = undefined)} onblur={() => !editError && save(w)} />
            {#if editError}<small class="erro" role="alert">{editError}</small>{/if}
          </form>
        {:else}
          <button class="escrita palavra" title={t('Corrigir')} onclick={() => { editing = w.id; draft = w.word; editError = '' }}>{w.word}</button>
          {#if w.source === 'auto'}<small class="fraco">{t('aprendida')}</small>{:else if w.source === 'project'}<small class="fraco">{t('projeto')}</small>{/if}
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  @container pagina (max-width: 40rem) {
    form.linha .cresce { flex-basis: 100%; }
  }
  header { margin-bottom: 1.2rem; }
  .destino { max-width: 44rem; margin-top: 0.4rem; }
  #erro-palavra { min-height: 1.5rem; padding-top: 0.15rem; }
  .barra { display: grid; gap: 0.7rem; margin: 1.6rem 0 0.8rem; }
  .selecao { min-height: 2.2rem; gap: 1rem; }
  .vazio { padding: 1.2rem 0; }
  ul { list-style: none; display: grid; grid-template-columns: repeat(auto-fill, minmax(min(15rem, 100%), 1fr)); column-gap: 2rem; border-top: 1px solid var(--borda); }
  li { display: flex; align-items: center; gap: 0.65rem; min-width: 0; min-height: 2.3rem; border-bottom: 1px solid var(--pauta); }
  li form { flex: 1; min-width: 0; display: grid; }
  li form input { width: 100%; min-height: 1.8rem; }
  .palavra { flex: 1; min-width: 0; padding: 0.2rem 0; border: 0; background: none; text-align: left; font-size: 1.05rem; }
  .palavra:hover { text-decoration: underline; text-decoration-color: var(--acafrao); text-decoration-thickness: 2px; text-underline-offset: 0.25em; }
</style>
