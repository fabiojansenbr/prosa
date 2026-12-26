/** Cores cruas do tema do sistema, como o Omarchy as nomeia. */
export type SystemTheme = { mode: 'light' | 'dark'; colors: Record<string, string> }
type Rgb = [number, number, number]

const parse = (hex?: string): Rgb | null => {
  const m = /^#([0-9a-f]{6})$/i.exec(hex ?? '')
  return m ? [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16)) as Rgb : null
}
const hex = (c: Rgb) => '#' + c.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')
const mix = (a: Rgb, b: Rgb, t: number) => a.map((v, i) => Math.round(v + (b[i] - v) * t)) as Rgb
const luminance = (c: Rgb) => {
  const [r, g, b] = c.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const ratio = (a: Rgb, b: Rgb) => {
  const [x, y] = [luminance(a), luminance(b)]
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}
export const contrast = (a: string, b: string) => ratio(parse(a)!, parse(b)!)

const BLACK: Rgb = [0, 0, 0]
const WHITE: Rgb = [255, 255, 255]

/** Aproxima a cor do preto ou do branco só o necessário para se ler sobre todos os fundos. */
const readable = (color: Rgb, grounds: Rgb[], min: number) => {
  const worst = (c: Rgb) => Math.min(...grounds.map((g) => ratio(c, g)))
  const end = worst(WHITE) > worst(BLACK) ? WHITE : BLACK
  for (let t = 0; t < 1; t += 0.05) if (worst(mix(color, end, t)) >= min) return mix(color, end, t)
  return end
}

/** Variáveis de estilo.css a partir do tema; `null` se faltar o básico, e valem as cores do Prosa. */
export function palette({ mode, colors }: SystemTheme): Record<string, string> | null {
  const get = (...names: string[]) => names.map((n) => parse(colors[n])).find(Boolean) ?? null
  const paper = get('background')
  const ink = get('foreground')
  const accent = get('accent', 'blue')
  if (!paper || !ink || !accent) return null
  const sheet = mix(paper, mode === 'dark' ? WHITE : BLACK, 0.04)
  const grounds = [paper, sheet]
  const text = readable(ink, grounds, 7)
  const mark = mix(paper, accent, 0.32)
  const strong = readable(accent, grounds, 3)
  const vars: Record<string, Rgb> = {
    papel: paper,
    folha: sheet,
    tinta: text,
    'tinta-2': readable(mix(text, paper, 0.18), grounds, 5.5),
    'tinta-3': readable(mix(text, paper, 0.36), grounds, 4.5),
    pauta: mix(paper, text, 0.16),
    borda: readable(mix(paper, text, 0.4), grounds, 3),
    marca: mark,
    'sobre-marca': readable(text, [mark], 4.5),
    acafrao: strong,
    'acafrao-texto': readable(accent, grounds, 4.5),
    erro: readable(get('red') ?? [200, 50, 40], grounds, 4.5),
    certo: readable(get('green') ?? [40, 130, 80], grounds, 4.5),
    pino: readable(accent, [text], 3),
    foco: strong,
    'mapa-0': mix(paper, text, 0.09),
    'mapa-1': mix(paper, strong, 0.34),
    'mapa-2': mix(paper, strong, 0.65),
    'mapa-3': strong,
    'mapa-4': mix(strong, text, 0.45),
  }
  return Object.fromEntries(Object.entries(vars).map(([k, v]) => [`--${k}`, hex(v)]))
}

/** O mesmo `--papel` de `.capsula`, em Faixa.svelte. */
export const CAPSULE = '#0e0e14'

/** As cores de cada modo no brilho e na cápsula; as mesmas de `glow::colors`, em Rust. */
export function modeColors(theme: Record<string, string> | null, mode: 'dictate' | 'ask' | 'translate'): [string, string] {
  // Sobre a cápsula, que é sempre escura, as cores de um tema claro podem sumir.
  const pick = (names: string[], own: string) => hex(readable((names.map((n) => parse(theme?.[n])).find(Boolean) ?? parse(own))!, [parse(CAPSULE)!], 4.5))
  if (mode === 'ask') return [pick(['green', 'color2'], '#46c08a'), pick(['cyan', 'color6'], '#3aa5d8')]
  if (mode === 'translate') return [pick(['orange', 'yellow', 'color3'], '#ff8f3f'), pick(['red', 'color1'], '#e2557b')]
  return [pick(['accent', 'blue', 'color4'], '#f4ad27'), pick(['magenta', 'purple', 'color5'], '#ff7a59')]
}
