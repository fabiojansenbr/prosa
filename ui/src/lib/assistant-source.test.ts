import { expect, it } from 'vitest'
import { autoOutput, selectedOutput } from './assistant'

const system = { id: 'sck', name: 'Sistema', active: false, preferred: true }
const first = { id: 'app:77:123', name: 'Aula', active: false, preferred: false }
const restarted = { ...first, id: 'app:77:789' }

it('só escolhe automaticamente saídas completas, mesmo com um aplicativo único ou ativo', () => {
  expect(autoOutput([first])).toBeUndefined()
  expect(autoOutput([system, { ...first, active: true }])).toBe(system)
  expect(selectedOutput([first], true, '')).toBeUndefined()
  expect(selectedOutput([system], false, '')).toBe('sck')
})

it('recusa seleção de outro modo, obsoleta ou de processo reiniciado sem substituir a fonte', () => {
  expect(selectedOutput([first], true, first.id)).toBe(first.id)
  expect(selectedOutput([system, first], true, system.id)).toBeUndefined()
  expect(selectedOutput([system, first], false, first.id)).toBeUndefined()
  expect(selectedOutput([system], true, first.id)).toBeUndefined()
  expect(selectedOutput([restarted], true, first.id)).toBeUndefined()
  expect(selectedOutput([restarted], true, restarted.id)).toBe(restarted.id)
  expect(selectedOutput([system], false, 'hdmi')).toBeUndefined()
})
