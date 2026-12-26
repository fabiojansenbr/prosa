import { t } from './texto'
import type { LlmKind, SttKind } from './api'

export interface Provider<K> {
  kind: K
  name: string
  /** Modelo usado quando o campo fica vazio; igual a `default_model` no Rust. */
  model: string
  keys?: string
  /** Comando que instala o login da assinatura. */
  login?: string
  plan?: string
  /** Aviso mostrado quando ele é o escolhido. */
  note?: string
}

export const STT: Provider<SttKind>[] = [
  { kind: 'local', name: t('Neste computador'), model: '' },
  { kind: 'groq', name: 'Groq', model: 'whisper-large-v3-turbo', keys: 'https://console.groq.com/keys' },
  { kind: 'open_ai', name: 'OpenAI', model: 'gpt-transcribe', keys: 'https://platform.openai.com/api-keys' },
  { kind: 'mistral', name: 'Mistral', model: 'voxtral-mini-transcribe-3-1', keys: 'https://console.mistral.ai/api-keys' },
  { kind: 'deepgram', name: 'Deepgram', model: 'nova-3', keys: 'https://console.deepgram.com' },
  { kind: 'eleven_labs', name: 'ElevenLabs', model: 'scribe_v3', keys: 'https://elevenlabs.io/app/settings/api-keys' },
  { kind: 'gemini', name: 'Gemini', model: 'gemini-transcribe-1', keys: 'https://aistudio.google.com/apikey' },
  { kind: 'open_router', name: 'OpenRouter', model: 'openai/gpt-transcribe', keys: 'https://openrouter.ai/keys' },
  { kind: 'custom', name: t('Servidor próprio'), model: 'whisper-1' },
]

export const LLM: Provider<LlmKind>[] = [
  { kind: 'anthropic', name: 'Anthropic', model: 'claude-haiku-5-5', keys: 'https://console.anthropic.com/settings/keys' },
  { kind: 'open_ai', name: 'OpenAI', model: 'gpt-6-luna', keys: 'https://platform.openai.com/api-keys' },
  { kind: 'gemini', name: 'Gemini', model: 'gemini-3.5-flash-lite', keys: 'https://aistudio.google.com/apikey' },
  { kind: 'groq', name: 'Groq', model: 'openai/gpt-oss-20b', keys: 'https://console.groq.com/keys' },
  { kind: 'open_router', name: 'OpenRouter', model: 'openai/gpt-6-luna', keys: 'https://openrouter.ai/keys' },
  { kind: 'custom', name: t('Servidor próprio'), model: '' },
  { kind: 'claude_cli', name: 'Claude Code', model: 'sonnet', plan: t('assinatura Claude'), login: 'claude',
    note: t('Deixe o modelo vazio para usar o Sonnet. Nos testes ele levou o mesmo tempo que o Haiku e acertou mais quando a pessoa se corrige no meio da fala.') },
  { kind: 'codex_cli', name: 'Codex', model: 'gpt-6-luna', plan: t('assinatura ChatGPT'), login: 'codex login' },
  { kind: 'antigravity_cli', name: 'Antigravity', model: 'gemini-helium-low', plan: t('assinatura Google AI'), login: 'agy',
    note: t('O Antigravity não tem como desligar a busca na web. O Prosa pede que ele não busque quando ela não vale e mostra na tela se ele buscar. O Antigravity também pode guardar no histórico dele os textos que recebe; apagar no Prosa não os apaga lá.') },
  { kind: 'ollama', name: 'Ollama', model: 'gemma4:e4b' },
]

export const providerName = (kind: string) =>
  [...STT, ...LLM].find((p) => p.kind === kind)?.name ?? kind
/** Os dois servidores próprios têm donos possivelmente diferentes: cada um com a sua chave. */
export const keySlot = (kind: string, role: 'stt' | 'llm') => (kind === 'custom' ? `custom_${role}` : kind)
export const isCli = (kind: LlmKind) => kind.endsWith('_cli')
/** Precisa de chave para funcionar; servidor próprio aceita, mas não exige. */
export const needsKey = (kind: string) => !kind.endsWith('_cli') && !['local', 'ollama', 'custom'].includes(kind)
