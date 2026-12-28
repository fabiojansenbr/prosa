import { call, on } from './api'
import { palette, type SystemTheme } from './paleta'

const dark = matchMedia('(prefers-color-scheme: dark)')
const root = document.documentElement
/** O app entrega o tema antes de a página existir (`first_look`, em panels.rs). */
const first = (window as { __PROSA_TEMA__?: { theme: string; system: SystemTheme | null; glow?: boolean; preview?: boolean } }).__PROSA_TEMA__
/** Este ambiente tem o brilho nas bordas; sem ele, vale a cápsula. */
export const glows = !!first?.glow
export const previewBuild = !!first?.preview
let theme = first?.theme ?? 'system'
let system: { mode: string; vars: Record<string, string>; colors: Record<string, string> } | null = null

/** Há um tema do Omarchy para seguir neste computador. */
export const omarchy = $state({ found: false })
/** As cores do tema do sistema, quando é ele que vale. */
export const live = $state<{ colors: Record<string, string> | null }>({ colors: null })

const apply = () => {
  const own = theme === 'system' ? system : null
  root.dataset.tema = theme === 'system' ? (own?.mode ?? (dark.matches ? 'dark' : 'light')) : theme
  live.colors = own?.colors ?? null
  root.removeAttribute('style')
  for (const [name, color] of Object.entries(own?.vars ?? {})) root.style.setProperty(name, color)
}
function follow(found: SystemTheme | null) {
  const vars = found && palette(found)
  system = vars && { mode: found.mode, vars, colors: found.colors }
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
