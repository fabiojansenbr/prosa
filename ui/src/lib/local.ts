import { locale } from './texto'
import type { Events } from './api'

export function bytes(value: number) {
  if (value < 1e9) return Math.round(value / 1e6) + ' MB'
  return (value / 1e9).toLocaleString(locale(), { maximumFractionDigits: 2 }) + ' GB'
}

export function fits(free: number | null, size: number, saved = 0) {
  return free === null || free >= size - saved
}

export function percent({ done, total }: Events['download']) {
  return total > 0 ? Math.min(100, Math.floor(done * 100 / total)) : 0
}
