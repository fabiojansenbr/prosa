<script lang="ts">
  import { locale, n, t } from '../lib/texto'
  import type { Stats } from '../lib/api'
  import { isoDate, num, shortDate } from '../lib/format'

  let { days: all }: { days: Stats['heatmap'] } = $props()
  const [CW, RH, LEFT, TOP] = [22, 25, 34, 18]

  let width = $state(0)
  let at = $state(-1)
  // Em janela estreita saem as semanas mais antigas, em vez de tudo encolher até ficar ilegível.
  const fit = $derived(width ? Math.max(8, Math.floor((width - LEFT) / CW)) : 26)
  const days = $derived(all.slice(Math.max(0, Math.ceil(all.length / 7) - fit) * 7))
  const max = $derived(Math.max(1, ...days.map((d) => d.words)))
  const best = $derived(days.find((d) => d.words === max))
  const day = $derived(days[at] ?? days.at(-1))
  const weeks = $derived(Math.ceil(days.length / 7))
  const weekday = new Intl.DateTimeFormat(locale(), { weekday: 'short' })
  const weekdays = Array.from({ length: 7 }, (_, i) => weekday.format(new Date(2023, 0, i + 1)).replace('.', ''))
  const month = (i: number) => new Intl.DateTimeFormat(locale(), { month: 'short' }).format(isoDate(days[i].date)).replace('.', '')
  const months = $derived(
    Array.from({ length: weeks }, (_, w) => ({ w, name: month(w * 7) })).filter(({ w, name }) => w === 0 ? month(Math.min(days.length - 1, 14)) === name : month((w - 1) * 7) !== name),
  )
  const tall = (words: number) => (words ? 3 + 18 * Math.sqrt(words / max) : 0)
  const readout = (d: Stats['heatmap'][number]) =>
    d.words ? t('{data}: {palavras} em {ditados}', {
      data: shortDate(d.date), palavras: n(d.words, '{n} palavra', '{n} palavras'), ditados: n(d.sessions, '{n} ditado', '{n} ditados'),
    }) : t('{data}: nada escrito', { data: shortDate(d.date) })

  const byWeek = $derived(
    Array.from({ length: weeks }, (_, w) => days.slice(w * 7, w * 7 + 7)).map((week) => ({
      from: shortDate(week[0].date),
      words: week.reduce((s, d) => s + d.words, 0),
      active: week.filter((d) => d.words).length,
    })).reverse(),
  )

  $effect(() => {
    if (at >= days.length) at = -1
  })

  function key(e: KeyboardEvent) {
    const move = { ArrowLeft: -7, ArrowRight: 7, ArrowUp: -1, ArrowDown: 1, Home: -days.length, End: days.length }[e.key]
    if (!move) return
    e.preventDefault()
    at = Math.min(days.length - 1, Math.max(0, (at < 0 ? days.length - 1 : at) + move))
  }
  function point(e: PointerEvent & { currentTarget: SVGSVGElement }) {
    const box = e.currentTarget.getBoundingClientRect()
    const scale = (LEFT + weeks * CW) / box.width
    const w = Math.floor(((e.clientX - box.left) * scale - LEFT) / CW)
    const d = Math.floor(((e.clientY - box.top) * scale - TOP) / RH)
    const i = w * 7 + d
    at = w >= 0 && d >= 0 && d < 7 && i < days.length ? i : -1
  }
</script>

{#if day}
  <figure bind:clientWidth={width}>
    <svg viewBox="0 0 {LEFT + weeks * CW} {TOP + 7 * RH + 2}" role="slider" tabindex="0"
      aria-label={t('Atividade por dia, últimas {semanas} semanas. Use as setas.', { semanas: weeks })} aria-valuemin="0" aria-valuemax={days.length - 1}
      aria-valuenow={at < 0 ? days.length - 1 : at} aria-valuetext={readout(day)}
      onkeydown={key} onpointermove={point} onpointerleave={() => (at = -1)}>
      {#each months as m (m.w)}<text x={LEFT + m.w * CW} y="10">{m.name}</text>{/each}
      {#each weekdays as name, d (name)}
        <line x1={LEFT} x2={LEFT + weeks * CW} y1={TOP + (d + 1) * RH - 1} y2={TOP + (d + 1) * RH - 1} />
        {#if d % 2}<text x="0" y={TOP + (d + 1) * RH - 3}>{name}</text>{/if}
      {/each}
      {#each days as d, i (d.date)}
        {const x = $derived(LEFT + Math.floor(i / 7) * CW)}
        {const base = $derived(TOP + ((i % 7) + 1) * RH - 1)}
        {#if at === i}<rect class="aqui" {x} y={base - RH + 1} width={CW} height={RH} />{/if}
        {#if d.words}
          <rect class="dia" x={x + 7} y={base - tall(d.words)} width={CW - 14} height={tall(d.words)} rx="1.5" />
        {/if}
      {/each}
    </svg>
    <figcaption class="miudo">
      <span class={['numeros', { fraco: at < 0 }]}>{readout(day)}</span>
      {#if best?.words}<span class="fraco">{t('Traço mais alto: {total} palavras, {data}', { total: num(max), data: shortDate(best.date) })}</span>{/if}
    </figcaption>
  </figure>
    <details class="miudo">
      <summary>{t('Ver em tabela')}</summary>
      <div class="tabela">
        <table class="numeros">
          <thead><tr><th scope="col">{t('Semana de')}</th><th scope="col">{t('Palavras')}</th><th scope="col">{t('Dias com uso')}</th></tr></thead>
          <tbody>
            {#each byWeek as w (w.from)}<tr><td>{w.from}</td><td>{num(w.words)}</td><td>{w.active}</td></tr>{/each}
          </tbody>
        </table>
      </div>
    </details>
{/if}

<style>
  svg { display: block; width: 100%; max-width: 44rem; height: auto; touch-action: pan-y; }
  text { font-size: 11px; fill: var(--tinta-3); }
  line { stroke: var(--pauta); }
  .dia { fill: var(--tinta); }
  .aqui { fill: var(--marca); }
  :global([data-tema='dark']) .dia { fill: var(--tinta-2); }
  svg .aqui + .dia { fill: var(--sobre-marca); }
  figcaption { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 0.2rem 1.5rem; margin-top: 0.6rem; }
  details { margin-top: 0.4rem; }
  summary { width: fit-content; cursor: pointer; color: var(--tinta-2); }
  .tabela { max-height: 15rem; overflow: auto; margin-top: 0.5rem; }
  table { border-collapse: collapse; }
  th, td { padding: 0.2rem 1.5rem 0.2rem 0; text-align: right; border-bottom: 1px solid var(--pauta); }
  th:first-child, td:first-child { text-align: left; }
</style>
