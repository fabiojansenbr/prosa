import { describe, expect, it } from 'vitest'
import { render } from 'svelte/server'
import { createRawSnippet } from 'svelte'
import type { Card, Source, Turn } from '../lib/assistant'
import AssistantAnswer from './AssistantAnswer.svelte'

const hits = [
  { path: 'a.md', first: 1, last: 3, body: 'Prazo de 10 dias.' },
  { path: 'b.md', first: 5, last: 7, body: 'Prazo de 20 dias.' },
]
const card: Card = { question: 'Prazo?', answer: 'Sem confirmação.', pending: false, hits }
const source = createRawSnippet<[Source, string | undefined]>((ref) => ({
  render() {
    const value = ref()
    return '<span>' + (value.kind === 'file' ? value.path : value.at) + '</span>'
  },
}))

describe('fontes das respostas', () => {
  it('liga cada afirmação ao trecho e à origem na ordem da conversa', () => {
    const reply: Turn = {
      question: 'Quando?', answer: 'Dia 6.\nDia 5.',
      sources: [
        { kind: 'file', path: 'agenda.md', first: 2, last: 3 },
        { kind: 'speech', title: 'Teste', session: 1, line: 2, at: 12345 },
      ],
      evidence: [
        { claim: 'Dia 6.', quote: 'Revisão dia 6.' },
        { claim: 'Dia 5.', quote: 'Abertura dia 5.' },
      ],
    }
    const { body } = render(AssistantAnswer, { props: { reply, source } })
    expect(body).toMatch(/Dia 6\..*Revisão dia 6\..*agenda\.md.*Dia 5\..*Abertura dia 5\..*12345/s)
  })

  it('apresenta o aviso de divergência e as duas versões no cartão', () => {
    const reply = { ...card, answer: 'As fontes divergem.', evidence: hits.map(hit => ({ claim: null, quote: hit.body })) }
    const { body } = render(AssistantAnswer, { props: { reply, project: 'Teste' } })
    expect(body).toMatch(/As fontes divergem\..*10 dias.*a\.md · 1–3.*20 dias.*b\.md · 5–7/s)
  })

  it('avisa quando as fontes salvas estão incompletas e evita associações incorretas', () => {
    const reply: Turn = {
      question: 'Q', answer: 'Texto antigo.', sources: [],
      evidence: [{ claim: 'Afirmação sem origem.', quote: 'Citação sem referência.' }],
    }
    const { body } = render(AssistantAnswer, { props: { reply, source } })
    expect(body).toContain('Não foi possível conferir as fontes desta resposta.')
    expect(body).not.toContain('Citação sem referência.')
  })

  it('distingue resultados da busca de afirmações confirmadas e preserva respostas antigas', () => {
    const { body } = render(AssistantAnswer, { props: { reply: card } })
    expect(body).toContain('Sem confirmação.')
    expect(body).toContain('Trechos da busca')
    expect(body).not.toContain('blockquote')
    const reply: Turn = {
      question: 'Q', answer: 'Versão antiga.',
      sources: [{ kind: 'file', path: 'guia.md', first: 2, last: 2 }],
    }
    expect(render(AssistantAnswer, { props: { reply, source } }).body).toMatch(/Versão antiga.*guia\.md/s)
  })
})
