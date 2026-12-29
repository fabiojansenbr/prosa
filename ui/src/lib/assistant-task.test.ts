import { expect, it } from 'vitest'
import type { Content, Point } from './assistant'
import { calendarDate, taskFile, taskPreview, taskSources } from './assistant-task'

const data: Content = {
  summary: 'Resumo reservado', notes: [], warning: '', writing: false,
  lines: [
    { at: 35000, kind: 'system', text: 'O prazo é amanhã.' },
    { at: 6000, kind: 'mic', text: 'Combinamos revisar o contrato.' },
    { at: 9000, kind: 'system', text: 'A Lia assumiu a tarefa.' },
    { at: 12000, kind: 'pause', text: 'Pausa' },
  ],
}
const point: Point = {
  kind: 'task', text: 'Revisar contrato', line: 1,
  owner: { text: 'Lia', line: 2, confirmed: true },
  deadline: { text: 'amanhã', line: 0, confirmed: true },
}
const selection = { title: 'Revisar minuta', owner: true, deadline: true, date: '' }

it('exige falas vigentes e mantém tarefas antigas sem atribuir responsável ou prazo', () => {
  for (const state of [{ outdated: true }, { writing: true }]) {
    expect(taskSources({ ...data, ...state }, point)).toBeUndefined()
  }
  for (const line of [-1, 3, 4]) expect(taskSources(data, { ...point, line })).toBeUndefined()
  expect(taskSources(data, { ...point, kind: 'decision' })).toBeUndefined()
  const old = taskSources(data, { kind: 'task', text: 'Revisar', line: 1 })
  expect(taskPreview(old, { ...selection, date: '2028-03-09' })).toEqual({
    title: selection.title, description: 'Transcrição · 0:06', date: '',
  })
  expect(taskPreview(old, { ...selection, title: ' \n' })).toBeUndefined()
  expect(taskPreview(undefined, selection)).toBeUndefined()
})

it('descarta campos sem confirmação ou ausentes da fala referenciada', () => {
  const sources = taskSources(data, {
    ...point,
    owner: { text: 'Lia', line: 2, confirmed: false },
    deadline: { text: 'amanhã', line: 1, confirmed: true },
  })
  expect(sources?.owner).toBeUndefined()
  expect(sources?.deadline).toBeUndefined()
})

it('exporta somente os campos escolhidos com o horário de cada fonte', async () => {
  const sources = taskSources(data, point)
  const preview = taskPreview(sources, selection)!
  expect(preview.description).toBe('Transcrição · 0:06\nResponsável · Lia · 0:09\nPrazo · amanhã · 0:35')
  expect(point.text).toBe('Revisar contrato')
  const body = await taskFile(preview).text()
  expect(body).not.toMatch(/DUE|ATTENDEE|ORGANIZER|METHOD|URL|reservado|assumiu|contrato/)
  const simple = taskPreview(sources, { ...selection, owner: false, deadline: false, date: '2028-05-01' })!
  expect(await taskFile(simple).text()).not.toMatch(/Lia|amanhã|DUE/)
})

it('não adivinha datas relativas ou ambíguas e não desloca a data escolhida por fuso', async () => {
  for (const date of ['amanhã', '04/07/2027', '2027-02-29', '2028-01-02T09:00Z', '2027-06-15\nDUE:0']) {
    expect(calendarDate(date)).toBe('')
  }
  const sources = taskSources(data, point)
  expect(taskPreview(sources, { ...selection, date: '2027-02-29' })).toBeUndefined()
  const preview = taskPreview(sources, { ...selection, date: '2028-02-29' })!
  expect(await taskFile(preview).text()).toContain('\r\nDUE;VALUE=DATE:20280229\r\n')
})

it('grava um VTODO em UTF-8 com CRLF, escape de TEXT e dobra de até 75 octetos', async () => {
  const text = 'Á🚲'.repeat(70)
  const file = taskFile({ title: text + ',;\\\r\nATTENDEE:fake', description: 'A\nB', date: '' })
  expect(file.type).toBe('text/calendar;charset=utf-8')
  const raw = await file.text()
  for (const line of raw.split('\r\n')) expect(new TextEncoder().encode(line).length).toBeLessThanOrEqual(75)
  const body = raw.replaceAll('\r\n ', '')
  expect(body).toMatch(/^BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:[^\r]+\r\nBEGIN:VTODO\r\n/)
  expect(body).toMatch(/\r\nUID:[a-f0-9]{32}@prosa.invalid\r\nDTSTAMP:\d{8}T\d{6}Z\r\n/)
  expect(body).toContain('SUMMARY:' + text + '\\,\\;\\\\\\nATTENDEE:fake\r\n')
  expect(body).toContain('DESCRIPTION:A\\nB\r\nEND:VTODO\r\nEND:VCALENDAR\r\n')
  expect(body).not.toMatch(/\r\nATTENDEE:|(?<!\r)\n|\r(?!\n)/)
})
