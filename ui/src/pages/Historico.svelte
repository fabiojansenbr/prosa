<script lang="ts">
  import { onMount } from 'svelte'
  import Chave from '../components/Chave.svelte'
  import Confirmar from '../components/Confirmar.svelte'
  import Escolha from '../components/Escolha.svelte'
  import Estado from '../components/Estado.svelte'
  import Item from '../components/Item.svelte'
  import Secao from '../components/Secao.svelte'
  import { call, on, PAGE, UNDER_WAY, type Config, type Entry, type HistoryFilter, type Retention } from '../lib/api'
  import { app, historyBin } from '../lib/app.svelte'
  import { dayLabel, errorText } from '../lib/format'

  let { config = $bindable() }: { config: Config } = $props()
  let filter = $state<HistoryFilter>('all')
  let query = $state('')
  let entries = $state.raw<Entry[]>()
  let more = $state(false)
  let error = $state('')
  let loadingMore = $state(false)
  let open = $state<number>()
  let wipe: Confirmar
  let shorten: Confirmar
  let next = $state<Retention>('forever')
  let turn = 0
  let loading = false

  const KEEP: [Retention, string][] = [
    ['forever', 'para sempre'], ['year', 'por 1 ano'], ['month', 'por 1 mês'], ['week', 'por 1 semana'], ['day', 'por 24 horas'], ['never', 'nunca'],
  ]
  const order = KEEP.map(([k]) => k)
  const days = $derived(
    (entries ?? []).filter((e) => !historyBin.has(e.id)).reduce<[string, Entry[]][]>((groups, e) => {
      const day = dayLabel(e.created_at)
      if (groups.at(-1)?.[0] === day) groups.at(-1)![1].push(e)
      else groups.push([day, [e]])
      return groups
    }, []),
  )

  async function load(append = false) {
    const mine = ++turn
    error = ''
    loadingMore = append
    loading = true
    try {
      const page = await call('history_list', { filter, query: query.trim(), offset: append ? (entries?.length ?? 0) : 0 })
      if (mine !== turn) return
      const known = new Set(append ? entries?.map((e) => e.id) : [])
      entries = append ? [...(entries ?? []), ...page.filter((e) => !known.has(e.id))] : page
      more = page.length >= PAGE
    } catch (e) {
      if (mine === turn) error = errorText(e)
    }
    if (mine === turn) loading = loadingMore = false
  }
  let timer = 0
  const search = () => {
    clearTimeout(timer)
    timer = window.setTimeout(() => void load(), 180)
  }
  onMount(() => {
    void load()
    let last = app.status.phase
    const offs = [
      on('state', (s) => {
        if (s.phase === 'idle' && last !== 'idle') void load()
        last = s.phase
      }),
      on('history', () => {
        if (loading || entries?.some((e) => e.error === UNDER_WAY)) void load()
      }),
    ]
    return () => (offs.forEach((off) => off()), clearTimeout(timer))
  })

  function keep(e: Event & { currentTarget: HTMLSelectElement }) {
    next = e.currentTarget.value as Retention
    e.currentTarget.value = config.retention
    if (order.indexOf(next) > order.indexOf(config.retention)) shorten.ask()
    else config.retention = next
  }
  async function applyKeep() {
    config.retention = next
    await app.flush()
    await load()
  }
  async function clear() {
    try {
      await call('history_clear')
      app.say('Histórico apagado.')
      await load()
    } catch (e) {
      app.fail(e)
    }
  }
</script>

<h1>Histórico</h1>
<div class="barra">
  <input type="search" class="cresce" aria-label="Buscar no histórico" placeholder="Buscar no texto, no app ou na janela" bind:value={query} oninput={search} />
  <Escolha bind:value={filter} label="Filtrar" onpick={() => load()}
    options={[['all', 'Tudo'], ['dictate', 'Ditados'], ['ask', 'Perguntas'], ['translate', 'Traduções'], ['failed', 'Falhas']]} />
</div>

{#if !entries || error}
  <Estado loading={!error} {error} retry={() => load()} />
{:else if !days.length}
  <div class="vazio">
    {#if query.trim() || filter !== 'all'}
      <p>Nada encontrado{query.trim() ? ` para “${query.trim()}”` : ' neste filtro'}.</p>
      <button class="botao" onclick={() => { query = ''; filter = 'all'; void load() }}>Limpar busca</button>
    {:else if config.retention === 'never'}
      <p>O histórico está desligado. Só as contagens do Início são guardadas.</p>
    {:else}
      <p>O que você ditar aparece aqui, com o texto bruto e o áudio para repetir.</p>
    {/if}
  </div>
{:else}
  {#each days as [day, list] (day)}
    <section aria-label={day}>
      <h2>{day.charAt(0).toUpperCase() + day.slice(1)}</h2>
      <div>
        {#each list as e (e.id)}
          <Item entry={e} open={open === e.id} ontoggle={() => (open = open === e.id ? undefined : e.id)}
            onchange={(n) => (entries = entries?.map((x) => (x.id === n.id ? n : x)))} />
        {/each}
      </div>
    </section>
  {/each}
  {#if more}<button class="botao mais" disabled={loadingMore} onclick={() => load(true)}>{loadingMore ? 'Carregando…' : 'Mostrar mais antigos'}</button>{/if}
{/if}

<div class="guarda">
  <Secao title="O que fica guardado" hint="Tudo neste computador.">
    <label class="linha">Guardar textos
      <select value={config.retention} onchange={keep}>{#each KEEP as [k, name] (k)}<option value={k}>{name}</option>{/each}</select>
    </label>
    <Chave bind:checked={config.keep_audio} label="Guardar também o áudio" hint="Sem ele não dá para repetir um ditado que falhou." />
    <button class="texto perigo" disabled={!entries?.length} onclick={() => wipe.ask()}>Apagar todo o histórico</button>
  </Secao>
</div>

<Confirmar bind:this={wipe} title="Apagar todo o histórico?" action="Apagar tudo" onconfirm={clear}
  text="Textos e áudios somem deste computador e não há como desfazer. As contagens do Início continuam." />
<Confirmar bind:this={shorten} title="Guardar textos {KEEP.find(([k]) => k === next)?.[1]}?" action="Mudar e apagar" onconfirm={applyKeep}
  text={next === 'never' ? 'Todo o histórico é apagado agora, com os áudios, e nada novo será guardado.' : 'O que for mais antigo que isso é apagado agora, com os áudios.'} />

<style>
  .barra { display: grid; gap: 0.7rem; margin: 1rem 0 1.4rem; }
  section { display: grid; grid-template-columns: minmax(0, 8rem) minmax(0, 1fr); gap: 0 1.5rem; border-top: 1px solid var(--borda); }
  h2 { position: sticky; top: 0; align-self: start; padding: 0.7rem 0; }
  section :global(article:last-child) { border: 0; }
  .vazio { display: grid; justify-items: start; gap: 0.8rem; padding: 1.5rem 0 2.5rem; color: var(--tinta-2); }
  .mais { margin: 0.8rem 0; }
  .guarda { margin-top: 2.5rem; }
  .perigo { justify-self: start; }
  @container pagina (max-width: 40rem) {
    section { grid-template-columns: minmax(0, 1fr); }
    h2 { position: static; padding-bottom: 0; }
  }
</style>
