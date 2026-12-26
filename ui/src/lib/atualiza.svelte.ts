import { app } from './app.svelte'
import { call, on, type UpdateStatus } from './api'
import { repo } from './sobre'

/** A versão nova, para o Início e para os Ajustes. */
class Atualiza {
  status = $state.raw<UpdateStatus>()
  readonly busy = $derived(!!this.status && this.status.phase !== 'idle')

  listen() {
    const off = on('update', (s) => (this.status = s))
    void call('update_status').then((s) => (this.status ??= s)).catch(() => {})
    return off
  }

  async check() {
    try {
      await call('update_check')
    } catch (e) {
      app.fail(e)
    }
  }

  async install() {
    if (this.status?.way === 'manual') return app.open(`${repo}/releases/latest`)
    try {
      await app.flush()
      await call('update_install')
    } catch (e) {
      // Fechou a janela da senha: não há o que explicar, e o comando já está na tela.
      if ((e as { kind?: string })?.kind !== 'cancelled') app.fail(e)
    }
  }

  notes = () => app.open(`${repo}/releases/tag/v${this.status?.version}`)
}
export const atualiza = new Atualiza()
