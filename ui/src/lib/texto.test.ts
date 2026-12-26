import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parse } from 'svelte/compiler'
import { afterEach, describe, expect, it } from 'vitest'
import en from '../textos/en.json'
import es from '../textos/es.json'
import { n, t, use } from './texto'

const root = join(import.meta.dirname, '..')
const files = readdirSync(root, { recursive: true, encoding: 'utf8' })
  .filter((f) => /\.(svelte|ts)$/.test(f) && !/\.test\.ts$|lib\/texto\.ts$/.test(f))
  .map((f) => ({ name: f, text: readFileSync(join(root, f), 'utf8') }))

const LITERAL = String.raw`'((?:[^'\\]|\\.)*)'`
const unescape = (s: string) => s.replace(/\\(.)/g, '$1')
const keys = new Set<string>()
for (const { text } of files) {
  for (const [, key] of text.matchAll(new RegExp(String.raw`(?<![\w.$])t\(\s*${LITERAL}`, 'g'))) keys.add(unescape(key))
  for (const [, one, many] of text.matchAll(new RegExp(String.raw`(?<![\w.$])n\([^']*?,\s*${LITERAL},\s*${LITERAL}`, 'g'))) keys.add(unescape(one)).add(unescape(many))
  for (const [, key] of text.matchAll(new RegExp(String.raw`<Frase\s+texto=\{${LITERAL}\}`, 'g'))) keys.add(unescape(key))
  for (const [, key] of text.matchAll(/<Frase\s+texto="([^"]*)"/g)) keys.add(key)
}
const gaps = (s: string) => [...new Set(s.match(/\{\w+\}/g))].sort()

describe('traduções', () => {
  afterEach(() => use('pt'))
  for (const [lang, catalog] of Object.entries<Record<string, string>>({ en, es })) {
    it(`${lang}: nada falta, nada sobra e as lacunas são as mesmas`, () => {
      expect([...keys].filter((k) => !catalog[k])).toEqual([])
      expect(Object.keys(catalog).filter((k) => !keys.has(k))).toEqual([])
      expect([...keys].filter((k) => gaps(k).join() !== gaps(catalog[k] ?? k).join())).toEqual([])
    })
  }
  it('preenche uma vez só, e volta ao português sem tradução', () => {
    expect(t('x {a} {b}', { a: '{b}', b: 2 })).toBe('x {b} 2')
    use('en')
    expect(t('sem tradução {a}')).toBe('sem tradução {a}')
    expect(n(1234, '{n} x', '{n} y')).toBe('1,234 y')
    use('fr' as never)
    expect(t('Idioma do Prosa')).not.toBe('Idioma do Prosa')
  })
})

it('não deixa texto visível fora do catálogo', () => {
  const missed: string[] = []
  for (const { name, text } of files) {
    if (!name.endsWith('.svelte')) continue
    // Só texto exibido e atributos de leitura. Ignora classes, ids e dados do backend.
    function visit(node: unknown) {
      if (!node || typeof node !== 'object') return
      if ('type' in node && node.type === 'StyleDirective') return
      if ('type' in node && node.type === 'Attribute' && 'name' in node &&
        !/^(aria-label|title|label|hint|alt|placeholder|text|action|unit)$/.test(String(node.name))) return
      if ('type' in node && node.type === 'Text' && 'data' in node) {
        const value = String(node.data).trim()
        if (/\p{L}/u.test(value) && !['Prosa', 'Esc', 'Ctrl+'].includes(value)) missed.push(name + ': ' + value)
      }
      for (const child of Object.values(node)) visit(child)
    }
    visit(parse(text, { modern: true }).fragment)
  }
  expect(missed).toEqual([])
})
