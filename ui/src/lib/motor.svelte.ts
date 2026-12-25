import { call, on, type Events, type LocalModel, type LocalStatus } from './api'
import { errorText } from './format'
import { fits } from './local'

// A transferência continua mesmo quando a pessoa sai de Modelos.
class Motor {
  status = $state.raw<LocalStatus>()
  progress = $state.raw<Events['download']>()
  saved = $state<Record<string, number>>({})
  failure = $state('')
  unavailable = $state('')
  cancelling = $state(false)
  busy = $state(false)
  #request = 0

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

  async run(action: () => Promise<void>) {
    if (this.busy) return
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

  download({ id, size }: LocalModel, choose: () => Promise<void>) {
    return this.run(async () => {
      await this.refresh()
      if (!this.status || !fits(this.status.free, size, this.saved[id])) return
      this.progress = { id, done: this.saved[id] ?? 0, total: size }
      try {
        await call('local_download', { id })
        delete this.saved[id]
        await choose()
      } catch (e) {
        if (this.cancelling || (e as { kind?: string })?.kind === 'cancelled') this.saved[id] = this.progress.done
        else throw e
      } finally {
        this.progress = undefined
        this.cancelling = false
      }
    })
  }

  async cancel() {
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
