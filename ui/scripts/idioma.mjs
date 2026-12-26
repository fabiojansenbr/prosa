import { readFileSync } from 'node:fs'

const lang = process.env.LINGUA || 'pt'
export const locale = { pt: 'pt-BR', en: 'en-US', es: 'es' }[lang]
if (!locale) throw new Error('Use LINGUA=pt, en ou es')
const catalog = lang === 'pt' ? {} : JSON.parse(readFileSync(new URL(`../src/textos/${lang}.json`, import.meta.url), 'utf8'))
export const t = (key, values = {}) => (catalog[key] ?? key).replace(/\{(\w+)\}/g, (_, name) => values[name])
export const url = (path) => process.env.LINGUA ? path + (path.includes('?') ? '&' : '?') + 'lingua=' + lang : path
