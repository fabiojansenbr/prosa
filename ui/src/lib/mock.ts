// Backend de mentira para abrir a interface no navegador. Não entra em uso dentro do Tauri.
// Cenários por URL: ?estado=vazio|erro|carregando|longo  &tema=light|dark  &cena=... (faixa)
//                   &omarchy=<JSON de SystemTheme>  &borda=bottom (faixa)
import type { AppError, Card, Commands, Config, Entry, Events, Mode, ProjectPreview, ProjectTerm, State, Stats, UpdateStatus, Word } from './api'
import { llmWhere, sttWhere } from './format'
import { mockLanguage, t } from './texto'
import type { WordPack } from './api'
import packTable from '../../../crates/prosa-core/src/store/packs.tsv?raw'
import { fold } from './langs'
import type { SystemTheme } from './paleta'

const url = new URLSearchParams(location.search)
const scenario = url.get('estado')
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
const DAY = 86_400_000
const LONG =
  'Pessoal, resumindo o que combinamos hoje sobre a migração do banco: primeiro a gente congela as escritas às 22h, depois roda o script de cópia, confere a contagem de linhas por tabela e só então vira a chave. Se a contagem divergir em mais de 0,1%, voltamos atrás sem discutir. '

const local = url.get('local')
const config: Config = {
  onboarded: url.get('pagina') !== 'boas-vindas',
  interface: mockLanguage(),
  live_text: url.get('cena') === 'parcial',
  stt: {
    local_device: '', local_idle_minutes: 30, local_threads: 0, local_profile: 'balanced', local_adaptive_idle: false,
    kind: local || url.get('pagina') === 'boas-vindas' ? 'local' : 'groq', model: '', base_url: '', languages: ['pt-BR', 'en'], local_model_path: '',
  },
  llm: { kind: 'claude_cli', model: '', base_url: '', web_search: true },
  cleanup: 'full',
  skip_ready: false,
  developer_mode: false,
  short_words: 5,
  app_rules: [
    { app: 'slack', cleanup: 'light', tone: 'casual', note: '' },
    { app: 'code', cleanup: null, tone: 'technical', note: 'Manter nomes de função em inglês' },
  ],
  shortcuts: { dictate: scenario === 'sem-atalho' ? [] : ['AltRight', 'Mouse4'], ask: ['AltRight+Space'], translate: ['AltRight+Shift'], assistant: [], cancel: ['Escape'] },
  translate_targets: ['en', 'es', 'ja'],
  microphone: '',
  sounds: true,
  mute_others: false,
  whisper_boost: true,
  voice_profile: false,
  max_minutes: 15,
  tap_ms: 300,
  retention: 'forever',
  keep_audio: true,
  learn_style: true,
  learn_words: true,
  send_app_context: true,
  cjk_latin_space: false,
  typing_wpm: 45,
  sites: [
    { name: 'Google', url: 'https://www.google.com/search?q={q}' },
    { name: 'YouTube', url: 'https://www.youtube.com/results?search_query={q}' },
  ],
  terminal_lines: false,
  revision: 2,
  theme: url.get('tema') ?? 'system',
  strip_edge: url.get('borda') === 'bottom' ? 'bottom' : 'top',
  pill_edge: url.get('borda') === 'top' ? 'top' : 'bottom',
  pill_free: url.has('livre'),
  pill_spot: null,
  indicator: (url.get('indicador') ?? 'pill') as Config['indicator'],
  autostart: false,
  updates: 'notify',
}

type Seed = Partial<Entry> & Pick<Entry, 'raw' | 'text' | 'app'> & { ago: number }
const seeds: Seed[] = [
  {
    ago: 0.02, app: 'slack', title: 'time-produto', duration_ms: 9_400,
    raw: 'oi Marina é então a reunião ficou pra quinta não sexta às dez e meia tá aí eu levo os números de outubro',
    text: 'Oi, Marina. A reunião ficou para sexta, às 10h30. Eu levo os números de outubro.',
  },
  {
    ago: 0.08, app: 'firefox', title: 'Documentação do SQLite', mode: 'ask', duration_ms: 5_100,
    raw: 'o que quer dizer esse trecho sobre WAL em uma frase',
    selection: 'WAL provides more concurrency as readers do not block writers and a writer does not block readers.',
    text: 'O modo **WAL** grava as mudanças num arquivo separado, e por isso quem lê não bloqueia quem escreve.',
  },
  {
    ago: 0.3, app: 'thunderbird', title: 'Re: Proposta', mode: 'translate', duration_ms: 12_800, language: 'pt',
    raw: 'obrigado pelo retorno a gente consegue fechar nesse valor se o prazo for até março',
    text: 'Thank you for getting back to us. We can agree to that price if the deadline is March.',
  },
  {
    ago: 1.1, app: 'code', title: 'store.rs', duration_ms: 21_000, status: 'failed', raw: '', text: '',
    error: 'Sem conexão com Groq',
  },
  {
    ago: 1.2, app: 'ghostty', title: 'nvim', duration_ms: 3_000, status: 'failed', raw: '', text: '', error: 'Cancelado',
  },
  {
    ago: 1.4, app: 'code', title: 'CONTRATOS.md', duration_ms: 33_600,
    raw: 'anota aí três coisas um revisar o contrato do cofre dois escrever o teste do dia local três é mandar a versão pro Rafa',
    text: '1. Revisar o contrato do cofre.\n2. Escrever o teste do dia local.\n3. Mandar a versão para o Rafa.',
  },
  { ago: 5, app: 'obsidian', title: 'Diário', duration_ms: 96_000, raw: LONG.repeat(2).toLowerCase(), text: LONG.repeat(2).trim() },
]

function entries(): Entry[] {
  const now = Date.now()
  const make = ({ ago, ...s }: Seed, id: number): Entry => ({
    id, created_at: now - ago * DAY, day: 0, mode: 'dictate', title: '', duration_ms: 8_000,
    words: s.raw.split(/\s+/).filter(Boolean).length, language: 'pt', provider: 'groq', status: 'ok', error: null,
    audio: `${id}.wav`, selection: s.mode === 'ask' ? '' : null, ...s,
  })
  const extra = Array.from({ length: 70 }, (_, i): Seed => ({ ...seeds[i % 3], ago: 6 + i * 0.7 }))
  const list = [...seeds, ...extra]
  if (scenario === 'incertas') list.unshift({
    ago: 0.001, app: 'editor', provider: 'local', uncertain: true,
    raw: 'vamos usar Hiprland amanhã', text: 'Vamos usar Hiprland amanhã.',
  })
  if (scenario === 'longo')
    list.unshift({
      ago: 0.001, app: 'org.exemplo.aplicativo-com-um-identificador-realmente-comprido', duration_ms: 890_000,
      title: 'Um título de janela que não acaba nunca porque alguém colou um parágrafo inteiro no nome do arquivo.md',
      raw: LONG.repeat(14).toLowerCase(), text: LONG.repeat(14) + 'https://exemplo.com/' + 'segmento'.repeat(30),
    })
  return list.map((s, i) => make(s, 1000 - i))
}

const words: Word[] = (
  'Hyprland:a Omarchy:a Marina+Azevedo:m kubectl:m Rafa:a Literata:m PostgreSQL:m Itaúsa:m Waybar:a Tauri:m ' +
  'São+João+del-Rei:m Fcitx5:a CTRL+C:m Nubank:m whisper.cpp:m Djavan:a SQLite:m Ubatuba:m'
).split(' ').map((w, i) => {
  const [word, source] = w.split(':')
  return { id: i + 1, word: word.replace(/\+/g, ' '), source: source === 'a' ? 'auto' : 'manual' }
})
if (scenario === 'longo') words.unshift({ id: 900, word: 'Pneumoultramicroscopicossilicovulcanoconiótico'.repeat(2), source: 'manual' })

function stats(): Stats {
  const today = new Date()
  const days = 52 * 7 + today.getDay() + 1
  const heatmap = Array.from({ length: days }, (_, i) => {
    const d = new Date(today.getFullYear(), today.getMonth(), today.getDate() - (days - 1 - i))
    const noise = Math.abs(Math.sin(i * 12.9898) * 43758.5453) % 1
    const used = days - i <= 9 || (noise > 0.35 && i > 30 && d.getDay() % 6 !== 0)
    const n = used && scenario !== 'vazio' ? Math.round(60 + noise * noise * 1500) : 0
    const pad = (v: number) => String(v).padStart(2, '0')
    return { date: `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`, sessions: Math.ceil(n / 70), words: n }
  })
  const total = heatmap.reduce((s, d) => s + d.words, 0)
  const minutes = total / 142
  return {
    sessions: heatmap.reduce((s, d) => s + d.sessions, 0), words: total, minutes, avg_wpm: total ? 142 : 0,
    saved_minutes: Math.max(0, total / config.typing_wpm - minutes), typing_wpm: config.typing_wpm,
    active_days: heatmap.filter((d) => d.words).length, current_streak: total ? 9 : 0, longest_streak: total ? 14 : 0, heatmap,
  }
}

const answer: Card = {
  title: 'Compare essas duas opções de hospedagem e diz qual compensa pra gente',
  source:
    'Plano A: R$ 189/mês, 4 vCPU, 8 GB, backup diário, suporte em inglês. Plano B: R$ 240/mês, 4 vCPU, 16 GB, backup a cada 6 h, suporte em português das 8h às 20h. Os dois cobram tráfego acima de 5 TB.',
  body: [
    'O **Plano B** compensa se a memória for o gargalo. Se não for, fique no A.', '',
    '| | Plano A | Plano B |', '|---|---|---|', '| Mensal | R$ 189 | R$ 240 |', '| Memória | 8 GB | 16 GB |', '| Backup | 24 h | 6 h |', '',
    '### O que pesa', '1. São **R$ 612 a mais por ano**.', '2. O backup de 6 h reduz a perda máxima.',
    '3. Tráfego empata: os dois cobram acima de `5 TB`.', '',
    '> Antes de decidir, confira o pico de memória do último mês.', '', '```', 'free -h && sar -r | tail -5', '```', '',
    'Detalhes em [como ler o sar](https://exemplo.com/sar). <script>alert("isto é só texto")</script>',
  ].join('\n'),
  markdown: true,
}
if (url.get('cartao') === 'terminal')
  Object.assign(answer, {
    title: t('O texto não foi colado. Ele tem mais de uma linha, e o terminal poderia executar cada uma sozinha.'),
    source: '', body: 'ls *.rs *.toml\ncargo test --workspace', markdown: false,
  })
if (scenario === 'longo') {
  answer.title = LONG.trim()
  answer.source = LONG.repeat(6)
  answer.body = Array(5).fill(answer.body).join('\n\n') + '\n\n' + 'palavraenorme'.repeat(40)
}

type Listeners = { [K in keyof Events]: Set<(p: Events[K]) => void> }

export function create() {
  let snippets: ReturnType<Commands['snippets_get']> = { revision: 0, items: [] }
  let forgotten = false
  let measured = scenario !== 'vazio'
  let authorized = false
  const listeners: Listeners = { update: new Set(), settings: new Set(), language: new Set(), devices: new Set(), microphone: new Set(), local: new Set(), history: new Set(), 'diagnostics-changed': new Set(), download: new Set(), partial: new Set(), state: new Set(), finished: new Set(), level: new Set(), spot: new Set(), card: new Set(), notice: new Set(), error: new Set(), system_theme: new Set() }
  const emit = <K extends keyof Events>(event: K, payload: Events[K]) => listeners[event].forEach((f) => f(payload))
  let update: UpdateStatus = {
    way: (url.get('via') ?? 'package') as UpdateStatus['way'], auto: url.get('via') === 'app', phase: 'idle',
    version: url.get('nova'), checked_at: null, done: 0, total: 0, command: null,
  }
  const tell = (change: Partial<UpdateStatus>) => emit('update', (update = { ...update, ...change }))
  let history = scenario === 'vazio' ? [] : entries()
  let lastFix: { original: Entry; token: string; added?: Word } | undefined
  let dictionary = scenario === 'vazio' ? [] : [...words]
  let preview: ProjectPreview | null = null
  let sequence = 0
  const packs = packTable.trim().split(/\r?\n/).map((line) => {
    const [topic, lang, ...words] = line.split('\t')
    return { topic, lang, words, enabled: false } as WordPack
  })
  const batches = new Map<number, Set<number>>()
  const inDictionary = (word: string) => dictionary.some((w) => w.word.toLowerCase() === word.toLowerCase())
  let state: State = { phase: 'idle', mode: 'dictate', elapsed_ms: 0, remaining_ms: 900_000, where: 'groq', text_where: 'claude_cli' }
  let run = 0
  /** Nome no cofre e, nos servidores próprios, a origem a que a chave pertence. */
  const keys = new Map(scenario === 'vazio' ? [] : [['groq', ''], ['anthropic', '']])
  const origin = (provider: string) => {
    const role = { custom_stt: config.stt, custom_llm: config.llm }[provider]
    return role && URL.canParse(role.base_url) ? new URL(role.base_url).origin : ''
  }

  const set = (s: Partial<State>) => emit('state', (state = { ...state, ...s }))
  const fail = (e: AppError) => emit('error', e)

  async function levels(active: () => boolean) {
    for (let t = 0; active(); t++) {
      const speech = Math.max(0, Math.sin(t / 9) + 0.45) * (0.5 + 0.5 * Math.sin(t * 1.7))
      emit('level', { rms: scene === 'abrindo' ? 0 : 0.002 + 0.12 * speech ** 2, open: scene !== 'abrindo' })
      await wait(50)
    }
  }
  async function record(mode: Mode) {
    const id = ++run
    set({ phase: 'recording', mode, elapsed_ms: 0, remaining_ms: config.max_minutes * 60_000, where: sttWhere(config.stt), text_where: mode === 'dictate' && config.cleanup === 'verbatim' ? '' : llmWhere(config.llm) })
    void levels(() => run === id && state.phase === 'recording')
  }
  async function finish() {
    const id = ++run
    set({ phase: 'processing' })
    await wait(1200)
    if (id !== run) return
    set({ phase: 'idle' })
    if (url.get('ditado') === 'falha') return fail({ kind: 'not_configured', detail: t('a chave de Anthropic'), entry: null })
    emit('finished', { mode: state.mode })
    if (state.mode === 'ask') emit('card', answer)
  }

  const scene = url.get('cena')
  if (scene)
    void wait(80).then(() => {
      const recording = (s: Partial<State>) => {
        const id = ++run
        set({ phase: 'recording', elapsed_ms: 42_000, remaining_ms: 858_000, ...s })
        void levels(() => run === id && state.phase === 'recording')
      }
      if (scene === 'gravando' || scene === 'abrindo') recording({})
      if (scene === 'parcial') {
        recording({ where: 'local' })
        emit('partial', { text: 'A gente se vê na quarta de manhã, depois da reunião. Pode ser às nove?' })
      }
      if (scene === 'local') recording({ where: 'local', mode: 'ask' })
      if (scene === 'traduzindo') recording({ mode: 'translate' })
      if (scene === 'traduzindo-cli') recording({ mode: 'translate', language: 'es' })
      if (scene === 'traduzindo-final') recording({ mode: 'translate', language: 'ja', elapsed_ms: 862_000, remaining_ms: 38_000 })
      if (scene === 'final') recording({ elapsed_ms: 862_000, remaining_ms: 38_000 })
      if (scene === 'processando') set({ phase: 'processing' })
      if (scene === 'processando-local') set({ phase: 'processing', where: 'local' })
      if (scene === 'processando-literal') set({ phase: 'processing', text_where: '' })
      if (scene === 'pesquisando') set({ phase: 'searching', mode: 'ask' })
      if (scene === 'erro') {
        history = [{ ...history[3], id: 2000, created_at: Date.now() }, ...history]
        fail({ kind: 'network', detail: 'Groq', entry: 2000 })
      }
      if (scene === 'sem-audio') fail({ kind: 'microphone', detail: t('nenhum está conectado'), entry: null })
      if (scene === 'aviso') emit('notice', { text: t('“Hyprland” entrou no dicionário'), undo: [1] })
    })

  const catalog = [
    ['large-v3-turbo-q8_0', t('Preciso'), t('O melhor texto. Pede placa de vídeo.'), 874_188_075, 1210],
    ['large-v3-turbo-q5_0', t('Preciso compacto'), t('O mesmo texto, um pouco mais lento e com menos memória.'), 574_041_195, 840],
    ['small-q8_0', t('Equilibrado'), t('Para computador sem placa de vídeo.'), 264_464_607, 840],
    ['small-q5_1', t('Equilibrado compacto'), t('Como o Equilibrado, com menos memória.'), 190_085_487, 730],
    ['base-q8_0', t('Leve'), t('Para computador antigo. Erra bem mais.'), 81_768_585, 420],
  ] as const
  const models = catalog.map(([id, name, note, size, memory], i) => ({
    id, name, note, size, memory: memory * 1e6, licence: 'MIT', recommended: i === 0,
    installed: !!local && ['pronto', 'lento', 'placa', 'abrindo', 'erro', 'dormindo'].includes(local) && (i === 0 || i === 4),
  }))
  const saved = new Map<string, number>(local === 'metade' ? [[catalog[0][0], 600e6]] : [])
  let loaded = local !== 'dormindo'
  let fallback = local === 'placa'
  let opening = local === 'abrindo'
  let cancelled = false
  let instant = { installed: false, size: 34_138_702, partial: 0 }
  let cancelledCalibration = false
  const changed = () => emit('local', undefined)
  const prepare = async () => {
    opening = true
    changed()
    await wait(450)
    loaded = true
    opening = false
    changed()
  }

  const commands: { [K in keyof Commands]: (...a: Parameters<Commands[K]>) => ReturnType<Commands[K]> | Promise<ReturnType<Commands[K]>> } = {
    language: () => config.interface || 'pt',
    get_config: () => structuredClone(config),
    set_config: ({ config: c }) => {
      if (c.interface !== config.interface) {
        sessionStorage.setItem('lingua', c.interface)
        setTimeout(() => emit('language', undefined))
      }
      const different = JSON.stringify(config.stt) !== JSON.stringify(c.stt)
      Object.assign(config, structuredClone(c))
      if (different) changed()
    },
    local_status: () => {
      const chosen = models.find(m => m.installed && m.id === config.stt.model) ?? models.find(m => m.installed)
      const error = local === 'erro' ? t('O arquivo do modelo está danificado.') : null
      const ready = config.stt.kind === 'local' && !!(chosen || config.stt.local_model_path) && !opening && !error && loaded
      return {
        models: models.map(m => ({ ...m, chosen: chosen === m, partial: saved.get(m.id) ?? 0 })),
        on_card: false,
        devices: [{ id: 'gpu', name: 'Apple M2' }, { id: 'cpu', name: t('Processador') }],
        device: ready ? (fallback ? 'cpu' : config.stt.local_device || 'gpu') : null,
        ready, opening, pending: false, error, fell_back: fallback,
        lighter: local === 'lento' && chosen === models[0] ? models[2].id : null,
        free: local === 'espaco' ? 1e8 : local === 'metade' ? 3e8 : local === 'desconhecido' ? null : 20e9,
        instant,
      }
    },
    local_open: () => { if (!loaded) void prepare() },
    local_calibrate: async () => {
      cancelledCalibration = false
      const ids = config.stt.local_model_path.trim() ? [''] : models.filter(m => m.installed).map(m => m.id)
      await wait(600)
      if (cancelledCalibration) throw { kind: 'cancelled' }
      if (url.get('calibrar') === 'erro') throw { kind: 'internal' }
      return ids.flatMap(model => {
        const factor = model === 'base-q8_0' ? 1 : 3
        return [
          { model, device: 'cpu', name: 'CPU', threads: 0, ms: 105 * factor },
          { model, device: 'cpu', name: 'CPU', threads: 2, ms: 148 * factor },
          ...(fallback ? [] : [{ model, device: 'gpu', name: 'Apple M2', threads: 0, ms: 66 * factor }]),
        ]
      }).sort((a, b) => a.ms - b.ms)
    },
    local_calibrate_cancel: () => { cancelledCalibration = true },
    voice_profile_reset: () => {},
    local_retry_gpu: () => { fallback = false; void prepare() },
    local_delete: ({ id }) => {
      models.find(m => m.id === id)!.installed = false
      changed()
    },
    local_download_cancel: () => { cancelled = true },
    instant_download: async () => {
      cancelled = false
      const total = instant.size
      while (instant.partial < total) {
        await wait(100)
        if (cancelled) throw { kind: 'cancelled' }
        instant = { ...instant, partial: Math.min(total, instant.partial + Math.ceil(total / 15)) }
        emit('download', { id: 'tinyasr', done: instant.partial, total })
      }
      instant = { installed: true, size: total, partial: 0 }
      changed()
    },
    local_download: async ({ id }) => {
      cancelled = false
      if (local === 'rede') throw { kind: 'network', detail: t('o servidor dos modelos') }
      const model = models.find(m => m.id === id)!
      const total = model.size
      while ((saved.get(id) ?? 0) < total) {
        await wait(100)
        if (cancelled) throw { kind: 'cancelled' }
        const done = Math.min(total, (saved.get(id) ?? 0) + Math.ceil(total / 15))
        saved.set(id, done)
        emit('download', { id, done, total })
      }
      saved.delete(id)
      model.installed = true
      void prepare()
    },
    get_status: () => ({ ...state, card: answer }),
    toggle: ({ mode }) => void (state.phase === 'recording' ? finish() : record(mode)),
    cancel: () => {
      run++
      set({ phase: 'idle' })
    },
    set_translate_target: ({ lang }) => set({ language: lang }),
    strip_controls: () => {},
    strip_drag: () => {},
    strip_ready: () => true,
    strip_painted: () => {},
    strip_reload: () => location.reload(),
    system_theme: () => JSON.parse(url.get('omarchy') ?? 'null') as SystemTheme | null,
    history_list: ({ filter, query, offset }) => {
      const terms = fold(query).split(/\s+/).filter(Boolean)
      return history
        .filter((e) => filter === 'all' || e.mode === filter || (filter === 'failed' && e.status === 'failed'))
        .filter((e) => terms.every((t) => fold([e.text, e.raw, e.app, e.title].join('\n')).includes(t)))
        .slice(offset, offset + 50)
    },
    history_delete: ({ ids }) => void (history = history.filter((e) => !ids.includes(e.id))),
    history_clear: () => void (history = []),
    history_uncertain: ({ id, expected }) => history.some((e) => e.id === id && e.text === expected && e.uncertain) && expected.includes('Hiprland')
      ? [{ word: 'Hiprland', start: expected.indexOf('Hiprland'), index: 2, alternatives: ['Hyprland'] }] : [],
    history_correct: ({ id, index, expected, word, learn }) => {
      const original = history.find((e) => e.id === id && e.text === expected && e.uncertain)
      if (!original || index !== 2 || !expected.includes('Hiprland')) throw new Error('stale')
      const entry = { ...original, uncertain: false, text: expected.replace('Hiprland', word) }
      history = history.map((e) => e.id === id ? entry : e)
      const learned = learn && config.learn_words && config.retention !== 'never'
      const added: Word | undefined = learned && !inDictionary(word) ? { id: Date.now(), source: 'auto', word } : undefined
      if (added) dictionary = [added, ...dictionary]
      lastFix = { original, added, token: String(Date.now()) }
      return { entry, undo: lastFix.token, learned }
    },
    history_uncorrect: ({ id, token }) => {
      if (!lastFix || lastFix.token !== token || lastFix.original.id !== id) throw new Error('stale')
      const { added, original } = lastFix
      history = history.map((e) => e.id === id ? original : e)
      if (added) dictionary = dictionary.filter((w) => w.id !== added.id)
      lastFix = undefined
      return original
    },
    history_retry: async ({ id }) => {
      await wait(900)
      const e = history.find((h) => h.id === id)
      if (!e) throw { kind: 'storage', detail: t('o item não existe mais') }
      return Object.assign(e, { status: 'ok', error: null, raw: 'agora foi', text: 'Agora foi.', words: 2 })
    },
    history_export_audio: ({ id }) => `Downloads/prosa-${id}.wav`,
    word_packs_list: () => structuredClone(packs),
    word_pack_set: ({ topic, lang, enabled }) => {
      const pack = packs.find((p) => p.topic === topic && p.lang === lang)
      if (!pack) throw new Error('pack')
      pack.enabled = enabled
    },
    words_list: ({ filter, query }) =>
      dictionary.filter((w) => (filter === 'all' || w.source === filter) && fold(w.word).includes(fold(query))),
    word_add: ({ word }) => {
      if (dictionary.some((w) => w.word.toLowerCase() === word.toLowerCase())) return null
      const id = Date.now()
      dictionary = [{ id, word, source: 'manual' }, ...dictionary]
      return id
    },
    word_update: ({ id, word }) => {
      if (dictionary.some((w) => w.id !== id && w.word.toLowerCase() === word.toLowerCase()))
        throw { kind: 'storage', detail: `“${word}” já está no dicionário` }
      dictionary = dictionary.map((w) => (w.id === id ? { ...w, word, source: 'manual' } : w))
    },
    words_delete: ({ ids }) => void (dictionary = dictionary.filter((w) => !ids.includes(w.id))),
    project_words_pick: () => {
      const terms: ProjectTerm[] = [
        { word: 'PedidoCliente', kind: 'identifier', count: 18 },
        { word: 'calcularTotal', kind: 'identifier', count: 10 },
        { word: 'SvelteKit', kind: 'library', count: 7 },
        { word: 'Zod', kind: 'library', count: 4 },
        { word: 'Tauri', kind: 'library', count: 2 },
      ]
      const fresh = terms.filter((term) => !inDictionary(term.word))
      preview = { token: String(++sequence), name: 'loja', files: 24, limited: false, terms: fresh, existing: terms.length - fresh.length }
      return preview
    },
    project_words_discard: ({ token }) => {
      if (preview?.token === token) preview = null
    },
    project_words_apply: ({ token, words }) => {
      const selected = new Set(words)
      const allowed = preview?.token === token ? preview.terms.filter((term) => selected.has(term.word)) : []
      if (preview?.token === token) preview = null
      if (!words.length || allowed.length !== words.length) throw new Error(t('Escolha a pasta novamente.'))
      const fresh = allowed.map((term) => term.word).filter((word) => !inDictionary(word))
        .map((word): Word => ({ id: 1000 + ++sequence, word, source: 'project' }))
      if (fresh.length) batches.set(++sequence, new Set(fresh.map((w) => w.id)))
      dictionary = [...fresh, ...dictionary]
      return { added: fresh.length, skipped: words.length - fresh.length }
    },
    project_words_list: () => [...batches].reverse().flatMap(([id, ids]) => {
      const entries = dictionary.filter((w) => w.source === 'project' && ids.has(w.id))
      return entries.length ? [{ id, count: entries.length, examples: entries.slice(0, 3).map((w) => w.word) }] : []
    }),
    project_words_remove: ({ id }) => {
      const before = dictionary.length
      dictionary = dictionary.filter((w) => w.source !== 'project' || !batches.get(id)?.has(w.id))
      batches.delete(id)
      return before - dictionary.length
    },
    words_import: ({ csv }) => {
      const fresh = csv.split('\n').map((l) => l.split(/[,;\t]/)[0].trim()).filter(Boolean)
      dictionary = [...fresh.map((word, i): Word => ({ id: Date.now() + i, word, source: 'manual' })), ...dictionary]
      return { added: fresh.length, skipped: 0 }
    },
    stats,
    diagnostics: () => {
      const metric = (median_ms: number, p95_ms: number, count = 20) => measured
        ? { count, median_ms, p95_ms }
        : { count: 0, median_ms: null, p95_ms: null }
      return {
        opening: metric(10.5, 19), transcription: metric(85, 214), review: metric(265, 584, 8),
        paste: metric(13, 32), total: metric(291, 822),
        signal_db: measured ? -24.5 : null, observed: measured ? 16 : 0, corrected: measured ? 2 : 0,
        ram_bytes: 615e6, device: config.stt.kind === 'local' && loaded ? (fallback ? 'CPU' : 'Apple M2') : null,
        vram_bytes: null,
      }
    },
    diagnostics_clear: () => {
      measured = false
      emit('diagnostics-changed', undefined)
    },
    about: () => ({ version: '0.2.0 (abc1234)', os: scenario === 'mac' ? 'macos' : 'linux', desktop: scenario === 'mac' ? '' : 'Hyprland' }),
    take_assistant: () => false,
    take_settings: () => false,
    snippets_get: () => snippets,
    snippets_set: ({ revision, items }) => {
      if (revision !== snippets.revision) throw { kind: 'storage', detail: t('Os atalhos mudaram. Reabra Estilo e tente de novo.') }
      const names = items.map((item) => fold(item.name.trim().replace(/\s+/g, ' ')))
      if (new Set(names).size !== names.length) throw { kind: 'storage', detail: t('Já existe um atalho de texto com esse nome.') }
      snippets = { revision: revision + 1, items }
      return snippets
    },
    style_get: () => ({
      remaining: { chat: 5, email: 5, code: 1, docs: 0, other: 3 },
      profiles: forgotten || scenario === 'vazio'
        ? []
        : [
            { category: 'chat', text: 'Frases curtas, sem saudação longa. Usa “a gente” em vez de “nós”. Raramente põe ponto final na última frase.' },
            { category: 'email', text: 'Abre com o nome da pessoa e vírgula. Parágrafos de até três linhas. Fecha com “Abraço”.' },
          ],
    }),
    style_reset: () => { forgotten = true },
    microphones: () => (scenario === 'vazio' ? [] : [{ id: 'usb', name: 'Fifine USB' }, { id: 'int', name: t('Áudio interno, microfone digital') }]),
    mic_test: ({ on }) => {
      const id = ++run
      if (on) void levels(() => run === id)
    },
    card_close: () => emit('card', null),
    permissions: () => scenario === 'vazio' || scenario === 'mac'
      ? { microphone: true, accessibility: authorized, selection: true }
      : { microphone: null, accessibility: null, selection: scenario !== 'x11' },
    request_permissions: () => { authorized = true },
    set_key: async ({ provider, key }) => {
      await wait(300)
      if (key) keys.set(provider, origin(provider))
      else keys.delete(provider)
    },
    has_key: ({ provider }) => keys.has(provider) && (!provider.startsWith('custom_') || keys.get(provider) === origin(provider)),
    test_stt: async () => {
      await wait(700)
      if (config.stt.kind !== 'groq' && config.stt.kind !== 'local') throw { kind: 'auth', detail: 'provedor' }
      return 'Testando a transcrição.'
    },
    test_llm: async () => {
      await wait(900)
      return 'Funcionando.'
    },
    cli_status: ({ kind }) =>
      ({
        claude_cli: { installed: true, logged_in: true, path: '/home/ana/.local/bin/claude' },
        codex_cli: { installed: true, logged_in: false, path: '/usr/bin/codex' },
      })[kind as string] ?? { installed: false, logged_in: null, path: null },
    copy: ({ text }) => navigator.clipboard?.writeText(text).catch(() => {}),
    omarchy_setup: () => t('Atalhos gravados em ~/.config/prosa/shortcuts.lua e carregados no Hyprland.'),
    omarchy_sync: () => t('Atalhos gravados e carregados.'),
    open_url: ({ url: u }) => void window.open(u, '_blank', 'noopener'),
    save_file: ({ name }) => name,
    update_status: () => update,
    update_check: async () => {
      tell({ phase: 'checking' })
      await wait(600)
      tell({ phase: 'idle', checked_at: Date.now(), version: url.get('nova') })
    },
    update_install: async () => {
      for (let done = 0; done <= 100; done += 10) {
        tell({ phase: 'downloading', done, total: 100 })
        await wait(120)
      }
      tell({ phase: 'installing' })
      await wait(900)
      tell({ phase: 'idle', command: 'sudo /usr/lib/prosa/instalar-pacote /home/ana/.local/share/prosa/atualizacao/prosa-0.3.0.pkg.tar.zst ' + '3f9a'.repeat(16) + '' })
      throw { kind: 'cancelled' } satisfies AppError
    },
  }

  // Estas respondem sempre, para que o cenário de erro mostre a página e não uma tela em branco.
  const essential = ['about', 'language', 'take_settings', 'get_config', 'get_status', 'set_config', 'microphones', 'has_key', 'cli_status', 'permissions', 'system_theme', 'update_status']

  return {
    async call<K extends keyof Commands>(cmd: K, ...args: Parameters<Commands[K]>): Promise<ReturnType<Commands[K]>> {
      await wait(20)
      if (!essential.includes(cmd)) {
        if (scenario === 'carregando') await new Promise(() => {})
        if (scenario === 'erro') throw { kind: 'storage', detail: t('o disco está cheio') } satisfies AppError
      }
      // Cópia, como no IPC de verdade: a tela nunca divide objetos com o backend.
      return structuredClone(await commands[cmd](...args))
    },
    on<K extends keyof Events>(event: K, fn: (p: Events[K]) => void) {
      listeners[event].add(fn)
      return () => void listeners[event].delete(fn)
    },
  }
}
export type Mock = ReturnType<typeof create>
