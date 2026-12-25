import { call, on } from './api'
import { palette, type SystemTheme } from './paleta'

const dark = matchMedia('(prefers-color-scheme: dark)')
const root = document.documentElement
/** O app entrega o tema antes de a página existir (`first_look`, em panels.rs). */
const first = (window as { __PROSA_TEMA__?: { theme: string; system: SystemTheme | null } }).__PROSA_TEMA__
let theme = first?.theme ?? 'system'
let system: { mode: string; vars: Record<string, string> } | null = null

/** Há um tema do Omarchy para seguir neste computador. */
export const omarchy = $state({ found: false })

const apply = () => {
  const own = theme === 'system' ? system : null
  root.dataset.tema = theme === 'system' ? (own?.mode ?? (dark.matches ? 'dark' : 'light')) : theme
  root.removeAttribute('style')
  for (const [name, color] of Object.entries(own?.vars ?? {})) root.style.setProperty(name, color)
}
function follow(found: SystemTheme | null) {
  const vars = found && palette(found)
  system = vars && { mode: found.mode, vars }
  omarchy.found = !!system
  apply()
}

export function setTheme(value = 'system') {
  theme = value
  apply()
}

follow(first?.system ?? null)
dark.addEventListener('change', apply)
let changed = false
on('system_theme', (found) => {
  changed = true
  follow(found)
})
// Uma troca que chegue antes desta resposta é mais nova que ela.
call('system_theme').then((found) => changed || follow(found)).catch(() => {})
