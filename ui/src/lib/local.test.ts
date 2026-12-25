import { expect, it } from 'vitest'
import { bytes, fits, percent } from './local'

it('mostra as medidas do catálogo em unidades decimais', () => {
  expect(bytes(874_188_075)).toBe('874 MB')
  expect(bytes(1_210_000_000)).toBe('1,21 GB')
})

it('confere os bytes antes de baixar e desconta a parte já salva', () => {
  expect(fits(39, 100, 60)).toBe(false)
  expect(fits(40, 100, 60)).toBe(true)
  expect(fits(0, 100)).toBe(false)
  expect(fits(null, 100)).toBe(true)
})

it('não antecipa o fim da transferência', () => {
  const measure = (done: number, total = 1000) => percent({ id: 'modelo', done, total })
  expect(measure(0, 0)).toBe(0)
  expect(measure(999)).toBe(99)
  expect(measure(1000)).toBe(100)
})
