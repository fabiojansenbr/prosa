const CODES =
  'pt-BR pt-PT en-US en-GB es-ES es-419 fr-FR fr-CA zh-Hans zh-Hant pt en es fr zh ' +
  'af am ar as az ba be bg bn bo br bs ca cs cy da de el et eu fa fi fil fo ga gl gu ha haw he hi hr ht hu hy id ' +
  'is it ja jv ka kk km kn ko la lb ln lo lt lv mg mi mk ml mn mr ms mt my ne nl nn no oc pa pl ps ro ru sa sd si ' +
  'sk sl sn so sq sr su sv sw ta te tg th tk tr tt uk ur uz vi yi yo yue zu'

const names = new Intl.DisplayNames('pt-BR', { type: 'language', fallback: 'code' })

export function langName(code: string) {
  let name = code
  try {
    name = names.of(code) ?? code
  } catch {
    // Código digitado à mão no arquivo de preferências.
  }
  return name.charAt(0).toUpperCase() + name.slice(1)
}

export const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

export const LANGS = CODES.split(' ').map((code) => ({ code, name: langName(code) }))

export const findLangs = (query: string, taken: string[]) =>
  LANGS.filter((l) => !taken.includes(l.code) && (fold(l.name).includes(fold(query.trim())) || l.code.toLowerCase() === query.trim().toLowerCase()))
