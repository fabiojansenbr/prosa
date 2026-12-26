import { expect, test } from 'vitest'
import { errorText } from './format'
import { use } from './texto'
import { cancelled, issue } from './sobre'

const info = { version: '0.1.0', os: 'linux', desktop: 'Hyprland' }
const body = (failure?: string | null) => new URL(issue(info, failure)).searchParams.get('body')

test('só inclui o ambiente e uma categoria fixa de falha', () => {
  const base = 'O que aconteceu?\n\n\nProsa: 0.1.0\nSistema: linux\nAmbiente: Hyprland'
  expect(body()).toBe(base)
  expect(body('Serviço respondeu com erro: chave &token=segredo')).toBe(base + '\nErro: Provedor')
  expect(body('Sem conexão com /home/ana')).toBe(base + '\nErro: Conexão')
  expect(body('ditado privado')).toBe(base + '\nErro: Outro')
  expect(body(null)).toBe(base + '\nErro: Outro')
})

test('classifica erros de antes da troca de idioma sem expor o detalhe', () => {
  for (const text of ['No connection to', 'Sin conexión con']) {
    expect(body(text + ' /home/ana')).toBe(body('Sem conexão'))
  }
  for (const text of ['replied with an error:', 'respondió con un error:']) {
    expect(body('Serviço ' + text + ' /home/ana')).toBe(body('Serviço respondeu com erro:'))
  }
})

test('um cancelamento é reconhecido em qualquer grafia já gravada', () => {
  expect(['Cancelado', 'Canceled', 'Cancelled'].every(cancelled)).toBe(true)
  expect(cancelled('Sem conexão')).toBe(false)
})

test('as mensagens da interface continuam reconhecíveis nos três idiomas', () => {
  const kinds = ['microphone', 'no_speech', 'not_configured', 'auth', 'rate_limited', 'network', 'insert', 'storage', 'internal', 'cancelled', 'provider']
  for (const kind of kinds) {
    const detail = kind === 'provider' ? { provider: 'exemplo', message: 'privado' } : 'privado'
    const baseline = body(errorText({ kind, detail }))
    expect(baseline).not.toBe(body(null))
    for (const lang of ['en', 'es'] as const) {
      use(lang)
      const saved = errorText({ kind, detail })
      use('pt')
      expect(body(saved)).toBe(baseline)
    }
  }
})
