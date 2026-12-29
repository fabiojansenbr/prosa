import type { Saved } from './assistente.svelte'

export type Memory = { related: Saved[]; saved: [number, number][] }
type ConflictRef = { session: number; line: number; at: number; text: string }
export type Conflict = [ConflictRef, ConflictRef]
export type MemoryAction = 'inspect' | 'forget' | { save: { sessions: number[]; days: number } }

const deadline = (item: Saved) => item.days > 0 ? item.created + item.days * 86400000 : Infinity

/** Só ao clicar em reutilizar. A sessão aberta já participa da consulta. */
export function restore(memory: Memory, current: Saved, now: number) {
  const available = new Set(memory.related.filter(item =>
    item.id !== current.id && item.group === current.group && deadline(item) > now
  ).map(item => item.id))
  const ids = memory.saved.filter(([id, expiry]) => expiry > now && available.has(id)).map(([id]) => id)
  return [...new Set(ids)].slice(0, 4)
}

export function nextExpiry(memory: Memory) {
  let next = Infinity
  for (const [, expiry] of memory.saved) next = Math.min(next, expiry)
  for (const item of memory.related) next = Math.min(next, deadline(item))
  return next
}
