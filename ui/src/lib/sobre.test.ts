import { expect, test } from 'vitest'
import { issue } from './sobre'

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
