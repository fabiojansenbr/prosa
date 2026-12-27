import { invoke } from '@tauri-apps/api/core'
import { inTauri } from './api'
import type { LlmKind } from './api'
import type { Content, Intelligence, Translation } from './assistant'
import { t } from './texto'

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
  project: string
  files: number
  revision: number
  partial: string
  meeting: boolean
  automatic: boolean
  mic: boolean
  discreet: boolean
  caption: string
  translation: Translation | null
  target: string
  translating: boolean
  translation_error: boolean
  has_card: boolean
  provider: LlmKind | null
  can_suggest: boolean
}
type Action = { translate: { target: string } } | { mic: { enabled: boolean } } | { automatic: { enabled: boolean } } | { discreet: { enabled: boolean } } | { suggest: { question: string } } | 'pause' | 'resume' | 'stop' | 'open' | 'discard' | 'summarize' | { mark: { text: string } } | { start: { intelligence: Intelligence; target: string; output: string; meeting: boolean; mic: boolean; automatic: boolean; discreet: boolean } }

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
  content = $state<Content>({ lines: [], notes: [], summary: '', writing: false, warning: '' })
  watch(panel = false) {
    let revision = -1
    let stopped = false
    let timer = 0
    const read = async () => {
      try {
        if (inTauri) {
          this.status = await invoke<Status>('assistant_status')
          if (panel && revision !== this.status.revision) {
            this.content = await invoke<Content>('assistant_content')
            revision = this.status.revision
          }
        }
        else this.failure = t('Disponível no aplicativo instalado.')
      } catch (e) { this.failure = String(e) }
      if (!stopped) timer = window.setTimeout(read, 300)
    }
    void read()
    return () => { stopped = true; clearTimeout(timer) }
  }
}
