<script lang="ts">
  import Chave from '../components/Chave.svelte'
  import Escolha from '../components/Escolha.svelte'
  import Estado from '../components/Estado.svelte'
  import { call, saveFile, type Config, type Word, type WordFilter } from '../lib/api'
  import { app, wordBin } from '../lib/app.svelte'
  import { count, errorText, wordsGoTo } from '../lib/format'

  let { config = $bindable() }: { config: Config } = $props()
  let filter = $state<WordFilter>('all')
  let query = $state('')
  let words = $state.raw<Word[]>()
  let error = $state('')
  let fresh = $state('')
  let addError = $state('')
  let picked = $state<number[]>([])
  let editing = $state<number>()
  let draft = $state('')
  let editError = $state('')
  let file: HTMLInputElement
  let turn = 0
  const shown = $derived(words?.filter((w) => !wordBin.has(w.id)) ?? [])

  async function load() {
    const mine = ++turn
    error = ''
    try {
      const list = await call('words_list', { filter, query: query.trim() })
      if (mine === turn) words = list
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
      if (id === null) return void (addError = `“${word}” já está no dicionário.`)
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
      await load()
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
      app.say(`${count(added, 'palavra nova', 'palavras novas')}.${skipped ? ` ${count(skipped, 'linha ignorada', 'linhas ignoradas')}: repetidas, vazias ou longas demais.` : ''}`)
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
      if (path) app.say(`Dicionário salvo em ${path}.`)
    } catch (e) {
      app.fail(e)
    }
  }
  function drop() {
    const ids = shown.filter((w) => picked.includes(w.id)).map((w) => w.id)
    wordBin.drop(ids, count(ids.length, 'palavra apagada.', 'palavras apagadas.'))
    picked = []
  }
  const focus = (node: HTMLInputElement) => node.select()
</script>

<header>
  <h1>Dicionário</h1>
  <p class="medio">Nomes e termos que a transcrição precisa acertar.</p>
  <p class="miudo medio destino">{wordsGoTo(config)} <button class="texto miudo" onclick={() => (app.page = 'modelos')}>Mudar</button></p>
</header>

<form class="linha" onsubmit={add}>
  <input class="cresce" aria-label="Palavra nova" maxlength="100" placeholder="Nome, sigla ou termo" bind:value={fresh}
    aria-invalid={!!addError} aria-describedby="erro-palavra" oninput={() => (addError = '')} />
  <button class="botao cheio" disabled={!fresh.trim()}>Adicionar</button>
  <button type="button" class="botao" onclick={() => file.click()}>Importar CSV</button>
  <button type="button" class="botao" disabled={!words?.length} onclick={exportCsv}>Exportar</button>
  <input type="file" accept=".csv,.tsv,.txt,text/csv" hidden bind:this={file} onchange={importCsv} />
</form>
<p id="erro-palavra" class="erro miudo" role="alert">{addError}</p>
<Chave bind:checked={config.learn_words} label="Aprender com as minhas correções" hint="Depois de colar, o Prosa tenta ler o campo por até dois minutos para aprender nomes corrigidos. Você pode desfazer pelo aviso. No Linux, terminais e muitos apps Electron ou Chromium sem acessibilidade ficam de fora. Também dá para adicionar pelo Histórico." />

<div class="barra">
  <input type="search" class="cresce" aria-label="Buscar no dicionário" placeholder="Buscar" bind:value={query} oninput={search} />
  <Escolha bind:value={filter} label="Filtrar" options={[['all', 'Todas'], ['manual', 'Escritas por mim'], ['auto', 'Aprendidas']]} />
</div>

{#if !words || error}
  <Estado loading={!error} {error} retry={load} />
{:else if !shown.length}
  <p class="vazio medio">
    {query.trim() ? `Nenhuma palavra com “${query.trim()}”.` : filter === 'auto' ? 'Nenhuma palavra aprendida ainda.' : 'Comece pelos nomes de pessoas e projetos que você mais fala.'}
  </p>
{:else}
  <div class="linha selecao">
    <label class="linha">
      <input type="checkbox" checked={picked.length > 0 && shown.every((w) => picked.includes(w.id))}
        indeterminate={picked.length > 0 && !shown.every((w) => picked.includes(w.id))}
        onchange={(e) => (picked = e.currentTarget.checked ? shown.map((w) => w.id) : [])} />
      <span class="numeros">{picked.length ? count(picked.length, 'escolhida', 'escolhidas') : count(shown.length, 'palavra', 'palavras')}</span>
    </label>
    {#if picked.length}<button class="texto perigo" onclick={drop}>Apagar</button>{/if}
  </div>
  <ul>
    {#each shown as w (w.id)}
      <li class={{ picked: picked.includes(w.id) }}>
        <input type="checkbox" aria-label="Escolher {w.word}" value={w.id} bind:group={picked} />
        {#if editing === w.id}
          <form onsubmit={(e) => { e.preventDefault(); void save(w) }}>
            <input class="escrita" aria-label="Corrigir {w.word}" maxlength="100" bind:value={draft} {@attach focus} aria-invalid={!!editError}
              onkeydown={(e) => e.key === 'Escape' && (editing = undefined)} onblur={() => !editError && save(w)} />
            {#if editError}<small class="erro" role="alert">{editError}</small>{/if}
          </form>
        {:else}
          <button class="escrita palavra" title="Corrigir" onclick={() => { editing = w.id; draft = w.word; editError = '' }}>{w.word}</button>
          {#if w.source === 'auto'}<small class="fraco">aprendida</small>{/if}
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
