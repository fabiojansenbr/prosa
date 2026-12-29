//! Estado compartilhado entre o motor, os comandos da interface, a CLI e a bandeja.
use crate::{
    engine::Msg,
    panels, paths, tray,
    updates::Updates,
    vault::{self, Vault},
};
use prosa_core::{
    config::{Cleanup, Config, LlmConfig, LlmKind, Retention, SttConfig, SttKind},
    local,
    platform::{HotkeyEvent, Platform, Target},
    session::{Event, Mode},
    store::Store,
    stt::is_loopback,
    Error, Result,
};
use prosa_i18n::t;
use prosa_platform::keys::{self, Matcher};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    io::Write,
    sync::{
        mpsc::{self, Sender},
        Arc, Mutex, MutexGuard, PoisonError, RwLock,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Recording,
    Processing,
    /// O provedor avisou que está pesquisando na web agora.
    Searching,
}

/// Evento `state`.
#[derive(Debug, Clone, Serialize)]
pub struct State {
    pub phase: Phase,
    pub mode: Mode,
    pub language: Option<String>,
    pub elapsed_ms: u64,
    pub remaining_ms: u64,
    /// Para onde vai o áudio.
    #[serde(rename = "where")]
    pub place: String,
    /// Para onde vai o texto; vazio no nível literal, que não passa pela IA.
    #[serde(rename = "text_where")]
    pub text_place: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    pub title: String,
    pub source: String,
    pub body: String,
    /// Resposta da IA. Sem isso, `body` é texto a mostrar e copiar como está.
    pub markdown: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Notice {
    pub text: String,
    /// Palavras que o aviso permite tirar do dicionário.
    pub undo: Option<Vec<i64>>,
}

/// Evento `error`.
#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    #[serde(flatten)]
    pub error: Error,
    /// Item do histórico que tem o áudio desta falha; sem ele não há o que repetir.
    pub entry: Option<i64>,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self { error, entry: None }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    #[serde(flatten)]
    pub state: State,
    pub card: Option<Card>,
}

struct Live {
    phase: Phase,
    mode: Mode,
    since: Instant,
    limit: Duration,
    place: String,
    language: Option<String>,
    text_place: String,
    card: Option<Card>,
}

pub struct App {
    pub assistant: Mutex<crate::assistant::Session>,
    pub handle: AppHandle,
    pub platform: Arc<dyn Platform>,
    pub store: Store,
    pub edits: crate::edit::Memory,
    pub project_words: crate::project_words::Session,
    pub snippets: crate::snippets::Snippets,
    pub vault: Vault,
    config: RwLock<Config>,
    /// Duas mudanças ao mesmo tempo não podem se desfazer.
    saving: Mutex<()>,
    /// Quanto amplificar a voz enquanto ela é transcrita, segundo o ditado anterior.
    gain: Mutex<f32>,
    /// Itens do histórico em que alguém está escrevendo.
    busy: Arc<Mutex<HashSet<i64>>>,
    local: std::sync::OnceLock<mpsc::SyncSender<()>>,
    live: Mutex<Live>,
    to_engine: Sender<Msg>,
    listener: Mutex<Option<Box<dyn Send>>>,
    /// Muda a cada texto inserido: só o último é observado em busca de correções.
    corrections: CorrectionTurns,
    pub voices: crate::voice::Profiles,
    pub diagnostics: crate::diagnostics::Diagnostics,
    pub updates: Updates,
}

/// Enquanto existir, ninguém mais escreve no item.
pub struct Claim(Arc<Mutex<HashSet<i64>>>, i64);

impl Drop for Claim {
    fn drop(&mut self) {
        lock(&self.0).remove(&self.1);
    }
}

fn claim(busy: &Arc<Mutex<HashSet<i64>>>, id: i64) -> Option<Claim> {
    lock(busy).insert(id).then(|| Claim(Arc::clone(busy), id))
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub fn local_day(at_ms: i64) -> i64 {
    let offset = chrono::Local::now().offset().local_minus_utc();
    prosa_core::store::local_day(at_ms, offset)
}

/// O nome que a interface e o cofre usam para o provedor: o do JSON de configuração.
pub fn kind_name(kind: impl Serialize) -> String {
    match serde_json::to_value(kind) {
        Ok(serde_json::Value::String(name)) => name,
        _ => String::new(),
    }
}

/// `local` quando o áudio não sai deste computador.
fn place(cfg: &Config) -> String {
    if cfg.stt.kind == SttKind::Custom && is_loopback(cfg.stt.base_url.trim()) {
        "local".into()
    } else {
        kind_name(cfg.stt.kind)
    }
}

/// O mesmo para o texto do que se fala com `app` em foco; vazio quando nenhuma IA o recebe.
pub fn text_place(cfg: &Config, mode: Mode, app: &str) -> String {
    if mode == Mode::Dictate && cfg.cleanup_for(app) == Cleanup::Verbatim {
        return String::new();
    }
    let url = cfg.llm.base_url.trim();
    let here = match cfg.llm.kind {
        LlmKind::Ollama => url.is_empty() || is_loopback(url),
        LlmKind::Custom => is_loopback(url),
        _ => false,
    };
    if here {
        "local".into()
    } else {
        kind_name(cfg.llm.kind)
    }
}

/// Nomes no cofre das chaves dos servidores próprios: um para cada função, que podem ser de
/// donos diferentes.
const STT_SERVER: &str = "custom_stt";
const LLM_SERVER: &str = "custom_llm";

/// Um arquivo ilegível é posto de lado em vez de ser sobrescrito na próxima mudança.
fn load_config() -> Config {
    let file = paths::config_file();
    let Ok(text) = fs::read(&file) else {
        return Config::default();
    };
    let read: Config = serde_json::from_slice(&text).unwrap_or_else(|e| {
        eprintln!("prosa: preferências ilegíveis ({e}); usando as padrão");
        let _ = fs::rename(&file, file.with_extension("json.invalido"));
        Config::default()
    });
    read.upgraded()
}

fn save_config(cfg: &Config) -> Result<()> {
    let storage = |e: std::io::Error| Error::Storage(e.to_string());
    let mut file = tempfile::NamedTempFile::new_in(paths::config_dir()).map_err(storage)?;
    serde_json::to_writer_pretty(&mut file, cfg).map_err(|e| Error::Storage(e.to_string()))?;
    file.flush().map_err(storage)?;
    file.persist(paths::config_file())
        .map_err(|e| storage(e.error))?;
    Ok(())
}

impl App {
    pub fn new(
        handle: AppHandle,
        platform: Arc<dyn Platform>,
        to_engine: Sender<Msg>,
    ) -> Result<Self> {
        let config = load_config();
        let store = Store::open(&paths::data_dir().join("prosa.db"))?;
        let app = Self {
            assistant: Mutex::default(),
            edits: Default::default(),
            project_words: Default::default(),
            handle,
            platform,
            store,
            snippets: crate::snippets::Snippets::open(paths::data_dir().join("atalhos.json")),
            vault: Vault::default(),
            live: Mutex::new(Live {
                phase: Phase::Idle,
                mode: Mode::Dictate,
                since: Instant::now(),
                limit: Duration::ZERO,
                place: place(&config),
                language: None,
                text_place: text_place(&config, Mode::Dictate, ""),
                card: None,
            }),
            config: RwLock::new(config),
            saving: Mutex::default(),
            gain: Mutex::new(1.0),
            busy: Arc::default(),
            local: Default::default(),
            to_engine,
            listener: Mutex::default(),
            corrections: CorrectionTurns::default(),
            voices: Default::default(),
            diagnostics: Default::default(),
            updates: Updates::default(),
        };
        Ok(app)
    }

    pub fn send(&self, msg: Msg) {
        // Só falha ao encerrar, quando já não há o que fazer com a mensagem.
        let _ = self.to_engine.send(msg);
    }

    pub fn event(&self, event: Event) {
        self.send(Msg::Event(event, Instant::now(), None));
    }

    // Preferências

    pub fn config(&self) -> Config {
        self.config
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Uma troca de provedor só vale para os próximos pedidos.
    pub fn speech_config(&self) -> (Config, Option<Arc<local::Reservation>>) {
        let current = self.config.read().unwrap_or_else(PoisonError::into_inner);
        let mut cfg = current.clone();
        let reservation = local::reserve(&mut cfg.stt).map(Arc::new);
        (cfg, reservation)
    }

    pub fn set_config(&self, new: Config) -> Result<()> {
        let _saving = lock(&self.saving);
        self.apply_config(Config {
            // A janela pode ter lido as preferências antes do último arraste.
            pill_spot: self.config().pill_spot,
            ..new
        })
    }

    pub fn set_pill_spot(&self, spot: [i32; 2]) -> Result<()> {
        let _saving = lock(&self.saving);
        self.apply_config(Config {
            pill_spot: Some(spot),
            ..self.config()
        })
    }

    pub fn set_microphone(&self, id: String) -> Result<()> {
        let _saving = lock(&self.saving);
        self.apply_config(Config {
            microphone: id,
            ..self.config()
        })
    }

    fn apply_config(&self, mut new: Config) -> Result<()> {
        let old = self.config();
        if new == old {
            return Ok(());
        }
        if new.shortcuts != old.shortcuts {
            Matcher::new(&new.shortcuts)?;
        }
        // Só o que mudou: um endereço ruim já no arquivo não pode travar as outras preferências.
        for (new, old) in [
            (&new.stt.base_url, &old.stt.base_url),
            (&new.llm.base_url, &old.llm.base_url),
        ] {
            if new != old {
                vault::refuse_credentials(new)?;
            }
        }
        if new.autostart != old.autostart {
            if paths::PREVIEW {
                return Err(Error::Internal);
            }
            self.platform.set_autostart(new.autostart)?;
        }
        let (before, lang) = (prosa_i18n::current(), new.lang());
        if lang != before {
            new = new.relocalized(before, lang);
        }
        save_config(&new)?;
        // Um ditado revisado por um provedor não vai para outro só para ensinar o estilo.
        if (new.llm.kind, &new.llm.base_url) != (old.llm.kind, &old.llm.base_url) {
            if let Err(e) = self.store.style_mark() {
                eprintln!("prosa: {e}");
            }
        }
        *self.config.write().unwrap_or_else(PoisonError::into_inner) = new.clone();
        {
            let mut live = lock(&self.live);
            if live.phase == Phase::Idle {
                live.place = place(&new);
            }
        }
        if lang != before {
            prosa_i18n::set(lang);
            tray::relabel(&self.handle);
            self.emit("language", ());
        }
        if old.voice_profile && !new.voice_profile {
            self.voices.clear();
        }
        if new.microphone != old.microphone {
            self.emit("microphone_changed", ());
        }
        if new.shortcuts != old.shortcuts {
            self.listen();
        }
        if new.stt != old.stt {
            self.open_local();
        }
        if new.theme != old.theme || new.indicator != old.indicator {
            panels::retheme(&self.handle);
        }
        if new.retention != old.retention {
            self.edits.clear();
            self.store.purge(new.retention, now_ms())?;
        }
        Ok(())
    }

    /// Uma fila só para as trocas. Ao acordar, lê a escolha mais recente.
    pub fn watch_local(self: &Arc<Self>) {
        let (send, recv) = mpsc::sync_channel(1);
        let _ = self.local.set(send);
        let app = Arc::clone(self);
        thread::spawn(move || {
            let mut pending = true;
            loop {
                if pending {
                    pending = !local::prepare(&app.config().stt);
                }
                match recv.recv_timeout(Duration::from_secs(1)) {
                    Ok(()) => pending = true,
                    Err(mpsc::RecvTimeoutError::Timeout) => local::refresh(),
                    Err(_) => break,
                }
            }
        });
    }

    pub fn open_local(&self) {
        if let Some(send) = self.local.get() {
            let _ = send.try_send(());
        }
        self.emit("local", ());
    }

    /// Toda transcrição passa por aqui antes, e por isso aqui o endereço também é conferido.
    pub fn stt_key(&self, cfg: &SttConfig) -> Result<Option<String>> {
        if cfg.kind == SttKind::Local {
            return Ok(None);
        }
        vault::refuse_credentials(&cfg.base_url)?;
        match cfg.kind {
            // Quem funciona sem chave não pode parar por falta de cofre.
            SttKind::Custom => Ok(self.server_key(STT_SERVER, &cfg.base_url).unwrap_or(None)),
            kind => self.vault.get(&kind_name(kind)),
        }
    }

    /// Como `stt_key`, para tudo que vai à IA.
    pub fn llm_key(&self, cfg: &LlmConfig) -> Result<Option<String>> {
        vault::refuse_credentials(&cfg.base_url)?;
        match cfg.kind {
            LlmKind::Ollama => Ok(None),
            LlmKind::Custom => Ok(self.server_key(LLM_SERVER, &cfg.base_url).unwrap_or(None)),
            kind if kind.is_subscription() => Ok(None),
            kind => self.vault.get(&kind_name(kind)),
        }
    }

    fn server_key(&self, name: &str, url: &str) -> Result<Option<String>> {
        let Some(origin) = vault::origin(url) else {
            return Ok(None);
        };
        let stored = self.vault.get(name)?;
        Ok(stored.and_then(|s| vault::unbind(&origin, &s)))
    }

    /// Endereço ao qual a chave pertence, se `name` for de um servidor próprio.
    fn server_url(&self, name: &str) -> Option<String> {
        let cfg = self.config();
        match name {
            STT_SERVER => Some(cfg.stt.base_url),
            LLM_SERVER => Some(cfg.llm.base_url),
            _ => None,
        }
    }

    pub fn set_key(&self, name: &str, key: &str) -> Result<()> {
        match self.server_url(name) {
            Some(url) if !key.trim().is_empty() => {
                let origin = vault::origin(&url).ok_or_else(|| {
                    Error::NotConfigured(t!("o endereço do servidor, antes da chave").into())
                })?;
                self.vault.set(name, &vault::bind(&origin, key))
            }
            _ => self.vault.set(name, key),
        }
    }

    pub fn has_key(&self, name: &str) -> Result<bool> {
        let key = match self.server_url(name) {
            Some(url) => self.server_key(name, &url),
            None => self.vault.get(name),
        };
        Ok(key?.is_some())
    }

    pub fn gain(&self) -> f32 {
        *lock(&self.gain)
    }

    pub fn set_gain(&self, gain: f32) {
        *lock(&self.gain) = gain;
    }

    // Histórico

    /// Reserva o item para repetir. Falha se ele ainda está sendo escrito.
    pub fn claim(&self, id: i64) -> Result<Claim> {
        claim(&self.busy, id)
            .ok_or_else(|| Error::Storage(t!("este item ainda está em andamento").into()))
    }

    /// Cria um item já reservado: a lista fica fechada para ninguém o pegar entre uma coisa e outra.
    pub fn open_item<T>(&self, create: impl FnOnce() -> (T, i64)) -> (T, Option<Claim>) {
        let mut busy = lock(&self.busy);
        let (made, id) = create();
        let new = id > 0 && busy.insert(id);
        (made, new.then(|| Claim(Arc::clone(&self.busy), id)))
    }

    pub fn is_busy(&self, id: i64) -> bool {
        lock(&self.busy).contains(&id)
    }

    // Atalhos

    /// Falha sem a permissão do sistema; `housekeeping` tenta de novo até ela ser dada.
    pub fn listen(&self) -> bool {
        if paths::PREVIEW {
            return true;
        }
        let mut listener = lock(&self.listener);
        *listener = None;
        let engine = self.to_engine.clone();
        let on = Box::new(move |e: HotkeyEvent| {
            let _ = engine.send(Msg::Event(e.into(), Instant::now(), None));
        });
        *listener = self.platform.listen(&self.config().shortcuts, on).ok();
        listener.is_some()
    }

    pub fn housekeeping(self: &Arc<Self>) {
        const HOUR: Duration = Duration::from_secs(3600);
        let app = Arc::clone(self);
        thread::spawn(move || {
            let mut purged: Option<Instant> = None;
            loop {
                if purged.is_none_or(|t| t.elapsed() > HOUR) {
                    purged = Some(Instant::now());
                    if let Err(e) = app.store.purge(app.config().retention, now_ms()) {
                        eprintln!("prosa: {e}");
                    }
                }
                let listening = lock(&app.listener).is_some() || app.listen();
                thread::sleep(if listening {
                    HOUR
                } else {
                    Duration::from_secs(2)
                });
            }
        });
    }

    // O que a interface mostra

    pub fn status(&self) -> Status {
        let live = lock(&self.live);
        let elapsed = match live.phase {
            Phase::Recording => live.since.elapsed().min(live.limit),
            _ => Duration::ZERO,
        };
        Status {
            state: State {
                phase: live.phase,
                mode: live.mode,
                language: live.language.clone(),
                elapsed_ms: elapsed.as_millis() as u64,
                remaining_ms: (live.limit - elapsed).as_millis() as u64,
                place: live.place.clone(),
                text_place: live.text_place.clone(),
            },
            card: live.card.clone(),
        }
    }

    /// Ninguém perceberia o Prosa fechar e abrir: sem janela nem cartão, e há tempo sem ditar.
    pub fn unattended(&self) -> bool {
        if lock(&self.assistant).has_session() {
            return false;
        }
        let live = lock(&self.live);
        live.phase == Phase::Idle
            && live.card.is_none()
            && live.since.elapsed() > Duration::from_secs(600)
            && lock(&self.busy).is_empty()
            && !panels::main_open(&self.handle)
    }

    pub fn recording(
        &self,
        cfg: &Config,
        mode: Mode,
        since: Instant,
        limit: Duration,
        language: Option<String>,
    ) {
        let text_place = text_place(cfg, mode, "");
        {
            let mut live = lock(&self.live);
            live.place = place(cfg);
            live.language = language;
            live.text_place = text_place;
            (live.phase, live.mode) = (Phase::Recording, mode);
            (live.since, live.limit) = (since, limit);
        }
        keys::set_recording(true);
        self.emit_state();
    }

    pub fn set_language(&self, lang: String) {
        lock(&self.live).language = Some(lang);
        self.emit_state();
    }

    pub fn set_phase(&self, phase: Phase) {
        {
            let mut live = lock(&self.live);
            live.phase = phase;
            if phase == Phase::Idle {
                live.place = place(&self.config());
            }
        }
        keys::set_recording(phase != Phase::Idle);
        if matches!(phase, Phase::Processing | Phase::Searching) {
            panels::working(&self.handle, phase == Phase::Searching);
        }
        self.emit_state();
    }

    /// O app em foco, que pode ter nível próprio, só é conhecido depois de a gravação começar.
    pub fn set_text_place(&self, place: String) {
        lock(&self.live).text_place = place;
        self.emit_state();
    }

    pub fn emit_state(&self) {
        self.emit("state", self.status().state);
    }

    pub fn emit(&self, event: &str, payload: impl Serialize + Clone) {
        let _ = self.handle.emit(event, payload);
    }

    pub fn show_card(&self, card: Card) {
        lock(&self.live).card = Some(card.clone());
        self.emit("card", card);
        panels::show_card(&self.handle);
    }

    /// Fechado, o cartão é esquecido: uma página que recarregasse o mostraria de novo.
    pub fn hide_card(&self) {
        lock(&self.live).card = None;
        panels::hide_card(&self.handle);
        self.emit("card", None::<Card>);
    }

    pub fn show_error(&self, failure: Failure) {
        panels::show_message(&self.handle, "error", failure);
    }

    pub fn show_notice(&self, notice: Notice) {
        panels::show_message(&self.handle, "notice", notice);
    }

    /// Formato de módulo do Waybar, com os campos de `state` junto.
    pub fn bar_json(&self) -> String {
        let state = self.status().state;
        let mode = match state.mode {
            Mode::Dictate => t!("Ditar"),
            Mode::Ask => t!("Perguntar"),
            Mode::Translate => t!("Traduzir"),
        };
        let seconds = state.elapsed_ms / 1000;
        let (class, text, tooltip) = match state.phase {
            Phase::Idle => ("idle", String::new(), "Prosa".to_owned()),
            Phase::Recording => (
                "recording",
                format!("{}:{:02}", seconds / 60, seconds % 60),
                t!("{modo}: gravando", modo = mode),
            ),
            Phase::Processing => (
                "processing",
                "…".into(),
                t!("{modo}: escrevendo", modo = mode),
            ),
            Phase::Searching => (
                "searching",
                "…".into(),
                t!("{modo}: pesquisando", modo = mode),
            ),
        };
        let mut json = serde_json::to_value(&state).unwrap_or_default();
        json["class"] = class.into();
        json["text"] = text.into();
        json["tooltip"] = tooltip.into();
        json.to_string()
    }

    // Correções do usuário

    /// Chamar antes de editar ou colar um atalho. O observador anterior
    /// pode estar dormindo ou aguardando uma leitura do sistema.
    pub fn stop_corrections(&self) {
        self.corrections.next();
    }

    /// Acompanha o campo por dois minutos depois de inserir e aprende os nomes corrigidos.
    pub fn watch_corrections(
        self: &Arc<Self>,
        target: Target,
        inserted: String,
        remember_app: bool,
        sample: Option<u64>,
    ) {
        let turn = self.corrections.next();
        if target.terminal {
            return;
        }
        let app = Arc::clone(self);
        thread::spawn(move || {
            let start = Instant::now();
            let (mut seen, mut moved) = (Readings::default(), start);
            while start.elapsed() < Duration::from_secs(120) {
                // Quem está digitando pode enviar a qualquer momento, e aí o campo se esvazia.
                let fast = moved.elapsed() < Duration::from_secs(10);
                thread::sleep(Duration::from_millis(if fast { 300 } else { 3000 }));
                if !app.corrections.current(turn)
                    || !app
                        .config
                        .read()
                        .unwrap_or_else(PoisonError::into_inner)
                        .learn_words
                    || !app.platform.still_focused(&target)
                {
                    break;
                }
                let Some(text) = app.platform.field_text(&target).ok().flatten() else {
                    continue;
                };
                if seen.last.as_ref() != Some(&text) {
                    moved = Instant::now();
                }
                if !seen.observe(&inserted, text) {
                    break;
                }
            }
            if let Some(edited) = seen.settled {
                let name = if remember_app { &target.app[..] } else { "" };
                let cfg = app.config();
                if let Some(learned) = app.corrections.save_if_current(turn, || {
                    save_corrections(&app.store, &cfg, name, &inserted, &edited)
                }) {
                    app.report_corrections(learned, sample, cfg.learn_words);
                }
            }
        });
    }

    fn report_corrections(&self, learned: Learned, sample: Option<u64>, enabled: bool) {
        let Learned { corrected, added } = learned;
        if enabled && sample.is_some_and(|id| self.diagnostics.observe(id, corrected)) {
            self.emit("diagnostics-changed", ());
        }
        if added.is_empty() {
            return;
        }
        let (ids, names): (Vec<_>, Vec<_>) = added.into_iter().unzip();
        let names = names.join(", ");
        self.send(Msg::Notice(Notice {
            text: if ids.len() == 1 {
                t!("{palavra} entrou no dicionário", palavra = names)
            } else {
                t!("{palavras} entraram no dicionário", palavras = names)
            },
            undo: Some(ids),
        }));
    }

    /// Solta os atalhos, guarda o que estiver em andamento e devolve o sistema como estava.
    pub fn shutdown(&self) {
        lock(&self.assistant).cancel();
        local::closing();
        *lock(&self.listener) = None;
        let (done, wait) = mpsc::channel();
        self.send(Msg::Quit(done));
        let _ = wait.recv_timeout(Duration::from_secs(4));
        self.platform.shutdown();
        local::shutdown();
    }
}

#[derive(Default)]
struct CorrectionTurns(Mutex<u64>);

impl CorrectionTurns {
    fn next(&self) -> u64 {
        let mut turn = lock(&self.0);
        *turn = turn.wrapping_add(1);
        *turn
    }

    fn current(&self, turn: u64) -> bool {
        *lock(&self.0) == turn
    }

    // A invalidação e a gravação são mutuamente exclusivas. Assim, uma
    // leitura atrasada nunca grava depois que stop_corrections retorna.
    fn save_if_current(&self, turn: u64, save: impl FnOnce() -> Learned) -> Option<Learned> {
        let current = lock(&self.0);
        (*current == turn).then(save)
    }
}

/// Corrigir uma palavra já cadastrada também conta no diagnóstico.
pub(crate) struct Learned {
    corrected: bool,
    added: Vec<(i64, String)>,
}

/// A palavra continua sendo parte do dicionário. A associação com o que foi
/// ouvido só é guardada para ditados que permitem essa memória no início e no fim.
pub(crate) fn save_corrections(
    store: &Store,
    cfg: &Config,
    app: &str,
    inserted: &str,
    edited: &str,
) -> Learned {
    if !cfg.learn_words {
        return Learned {
            corrected: false,
            added: Vec::new(),
        };
    }
    let app = if cfg.retention == Retention::Never {
        ""
    } else {
        app
    };
    let pairs = prosa_core::text::learned_words(inserted, edited);
    let corrected = !pairs.is_empty();
    let added = pairs
        .into_iter()
        .filter_map(|(heard, word)| {
            let id = store.learn_correction(app, &heard, &word).ok()??;
            Some((id, format!("“{word}”")))
        })
        .collect();
    Learned { corrected, added }
}

/// O que já foi lido do campo depois de colar.
#[derive(Default)]
struct Readings {
    last: Option<String>,
    /// Lido duas vezes seguidas: a pessoa não estava no meio de uma palavra.
    settled: Option<String>,
}

impl Readings {
    /// `false` quando o campo já é outro: a mensagem foi enviada ou apagada.
    fn observe(&mut self, inserted: &str, text: String) -> bool {
        if self.last.as_ref() == Some(&text) {
            self.settled = Some(text);
            return true;
        }
        if !related(inserted, &text) {
            return self.last.is_none();
        }
        self.last = Some(text);
        true
    }
}

/// Evita calcular a diferença inteira a cada tecla. Em ditados curtos, até todas
/// as palavras podem mudar de grafia.
fn related(inserted: &str, text: &str) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    if text.contains(inserted) {
        return true;
    }
    fn words(s: &str) -> HashSet<&str> {
        s.split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .filter(|w| !w.is_empty())
            .collect()
    }
    let before = words(inserted);
    let after = words(text);
    before.intersection(&after).count() * 2 >= before.len()
        || (inserted.split_whitespace().take(5).count() <= 4
            && !prosa_core::text::learned_words(inserted, text).is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopped_observer_discards_settled_and_late_readings() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("prosa.db")).unwrap();
        let cfg = Config::default();
        let turns = CorrectionTurns::default();
        let original = "Fale com a Tays amanhã cedo";
        let changed = "Fale com a Thaís amanhã cedo";
        for invalidate_before_last_read in [false, true] {
            let turn = turns.next();
            let mut seen = Readings::default();
            assert!(seen.observe(original, changed.into()));
            if invalidate_before_last_read {
                turns.next();
            }
            assert!(seen.observe(original, changed.into()));
            if !invalidate_before_last_read {
                turns.next();
            }
            assert!(!turns.current(turn));
            let edited = seen.settled.unwrap();
            assert!(turns
                .save_if_current(turn, || {
                    save_corrections(&store, &cfg, "editor", original, &edited)
                })
                .is_none());
        }
        assert!(store.vocabulary("editor", "").unwrap().words.is_empty());
        let next = turns.next();
        let learned = turns
            .save_if_current(next, || {
                // A geração não pode mudar entre a conferência e a gravação.
                assert!(turns.0.try_lock().is_err());
                save_corrections(&store, &cfg, "editor", original, changed)
            })
            .unwrap();
        assert_eq!(learned.added.len(), 1);
        let hints = store.vocabulary("editor", "").unwrap();
        assert_eq!(hints.words, ["Thaís"]);
        assert!(hints.corrections.is_empty());
    }

    #[test]
    fn addresses_do_not_become_spelling_pairs() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("prosa.db")).unwrap();
        let cfg = Config::default();
        for _ in 0..2 {
            save_corrections(
                &store,
                &cfg,
                "editor",
                "contate maria@empresa.com hoje",
                "contate MariaEmpresa hoje",
            );
        }
        let v = store.vocabulary("editor", "").unwrap();
        assert!(v.corrections.is_empty());
        assert_eq!(v.words, ["MariaEmpresa"]);
    }

    #[test]
    fn one_dictation_does_not_confirm_the_same_correction_twice() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("prosa.db")).unwrap();
        let cfg = Config::default();
        let Learned { corrected, added } = save_corrections(
            &store,
            &cfg,
            "editor",
            "fale com Taís hoje e procure tai\u{301}s amanhã",
            "fale com Thaís hoje e procure Thaís amanhã",
        );
        assert_eq!(added.len(), 1);
        assert!(corrected);
        assert!(store
            .vocabulary("editor", "")
            .unwrap()
            .corrections
            .is_empty());
    }

    #[test]
    fn diagnostic_counts_existing_corrections_but_not_unchanged_text() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("prosa.db")).unwrap();
        let cfg = Config::default();
        let original = "Fale com a Tays amanhã cedo";
        let changed = "Fale com a Thaís amanhã cedo";
        let learn = |edited| save_corrections(&store, &cfg, "editor", original, edited);
        assert!(!learn(original).corrected);
        assert_eq!(learn(changed).added.len(), 1);
        let repeated = learn(changed);
        assert!(repeated.corrected);
        assert!(repeated.added.is_empty());
    }

    #[test]
    fn corrections_respect_learning_and_retention() {
        use prosa_core::config::Retention;
        let before = "Fale com a Tays amanhã cedo";
        let after = "Fale com a Thaís amanhã cedo";
        for cfg in [
            Config {
                learn_words: false,
                ..Config::default()
            },
            Config {
                retention: Retention::Never,
                ..Config::default()
            },
        ] {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::open(&dir.path().join("prosa.db")).unwrap();
            for _ in 0..2 {
                save_corrections(&store, &cfg, "editor", before, after);
            }
            let v = store.vocabulary("editor", "").unwrap();
            assert!(v.corrections.is_empty());
            assert_eq!(!v.words.is_empty(), cfg.learn_words);
        }
    }

    #[test]
    fn keeps_the_correction_before_sending() {
        let original = "Fala com a Tays amanhã cedo";
        let corrected = "Fala com a Thaís amanhã cedo";
        for next in ["  ", "Outra mensagem para a equipe"] {
            let mut seen = Readings::default();
            for text in [
                original,
                original,
                "Fala com a Thaí amanhã cedo",
                corrected,
                corrected,
            ] {
                assert!(seen.observe(original, text.into()));
            }
            assert!(!seen.observe(original, next.into()));
            assert_eq!(seen.settled.as_deref(), Some(corrected));
        }
        assert!(related("type script", "TypeScript"));
    }

    #[test]
    fn a_half_typed_word_is_not_a_correction() {
        let original = "manda isso pro Joao";
        let mut seen = Readings::default();
        for text in [original, original, "manda isso pro Joã"] {
            assert!(seen.observe(original, text.into()));
        }
        assert!(!seen.observe(original, String::new()));
        assert_eq!(seen.settled.as_deref(), Some(original));
    }

    #[test]
    fn reverting_a_correction_clears_it() {
        let original = "manda pro joao";
        let mut seen = Readings::default();
        for text in ["manda pro João", "manda pro João", original, original] {
            assert!(seen.observe(original, text.into()));
        }
        assert!(!seen.observe(original, String::new()));
        assert_eq!(seen.settled.as_deref(), Some(original));
    }

    #[test]
    fn failure_event_carries_the_entry_beside_the_error() {
        let json = |error, entry| serde_json::to_value(Failure { error, entry }).unwrap();
        assert_eq!(
            json(Error::Network("Groq".into()), Some(7)),
            serde_json::json!({"kind": "network", "detail": "Groq", "entry": 7})
        );
        assert_eq!(
            json(Error::NoSpeech, None),
            serde_json::json!({"kind": "no_speech", "entry": null})
        );
    }

    #[test]
    fn um_item_so_tem_um_dono_por_vez() {
        let busy = Arc::default();
        let first = claim(&busy, 7).unwrap();
        assert!(claim(&busy, 7).is_none());
        assert!(claim(&busy, 8).is_some());
        drop(first);
        assert!(claim(&busy, 7).is_some());
    }

    #[test]
    fn only_a_loopback_server_counts_as_local() {
        let at = |kind, url: &str| {
            place(&Config {
                stt: SttConfig {
                    kind,
                    base_url: url.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
        };
        assert_eq!(at(SttKind::Local, ""), "local");
        assert_eq!(at(SttKind::Custom, "http://127.0.0.1:9000/v1"), "local");
        assert_eq!(
            at(SttKind::Custom, "http://localhost.evil.com/v1"),
            "custom"
        );
        for disguised in [
            "http://localhost:x@evil.example/v1",
            "http://127.0.0.1:9000@evil.example/v1",
            "http://127.evil.example/v1",
        ] {
            assert_eq!(at(SttKind::Custom, disguised), "custom", "{disguised}");
        }
        assert_eq!(at(SttKind::Custom, "https://stt.exemplo.com"), "custom");
        assert_eq!(at(SttKind::Groq, "http://localhost"), "groq");
    }

    #[test]
    fn the_strip_says_where_the_text_goes() {
        let cfg = |kind, url: &str| Config {
            llm: LlmConfig {
                kind,
                base_url: url.into(),
                ..Default::default()
            },
            app_rules: vec![prosa_core::config::AppRule {
                app: "banco".into(),
                cleanup: Some(Cleanup::Verbatim),
                tone: Default::default(),
                note: String::new(),
            }],
            ..Default::default()
        };
        let at = |kind, url: &str| text_place(&cfg(kind, url), Mode::Dictate, "slack");
        assert_eq!(at(LlmKind::ClaudeCli, ""), "claude_cli");
        assert_eq!(at(LlmKind::Ollama, ""), "local");
        assert_eq!(at(LlmKind::Ollama, "http://127.evil.example/v1"), "ollama");
        assert_eq!(at(LlmKind::Custom, "http://localhost:1/v1"), "local");
        assert_eq!(
            at(LlmKind::Custom, "http://localhost:1@evil.example"),
            "custom"
        );
        let literal = cfg(LlmKind::Groq, "");
        assert_eq!(text_place(&literal, Mode::Dictate, "banco"), "");
        assert_eq!(text_place(&literal, Mode::Translate, "banco"), "groq");
    }

    #[test]
    fn provider_names_match_the_interface() {
        assert_eq!(kind_name(SttKind::ElevenLabs), "eleven_labs");
        assert_eq!(kind_name(LlmKind::ClaudeCli), "claude_cli");
    }
}
