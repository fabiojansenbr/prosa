//! O motor arbitra o início com os atalhos. A captura nunca espera pela interface ou pela IA.
mod answer;
mod input;
use prosa_core::assistant::{Index, Preview, Selection};
use std::sync::Mutex;
use tauri_plugin_dialog::DialogExt;
mod notes;
mod transcribe;
use crate::{
    app::{lock, App},
    capture::Microphone,
    engine::Msg,
    panels,
};
use prosa_core::audio;
use prosa_core::{
    config::{LlmConfig, SttKind},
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
    suggestion: String,
    has_card: bool,
    partial: String,
    revision: u64,
    project: String,
    files: usize,
    ai: bool,
}

#[derive(Default)]
pub struct Session {
    view: Status,
    content: notes::Content,
    llm: Option<LlmConfig>,
    summarized: usize,
    selection: Option<Selection>,
    index: Option<Arc<Mutex<Index>>>,
    answer_cancel: Arc<AtomicBool>,
    last_question: Option<(u64, String)>,
    mic_id: String,
    pulse: Option<Instant>,
    cancel: Arc<AtomicBool>,
}
impl Session {
    pub fn busy(&self) -> bool {
        matches!(
            self.view.phase,
            Phase::Starting | Phase::Listening | Phase::Pausing | Phase::Stopping
        )
    }
    pub fn cancel(&mut self) {
        self.answer_cancel.store(true, Ordering::Release);
        self.cancel.store(true, Ordering::Release);
        *self = Self::default()
    }
    fn current(&self, token: &Arc<AtomicBool>) -> bool {
        Arc::ptr_eq(token, &self.cancel)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Start {
        output: String,
        meeting: bool,
        mic: bool,
        automatic: bool,
        discreet: bool,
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
    Suggest {
        question: String,
    },
    Pause,
    Resume,
    Stop,
    Discard,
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
pub fn assistant_outputs() -> Vec<Microphone> {
    input::outputs()
}

#[tauri::command]
pub fn assistant_status(app: Shared, window: tauri::WebviewWindow) -> Status {
    let mut state = lock(&app.assistant);
    if window.label() == "escuta" && window.is_visible().unwrap_or(false) {
        state.pulse = Some(Instant::now());
    }
    let mut status = state.view.clone();
    status.has_card = !state.content.card.answer.is_empty();
    if !status.discreet && status.phase == Phase::Listening {
        status.suggestion = state.content.card.answer.clone();
    }
    status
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
pub fn assistant_control(app: Shared, action: Action) -> Result<(), String> {
    if matches!(action, Action::Open) {
        show(&app);
        return Ok(());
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
    match action {
        Action::Start { .. } | Action::Resume if !free => {
            return Err(t!("Encerre o ditado ou o teste do microfone primeiro.").into())
        }
        Action::Mark { text } if phase != Phase::Idle => {
            let at = state.view.elapsed;
            let text = text.trim().chars().take(2000).collect();
            state.content.notes.push(notes::Line {
                at,
                text,
                kind: "mark",
            });
            state.view.revision += 1;
            return Ok(());
        }
        Action::Summarize if phase == Phase::Review => {
            drop(state);
            notes::update(app, true);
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
            state.view.automatic = enabled;
            return Ok(());
        }
        Action::Discreet { enabled } => {
            state.view.discreet = enabled;
            return Ok(());
        }
        Action::Start {
            output,
            meeting,
            mic,
            automatic,
            discreet,
        } if phase == Phase::Idle => {
            let cfg = app.config();
            state.selection = None;
            state.view.meeting = meeting;
            state.view.mic = meeting && mic;
            state.mic_id = cfg.microphone;
            state.view.automatic = meeting && automatic;
            state.view.discreet = discreet;
            state.llm = notes::allowed(&cfg.llm).then_some(cfg.llm);
            state.view.ai = state.llm.is_some();
            state.view.output = output;
        }
        Action::Resume if phase == Phase::Paused => {}
        Action::Pause if matches!(phase, Phase::Starting | Phase::Listening) => {
            state.answer_cancel.store(true, Ordering::Release);
            state.content.card.pending = false;
            state.view.phase = Phase::Pausing;
            state.cancel.store(true, Ordering::Release);
            return Ok(());
        }
        Action::Stop if matches!(phase, Phase::Starting | Phase::Listening | Phase::Paused) => {
            if phase != Phase::Paused {
                state.view.phase = Phase::Stopping;
                return Ok(());
            }
            state.cancel = Arc::default();
            state.view.phase = Phase::Review;
            drop(state);
            panels::hide_assistant(&app.handle);
            notes::update(app, true);
            show(app);
            return Ok(());
        }
        Action::Discard => {
            state.cancel();
            drop(state);
            panels::hide_assistant(&app.handle);
            return Ok(());
        }
        _ => return Err(t!("Assistente indisponível.").into()),
    }
    let (cfg, reservation) = app.speech_config();
    if cfg.stt.kind != SttKind::Local
        || (cfg.stt.local_model_path.trim().is_empty() && local::chosen(&cfg.stt).is_none())
    {
        return Err(t!("Escolha e instale um modelo local do Whisper em Modelos.").into());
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
                kind: "pause",
            });
            state.view.revision += 1;
        }
        let review = state.view.phase == Phase::Stopping || result.is_err();
        state.view.phase = if review { Phase::Review } else { Phase::Paused };
        if let Err(error) = result {
            state.view.error = error
        }
        drop(state);
        if review {
            panels::hide_assistant(&app.handle);
            notes::update(&app, true);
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
        gap: Arc::default(),
    };
    let mut source = input::open(output, sink.clone())?;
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
    let (send, work) = mpsc::sync_channel(256);
    let worker = {
        let app = app.clone();
        let token = token.clone();
        thread::spawn(move || transcribe::work(&app, &cfg, &token, work))
    };
    let start = Instant::now();
    let offset = lock(&app.assistant).view.elapsed;
    let mut fault = None;
    loop {
        let now = Instant::now();
        source.tick(&sink);
        let mut level = 0.0f32;
        for (is_mic, pcm) in rx.try_iter() {
            if is_mic && mic.is_none() {
                continue;
            }
            level = level.max(audio::rms(&pcm));
            if send
                .try_send(transcribe::Block {
                    mic: is_mic,
                    at: offset + start.elapsed().as_millis() as u64,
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
        state.view.phase = Phase::Listening;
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
    fn saturated_input_never_blocks_capture() {
        let (tx, rx) = mpsc::sync_channel(1);
        let sink = input::Sink {
            tx,
            mic: false,
            broken: Arc::default(),
            gap: Arc::default(),
        };
        sink.push(vec![0.3]);
        sink.push(vec![0.4]);
        assert!(sink.gap.load(Ordering::Acquire));
        assert_eq!(rx.try_recv().unwrap().1, [0.3]);
    }
}
