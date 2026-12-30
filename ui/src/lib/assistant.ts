import type { Config } from './api'
import { isLoopback } from './address'
import { clock } from './format'
import { LANGS } from './langs'
import { t } from './texto'

export type Line = { speaker?:string; at: number; text: string; kind: 'mark' | 'pause' | 'note' | 'system' | 'mic' }
export type Preview = { name: string; files: string[]; skipped: string[]; limited: boolean }
type Hit = { path: string; first: number; last: number; body: string }
type Reply = { question: string; answer: string; evidence?: { claim: string | null; quote: string }[] }
export type Card = Reply & { hits: Hit[]; pending: boolean }
export type Translation = { text: string; lang: string; at: number }
export const categories = {
  chapter: t('Capítulos'), decision: t('Decisões'), task: t('Próximos passos'), question: t('Questões em aberto'),
  concept: t('Conceitos'), example: t('Exemplos'), study: t('Perguntas para revisar'), flashcard: t('Cartões de estudo'), glossary: t('Glossário'),
}
export type TaskField = { text: string; line: number; confirmed: boolean }
export type Point = { kind: keyof typeof categories; text: string; line: number; owner?: TaskField; deadline?: TaskField }
export type Source = { kind:'file'; path:string; first:number; last:number } | { kind:'speech'; session:number; title:string; line:number; at:number }
export type Turn = Reply & { sources: Source[] }
export type Content = { revision?: number; recognition?:string; device?:string; outdated?:boolean; originals?:Record<number,string>; speakers?:Record<number,number>; names?:Record<number,string>; chat?: Turn[]; points?: Point[]; translations?: Record<number, Translation>; card?: Card; lines: Line[]; notes: Line[]; summary: string; writing: boolean; warning: string }
export const origin = (line: Line) => line.speaker || ({
  mark: t('Destaque'), pause: t('Pausa'), note: t('Nota'), system: t('Sistema'), mic: t('Microfone'),
})[line.kind]

export function withTranslations(data: Content) {
  return data.lines.map((line, i) => {
    const voice = data.speakers?.[i]
    const speaker = voice ? data.names?.[voice] || t('Voz {n}',{n:voice}) : undefined
    return { ...line, speaker, voice, translation: data.translations?.[i] }
  })
}

/** A pergunta padrão das sugestões: a fala do sistema mais recente, em qualquer ordem de `lines`. */
export const latestSystem = (lines: Line[]) =>
  lines.reduce<Line | undefined>((last, line) => line.kind === 'system' && (!last || line.at > last.at) ? line : last, undefined)?.text ?? ''

export function markdown(data: Content, transcript: boolean) {
  const section = (heading: string, lines: Line[]) => lines.length
    ? ['## ' + heading, [...lines].sort((a,b) => a.at-b.at).map(l => '- **' + clock(l.at) + ' · ' + origin(l) + '** ' + l.text).join('\n')]
    : []
  const points = Object.entries(categories).flatMap(([kind,label]) => {
    const rows = data.points?.filter(p=>p.kind===kind && data.lines[p.line])
    return rows?.length ? ['## '+label,rows.map(p=>'- '+clock(data.lines[p.line].at)+' · '+p.text).join('\n')] : []
  })
  return ['# Prosa', data.outdated ? t('A transcrição foi corrigida. Refaça a análise para atualizar o resumo. As respostas anteriores foram preservadas.') : '', data.summary, ...points, ...section(t('Notas'), data.notes),
    ...(transcript ? section(t('Transcrição'), withTranslations(data).map(l => ({
      ...l, text: l.translation ? l.text + '\n  - **' + l.translation.lang + '** ' + l.translation.text : l.text,
    }))) : [])].filter(Boolean).join('\n\n') + '\n'
}

export const roles = ['translation', 'summary', 'suggestions'] as const
export type Role = typeof roles[number]
export type Mode = 'off' | 'configured' | 'haiku' | 'sonnet' | `local:${string}`
export type Choices = Record<Role, Mode>
export type ModelLabel = [Config['llm']['kind'], string] | null
export const external = (mode: Mode) => mode !== 'off' && !mode.startsWith('local:')
export function choice(mode: Mode) {
  return mode.startsWith('local:') ? { local: mode.slice(6) } : mode
}
export type Intelligence = Record<Role, ReturnType<typeof choice>> & {
  expected: Config['llm'] | null; share_project: boolean
}

export const isClaude = (cfg: Config['llm']) => cfg.kind === 'anthropic' || cfg.kind === 'claude_cli'

export function localOllama(cfg: Config['llm']) {
  return cfg.kind === 'ollama' && (!cfg.base_url.trim() || isLoopback(cfg.base_url)) && !cfg.model.toLowerCase().includes('cloud')
}

export function sessionAI(modes: Choices, cfg: Config['llm'], consent: boolean, share: boolean): Intelligence | null {
  const remote = roles.some(role => external(modes[role]))
  if (remote && (!consent || cfg.kind === 'antigravity_cli')) return null
  return {
    translation: choice(modes.translation), summary: choice(modes.summary), suggestions: choice(modes.suggestions),
    expected: remote ? { ...cfg } : null, share_project: external(modes.suggestions) && share,
  }
}

export type Options = {
  meeting: boolean; mic: boolean; automatic: boolean; discreet: boolean; voices: boolean; audio: boolean
  days: number; byApp: boolean; output: string; language: string; target: string; modes: Choices
}
const KEY = 'assistant.options'

/** As opções da última escuta. O título, os termos e as autorizações de envio valem para uma sessão só e não entram. */
export function rememberOptions(options: Options) {
  localStorage.setItem(KEY, JSON.stringify(options))
}

/** O que não existe mais, como um modelo do provedor anterior, volta ao padrão. */
export function recallOptions(cfg: Config['llm']): Options | null {
  let last: Partial<Options> | null
  try { last = JSON.parse(localStorage.getItem(KEY) ?? 'null') } catch { return null }
  if (!last || typeof last !== 'object') return null
  const lang = (code: unknown) => LANGS.find(l => l.code === code)?.code ?? ''
  const mode = (role: Role): Mode => {
    const saved: unknown = last.modes?.[role]
    if (typeof saved !== 'string') return 'off'
    if (saved.startsWith('local:')) return saved as Mode
    if (saved === 'configured') return localOllama(cfg) || cfg.kind === 'antigravity_cli' ? 'off' : saved
    if (saved === 'haiku' || saved === 'sonnet') return isClaude(cfg) ? saved : 'off'
    return 'off'
  }
  return {
    meeting: last.meeting === true, mic: last.mic === true, automatic: last.automatic === true,
    discreet: last.discreet === true, voices: last.voices === true, audio: last.audio === true,
    days: [-1, 7, 30, 90].find(n => n === last.days) ?? 0,
    byApp: last.byApp === true, output: typeof last.output === 'string' ? last.output : '',
    language: lang(last.language), target: lang(last.target),
    modes: { translation: mode('translation'), summary: mode('summary'), suggestions: mode('suggestions') },
  }
}

export type Device = { id: string; name: string; active: boolean; preferred: boolean }

export function autoOutput(devices: Device[]) {
  devices = devices.filter(d => !d.id.startsWith('app:'))
  const playing = devices.filter(d => d.active)
  const choices = playing.length ? playing : devices
  return choices.find(d => d.preferred) ?? (choices.length === 1 ? choices[0] : undefined)
}

export function selectedOutput(devices: Device[], byApp: boolean, selection: string) {
  if (!selection) return byApp ? undefined : autoOutput(devices)?.id
  if (byApp !== selection.startsWith('app:')) return undefined
  return devices.find(d => d.id === selection)?.id
}

export function outputLabel(device: Device) {
  const name = device.name.replace(/^(?:Monitor of|Monitor de|Monitor do|Monitor da)\s+/i, '').trim()
  if (/bluez[_-]/i.test(device.id)) {
    const model = name.replace(/^soundcore\b/i, 'Soundcore')
    return /bluetooth/i.test(model) ? model : model + ' (Bluetooth)'
  }
  const hdmi = name.match(/HDMI(?:\s*\/\s*DisplayPort)?\s*(\d*)[^[]*(?:\[([^\]]+)\])?/i)
  if (hdmi) return ['HDMI', hdmi[1], hdmi[2] && '· ' + hdmi[2]].filter(Boolean).join(' ')
  if (/\b(?:speaker|speakers|alto-falantes?)$/i.test(name) && /alsa_output[.]pci/i.test(device.id)) return t('Alto-falantes internos')
  return name || device.name
}
