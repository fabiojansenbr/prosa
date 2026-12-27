import { invoke } from '@tauri-apps/api/core'
import { inTauri } from './api'
import { t } from './texto'

export type Device = { id: string; name: string }
const labels = {
  idle: t('Desligado'), starting: t('Preparando'), listening: t('Ouvindo'),
  pausing: t('Pausando'), paused: t('Pausado'), stopping: t('Finalizando'), review: t('Revisão'),
}
type Status = {
  phase: keyof typeof labels
  elapsed: number
  level: number
  output: string
  error: string
  gap: boolean
}
type Action = 'pause' | 'resume' | 'stop' | 'open' | 'discard' | { start: { output: string } }

export class Assistant {
  status = $state<Status>()
  label = $derived(this.status ? labels[this.status.phase] : labels.starting)
  paused = $derived(this.status?.phase === 'paused')
  active = $derived(this.paused || this.status?.phase === 'listening')
  failure = $state('')
  async act(action: Action) {
    try {
      this.failure = ''
      await invoke('assistant_control', { action })
    } catch (e) { this.failure = String(e) }
  }
  watch() {
    let stopped = false
    let timer = 0
    const read = async () => {
      try {
        if (inTauri) this.status = await invoke<Status>('assistant_status')
        else this.failure = t('Disponível no aplicativo instalado.')
      } catch (e) { this.failure = String(e) }
      if (!stopped) timer = window.setTimeout(read, 300)
    }
    void read()
    return () => { stopped = true; clearTimeout(timer) }
  }
}
