import { locale, t } from './texto'
import { isLoopback } from './address'
import type { AppError, Config, Mode } from './api'
import { providerName } from './providers'

/** O resultado de cada modo, para o histórico. */
export const DONE: Record<Mode, string> = { dictate: t('Ditado'), ask: t('Pergunta'), translate: t('Tradução') }
export const MODE: Record<Mode, string> = { dictate: t('Ditar'), ask: t('Perguntar'), translate: t('Traduzir') }

const int = new Intl.NumberFormat(locale(), { maximumFractionDigits: 0 })
export const num = (n: number) => int.format(n)

/** 754000 -> "12:34" */
export function clock(ms: number) {
  const s = Math.max(0, Math.floor(ms / 1000))
  const pad = (n: number) => String(n).padStart(2, '0')
  const [h, m] = [Math.floor(s / 3600), Math.floor(s / 60) % 60]
  return h ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`
}

/** 194.3 -> "3 h 14 min" */
export function span(minutes: number) {
  const total = Math.round(minutes)
  const [h, m] = [Math.floor(total / 60), total % 60]
  if (!h) return `${m} min`
  return m ? `${num(h)} h ${m} min` : `${num(h)} h`
}

const time = new Intl.DateTimeFormat(locale(), { hour: '2-digit', minute: '2-digit' })
export const hour = (ms: number) => time.format(ms)

export function dayLabel(ms: number, now = Date.now()) {
  const start = (t: number) => new Date(t).setHours(0, 0, 0, 0)
  const days = Math.round((start(now) - start(ms)) / 86_400_000)
  if (days === 0) return t('Hoje')
  if (days === 1) return t('Ontem')
  const sameYear = new Date(ms).getFullYear() === new Date(now).getFullYear()
  return new Intl.DateTimeFormat(locale(), {
    weekday: days < 7 ? 'long' : undefined,
    day: 'numeric',
    month: 'long',
    year: sameYear ? undefined : 'numeric',
  }).format(ms)
}

/** "2026-12-24" no fuso local; `new Date(texto)` leria como UTC e poderia voltar um dia. */
export function isoDate(date: string) {
  const [y, m, d] = date.split('-').map(Number)
  return new Date(y, m - 1, d)
}
export const shortDate = (date: string) =>
  new Intl.DateTimeFormat(locale(), { weekday: 'short', day: 'numeric', month: 'short' }).format(isoDate(date))

const ERRORS: Record<string, (d: string) => string> = {
  microphone: (d) => t('Microfone indisponível: {detalhe}', { detalhe: d }),
  no_speech: () => t('Não ouvi nenhuma fala'),
  not_configured: (d) => t('Falta configurar: {detalhe}', { detalhe: d }),
  auth: (d) => t('Chave ou login recusado por {detalhe}', { detalhe: d }),
  rate_limited: (d) => t('Limite de uso atingido em {detalhe}', { detalhe: d }),
  network: (d) => t('Sem conexão com {detalhe}', { detalhe: d }),
  insert: (d) => t('Não foi possível inserir o texto: {detalhe}', { detalhe: d }),
  storage: (d) => t('Falha ao gravar dados: {detalhe}', { detalhe: d }),
  update: (d) => t('Não consegui atualizar: {detalhe}', { detalhe: d }),
  internal: () => t('O Prosa teve um erro interno'),
  cancelled: () => t('Cancelado'),
}

export function errorText(e: unknown): string {
  if (typeof e === 'string') return e
  if (e instanceof Error) return e.message
  const { kind, detail } = (e ?? {}) as AppError
  if (kind === 'provider' && detail && typeof detail === 'object') {
    const { provider, message } = detail as { provider: string; message: string }
    return t('{nome} respondeu com erro: {mensagem}', { nome: provider.charAt(0).toUpperCase() + provider.slice(1), mensagem: message })
  }
  return ERRORS[kind]?.(String(detail ?? '')) ?? t('Algo deu errado. Tente de novo.')
}

/** Fora daqui, mas não necessariamente na nuvem: um servidor próprio pode estar na mesma casa. */
const away = (where: string) => (where === 'custom' || where === 'ollama' ? t('em outro computador') : t('na nuvem'))
/** Nome curto e complemento do destino, para a faixa poder encolher. */
export const whereParts = (where: string): [string, string] =>
  where === 'local' ? [t('neste computador'), ''] : where ? [providerName(where), away(where)] : [t('destino desconhecido'), '']
export const whereText = (where: string) => whereParts(where).filter(Boolean).join(', ')
/** Um servidor próprio nesta máquina também é local. */
export const sttWhere = ({ kind, base_url }: Pick<Config['stt'], 'kind' | 'base_url'>) =>
  kind === 'custom' && isLoopback(base_url) ? 'local' : kind
export const llmWhere = ({ kind, base_url }: Pick<Config['llm'], 'kind' | 'base_url'>) =>
  (kind === 'custom' && isLoopback(base_url)) || (kind === 'ollama' && (!base_url.trim() || isLoopback(base_url))) ? 'local' : kind
/** Completa frases como "áudio transcrito ...". */
export const doneAt = (where: string) => (where === 'local' ? t('neste computador') : t('por {onde}', { onde: whereText(where) }))
/** Para onde vão as palavras do dicionário. */
export function wordsGoTo(config: Pick<Config, 'stt' | 'llm'>) {
  const names = [...new Set([sttWhere(config.stt), llmWhere(config.llm)])].filter((w) => w !== 'local').map(providerName)
  return (
    t('As palavras do dicionário ficam guardadas aqui, mas vão junto com o áudio para quem transcreve e com o texto para quem revisa.') + ' ' +
    (names.length ? t('Com as escolhas de agora: {nomes}.', { nomes: new Intl.ListFormat(locale()).format(names) }) : t('Com as escolhas de agora, os dois rodam neste computador.'))
  )
}

/** Volume percebido de 0 a 1: -50 dB é silêncio, -10 dB é fala forte. */
export const loudness = (rms: number) =>
  rms > 0 ? Math.min(1, Math.max(0, (20 * Math.log10(rms) + 50) / 40)) : 0
