// Idioma da interface. O texto em português é a própria chave: t('Copiar') procura a tradução em
// textos/en.json ou textos/es.json e, sem ela, mostra o português. `texto.test.ts` acusa o que faltar.
import { call, inTauri, on } from './api'
import en from '../textos/en.json'
import es from '../textos/es.json'

export type Lang = 'pt' | 'en' | 'es'
export const NAMES: Record<Lang, string> = { pt: 'Português', en: 'English', es: 'Español' }
const CATALOG: Record<Lang, Record<string, string>> = { pt: {}, en, es }
/** Para datas, números e nomes de idiomas. */
const LOCALE: Record<Lang, string> = { pt: 'pt-BR', en: 'en-US', es: 'es' }

let lang: Lang = 'pt'
export const language = () => lang
export const locale = () => LOCALE[lang]

export function use(next: Lang) {
  lang = next in CATALOG ? next : 'en'
}

/** `t('Tirar {nome}', { nome })`. Uma passada só: o valor pode ter chaves sem ser preenchido de novo. */
export function t(pt: string, values: Record<string, string | number> = {}): string {
  return (CATALOG[lang][pt] ?? pt).replace(/\{(\w+)\}/g, (gap, name) => String(values[name] ?? gap))
}
/** Singular ou plural; `{n}` já vem formatado. */
export const n = (count: number, one: string, many: string, values: Record<string, string | number> = {}) =>
  t(count === 1 ? one : many, { n: new Intl.NumberFormat(locale(), { maximumFractionDigits: 0 }).format(count), ...values })

// O mock também importa rótulos de módulo. Resolva o idioma antes de carregá-lo.
export const mockLanguage = () => (sessionStorage.getItem('lingua') ?? new URLSearchParams(location.search).get('lingua') ?? '') as Lang | ''

/** Antes de importar qualquer tela: muitos rótulos são lidos uma vez só, ao carregar o módulo. */
export async function load() {
  use(inTauri ? await call('language').catch(() => 'pt' as const) : mockLanguage() || 'pt')
  document.documentElement.lang = locale()
  // A janela principal recarrega por conta própria, depois de salvar o que estiver pendente.
  if (!document.body.classList.contains('index')) on('language', () => location.reload())
}
