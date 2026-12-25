import { motor } from './motor.svelte'
import { call, on, type Config, type State } from './api'
import { errorText } from './format'

export const PAGES = ['inicio', 'historico', 'dicionario', 'estilo', 'modelos', 'ajustes'] as const
export type Page = (typeof PAGES)[number]
export const PAGE_NAME: Record<Page, string> = {
  inicio: 'Início', historico: 'Histórico', dicionario: 'Dicionário', estilo: 'Estilo', modelos: 'Modelos', ajustes: 'Ajustes',
}

export interface Toast { id: number; text: string; bad?: boolean; undo?: () => void; end?: () => void }

const first = new URLSearchParams(globalThis.location?.search).get('pagina') as Page

class App {
  config = $state<Config>()
  status = $state<State>({ phase: 'idle', mode: 'dictate', elapsed_ms: 0, remaining_ms: 0, where: '', text_where: '' })
  page = $state<Page>(PAGES.includes(first) ? first : 'inicio')
  toasts = $state<Toast[]>([])
  failure = $state('')
  /** Sobe quando o dicionário muda fora da página dele. */
  wordsRev = $state(0)
  #saved = ''
  #timer = 0
  #next = 1

  async load() {
    this.failure = ''
    try {
      const [config, status] = await Promise.all([call('get_config'), call('get_status')])
      this.#saved = JSON.stringify(config)
      this.config = config
      this.status = status
    } catch (e) {
      this.failure = errorText(e)
    }
  }

  /** Outra janela (a faixa) também muda preferências; sem isto, salvar aqui as desfaria. */
  async refresh() {
    if (!this.config || JSON.stringify(this.config) !== this.#saved) return
    const fresh = await call('get_config').catch(() => null)
    if (!fresh || JSON.stringify(this.config) !== this.#saved) return
    const text = JSON.stringify(fresh)
    if (text !== this.#saved) [this.#saved, this.config] = [text, fresh]
  }

  /** Chamado dentro de um `$effect`: serializar lê todos os campos e o torna dependente deles. */
  autosave() {
    const text = JSON.stringify(this.config)
    if (!text || text === this.#saved) return
    clearTimeout(this.#timer)
    this.#timer = window.setTimeout(() => void this.flush(), 250)
  }

  async flush() {
    clearTimeout(this.#timer)
    const text = JSON.stringify(this.config)
    if (!text || text === this.#saved) return
    const before = this.#saved
    this.#saved = text
    try {
      await call('set_config', { config: JSON.parse(text) })
    } catch (e) {
      if (this.#saved === text) [this.#saved, this.config] = [before, JSON.parse(before)]
      this.fail(e, 'A mudança não foi salva.')
    }
  }

  say(text: string, more: Partial<Toast> = {}) {
    const toast = { id: this.#next++, text, ...more }
    this.toasts.push(toast)
    return toast.id
  }
  fail(e: unknown, prefix = '') {
    this.say([prefix, errorText(e)].filter(Boolean).join(' '), { bad: true })
  }
  /** `undone` pula `end`, que é o que acontece quando o aviso some sozinho. */
  dismiss(id: number, undone = false) {
    const toast = this.toasts.find((t) => t.id === id)
    this.toasts = this.toasts.filter((t) => t.id !== id)
    if (undone) toast?.undo?.()
    else toast?.end?.()
  }

  async copy(text: string, said = 'Copiado.') {
    try {
      await call('copy', { text })
      this.say(said)
    } catch (e) {
      this.fail(e)
    }
  }
  async open(url: string) {
    try {
      await call('open_url', { url })
    } catch {
      await this.copy(url, 'Não consegui abrir o navegador. O endereço foi copiado.')
    }
  }

  async forget(ids: number[]) {
    try {
      await call('words_delete', { ids })
      this.wordsRev++
    } catch (e) {
      this.fail(e)
    }
  }

  listen() {
    const offs = [
      motor.listen(),
      on('state', (s) => (this.status = s)),
      on('error', (e) => this.fail(e)),
      on('notice', ({ text, undo }) => {
        this.wordsRev++
        this.say(text, undo?.length ? { undo: () => void this.forget(undo) } : {})
      }),
    ]
    return () => offs.forEach((off) => off())
  }
}
export const app = new App()

/**
 * Apagar com desfazer: o item some da tela na hora e só é apagado de verdade quando o aviso
 * acaba, porque o banco não tem como devolver áudio nem a origem da palavra.
 */
export class Bin {
  ids = $state<number[]>([])
  #pending = new Map<number, number[]>()
  #erase: (ids: number[]) => Promise<unknown>

  constructor(erase: (ids: number[]) => Promise<unknown>) {
    this.#erase = erase
    globalThis.addEventListener?.('pagehide', () => [...this.#pending.keys()].forEach((id) => app.dismiss(id)))
  }
  has = (id: number) => this.ids.includes(id)
  drop(ids: number[], text: string) {
    this.ids.push(...ids)
    const restore = () => {
      this.#pending.delete(toast)
      this.ids = this.ids.filter((id) => !ids.includes(id))
    }
    const toast = app.say(text, {
      undo: restore,
      end: () => {
        this.#pending.delete(toast)
        this.#erase(ids).catch((e) => {
          restore()
          app.fail(e)
        })
      },
    })
    this.#pending.set(toast, ids)
  }
}
export const historyBin = new Bin((ids) => call('history_delete', { ids }))
export const wordBin = new Bin((ids) => call('words_delete', { ids }))
