import { describe, expect, it } from 'vitest'
import { hasCredentials, isExposed, isLoopback } from './address'
import { diff } from './diff'
import { clock, dayLabel, errorText, isoDate, llmWhere, loudness, span, sttWhere, whereText, wordsGoTo } from './format'
import { findLangs, langName, systemLang } from './langs'
import { asText, inline, parse, plain, safeUrl, withoutBold } from './markdown'
import { check, join, mouseKey } from './shortcuts'

const shortcuts = { dictate: ['AltRight'], ask: ['AltRight+Space'], translate: ['AltRight+Shift'], assistant: [], cancel: ['Escape'] }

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
  it('distingue grafias de nomes mesmo quando só muda uma letra', () => {
    const raw = 'send it to sara, not sarah'
    const edits = (after: string) => diff(raw, after).filter((p) => p.kind === 'in' || p.kind === 'out')
    expect(edits('Send it to Sara, not Sarah.')).toEqual([])
    expect(edits('Send it to Sara, not Sara.')).toEqual([
      { kind: 'out', text: 'sarah' }, { kind: 'in', text: 'Sara.' },
    ])
  })
  it('mostra os zeros à esquerda e as mudanças de homófonos', () => {
    expect(diff('order zero zero four two', 'Order 0042.')).toEqual([
      { kind: 'touch', text: 'Order' }, { kind: 'out', text: 'zero zero four two' }, { kind: 'in', text: '0042.' },
    ])
    expect(diff('0042', '42')).toEqual([{ kind: 'out', text: '0042' }, { kind: 'in', text: '42' }])
    expect(diff('there going', "they're going")).toEqual([
      { kind: 'out', text: 'there' }, { kind: 'in', text: "they're" }, { kind: 'same', text: 'going' },
    ])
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

describe('copiar', () => {
  it('a resposta vira texto simples com a estrutura no lugar', () => {
    const md = 'É **Camberra**, *não* Sydney.\n\n### Por quê\n\n* **um**\n* dois\n  1. sub\n\n| a | b |\n|---|---|\n| 1 | **2** |\n\n```\na ** b\n```\n\n[Fonte](https://a.br/x) https://c.br/y'
    expect(asText(md)).toBe(
      'É Camberra, não Sydney.\n\nPor quê\n\n- um\n- dois\n  1. sub\n\na\tb\n1\t2\n\na ** b\n\nFonte (https://a.br/x) https://c.br/y',
    )
  })
  it('no histórico, só o negrito sai e código fica intacto', () => {
    expect(withoutBold('A capital é **Camberra**.\n1. **R$ 612 a mais**: veja `**x**`')).toBe(
      'A capital é Camberra.\n1. R$ 612 a mais: veja `**x**`',
    )
    for (const code of ['x = a**b**c', 'f(*args, **kw)', 'ls *.rs *.toml', 'src/**/x/**', 'def f(**a, **b): pass', '/** nota **/', '2 ** 3 ** 4', '```\n**x**\n```'])
      expect(withoutBold(code)).toBe(code)
  })
})

describe('endereços', () => {
  it('só este computador é local, qualquer que seja o disfarce', () => {
    for (const here of ['http://localhost', ' http://LOCALHOST:9000/v1', 'http://127.0.0.1:9000/v1', 'http://127.8.9.1', 'https://[::1]:8080/x']) expect(isLoopback(here)).toBe(true)
    for (const away of ['', 'localhost:80', 'http://localhost.evil.example/v1', 'http://127.evil.example/v1', 'http://localhost:x@evil.example/v1', 'http://127.0.0.1:9000@evil.example/v1', 'http://192.168.0.7'])
      expect(isLoopback(away)).toBe(false)
  })
  it('acusa usuário, senha e falta de criptografia', () => {
    for (const bad of ['http://localhost:x@evil.example/v1', 'https://ana@a.br', 'http://ana:x@']) expect(hasCredentials(bad)).toBe(true)
    for (const good of ['', 'https://a.br/v1?de=ana@a.br', 'http://localhost:8080']) expect(hasCredentials(good)).toBe(false)
    expect(['http://192.168.0.7:9000', 'http://casa.lan/v1', 'https://a.br', 'http://127.0.0.1', 'nada'].map(isExposed)).toEqual([true, true, false, false, false])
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
    expect(whereText('custom')).toBe('Servidor próprio, em outro computador')
    expect([loudness(0), loudness(1), loudness(0.0001)]).toEqual([0, 1, 0])
  })
  it('destino do texto e do dicionário', () => {
    const llm = (kind: 'ollama' | 'custom' | 'claude_cli', base_url = '') => ({ kind, base_url, model: '', web_search: true })
    const stt = (kind: 'local' | 'groq') => ({
      kind, base_url: '', model: '', languages: [], local_model_path: '', local_device: '', local_idle_minutes: 30,
      local_threads: 0, local_profile: 'balanced' as const, local_adaptive_idle: false,
    })
    expect([llm('ollama'), llm('ollama', 'http://127.evil.example'), llm('custom', 'http://localhost:1/v1'), llm('claude_cli')].map(llmWhere)).toEqual(['local', 'ollama', 'local', 'claude_cli'])
    expect(wordsGoTo({ stt: stt('groq'), llm: llm('claude_cli') })).toContain('Groq e Claude Code')
    expect(wordsGoTo({ stt: stt('local'), llm: llm('ollama') })).toContain('os dois rodam neste computador')
  })
  it('sugere o idioma do sistema', () => {
    expect(['pt', 'pt-BR', 'pt-PT', 'en-US', 'de-DE', 'xx-YY', undefined].map(systemLang)).toEqual(['pt-BR', 'pt-BR', 'pt-PT', 'en-US', 'de', undefined, undefined])
  })
  it('preserva variantes conhecidas e sugere o idioma base para as demais', () => {
    expect(['en-GB', 'en-NZ', 'es-MX', 'es-AR', 'es-419'].map(systemLang)).toEqual(['en-GB', 'en', 'es-MX', 'es', 'es-419'])
  })
  it('idiomas em português, com busca sem acento', () => {
    expect(langName('pt-BR')).toBe('Português (Brasil)')
    expect(langName('código inválido')).toBe('Código inválido')
    expect(findLangs('japones', []).map((l) => l.code)).toEqual(['ja'])
    expect(findLangs('japones', ['ja'])).toEqual([])
  })
})
