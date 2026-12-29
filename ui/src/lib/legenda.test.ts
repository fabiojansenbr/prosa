import { describe, expect, it } from 'vitest'
import { rolo } from './legenda'

const said = (text: string) => ({ lang: 'pt-BR', at: 1000, text })
const state = {
  caption: 'Third line.', partial: 'Fourth li', target: 'pt-BR', translation: said('Terceira fala.'), translating: true,
  translation_error: '', earlier: 'Second line.', earlier_translation: said('Segunda fala.'),
}
const plain = { ...state, target: '', translation: null, translating: false, earlier_translation: null }

describe('com tradução', () => {
  it('põe a tradução no centro, a anterior acima e a frase em andamento embaixo', () => {
    expect(rolo(state)).toEqual({ before: 'Segunda fala.', main: 'Terceira fala.', under: 'Fourth li', translated: true, failed: false })
  })

  it('sem frase em andamento mostra embaixo a fala confirmada', () => {
    expect(rolo({ ...state, partial: '' })).toEqual({ before: 'Segunda fala.', main: 'Terceira fala.', under: 'Third line.', translated: true, failed: false })
  })

  it('sem tradução anterior deixa a faixa de cima vazia', () => {
    expect(rolo({ ...state, earlier_translation: null }).before).toBe('')
  })
})

describe('sem tradução', () => {
  it('com frase em andamento, ela é a principal e a confirmada sobe', () => {
    expect(rolo(plain)).toEqual({ before: 'Third line.', main: 'Fourth li', under: '', translated: false, failed: false })
  })

  it('sem frase em andamento, a confirmada é a principal e a anterior sobe', () => {
    expect(rolo({ ...plain, partial: '' })).toEqual({ before: 'Second line.', main: 'Third line.', under: '', translated: false, failed: false })
  })

  it('avisa que está traduzindo enquanto a primeira tradução não chega', () => {
    const waiting = { ...state, translation: null, earlier_translation: null }
    expect(rolo(waiting)).toEqual({ before: 'Third line.', main: 'Fourth li', under: 'Traduzindo…', translated: false, failed: false })
    expect(rolo({ ...waiting, partial: '' })).toEqual({ before: 'Second line.', main: 'Third line.', under: 'Traduzindo…', translated: false, failed: false })
    expect(rolo({ ...waiting, translating: false }).under).toBe('')
    expect(rolo({ ...waiting, target: '' }).under).toBe('')
  })

  it('com erro volta ao original e mostra o aviso fixo, nunca o diagnóstico do provedor', () => {
    const broken = { ...state, translation_error: 'HTTP 500: quota' }
    expect(rolo(broken)).toEqual({ before: 'Third line.', main: 'Fourth li', under: 'Tradução indisponível', translated: false, failed: true })
    expect(rolo({ ...broken, partial: '' })).toEqual({ before: 'Second line.', main: 'Third line.', under: 'Tradução indisponível', translated: false, failed: true })
    // O erro vem antes do aviso de espera.
    expect(rolo({ ...broken, translation: null }).under).toBe('Tradução indisponível')
  })

  it('ignora a tradução antiga quando o idioma foi desligado', () => {
    expect(rolo({ ...state, target: '' })).toEqual({ before: 'Third line.', main: 'Fourth li', under: '', translated: false, failed: false })
  })

  it('sem nada dito, tudo fica vazio', () => {
    const empty = { ...plain, caption: '', partial: '', earlier: '' }
    expect(rolo(empty)).toEqual({ before: '', main: '', under: '', translated: false, failed: false })
  })
})
