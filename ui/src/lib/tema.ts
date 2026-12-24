const dark = matchMedia('(prefers-color-scheme: dark)')
let theme = 'system'

const apply = () => {
  document.documentElement.dataset.tema = theme === 'system' ? (dark.matches ? 'dark' : 'light') : theme
}
dark.addEventListener('change', apply)

export function setTheme(value = 'system') {
  theme = value
  apply()
}
setTheme()
