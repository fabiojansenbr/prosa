<script lang="ts">
  import { locale, n, t } from '../lib/texto'
  import type { Stats } from '../lib/api'
  import { isoDate, num, shortDate } from '../lib/format'

  let { days: all }: { days: Stats['heatmap'] } = $props()
  const [YEAR, LEFT, TOP] = [53, 30, 17]

  let width = $state(0)
  let at = $state(-1)
  // Em janela estreita saem as semanas mais antigas, em vez de tudo encolher até ficar ilegível.
  const fit = $derived(width ? Math.min(YEAR, Math.max(8, Math.floor((width - LEFT) / 9))) : YEAR)
  /** Lado do quadrado com o vão. */
  const side = $derived(Math.min(13, ((width || 640) - LEFT) / fit))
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
  // Quatro faixas com o mesmo tanto de dias, para um dia fora do comum não apagar os outros.
  const steps = $derived.by(() => {
    const used = days.map((d) => d.words).filter(Boolean).sort((a, b) => a - b)
    return [0.25, 0.5, 0.75].map((q) => used[Math.floor(q * (used.length - 1))])
  })
  const level = (words: number) => (!words ? 0 : words === max ? 4 : 1 + steps.filter((s) => words > s).length)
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
    const w = Math.floor((e.clientX - box.left - LEFT) / side)
    const d = Math.floor((e.clientY - box.top - TOP) / side)
    const i = w * 7 + d
    at = w >= 0 && d >= 0 && d < 7 && i < days.length ? i : -1
  }
</script>

{#if day}
  <figure bind:clientWidth={width}>
    <svg width={LEFT + weeks * side} height={TOP + 7 * side} role="slider" tabindex="0"
      aria-label={t('Atividade por dia, últimas {semanas} semanas. Use as setas.', { semanas: weeks })} aria-valuemin="0" aria-valuemax={days.length - 1}
      aria-valuenow={at < 0 ? days.length - 1 : at} aria-valuetext={readout(day)}
      onkeydown={key} onpointermove={point} onpointerleave={() => (at = -1)}>
      {#each months as m (m.w)}<text x={LEFT + m.w * side} y="10">{m.name}</text>{/each}
      {#each weekdays as name, d (name)}
        {#if d % 2}<text x="0" y={TOP + (d + 0.5) * side + 3}>{name}</text>{/if}
      {/each}
      {#each days as d, i (d.date)}
        <rect class={{ aqui: at === i }} data-nivel={level(d.words)} x={LEFT + Math.floor(i / 7) * side} y={TOP + (i % 7) * side}
          width={side - 2} height={side - 2} rx="2" />
      {/each}
    </svg>
    <figcaption class="miudo">
      <span class={['numeros', { fraco: at < 0 }]}>{readout(day)}</span>
      <span class="legenda fraco" aria-hidden="true">{t('Menos')} {#each [0, 1, 2, 3, 4] as l (l)}<svg width="10" height="10"><rect data-nivel={l} width="10" height="10" rx="2" /></svg>{/each} {t('Mais')}</span>
      {#if best?.words}<span class="melhor fraco">{t('Melhor dia: {total} palavras, {data}', { total: num(max), data: shortDate(best.date) })}</span>{/if}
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
  svg { display: block; max-width: 100%; touch-action: pan-y; }
  text { font-size: 11px; fill: var(--tinta-3); }
  rect { fill: var(--mapa-0); }
  [data-nivel='1'] { fill: var(--mapa-1); }
  [data-nivel='2'] { fill: var(--mapa-2); }
  [data-nivel='3'] { fill: var(--mapa-3); }
  [data-nivel='4'] { fill: var(--mapa-4); }
  .aqui { stroke: var(--tinta); stroke-width: 1.5; }
  .legenda { display: inline-flex; align-items: center; gap: 0.25rem; }
  .melhor { flex-basis: 100%; }
  figcaption { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 0.2rem 1.5rem; margin-top: 0.6rem; }
  details { margin-top: 0.4rem; }
  summary { width: fit-content; cursor: pointer; color: var(--tinta-2); }
  .tabela { max-height: 15rem; overflow: auto; margin-top: 0.5rem; }
  table { border-collapse: collapse; }
  th, td { padding: 0.2rem 1.5rem 0.2rem 0; text-align: right; border-bottom: 1px solid var(--pauta); }
  th:first-child, td:first-child { text-align: left; }
</style>
