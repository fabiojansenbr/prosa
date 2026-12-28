//! O motor arbitra o início com os atalhos. A captura nunca espera pela interface ou pela IA.
mod answer;
mod chat;
mod input;
pub mod library;
#[cfg(target_os = "macos")]
mod macos;
use prosa_core::assistant::{Index, Preview, Selection};
use std::sync::Mutex;
use tauri_plugin_dialog::DialogExt;
pub mod models;
mod notes;
mod question;
mod speaker;
use models::{Labels, Models, Routing};
mod transcribe;
mod translate;
use crate::{
    app::{lock, App},
    engine::Msg,
    panels,
};
use prosa_core::audio;
use prosa_core::{
    config::{LlmConfig, LlmKind, SttKind},
    local,
};
use prosa_i18n::t;
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::State;

type Shared<'a> = State<'a, Arc<App>>;
pub static OPEN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    Starting,
    Listening,
    Pausing,
    Paused,
    Stopping,
    Refining,
    Review,
}

#[derive(Default, Clone, Serialize)]
pub struct Status {
    phase: Phase,
    elapsed: u64,
    level: f32,
    error: String,
    output: String,
    gap: bool,
    meeting: bool,
    mic: bool,
    automatic: bool,
    discreet: bool,
    caption: String,
    target: String,
    translation: Option<translate::Translation>,
    translating: bool,
    translation_error: String,
    has_card: bool,
    partial: String,
    revision: u64,
    project: String,
    files: usize,
    models: Labels,
    record: library::Meta,
    save_error: bool,
    can_suggest: bool,
    refined_ms: u64,
}

#[derive(Default)]
pub struct Session {
    view: Status,
    content: notes::Content,
    models: Models,
    voices: speaker::Voices,
    speech: transcribe::Speech,
    writer: Option<library::Writer>,
    translator: translate::Worker,
    selection: Option<Selection>,
    index: Option<Arc<Mutex<Index>>>,
    answer_cancel: Arc<AtomicBool>,
    last_question: Option<(u64, String)>,
    mic_id: String,
    pulse: Option<Instant>,
    cancel: Arc<AtomicBool>,
}
impl Session {
    pub fn has_session(&self) -> bool {
        self.view.phase != Phase::Idle
    }

    pub fn busy(&self) -> bool {
        matches!(
            self.view.phase,
            Phase::Starting | Phase::Listening | Phase::Pausing | Phase::Stopping | Phase::Refining
        )
    }
    fn pause(&mut self) {
        self.reset_translation();
        self.view.partial.clear();
        self.answer_cancel.store(true, Ordering::Release);
        self.content.card.pending = false;
        self.view.phase = Phase::Pausing;
        self.cancel.store(true, Ordering::Release);
    }
    pub fn cancel(&mut self) {
        let _ = self.flush_record();
        self.reset_translation();
        self.answer_cancel.store(true, Ordering::Release);
        self.cancel.store(true, Ordering::Release);
        let revision = self.view.revision;
        *self = Self::default();
        self.view.revision = revision + 1;
    }
    fn current(&self, token: &Arc<AtomicBool>) -> bool {
        Arc::ptr_eq(token, &self.cancel)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Start {
        intelligence: Box<Routing>,
        #[serde(default)]
        archive: library::Options,
        #[serde(default)]
        speech: transcribe::Speech,
        #[serde(default)]
        target: String,
        output: String,
        meeting: bool,
        mic: bool,
        automatic: bool,
        discreet: bool,
    },
    Translate {
        target: String,
    },
    Mic {
        enabled: bool,
    },
    Automatic {
        enabled: bool,
    },
    Discreet {
        enabled: bool,
    },
    Mark {
        text: String,
    },
    Summarize,
    Refine {
        speech: transcribe::Speech,
    },
    CancelRefine,
    Correct {
        line: usize,
        text: String,
    },
    Speaker {
        line: usize,
        voice: usize,
    },
    Name {
        voice: usize,
        name: String,
    },
    Ask {
        question: String,
        #[serde(default)]
        sessions: Vec<i64>,
    },
    Suggest {
        question: String,
    },
    Pause,
    Resume,
    Stop,
    Close,
    Discard,
    Drag {
        origin: [f64; 2],
    },
    Open,
}

pub fn shortcut(app: &Arc<App>, free: bool) {
    let phase = lock(&app.assistant).view.phase;
    let action = match phase {
        Phase::Listening => Action::Pause,
        Phase::Paused => Action::Resume,
        _ => return show(app),
    };
    if control(app, action, free).is_err() {
        show(app)
    }
}

pub fn show(app: &App) {
    OPEN.store(true, Ordering::Release);
    panels::show_main(&app.handle);
    app.emit("settings", ());
}

#[tauri::command]
pub fn take_assistant() -> bool {
    OPEN.swap(false, Ordering::AcqRel)
}

#[tauri::command(async)]
pub fn assistant_outputs(app: Shared) -> Vec<input::Output> {
    // O ditado pode estar fixado na CPU. Descubra as opções próprias da escuta.
    let mut cfg = app.config().stt;
    if cfg.kind == SttKind::Local {
        cfg.local_device.clear();
        local::request_devices(&cfg);
    }
    input::outputs()
}

#[tauri::command]
pub fn assistant_status(app: Shared, window: tauri::WebviewWindow) -> Status {
    let visible = window.label() == "escuta" && window.is_visible().unwrap_or(false);
    let mut state = lock(&app.assistant);
    if visible {
        state.pulse = Some(Instant::now());
    }
    state.status(window.label() == "escuta")
}

impl Session {
    fn status(&self, overlay: bool) -> Status {
        let mut status = self.view.clone();
        status.save_error = self.writer.as_ref().is_some_and(library::Writer::failed);
        if overlay {
            status.record = library::Meta::default();
        }
        status.has_card = !self.content.card.answer.is_empty();
        // Um diagnóstico do provedor pode citar texto da reunião.
        if overlay && !status.translation_error.is_empty() {
            status.translation_error = t!("Tradução indisponível").into();
        }
        if overlay && (status.discreet || status.phase != Phase::Listening) {
            status.partial.clear();
        } else if status.phase == Phase::Listening {
            if let Some(line) = self.content.lines.last().filter(|l| l.kind != "pause") {
                status.caption = line.text.clone();
            }
            status.translation = self.last_translation();
        }
        status
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Project {
    Select,
    Build,
    Clear,
}

#[tauri::command(async)]
pub fn assistant_project(app: Shared, action: Project) -> Result<Option<Preview>, String> {
    let invalid = t!("Não foi possível preparar esta pasta.");
    let mut s = lock(&app.assistant);
    if s.view.phase != Phase::Idle {
        return Err(invalid.into());
    }
    let token = s.cancel.clone();
    match action {
        Project::Clear => {
            s.cancel();
            Ok(None)
        }
        Project::Select => {
            drop(s);
            let Some(dir) = app.handle.dialog().file().blocking_pick_folder() else {
                return Ok(None);
            };
            let selection =
                Selection::scan(&dir.into_path().map_err(|_| invalid)?).ok_or(invalid)?;
            let mut s = lock(&app.assistant);
            if !s.current(&token) || s.view.phase != Phase::Idle {
                return Err(invalid.into());
            }
            let preview = selection.preview.clone();
            s.cancel();
            s.selection = Some(selection);
            Ok(Some(preview))
        }
        Project::Build => {
            let selected = s.selection.take().ok_or(invalid)?;
            let name = selected.preview.name.clone();
            drop(s);
            let index = selected.build().map_err(|_| invalid)?;
            let mut s = lock(&app.assistant);
            if !s.current(&token) || s.view.phase != Phase::Idle || index.files == 0 {
                return Err(invalid.into());
            }
            s.view.project = name;
            s.view.files = index.files;
            s.index = Some(Arc::new(Mutex::new(index)));
            Ok(None)
        }
    }
}

#[tauri::command]
pub fn assistant_content(app: Shared) -> notes::Content {
    lock(&app.assistant).content.clone()
}

#[tauri::command(async)]
pub fn assistant_control(
    app: Shared,
    window: tauri::WebviewWindow,
    action: Action,
) -> Result<(), String> {
    if let Action::Drag { origin } = action {
        if window.label() != "escuta" {
            return Err(t!("Assistente indisponível.").into());
        }
        return panels::drag_assistant(window, origin).map_err(|e| e.to_string());
    }
    if window.label() != "main"
        && !matches!(
            action,
            Action::Open
                | Action::Pause
                | Action::Stop
                | Action::Resume
                | Action::Mic { enabled: false }
                | Action::Discreet { .. }
        )
    {
        return Err(t!("Assistente indisponível.").into());
    }
    if matches!(action, Action::Open) {
        show(&app);
        return Ok(());
    }
    if let Action::Ask { question, sessions } = action {
        return chat::ask(app.inner(), question, sessions);
    }
    if let Action::Suggest { question } = action {
        return answer::suggest(app.inner(), question);
    }
    let (tx, rx) = mpsc::channel();
    app.send(Msg::Assistant(action, tx));
    rx.recv().map_err(|_| t!("Assistente indisponível."))?
}

pub fn control(app: &Arc<App>, action: Action, free: bool) -> Result<(), String> {
    let mut state = lock(&app.assistant);
    let phase = state.view.phase;
    let mut new_record = None;
    match action {
        Action::Start { .. } | Action::Resume | Action::Refine { .. } if !free => {
            return Err(t!("Encerre o ditado ou o teste do microfone primeiro.").into())
        }
        Action::CancelRefine if phase == Phase::Refining => {
            state.cancel.store(true, Ordering::Release);
            return Ok(());
        }
        Action::Refine { speech } if phase == Phase::Review => {
            return transcribe::refine(app, &mut state, speech);
        }
        Action::Correct { line, text }
            if phase == Phase::Review
                && !state.view.translating
                && !state.content.writing
                && !state.content.card.pending =>
        {
            state.content.correct(line, text)?;
            state.changed();
            return Ok(());
        }
        Action::Mark { text } if !matches!(phase, Phase::Idle | Phase::Refining) => {
            let at = state.view.elapsed;
            let text = text.trim().chars().take(2000).collect();
            state.content.notes.push(notes::Line {
                at,
                text,
                kind: "mark".into(),
            });
            state.changed();
            return Ok(());
        }
        Action::Speaker { line, voice }
            if phase == Phase::Review
                && voice <= 8
                && state
                    .content
                    .lines
                    .get(line)
                    .is_some_and(|l| l.kind == "system") =>
        {
            if voice == 0 {
                state.content.speakers.remove(&line);
            } else {
                state.content.speakers.insert(line, voice);
            }
            state.changed();
            return Ok(());
        }
        Action::Name { voice, name } if phase == Phase::Review && (1..=8).contains(&voice) => {
            state
                .content
                .names
                .insert(voice, name.trim().chars().take(60).collect());
            state.changed();
            return Ok(());
        }
        Action::Summarize if phase == Phase::Review => {
            drop(state);
            notes::update(app);
            return Ok(());
        }
        Action::Mic { enabled }
            if state.view.meeting
                && (phase == Phase::Paused || (!enabled && phase == Phase::Listening)) =>
        {
            state.view.mic = enabled;
            return Ok(());
        }
        Action::Automatic { enabled } if state.view.meeting => {
            state.view.automatic = enabled && (state.view.can_suggest || state.index.is_some());
            return Ok(());
        }
        Action::Translate { target } if phase == Phase::Review => {
            state.translate_review(app, target)?;
            return Ok(());
        }
        Action::Translate { target } if matches!(phase, Phase::Paused | Phase::Listening) => {
            return state.set_translation(target);
        }
        Action::Discreet { enabled } => {
            state.view.discreet = enabled;
            return Ok(());
        }
        Action::Start {
            intelligence,
            archive,
            speech,
            target,
            output,
            meeting,
            mic,
            automatic,
            discreet,
        } if phase == Phase::Idle => {
            let cfg = app.config();
            let models = intelligence.resolve(&cfg.llm, state.index.is_some())?;
            let can_suggest = models.suggestions.is_some();
            state.models = models;
            state.set_translation(target)?;
            state.speech = speech;
            new_record = Some((archive, meeting));
            state.selection = None;
            state.view.meeting = meeting;
            state.view.mic = meeting && mic;
            state.mic_id = cfg.microphone;
            state.view.discreet = discreet;
            state.view.models = state.models.labels();
            state.view.can_suggest = can_suggest;
            state.view.automatic =
                meeting && automatic && (state.view.can_suggest || state.index.is_some());
            state.view.output = output;
        }
        Action::Resume if phase == Phase::Paused => state.reset_translation(),
        Action::Pause if matches!(phase, Phase::Starting | Phase::Listening) => {
            state.pause();
            return Ok(());
        }
        Action::Stop if matches!(phase, Phase::Starting | Phase::Listening | Phase::Paused) => {
            if phase != Phase::Paused {
                state.view.phase = Phase::Stopping;
                return Ok(());
            }
            state.cancel = Arc::default();
            state.view.phase = Phase::Review;
            state.view.record.interrupted = false;
            state.changed();
            drop(state);
            panels::hide_assistant(&app.handle);
            notes::update(app);
            show(app);
            return Ok(());
        }
        Action::Close | Action::Discard if phase == Phase::Review => {
            let id = state.view.record.id;
            if matches!(action, Action::Close) {
                state.flush_record()?;
            } else if id != 0 {
                library::delete(id)?;
            }
            state.cancel();
            drop(state);
            panels::hide_assistant(&app.handle);
            return Ok(());
        }
        _ => return Err(t!("Assistente indisponível.").into()),
    }
    let (mut cfg, reservation) = app.speech_config();
    state.speech.apply(&mut cfg.stt)?;
    if cfg.stt.kind != SttKind::Local
        || (cfg.stt.local_model_path.trim().is_empty() && local::chosen(&cfg.stt).is_none())
    {
        return Err(t!("Escolha e instale um modelo local do Whisper em Modelos.").into());
    }
    if let Some((archive, meeting)) = new_record {
        state.content.recognition = transcribe::description(&cfg.stt);
        state.prepare_record(archive, meeting)?;
    }
    state.cancel = Arc::default();
    state.view.phase = Phase::Starting;
    state.view.error.clear();
    state.pulse = None;
    let token = state.cancel.clone();
    let output = state.view.output.clone();
    let app = app.clone();
    thread::spawn(move || {
        let result = listen(&app, &token, &output, cfg.stt);
        drop(reservation);
        app.open_local();
        let mut state = lock(&app.assistant);
        if !state.current(&token) {
            return;
        }
        state.view.level = 0.;
        state.view.partial.clear();
        if state.view.phase == Phase::Pausing {
            state.content.writing = false;
            let at = state.view.elapsed;
            state.content.lines.push(notes::Line {
                at,
                text: t!("Pausa na escuta").into(),
                kind: "pause".into(),
            });
        }
        let review = state.view.phase == Phase::Stopping || result.is_err();
        state.view.phase = if review { Phase::Review } else { Phase::Paused };
        if review {
            state.view.record.interrupted = result.is_err();
        }
        if let Err(error) = result {
            state.view.error = error
        }
        state.changed();
        drop(state);
        if review {
            panels::hide_assistant(&app.handle);
            notes::update(&app);
            show(&app);
        }
    });
    Ok(())
}

fn listen(
    app: &Arc<App>,
    token: &Arc<AtomicBool>,
    output: &str,
    cfg: prosa_core::config::SttConfig,
) -> Result<(), String> {
    let missing = t!("Escuta interrompida. O indicador não está visível.");
    panels::show_assistant(&app.handle).map_err(|_| missing)?;
    let wait = Instant::now();
    loop {
        let state = lock(&app.assistant);
        if !state.current(token) || state.view.phase != Phase::Starting {
            return Ok(());
        }
        if state.pulse.is_some() {
            break;
        }
        if wait.elapsed() > Duration::from_secs(8) {
            return Err(missing.into());
        }
        drop(state);
        thread::sleep(Duration::from_millis(50));
    }
    let (tx, rx) = mpsc::sync_channel(128);
    let sink = input::Sink {
        tx,
        mic: false,
        broken: Arc::default(),
        locked: Arc::default(),
        gap: Arc::default(),
    };
    #[cfg(any(windows, target_os = "linux"))]
    if output != "test" {
        let locked = Arc::downgrade(&sink.locked);
        thread::spawn(move || {
            while let Some(flag) = locked.upgrade() {
                if prosa_platform::assistant::locked() {
                    flag.store(true, Ordering::Release);
                    break;
                }
                drop(flag);
                thread::sleep(Duration::from_millis(750))
            }
        });
    }
    let mut source = input::open(output, sink.clone())?;
    #[cfg(target_os = "macos")]
    if let input::Source::System(ref system) = source {
        let opened = Instant::now();
        while !system.started() {
            let s = lock(&app.assistant);
            if !s.current(token) || s.view.phase != Phase::Starting {
                return Ok(());
            }
            if s.pulse
                .is_none_or(|stamp| stamp.elapsed() > Duration::from_secs(3))
            {
                return Err(missing.into());
            }
            if sink.broken.load(Ordering::Acquire) || opened.elapsed() > Duration::from_secs(60) {
                return Err(t!("Autorize a captura do áudio do sistema nos Ajustes do macOS e tente novamente.").into());
            }
            drop(s);
            thread::sleep(Duration::from_millis(50));
        }
    }
    let mic_id = {
        let s = lock(&app.assistant);
        if !s.current(token) || s.view.phase != Phase::Starting {
            return Ok(());
        }
        s.view.mic.then(|| s.mic_id.clone())
    };
    let mut mic = mic_id
        .map(|id| {
            input::microphone(
                &id,
                input::Sink {
                    mic: true,
                    ..sink.clone()
                },
            )
        })
        .transpose()?;
    // A gravação opcional não pode perder blocos quando o Whisper fica atrasado.
    let mut tape = lock(&app.assistant)
        .view
        .record
        .audio
        .then(library::Tape::default);
    let (send, work) = mpsc::sync_channel(256);
    let worker = {
        let app = app.clone();
        let token = token.clone();
        thread::spawn(move || transcribe::work(&app, &cfg, &token, work))
    };
    let start = Instant::now();
    let offset = lock(&app.assistant).view.elapsed;
    let mut fault = None;
    let mut previous = std::time::SystemTime::now();
    loop {
        let now = Instant::now();
        if sink.locked.load(Ordering::Acquire)
            || previous.elapsed().is_ok_and(|d| d > Duration::from_secs(3))
        {
            let mut s = lock(&app.assistant);
            if s.current(token) && matches!(s.view.phase, Phase::Listening | Phase::Starting) {
                s.pause();
            }
            break;
        }
        previous = std::time::SystemTime::now();
        source.tick(&sink);
        let mut level = 0.0f32;
        for (is_mic, pcm) in rx.try_iter() {
            if is_mic && mic.is_none() {
                continue;
            }
            level = level.max(audio::rms(&pcm));
            let at = offset + start.elapsed().as_millis() as u64;
            if let Some(tape) = &mut tape {
                tape.push(app, is_mic, at, &pcm);
            }
            if send
                .try_send(transcribe::Block {
                    mic: is_mic,
                    at,
                    pcm,
                })
                .is_err()
            {
                sink.gap.store(true, Ordering::Release);
            }
        }
        if worker.is_finished() {
            break;
        }
        let mut state = lock(&app.assistant);
        if !state.current(token) || !matches!(state.view.phase, Phase::Starting | Phase::Listening)
        {
            break;
        }
        if state
            .pulse
            .is_none_or(|p| p.elapsed() > Duration::from_secs(3))
        {
            fault = Some(missing);
            break;
        }
        if sink.broken.load(Ordering::Acquire) {
            fault = Some(t!(
                "Saída de áudio indisponível. Confira o dispositivo e as permissões."
            ));
            break;
        }
        let starting = state.view.phase == Phase::Starting;
        state.view.phase = Phase::Listening;
        if starting {
            translate::warm(app, &mut state)
        }
        state.view.elapsed = offset + start.elapsed().as_millis() as u64;
        state.view.level = level.max(state.view.level * 0.78);
        state.view.gap |= sink.gap.load(Ordering::Acquire);
        let muted = !state.view.mic;
        drop(state);
        if muted {
            mic.take();
        }
        thread::sleep(Duration::from_millis(50).saturating_sub(now.elapsed()));
    }
    drop(mic);
    drop(source);
    drop(send);
    if let Some(tape) = &mut tape {
        tape.write(app, false);
        tape.write(app, true);
    }
    worker
        .join()
        .map_err(|_| t!("Assistente indisponível."))??;
    match fault {
        Some(reason) => Err(reason.into()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captions_survive_suggestions_and_respect_privacy() {
        let mut s = Session::default();
        s.view.phase = Phase::Listening;
        s.content.lines.push(notes::Line {
            at: 1,
            text: "fala".into(),
            kind: "system".into(),
        });
        s.content.card.answer = "resposta".into();
        assert_eq!(s.status(true).caption, "fala");
        assert!(s.status(true).has_card);
        s.view.partial = "prévia".into();
        s.view.discreet = true;
        assert!(s.status(true).caption.is_empty());
        assert!(s.status(true).partial.is_empty());
        assert_eq!(s.status(false).partial, "prévia");
    }

    #[test]
    fn discard_invalidates_old_callbacks() {
        let mut s = Session::default();
        s.view.phase = Phase::Listening;
        let old = s.cancel.clone();
        assert!(s.busy());
        s.cancel();
        assert!(old.load(Ordering::Acquire));
        assert!(!s.current(&old));
        assert!(!s.busy());
    }

    #[test]
    fn pause_cancels_both_workers_and_protects_the_session_from_updates() {
        let mut state = Session::default();
        state.view.phase = Phase::Listening;
        state.content.card.pending = true;
        state.view.partial = "parcial".into();
        state.pause();
        assert!(state.has_session());
        assert!(state.view.partial.is_empty());
        assert!(state.cancel.load(Ordering::Acquire));
        assert!(state.answer_cancel.load(Ordering::Acquire));
        assert!(!state.content.card.pending);
        state.view.phase = Phase::Review;
        assert!(!state.busy() && state.has_session());
        state.cancel();
        assert!(!state.has_session());
    }

    #[test]
    fn saturated_input_never_blocks_capture() {
        let (tx, rx) = mpsc::sync_channel(1);
        let sink = input::Sink {
            tx,
            mic: false,
            broken: Arc::default(),
            locked: Arc::default(),
            gap: Arc::default(),
        };
        sink.push(vec![0.3]);
        sink.push(vec![0.4]);
        assert!(sink.gap.load(Ordering::Acquire));
        assert_eq!(rx.try_recv().unwrap().1, [0.3]);
    }
}
