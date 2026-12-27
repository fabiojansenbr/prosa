import { expect, it } from 'vitest'
import { markdown, type Content } from './assistant'

it('exporta só as notas até a pessoa pedir a transcrição', () => {
  const data: Content = {
    summary: 'Decisão', warning: '', writing: false,
    notes: [{ at: 4000, kind: 'note', text: 'Revisar' }],
    lines: [{ at: 125000, kind: 'system', text: 'Conversa' }],
  }
  expect(markdown(data, false)).not.toContain('Conversa')
  expect(markdown(data, false)).toContain('Revisar')
  expect(markdown(data, true)).toContain('2:05 · Sistema** Conversa')
})
