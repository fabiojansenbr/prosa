//! O motor arbitra o início com os atalhos. A captura nunca espera pela interface ou pela IA.
mod answer;
mod chat;
mod echo;
mod input;
pub mod instant;
mod labels;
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
pub(crate) mod task_export;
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
    waiting: String,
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
    capture: Arc<input::Access>,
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
        self.capture.stop();
        self.reset_translation();
        self.view.partial.clear();
        self.answer_cancel.store(true, Ordering::Release);
        self.content.card.pending = false;
        // A captura já parou. O Whisper local ainda deve fechar a fala
        // aceita antes da pausa, inclusive o último lote do filtro de eco.
        self.view.phase = Phase::Pausing;
    }
    pub fn cancel(&mut self) {
        self.capture.stop();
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
pub fn assistant_outputs(app: Shared, applications: Option<bool>) -> Vec<input::Output> {
    // O ditado pode estar fixado na CPU. Descubra as opções próprias da escuta.
    // Vale também por aplicativo: a tela pode abrir direto nesse modo.
    let mut cfg = app.config().stt;
    if cfg.kind == SttKind::Local {
        cfg.local_device.clear();
        local::request_devices(&cfg);
    }
    if applications == Some(true) {
        return input::applications();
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
            // Regra da leitura, a mesma de `palco` na interface: no fim, até 3 falas ainda sem
            // tradução no idioma de destino; a atual é a fala logo antes delas.
            let lines = &self.content.lines;
            let saved = |i: usize| {
                let found = self.content.translations.get(&i);
                found.filter(|t| !status.target.is_empty() && t.lang == status.target)
            };
            let behind = lines
                .iter()
                .enumerate()
                .rev()
                .take_while(|(i, line)| {
                    !status.target.is_empty() && line.kind != "pause" && saved(*i).is_none()
                })
                .take(3)
                .count();
            let (spoken, late) = lines.split_at(lines.len() - behind);
            let current = spoken.last().filter(|line| line.kind != "pause");
            let translation = current.and_then(|_| saved(spoken.len() - 1)).cloned();
            let late: Vec<_> = late.iter().map(|line| line.text.as_str()).collect();
            let waiting = late.join(" ");
            let skip = waiting.chars().count().saturating_sub(400);
            status.caption = current.map(|line| line.text.clone()).unwrap_or_default();
            status.translation = translation;
            status.waiting = waiting.chars().skip(skip).collect();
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
        Action::Speaker { line, voice } => return state.set_voice(line, voice),
        Action::Name { voice, name } => return state.name_voice(voice, &name),
        Action::Summarize if phase == Phase::Review => {
            drop(state);
            notes::update(app);
            return Ok(());
        }
        Action::Mic { enabled }
            if state.view.meeting
                && (phase == Phase::Paused || (!enabled && phase == Phase::Listening)) =>
        {
            if !enabled {
                state.capture.mute();
            }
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
                state.capture.stop();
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
    // O Whisper continua exigido: as legendas instantâneas só trocam o texto ao vivo.
    let instant = state.speech.instant_language(local::dir())?;
    if let Some((archive, meeting)) = new_record {
        if let Some(lang) = instant {
            state.content.recognition = instant::description(lang);
            state.content.device = instant::DEVICE.into();
        } else {
            state.content.recognition = transcribe::description(&cfg.stt);
        }
        state.prepare_record(archive, meeting)?;
    }
    state.cancel = Arc::default();
    state.capture = Arc::default();
    if !state.view.mic {
        state.capture.mute();
    }
    state.view.phase = Phase::Starting;
    state.view.error.clear();
    state.pulse = None;
    let token = state.cancel.clone();
    let output = state.view.output.clone();
    let app = app.clone();
    thread::spawn(move || {
        let result = listen(&app, &token, &output, cfg.stt, instant);
        drop(reservation);
        app.open_local();
        let mut state = lock(&app.assistant);
        if !state.current(&token) {
            return;
        }
        state.view.level = 0.;
        state.view.partial.clear();
        if state.view.phase == Phase::Pausing {
            token.store(true, Ordering::Release);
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

// A permissão do microfone já foi revogada. Dar ao último bloco aceito a
// mesma janela de referência que o filtro usa enquanto o microfone está ativo.
// Devolve true se a fila estava cheia e o marcador ainda precisa de uma vaga.
fn finish_mic(
    muted_at: &mut Option<Instant>,
    now: Instant,
    send: &mpsc::SyncSender<transcribe::Block>,
) -> bool {
    if muted_at.is_some_and(|at| now.duration_since(at) >= Duration::from_millis(echo::WAIT_MS)) {
        if matches!(
            send.try_send(transcribe::Block::MicOff),
            Err(mpsc::TrySendError::Full(_))
        ) {
            return true;
        }
        *muted_at = None;
    }
    false
}

fn listen(
    app: &Arc<App>,
    token: &Arc<AtomicBool>,
    output: &str,
    cfg: prosa_core::config::SttConfig,
    instant: Option<&'static str>,
) -> Result<(), String> {
    let missing = t!("Escuta interrompida. O indicador não está visível.");
    panels::show_assistant(&app.handle).map_err(|_| missing)?;
    let wait = Instant::now();
    let access = loop {
        let state = lock(&app.assistant);
        if !state.current(token) || state.view.phase != Phase::Starting {
            return Ok(());
        }
        if state.pulse.is_some() {
            break state.capture.clone();
        }
        if wait.elapsed() > Duration::from_secs(8) {
            return Err(missing.into());
        }
        drop(state);
        thread::sleep(Duration::from_millis(50));
    };
    let (tx, rx) = mpsc::sync_channel(128);
    let sink = input::Sink::new(tx, access);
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
            let mut s = lock(&app.assistant);
            if !s.current(token) || s.view.phase != Phase::Starting {
                return Ok(());
            }
            if sink.locked.load(Ordering::Acquire) {
                s.pause();
                return Ok(());
            }
            if s.pulse
                .is_none_or(|stamp| stamp.elapsed() > Duration::from_secs(3))
            {
                return Err(missing.into());
            }
            if sink.broken.load(Ordering::Acquire) || opened.elapsed() > Duration::from_secs(60) {
                if output.starts_with("app:") {
                    return Err(macos::unavailable().into());
                }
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
        (s.view.mic && sink.active()).then(|| s.mic_id.clone())
    };
    let mut mic = mic_id
        .map(|id| input::microphone(&id, sink.microphone()))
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
        thread::spawn(move || transcribe::work(&app, &cfg, instant, &token, work))
    };
    let start = Instant::now();
    let offset = lock(&app.assistant).view.elapsed;
    let mut fault = None;
    let mut muted_at = None;
    let mut retry_mic_end = false;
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
            #[cfg(target_os = "macos")]
            if output.starts_with("app:") {
                fault = Some(macos::unavailable());
                break;
            }
            fault = Some(t!(
                "Saída de áudio indisponível. Confira o dispositivo e as permissões."
            ));
            break;
        }
        if sink.microphone_failed() {
            fault = Some(t!(
                "Microfone indisponível. Verifique as permissões e o dispositivo."
            ));
            break;
        }
        let starting = state.view.phase == Phase::Starting;
        state.view.phase = Phase::Listening;
        if starting {
            translate::warm(app, &mut state)
        }
        let muted = !state.view.mic;
        drop(state);
        if muted && mic.take().is_some() {
            if let Some(tape) = &mut tape {
                tape.write(app, true);
            }
            muted_at = Some(now);
        }
        // Depois da primeira tentativa, dar prioridade ao marcador para que
        // uma saída contínua não ocupe todas as vagas que forem liberadas.
        if retry_mic_end {
            finish_mic(&mut muted_at, now, &send);
        }
        source.tick(&sink);
        let mut level = 0.0f32;
        for (is_mic, pcm) in sink.pending(&rx) {
            if is_mic && mic.is_none() {
                continue;
            }
            level = level.max(audio::rms(&pcm));
            let at = offset + start.elapsed().as_millis() as u64;
            if let Some(tape) = &mut tape {
                tape.push(app, is_mic, at, &pcm);
            }
            if send
                .try_send(transcribe::Block::Audio {
                    mic: is_mic,
                    at,
                    pcm,
                })
                .is_err()
            {
                sink.gap.store(true, Ordering::Release);
            }
        }
        // A saída já enfileirada precede o marcador. Se a fila estiver cheia,
        // repetir na próxima rodada, mesmo que a saída tenha ficado em silêncio.
        retry_mic_end = finish_mic(&mut muted_at, now, &send);
        let mut state = lock(&app.assistant);
        if !state.current(token) || state.view.phase != Phase::Listening {
            break;
        }
        state.view.elapsed = offset + start.elapsed().as_millis() as u64;
        state.view.level = level.max(state.view.level * 0.78);
        state.view.gap |= sink.gap.load(Ordering::Acquire);
        drop(state);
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
    fn mic_end_waits_for_echo_and_retries_a_full_queue_once_space_is_available() {
        use transcribe::Block;
        let (send, receive) = mpsc::sync_channel(1);
        let now = Instant::now();
        let mut pending = Some(now);
        let deadline = now + Duration::from_millis(echo::WAIT_MS);
        assert!(!finish_mic(
            &mut pending,
            deadline - Duration::from_millis(1),
            &send
        ));
        assert!(receive.try_recv().is_err());
        send.try_send(Block::Audio {
            mic: false,
            at: 50,
            pcm: vec![0.; 800],
        })
        .unwrap();
        assert!(finish_mic(&mut pending, deadline, &send));
        assert_eq!(pending, Some(now));
        assert!(matches!(receive.try_recv(), Ok(Block::Audio { .. })));
        assert!(!finish_mic(&mut pending, deadline, &send));
        assert!(matches!(receive.try_recv(), Ok(Block::MicOff)));
        finish_mic(&mut pending, deadline, &send);
        assert!(receive.try_recv().is_err());
        assert_eq!(pending, None);
    }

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
    fn status_splits_the_current_line_from_the_ones_waiting_for_translation() {
        let line = |at, kind: &str, text: &str| notes::Line {
            at,
            kind: kind.into(),
            text: text.into(),
        };
        let read = |s: &Session, overlay| {
            let view = s.status(overlay);
            (view.caption, view.translation.is_some(), view.waiting)
        };
        let shown =
            |caption: &str, waiting: &str| (caption.to_string(), false, waiting.to_string());
        let mut s = Session::default();
        s.view.phase = Phase::Listening;
        s.view.target = "pt-BR".into();
        for (at, text) in ["a", "b", "c"].into_iter().enumerate() {
            s.content.lines.push(line(at as u64, "system", text));
        }
        // Nenhuma tradução: as três falas esperam e não há fala atual.
        for overlay in [false, true] {
            assert_eq!(read(&s, overlay), shown("", "a b c"));
        }
        // Só as 3 mais novas esperam. A atual é a anterior a elas, ainda no original.
        s.content.lines.push(line(3, "mic", "d"));
        s.content.lines.push(line(4, "system", "e"));
        for overlay in [false, true] {
            assert_eq!(read(&s, overlay), shown("b", "c d e"));
        }
        // A espera para na pausa, e a pausa nunca é a fala atual.
        s.content.lines.truncate(3);
        s.content.lines[1] = line(1, "pause", "Pausa");
        assert_eq!(read(&s, true), shown("", "c"));
        s.content.lines.push(line(3, "pause", "Pausa"));
        for overlay in [false, true] {
            assert_eq!(read(&s, overlay), shown("", ""));
        }
        // Sem idioma de destino nada espera: a atual é a última fala.
        s.content.lines.pop();
        s.view.target.clear();
        for overlay in [false, true] {
            assert_eq!(read(&s, overlay), shown("c", ""));
        }
        s.view.target = "pt-BR".into();
        s.view.discreet = true;
        assert_eq!(read(&s, true), shown("", ""));
        assert_eq!(read(&s, false), shown("", "c"));
        s.view.discreet = false;
        s.view.phase = Phase::Paused;
        for overlay in [false, true] {
            assert_eq!(read(&s, overlay), shown("", ""));
        }
    }

    #[test]
    fn waiting_keeps_only_the_last_400_characters() {
        let mut s = Session::default();
        s.view.phase = Phase::Listening;
        s.view.target = "pt-BR".into();
        // Letras acentuadas: o corte conta caracteres, não bytes.
        for (at, letter) in ["á", "é", "z"].into_iter().enumerate() {
            s.content.lines.push(notes::Line {
                at: at as u64,
                kind: "system".into(),
                text: letter.repeat(200),
            });
        }
        let waiting = s.status(true).waiting;
        assert_eq!(waiting.chars().count(), 400);
        assert_eq!(waiting, format!("{} {}", "é".repeat(199), "z".repeat(200)));
        s.content.lines.truncate(1);
        assert_eq!(s.status(true).waiting, "á".repeat(200));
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
    fn pause_stops_capture_and_answers_but_keeps_local_transcription_until_drain() {
        let mut state = Session::default();
        state.view.phase = Phase::Listening;
        state.content.card.pending = true;
        state.view.partial = "parcial".into();
        let (tx, _rx) = mpsc::sync_channel(1);
        let sink = input::Sink::new(tx, state.capture.clone());
        state.pause();
        assert!(state.has_session());
        assert!(state.view.partial.is_empty());
        assert!(!sink.active());
        assert!(!state.cancel.load(Ordering::Acquire));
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
        let sink = input::Sink::new(tx, Arc::default());
        sink.push(vec![0.3]);
        sink.push(vec![0.4]);
        assert!(sink.gap.load(Ordering::Acquire));
        assert_eq!(rx.try_recv().unwrap().1, [0.3]);
    }
}
