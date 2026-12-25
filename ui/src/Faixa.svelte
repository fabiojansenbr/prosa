<script lang="ts">
  import { onMount } from 'svelte'
  import Traco from './components/Traco.svelte'
  import { call, hideWindow, listening, on, type AppError, type Config, type Notice, type State } from './lib/api'
  import { clock, errorText, loudness, MODE, whereParts } from './lib/format'
  import { langName } from './lib/langs'
  import { withoutBold } from './lib/markdown'
  import { comboLabel } from './lib/shortcuts'
  import { setTheme } from './lib/tema.svelte'

  let config = $state.raw<Config>()
  let status = $state.raw<State>({ phase: 'idle', mode: 'dictate', elapsed_ms: 0, remaining_ms: 0, where: '', text_where: '' })
  let got = 0
  let now = $state(0)
  let partial = $state('')
  let level = $state(0)
  let open = $state(true)
  let target = $state('')
  let error = $state('')
  let notice = $state.raw<Notice | null>(null)
  let retryId = $state<number>()
  let after = $state('')
  let busy = $state(false)
  let timer = 0
  let strip: HTMLElement
  let sent = ''

  const recording = $derived(status.phase === 'recording')
  const drift = $derived(recording ? Math.max(0, now - got) : 0)
  const left = $derived(status.remaining_ms - drift)
  // Abrir costuma ser instantâneo; só o microfone lento, como o Bluetooth, precisa do recado.
  const opening = $derived(recording && !open && status.elapsed_ms + drift > 400)
  const ending = $derived(recording && left <= 60_000)

  function set(s: State) {
    const started = s.phase === 'recording' && status.phase !== 'recording'
    // Durante a gravação o estado chega a cada segundo; a prévia só cai com outra gravação.
    if (started || s.phase !== 'recording' || s.mode !== status.mode) partial = ''
    if (started) open = true
    got = now = performance.now()
    status = s
    if (s.phase === 'idle') return
    clearTimeout(timer)
    error = ''
    notice = null
    if (started || !config) void prefs()
  }
  async function prefs() {
    try {
      config = await call('get_config')
      setTheme(config.theme)
      target = config.translate_targets[0] ?? 'en'
    } catch {
      // Sem preferências a faixa ainda grava; só não mostra os idiomas.
    }
  }
  function leaveIn(ms: number) {
    clearTimeout(timer)
    timer = window.setTimeout(close, ms)
  }
  function close() {
    clearTimeout(timer)
    error = ''
    notice = null
    if (status.phase === 'idle') void hideWindow().catch(() => {})
  }
  function fail(e: unknown, entry = (e as AppError | null)?.entry) {
    error = errorText(e)
    notice = null
    retryId = entry ?? undefined
    // O histórico pode falhar depois de o texto já ter sido colado.
    after = retryId ? 'O áudio está no histórico.' : (e as AppError | null)?.kind === 'storage' ? '' : 'Nada foi inserido.'
    leaveIn(15_000)
  }
  async function run(action: () => Promise<unknown>) {
    try {
      await action()
    } catch (e) {
      fail(e)
    }
  }
  async function pick(lang: string) {
    const before = target
    target = lang
    await call('set_translate_target', { lang }).catch(() => (target = before))
  }
  async function retry() {
    if (!retryId) return
    clearTimeout(timer)
    busy = true
    try {
      const entry = await call('history_retry', { id: retryId })
      await call('copy', { text: entry.mode === 'ask' ? withoutBold(entry.text) : entry.text })
      error = ''
      notice = { text: 'Pronto. O texto foi copiado.', undo: null }
      leaveIn(6_000)
    } catch (e) {
      fail(e, retryId)
    }
    busy = false
  }
  async function undo() {
    const ids = notice?.undo
    close()
    if (ids?.length) await run(() => call('words_delete', { ids }))
  }

  /** Desenha a cena de gravação uma vez antes de precisar dela: letras, onda e botões custam
      caro na primeira vez, e a primeira faixa apareceria vazia. */
  async function rehearse() {
    // Escondida, a página não recebe quadros: isto só passa daqui com a janela na tela.
    const frame = () => new Promise(requestAnimationFrame)
    await frame()
    const idle = status
    const scene: State = { ...idle, phase: 'recording', remaining_ms: 900_000 }
    // Quem apertou o atalho logo ao abrir já espera pela faixa: vale a gravação dele.
    if (idle.phase === 'idle' && !error && !notice) status = scene
    // As fontes só são pedidas quando o texto aparece, e o segundo quadro só começa com o primeiro pronto.
    await frame()
    await document.fonts.ready
    await frame()
    await frame()
    if (status === scene) status = idle
  }

  /** Só com os ouvintes registrados: o app entrega aqui o aviso que ficou esperando a página. */
  async function start() {
    await Promise.all([prefs(), listening()])
    if (!(await call('strip_ready'))) return
    await rehearse()
    await call('strip_painted')
  }

  function report() {
    const controls = [...strip.querySelectorAll('button')].map((b) => {
      const r = b.getBoundingClientRect()
      return [r.x, r.y, r.width, r.height]
    })
    if (sent === (sent = JSON.stringify(controls))) return
    void call('strip_controls', { controls }).catch(() => (sent = ''))
  }

  onMount(() => {
    const changes = new MutationObserver(report)
    changes.observe(strip, { childList: true, subtree: true, characterData: true })
    call('get_status').then(set).catch(() => {})
    const offs = [
      on('state', set),
      on('partial', ({ text }) => {
        if (recording && status.where === 'local' && config?.live_text) partial = text
      }),
      on('level', (l) => ((level = loudness(l.rms)), (open = l.open))),
      on('error', (e) => (e.kind === 'cancelled' ? undefined : fail(e))),
      on('notice', (n) => {
        notice = n
        leaveIn(n.undo?.length ? 9_000 : 5_000)
      }),
    ]
    void start().catch(() => {})
    const tick = setInterval(() => recording && (now = performance.now()), 200)
    return () => (offs.forEach((off) => off()), changes.disconnect(), clearInterval(tick), clearTimeout(timer))
  })
  // A faixa nunca toma o foco do campo que vai receber o texto.
  const still = (e: MouseEvent) => e.preventDefault()
</script>

<svelte:window onresize={report} />

{#snippet destination(what: string, [name, away]: string[], here: boolean)}
  <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true">
    {#if here}<path d="M2 3h12v8H2zM5.5 14h5" />{:else}<path d="M4.5 13a3 3 0 0 1-.4-6 4 4 0 0 1 7.7-.8A3.4 3.4 0 0 1 11.5 13z" />{/if}
  </svg>
  <span>{what}: {name}{#if away}<span class="longo">, {away}</span>{/if}</span>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={['faixa', { baixo: config?.strip_edge === 'bottom' }]} bind:this={strip} onmousedown={still}>
  {#if error}
    <p class="recado" role="alert"><strong class="erro">{error}.</strong> {after}</p>
    {#if retryId}<button class="botao" disabled={busy} onclick={retry}>{busy ? 'Repetindo…' : 'Repetir'}</button>{/if}
    <button class="botao" onclick={close}>Fechar</button>
  {:else if notice && status.phase === 'idle'}
    <p class="recado" role="status">{notice.text}</p>
    {#if notice.undo?.length}<button class="botao" onclick={undo}>Desfazer</button>{/if}
    <button class="botao" onclick={close}>Fechar</button>
  {:else}
    <span class="so-leitor" role="status">
      {opening ? 'Abrindo o microfone' : recording ? `${MODE[status.mode]}, gravando` : status.phase === 'processing' ? 'Escrevendo o texto' : status.phase === 'searching' ? 'Pesquisando na web' : ''}
    </span>
    <strong class={{ marca: recording }}>{status.phase === 'idle' ? 'Prosa' : MODE[status.mode]}</strong>
    {#if recording}
      <span class={['tempo numeros', { fim: ending }]}>
        {#if ending}<span class="so-leitor">Encerra em</span><span aria-hidden="true" class="longo">encerra em&nbsp;</span>{clock(left + 999)}{:else}{clock(status.elapsed_ms + drift)}{/if}
      </span>
    {/if}
    <div class="onda">
      {#if opening}<span class="fazendo">Abrindo o microfone. Espere para falar</span><i></i>
      {:else if recording && partial}<span class="parcial" aria-hidden="true">{partial}</span>
      {:else if recording}<Traco {level} />
      {:else if status.phase !== 'idle'}
        <span class="fazendo">{status.phase === 'searching' ? 'Pesquisando na web' : status.mode === 'ask' ? 'Pensando na resposta' : status.mode === 'translate' ? 'Traduzindo' : status.text_where ? 'Passando a limpo' : 'Escrevendo'}</span><i></i>
      {/if}
    </div>
    {#if recording && status.mode === 'translate' && config}
      <div class="alvos" role="radiogroup" aria-label="Traduzir para">
        <span class="fraco longo" aria-hidden="true">para</span>
        {#each config.translate_targets as code (code)}
          <button role="radio" aria-checked={target === code} title={langName(code)} aria-label={langName(code)} class={{ marca: target === code }} onclick={() => pick(code)}>{code.toUpperCase()}</button>
        {/each}
      </div>
    {/if}
    {#if status.phase !== 'idle'}
      <span class={['destino miudo', { longo: !recording }]}>{@render destination('Áudio', whereParts(status.where), status.where === 'local')}</span>
      {#if !recording}
        <span class="destino miudo">
          {#if status.text_where}{@render destination('Texto', whereParts(status.text_where), status.text_where === 'local')}
          {:else}{@render destination('Texto', ['sem IA'], true)}{/if}
        </span>
      {/if}
      <button class="botao" onclick={() => run(() => call('cancel'))}>Cancelar {#if config?.shortcuts.cancel[0]}<small class="fraco longo">{comboLabel(config.shortcuts.cancel[0])}</small>{/if}</button>
      {#if recording}<button class="botao cheio" onclick={() => run(() => call('toggle', { mode: status.mode }))}>Encerrar</button>{/if}
    {/if}
  {/if}
</div>

<style>
  :global(body.faixa) { overflow: hidden; }
  .faixa {
    display: flex; align-items: center; gap: 0.85rem; height: 100vh; max-height: 3.4rem; padding: 0 0.9rem;
    background: var(--papel); border-bottom: 1px solid var(--borda); user-select: none; white-space: nowrap; container-type: inline-size;
  }
  .baixo { border-top: 1px solid var(--borda); border-bottom: 0; }
  .tempo { min-width: 2.6rem; color: var(--tinta-2); }
  .fim { padding: 0.1rem 0.5rem; border-radius: 2px; background: var(--marca); color: var(--sobre-marca); font-weight: 650; }
  .onda { flex: 1 1 4rem; min-width: 3rem; align-self: stretch; display: flex; align-items: center; gap: 0.8rem; overflow: hidden; }
  .parcial { display: flex; justify-content: flex-end; overflow: hidden; width: 100%; }
  .fazendo { color: var(--tinta-2); }
  i { flex: 1; min-width: 1rem; height: 2px; border-radius: 2px; background: linear-gradient(90deg, var(--tinta) 45%, var(--pauta) 55%) 100% / 220%; animation: escreve 1.5s ease-in-out infinite; }
  @keyframes escreve { to { background-position: 0; } }
  .alvos { display: flex; flex: none; align-items: center; gap: 0.2rem; max-width: 14rem; overflow-x: auto; scrollbar-width: none; }
  .alvos button { min-width: 1.9rem; min-height: 1.75rem; padding: 0 0.4rem; border: 0; border-radius: 3px; background: none; color: var(--tinta-2); font-size: 0.87rem; }
  .alvos button.marca { background: var(--marca); color: var(--sobre-marca); font-weight: 650; }
  .destino { display: inline-flex; align-items: center; gap: 0.35rem; color: var(--tinta-2); }
  .recado { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .botao { min-height: 1.9rem; }
  @media (max-width: 720px) {
    .longo { display: none; }
    .faixa { gap: 0.55rem; padding: 0 0.6rem; }
    .botao { padding: 0.15rem 0.55rem; }
  }
</style>
