import type { Content, Point, TaskField } from './assistant'
import { clock } from './format'
import { t } from './texto'

export function taskSources(data: Content, point: Point) {
  const speech = (id: number) => {
    const line = data.lines[id]
    if ((line?.kind === 'mic' || line?.kind === 'system') && line.text.trim()) return line
  }
  const field = (item?: TaskField) => {
    if (!item?.confirmed || !item.text.trim()) return
    const source = speech(item.line)
    if (source?.text.includes(item.text)) return { ...item, source }
  }
  const action = speech(point.line)
  if (point.kind !== 'task' || !action || data.outdated || data.writing) return
  return { action, owner: field(point.owner), deadline: field(point.deadline) }
}

type Selection = { title: string; owner: boolean; deadline: boolean; date: string }
type Preview = { title: string; description: string; date: string }

export function calendarDate(text: string) {
  if (!/^[1-9]\d{3}-\d{2}-\d{2}$/.test(text)) return ''
  const date = new Date(text + 'T00:00:00Z')
  return Number.isFinite(date.getTime()) && date.toISOString().startsWith(text) ? text : ''
}

export function taskPreview(sources: ReturnType<typeof taskSources>, selection: Selection): Preview | undefined {
  const title = selection.title.replace(/[\x00-\x1f\x7f]/g, ' ').trim()
  if (!sources || !title || [...title].length > 800) return
  const description = [t('Transcrição') + ' · ' + clock(sources.action.at)]
  const { owner, deadline } = sources
  if (owner && selection.owner) description.push(t('Responsável') + ' · ' + owner.text + ' · ' + clock(owner.source.at))
  let date = ''
  if (deadline && selection.deadline) {
    description.push(t('Prazo') + ' · ' + deadline.text + ' · ' + clock(deadline.source.at))
    if (selection.date && !calendarDate(selection.date)) return
    date = selection.date
  }
  return { title, description: description.join('\n'), date }
}

// RFC 5545. Dobra em até 75 octetos, contando o espaço da continuação e
// mantendo cada caractere UTF-8 inteiro. Só o título e a descrição são TEXT.
function fold(line: string) {
  const encoder = new TextEncoder()
  let bytes = 0
  let result = ''
  for (const char of line) {
    const length = encoder.encode(char).length
    if (bytes + length > 75) {
      result += '\r\n '
      bytes = 1
    }
    result += char
    bytes += length
  }
  return result
}

function escapeText(text: string) {
  return text.replace(/[\\;,]/g, '\\$&').replace(/\r\n?|\n/g, '\\n').replace(/[\x00-\x1f\x7f]/g, ' ')
}

export function taskFile(preview: Preview) {
  const uid = Array.from(crypto.getRandomValues(new Uint8Array(16)), n => n.toString(16).padStart(2, '0')).join('')
  const stamp = new Date().toISOString().replace(/[-:]|\.\d{3}/g, '')
  const due = calendarDate(preview.date)
  const lines = [
    'BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//Prosa//VTODO//EN', 'BEGIN:VTODO',
    'UID:' + uid + '@prosa.invalid', 'DTSTAMP:' + stamp, 'SUMMARY:' + escapeText(preview.title),
    'DESCRIPTION:' + escapeText(preview.description),
    ...(due ? ['DUE;VALUE=DATE:' + due.replaceAll('-', '')] : []),
    'END:VTODO', 'END:VCALENDAR',
  ]
  return new Blob([lines.map(fold).join('\r\n') + '\r\n'], { type: 'text/calendar;charset=utf-8' })
}
