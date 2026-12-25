// Markdown vira árvore de dados, e o componente cria só elementos conhecidos. HTML que
// vier na resposta do modelo aparece como texto.
export type Inline =
  | { t: 'text' | 'code'; text: string }
  | { t: 'strong' | 'em' | 'del'; kids: Inline[] }
  | { t: 'link'; href: string; kids: Inline[] }
  | { t: 'br' }

export type Block =
  | { t: 'p'; kids: Inline[] }
  | { t: 'h'; level: number; kids: Inline[] }
  | { t: 'code'; text: string }
  | { t: 'quote'; kids: Block[] }
  | { t: 'list'; ordered: boolean; start: number; items: Block[][] }
  | { t: 'table'; head: Inline[][]; rows: Inline[][][] }
  | { t: 'hr' }

const MAX_DEPTH = 12

/** Só http, https e mailto; qualquer outro esquema vira texto. */
export function safeUrl(raw: string): string | null {
  try {
    const url = new URL(raw)
    return ['http:', 'https:', 'mailto:'].includes(url.protocol) ? url.href : null
  } catch {
    return null
  }
}

const INLINE = new RegExp(
  [
    /\\([\\`*_{}[\]()#+\-.!|~<>])/, // 1 escape
    /(`+)(.+?)\2(?!`)/, // 2, 3 código
    /\[([^\]\n]+)\]\(\s*<?([^\s<>()]*(?:\([^\s()]*\)[^\s<>()]*)*)>?(?:\s+"[^"]*")?\s*\)/, // 4, 5 link
    /\*\*(?=\S)(.+?\S|\S)\*\*(?!\*)/, // 6
    /(?<![\p{L}\p{N}_])__(?=\S)(.+?\S|\S)__(?![\p{L}\p{N}_])/u, // 7
    /\*(?=[^\s*])(.*?[^\s*])\*(?!\*)/, // 8
    /(?<![\p{L}\p{N}_])_(?=[^\s_])(.*?[^\s_]|[^\s_])_(?![\p{L}\p{N}_])/u, // 9
    /~~(?=\S)(.+?)~~/, // 10
    /(https?:\/\/[^\s<>"]+[^\s<>".,;:!?)\]'])/, // 11
    /( {2,}\n|\\\n)/, // 12
  ]
    .map((r) => r.source)
    .join('|'),
  'su',
)

export function inline(src: string, depth = 0): Inline[] {
  const out: Inline[] = []
  const text = (s: string) => {
    const last = out.at(-1)
    if (!s) return
    if (last?.t === 'text') last.text += s
    else out.push({ t: 'text', text: s })
  }
  while (src) {
    const m = depth < MAX_DEPTH ? INLINE.exec(src) : null
    if (!m) {
      text(src)
      break
    }
    text(src.slice(0, m.index))
    src = src.slice(m.index + m[0].length)
    const kids = (s: string) => inline(s, depth + 1)
    if (m[1]) text(m[1])
    else if (m[2]) out.push({ t: 'code', text: m[3].trim() || m[3] })
    else if (m[4]) {
      const href = safeUrl(m[5])
      if (href) out.push({ t: 'link', href, kids: kids(m[4]) })
      else text(m[4])
    } else if (m[6] ?? m[7]) out.push({ t: 'strong', kids: kids(m[6] ?? m[7]) })
    else if (m[8] ?? m[9]) out.push({ t: 'em', kids: kids(m[8] ?? m[9]) })
    else if (m[10]) out.push({ t: 'del', kids: kids(m[10]) })
    else if (m[11]) {
      const href = safeUrl(m[11])
      if (href) out.push({ t: 'link', href, kids: [{ t: 'text', text: m[11] }] })
      else text(m[11])
    } else out.push({ t: 'br' })
  }
  return out
}

const FENCE = /^ {0,3}(`{3,}|~{3,})/
const HEADING = /^ {0,3}(#{1,6})\s+(.*?)\s*#*\s*$/
const RULE = /^ {0,3}([-*_])(\s*\1){2,}\s*$/
const QUOTE = /^ {0,3}> ?/
const ITEM = /^( {0,3})([-*+]|\d{1,9}[.)])(\s+|$)/
const DIVIDER = /^ {0,3}\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/

const cells = (line: string) =>
  line
    .trim()
    .replace(/^\||(?<!\\)\|$/g, '')
    .split(/(?<!\\)\|/)
    .map((c) => inline(c.trim().replace(/\\\|/g, '|')))

export function parse(src: string): Block[] {
  return blocks(src.replace(/\r\n?/g, '\n').replace(/\t/g, '    ').split('\n'), 0)
}

/** Sem as marcas, numa linha só: para os resumos das listas. */
export function plain(src: string): string {
  const inlines = (kids: Inline[]): string =>
    kids.map((k) => (k.t === 'br' ? ' ' : 'kids' in k ? inlines(k.kids) : k.text)).join('')
  const walk = (list: Block[]): string[] =>
    list.flatMap((b) => {
      if (b.t === 'p' || b.t === 'h') return [inlines(b.kids)]
      if (b.t === 'code') return [b.text]
      if (b.t === 'quote') return walk(b.kids)
      if (b.t === 'list') return b.items.flatMap(walk)
      return b.t === 'table' ? [b.head, ...b.rows].map((r) => r.map(inlines).join(', ')) : []
    })
  return walk(parse(src)).join(' ').replace(/\s+/g, ' ').trim()
}

/** Texto simples com a estrutura no lugar, para colar onde Markdown não vale nada. */
export function asText(src: string): string {
  const inlines = (kids: Inline[]): string =>
    kids
      .map((k) => {
        if (k.t === 'br') return '\n'
        if (!('kids' in k)) return k.text
        const label = inlines(k.kids)
        return k.t !== 'link' || label === k.href || `mailto:${label}` === k.href ? label : `${label} (${k.href})`
      })
      .join('')
  const one = (b: Block): string => {
    if (b.t === 'p' || b.t === 'h') return inlines(b.kids)
    if (b.t === 'code') return b.text
    if (b.t === 'quote') return all(b.kids)
    if (b.t === 'table') return [b.head, ...b.rows].map((r) => r.map(inlines).join('\t')).join('\n')
    if (b.t === 'hr') return ''
    const item = (kids: Block[], i: number) => {
      const mark = b.ordered ? `${b.start + i}. ` : '- '
      return mark + all(kids, '\n').replace(/\n(?=.)/g, `\n${' '.repeat(mark.length)}`)
    }
    return b.items.map(item).join('\n')
  }
  const all = (list: Block[], gap = '\n\n') => list.map(one).filter(Boolean).join(gap)
  return all(parse(src))
}

/**
 * Tira só os asteriscos de negrito. É para os textos de "Perguntar" do histórico, que tanto podem ser
 * resposta em Markdown quanto código que foi colado: `a**b`, `src/**` e o que está entre crases não
 * mudam. O itálico fica: `*nome*` também é um padrão de arquivo.
 */
export const withoutBold = (src: string) =>
  src.replace(
    /(`+)[^`](?:[\s\S]*?[^`])?\1(?!`)|(?<![\p{L}\p{N}*\\/])\*\*(?=[^\s*/])([^*\n]*[^\s*\\/])\*\*(?![\p{L}\p{N}*/])/gu,
    (whole, _ticks, text) => text ?? whole,
  )

function blocks(lines: string[], depth: number): Block[] {
  const out: Block[] = []
  if (depth > MAX_DEPTH) return [{ t: 'p', kids: [{ t: 'text', text: lines.join('\n') }] }]
  let i = 0
  const isTable = (n: number) => lines[n].includes('|') && lines[n + 1]?.includes('-') && DIVIDER.test(lines[n + 1])
  const breaks = (l: string) => !l.trim() || FENCE.test(l) || HEADING.test(l) || RULE.test(l) || QUOTE.test(l) || ITEM.test(l)

  while (i < lines.length) {
    const line = lines[i]
    let m: RegExpExecArray | null
    if (!line.trim()) i++
    else if ((m = FENCE.exec(line))) {
      const body: string[] = []
      for (i++; i < lines.length && !lines[i].trim().startsWith(m[1]); i++) body.push(lines[i])
      i++
      out.push({ t: 'code', text: body.join('\n') })
    } else if ((m = HEADING.exec(line))) {
      out.push({ t: 'h', level: m[1].length, kids: inline(m[2]) })
      i++
    } else if (RULE.test(line)) {
      out.push({ t: 'hr' })
      i++
    } else if (QUOTE.test(line)) {
      const body: string[] = []
      while (i < lines.length && lines[i].trim() && (QUOTE.test(lines[i]) || !breaks(lines[i])))
        body.push(lines[i++].replace(QUOTE, ''))
      out.push({ t: 'quote', kids: blocks(body, depth + 1) })
    } else if ((m = ITEM.exec(line))) {
      const ordered = /\d/.test(m[2])
      const list: Block & { t: 'list' } = { t: 'list', ordered, start: ordered ? parseInt(m[2]) : 1, items: [] }
      while (i < lines.length && (m = ITEM.exec(lines[i])) && /\d/.test(m[2]) === ordered && !RULE.test(lines[i])) {
        const pad = m[0].trimEnd().length + 1
        const body = [lines[i++].slice(m[0].length)]
        while (i < lines.length) {
          const indent = lines[i].search(/\S/)
          if (indent < 0) {
            const next = lines.slice(i).find((l) => l.trim())
            if (!next || next.search(/\S/) < 2) break
          } else if (indent < 2 && breaks(lines[i])) break
          body.push(lines[i++].replace(new RegExp(`^ {0,${pad}}`), ''))
        }
        list.items.push(blocks(body, depth + 1))
        const after = lines.slice(i).findIndex((l) => l.trim())
        if (after > 0 && ITEM.test(lines[i + after])) i += after
      }
      out.push(list)
    } else if (isTable(i)) {
      const head = cells(line)
      const rows: Inline[][][] = []
      for (i += 2; i < lines.length && lines[i].includes('|'); i++) {
        const row = cells(lines[i])
        rows.push(head.map((_, c) => row[c] ?? []))
      }
      out.push({ t: 'table', head, rows })
    } else {
      const body = [line.trimStart()]
      for (i++; i < lines.length && !breaks(lines[i]) && !isTable(i); i++) body.push(lines[i].trimStart())
      out.push({ t: 'p', kids: inline(body.join('\n')) })
    }
  }
  return out
}
