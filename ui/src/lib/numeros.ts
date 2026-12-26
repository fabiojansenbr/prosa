import { n, t } from './texto'
import type { Stats } from './api'
import { num, span } from './format'

export const PAPERS = {
  dark: { paper: '#121726', ink: '#eeede5', soft: '#bfc4d0', rule: '#2c3448', mark: '#6b4a08', on: '#fff3d6', pen: '#f4ad27' },
  light: { paper: '#f8f9f6', ink: '#182036', soft: '#434b61', rule: '#d6dadf', mark: '#ffd777', on: '#182036', pen: '#eda011' },
}

/** Imagem 1200x630 com os números. Só contagens; nenhum texto ditado entra. */
export async function drawCard(canvas: HTMLCanvasElement, s: Stats, dark: boolean) {
  const [W, H, X] = [1200, 630, 88]
  const c = PAPERS[dark ? 'dark' : 'light']
  const serif = '"Literata Variable", Georgia, serif'
  const sans = '"Atkinson Hyperlegible Next Variable", system-ui, sans-serif'
  await Promise.all([document.fonts.load(`500 100px ${serif}`), document.fonts.load(`400 30px ${sans}`)])
  canvas.width = W
  canvas.height = H
  const g = canvas.getContext('2d')
  if (!g) throw new Error(t('Este sistema não desenha a imagem'))
  const text = (t: string, x: number, y: number, font: string, color: string) => {
    g.font = font
    g.fillStyle = color
    g.fillText(t, x, y, W - 2 * X)
    return g.measureText(t).width
  }
  g.fillStyle = c.paper
  g.fillRect(0, 0, W, H)

  const title = t('Tempo que a fala me poupou')
  g.font = `400 32px ${sans}`
  g.fillStyle = c.mark
  g.fillRect(X - 10, 78, g.measureText(title).width + 20, 46)
  text(title, X, 112, `400 32px ${sans}`, c.on)
  text(span(s.saved_minutes), X - 6, 262, `500 136px ${serif}`, c.ink)
  text(n(s.words, '{n} palavra a {fala} por minuto. Digitando, seriam {teclas}.', '{n} palavras a {fala} por minuto. Digitando, seriam {teclas}.',
    { fala: num(s.avg_wpm), teclas: num(s.typing_wpm) }), X, 322, `400 32px ${sans}`, c.soft)

  // Últimas semanas como uma linha de escrita: um traço por dia sobre a pauta.
  const base = 486
  const days = s.heatmap.slice(-26 * 7)
  const step = (W - 2 * X) / Math.max(1, days.length)
  const max = Math.max(1, ...days.map((d) => d.words))
  g.fillStyle = c.rule
  g.fillRect(X, base, W - 2 * X, 2)
  g.fillStyle = c.ink
  days.forEach((d, i) => {
    if (!d.words) return
    const h = 6 + 104 * Math.sqrt(d.words / max)
    g.beginPath()
    g.roundRect(X + i * step, base - h, step * 0.62, h, 2)
    g.fill()
  })
  g.fillStyle = c.pen
  g.beginPath()
  g.arc(W - X + 4, base + 1, 9, 0, Math.PI * 2)
  g.fill()

  text(n(s.active_days, '{n} dia de uso, sequência atual de {dias}', '{n} dias de uso, sequência atual de {dias}', { dias: num(s.current_streak) }), X, 556, `400 28px ${sans}`, c.soft)
  g.textAlign = 'right'
  text('Prosa', W - X, 556, `600 40px ${serif}`, c.ink)
  g.textAlign = 'left'
}

export const toPng = (canvas: HTMLCanvasElement) =>
  new Promise<Blob>((ok, no) => canvas.toBlob((b) => (b ? ok(b) : no(new Error(t('Não consegui gerar a imagem')))), 'image/png'))
