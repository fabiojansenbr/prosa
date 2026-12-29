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

// O idioma de cada tradução difere do destino da sessão: as faixas levam o `lang` do destino.
const said = (text: string) => ({ lang: 'es', at: 1000, text })
const listening = {
  phase: 'listening', elapsed: 107_000, level: 0, mic: false, discreet: false, has_card: false,
  caption: 'Third line.', partial: 'Fourth li', target: 'pt-BR', translation: said('Terceira fala.'), translating: true,
  translation_error: '', earlier: 'Second line.', earlier_translation: said('Segunda fala.'),
}
const plain = { ...listening, target: '', translation: null, translating: false, earlier_translation: null }

function page(status: typeof listening | typeof plain) {
  fake.status = status
  return render(Escuta).body
}
/** A faixa pela classe: os atributos da etiqueta e o texto, sem as marcas do Svelte. */
function band(body: string, name: string) {
  const found = body.match(new RegExp(`<span class="${name}(?: [^"]*)?"([^>]*)>(.*?)</span>`, 's'))
  return found && { attributes: found[1], text: found[2].replace(/<[^>]*>/g, '').trim() }
}

describe('faixas do indicador', () => {
  it('com tradução mostra a anterior, a atual e o original, as duas primeiras no idioma de destino', () => {
    const body = page(listening)
    const view = rolo(listening)
    expect(view).toMatchObject({ before: 'Segunda fala.', main: 'Terceira fala.', under: 'Fourth li' })
    expect(band(body, 'antes')?.text).toBe(view.before)
    expect(band(body, 'agora')?.text).toBe(view.main)
    expect(band(body, 'original')?.text).toBe(view.under)
    expect(band(body, 'antes')?.attributes).toContain('lang="pt-BR"')
    expect(band(body, 'agora')?.attributes).toContain('lang="pt-BR"')
    expect(band(body, 'original')?.attributes).not.toContain('lang=')
    expect(body).not.toContain('lang="es"')
    expect(body).toContain('class="antes traduzido')
    expect(body).toContain('class="agora traduzido')
  })

  it('mantém a faixa principal anunciada para leitores de tela', () => {
    expect(band(page(listening), 'agora')?.attributes).toContain('aria-live="polite"')
  })

  it('sem tradução sobe a fala confirmada, mostra a frase em andamento e não cria a faixa de baixo', () => {
    const body = page(plain)
    expect(band(body, 'antes')?.text).toBe('Third line.')
    expect(band(body, 'agora')?.text).toBe('Fourth li')
    expect(body).not.toContain('class="original')
    expect(body).not.toContain('lang=')
    expect(body).not.toContain('traduzido')
  })

  it('avisa na faixa de baixo quando a tradução falha', () => {
    const body = page({ ...listening, translation_error: 'HTTP 500: quota' })
    expect(band(body, 'agora')?.text).toBe('Fourth li')
    expect(band(body, 'original')?.text).toBe('Tradução indisponível')
    expect(body).not.toContain('HTTP 500')
    expect(body).toContain('class="original falha')
    expect(page(listening)).not.toContain('falha')
  })

  it('sem nada dito mostra que aguarda a fala', () => {
    const body = page({ ...plain, caption: '', partial: '', earlier: '' })
    expect(band(body, 'agora')?.text).toBe('Aguardando fala…')
    expect(body).toContain('class="agora vazio')
    expect(band(body, 'antes')?.text).toBe('')
    expect(page(plain)).not.toContain('Aguardando fala…')
  })

  it('em modo discreto não mostra nenhuma das três faixas', () => {
    const body = page({ ...listening, discreet: true })
    expect(body).toContain('Modo discreto')
    for (const name of ['antes', 'agora', 'original']) expect(band(body, name)).toBeNull()
    expect(body).not.toContain('Terceira fala.')
  })

  it('fora da escuta convida a abrir o assistente, sem faixas', () => {
    const body = page({ ...listening, phase: 'paused' })
    expect(body).toMatch(/<span class="espera[^>]*>Abrir assistente<\/span>/)
    expect(band(body, 'agora')).toBeNull()
  })
})

describe('medidas', () => {
  it('a área da legenda tem 118px de altura', () => {
    expect(source).toMatch(/\.legenda \{[^}]*\bheight: 118px;/)
  })
})
