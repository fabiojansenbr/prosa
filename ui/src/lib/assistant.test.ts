import { expect, it } from 'vitest'
import { localOllama, sessionAI, markdown, type Content } from './assistant'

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

it('mantém o consentimento vinculado ao provedor e separa os trechos do projeto', () => {
  const config = {kind: 'open_ai' as const, model: 'modelo', base_url: '', web_search: true}
  expect(localOllama(config)).toBe(false)
  expect(sessionAI('off', config, true, true)).toBe('off')
  expect(sessionAI('configured', config, false, true)).toBeNull()
  expect(sessionAI('configured', config, true, false)).toEqual({configured: {expected: config, share_project: false}})
  expect(sessionAI('configured', {...config, kind: 'antigravity_cli'}, true, true)).toBeNull()
})

it('só reconhece Ollama local em endereços do computador e sem modelo cloud', () => {
  const config = {kind: 'ollama' as const, model: '', base_url: 'http://localhost:11434', web_search: false}
  expect(localOllama(config)).toBe(true)
  expect(localOllama({...config, model: 'x:cloud'})).toBe(false)
  expect(localOllama({...config, base_url: 'http://localhost.example.org'})).toBe(false)
})
