import { invoke } from '@tauri-apps/api/core'
import { inTauri } from './api'
import type { Content, Intelligence, Translation, Role, ModelLabel } from './assistant'
import { t } from './texto'

const labels = {
  idle: t('Desligado'), starting: t('Preparando'), listening: t('Ouvindo'),
  pausing: t('Pausando'), paused: t('Pausado'), stopping: t('Finalizando'), review: t('Revisão'), refining:t('Refazendo transcrição…'),
}
export type Speech = { model:string; device:string; language:string; terms:string; instant:boolean }
export type Archive = { title: string; group: string; days: number; voices:boolean; audio: boolean }
export type Saved = Archive & { id: number; created: number; elapsed: number; meeting: boolean; interrupted: boolean; gap: boolean }
type Status = {
  record: Saved
  refined_ms:number
  save_error: boolean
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
  earlier: string
  translation: Translation | null
  earlier_translation: Translation | null
  target: string
  translating: boolean
  translation_error: string
  has_card: boolean
  models: Record<Role, ModelLabel>
  can_suggest: boolean
}
type Action = { drag: { origin: [number, number] } } | {refine:{speech:Speech}} | 'cancel_refine' | {correct:{line:number;text:string}} | {speaker:{line:number;voice:number}} | {name:{voice:number;name:string}} | { ask: { question:string; sessions:number[] } } | { translate: { target: string } } | { mic: { enabled: boolean } } | { automatic: { enabled: boolean } } | { discreet: { enabled: boolean } } | { suggest: { question: string } } | 'pause' | 'resume' | 'stop' | 'open' | 'close' | 'discard' | 'summarize' | { mark: { text: string } } | { start: { speech:Speech; archive: Archive; intelligence: Intelligence; target: string; output: string; meeting: boolean; mic: boolean; automatic: boolean; discreet: boolean } }

export class Assistant {
  status = $state<Status>()
  label = $derived(this.status ? labels[this.status.phase] : labels.starting)
  paused = $derived(this.status?.phase === 'paused')
  active = $derived(this.paused || this.status?.phase === 'listening')
  failure = $state('')
  #startingSummary = false
  voicePending = $state(false)
  #voiceStale = $state(false)
  voiceBusy = $derived(this.voicePending || this.#voiceStale)
  #contentRequest = 0
  async #reloadContent() {
    if (this.#startingSummary) return false
    const request = ++this.#contentRequest
    const revision = this.status?.revision
    const content = await invoke<Content>('assistant_content')
    // Uma leitura periódica iniciada antes da correção pode chegar por último.
    if (request !== this.#contentRequest) return false
    this.content = { ...content, revision }
    this.#voiceStale = false
    return true
  }

  async act(action: Action) {
    if (action === 'summarize') {
      if (this.content.writing) return
      // Invalida a prévia e as consultas anteriores antes de esperar pelo IPC.
      this.#startingSummary = true
      this.#contentRequest++
      this.content.writing = true
      this.content.revision = undefined
    }
    const correction = typeof action === 'object' && ('correct' in action || 'speaker' in action || 'name' in action)
    if (correction) {
      if (this.voiceBusy) return
      this.voicePending = true
    }
    try {
      this.failure = ''
      await invoke('assistant_control', { action })
      if (correction) {
        // Se a leitura falhar, a próxima consulta tenta de novo antes de liberar a exportação.
        this.#voiceStale = true
        await this.#reloadContent()
      }
    } catch (e) { this.failure = String(e) }
    finally {
      if (correction) this.voicePending = false
      if (action === 'summarize') this.#startingSummary = false
    }
  }
  content = $state<Content>({ lines: [], notes: [], summary: '', writing: false, warning: '' })
  watch(panel = false) {
    let stopped = false
    let timer = 0
    const read = async () => {
      try {
        if (inTauri) {
          this.status = await invoke<Status>('assistant_status')
          if (panel && !this.voicePending && (this.#voiceStale || this.content.revision !== this.status.revision)) {
            await this.#reloadContent()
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
