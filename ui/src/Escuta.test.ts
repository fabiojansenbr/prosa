import { describe, expect, it, vi } from 'vitest'
import { render } from 'svelte/server'
import { rolo } from './lib/legenda'
import source from './Escuta.svelte?raw'

// O indicador lê o estado da sessão. Aqui ela é de mentira: o que o Rust devolveria em `assistant_status`.
const fake = vi.hoisted(() => ({ status: undefined as unknown }))
vi.mock('./lib/assistente.svelte', () => ({
  Assistant: class {
    status = fake.status
    failure = ''
    label = 'Ouvindo'
    paused = false
    active = true
    act() {}
    watch() { return () => {} }
  },
}))
const { default: Escuta } = await import('./Escuta.svelte')

// O idioma de cada tradução difere do destino da sessão: a faixa leva o `lang` do destino.
const said = (text: string) => ({ lang: 'es', at: 1000, text })
// A segunda fala está traduzida, a terceira espera e a quarta ainda está sendo dita.
const listening = {
  phase: 'listening', elapsed: 107_000, level: 0, mic: false, discreet: false, has_card: false,
  caption: 'Second line.', partial: 'Fourth li', waiting: 'Third line.', target: 'pt-BR',
  translation: said('Segunda fala.') as ReturnType<typeof said> | null, translating: true, translation_error: '',
}
const plain = { ...listening, target: '', translation: null, translating: false, waiting: '' }

function page(status: typeof listening) {
  fake.status = status
  return render(Escuta).body
}
/** A faixa pela classe: as classes, os outros atributos da etiqueta e o texto, sem as marcas do Svelte. */
function band(body: string, name: string) {
  const found = body.match(new RegExp(`<span class="(${name}(?: [^"]*)?)"([^>]*)>(.*?)</span>`, 's'))
  return found && { classes: found[1].split(' '), attributes: found[2], text: found[3].replace(/<[^>]*>/g, '').trim() }
}

describe('faixas do indicador', () => {
  it('com tradução mostra a frase atual traduzida, no idioma de destino, e embaixo o que espera e o que está sendo dito', () => {
    const body = page(listening)
    expect(rolo(listening)).toMatchObject({ main: 'Segunda fala.', under: 'Third line. Fourth li' })
    expect(band(body, 'agora')?.text).toBe('Segunda fala.')
    expect(band(body, 'original')?.text).toBe('Third line. Fourth li')
    expect(band(body, 'agora')?.attributes).toContain('lang="pt-BR"')
    expect(band(body, 'original')?.attributes).not.toContain('lang=')
    expect(body).not.toContain('lang="es"')
    expect(band(body, 'agora')?.classes).toContain('traduzido')
    // O original da fala atual não aparece: o palco é da tradução.
    expect(body).not.toContain('Second line.')
  })

  it('mantém a frase atual anunciada para leitores de tela', () => {
    expect(band(page(listening), 'agora')?.attributes).toContain('aria-live="polite"')
  })

  it('sem idioma mostra a última fala confirmada e, embaixo, a frase em andamento', () => {
    const body = page(plain)
    expect(band(body, 'agora')?.text).toBe('Second line.')
    expect(band(body, 'original')?.text).toBe('Fourth li')
    expect(body).not.toContain('lang=')
    expect(body).not.toContain('traduzido')
  })

  it('a faixa de baixo existe mesmo vazia, e a de cima deixou de existir', () => {
    const body = page({ ...plain, partial: '' })
    expect(band(body, 'original')).toMatchObject({ text: '' })
    expect(band(body, 'agora')?.text).toBe('Second line.')
    for (const status of [listening, plain, { ...plain, partial: '' }]) expect(page(status)).not.toContain('class="antes')
  })

  it('avisa na faixa de baixo quando a tradução falha, sem o diagnóstico', () => {
    const body = page({ ...listening, translation_error: 'HTTP 500: quota' })
    expect(band(body, 'agora')?.text).toBe('Second line.')
    expect(band(body, 'agora')?.classes).not.toContain('traduzido')
    expect(band(body, 'original')?.text).toBe('Tradução indisponível')
    expect(band(body, 'original')?.classes).toContain('falha')
    expect(body).not.toContain('HTTP 500')
    expect(page(listening)).not.toContain('falha')
  })

  it('não avisa mais que está traduzindo', () => {
    expect(page({ ...listening, translation: null })).not.toContain('Traduzindo')
  })

  it('a frase com 161 caracteres diminui a letra; com 160, não', () => {
    const long = page({ ...listening, translation: said('x'.repeat(161)) })
    expect(band(long, 'agora')?.classes).toContain('longa')
    expect(band(long, 'agora')?.text).toBe('x'.repeat(161))
    expect(band(page({ ...listening, translation: said('x'.repeat(160)) }), 'agora')?.classes).not.toContain('longa')
  })

  it('sem nada dito mostra que aguarda a fala', () => {
    const body = page({ ...plain, caption: '', partial: '' })
    expect(band(body, 'agora')?.text).toBe('Aguardando fala…')
    expect(band(body, 'agora')?.classes).toContain('vazio')
    expect(band(body, 'original')?.text).toBe('')
    expect(page(plain)).not.toContain('Aguardando fala…')
  })

  it('antes da primeira fala confirmada, a faixa de cima fica vazia e a de baixo já corre', () => {
    const body = page({ ...plain, caption: '', partial: 'Hello th' })
    expect(band(body, 'agora')?.text).toBe('')
    expect(band(body, 'original')?.text).toBe('Hello th')
    expect(body).not.toContain('Aguardando fala…')
  })

  it('em modo discreto não mostra nenhuma faixa', () => {
    const body = page({ ...listening, discreet: true })
    expect(body).toContain('Modo discreto')
    for (const name of ['antes', 'agora', 'original']) expect(band(body, name)).toBeNull()
    expect(body).not.toContain('Segunda fala.')
    expect(body).not.toContain('Fourth li')
  })

  it('fora da escuta convida a abrir o assistente, sem faixas', () => {
    const body = page({ ...listening, phase: 'paused' })
    expect(body).toMatch(/<span class="espera[^>]*>Abrir assistente<\/span>/)
    expect(band(body, 'agora')).toBeNull()
    expect(band(body, 'original')).toBeNull()
  })
})

describe('medidas', () => {
  it('a área da legenda tem 118px de altura', () => {
    expect(source).toMatch(/\.legenda \{[^}]*\bheight: 118px;/)
  })
})
