import { readFileSync, readdirSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { PAPERS } from './numeros'
import { CAPSULE, contrast, modeColors, palette, type SystemTheme } from './paleta'

const check = (theme: SystemTheme) => {
  const v = palette(theme)!
  for (const ground of [v['--papel'], v['--folha']]) {
    for (const name of ['tinta', 'tinta-2', 'tinta-3', 'acafrao-texto', 'erro', 'certo'])
      expect(contrast(v[`--${name}`], ground), name).toBeGreaterThanOrEqual(4.5)
    for (const name of ['borda', 'acafrao', 'foco']) expect(contrast(v[`--${name}`], ground), name).toBeGreaterThanOrEqual(3)
  }
  expect(contrast(v['--sobre-marca'], v['--marca'])).toBeGreaterThanOrEqual(4.5)
  // Botão cheio: papel sobre tinta.
  expect(contrast(v['--papel'], v['--tinta'])).toBeGreaterThanOrEqual(4.5)
  expect(contrast(v['--papel'], v['--tinta-2'])).toBeGreaterThanOrEqual(4.5)
  // Botão apertado, código e item sob o mouse.
  expect(contrast(v['--tinta'], v['--pauta'])).toBeGreaterThanOrEqual(4.5)
  expect(contrast(v['--pino'], v['--tinta'])).toBeGreaterThanOrEqual(3)
}

describe('paleta do sistema', () => {
  it('mantém o fundo do tema e continua legível', () => {
    const dark: SystemTheme = { mode: 'dark', colors: { background: '#101418', foreground: '#8a9098', accent: '#30507a', red: '#702020', green: '#205030' } }
    expect(palette(dark)!['--papel']).toBe('#101418')
    check(dark)
    check({ mode: 'light', colors: { background: '#fafafa', foreground: '#9a9a9a', accent: '#ffe08a' } })
  })
  it('o cartão de números não depende do tema', () => {
    for (const { paper, ink, soft, mark, on } of Object.values(PAPERS))
      for (const [a, b] of [[ink, paper], [soft, paper], [on, mark]]) expect(contrast(a, b)).toBeGreaterThanOrEqual(4.5)
  })
  it('recusa tema incompleto ou com valor estranho', () => {
    expect(palette({ mode: 'dark', colors: { background: '#000000' } })).toBeNull()
    expect(palette({ mode: 'dark', colors: { background: 'red;}', foreground: '#ffffff', accent: '#ff0000' } })).toBeNull()
  })
  const dir = process.env.OMARCHY_THEMES
  it.runIf(dir)('é legível em todos os temas do Omarchy', () => {
    const names = readdirSync(dir!)
    expect(names.length).toBeGreaterThan(20)
    for (const name of names) {
      const pairs = [...readFileSync(`${dir}/${name}/colors.toml`, 'utf8').matchAll(/^(\w+)\s*=\s*"([^"]*)"/gm)].map((m) => [m[1], m[2]])
      const { mode, ...colors } = Object.fromEntries(pairs)
      expect(['light', 'dark'], name).toContain(mode)
      check({ mode, colors })
    }
  })
})

it('as cores dos modos aparecem na cápsula escura até com um tema claro', () => {
  const white = { accent: '#6e6e6e', magenta: '#2a2a2a', green: '#3a3a3a', cyan: '#3e3e3e', orange: '#4a4a4a', red: '#2a2a2a' }
  for (const theme of [null, white])
    for (const mode of ['dictate', 'ask', 'translate'] as const)
      for (const color of modeColors(theme, mode)) expect(contrast(color, CAPSULE)).toBeGreaterThanOrEqual(4.5)
})
