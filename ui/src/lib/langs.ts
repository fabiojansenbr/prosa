import { locale } from './texto'

const CODES =
  'pt-BR pt-PT en-US en-GB en-AU en-CA es-ES es-419 es-MX es-US fr-FR fr-CA zh-Hans zh-Hant pt en es fr zh ' +
  'af am ar as az ba be bg bn bo br bs ca cs cy da de el et eu fa fi fil fo ga gl gu ha haw he hi hr ht hu hy id ' +
  'is it ja jv ka kk km kn ko la lb ln lo lt lv mg mi mk ml mn mr ms mt my ne nl nn no oc pa pl ps ro ru sa sd si ' +
  'sk sl sn so sq sr su sv sw ta te tg th tk tr tt uk ur uz vi yi yo yue zu'

const names = new Intl.DisplayNames(locale(), { type: 'language', fallback: 'code' })

export function langName(code: string, sentence = false) {
  let name = code
  try {
    name = names.of(code) ?? code
  } catch {
    // Código digitado à mão no arquivo de preferências.
  }
  if (sentence) return name
  return name.charAt(0).toUpperCase() + name.slice(1)
}

/** O idioma do sistema como a lista o conhece: `pt` sozinho vira o do Brasil. */
export function systemLang(code = ''): string | undefined {
  const known = CODES.split(' ')
  const base = code.split('-')[0]
  if (base === 'pt' && code !== 'pt-PT') return 'pt-BR'
  return [code, base].find((c) => known.includes(c))
}

export const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

export const LANGS = CODES.split(' ').map((code) => ({ code, name: langName(code) }))

export const findLangs = (query: string, taken: string[]) =>
  LANGS.filter((l) => !taken.includes(l.code) && (fold(l.name).includes(fold(query.trim())) || l.code.toLowerCase() === query.trim().toLowerCase()))
