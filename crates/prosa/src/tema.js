// Roda antes de a página existir, com o tema em uso (ver `first_look`, em panels.rs). Sem isto o
// primeiro quadro sai no tema claro, que é o do CSS, até a interface descobrir qual é o certo.
(look) => {
  window.__PROSA_TEMA__ = look
  const own = look.theme === 'system' ? look.system : null
  const dark = matchMedia('(prefers-color-scheme: dark)').matches
  const paint = () => {
    const root = document.documentElement
    if (!root) return false
    root.dataset.tema = look.theme !== 'system' ? look.theme : (own?.mode ?? (dark ? 'dark' : 'light'))
    if (own) root.style.setProperty('--papel', own.colors.background)
    return true
  }
  // No Windows o script chega antes até do <html>.
  if (!paint()) new MutationObserver((_, seen) => paint() && seen.disconnect()).observe(document, { childList: true })
}
