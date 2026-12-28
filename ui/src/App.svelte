<script lang="ts">
  import { t } from './lib/texto'
  import { onMount } from 'svelte'
  import Avisos from './components/Avisos.svelte'
  import Estado from './components/Estado.svelte'
  import { call } from './lib/api'
  import { app, PAGE_NAME, PAGES } from './lib/app.svelte'
  import { clock, doneAt, llmWhere, MODE, sttWhere } from './lib/format'
  import { previewBuild, setTheme } from './lib/tema.svelte'
  import Ajustes from './pages/Ajustes.svelte'
  import BoasVindas from './pages/BoasVindas.svelte'
  import Dicionario from './pages/Dicionario.svelte'
  import Estilo from './pages/Estilo.svelte'
  import Historico from './pages/Historico.svelte'
  import Inicio from './pages/Inicio.svelte'
  import Modelos from './pages/Modelos.svelte'

  import Assistente from './pages/Assistente.svelte'
  const VIEW = { assistente: Assistente, inicio: Inicio, historico: Historico, dicionario: Dicionario, estilo: Estilo, modelos: Modelos, ajustes: Ajustes }
  const View = $derived(VIEW[app.page])
  const live = $derived(app.status.phase !== 'idle')
  let main = $state<HTMLElement>()

  onMount(() => {
    void app.load()
    return app.listen()
  })
  $effect(() => app.autosave())
  $effect(() => setTheme(app.config?.theme))
  $effect(() => {
    document.title = app.config?.onboarded ? `${PAGE_NAME[app.page]}, Prosa` : 'Prosa'
    main?.scrollTo(0, 0)
  })
  function key(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return
    const page = PAGES[Number(e.key) - 1]
    if (!page || !app.config?.onboarded) return
    e.preventDefault()
    app.page = page
  }
  const act = (run: Promise<unknown>) => run.catch((e) => app.fail(e))
</script>

<svelte:window onkeydown={key} onfocus={() => app.refresh()} onpagehide={() => app.leave()} />

{#if !app.config}
  <main class="espera"><Estado loading={!app.failure} error={app.failure} retry={() => app.load()} /></main>
{:else if !app.config.onboarded}
  <BoasVindas bind:config={app.config} />
{:else}
  <div class="livro">
    <nav aria-label={t('Páginas')}>
      <p class="escrita nome">Prosa</p>
      {#if previewBuild}<p class="miudo"><strong>{t('Versão de teste · perfil separado')}</strong></p>{/if}
      <ul>
        {#each PAGES as p, i (p)}
          <li>
            <button aria-current={app.page === p ? 'page' : undefined} aria-keyshortcuts="Control+{i + 1}" title="Ctrl+{i + 1}" onclick={() => (app.page = p)}>
              <span class={{ marca: app.page === p }}>{PAGE_NAME[p]}</span><i aria-hidden="true"></i><span class="folio numeros" aria-hidden="true">{i + 1}</span>
            </button>
          </li>
        {/each}
      </ul>
      <div class="pe miudo">
        {#if live}
          <p aria-live="polite"><strong>{MODE[app.status.mode]}</strong> {app.status.phase === 'recording' ? t('gravando, {tempo}', { tempo: clock(app.status.elapsed_ms) }) : app.status.phase === 'searching' ? t('pesquisando') : t('escrevendo')}</p>
          <div class="linha">
            {#if app.status.phase === 'recording'}<button class="texto" onclick={() => act(call('toggle', { mode: app.status.mode }))}>{t('Encerrar')}</button>{/if}
            <button class="texto" onclick={() => act(call('cancel'))}>{t('Cancelar')}</button>
          </div>
        {:else if previewBuild}
          <p>{t('Para voltar ao Prosa habitual, rode no terminal')}</p>
          <code>{"~/.local/bin/prosa-assistente voltar"}</code>
        {:else}
          <p class="fraco">{t('Áudio transcrito {onde}', { onde: doneAt(sttWhere(app.config.stt)) })}</p>
          <p class="fraco">{t('Texto revisado {onde}', { onde: doneAt(llmWhere(app.config.llm)) })}</p>
        {/if}
      </div>
    </nav>
    <main bind:this={main}>
      <div class="folha">
        {#key app.page}<View bind:config={app.config} />{/key}
      </div>
    </main>
  </div>
{/if}
<Avisos />

<style>
  .espera { max-width: 30rem; margin: 20vh auto; padding: 1.5rem; }
  .livro { display: grid; grid-template-columns: 13rem minmax(0, 1fr); height: 100vh; }
  nav { display: flex; flex-direction: column; padding: 1.6rem 1.25rem 1.25rem; border-right: 1px solid var(--pauta); overflow: auto; }
  .nome { font-size: 1.5rem; font-weight: 600; line-height: 1.2; margin-bottom: 1.4rem; }
  ul { list-style: none; }
  nav li button { display: flex; align-items: baseline; gap: 0.4rem; width: 100%; padding: 0.32rem 0; border: 0; background: none; text-align: left; }
  nav li button > span:first-child { margin-left: -0.3em; padding: 0.05em 0.3em; }
  /* Pontilhado de sumário: liga o nome ao número, que é o atalho Ctrl+número. */
  i { flex: 1; border-bottom: 1px dotted var(--borda); }
  .folio { color: var(--tinta-3); }
  nav li button:hover i { border-bottom: 1px solid var(--acafrao); }
  [aria-current] { font-weight: 600; }
  code { overflow-wrap: anywhere; user-select: text; }
  .pe { display: grid; gap: 0.2rem; margin-top: auto; padding-top: 1.5rem; }
  main { overflow: auto; container: pagina / inline-size; }
  .folha { max-width: 58rem; padding: 2rem clamp(1.25rem, 5cqi, 3.5rem) 4rem; }
  @media (max-width: 44rem) {
    .livro { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    nav { padding: 0.5rem 1.25rem; border: 0; border-bottom: 1px solid var(--pauta); }
    .nome, i, .folio { display: none; }
    .pe { padding-top: 0.2rem; }
    ul { display: flex; flex-wrap: wrap; gap: 0 1.1rem; }
    .folha { padding-top: 1.4rem; }
  }
</style>
