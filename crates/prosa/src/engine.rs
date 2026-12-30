//! A thread que decide: recebe atalhos, CLI e cliques numa fila só e comanda a gravação.
use crate::{
    app::{App, Notice, Phase},
    capture::Capture,
    panels,
    pipeline::{self, After, Recording, Sensed},
    sounds::{self, Sound},
};
use prosa_core::{
    session::{Action, Event, Mode, Session, State},
    Error, Result,
};
use prosa_i18n::t;
use std::{
    panic::{self, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Ritmo do medidor de volume e da conferência do limite de tempo.
const BEAT: Duration = Duration::from_millis(50);

pub enum Msg {
    Assistant(
        crate::assistant::Action,
        Sender<std::result::Result<(), String>>,
    ),
    Event(Event, Instant, Option<String>),
    /// Idioma escolhido na faixa, só para a gravação atual.
    Language(String),
    /// O provedor começou ou terminou uma busca na web.
    Searching(u64, bool),
    Partial(Arc<AtomicBool>, String),
    /// Para onde vai o texto desta gravação, agora que o app em foco é conhecido.
    TextPlace(u64, String),
    Done(u64, After),
    Notice(Notice),
    MicTest(bool, Sender<Result<()>>),
    Quit(Sender<()>),
}

struct Job {
    id: u64,
    cancel: Arc<AtomicBool>,
}

pub struct Engine {
    app: Arc<App>,
    inbox: Receiver<Msg>,
    session: Session,
    origin: Instant,
    recording: Option<Recording>,
    mic_test: Option<Capture>,
    job: Option<Job>,
    last_job: u64,
    workers: Vec<JoinHandle<()>>,
    /// Avisos que chegaram durante uma gravação.
    waiting: Vec<Notice>,
    beats: u32,
    wait_for_countdown: bool,
}

impl Engine {
    pub fn spawn(app: Arc<App>, inbox: Receiver<Msg>) -> std::io::Result<()> {
        let mut engine = Self {
            app,
            inbox,
            session: Session::new(0, 0),
            origin: Instant::now(),
            recording: None,
            mic_test: None,
            job: None,
            last_job: 0,
            workers: vec![],
            waiting: vec![],
            beats: 0,
            wait_for_countdown: false,
        };
        thread::Builder::new()
            .name("prosa-motor".into())
            .spawn(move || engine.run())
            .map(drop)
    }

    fn run(&mut self) {
        // Antes de qualquer gravação, que mexeria nos mesmos volumes. O que demora segue sozinho.
        self.app.platform.recover_audio();
        let mut beat = Instant::now();
        loop {
            let active = self.recording.is_some() || self.mic_test.is_some();
            let msg = if active {
                match self
                    .inbox
                    .recv_timeout(beat.saturating_duration_since(Instant::now()))
                {
                    Ok(msg) => Some(msg),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            } else {
                match self.inbox.recv() {
                    Ok(msg) => Some(msg),
                    Err(_) => return,
                }
            };
            match msg {
                Some(Msg::Quit(done)) => {
                    self.quit();
                    let _ = done.send(());
                    return;
                }
                Some(msg) => self.receive(msg),
                None => {}
            }
            if active && Instant::now() >= beat {
                beat = Instant::now() + BEAT;
                self.beat();
            }
        }
    }

    fn receive(&mut self, msg: Msg) {
        match msg {
            Msg::Assistant(action, reply) => {
                let free = self.session.state == State::Idle && self.mic_test.is_none();
                let _ = reply.send(crate::assistant::control(&self.app, action, free));
            }
            Msg::Event(Event::Assistant, ..) => {
                let free = self.session.state == State::Idle && self.mic_test.is_none();
                crate::assistant::shortcut(&self.app, free);
            }
            Msg::Event(..) if crate::app::lock(&self.app.assistant).busy() => {}
            Msg::MicTest(true, reply) if crate::app::lock(&self.app.assistant).busy() => {
                let _ = reply.send(Err(Error::Microphone(
                    t!("Pause o assistente primeiro.").into(),
                )));
            }
            Msg::Event(event, at, language) => self.event(event, at, language),
            Msg::Language(lang) => {
                if let Some(recording) = &mut self.recording {
                    if recording.mode == Mode::Translate
                        && recording.cfg.translate_targets.contains(&lang)
                    {
                        recording.language = Some(lang.clone());
                        self.app.set_language(lang);
                    }
                }
            }
            Msg::Partial(id, text) => {
                if self
                    .recording
                    .as_ref()
                    .is_some_and(|r| Arc::ptr_eq(&r.cancel, &id))
                {
                    self.app.emit("partial", serde_json::json!({"text": text}));
                }
            }
            Msg::Searching(id, on) => {
                if self.is_current(id) {
                    self.app.set_phase(match on {
                        true => Phase::Searching,
                        false => Phase::Processing,
                    });
                }
            }
            Msg::TextPlace(id, place) => {
                if self.is_current(id) {
                    self.app.set_text_place(place);
                }
            }
            Msg::Done(id, after) => self.done(id, after),
            Msg::Notice(notice) if self.session.state == State::Idle => {
                self.app.show_notice(notice)
            }
            Msg::Notice(notice) => self.waiting.push(notice),
            Msg::MicTest(on, reply) => {
                let _ = reply.send(self.test_mic(on));
            }
            Msg::Quit(_) => {}
        }
    }

    fn is_current(&self, id: u64) -> bool {
        self.job.as_ref().is_some_and(|j| j.id == id)
    }

    fn event(&mut self, event: Event, at: Instant, language: Option<String>) {
        let idle = self.session.state == State::Idle;
        let now = at.saturating_duration_since(self.origin).as_millis() as u64;
        match self.session.handle(event, now) {
            Action::Start(mode) => self.start(mode, at, language),
            Action::Finish(_) => self.finish(at),
            Action::Discard => self.discard(),
            // Em repouso, cancelar ainda tira da tela um aviso ou erro.
            Action::None if idle && event == Event::Cancel => panels::hide_strip(&self.app.handle),
            Action::None => {}
        }
    }

    fn beat(&mut self) {
        self.beats = self.beats.wrapping_add(1);
        let capture = self.recording.as_ref().map(|r| &r.capture);
        let Some(capture) = capture.or(self.mic_test.as_ref()) else {
            return;
        };
        #[derive(Clone, serde::Serialize)]
        struct Level {
            rms: f32,
            /// O microfone já está ouvindo; antes disso, falar é perder palavras.
            open: bool,
        }
        let (broken, refused) = (capture.broken(), capture.refused());
        self.app.emit(
            "level",
            Level {
                rms: capture.level(),
                open: capture.opened(),
            },
        );
        if self.recording.is_some() {
            let left = self.app.status().state.remaining_ms;
            let (level, open) = (capture.level(), capture.opened());
            let ending = left <= 60_000;
            panels::hear(&self.app.handle, level, open, ending);
            if ending && self.wait_for_countdown {
                self.wait_for_countdown = false;
                self.app.emit_state();
                panels::countdown(&self.app.handle);
            }
        }
        if self.recording.is_none() {
            if let Some(e) = refused {
                self.mic_test = None;
                self.app.show_error(e.into());
            }
            return;
        }
        if let Some(e) = refused {
            self.no_microphone(e);
            return;
        }
        if self.beats.is_multiple_of(20) {
            self.app.emit_state();
        }
        if broken {
            // O microfone sumiu no meio: aproveita o que já foi falado.
            self.event(
                Event::Stop(None),
                Instant::now() + Duration::from_secs(1),
                None,
            );
        } else {
            self.event(Event::Tick, Instant::now(), None);
        }
    }

    fn start(&mut self, mode: Mode, at: Instant, language: Option<String>) {
        let generation = self.app.diagnostics.generation();
        let (cfg, reservation) = self.app.speech_config();
        let limit = Duration::from_secs(60 * u64::from(cfg.max_minutes.max(1)));
        self.session.tap_ms = cfg.tap_ms;
        self.session.max_ms = limit.as_millis() as u64;
        self.mic_test = None;
        // Trocar de modo no meio recomeça a gravação, mas não o silêncio dos outros apps.
        let before = self.recording.take().map(|r| {
            let opened = r.capture.opened();
            r.cancel.store(true, Ordering::Relaxed);
            (r.hush, opened)
        });

        // Antes de tudo que demora: a janela em foco e a seleção são as deste instante.
        let platform = Arc::clone(&self.app.platform);
        let check_field =
            mode == Mode::Ask || (mode == Mode::Dictate && self.app.snippets.enabled());
        let (focus, destination) = mpsc::channel();
        let sensed = thread::spawn(move || {
            let mut target = platform.active_target().unwrap_or_default();
            // O modelo local precisa do destino antes de a fala terminar. Compartilhe
            // a mesma leitura de foco, sem aguardar a seleção ou atrasar o microfone.
            if mode == Mode::Dictate {
                let _ = focus.send(target.clone());
            }
            let field = check_field
                .then(|| platform.editing_field(&target))
                .flatten();
            let selection = match mode {
                Mode::Ask if field.is_some() => field
                    .as_ref()
                    .map(|f| f.selected.clone())
                    .filter(|s| !s.trim().is_empty()),
                Mode::Ask => pipeline::selected(&*platform, &mut target),
                _ => None,
            };
            Sensed {
                target,
                selection,
                field,
            }
        });
        let capture = match Capture::start(&cfg.microphone) {
            Ok(capture) => capture,
            Err(e) => {
                self.no_microphone(e);
                return;
            }
        };
        let cancel = Arc::<AtomicBool>::default();
        let tuning = self.app.voices.begin(&cfg, mode);
        let gain = if cfg.whisper_boost {
            tuning.map_or_else(|| self.app.gain(), |t| t.gain)
        } else {
            1.0
        };
        let live = pipeline::listen(
            &self.app,
            &cfg,
            capture.live_tap(tuning.is_some()),
            gain,
            Arc::clone(&cancel),
            reservation.clone(),
            (mode == Mode::Dictate).then_some(destination),
        );
        let (platform, open) = (Arc::clone(&self.app.platform), capture.tap());
        let stopped = Arc::clone(&cancel);
        let hush = match before {
            Some((hush, true)) => hush,
            before => thread::spawn(move || {
                // A gravação anterior foi trocada antes de o microfone abrir: o aviso é desta.
                if let Some(quiet) = before.and_then(|(hush, _)| hush.join().ok().flatten()) {
                    return Some(quiet);
                }
                // O aviso diz que já dá para falar.
                if !open.wait_open(&stopped) {
                    return None;
                }
                // Silenciar depois do aviso: no macOS o silêncio vale para a saída inteira.
                if cfg.sounds {
                    sounds::play(Sound::Start);
                }
                cfg.mute_others
                    .then(|| platform.mute_others().ok())
                    .flatten()
            }),
        };
        // Um cartão com o teclado receberia o texto no lugar do campo do usuário.
        self.app.hide_card();
        self.recording = Some(Recording {
            tuning,
            generation,
            mode,
            cfg: cfg.clone(),
            cancel,
            reservation,
            capture,
            started: at,
            sensed,
            hush,
            language: language.clone(),
            gain,
            live,
        });
        self.beats = 0;
        self.app.recording(&cfg, mode, at, limit, language);
        self.wait_for_countdown = panels::show_recording(
            &self.app.handle,
            mode,
            &cfg,
            limit.saturating_sub(at.elapsed()) <= Duration::from_secs(60),
        );
    }

    /// Não há o que aproveitar: nada foi gravado.
    fn no_microphone(&mut self, e: Error) {
        if let Some(recording) = self.recording.take() {
            recording.cancel.store(true, Ordering::Relaxed);
        }
        self.session.state = State::Idle;
        self.app.set_phase(Phase::Idle);
        panels::hide_strip(&self.app.handle);
        self.app.show_error(e.into());
    }

    /// `at`: quando a pessoa mandou parar, que pode ter sido antes de a mensagem chegar aqui.
    fn finish(&mut self, at: Instant) {
        let Some(mut recording) = self.recording.take() else {
            self.session.state = State::Idle;
            return;
        };
        // Antes de tudo que demora: o que for dito depois da tecla não faz parte do ditado.
        let stopped = at.min(Instant::now());
        // A abertura é assíncrona. Se foi necessário usar outra entrada,
        // não aproveitar a margem da escolhida nem aprender com a substituta.
        if recording.tuning.is_some() && !recording.capture.confirm_input() {
            recording.tuning = None;
            recording.gain = 1.0;
        }
        let tail = recording.tuning.map_or(pipeline::TAIL, |t| t.tail);
        recording.capture.end_at(stopped, tail);
        self.last_job += 1;
        let (id, cancel) = (self.last_job, Arc::clone(&recording.cancel));
        self.job = Some(Job {
            id,
            cancel: Arc::clone(&cancel),
        });
        self.app.set_phase(Phase::Processing);
        let app = Arc::clone(&self.app);
        self.work(move || {
            // Uma falha interna não pode deixar a faixa presa na tela.
            let kept = AtomicI64::new(0);
            let run =
                AssertUnwindSafe(|| pipeline::run(&app, recording, stopped, id, &cancel, &kept));
            let after = panic::catch_unwind(run)
                .unwrap_or_else(|_| pipeline::crashed(&app, kept.load(Ordering::Relaxed)));
            app.send(Msg::Done(id, after));
            // Quem cancelou já viu a lista com este item em andamento.
            app.emit("history", ());
        });
    }

    fn done(&mut self, id: u64, after: After) {
        if !self.is_current(id) {
            return; // cancelado: a tela já é de outra gravação
        }
        self.job = None;
        let mode = match self.session.state {
            State::Processing { mode } => Some(mode),
            _ => None,
        };
        self.session.handle(Event::Done, 0);
        self.app.set_phase(Phase::Idle);
        panels::hide_strip(&self.app.handle);
        if let (Some(mode), false) = (mode, matches!(after, After::Failed(_))) {
            self.app.emit("finished", serde_json::json!({"mode": mode}));
        }
        match after {
            After::Failed(failure) => self.app.show_error(failure),
            After::Card(card) => self.app.show_card(card),
            After::Warned(notice) => self.app.show_notice(notice),
            After::Nothing => {
                if let Some(notice) = self.waiting.pop() {
                    self.app.show_notice(notice);
                }
            }
        }
    }

    fn discard(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(recording) = self.recording.take() {
            recording.cancel.store(true, Ordering::Relaxed);
            let app = Arc::clone(&self.app);
            self.work(move || pipeline::discard(&app, recording));
        }
        self.app.set_phase(Phase::Idle);
        panels::hide_strip(&self.app.handle);
    }

    fn work(&mut self, run: impl FnOnce() + Send + 'static) {
        self.workers.retain(|w| !w.is_finished());
        self.workers.push(thread::spawn(run));
    }

    fn test_mic(&mut self, on: bool) -> Result<()> {
        self.mic_test = None;
        if !on {
            return Ok(());
        }
        if self.recording.is_some() {
            return Err(Error::Microphone(
                t!("já há uma gravação em andamento").into(),
            ));
        }
        self.mic_test = Some(Capture::test(&self.app.config().microphone)?);
        Ok(())
    }

    fn quit(&mut self) {
        self.mic_test = None;
        self.discard();
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.workers.iter().any(|w| !w.is_finished()) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
    }
}
