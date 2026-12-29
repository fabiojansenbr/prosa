import { SvelteMap } from 'svelte/reactivity'
import { t } from './texto'
import { motor } from './motor.svelte'
import { issue } from './sobre'
import { call, listening, on, type Config, type State } from './api'
import { errorText } from './format'

export const PAGES = ['inicio', 'historico', 'dicionario', 'estilo', 'modelos', 'ajustes', 'assistente'] as const
export type Page = (typeof PAGES)[number]
export const PAGE_NAME: Record<Page, string> = {
  assistente: t('Assistente'), inicio: t('Início'), historico: t('Histórico'), dicionario: t('Dicionário'), estilo: t('Estilo'), modelos: t('Modelos'), ajustes: t('Ajustes'),
}

export interface Toast { id: number; text: string; bad?: boolean; undo?: () => void; end?: () => void }

/** O que decide para onde vão a voz e o texto, e o que fica guardado. */
const privacy = (c: Config) => JSON.stringify([
  c.stt.kind, c.llm.kind, c.llm.web_search, c.cleanup, c.app_rules.map((r) => [r.app, r.cleanup]),
  c.send_app_context, c.learn_style, c.learn_words, c.retention, c.keep_audio, c.microphone, c.voice_profile, c.skip_ready, c.developer_mode,
])

/** A troca de idioma recarrega a janela; ela volta à mesma página. */
const RETURN = 'pagina'
const first = (new URLSearchParams(globalThis.location?.search).get('pagina') ?? globalThis.sessionStorage?.getItem(RETURN)) as Page

class App {
  config = $state<Config>()
  status = $state<State>({ phase: 'idle', mode: 'dictate', elapsed_ms: 0, remaining_ms: 0, where: '', text_where: '' })
  page = $state<Page>(PAGES.includes(first) ? first : 'inicio')
  toasts = $state<Toast[]>([])
  failure = $state('')
  /** Sobe quando o dicionário muda fora da página dele. */
  wordsRev = $state(0)
  /** O último texto mandado ao Rust. */
  #saved = ''
  /** O último que ele confirmou, ao qual se volta se uma mudança falhar. */
  #stored = ''
  #queue = Promise.resolve()
  #timer = 0
  #next = 1
  #leaving = false

  async load() {
    this.failure = ''
    try {
      const [config, status] = await Promise.all([call('get_config'), call('get_status')])
      this.#saved = this.#stored = JSON.stringify(config)
      this.config = config
      this.status = status
    } catch (e) {
      this.failure = errorText(e)
    }
  }

  /** Outra janela (a faixa) também muda preferências; sem isto, salvar aqui as desfaria. */
  async refresh() {
    await this.#queue
    const known = this.#saved
    if (!this.config || JSON.stringify(this.config) !== known) return
    const fresh = await call('get_config').catch(() => null)
    if (!fresh || this.#saved !== known || JSON.stringify(this.config) !== known) return
    const text = JSON.stringify(fresh)
    if (text !== known) [this.#saved, this.#stored, this.config] = [text, text, fresh]
  }

  /** Chamado dentro de um `$effect`: serializar lê todos os campos e o torna dependente deles. */
  autosave() {
    const text = JSON.stringify(this.config)
    if (!text || text === this.#saved) return
    clearTimeout(this.#timer)
    // Quem escolhe "Neste computador" e já aperta o atalho não pode mandar a voz para a nuvem.
    if (privacy(JSON.parse(text)) !== privacy(JSON.parse(this.#saved))) return void this.flush()
    this.#timer = window.setTimeout(() => void this.flush(), 250)
  }

  /** Volta quando tudo que foi mudado até aqui já vale. Uma de cada vez: a ordem importa. */
  flush(): Promise<void> {
    clearTimeout(this.#timer)
    const text = JSON.stringify(this.config)
    if (!text || text === this.#saved) return this.#queue
    this.#saved = text
    const save = async () => {
      try {
        await call('set_config', { config: JSON.parse(text) })
        this.#stored = text
      } catch (e) {
        if (this.#saved === text) [this.#saved, this.config] = [this.#stored, JSON.parse(this.#stored)]
        this.fail(e, t('A mudança não foi salva.'))
      }
    }
    return (this.#queue = this.#queue.then(save))
  }

  /** A janela vai fechar: não dá para esperar a mudança anterior ser confirmada. */
  leave() {
    clearTimeout(this.#timer)
    const text = JSON.stringify(this.config)
    if (text && text !== this.#stored) void call('set_config', { config: JSON.parse(text) }).catch(() => {})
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

  async copy(text: string, said = t('Copiado.')) {
    try {
      await call('copy', { text })
      this.say(said)
    } catch (e) {
      this.fail(e)
    }
  }
  async report(failure?: string | null) {
    try {
      await this.open(issue(await call('about'), failure))
    } catch (e) {
      this.fail(e)
    }
  }
  async open(url: string) {
    try {
      await call('open_url', { url })
    } catch {
      await this.copy(url, t('Não consegui abrir o navegador. O endereço foi copiado.'))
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

  /** O idioma mudou: a página recomeça, e nada do que ela controla pode ficar para trás. */
  async relabel() {
    // O Rust também trocou os sites e os idiomas de destino que ainda eram os de fábrica.
    await this.flush()
    await this.refresh()
    if (this.#leaving) return
    this.#leaving = true
    if (motor.progress) this.say(t('Esta janela muda de idioma quando o download terminar.'))
    await motor.idle()
    // Sem esperar a mudança ser confirmada, sair da página a mandaria de novo.
    await this.flush()
    // A página nova não saberia que o microfone está aberto.
    await call('mic_test', { on: false }).catch(() => {})
    sessionStorage.setItem(RETURN, this.page)
    location.reload()
  }

  listen() {
    const settings = async () => {
      if (await call('take_assistant')) this.page = 'assistente'
      else if (await call('take_settings')) this.page = 'ajustes'
    }
    const offs = [
      motor.listen(),
      on('settings', settings),
      on('language', () => void this.relabel()),
      on('microphone', (id) => {
        if (this.config) this.config.microphone = id
      }),
      on('state', (s) => (this.status = s)),
      on('error', (e) => this.fail(e)),
      on('notice', ({ text, undo }) => {
        this.wordsRev++
        this.say(text, undo?.length ? { undo: () => void this.forget(undo) } : {})
      }),
    ]
    // A bandeja pode ter criado a janela antes de haver ouvintes.
    void listening().then(settings).catch((e) => this.fail(e))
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
  #pending = new SvelteMap<number, number[]>()
  get pending() { return this.#pending.size > 0 }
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
      const restored = new Set(ids)
      this.ids = this.ids.filter((id) => !restored.has(id))
    }
    const toast = app.say(text, {
      undo: restore,
      end: () => {
        this.#erase(ids).then(() => this.#pending.delete(toast)).catch((e) => {
          restore()
          app.fail(e)
        })
      },
    })
    this.#pending.set(toast, ids)
  }
}
export const historyBin = new Bin((ids) => call('history_delete', { ids }))
export const wordBin = new Bin(async (ids) => {
  await call('words_delete', { ids })
  app.wordsRev++
})
