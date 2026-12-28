<script lang="ts">
  import { t } from './lib/texto'
  import { onMount, tick as painted } from 'svelte'
  import Barras from './components/Barras.svelte'
  import Traco from './components/Traco.svelte'
  import { call, hideWindow, listening, on, type AppError, type Config, type Notice, type State } from './lib/api'
  import { clock, errorText, loudness, MODE, whereParts } from './lib/format'
  import { langName } from './lib/langs'
  import { withoutBold } from './lib/markdown'
  import { comboLabel } from './lib/shortcuts'
  import { modeColors } from './lib/paleta'
  import { live, setTheme } from './lib/tema.svelte'

  let config = $state.raw<Config>()
  let status = $state.raw<State>({ phase: 'idle', mode: 'dictate', elapsed_ms: 0, remaining_ms: 0, where: '', text_where: '' })
  let got = 0
  let now = $state(0)
  let partial = $state('')
  let level = $state(0)
  let open = $state(false)
  let target = $derived(status.language ?? config?.translate_targets[0] ?? 'en')
  let error = $state('')
  let notice = $state.raw<Notice | null>(null)
  let retryId = $state<number>()
  let after = $state('')
  let busy = $state(false)
  /** O mouse está sobre a cápsula: só então ela mostra os botões. */
  let over = $state(false)
  // Com barras de rolagem que somem, o WebKit do macOS só conta o mouse da janela ativa, e esta nunca é.
  const buttons = $derived(over || /Mac/.test(navigator.userAgent))
  /** Durante o arraste o mouse sai da página, e a cápsula não pode encolher debaixo dele. */
  let moving = false
  let spot = $state.raw<[number, number] | null>(null)
  let timer = 0
  let strip: HTMLElement
  let sent = ''
  let stale = false

  const recording = $derived(status.phase === 'recording')
  const drift = $derived(recording ? Math.max(0, now - got) : 0)
  const left = $derived(status.remaining_ms - drift)
  // Abrir costuma ser instantâneo; só o microfone lento, como o Bluetooth, precisa do recado.
  const opening = $derived(recording && !open && status.elapsed_ms + drift > 400)
  const ending = $derived(recording && left <= 60_000)
  const wide = $derived(config?.indicator === 'bar')
  const free = $derived(!wide && !!config?.pill_free)
  const loose = $derived(free ? spot : null)
  $effect(() => void document.body.classList.toggle('larga', wide))

  function set(s: State) {
    const started = s.phase === 'recording' && status.phase !== 'recording'
    // Durante a gravação o estado chega a cada segundo; a prévia só cai com outra gravação.
    if (started || s.phase !== 'recording' || s.mode !== status.mode) partial = ''
    // Trocar de modo logo no começo é outra gravação, com as preferências de agora.
    const fresh = started || s.mode !== status.mode
    // A cápsula nova nasce sem botões, mesmo que a anterior tenha sumido debaixo do mouse.
    if (fresh && s.phase === 'recording') (open = false), (level = 0)
    if (started) (over = false), (moving = false)
    got = now = performance.now()
    status = s
    // O erro ou o aviso de uma gravação chega logo depois do fim dela.
    if (s.phase === 'idle') return void (stale && setTimeout(renew, 1000))
    clearTimeout(timer)
    error = ''
    notice = null
    if (fresh || !config) void prefs()
  }
  async function prefs() {
    try {
      config = await call('get_config')
      setTheme(config.theme)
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
    if (status.phase === 'idle') void hideWindow().catch(() => {}).then(renew)
  }
  /** O idioma mudou. Recomeçar no meio de uma gravação trocaria os idiomas à mostra, e com um aviso
      na tela deixaria a janela aberta sem os botões. */
  function renew() {
    if (stale && status.phase === 'idle' && !error && !notice && !busy) void call('strip_reload').catch(() => {})
  }
  /** Sem gravação antes dele, o aviso ainda não sabe a forma escolhida. */
  function told() {
    if (status.phase === 'idle') void prefs()
  }
  function fail(e: unknown, entry = (e as AppError | null)?.entry) {
    error = errorText(e)
    notice = null
    retryId = entry ?? undefined
    // O histórico pode falhar depois de o texto já ter sido colado.
    after = retryId ? t('O áudio está no histórico.') : (e as AppError | null)?.kind === 'storage' ? '' : t('Nada foi inserido.')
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
      notice = { text: t('Pronto. O texto foi copiado.'), undo: null }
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
    // A cápsula inteira recebe o mouse; da faixa, só os botões.
    const targets = wide ? [...strip.querySelectorAll('button')] : [strip]
    const controls = targets.map((b) => {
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
        if (recording && status.where === 'local' && config?.live_text) {
          // A prévia também confirma a captura se a página perdeu o primeiro nível.
          if (text) open = true
          partial = text
        }
      }),
      on('level', (l) => ((level = loudness(l.rms)), (open = l.open))),
      // Mudar só de lugar não passa pelo ResizeObserver.
      on('spot', (s) => ((spot = s), void painted().then(report))),
      on('language', () => ((stale = true), renew())),
      on('error', (e) => (e.kind === 'cancelled' ? undefined : (told(), fail(e)))),
      on('notice', (n) => {
        told()
        notice = n
        leaveIn(n.undo?.length ? 9_000 : 5_000)
      }),
    ]
    void start().catch(() => {})
    const sizes = new ResizeObserver(report)
    sizes.observe(strip)
    const tick = setInterval(() => recording && (now = performance.now()), 200)
    return () => (offs.forEach((off) => off()), changes.disconnect(), sizes.disconnect(), clearInterval(tick), clearTimeout(timer))
  })
  // A faixa nunca toma o foco do campo que vai receber o texto.
  const still = (e: MouseEvent) => e.preventDefault()
  function press(e: MouseEvent) {
    still(e)
    if (!free || e.button || (e.target as Element).closest('button')) return
    const r = strip.getBoundingClientRect()
    moving = true
    void call('strip_drag', { origin: [e.clientX, e.clientY], pill: [r.x, r.y, r.width, r.height] }).catch(() => (moving = false))
  }
  function hover(e: MouseEvent) {
    if (!e.buttons) moving = false
    over = true
  }
</script>

<svelte:window onresize={report} />

{#snippet destination(what: string, [name, away]: string[], here: boolean)}
  <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true">
    {#if here}<path d="M2 3h12v8H2zM5.5 14h5" />{:else}<path d="M4.5 13a3 3 0 0 1-.4-6 4 4 0 0 1 7.7-.8A3.4 3.4 0 0 1 11.5 13z" />{/if}
  </svg>
  <span>{what}: {name}{#if away}<span class="longo">, {away}</span>{/if}</span>
{/snippet}

{#snippet spoken()}
  <span class="so-leitor" role="status">
    {recording && !open ? t('Abrindo o microfone') : recording ? t('{modo}, gravando', { modo: MODE[status.mode] }) : status.phase === 'processing' ? t('Escrevendo o texto') : status.phase === 'searching' ? t('Pesquisando na web') : ''}
  </span>
{/snippet}

{#snippet targets(config: Config)}
  <div class="alvos" role="radiogroup" aria-label={t('Traduzir para')}>
      <span class="fraco longo" aria-hidden="true">{t('para')}</span>
      {#each config.translate_targets as code (code)}
        <button role="radio" aria-checked={target === code} title={langName(code)} aria-label={langName(code)} class={{ marca: target === code }} onclick={() => pick(code)}>{code.toUpperCase()}</button>
      {/each}
    </div>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={['faixa', { baixo: (wide ? config?.strip_edge : (config?.pill_edge ?? 'bottom')) === 'bottom', capsula: !wide, livre: free, solta: loose, vazia: !wide && status.phase === 'idle' && !error && !notice }]} bind:this={strip}
  style:--x={loose?.[0]} style:--y={loose?.[1]} title={free && buttons ? t('Arraste para mover a cápsula') : undefined}
  onmousedown={press} onmousemove={hover} onmouseleave={() => moving || (over = false)}>
  {#if error}
    <p class="recado" role="alert"><strong class="erro">{error}.</strong> {after}</p>
    {#if retryId}<button class="botao" disabled={busy} onclick={retry}>{busy ? t('Repetindo…') : t('Repetir')}</button>{/if}
    <button class="botao" onclick={close}>{t('Fechar')}</button>
  {:else if notice && status.phase === 'idle'}
    <p class="recado" role="status">{notice.text}</p>
    {#if notice.undo?.length}<button class="botao" onclick={undo}>{t('Desfazer')}</button>{/if}
    <button class="botao" onclick={close}>{t('Fechar')}</button>
  {:else if !wide && status.phase !== 'idle'}
    {@render spoken()}
    {#if status.mode === 'ask'}<strong>{MODE.ask}</strong>{/if}
    <Barras {level} pace={!recording ? 'escrevendo' : open ? 'ouvindo' : 'parada'} colors={modeColors(live.colors, status.mode)} />
    {#if opening}<span aria-hidden="true">{t('Espere para falar')}</span>{/if}
    {#if status.phase === 'searching'}<span aria-hidden="true">{t('Pesquisando na web')}</span>{/if}
    {#if ending}<span class="tempo numeros"><span class="so-leitor">{t('Encerra em')}</span>{clock(left + 999)}</span>{/if}
    {#if status.mode === 'translate' && config}
      {#if buttons && recording}{@render targets(config)}{:else}<strong title={langName(target)}>{target.toUpperCase()}</strong>{/if}
    {/if}
    {#if buttons}
      <!-- O lugar dele fica: senão, no segundo clique de um clique duplo, o Cancelar estaria ali. -->
      <button class={['icone', { vago: !recording }]} disabled={!recording} aria-label={t('Encerrar')} title={t('Encerrar')} onclick={() => run(() => call('toggle', { mode: status.mode }))}>
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m3 8.5 3.4 3.4L13 4.6" /></svg>
      </button>
      <button class="icone" aria-label={t('Cancelar')} title={t('Cancelar')} onclick={() => run(() => call('cancel'))}>
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="m4 4 8 8M12 4l-8 8" /></svg>
      </button>
    {/if}
  {:else if wide}
    {@render spoken()}
    <strong class={{ marca: recording }}>{status.phase === 'idle' ? 'Prosa' : MODE[status.mode]}</strong>
    {#if recording}
      <span class={['tempo numeros', { fim: ending }]}>
        {#if ending}<span class="so-leitor">{t('Encerra em')}</span><span aria-hidden="true" class="longo">{t('encerra em')}&nbsp;</span>{clock(left + 999)}{:else}{clock(status.elapsed_ms + drift)}{/if}
      </span>
    {/if}
    <div class="onda">
      {#if opening}<span class="fazendo">{t('Abrindo o microfone. Espere para falar')}</span><i></i>
      {:else if recording && partial}<span class="parcial" aria-hidden="true">{partial}</span>
      {:else if recording}<Traco {level} />
      {:else if status.phase !== 'idle'}
        <span class="fazendo">{status.phase === 'searching' ? t('Pesquisando na web') : status.mode === 'ask' ? t('Pensando na resposta') : status.mode === 'translate' ? t('Traduzindo') : status.text_where ? t('Passando a limpo') : t('Escrevendo')}</span><i></i>
      {/if}
    </div>
    {#if recording && status.mode === 'translate' && config}{@render targets(config)}{/if}
    {#if status.phase !== 'idle'}
      <span class={['destino miudo', { longo: !recording }]}>{@render destination(t('Áudio'), whereParts(status.where), status.where === 'local')}</span>
      {#if !recording}
        <span class="destino miudo">
          {#if status.text_where}{@render destination(t('Texto'), whereParts(status.text_where), status.text_where === 'local')}
          {:else}{@render destination(t('Texto'), [t('sem IA')], true)}{/if}
        </span>
      {/if}
      <button class="botao" onclick={() => run(() => call('cancel'))}>{t('Cancelar')} {#if config?.shortcuts.cancel[0]}<small class="fraco longo">{comboLabel(config.shortcuts.cancel[0])}</small>{/if}</button>
      {#if recording}<button class="botao cheio" onclick={() => run(() => call('toggle', { mode: status.mode }))}>{t('Encerrar')}</button>{/if}
    {/if}
  {/if}
</div>

<style>
  :global(body.faixa) { overflow: hidden; }
  .faixa {
    display: flex; align-items: center; gap: 0.85rem; height: 100vh; max-height: 3.4rem; padding: 0 0.9rem;
    background: var(--papel); border-bottom: 1px solid var(--borda); user-select: none; white-space: nowrap; container-type: inline-size;
  }
  :global(html:has(body.faixa:not(.larga))) { background: none; }
  /* Escura em qualquer tema: ela flutua sobre os apps, e as cores do modo só brilham no escuro. */
  .capsula {
    position: relative; --papel: #0e0e14; --folha: #24232d; --pauta: #34333f; --borda: #ffffff33; --tinta: #f4f3f8; --tinta-2: #c9c7d4; --tinta-3: #aaa8b6;
    --erro: #ff9d8c; --foco: #f4f3f8; --marca: #ffffff2b; --sobre-marca: #fff;
    width: fit-content; max-width: calc(100vw - 1rem); height: 36px; margin: 4px auto 0; gap: 0.6rem; padding: 0 0.95rem;
    border: 1px solid var(--borda); border-radius: 999px; color: var(--tinta); font-size: 0.87rem; container-type: normal;
  }
  .capsula.baixo { margin-top: calc(100vh - 40px); border: 1px solid var(--borda); }
  .livre { cursor: grab; }
  .livre:active { cursor: grabbing; }
  /* A janela e a cápsula dentro dela seguem a mesma proporção: assim ela alcança todas as bordas da tela. */
  .capsula.solta {
    position: absolute; left: calc(var(--x) * 100%); top: calc(var(--y) * 100%); width: max-content; margin: 0;
    transform: translate(calc(var(--x) * -100%), calc(var(--y) * -100%));
  }
  .capsula .tempo { min-width: 0; color: var(--tinta); font-weight: 650; }
  .vazia, .vago { visibility: hidden; }
  .capsula .alvos { flex: 0 1 auto; min-width: 0; }
  .capsula .longo { display: none; }
  .capsula .recado { flex: 0 1 auto; }
  .capsula .botao { min-height: 1.55rem; border-radius: 999px; }
  .capsula .icone { width: 1.6rem; height: 1.6rem; margin: 0 -0.25rem; border-radius: 50%; }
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
