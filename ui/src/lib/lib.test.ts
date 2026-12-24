import { describe, expect, it } from 'vitest'
import { diff } from './diff'
import { clock, dayLabel, errorText, isoDate, loudness, span, sttWhere, whereText } from './format'
import { findLangs, langName } from './langs'
import { inline, parse, plain, safeUrl } from './markdown'
import { check, join, mouseKey } from './shortcuts'

const shortcuts = { dictate: ['AltRight'], ask: ['AltRight+Space'], translate: ['AltRight+Shift'], cancel: ['Escape'] }

describe('atalhos', () => {
  it('normaliza ordem, apelidos e letras soltas', () => {
    expect(join(['Space', 'Fn'])).toBe('Fn+Space')
    expect(check(' super + h ', 'dictate', shortcuts)).toEqual({ combo: 'Meta+KeyH' })
    expect(check('Mouse4', 'ask', shortcuts)).toEqual({ combo: 'Mouse4' })
    expect(check('F9', 'dictate', shortcuts)).toEqual({ combo: 'F9' })
  })
  it('recusa o que o Rust também recusaria', () => {
    for (const bad of ['Space', 'Shift+KeyA', 'Shift+Enter']) expect(check(bad, 'dictate', shortcuts)).toHaveProperty('error')
    expect(check('Ctrl+Nada', 'dictate', shortcuts)).toEqual({ error: 'Não conheço a tecla “Nada”.' })
    expect(check('Ctrl+', 'dictate', shortcuts)).toEqual({ error: 'Falta uma tecla.' })
  })
  it('recusa repetição na mesma função e em outra, em qualquer ordem', () => {
    expect(check('altgr', 'dictate', shortcuts)).toEqual({ error: 'Esse atalho já está aqui.' })
    expect(check('Space+AltRight', 'translate', shortcuts)).toEqual({ error: 'Já é o atalho de perguntar.' })
  })
  it('ignora os botões esquerdo e direito', () => {
    expect([0, 1, 2, 3, 4].map(mouseKey)).toEqual([undefined, 'Mouse3', undefined, 'Mouse4', 'Mouse5'])
  })
})

describe('diferenças', () => {
  const rebuild = (kind: 'in' | 'out', a: string, b: string) =>
    diff(a, b).filter((p) => p.kind !== kind).map((p) => p.text).join(' ')
  it('marca cortes e inserções', () => {
    expect(diff('então é a reunião é quinta não sexta', 'A reunião é sexta')).toEqual([
      { kind: 'out', text: 'então é' }, { kind: 'touch', text: 'A' }, { kind: 'same', text: 'reunião é' },
      { kind: 'out', text: 'quinta não' }, { kind: 'same', text: 'sexta' },
    ])
    expect(diff('oi marina', 'Oi, Marina.')).toEqual([{ kind: 'touch', text: 'Oi, Marina.' }])
    expect(diff('a - b', 'a + b')).toContainEqual({ kind: 'in', text: '+' })
    expect(diff('a b c', 'a c')).toEqual([{ kind: 'same', text: 'a' }, { kind: 'out', text: 'b' }, { kind: 'same', text: 'c' }])
  })
  it('sempre permite reconstruir os dois textos', () => {
    for (const [a, b] of [['', 'x y'], ['x y', ''], ['a b a b', 'b a b a c'], ['um dois três', 'três dois um'], ['', '']]) {
      expect(rebuild('in', a, b)).toBe(a)
      expect(rebuild('out', a, b)).toBe(b)
    }
  })
  it('texto enorme não trava', () => {
    const a = Array.from({ length: 5000 }, (_, i) => `a${i}`).join(' ')
    const b = Array.from({ length: 5000 }, (_, i) => `b${i}`).join(' ')
    expect(diff(a, b)).toHaveLength(2)
  })
})

describe('markdown', () => {
  it('resumo sem as marcas', () => {
    expect(plain('## Capital\n\nÉ **Camberra**, [veja](https://a.br).\n\n- Não é Sydney\n- Desde `1908`\n\n| a | b |\n|---|---|\n| 1 | 2 |')).toBe(
      'Capital É Camberra, veja. Não é Sydney Desde 1908 a, b 1, 2',
    )
  })
  it('HTML da resposta é texto', () => {
    expect(parse('<img src=x onerror=alert(1)>')).toEqual([
      { t: 'p', kids: [{ t: 'text', text: '<img src=x onerror=alert(1)>' }] },
    ])
  })
  it('só aceita links seguros', () => {
    for (const bad of ['javascript:alert(1)', 'data:text/html,x', 'file:///etc/passwd', '/relativo', ' java\nscript:x'])
      expect(safeUrl(bad)).toBeNull()
    expect(inline('[x](javascript:alert(1))')).toEqual([{ t: 'text', text: 'x' }])
    expect(inline('veja https://exemplo.com/a.')).toEqual([
      { t: 'text', text: 'veja ' },
      { t: 'link', href: 'https://exemplo.com/a', kids: [{ t: 'text', text: 'https://exemplo.com/a' }] },
      { t: 'text', text: '.' },
    ])
    expect(inline('[w](https://pt.wikipedia.org/wiki/Prosa_(g%C3%AAnero))')[0]).toMatchObject({
      t: 'link', href: 'https://pt.wikipedia.org/wiki/Prosa_(g%C3%AAnero)',
    })
  })
  it('ênfase sem comer nome_com_sublinhado nem conta', () => {
    expect(inline('**forte** e *leve*')).toEqual([
      { t: 'strong', kids: [{ t: 'text', text: 'forte' }] },
      { t: 'text', text: ' e ' },
      { t: 'em', kids: [{ t: 'text', text: 'leve' }] },
    ])
    expect(inline('nome_com_traço e 2 * 3 * 4')).toEqual([{ t: 'text', text: 'nome_com_traço e 2 * 3 * 4' }])
    expect(inline('`a **b**`')).toEqual([{ t: 'code', text: 'a **b**' }])
  })
  it('listas aninhadas, blocos de código e tabelas', () => {
    const [list] = parse('1. um\n   - sub\n2. dois\n')
    expect(list).toMatchObject({ t: 'list', ordered: true, start: 1 })
    expect(list.t === 'list' && list.items.length).toBe(2)
    expect(list.t === 'list' && list.items[0][1]).toMatchObject({ t: 'list', ordered: false })
    expect(parse('```rs\nfn a() {}\n# não é título\n```')).toEqual([{ t: 'code', text: 'fn a() {}\n# não é título' }])
    expect(parse('```\nsem fim')).toEqual([{ t: 'code', text: 'sem fim' }])
    const [table] = parse('| a | b |\n|---|---|\n| 1 |')
    expect(table.t === 'table' && table.rows[0]).toEqual([[{ t: 'text', text: '1' }], []])
  })
  it('entrada hostil termina rápido', () => {
    const t = performance.now()
    parse('>'.repeat(20_000))
    parse('*a '.repeat(3_000))
    parse('['.repeat(5_000))
    parse('- '.repeat(5_000))
    expect(performance.now() - t).toBeLessThan(2_000)
  })
})

describe('textos', () => {
  it('formata tempo', () => {
    expect([clock(0), clock(62_900), clock(3_661_000), clock(-5)]).toEqual(['0:00', '1:02', '1:01:01', '0:00'])
    expect([span(0.4), span(59.6), span(194.3)]).toEqual(['0 min', '1 h', '3 h 14 min'])
  })
  it('dias relativos usam a meia-noite local', () => {
    const now = new Date(2026, 11, 24, 0, 30).getTime()
    expect(dayLabel(now - 3_600_000, now)).toBe('Ontem')
    expect(dayLabel(now, now)).toBe('Hoje')
    expect(isoDate('2026-12-24').getDate()).toBe(24)
  })
  it('explica os erros do Rust', () => {
    expect(errorText({ kind: 'no_speech' })).toBe('Não ouvi nenhuma fala')
    expect(errorText({ kind: 'provider', detail: { provider: 'Groq', message: '500' } })).toBe('Groq respondeu com erro: 500')
    expect(errorText(undefined)).toBe('Algo deu errado. Tente de novo.')
  })
  it('destino do áudio e volume', () => {
    expect(whereText('local')).toBe('neste computador')
    expect(['http://127.0.0.1:9000/v1', 'http://localhost', 'http://localhost.evil.com'].map((base_url) => sttWhere({ kind: 'custom', base_url }))).toEqual(['local', 'local', 'custom'])
    expect(whereText('eleven_labs')).toBe('ElevenLabs, na nuvem')
    expect([loudness(0), loudness(1), loudness(0.0001)]).toEqual([0, 1, 0])
  })
  it('idiomas em português, com busca sem acento', () => {
    expect(langName('pt-BR')).toBe('Português (Brasil)')
    expect(langName('código inválido')).toBe('Código inválido')
    expect(findLangs('japones', []).map((l) => l.code)).toEqual(['ja'])
    expect(findLangs('japones', ['ja'])).toEqual([])
  })
})
