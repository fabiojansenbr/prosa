export interface Piece { kind: 'same' | 'touch' | 'out' | 'in'; text: string }

const MAX_CELLS = 4_000_000

/** Sem caixa nem pontuação; palavra feita só de sinais continua como está. */
const bare = (w: string) => w.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '') || w

/**
 * Diferença por palavra, como marcas de revisão. `touch` é a mesma palavra com outra caixa
 * ou pontuação, já na forma final. Junta trechos vizinhos do mesmo tipo.
 */
export function diff(before: string, after: string): Piece[] {
  const [a, b] = [before, after].map((t) => t.split(/\s+/).filter(Boolean))
  const [p, q] = [a.map(bare), b.map(bare)]
  const out: Piece[] = []
  const push = (kind: Piece['kind'], words: string[]) => {
    if (!words.length) return
    const last = out.at(-1)
    if (last?.kind === kind) last.text += ' ' + words.join(' ')
    else out.push({ kind, text: words.join(' ') })
  }

  const keep = (i: number, j: number) => push(a[i] === b[j] ? 'same' : 'touch', [b[j]])

  let start = 0
  while (start < a.length && start < b.length && p[start] === q[start]) start++
  let end = 0
  while (end < a.length - start && end < b.length - start && p[a.length - 1 - end] === q[b.length - 1 - end]) end++
  for (let i = 0; i < start; i++) keep(i, i)

  const x = a.slice(start, a.length - end)
  const y = b.slice(start, b.length - end)
  if (x.length * y.length > MAX_CELLS) {
    push('out', x)
    push('in', y)
  } else {
    const w = y.length + 1
    const lcs = new Uint32Array((x.length + 1) * w)
    for (let i = x.length - 1; i >= 0; i--)
      for (let j = y.length - 1; j >= 0; j--)
        lcs[i * w + j] = p[start + i] === q[start + j] ? lcs[(i + 1) * w + j + 1] + 1 : Math.max(lcs[(i + 1) * w + j], lcs[i * w + j + 1])
    let [i, j] = [0, 0]
    while (i < x.length || j < y.length) {
      if (i < x.length && j < y.length && p[start + i] === q[start + j]) keep(start + i++, start + j++)
      else if (i < x.length && (j === y.length || lcs[(i + 1) * w + j] >= lcs[i * w + j + 1])) push('out', [x[i++]])
      else push('in', [y[j++]])
    }
  }
  for (let i = end; i > 0; i--) keep(a.length - i, b.length - i)
  return out
}
