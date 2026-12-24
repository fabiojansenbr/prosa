//! Estado compartilhado entre o motor, os comandos da interface, a CLI e a bandeja.
use crate::{engine::Msg, panels, paths, vault::Vault};
use prosa_core::{
    config::{Config, SttKind},
    platform::{Platform, Target},
    session::{Event, Mode},
    store::Store,
    Error, Result,
};
use prosa_platform::keys::Matcher;
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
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
    /// O pedido permite busca na web e a resposta está demorando o que uma busca demora.
    Searching,
}

/// Evento `state`.
#[derive(Debug, Clone, Serialize)]
pub struct State {
    pub phase: Phase,
    pub mode: Mode,
    pub elapsed_ms: u64,
    pub remaining_ms: u64,
    #[serde(rename = "where")]
    pub place: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    pub title: String,
    pub source: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Notice {
    pub text: String,
    /// Palavras que o aviso permite tirar do dicionário.
    pub undo: Option<Vec<i64>>,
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
    card: Option<Card>,
}

pub struct App {
    pub handle: AppHandle,
    pub platform: Arc<dyn Platform>,
    pub store: Store,
    pub vault: Vault,
    config: RwLock<Config>,
    live: Mutex<Live>,
    to_engine: Sender<Msg>,
    listener: Mutex<Option<Box<dyn Send>>>,
    /// Trechos dos pedidos que falharam, para Repetir; ficam só na memória.
    pub selections: Mutex<HashMap<i64, String>>,
    /// Muda a cada texto inserido: só o último é observado em busca de correções.
    corrections: AtomicU64,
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
    let url = cfg.stt.base_url.trim();
    let host = url.split_once("://").map_or(url, |(_, rest)| rest);
    let here = ["localhost", "127.0.0.1", "[::1]"].iter().any(|h| {
        host.strip_prefix(h)
            .is_some_and(|r| r.is_empty() || r.starts_with([':', '/']))
    });
    if cfg.stt.kind == SttKind::Custom && here {
        "local".into()
    } else {
        kind_name(cfg.stt.kind)
    }
}

fn config_file() -> PathBuf {
    paths::config_dir().join("config.json")
}

/// Um arquivo ilegível é posto de lado em vez de ser sobrescrito na próxima mudança.
fn load_config() -> Config {
    let file = config_file();
    let Ok(text) = fs::read(&file) else {
        return Config::default();
    };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        eprintln!("prosa: preferências ilegíveis ({e}); usando as padrão");
        let _ = fs::rename(&file, file.with_extension("json.invalido"));
        Config::default()
    })
}

fn save_config(cfg: &Config) -> Result<()> {
    let storage = |e: std::io::Error| Error::Storage(e.to_string());
    let mut file = tempfile::NamedTempFile::new_in(paths::config_dir()).map_err(storage)?;
    serde_json::to_writer_pretty(&mut file, cfg).map_err(|e| Error::Storage(e.to_string()))?;
    file.flush().map_err(storage)?;
    file.persist(config_file()).map_err(|e| storage(e.error))?;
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
            handle,
            platform,
            store,
            vault: Vault::default(),
            live: Mutex::new(Live {
                phase: Phase::Idle,
                mode: Mode::Dictate,
                since: Instant::now(),
                limit: Duration::ZERO,
                place: place(&config),
                card: None,
            }),
            config: RwLock::new(config),
            to_engine,
            listener: Mutex::default(),
            selections: Mutex::default(),
            corrections: AtomicU64::default(),
        };
        Ok(app)
    }

    pub fn send(&self, msg: Msg) {
        // Só falha ao encerrar, quando já não há o que fazer com a mensagem.
        let _ = self.to_engine.send(msg);
    }

    pub fn event(&self, event: Event) {
        self.send(Msg::Event(event, Instant::now()));
    }

    // Preferências

    pub fn config(&self) -> Config {
        self.config
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set_config(&self, new: Config) -> Result<()> {
        let old = self.config();
        if new == old {
            return Ok(());
        }
        if new.shortcuts != old.shortcuts {
            Matcher::new(&new.shortcuts)?;
        }
        if new.autostart != old.autostart {
            self.platform.set_autostart(new.autostart)?;
        }
        save_config(&new)?;
        *self.config.write().unwrap_or_else(PoisonError::into_inner) = new.clone();
        lock(&self.live).place = place(&new);
        if new.shortcuts != old.shortcuts {
            self.listen();
        }
        if new.retention != old.retention {
            self.store.purge(new.retention, now_ms())?;
        }
        Ok(())
    }

    /// Chave do provedor. Os que funcionam sem chave não podem parar por falta de cofre.
    pub fn key(&self, kind: impl Serialize, optional: bool) -> Result<Option<String>> {
        match self.vault.get(&kind_name(kind)) {
            Err(_) if optional => Ok(None),
            other => other,
        }
    }

    // Atalhos

    /// Falha sem a permissão do sistema; `housekeeping` tenta de novo até ela ser dada.
    pub fn listen(&self) -> bool {
        let mut listener = lock(&self.listener);
        *listener = None;
        let engine = self.to_engine.clone();
        let on = Box::new(move |e| {
            use prosa_core::platform::HotkeyEvent;
            let event = match e {
                HotkeyEvent::Press(m) => Event::Press(m),
                HotkeyEvent::Release(m) => Event::Release(m),
                HotkeyEvent::Cancel => Event::Cancel,
            };
            let _ = engine.send(Msg::Event(event, Instant::now()));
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
                elapsed_ms: elapsed.as_millis() as u64,
                remaining_ms: (live.limit - elapsed).as_millis() as u64,
                place: live.place.clone(),
            },
            card: live.card.clone(),
        }
    }

    pub fn recording(&self, mode: Mode, since: Instant, limit: Duration) {
        {
            let mut live = lock(&self.live);
            (live.phase, live.mode) = (Phase::Recording, mode);
            (live.since, live.limit) = (since, limit);
        }
        self.emit_state();
    }

    pub fn set_phase(&self, phase: Phase) {
        lock(&self.live).phase = phase;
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

    pub fn show_error(&self, error: Error) {
        panels::show_strip(&self.handle, panels::Strip::Message);
        self.emit("error", error);
    }

    pub fn show_notice(&self, notice: Notice) {
        panels::show_strip(&self.handle, panels::Strip::Message);
        self.emit("notice", notice);
    }

    /// Formato de módulo do Waybar, com os campos de `state` junto.
    pub fn bar_json(&self) -> String {
        let state = self.status().state;
        let mode = match state.mode {
            Mode::Dictate => "Ditar",
            Mode::Ask => "Perguntar",
            Mode::Translate => "Traduzir",
        };
        let seconds = state.elapsed_ms / 1000;
        let (class, text, tooltip) = match state.phase {
            Phase::Idle => ("idle", String::new(), "Prosa".to_owned()),
            Phase::Recording => (
                "recording",
                format!("{}:{:02}", seconds / 60, seconds % 60),
                format!("{mode}: gravando"),
            ),
            Phase::Processing => ("processing", "…".into(), format!("{mode}: escrevendo")),
            Phase::Searching => ("searching", "…".into(), format!("{mode}: pesquisando")),
        };
        let mut json = serde_json::to_value(&state).unwrap_or_default();
        json["class"] = class.into();
        json["text"] = text.into();
        json["tooltip"] = tooltip.into();
        json.to_string()
    }

    // Correções do usuário

    /// Acompanha o campo por dois minutos depois de inserir e aprende os nomes corrigidos.
    pub fn watch_corrections(self: &Arc<Self>, target: Target, inserted: String) {
        const EVERY: Duration = Duration::from_secs(5);
        const TURNS: u32 = 24;
        let turn = self.corrections.fetch_add(1, Ordering::Relaxed) + 1;
        let app = Arc::clone(self);
        thread::spawn(move || {
            let (mut last, mut settled) = (None, None);
            for _ in 0..TURNS {
                thread::sleep(EVERY);
                let current = app.corrections.load(Ordering::Relaxed) == turn;
                let focused = || {
                    app.platform
                        .active_target()
                        .is_ok_and(|t| t.id == target.id)
                };
                if !current || !focused() {
                    break;
                }
                let text = app.platform.field_text(&target).ok().flatten();
                // Duas leituras iguais: a pessoa parou de digitar no meio de uma palavra.
                if text.is_some() && text == last {
                    settled.clone_from(&text);
                }
                last = text;
            }
            if let Some(edited) = settled {
                app.learn(&inserted, &edited);
            }
        });
    }

    fn learn(&self, inserted: &str, edited: &str) {
        use prosa_core::{store::WordSource, text::learned_words};
        if !self.config().learn_words {
            return;
        }
        let added: Vec<_> = learned_words(inserted, edited)
            .into_iter()
            .filter_map(|(_, word)| {
                let id = self.store.word_add(&word, WordSource::Auto).ok()??;
                Some((id, format!("“{word}”")))
            })
            .collect();
        if added.is_empty() {
            return;
        }
        let (ids, names): (Vec<_>, Vec<_>) = added.into_iter().unzip();
        let verb = if ids.len() == 1 { "entrou" } else { "entraram" };
        self.send(Msg::Notice(Notice {
            text: format!("{} {verb} no dicionário", names.join(", ")),
            undo: Some(ids),
        }));
    }

    /// Solta os atalhos, guarda o que estiver em andamento e devolve o sistema como estava.
    pub fn shutdown(&self) {
        *lock(&self.listener) = None;
        let (done, wait) = mpsc::channel();
        self.send(Msg::Quit(done));
        let _ = wait.recv_timeout(Duration::from_secs(4));
        self.platform.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prosa_core::config::{LlmKind, SttConfig};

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
        assert_eq!(at(SttKind::Custom, "https://stt.exemplo.com"), "custom");
        assert_eq!(at(SttKind::Groq, "http://localhost"), "groq");
    }

    #[test]
    fn provider_names_match_the_interface() {
        assert_eq!(kind_name(SttKind::ElevenLabs), "eleven_labs");
        assert_eq!(kind_name(LlmKind::ClaudeCli), "claude_cli");
    }
}
