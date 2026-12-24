//! Do áudio gravado ao texto entregue: transcreve, revisa, guarda no histórico e só então cola.
use crate::{
    app::{self, lock, App, Card},
    capture::Capture,
    engine::Msg,
    sounds::{self, Sound},
};
use prosa_core::{
    audio,
    config::{Config, LlmKind, Retention, SttKind},
    llm::{self, Prompt},
    platform::{Delivery, Target},
    session::Mode,
    store::{Entry, HistoryFilter, Status, WordFilter},
    stt,
    text::{self, AskOutcome, Context},
    Error, Result,
};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// A tecla costuma ser solta junto com a última sílaba, que ainda está nos buffers do sistema.
const TAIL: Duration = Duration::from_millis(150);
/// Resposta sem busca raramente passa disto.
const SEARCH_AFTER: Duration = Duration::from_secs(4);
const INTERRUPTED: &str = "O Prosa fechou antes de terminar";
const CANCELLED: &str = "Cancelado";
/// A cada tantos ditados, o perfil de estilo do tipo de app é revisto.
const STYLE_EVERY: i64 = 10;

pub struct Recording {
    pub mode: Mode,
    pub capture: Capture,
    pub started: Instant,
    pub sensed: JoinHandle<Sensed>,
    /// Aviso sonoro e silêncio dos outros apps; soltar o guarda devolve o som.
    pub hush: JoinHandle<Option<Box<dyn Send>>>,
    pub language: Option<String>,
}

/// O que estava na tela quando a gravação começou.
#[derive(Default)]
pub struct Sensed {
    pub target: Target,
    pub selection: Option<String>,
}

/// O que mostrar depois que a faixa sai da tela.
pub enum After {
    Nothing,
    Failed(Error),
    Card(Card),
}

enum Outcome {
    Write(String),
    Show(String),
    Visit(String),
}

struct Spoken {
    samples: Vec<f32>,
    entry: Entry,
    language: Option<String>,
    target: Target,
    selection: Option<String>,
}

/// Para a captura e reúne o que as threads auxiliares descobriram.
fn stop(app: &App, recording: Recording, tail: Duration) -> Spoken {
    thread::sleep(tail);
    let elapsed = recording.started.elapsed();
    let samples = recording.capture.finish();
    let (hush, sounds) = (recording.hush, app.config().sounds);
    thread::spawn(move || {
        drop(hush.join());
        if sounds {
            sounds::play(Sound::Stop);
        }
    });
    let Sensed { target, selection } = recording.sensed.join().unwrap_or_default();
    let created_at = app::now_ms() - elapsed.as_millis() as i64;
    let entry = Entry {
        app: target.app.clone(),
        title: target.title.clone(),
        duration_ms: elapsed.as_millis() as u32,
        ..Entry::new(recording.mode, created_at, app::local_day(created_at))
    };
    Spoken {
        samples,
        entry,
        language: recording.language,
        target,
        selection,
    }
}

/// Cria o item já com o áudio e como interrompido: se o app cair no meio, nada se perde.
/// Com retenção "nunca" nada vai para o disco.
fn open_entry(app: &App, cfg: &Config, entry: &mut Entry, wav: &[u8], reason: &str) -> Result<()> {
    entry.status = Status::Failed;
    entry.error = Some(reason.into());
    if cfg.retention == Retention::Never {
        return Ok(());
    }
    if cfg.keep_audio && !wav.is_empty() {
        let name = format!("{}.wav", entry.created_at);
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options
            .open(app.store.audio_dir().join(&name))
            .and_then(|mut f| f.write_all(wav))
            .map_err(|e| Error::Storage(e.to_string()))?;
        entry.audio = Some(name);
    }
    entry.id = app.store.insert(entry, cfg.retention)?.unwrap_or(0);
    Ok(())
}

fn save(app: &App, entry: &Entry) -> Result<()> {
    match entry.id {
        0 => Ok(()),
        _ => app.store.update(entry).map(drop),
    }
}

pub fn discard(app: &App, recording: Recording) {
    let mut spoken = stop(app, recording, Duration::ZERO);
    let cfg = app.config();
    // Sem áudio guardado não há o que repetir, e um item vazio só atrapalha.
    if !cfg.keep_audio {
        return;
    }
    let wav = audio::speech(&spoken.samples, cfg.whisper_boost)
        .map(|s| audio::encode_wav(&s))
        .unwrap_or_default();
    if wav.is_empty() {
        return;
    }
    if let Err(e) = open_entry(app, &cfg, &mut spoken.entry, &wav, CANCELLED) {
        eprintln!("prosa: {e}");
    }
}

pub fn run(app: &Arc<App>, recording: Recording, job: u64, cancel: &AtomicBool) -> After {
    let Spoken {
        samples,
        mut entry,
        language,
        target,
        selection,
    } = stop(app, recording, TAIL);
    let cfg = app.config();
    let speech = audio::speech(&samples, cfg.whisper_boost);
    let wav = audio::encode_wav(speech.as_deref().unwrap_or(&samples));
    entry.provider = app::kind_name(cfg.stt.kind);
    let mut stored = open_entry(app, &cfg, &mut entry, &wav, INTERRUPTED);

    let result = if speech.is_some() {
        compose(
            app,
            &cfg,
            &mut entry,
            &Request {
                wav: Some(&wav),
                target: &target,
                selection: selection.as_deref(),
                language: language.as_deref(),
                cancel,
                job: Some(job),
            },
        )
    } else if samples.iter().all(|s| *s == 0.0) {
        Err(Error::Microphone(
            "não chegou nenhum som; veja se ele está mudo ou sem permissão".into(),
        ))
    } else {
        Err(Error::NoSpeech)
    };
    // Último instante em que cancelar ainda evita a inserção.
    let result = result.and_then(|o| match cancel.load(Ordering::Relaxed) {
        true => Err(Error::Cancelled),
        false => Ok(o),
    });

    let outcome = match result {
        Ok(outcome) => outcome,
        Err(e) => {
            entry.error = Some(capitalized(&e.to_string()));
            if let Err(e) = save(app, &entry) {
                eprintln!("prosa: {e}");
            }
            if let (Some(selection), true) = (selection, entry.id > 0) {
                lock(&app.selections).insert(entry.id, selection);
            }
            return After::Failed(e);
        }
    };

    // O texto fica guardado antes de qualquer tentativa de inserir.
    entry.status = Status::Ok;
    entry.error = None;
    stored = stored.and(match cfg.retention {
        Retention::Never => app.store.insert(&entry, Retention::Never).map(drop),
        _ => save(app, &entry),
    });
    let after = deliver(app, &cfg, &mut entry, target, selection, outcome);
    if entry.mode == Mode::Dictate && cfg.learn_style && entry.id > 0 && entry.id % STYLE_EVERY == 0
    {
        learn_style(Arc::clone(app), cfg, entry);
    }
    match (after, stored) {
        (After::Nothing, Err(e)) => After::Failed(e),
        (after, _) => after,
    }
}

fn deliver(
    app: &Arc<App>,
    cfg: &Config,
    entry: &mut Entry,
    target: Target,
    selection: Option<String>,
    outcome: Outcome,
) -> After {
    match outcome {
        Outcome::Write(text) => {
            let refused = if target.editable == Some(false) {
                Some("O cursor não estava num campo que aceite texto".to_owned())
            } else {
                match app.platform.insert(&target, &text) {
                    Ok(Delivery::Pasted) => None,
                    Ok(Delivery::NotDelivered(why)) | Err(Error::Insert(why)) => Some(why),
                    Err(e) => Some(e.to_string()),
                }
            };
            let Some(why) = refused else {
                if cfg.learn_words {
                    app.watch_corrections(target, text);
                }
                return After::Nothing;
            };
            entry.error = Some(format!("Não colado. {}", capitalized(&why)));
            if let Err(e) = save(app, entry) {
                eprintln!("prosa: {e}");
            }
            After::Card(Card {
                title: format!("O texto não foi colado. {}.", capitalized(&why)),
                source: String::new(),
                body: text,
            })
        }
        Outcome::Show(body) => After::Card(Card {
            title: entry.raw.trim().chars().take(300).collect(),
            source: selection.unwrap_or_default(),
            body,
        }),
        Outcome::Visit(url) => match app.platform.open_url(&url) {
            Ok(()) => After::Nothing,
            Err(_) => After::Card(Card {
                title: "Não consegui abrir o navegador".into(),
                source: String::new(),
                body: format!("[{url}]({url})"),
            }),
        },
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.trim_end_matches('.').chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

struct Request<'a> {
    /// `None` reaproveita a transcrição que já está no item.
    wav: Option<&'a [u8]>,
    target: &'a Target,
    selection: Option<&'a str>,
    language: Option<&'a str>,
    cancel: &'a AtomicBool,
    /// Gravação em andamento, para avisar a faixa quando a resposta parece estar pesquisando.
    job: Option<u64>,
}

/// Preenche `raw` e `text` do item e diz o que fazer com o texto.
fn compose(app: &Arc<App>, cfg: &Config, entry: &mut Entry, r: &Request) -> Result<Outcome> {
    let words: Vec<String> = app
        .store
        .words(WordFilter::All, "")
        .unwrap_or_default()
        .into_iter()
        .map(|w| w.word)
        .collect();
    if let Some(wav) = r.wav {
        let request = stt::Request {
            wav,
            hints: &words,
            languages: &cfg.stt.languages,
        };
        let optional = matches!(cfg.stt.kind, SttKind::Custom | SttKind::Local);
        let key = app.key(cfg.stt.kind, optional)?;
        entry.raw = stt::transcribe(&cfg.stt, key.as_deref(), &request, r.cancel)?;
        if r.job.is_some() {
            save(app, entry)?;
        }
    }
    let style = match cfg.learn_style {
        true => app
            .store
            .style(text::category(r.target))
            .unwrap_or_default(),
        false => String::new(),
    };
    let ctx = Context {
        target: r.target,
        words: &words,
        style: &style,
        cfg,
    };
    let outcome = match entry.mode {
        Mode::Dictate => Outcome::Write(match text::dictate_prompt(&entry.raw, &ctx) {
            Some(prompt) => text::tidy(&think(app, cfg, &prompt, r)?.text, cfg),
            None => entry.raw.trim().to_owned(),
        }),
        Mode::Translate => {
            let first = cfg.translate_targets.first().map(String::as_str);
            let lang = r.language.or(first).unwrap_or("en");
            entry.language = lang.into();
            let prompt = text::translate_prompt(&entry.raw, lang, &ctx);
            Outcome::Write(text::tidy(&think(app, cfg, &prompt, r)?.text, cfg))
        }
        Mode::Ask => {
            let prompt = text::ask_prompt(&entry.raw, r.selection, &ctx);
            let reply = think(app, cfg, &prompt, r)?;
            match text::parse_ask(&reply.text, r.selection, &ctx) {
                AskOutcome::Replace(t) | AskOutcome::Insert(t) => Outcome::Write(t),
                AskOutcome::Answer(t) => Outcome::Show(with_sources(t, &reply.sources)),
                AskOutcome::Open(url) => Outcome::Visit(url),
            }
        }
    };
    let (Outcome::Write(text) | Outcome::Show(text) | Outcome::Visit(text)) = &outcome;
    if text.trim().is_empty() {
        return Err(Error::Provider {
            provider: "A IA".into(),
            message: "a resposta veio vazia".into(),
        });
    }
    entry.text.clone_from(text);
    Ok(outcome)
}

fn with_sources(mut body: String, sources: &[llm::Source]) -> String {
    if !sources.is_empty() {
        body += "\n\n### Fontes\n";
        for s in sources {
            let title = s.title.replace(['[', ']', '\n'], " ");
            let title = Some(title.trim())
                .filter(|t| !t.is_empty())
                .unwrap_or(&s.url);
            body += &format!("- [{title}]({})\n", s.url);
        }
    }
    body
}

fn think(app: &Arc<App>, cfg: &Config, prompt: &Prompt, r: &Request) -> Result<llm::Reply> {
    let kind = cfg.llm.kind;
    let optional = kind.is_subscription() || matches!(kind, LlmKind::Ollama | LlmKind::Custom);
    let key = match kind.is_subscription() {
        true => None,
        false => app.key(kind, optional)?,
    };
    let searches = prompt.web_search
        && cfg.llm.web_search
        && !matches!(kind, LlmKind::Ollama | LlmKind::Custom);
    let (finished, waiting) = mpsc::channel::<()>();
    if let Some(job) = r.job.filter(|_| searches) {
        let app = Arc::clone(app);
        thread::spawn(move || {
            if waiting.recv_timeout(SEARCH_AFTER) == Err(mpsc::RecvTimeoutError::Timeout) {
                app.send(Msg::Searching(job));
            }
        });
    }
    let reply = llm::answer(&cfg.llm, key.as_deref(), prompt, r.cancel);
    drop(finished);
    reply
}

/// Refaz um item do histórico com o mesmo áudio e as preferências de agora. Não insere nada.
pub fn retry(app: &Arc<App>, id: i64) -> Result<Entry> {
    let gone = || Error::Storage("o item não existe mais".into());
    let old = app.store.get(id)?.ok_or_else(gone)?;
    let cfg = app.config();
    let wav = old
        .audio
        .as_ref()
        .and_then(|name| fs::read(app.store.audio_dir().join(name)).ok());
    if wav.is_none() && old.raw.is_empty() {
        return Err(Error::Storage("o áudio deste item não foi guardado".into()));
    }
    let target = Target {
        app: old.app.clone(),
        title: old.title.clone(),
        ..Default::default()
    };
    let selection = lock(&app.selections).get(&id).cloned();
    let mut entry = Entry {
        provider: app::kind_name(cfg.stt.kind),
        status: Status::Ok,
        error: None,
        ..old.clone()
    };
    let language = Some(old.language.as_str()).filter(|l| !l.is_empty());
    let result = compose(
        app,
        &cfg,
        &mut entry,
        &Request {
            wav: wav.as_deref(),
            target: &target,
            selection: selection.as_deref(),
            language,
            cancel: &AtomicBool::new(false),
            job: None,
        },
    );
    if let Err(e) = result {
        // Um item que já tinha dado certo continua como estava.
        if old.status == Status::Failed {
            entry.status = Status::Failed;
            entry.error = Some(capitalized(&e.to_string()));
            app.store.update(&entry)?;
        }
        return Err(e);
    }
    if !app.store.update(&entry)? {
        return Err(gone());
    }
    lock(&app.selections).remove(&id);
    app.store.get(id)?.ok_or_else(gone)
}

/// Revê o perfil do tipo de app a partir das transcrições recentes, em segundo plano.
fn learn_style(app: Arc<App>, cfg: Config, entry: Entry) {
    thread::spawn(move || {
        let of = |e: &Entry| {
            text::category(&Target {
                app: e.app.clone(),
                title: e.title.clone(),
                ..Default::default()
            })
        };
        let category = of(&entry);
        let recent = app.store.list(HistoryFilter::Dictate, "", 200, 0);
        let samples: Vec<String> = recent
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.status == Status::Ok && of(e) == category)
            .map(|e| e.raw.split_whitespace().collect::<Vec<_>>().join(" "))
            .map(|raw| raw.chars().take(600).collect())
            .take(20)
            .collect();
        if samples.len() < 5 {
            return;
        }
        let current = app.store.style(category).unwrap_or_default();
        let prompt = text::style_prompt(&samples, &current, &cfg);
        let key = app.key(cfg.llm.kind, true).ok().flatten();
        let reply = llm::complete(&cfg.llm, key.as_deref(), &prompt, &AtomicBool::new(false));
        // A pessoa pode ter desligado o aprendizado ou apagado o perfil enquanto isso.
        let unchanged = app.store.style(category).is_ok_and(|s| s == current);
        if let (Ok(reply), true, true) = (reply, app.config().learn_style, unchanged) {
            let profile: String = text::tidy(&reply, &cfg).chars().take(800).collect();
            let _ = app.store.style_set(category, &profile);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_become_links() {
        let source = |title: &str| llm::Source {
            title: title.into(),
            url: "https://exemplo.com".into(),
        };
        let body = with_sources("Sim.".into(), &[source("Notas [v2]"), source("")]);
        assert!(body.starts_with("Sim.\n\n### Fontes\n- [Notas  v2](https://exemplo.com)"));
        assert!(body.contains("- [https://exemplo.com](https://exemplo.com)"));
        assert_eq!(with_sources("Sim.".into(), &[]), "Sim.");
    }

    #[test]
    fn reasons_read_as_sentences() {
        assert_eq!(capitalized("o app perdeu o foco"), "O app perdeu o foco");
        assert_eq!(
            capitalized("A tela está bloqueada."),
            "A tela está bloqueada"
        );
        assert_eq!(capitalized(""), "");
    }
}
