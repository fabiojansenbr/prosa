import { call, on, type Events, type LocalModel, type LocalStatus } from './api'
import { errorText } from './format'
import { fits } from './local'

// A transferência continua mesmo quando a pessoa sai de Modelos.
class Motor {
  status = $state.raw<LocalStatus>()
  progress = $state.raw<Events['download']>()
  failure = $state('')
  unavailable = $state('')
  cancelling = $state(false)
  busy = $state(false)
  #request = 0
  #running = Promise.resolve()

  listen() {
    const changed = on('local', () => void this.refresh())
    const changedBytes = on('download', (p) => {
      if (p.id === this.progress?.id) this.progress = p
    })
    return () => { changed(); changedBytes() }
  }

  async refresh() {
    const request = ++this.#request
    try {
      const status = await call('local_status')
      if (request !== this.#request) return
      this.status = status
      this.unavailable = ''
    } catch (e) {
      if (request !== this.#request) return
      this.status = undefined
      this.unavailable = errorText(e)
    }
  }

  /** Volta quando nada mais depende desta página, nem a escolha do modelo que está baixando. */
  async idle() {
    while (this.busy) await this.#running
  }

  run(action: () => Promise<void>) {
    return this.busy ? Promise.resolve() : (this.#running = this.#run(action))
  }
  async #run(action: () => Promise<void>) {
    this.busy = true
    this.failure = ''
    try {
      await action()
    } catch (e) {
      this.failure = errorText(e)
    } finally {
      await this.refresh()
      this.busy = false
    }
  }

  download({ id }: LocalModel, choose: () => Promise<void>) {
    return this.run(async () => {
      await this.refresh()
      const model = this.status?.models.find((m) => m.id === id)
      if (!this.status || !model || !fits(this.status.free, model.size, model.partial)) return
      this.progress = { id, done: model.partial, total: model.size }
      try {
        await call('local_download', { id })
        // O arquivo já chegou: não ofereça cancelar enquanto a escolha é salva.
        this.progress = undefined
        // Cancelar no último instante: o arquivo fica, mas quem desistiu não troca de modelo.
        if (!this.cancelling) await choose()
      } catch (e) {
        if (!this.cancelling && (e as { kind?: string })?.kind !== 'cancelled') throw e
      } finally {
        this.progress = undefined
        this.cancelling = false
      }
    })
  }

  async cancel() {
    if (!this.progress || this.cancelling) return
    this.cancelling = true
    try {
      await call('local_download_cancel')
    } catch (e) {
      this.cancelling = false
      this.failure = errorText(e)
    }
  }
}

export const motor = new Motor()
