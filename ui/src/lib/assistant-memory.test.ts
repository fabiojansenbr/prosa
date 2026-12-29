import { expect, it } from 'vitest'
import { nextExpiry, restore, type Memory } from './assistant-memory'
import type { Saved } from './assistente.svelte'

function record(id: number, group = 'A', days = 0): Saved {
  return { id, group, days, created: 0, title: 'Teste', elapsed: 0, meeting: true, interrupted: false, gap: false, audio: false, voices: false }
}

it('reutiliza somente referências válidas de outras sessões do projeto', () => {
  const current = record(1)
  const memory: Memory = {
    related: [record(2), record(3), record(4, 'B'), record(5, 'A', 7)],
    saved: [[1, Infinity], [2, 1000], [3, Infinity], [4, Infinity], [5, Infinity], [6, Infinity]],
  }
  expect(nextExpiry(memory)).toBe(1000)
  expect(restore(memory, current, 999)).toEqual([2, 3, 5])
  expect(restore(memory, current, 1000)).toEqual([3, 5])
  expect(restore(memory, current, 7 * 86400000)).toEqual([3])
  expect(restore({ ...memory, saved: [] }, current, 0)).toEqual([])
  expect(nextExpiry({ ...memory, saved: [] })).toBe(7 * 86400000)
})

it('não duplica referências nem marca mais de quatro sessões', () => {
  const related = [1, 2, 3, 4, 5].map(id => record(id))
  const memory: Memory = { related, saved: [[1, 15], [1, 16], [2, 17], [3, 18], [4, 19], [5, 20]] }
  expect(restore(memory, record(0), 0)).toEqual([1, 2, 3, 4])
  expect(restore(memory, record(0, 'B'), 0)).toEqual([])
})
