import { describe, expect, it } from 'vitest'
import { palco, rolo } from './legenda'

const said = (text: string, lang = 'pt-BR') => ({ lang, at: 1000, text })
// A segunda fala está traduzida, a terceira espera e a quarta ainda está sendo dita.
const state = {
  caption: 'Second line.', partial: 'Fourth li', waiting: 'Third line.', target: 'pt-BR',
  translation: said('Segunda fala.'), translation_error: '',
}

describe('rolo: o que o indicador mostra', () => {
  it('com tradução, ela é a frase atual e embaixo corre o que espera e o que está sendo dito', () => {
    expect(rolo(state)).toEqual({ main: 'Segunda fala.', under: 'Third line. Fourth li', translated: true, failed: false, long: false })
  })

  it('a linha de baixo junta só as partes que existem', () => {
    expect(rolo({ ...state, partial: '' }).under).toBe('Third line.')
    expect(rolo({ ...state, waiting: '' }).under).toBe('Fourth li')
    expect(rolo({ ...state, waiting: '', partial: '' }).under).toBe('')
  })

  it('sem tradução da atual mostra o original dela, e a linha de baixo continua', () => {
    expect(rolo({ ...state, translation: null })).toEqual({ main: 'Second line.', under: 'Third line. Fourth li', translated: false, failed: false, long: false })
  })

  it('ignora a tradução antiga quando o idioma foi desligado', () => {
    expect(rolo({ ...state, target: '' })).toEqual({ main: 'Second line.', under: 'Third line. Fourth li', translated: false, failed: false, long: false })
  })

  it('com erro volta ao original e mostra o aviso fixo, nunca o diagnóstico do provedor', () => {
    const broken = { ...state, translation_error: 'HTTP 500: quota' }
    expect(rolo(broken)).toEqual({ main: 'Second line.', under: 'Tradução indisponível', translated: false, failed: true, long: false })
    // O erro vem antes de tudo: sem idioma, sem tradução e sem nada sendo dito.
    expect(rolo({ ...broken, target: '', translation: null, waiting: '', partial: '' })).toMatchObject({ main: 'Second line.', under: 'Tradução indisponível', failed: true })
  })

  it('não avisa mais que está traduzindo', () => {
    expect(rolo({ ...state, translation: null, waiting: '', partial: '' }).under).toBe('')
  })

  it('a frase atual é longa a partir de 161 caracteres, medida no texto que aparece', () => {
    const text = (n: number) => 'x'.repeat(n)
    expect(rolo({ ...state, translation: said(text(160)) }).long).toBe(false)
    expect(rolo({ ...state, translation: said(text(161)) }).long).toBe(true)
    // Com tradução curta, um original longo não conta; sem tradução, conta.
    expect(rolo({ ...state, caption: text(161) }).long).toBe(false)
    expect(rolo({ ...state, caption: text(161), translation: null }).long).toBe(true)
    expect(rolo({ ...state, caption: text(160), translation: null }).long).toBe(false)
    expect(rolo({ ...state, caption: text(161), translation_error: 'HTTP 500' }).long).toBe(true)
  })

  it('sem nada dito, tudo fica vazio', () => {
    expect(rolo({ caption: '', partial: '', waiting: '', target: '', translation: null, translation_error: '' }))
      .toEqual({ main: '', under: '', translated: false, failed: false, long: false })
  })
})

type Kind = 'system' | 'mic' | 'pause'
const line = (at: number, text: string, translated?: string, kind: Kind = 'system') =>
  ({ at, kind, text, translation: translated ? said(text.toUpperCase(), translated) : undefined })
/** O palco pelos textos originais, para comparar de uma vez. */
function stage(...args: Parameters<typeof palco>) {
  const view = palco(...args)
  return { history: view.history.map((l) => l.text), now: view.now?.text, heard: view.heard, pending: view.pending }
}

describe('palco: o que a janela mostra', () => {
  it('ordena pelo horário e separa histórico, atual e o que espera tradução', () => {
    const lines = [line(4000, 'd'), line(1000, 'a', 'pt-BR'), line(3000, 'c', 'pt-BR'), line(2000, 'b', 'pt-BR')]
    expect(stage(lines, 'e and', 'pt-BR', 'translation')).toEqual({ history: ['a', 'b'], now: 'c', heard: 'd e and', pending: true })
    // A entrada não é reordenada.
    expect(lines.map((l) => l.text)).toEqual(['d', 'a', 'c', 'b'])
  })

  it('devolve a fala inteira, com a tradução dela', () => {
    const view = palco([line(1000, 'a', 'pt-BR'), line(2000, 'b', 'pt-BR'), line(3000, 'c')], '', 'pt-BR', 'translation')
    expect(view.now).toEqual(line(2000, 'b', 'pt-BR'))
    expect(view.history).toEqual([line(1000, 'a', 'pt-BR')])
  })

  it('falas do mesmo instante ficam na ordem recebida', () => {
    const lines = [line(2000, 'b1', 'pt-BR'), line(1000, 'a', 'pt-BR'), line(2000, 'b2', 'pt-BR')]
    expect(stage(lines, '', 'pt-BR', 'translation')).toEqual({ history: ['a', 'b1'], now: 'b2', heard: '', pending: false })
  })

  it('com 3 falas esperando, as três correm em Ouvindo, da mais antiga para a mais nova', () => {
    const lines = [line(1000, 'a', 'pt-BR'), line(2000, 'b'), line(3000, 'c'), line(4000, 'd')]
    expect(stage(lines, 'e', 'pt-BR', 'translation')).toEqual({ history: [], now: 'a', heard: 'b c d e', pending: true })
    expect(stage(lines, '', 'pt-BR', 'translation').heard).toBe('b c d')
  })

  it('com 4 esperando, a mais antiga delas assume o palco, no original, e as outras 3 correm', () => {
    const lines = [line(1000, 'a', 'pt-BR'), line(2000, 'b'), line(3000, 'c'), line(4000, 'd'), line(5000, 'e')]
    const view = palco(lines, 'f', 'pt-BR', 'translation')
    expect(stage(lines, 'f', 'pt-BR', 'translation')).toEqual({ history: ['a'], now: 'b', heard: 'c d e f', pending: true })
    expect(view.now?.translation).toBeUndefined()
  })

  it('sem nenhuma tradução ainda não há atual', () => {
    const lines = [line(1000, 'a'), line(2000, 'b')]
    expect(stage(lines, '', 'pt-BR', 'translation')).toEqual({ history: [], now: undefined, heard: 'a b', pending: true })
  })

  it('tradução em outro idioma conta como fala esperando', () => {
    const lines = [line(1000, 'a', 'pt-BR'), line(2000, 'b', 'es'), line(3000, 'c')]
    expect(stage(lines, '', 'pt-BR', 'translation')).toEqual({ history: [], now: 'a', heard: 'b c', pending: true })
    expect(stage(lines, '', 'es', 'translation')).toEqual({ history: ['a'], now: 'b', heard: 'c', pending: true })
  })

  it('a pausa no fim deixa o palco sem atual e fica no histórico', () => {
    const lines = [line(1000, 'a', 'pt-BR'), line(2000, 'Pausa', undefined, 'pause')]
    expect(stage(lines, '', 'pt-BR', 'translation')).toEqual({ history: ['a', 'Pausa'], now: undefined, heard: '', pending: false })
  })

  it('a espera para na pausa, que não vira a atual', () => {
    const lines = [line(1000, 'a'), line(2000, 'Pausa', undefined, 'pause'), line(3000, 'c')]
    expect(stage(lines, 'd', 'pt-BR', 'translation')).toEqual({ history: ['a', 'Pausa'], now: undefined, heard: 'c d', pending: true })
  })

  it('com a chave no original ou sem idioma nada espera: a atual é a última fala', () => {
    const lines = [line(1000, 'a', 'pt-BR'), line(2000, 'b'), line(3000, 'c')]
    const last = { history: ['a', 'b'], now: 'c', heard: 'd', pending: false }
    expect(stage(lines, 'd', 'pt-BR', 'original')).toEqual(last)
    expect(stage(lines, 'd', '', 'translation')).toEqual(last)
    expect(stage(lines, 'd', '', 'original')).toEqual(last)
    expect(stage(lines, '', '', 'original').heard).toBe('')
  })

  it('sem falas, só o que está sendo dito', () => {
    expect(stage([], '', 'pt-BR', 'translation')).toEqual({ history: [], now: undefined, heard: '', pending: false })
    expect(stage([], 'Hello', 'pt-BR', 'translation')).toEqual({ history: [], now: undefined, heard: 'Hello', pending: false })
  })
})
