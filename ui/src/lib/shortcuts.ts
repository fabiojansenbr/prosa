// Mesma sintaxe e mesmas regras de `Combo::parse` em prosa-platform/src/keys.rs.
import type { Shortcuts } from './api'

const GROUPS = ['Shift', 'Control', 'Alt', 'Meta']
const TYPING =
  /^(Key.|Digit\d|Arrow.+|Bracket.+|Minus|Equal|Backslash|Semicolon|Quote|Backquote|Comma|Period|Slash|IntlBackslash|IntlRo|Space|Tab|Enter|Backspace|Delete)$/
const NAMES = [
  'Fn',
  ...GROUPS.flatMap((g) => [g, `${g}Left`, `${g}Right`]),
  ...[...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'].map((c) => `Key${c}`),
  ...[...'0123456789'].map((d) => `Digit${d}`),
  ...Array.from({ length: 20 }, (_, i) => `F${i + 1}`),
  ...'Minus Equal BracketLeft BracketRight Backslash Semicolon Quote Backquote Comma Period Slash IntlBackslash IntlRo Space Tab Enter Backspace Escape Insert Delete Home End PageUp PageDown ArrowUp ArrowDown ArrowLeft ArrowRight ContextMenu PrintScreen ScrollLock Pause Mouse3 Mouse4 Mouse5'.split(' '),
]
const ALIAS: Record<string, string> = {
  esc: 'Escape', return: 'Enter', globe: 'Fn', ctrl: 'Control', option: 'Alt', cmd: 'Meta', command: 'Meta',
  super: 'Meta', win: 'Meta', altgr: 'AltRight', espaço: 'Space', espaco: 'Space',
}

const isMod = (k: string) => k === 'Fn' || GROUPS.some((g) => k === g || k === `${g}Left` || k === `${g}Right`)

export function keyName(raw: string): string | undefined {
  const s = raw.trim().toLowerCase()
  return ALIAS[s] ?? NAMES.find((n) => n.toLowerCase() === s || n.replace(/^(Key|Digit)/, '').toLowerCase() === s)
}

/** Modificadores primeiro, cada grupo em ordem alfabética: "Space+Fn" e "Fn+Space" são iguais. */
export const join = (keys: Iterable<string>) =>
  [...new Set(keys)].sort((a, b) => +isMod(b) - +isMod(a) || (a < b ? -1 : 1)).join('+')

export type Slot = keyof Shortcuts

/** Atalho normalizado ou o motivo da recusa. */
export function check(text: string, slot: Slot, all: Shortcuts): { combo: string } | { error: string } {
  const keys: string[] = []
  for (const raw of text.split('+')) {
    const key = keyName(raw)
    if (!key) return { error: raw.trim() ? `Não conheço a tecla “${raw.trim()}”.` : 'Falta uma tecla.' }
    keys.push(key)
  }
  if (keys.some((k) => TYPING.test(k)) && !keys.some((k) => isMod(k) && !k.startsWith('Shift')))
    return { error: 'Dispararia durante a digitação. Junte Ctrl, Alt ou Super.' }
  const combo = join(keys)
  const same = (list: string[]) => list.some((c) => join(c.split('+').map((k) => keyName(k) ?? k)) === combo)
  if (same(all[slot])) return { error: 'Esse atalho já está aqui.' }
  const other = (Object.keys(all) as Slot[]).find((s) => s !== slot && same(all[s]))
  if (other) return { error: `Já é o atalho de ${SLOT[other].toLowerCase()}.` }
  return { combo }
}

export const SLOT: Record<Slot, string> = { dictate: 'Ditar', ask: 'Perguntar', translate: 'Traduzir', cancel: 'Cancelar' }

/** 0 é o botão esquerdo e 2 o direito: não servem de atalho. */
export const mouseKey = (button: number) => ({ 1: 'Mouse3', 3: 'Mouse4', 4: 'Mouse5' })[button]

const LABEL: Record<string, string> = {
  Space: 'Espaço', Escape: 'Esc', Enter: 'Enter', Backspace: 'Apagar', Mouse3: 'Botão do meio',
  Mouse4: 'Mouse voltar', Mouse5: 'Mouse avançar', ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→',
}
const mac = /Mac/.test(globalThis.navigator?.userAgent ?? '')
const windows = /Windows/.test(globalThis.navigator?.userAgent ?? '')
const MOD: Record<string, string> = {
  Shift: 'Shift', Control: 'Ctrl', Alt: mac ? 'Option' : 'Alt', Meta: mac ? 'Cmd' : windows ? 'Win' : 'Super',
}

export function keyLabel(key: string) {
  const side = key.match(/^(Shift|Control|Alt|Meta)(Left|Right)?$/)
  if (side) return MOD[side[1]] + (side[2] ? (side[2] === 'Left' ? ' esq.' : ' dir.') : '')
  return LABEL[key] ?? key.replace(/^(Key|Digit)/, '')
}
export const comboLabel = (combo: string) => combo.split('+').map(keyLabel).join(' + ')
