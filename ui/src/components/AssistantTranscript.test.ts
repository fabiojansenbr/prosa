import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { render } from 'svelte/server'
import type { Config } from '../lib/api'
import { withTranslations, type Content } from '../lib/assistant'
import AssistantTranscript, { atEnd, remember, remembered } from './AssistantTranscript.svelte'

// A página lê a sessão do Rust. Aqui ela é de mentira, para conferir o que a página entrega ao componente.
const fake = vi.hoisted(() => ({ status: undefined as unknown, content: undefined as unknown }))
vi.mock('../lib/assistente.svelte', () => ({
  Assistant: class {
    status = fake.status as { phase: string }
    content = fake.content
    failure = ''
    label = 'Ouvindo'
    paused = this.status.phase === 'paused'
    active = true
    act() {}
    watch() { return () => {} }
  },
}))

const said = (text: string) => ({ lang: 'pt-BR', at: 0, text })
// Fora de ordem, como o Rust nunca manda mas a spec permite: 0:09, 0:01, 0:05 (pausa), 0:07, 0:09.
const content: Content = {
  summary: '', warning: '', writing: false, notes: [],
  lines: [
    { at: 9000, kind: 'mic', text: 'Yes' },
    { at: 1000, kind: 'system', text: 'Hi' },
    { at: 5000, kind: 'pause', text: 'Pausa' },
    { at: 7000, kind: 'system', text: 'Wait' },
    { at: 9000, kind: 'system', text: 'Sure' },
  ],
  translations: { 0: said('Sim'), 1: said('Olá') },
  speakers: { 3: 2 }, names: { 2: 'Equipe' },
}
const lines = withTranslations(content)
const untranslated = withTranslations({ ...content, translations: {} })

// Quatro falas seguidas sem tradução: a tradução não acompanha a fala.
const behind = withTranslations({
  ...content,
  lines: ['One', 'Two', 'Three', 'Four', 'Five'].map((text, i) => ({ at: (i + 1) * 1000, kind: 'system' as const, text })),
  translations: { 0: said('Um') }, speakers: {}, names: {},
})

type Props = { lines: typeof lines; partial?: string; target?: string; listening?: boolean; consult?: (text: string) => void }
const page = ({ lines, partial = '', target = '', listening = true, consult }: Props) =>
  render(AssistantTranscript, { props: { lines, partial, target, listening, consult } }).body

const text = (html: string | undefined) => html?.replace(/<[^>]*>/g, '').trim()
const part = (html: string, name: string) => html.match(new RegExp(`<(\\w+) class="(${name}(?: [^"]*)?)"([^>]*)>(.*?)</\\1>`, 's'))
const hidden = (attributes: string | undefined) => /visibility:\s*hidden/.test(attributes ?? '')
/** O cartão em duas partes: o histórico e o palco. */
const cut = (body: string) => body.split(/(?=<\w+ class="palco[ "])/)
/** Cada fala do histórico, na ordem do DOM. */
function rows(body: string) {
  return cut(body)[0].split(/(?=<div class="fala[ "])/).slice(1).map((html) => ({
    time: text(part(html, 'hora')?.[4]),
    origin: text(part(html, 'origem')?.[4]),
    main: text(part(html, 'principal')?.[4]),
    mainLang: part(html, 'principal')?.[3].match(/lang="([^"]*)"/)?.[1],
    waiting: /class="principal espera[ "]/.test(html),
    second: text(part(html, 'secundario')?.[4]),
    secondLang: part(html, 'secundario')?.[3].match(/lang="([^"]*)"/)?.[1],
    consult: html.includes('Consultar'),
  }))
}
/** O palco: a frase atual, o aviso de tradução e o que está sendo dito. */
function stage(body: string) {
  const html = cut(body)[1] ?? ''
  const phrase = part(html, 'frase')
  return {
    phrase: text(phrase?.[4]),
    lang: phrase?.[3].match(/lang="([^"]*)"/)?.[1],
    waiting: phrase?.[2].split(' ').includes('espera'),
    title: text(part(html, 'titulo')?.[4]),
    status: text(part(html, 'status')?.[4]),
    translating: part(html, 'status') ? !hidden(part(html, 'status')?.[3]) : undefined,
    label: text(part(html, 'rotulo')?.[4]),
    hearing: part(html, 'rotulo') ? !hidden(part(html, 'rotulo')?.[3]) : undefined,
    heard: text(part(html, 'cauda')?.[4]),
    consult: html.includes('Consultar'),
  }
}
const pressed = (body: string, label: string) => body.match(new RegExp(`<button[^>]*aria-pressed="(true|false)"[^>]*>${label}</button>`))?.[1]

let kept: Map<string, string>
beforeEach(() => {
  kept = new Map()
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
    removeItem: (key: string) => void kept.delete(key),
  })
})
afterEach(() => vi.unstubAllGlobals())

describe('histórico', () => {
  it('lista do mais antigo para o mais novo, e a última fala fica no palco', () => {
    const body = page({ lines })
    const list = rows(body)
    expect(list.map((r) => r.time)).toEqual(['0:01', '0:05', '0:07', '0:09'])
    expect(list.map((r) => r.second ?? r.main)).toEqual(['Hi', 'Pausa', 'Wait', 'Yes'])
    // No empate de horário vale a ordem recebida: "Sure" veio depois de "Yes".
    expect(stage(body).phrase).toBe('Sure')
  })

  it('a frase em andamento não entra na lista: corre em Ouvindo', () => {
    const body = page({ lines, partial: 'And then' })
    expect(rows(body)).toHaveLength(4)
    expect(body).not.toContain('andamento')
    expect(cut(body)[0]).not.toContain('And then')
    expect(stage(body).heard).toBe('And then')
  })

  it('desenha o cartão com o título e, sem falas, avisa', () => {
    const empty = page({ lines: [] })
    expect(empty).toMatch(/^(?:<!--.*?-->)*<article[^>]*>.*<h2[^>]*>Transcrição<\/h2>.*<\/article>(?:<!--.*?-->)*$/s)
    expect(cut(empty)[0]).toContain('Ainda não há falas confirmadas.')
    expect(rows(empty)).toEqual([])
    expect(stage(empty)).toMatchObject({ phrase: '', heard: '', title: 'Agora' })
    const speaking = page({ lines: [], partial: 'Hello' })
    expect(speaking).not.toContain('Ainda não há falas confirmadas.')
    expect(rows(speaking)).toEqual([])
    expect(stage(speaking).heard).toBe('Hello')
    expect(page({ lines })).not.toContain('Ainda não há falas confirmadas.')
    // Uma fala só: ela está no palco e o histórico fica vazio, sem o aviso.
    const one = page({ lines: lines.slice(1, 2) })
    expect(rows(one)).toEqual([])
    expect(stage(one).phrase).toBe('Olá')
    expect(one).not.toContain('Ainda não há falas confirmadas.')
  })
})

describe('palco', () => {
  it('mostra a tradução da fala atual, no idioma dela, e o que ainda espera corre em Ouvindo', () => {
    const body = page({ lines, partial: 'And then', target: 'pt-BR' })
    // "Yes" é a última fala traduzida; "Sure" ainda espera.
    expect(stage(body)).toMatchObject({ phrase: 'Sim', lang: 'pt-BR', waiting: false, heard: 'Sure And then' })
    expect(rows(body).map((r) => r.second ?? r.main)).toEqual(['Hi', 'Pausa', 'Wait'])
    expect(cut(body)[1]).not.toContain('Yes')
  })

  it('o idioma da frase é o da tradução, não o da sessão', () => {
    const spanish = lines.map((line) => line.translation ? { ...line, translation: { ...line.translation, lang: 'es' } } : line)
    expect(stage(page({ lines: spanish }))).toMatchObject({ phrase: 'Sure', lang: undefined })
    expect(stage(page({ lines: spanish.slice(0, 1) }))).toMatchObject({ phrase: 'Sim', lang: 'es' })
  })

  it('com a tradução atrasada mostra o original da fala mais antiga sem tradução, em espera', () => {
    const body = page({ lines: behind, target: 'pt-BR' })
    expect(stage(body)).toMatchObject({ phrase: 'Two', lang: undefined, waiting: true, heard: 'Three Four Five' })
    expect(rows(body).map((r) => r.main)).toEqual(['Um'])
    // Sem idioma de destino a última fala não espera nada.
    expect(stage(page({ lines: behind }))).toMatchObject({ phrase: 'Five', waiting: false, heard: '' })
  })

  it('com a chave no original, a fala atual é a última e aparece no original', () => {
    remember('original')
    const body = page({ lines, partial: 'And then', target: 'pt-BR' })
    expect(stage(body)).toMatchObject({ phrase: 'Sure', lang: undefined, waiting: false, heard: 'And then' })
    expect(stage(page({ lines: lines.slice(0, 1), target: 'pt-BR' }))).toMatchObject({ phrase: 'Yes', lang: undefined })
  })

  it('o aviso Traduzindo… está sempre no palco e só aparece com falas esperando', () => {
    expect(stage(page({ lines, target: 'pt-BR' }))).toMatchObject({ status: 'Traduzindo…', translating: true })
    for (const body of [page({ lines }), page({ lines: [] }), page({ lines: lines.slice(0, 2), target: 'pt-BR' })]) {
      expect(stage(body)).toMatchObject({ status: 'Traduzindo…', translating: false })
    }
    remember('original')
    expect(stage(page({ lines, target: 'pt-BR' }))).toMatchObject({ status: 'Traduzindo…', translating: false })
  })

  it('o rótulo Ouvindo fica oculto fora da escuta, e a linha continua no lugar', () => {
    expect(stage(page({ lines, partial: 'And then' }))).toMatchObject({ label: 'Ouvindo', hearing: true })
    expect(stage(page({ lines, listening: false }))).toMatchObject({ label: 'Ouvindo', hearing: false, heard: '' })
  })

  it('sem fala atual, a frase fica vazia mas presente', () => {
    for (const body of [page({ lines: [] }), page({ lines: untranslated, target: 'pt-BR' })]) {
      expect(stage(body).phrase).toBe('')
    }
  })
})

describe('chave Tradução / Original', () => {
  it('só aparece com idioma de destino ou alguma tradução, e começa na tradução', () => {
    expect(pressed(page({ lines: untranslated }), 'Tradução')).toBeUndefined()
    expect(pressed(page({ lines: untranslated }), 'Original')).toBeUndefined()
    for (const body of [page({ lines: untranslated, target: 'pt-BR' }), page({ lines }), page({ lines: [], target: 'pt-BR' })]) {
      expect(pressed(body, 'Tradução')).toBe('true')
      expect(pressed(body, 'Original')).toBe('false')
    }
  })

  it('na tradução, ela é o texto principal, no idioma dela, e o original fica embaixo', () => {
    const hi = rows(page({ lines, target: 'pt-BR' }))[0]
    expect(hi).toMatchObject({ main: 'Olá', mainLang: 'pt-BR', second: 'Hi', secondLang: undefined })
  })

  it('guarda a escolha e a montagem seguinte troca o principal pelo secundário', () => {
    expect(remembered()).toBe('translation')
    remember('original')
    expect([...kept]).toEqual([['assistant.primary', 'original']])
    expect(remembered()).toBe('original')
    const body = page({ lines, target: 'pt-BR' })
    expect(pressed(body, 'Tradução')).toBe('false')
    expect(pressed(body, 'Original')).toBe('true')
    expect(rows(body)[0]).toMatchObject({ main: 'Hi', mainLang: undefined, second: 'Olá', secondLang: 'pt-BR' })
    remember('translation')
    expect(kept.get('assistant.primary')).toBe('translation')
    expect(rows(page({ lines, target: 'pt-BR' }))[0]).toMatchObject({ main: 'Olá', second: 'Hi' })
    kept.set('assistant.primary', 'outra coisa')
    expect(remembered()).toBe('translation')
  })

  it('fala do histórico sem tradução fica só com o original, em espera enquanto a chave está na tradução', () => {
    const waiting = (body: string) => rows(body).filter((r) => r.waiting).map((r) => r.main)
    const list = rows(page({ lines, target: 'pt-BR' }))
    expect(list[2]).toMatchObject({ main: 'Wait', second: undefined, waiting: true })
    // A pausa nunca será traduzida; quem já tem tradução não espera.
    expect(waiting(page({ lines, target: 'pt-BR' }))).toEqual(['Wait'])
    expect(waiting(page({ lines }))).toEqual([])
    remember('original')
    expect(waiting(page({ lines, target: 'pt-BR' }))).toEqual([])
  })
})

describe('coluna da esquerda', () => {
  it('mostra a origem do microfone, da pausa e da voz nomeada, não a do sistema sem voz', () => {
    const list = rows(page({ lines }))
    expect(list.map((r) => r.origin)).toEqual([undefined, 'Pausa', 'Equipe', 'Microfone'])
  })
})

describe('consulta', () => {
  it('só oferece Consultar quando a página passa a função, e nunca na pausa', () => {
    const without = page({ lines, partial: 'And then' })
    expect(without).not.toContain('Consultar')
    const body = page({ lines, partial: 'And then', consult: () => {} })
    expect(rows(body).map((r) => r.consult)).toEqual([true, false, true, true])
    expect(stage(body).consult).toBe(true)
  })

  it('no palco, só há Consultar com uma fala atual', () => {
    expect(stage(page({ lines: [], partial: 'Hello', consult: () => {} })).consult).toBe(false)
    expect(stage(page({ lines: untranslated, target: 'pt-BR', consult: () => {} })).consult).toBe(false)
    expect(stage(page({ lines: lines.slice(1, 2), consult: () => {} })).consult).toBe(true)
  })
})

describe('acompanhamento', () => {
  it('considera fim até 24px de distância', () => {
    expect(atEnd({ scrollHeight: 1000, clientHeight: 300, scrollTop: 700 })).toBe(true)
    expect(atEnd({ scrollHeight: 1000, clientHeight: 300, scrollTop: 676 })).toBe(true)
    expect(atEnd({ scrollHeight: 1000, clientHeight: 300, scrollTop: 675 })).toBe(false)
    expect(atEnd({ scrollHeight: 1000, clientHeight: 300, scrollTop: 0 })).toBe(false)
  })

  it('começa acompanhando, sem o botão Ao vivo', () => {
    expect(page({ lines, partial: 'And then' })).not.toContain('Ao vivo')
  })
})

describe('na página do Assistente', () => {
  const config = { llm: { kind: 'ollama', model: '', base_url: '', web_search: false }, stt: { kind: 'local' } } as Config
  const status = {
    phase: 'listening', elapsed: 12_000, level: 0, error: '', output: '', gap: false, meeting: false, mic: false, automatic: false,
    discreet: false, caption: 'Yes', waiting: 'Sure', target: 'pt-BR', translation: null, translating: false,
    translation_error: '', has_card: false, partial: 'And then', revision: 1, project: '', files: 0, save_error: false,
    can_suggest: true, refined_ms: 0, models: { translation: null, summary: null, suggestions: null },
    record: { id: 0, title: '', group: '', days: 0, voices: false, audio: false, created: 0, elapsed: 0, meeting: false, interrupted: false, gap: false },
  }
  const notes: Content['notes'] = [{ at: 2000, kind: 'note', text: 'Nota antiga' }, { at: 8000, kind: 'mark', text: 'Nota nova' }]
  async function assistant(change: Partial<typeof status>) {
    fake.status = { ...status, ...change }
    fake.content = { ...content, notes }
    const { default: Assistente } = await import('../pages/Assistente.svelte')
    return render(Assistente, { props: { config } }).body
  }

  it('na escuta entrega as falas, a frase em andamento, o idioma e a consulta', async () => {
    const body = await assistant({})
    const list = rows(body)
    expect(list.map((r) => r.time)).toEqual(['0:01', '0:05', '0:07'])
    expect(list[0]).toMatchObject({ main: 'Olá', second: 'Hi' })
    expect(list[2].waiting).toBe(true)
    expect(stage(body)).toMatchObject({ phrase: 'Sim', lang: 'pt-BR', heard: 'Sure And then', translating: true, hearing: true, consult: true })
    expect(pressed(body, 'Tradução')).toBe('true')
    expect(list.map((r) => r.consult)).toEqual([true, false, true])
    expect(body.match(/<h2[^>]*>Transcrição<\/h2>/g)).toHaveLength(1)
  })

  it('sem idioma de destino e sem traduções a página não mostra a chave', async () => {
    fake.status = { ...status, target: '' }
    fake.content = { ...content, translations: {}, notes }
    const { default: Assistente } = await import('../pages/Assistente.svelte')
    const body = render(Assistente, { props: { config } }).body
    expect(pressed(body, 'Original')).toBeUndefined()
    expect(rows(body).some((r) => r.waiting)).toBe(false)
    expect(stage(body)).toMatchObject({ phrase: 'Sure', waiting: false, translating: false })
  })

  it('só consulta durante a escuta e com IA de sugestões ou base de conhecimento', async () => {
    const offers = async (change: Partial<typeof status>) => {
      const body = await assistant(change)
      return [rows(body).some((r) => r.consult), stage(body).consult]
    }
    expect(await offers({ can_suggest: false, project: 'Prosa' })).toEqual([true, true])
    expect(await offers({ can_suggest: false, project: '' })).toEqual([false, false])
    const paused = await assistant({ phase: 'paused', partial: '' })
    expect(rows(paused).map((r) => r.time)).toEqual(['0:01', '0:05', '0:07'])
    expect(paused).not.toContain('Consultar')
  })

  it('o rótulo Ouvindo do palco só aparece na fase de escuta', async () => {
    expect(stage(await assistant({})).hearing).toBe(true)
    expect(stage(await assistant({ phase: 'paused', partial: '' }))).toMatchObject({ label: 'Ouvindo', hearing: false })
  })

  it('na escuta e na pausa a página não avisa Traduzindo… fora do palco; na revisão, avisa', async () => {
    const notice = /<small[^>]*>Traduzindo…<\/small>/
    const listening = await assistant({ translating: true })
    expect(listening).not.toMatch(notice)
    expect(listening.match(/Traduzindo…/g)).toHaveLength(1)
    expect(stage(listening).status).toBe('Traduzindo…')
    expect(await assistant({ translating: true, phase: 'paused', partial: '' })).not.toMatch(notice)
    expect(await assistant({ translating: true, phase: 'review', partial: '' })).toMatch(notice)
    expect(await assistant({ translating: false, phase: 'review', partial: '' })).not.toMatch(notice)
  })

  it('mantém as notas da mais nova para a mais antiga', async () => {
    const body = await assistant({})
    expect(body.indexOf('Nota nova')).toBeGreaterThan(-1)
    expect(body.indexOf('Nota nova')).toBeLessThan(body.indexOf('Nota antiga'))
  })
})
