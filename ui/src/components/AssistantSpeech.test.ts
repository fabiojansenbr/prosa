import { afterEach, describe, expect, it, vi } from 'vitest'
import { render } from 'svelte/server'
import type { LocalModel, LocalStatus } from '../lib/api'
import type { Speech } from '../lib/assistente.svelte'
import { motor } from '../lib/motor.svelte'
import AssistantSpeech, { remember, remembered, transcriptionLabel } from './AssistantSpeech.svelte'

const api = vi.hoisted(() => ({ call: vi.fn() }))
vi.mock('../lib/api', async (original) => ({ ...(await original<typeof import('../lib/api')>()), call: api.call }))

const SIZE = 38_016_698
const LABEL = 'Legendas instantâneas (experimental)'
const HELP = 'O texto aparece enquanto a pessoa fala, com um modelo de 38 MB no processador. Em Automático, o idioma é reconhecido nos primeiros segundos de fala. A releitura continua com o Whisper.'
const model = (id: string, name: string) => ({ id, name, installed: true, chosen: id === 'small-q8_0' }) as LocalModel
const status = (instant: LocalStatus['instant'], free: number | null = null): LocalStatus => ({
  models: [model('small-q8_0', 'Equilibrado')], on_card: false, devices: [{ id: 'cpu', name: 'Processador' }], device: null,
  ready: false, opening: false, pending: false, free, lighter: null, fell_back: false, error: null, instant,
})
const missing = { installed: false, size: SIZE, partial: 0 }
const speech = (instant: boolean): Speech => ({ model: '', device: 'auto', language: '', terms: '', instant })
const page = (instant: boolean, live = true) => render(AssistantSpeech, { props: { speech: speech(instant), live } }).body
const box = (body: string) => body.match(/<input type="checkbox"[^>]*>(?=\s*(?:<!--.*?-->)*\s*Legendas)/)?.[0]

afterEach(() => {
  motor.status = motor.progress = undefined
  motor.failure = ''
  api.call.mockReset()
  vi.unstubAllGlobals()
})

describe('legendas instantâneas nas opções avançadas', () => {
  it('vem desmarcada, com a frase de ajuda, sem botão e com o resumo do Whisper', () => {
    motor.status = status(missing)
    const body = page(false)
    expect(body).toContain(LABEL)
    expect(body).toContain(HELP)
    expect(box(body)).toBeDefined()
    expect(box(body)).not.toContain('checked')
    expect(body).not.toContain('Baixar ·')
    expect(body).toContain('Equilibrado · Automático')
    expect(body).not.toContain('tinyasr')
  })

  it('marcada sem o modelo, oferece o download pelo tamanho e resume como tinyasr no processador', () => {
    motor.status = status(missing)
    const body = page(true)
    expect(box(body)).toContain('checked')
    expect(body).toMatch(/<button[^>]*>\s*Baixar · 38 MB\s*<\/button>/)
    expect(body).toContain('tinyasr · Processador')
    expect(body).not.toContain('Equilibrado · Automático')
  })

  it('com o modelo instalado ou durante o download não repete o botão', () => {
    motor.status = status({ installed: true, size: SIZE, partial: 0 })
    expect(page(true)).not.toContain('Baixar ·')
    motor.status = status(missing)
    motor.progress = { id: 'tinyasr', done: SIZE / 2, total: SIZE }
    const body = page(true)
    expect(body).not.toContain('Baixar ·')
    expect(body).toMatch(/<progress[^>]*value="50"/)
    expect(body).toContain('Cancelar')
  })

  it('sem espaço avisa em vez de oferecer o download', () => {
    motor.status = status(missing, SIZE - 1)
    const body = page(true)
    expect(body).not.toContain('Baixar ·')
    expect(body).toContain('Espaço insuficiente para baixar o modelo.')
    motor.status = status({ ...missing, partial: 1 }, SIZE - 1)
    expect(page(true)).toContain('Baixar · 38 MB')
  })

  it('não aparece na releitura, que continua com o Whisper', () => {
    motor.status = status(missing)
    const body = page(true, false)
    expect(body).not.toContain(LABEL)
    expect(body).not.toContain('tinyasr')
    expect(body).toContain('Equilibrado · Automático')
  })
})

describe('opção lembrada', () => {
  it("guarda '1' em assistant.instant e apaga a chave ao desmarcar", () => {
    const kept = new Map<string, string>()
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => void kept.set(key, value),
      removeItem: (key: string) => void kept.delete(key),
    })
    expect(remembered()).toBe(false)
    remember(true)
    expect([...kept]).toEqual([['assistant.instant', '1']])
    expect(remembered()).toBe(true)
    remember(false)
    expect(kept.size).toBe(0)
    expect(remembered()).toBe(false)
    kept.set('assistant.instant', 'true')
    expect(remembered()).toBe(false)
  })
})

describe('download do modelo', () => {
  const pending = () => {
    let state = { ...missing, partial: 1000 }
    let settle!: (error?: unknown) => void
    const asked = new Promise<void>((started) => {
      api.call.mockImplementation(async (cmd: string) => {
        if (cmd === 'local_status') return status(state)
        if (cmd === 'instant_download') {
          return new Promise<void>((done, fail) => {
            settle = (error) => {
              if (error) return fail(error)
              state = { installed: true, size: SIZE, partial: 0 }
              done()
            }
            started()
          })
        }
      })
    })
    return { asked, settle: (error?: unknown) => settle(error) }
  }
  const commands = () => api.call.mock.calls.map((c) => c[0])

  it('chama instant_download com o progresso somado e para de oferecer quando termina', async () => {
    const transfer = pending()
    const running = motor.downloadInstant()
    await transfer.asked
    expect(motor.progress).toEqual({ id: 'tinyasr', done: 1000, total: SIZE })
    transfer.settle()
    await running
    expect(commands()).toEqual(['local_status', 'instant_download', 'local_status'])
    expect(motor.progress).toBeUndefined()
    expect(motor.failure).toBe('')
    expect(motor.status?.instant.installed).toBe(true)
    api.call.mockClear()
    await motor.downloadInstant()
    expect(commands()).not.toContain('instant_download')
  })

  it('cancela pelo comando de sempre, sem mostrar erro', async () => {
    const transfer = pending()
    const running = motor.downloadInstant()
    await transfer.asked
    await motor.cancel()
    expect(commands()).toContain('local_download_cancel')
    transfer.settle({ kind: 'cancelled' })
    await running
    expect(motor.failure).toBe('')
    expect(motor.progress).toBeUndefined()
    expect(motor.cancelling).toBe(false)
    expect(motor.status?.instant.installed).toBe(false)
  })

  it('mostra a falha que não é cancelamento', async () => {
    const transfer = pending()
    const running = motor.downloadInstant()
    await transfer.asked
    transfer.settle({ kind: 'network', detail: 'sem rede' })
    await running
    expect(motor.failure).not.toBe('')
    expect(motor.progress).toBeUndefined()
  })
})

describe('sessão salva', () => {
  it('mostra o tinyasr no processador e mantém os nomes do Whisper', () => {
    const models = [model('small-q8_0', 'Equilibrado')]
    expect(transcriptionLabel({ recognition: 'tinyasr · pt', device: 'cpu' }, models)).toBe('Transcrição · tinyasr · Processador')
    expect(transcriptionLabel({ recognition: 'small-q8_0 · pt', device: 'metal:Apple M2' }, models)).toBe('Transcrição · Equilibrado · Apple M2')
    expect(transcriptionLabel({ recognition: 'desconhecido · auto' }, models)).toBe('Transcrição · Whisper')
  })
})
