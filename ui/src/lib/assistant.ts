import { clock } from './format'
import { t } from './texto'

export type Line = { at: number; text: string; kind: 'mark' | 'pause' | 'note' | 'system' | 'mic' }
export type Content = { lines: Line[]; notes: Line[]; summary: string; writing: boolean; warning: string }
export const origin = (line: Line) => ({
  mark: t('Destaque'), pause: t('Pausa'), note: t('Nota'), system: t('Sistema'), mic: t('Microfone'),
})[line.kind]

export function markdown(data: Content, transcript: boolean) {
  const section = (heading: string, lines: Line[]) => lines.length
    ? ['## ' + heading, [...lines].sort((a,b) => a.at-b.at).map(l => '- **' + clock(l.at) + ' · ' + origin(l) + '** ' + l.text).join('\n')]
    : []
  return ['# Prosa', data.summary, ...section(t('Notas'), data.notes),
    ...(transcript ? section(t('Transcrição'), data.lines) : [])].filter(Boolean).join('\n\n') + '\n'
}
