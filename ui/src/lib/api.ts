// Único ponto de contato com o Rust. Os tipos espelham as structs do prosa-core.
import type { Mock } from './mock'
import type { SystemTheme } from './paleta'
import type { Lang } from './texto'

export type Mode = 'dictate' | 'ask' | 'translate'
export type SttKind =
  | 'open_ai' | 'groq' | 'mistral' | 'open_router' | 'deepgram' | 'eleven_labs' | 'gemini' | 'custom' | 'local'
export type LlmKind =
  | 'anthropic' | 'open_ai' | 'gemini' | 'groq' | 'open_router' | 'ollama' | 'custom'
  | 'claude_cli' | 'codex_cli' | 'antigravity_cli'
export type Cleanup = 'verbatim' | 'light' | 'full'
export type Tone = 'auto' | 'casual' | 'neutral' | 'formal' | 'technical'
export type Retention = 'forever' | 'year' | 'month' | 'week' | 'day' | 'never'

export interface AppRule { app: string; cleanup: Cleanup | null; tone: Tone; note: string }
export interface Shortcuts { assistant: string[]; dictate: string[]; ask: string[]; translate: string[]; cancel: string[] }
export interface TextSnippet { name: string; text: string }
export interface SnippetList { revision: number; items: TextSnippet[] }
export interface Site { name: string; url: string }

export interface Config {
  onboarded: boolean
  /** Idioma da interface; vazio segue o do sistema. */
  interface: '' | Lang
  stt: {
    kind: SttKind
    model: string
    base_url: string
    languages: string[]
    local_model_path: string
    local_device: string
    local_idle_minutes: number
    local_adaptive_idle: boolean
    local_threads: number
    local_profile: 'fast' | 'balanced' | 'accurate'
  }
  llm: { kind: LlmKind; model: string; base_url: string; web_search: boolean }
  cleanup: Cleanup
  skip_ready: boolean
  developer_mode: boolean
  /** Ditados de até tantas palavras não passam pela IA; zero manda todos. */
  short_words: number
  app_rules: AppRule[]
  shortcuts: Shortcuts
  translate_targets: string[]
  microphone: string
  sounds: boolean
  mute_others: boolean
  whisper_boost: boolean
  voice_profile: boolean
  max_minutes: number
  tap_ms: number
  retention: Retention
  keep_audio: boolean
  learn_style: boolean
  learn_words: boolean
  send_app_context: boolean
  cjk_latin_space: boolean
  typing_wpm: number
  sites: Site[]
  terminal_lines: boolean
  revision: number
  theme: string
  /** Borda da tela em que a faixa aparece. */
  strip_edge: 'top' | 'bottom'
  /** O que aparece durante a gravação. O brilho só existe no Linux. */
  /** Borda da cápsula e dos avisos. */
  pill_edge: 'top' | 'bottom'
  /** A cápsula pode ser arrastada e reaparece onde foi solta. */
  pill_free: boolean
  /** Escrito pelo arraste; o que os Ajustes mandam aqui é ignorado. */
  pill_spot: [number, number] | null
  indicator: 'glow' | 'pill' | 'bar'
  live_text: boolean
  autostart: boolean
  updates: 'auto' | 'notify' | 'never'
}

export type Phase = 'idle' | 'recording' | 'processing' | 'searching'

export interface State {
  phase: Phase
  mode: Mode
  elapsed_ms: number
  language?: string | null
  remaining_ms: number
  /** Para onde vai o áudio: "local" ou o identificador do provedor de transcrição. */
  where: string
  /** Para onde vai o texto: "local", o identificador do provedor de revisão, ou vazio no nível literal. */
  text_where: string
}

/** `markdown`: resposta da IA. Sem isso `body` é texto que não foi colado, a mostrar e copiar como está. */
export interface Card { title: string; source: string; body: string; markdown: boolean }
/** `undo`: ids das palavras que o aviso permite tirar do dicionário. */
export interface Notice { text: string; undo: number[] | null }
/** `entry`: item do histórico com o áudio da falha, quando ela deixou um. */
export interface AppError { kind: string; detail?: unknown; entry?: number | null }

/** O cartão pode abrir depois do evento; por isso o último também vem aqui. */
export interface Status extends State { card?: Card | null }

export type HistoryFilter = 'all' | Mode | 'failed'
/** Itens por página de `history_list`; página menor que isto é a última. */
export const PAGE = 50
/** O que `history_list` põe em `error` enquanto o item ainda está sendo escrito. */
export const UNDER_WAY = 'Em andamento'

export interface Uncertain { index: number; start: number; word: string; alternatives: string[] }
export interface Entry {
  local_command?: boolean
  uncertain?: boolean
  id: number
  created_at: number
  day: number
  mode: Mode
  raw: string
  text: string
  app: string
  title: string
  duration_ms: number
  words: number
  language: string
  provider: string
  status: 'ok' | 'failed'
  error: string | null
  audio: string | null
  /** Trecho de uma pergunta: vazio se não havia, `null` se o item é antigo demais para saber. */
  selection: string | null
}

export interface WordPack {
  topic: 'technology' | 'medicine' | 'law' | 'engineering'
  lang: Lang
  words: string[]
  enabled: boolean
}
export type WordFilter = 'all' | 'manual' | 'auto' | 'project'
export interface Word { id: number; word: string; source: Exclude<WordFilter, 'all'> }
export interface ProjectTerm { word: string; kind: 'identifier' | 'library'; count: number }
export interface ProjectPreview {
  token: string
  name: string
  files: number
  limited: boolean
  existing: number
  terms: ProjectTerm[]
}
export interface ProjectBatch { id: number; count: number; examples: string[] }

export interface Stats {
  sessions: number
  words: number
  minutes: number
  avg_wpm: number
  saved_minutes: number
  typing_wpm: number
  active_days: number
  current_streak: number
  longest_streak: number
  heatmap: { date: string; sessions: number; words: number }[]
}

interface Metric {
  count: number
  median_ms: number | null
  p95_ms: number | null
}

/** Até 100 ditados colados nesta sessão. Os recursos refletem o estado atual. */
export interface Diagnostics {
  opening: Metric
  transcription: Metric
  review: Metric
  paste: Metric
  total: Metric
  signal_db: number | null
  observed: number
  corrected: number
  ram_bytes: number | null
  device: string | null
  vram_bytes: number | null
}

export interface LocalModel {
  id: string
  name: string
  note: string
  size: number
  memory: number
  licence: string
  installed: boolean
  /** Bytes de um download interrompido, que continua de onde parou. */
  partial: number
  recommended: boolean
  chosen: boolean
}

export interface LocalStatus {
  models: LocalModel[]
  /** `memory` é a de uma placa de vídeo com memória própria. */
  on_card: boolean
  devices: { id: string; name: string }[]
  device: string | null
  ready: boolean
  opening: boolean
  /** O modelo aberto ainda é o de antes: a troca espera o ditado em andamento. */
  pending: boolean
  free: number | null
  lighter: string | null
  fell_back: boolean
  error: string | null
  /** O modelo das legendas instantâneas do Assistente: dois arquivos somados. */
  instant: { installed: boolean; size: number; partial: number }
}

export interface Calibration {
  /** Vazio para o arquivo próprio. */
  model: string
  device: string
  name: string
  threads: number
  ms: number
}

export interface UpdateStatus {
  /** `package`: pelo pacman, com senha. `app`: o Prosa se troca. `manual`: só pela página de versões. */
  way: 'package' | 'app' | 'manual'
  /** Se dá para instalar sem ninguém por perto. */
  auto: boolean
  phase: 'idle' | 'checking' | 'downloading' | 'installing'
  /** A versão nova, se há uma. */
  version: string | null
  checked_at: number | null
  done: number
  total: number
  /** O que rodar no terminal quando a instalação não foi autorizada. */
  command: string | null
}

export interface Commands {
  update_status(): UpdateStatus
  update_check(): void
  /** Dá certo e o Prosa fecha: só responde se algo falhar. */
  update_install(): void
  about(): import('./sobre').About
  take_assistant(): boolean
  take_settings(): boolean
  local_status(): LocalStatus
  local_calibrate(): Calibration[]
  local_calibrate_cancel(): void
  voice_profile_reset(): void
  local_download(a: { id: string }): void
  local_download_cancel(): void
  /** Baixa o modelo das legendas instantâneas; o evento `download` leva `id: 'tinyasr'`. */
  instant_download(): void
  local_delete(a: { id: string }): void
  /** Traz de volta à memória o modelo que saiu dela por falta de uso. */
  local_open(): void
  local_retry_gpu(): void
  /** O idioma em uso, já resolvido. */
  language(): Lang
  get_config(): Config
  set_config(a: { config: Config }): void
  get_status(): Status
  toggle(a: { mode: Mode }): void
  cancel(): void
  set_translate_target(a: { lang: string }): void
  /** Tema ativo do Omarchy, ou `null` fora dele. */
  system_theme(): SystemTheme | null
  /** Retângulos [x, y, largura, altura] dos botões da faixa; o resto dela deixa o clique passar. */
  strip_controls(a: { controls: number[][] }): void
  /** `origin` é o mouse e `pill` a área da cápsula, ambos dentro da janela. */
  strip_drag(a: { origin: [number, number]; pill: [number, number, number, number] }): void
  /** Os ouvintes estão registrados. Devolve se é para ensaiar o desenho, com a faixa fora da vista. */
  strip_ready(): boolean
  strip_painted(): void
  strip_reload(): void
  history_list(a: { filter: HistoryFilter; query: string; offset: number }): Entry[]
  history_delete(a: { ids: number[] }): void
  history_clear(): void
  history_retry(a: { id: number }): Entry
  history_uncertain(a: { id: number; expected: string }): Uncertain[]
  history_correct(a: { id: number; index: number; expected: string; word: string; learn: boolean }): { entry: Entry; undo: string; learned: boolean }
  history_uncorrect(a: { id: number; token: string }): Entry
  /** Caminho do arquivo salvo, ou `null` se a pessoa desistiu. */
  history_export_audio(a: { id: number }): string | null
  word_packs_list(): WordPack[]
  word_pack_set(a: Omit<WordPack, 'words'>): void
  words_list(a: { filter: WordFilter; query: string }): Word[]
  /** `null` se a palavra já existia. */
  word_add(a: { word: string }): number | null
  word_update(a: { id: number; word: string }): void
  words_delete(a: { ids: number[] }): void
  project_words_pick(): ProjectPreview | null
  project_words_apply(a: { token: string; words: string[] }): { added: number; skipped: number }
  project_words_discard(a: { token: string }): void
  project_words_list(): ProjectBatch[]
  project_words_remove(a: { id: number }): number
  words_import(a: { csv: string }): { added: number; skipped: number }
  stats(): Stats
  diagnostics(): Diagnostics
  diagnostics_clear(): void
  snippets_get(): SnippetList
  snippets_set(a: SnippetList): SnippetList
  style_get(): { profiles: { category: string; text: string }[]; remaining: Record<string, number> }
  style_reset(): void
  microphones(): { id: string; name: string }[]
  mic_test(a: { on: boolean }): void
  card_close(): void
  permissions(): { microphone: boolean | null; accessibility: boolean | null; selection: boolean }
  request_permissions(): void
  /**
   * `provider` é o `kind`, ou `custom_stt` e `custom_llm` nos servidores próprios, cuja chave só
   * vale para o endereço salvo na hora. Chave vazia apaga a guardada.
   */
  set_key(a: { provider: string; key: string }): void
  has_key(a: { provider: string }): boolean
  /** Texto que o provedor devolveu no teste. */
  test_stt(): string
  test_llm(): string
  cli_status(a: { kind: LlmKind }): { installed: boolean; logged_in: boolean | null; path: string | null }
  copy(a: { text: string }): void
  /** Resumo do que foi gravado no Hyprland. */
  omarchy_setup(): string
  /** Leva a mudança ao Hyprland. `null` se os atalhos nunca foram gravados nele. */
  omarchy_sync(): string | null
  open_url(a: { url: string }): void
  /** Pergunta onde salvar; devolve o caminho, ou `null` se a pessoa desistiu. */
  save_file(a: { name: string; base64: string; taskRevision?: number }): string | null
}

export interface Events {
  update: UpdateStatus
  settings: void
  /** A interface mudou de idioma: cada janela recarrega. */
  language: void
  microphone: string
  devices: void
  local: void
  /** Um item que estava em andamento terminou, depois de a lista poder ter sido lida. */
  history: void
  'diagnostics-changed': void
  download: { id: string; done: number; total: number }
  partial: { text: string }
  state: State
  /** Um pedido terminou bem; falha e cancelamento não passam por aqui. */
  finished: { mode: Mode }
  level: { rms: number; open: boolean }
  /** Em que proporção da janela, de 0 a 1, fica a cápsula solta; `null` na borda. */
  spot: [number, number] | null
  /** `null` quando o cartão fechou. */
  card: Card | null
  notice: Notice
  error: AppError
  system_theme: SystemTheme
}

export const inTauri = '__TAURI_INTERNALS__' in globalThis

let mock: Promise<Mock> | undefined
const fake = () => (mock ??= import('./mock').then((m) => m.create()))

type Args<K extends keyof Commands> = Parameters<Commands[K]>
export async function call<K extends keyof Commands>(cmd: K, ...args: Args<K>): Promise<ReturnType<Commands[K]>> {
  if (!inTauri) return (await fake()).call(cmd, ...args)
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke(cmd, args[0] as Record<string, unknown> | undefined)
}

const registering: Promise<unknown>[] = []
/** Todos os `on` já feitos passaram a receber eventos. */
export const listening = () => Promise.all(registering)

/** Devolve a função que para de escutar; pode ser chamada antes de o registro terminar. */
export function on<K extends keyof Events>(event: K, fn: (payload: Events[K]) => void): () => void {
  const off = inTauri
    ? import('@tauri-apps/api/event').then((m) => m.listen<Events[K]>(event, (e) => fn(e.payload)))
    : fake().then((m) => m.on(event, fn))
  registering.push(off)
  return () => void off.then((f) => f())
}

export async function hideWindow() {
  if (!inTauri) return
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  await getCurrentWindow().hide()
}

export async function saveFile(name: string, blob: Blob, taskRevision?: number): Promise<string | null> {
  if (!inTauri) {
    const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: name })
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 1000)
    return name
  }
  const bytes = new Uint8Array(await blob.arrayBuffer())
  let binary = ''
  for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return call('save_file', { name, base64: btoa(binary), taskRevision })
}
