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

type Props = { lines: typeof lines; partial?: string; target?: string; consult?: (text: string) => void }
const page = ({ lines, partial = '', target = '', consult }: Props) =>
  render(AssistantTranscript, { props: { lines, partial, target, consult } }).body

const text = (html: string | undefined) => html?.replace(/<[^>]*>/g, '').trim()
const part = (html: string, name: string) => html.match(new RegExp(`<(\\w+) class="${name}(?: [^"]*)?"([^>]*)>(.*?)</\\1>`, 's'))
/** Cada fala da lista, na ordem do DOM. */
function rows(body: string) {
  return body.split(/(?=<div class="fala[ "])/).slice(1).map((html) => ({
    ongoing: /^<div class="fala andamento[ "]/.test(html),
    time: text(part(html, 'hora')?.[3]),
    origin: text(part(html, 'origem')?.[3]),
    main: text(part(html, 'principal')?.[3]),
    mainLang: part(html, 'principal')?.[2].match(/lang="([^"]*)"/)?.[1],
    waiting: /class="principal espera[ "]/.test(html),
    second: text(part(html, 'secundario')?.[3]),
    secondLang: part(html, 'secundario')?.[2].match(/lang="([^"]*)"/)?.[1],
    consult: html.includes('Consultar'),
  }))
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

describe('ordem de leitura', () => {
  it('lista do mais antigo para o mais novo, mantendo o empate na ordem recebida', () => {
    const list = rows(page({ lines }))
    expect(list.map((r) => r.time)).toEqual(['0:01', '0:05', '0:07', '0:09', '0:09'])
    expect(list.map((r) => r.second ?? r.main)).toEqual(['Hi', 'Pausa', 'Wait', 'Yes', 'Sure'])
    expect(list.some((r) => r.ongoing)).toBe(false)
  })

  it('põe a frase em andamento por último, sem horário', () => {
    const list = rows(page({ lines, partial: 'And then' }))
    expect(list).toHaveLength(6)
    expect(list[5]).toMatchObject({ ongoing: true, main: 'And then', time: undefined, origin: undefined, second: undefined, consult: false })
    expect(list.slice(0, 5).some((r) => r.ongoing)).toBe(false)
  })

  it('desenha o cartão com o título e, sem falas, avisa', () => {
    const empty = page({ lines: [] })
    expect(empty).toMatch(/^(?:<!--.*?-->)*<article[^>]*>.*<h2[^>]*>Transcrição<\/h2>.*<\/article>(?:<!--.*?-->)*$/s)
    expect(empty).toContain('Ainda não há falas confirmadas.')
    expect(rows(empty)).toEqual([])
    const speaking = page({ lines: [], partial: 'Hello' })
    expect(speaking).not.toContain('Ainda não há falas confirmadas.')
    expect(rows(speaking).map((r) => r.main)).toEqual(['Hello'])
    expect(page({ lines })).not.toContain('Ainda não há falas confirmadas.')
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

  it('fala sem tradução fica só com o original, em espera enquanto a chave está na tradução', () => {
    const waiting = (body: string) => rows(body).filter((r) => r.waiting).map((r) => r.main)
    const list = rows(page({ lines, target: 'pt-BR' }))
    expect(list[2]).toMatchObject({ main: 'Wait', second: undefined, waiting: true })
    // A pausa nunca será traduzida; quem já tem tradução não espera.
    expect(waiting(page({ lines, target: 'pt-BR' }))).toEqual(['Wait', 'Sure'])
    expect(waiting(page({ lines }))).toEqual([])
    remember('original')
    expect(waiting(page({ lines, target: 'pt-BR' }))).toEqual([])
  })
})

describe('coluna da esquerda', () => {
  it('mostra a origem do microfone, da pausa e da voz nomeada, não a do sistema sem voz', () => {
    const list = rows(page({ lines }))
    expect(list.map((r) => r.origin)).toEqual([undefined, 'Pausa', 'Equipe', 'Microfone', undefined])
  })
})

describe('consulta', () => {
  it('só oferece Consultar quando a página passa a função, e nunca na pausa', () => {
    expect(page({ lines, partial: 'And then' })).not.toContain('Consultar')
    const list = rows(page({ lines, partial: 'And then', consult: () => {} }))
    expect(list.map((r) => r.consult)).toEqual([true, false, true, true, true, false])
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
    discreet: false, caption: 'Sure', earlier: 'Yes', target: 'pt-BR', translation: null, earlier_translation: null, translating: false,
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
    expect(list.map((r) => r.time)).toEqual(['0:01', '0:05', '0:07', '0:09', '0:09', undefined])
    expect(list[0]).toMatchObject({ main: 'Olá', second: 'Hi' })
    expect(list[5]).toMatchObject({ ongoing: true, main: 'And then' })
    expect(list[2].waiting).toBe(true)
    expect(pressed(body, 'Tradução')).toBe('true')
    expect(list.map((r) => r.consult)).toEqual([true, false, true, true, true, false])
    expect(body.match(/<h2[^>]*>Transcrição<\/h2>/g)).toHaveLength(1)
  })

  it('sem idioma de destino e sem traduções a página não mostra a chave', async () => {
    fake.status = { ...status, target: '' }
    fake.content = { ...content, translations: {}, notes }
    const { default: Assistente } = await import('../pages/Assistente.svelte')
    const body = render(Assistente, { props: { config } }).body
    expect(pressed(body, 'Original')).toBeUndefined()
    expect(rows(body).some((r) => r.waiting)).toBe(false)
  })

  it('só consulta durante a escuta e com IA de sugestões ou base de conhecimento', async () => {
    const offers = async (change: Partial<typeof status>) => rows(await assistant(change)).some((r) => r.consult)
    expect(await offers({ can_suggest: false, project: 'Prosa' })).toBe(true)
    expect(await offers({ can_suggest: false, project: '' })).toBe(false)
    const paused = await assistant({ phase: 'paused', partial: '' })
    expect(rows(paused).map((r) => r.time)).toEqual(['0:01', '0:05', '0:07', '0:09', '0:09'])
    expect(paused).not.toContain('Consultar')
  })

  it('mantém as notas da mais nova para a mais antiga', async () => {
    const body = await assistant({})
    expect(body.indexOf('Nota nova')).toBeGreaterThan(-1)
    expect(body.indexOf('Nota nova')).toBeLessThan(body.indexOf('Nota antiga'))
  })
})
