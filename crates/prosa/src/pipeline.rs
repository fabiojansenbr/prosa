//! Do áudio gravado ao texto entregue: transcreve, revisa, guarda no histórico e só então cola.
use crate::{
    app::{self, App, Card, Failure, Notice},
    capture::{Capture, Take, Tap},
    engine::Msg,
    sounds::{self, Sound},
};
use prosa_core::{
    audio,
    config::{Cleanup, Config, Retention},
    llm::{self, Prompt},
    local::{self, Live},
    platform::{Delivery, EditField, Platform, Target},
    session::Mode,
    store::{Entry, Status, Store, Vocabulary},
    stt,
    text::{self, AskOutcome, Context},
    Error, Result,
};
use prosa_i18n::{nt, t, text as text_in_use, Lang};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering},
        mpsc::Receiver,
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// A tecla costuma ser solta junto com a última sílaba, que ainda está nos buffers do sistema.
pub const TAIL: Duration = Duration::from_millis(150);
const INTERRUPTED: &str = nt!("O Prosa fechou antes de terminar");
const CANCELLED: &str = nt!("Cancelado");
/// A interface reconhece este texto e o anterior.
pub const UNDER_WAY: &str = "Em andamento";
const MANY_LINES: &str =
    nt!("ele tem mais de uma linha, e o terminal poderia executar cada uma sozinho");

pub struct Recording {
    pub tuning: Option<crate::voice::Tuning>,
    pub generation: u64,
    pub mode: Mode,
    pub cfg: Config,
    pub cancel: Arc<AtomicBool>,
    pub reservation: Option<Arc<local::Reservation>>,
    pub capture: Capture,
    pub started: Instant,
    pub sensed: JoinHandle<Sensed>,
    /// Aviso sonoro e silêncio dos outros apps; soltar o guarda devolve o som.
    pub hush: JoinHandle<Option<Box<dyn Send>>>,
    pub language: Option<String>,
    /// Quanto a voz foi amplificada para `live`.
    pub gain: f32,
    /// Transcrição local que acompanha a fala; `None` na nuvem ou se o modelo não abriu.
    pub live: Option<JoinHandle<Option<LiveDictation>>>,
}

/// O que estava na tela quando a gravação começou.
#[derive(Default)]
pub struct Sensed {
    pub target: Target,
    pub selection: Option<String>,
    pub field: Option<EditField>,
}

/// O trecho selecionado. Sem poder saber se há um, inserir a resposta poderia apagá-lo: o destino
/// passa a não aceitar texto, e ela vai para o cartão.
pub fn selected(platform: &dyn Platform, target: &mut Target) -> Option<String> {
    platform.selected_text(target).unwrap_or_else(|_| {
        target.editable = Some(false);
        None
    })
}

/// O que mostrar depois que a faixa sai da tela.
pub enum After {
    Nothing,
    Failed(Failure),
    Card(Card),
    Warned(Notice),
}

enum Outcome {
    Edit { text: String, undo: bool },
    Snippet(u32, String),
    Write(String),
    Show(String),
    Visit(String),
}

struct Spoken {
    cfg: Config,
    reservation: Option<Arc<local::Reservation>>,
    take: Take,
    gain: f32,
    live: Option<JoinHandle<Option<LiveDictation>>>,
    entry: Entry,
    language: Option<String>,
    target: Target,
    selection: Option<String>,
    field: Option<EditField>,
}

fn vocabulary(store: &Store, cfg: &Config, target: Option<&Target>) -> Vocabulary {
    let app = target
        .filter(|_| cfg.learn_words && cfg.retention != Retention::Never)
        .map_or("", |t| t.app.as_str());
    let subject = target
        .filter(|_| cfg.send_app_context)
        .map_or("", |t| t.title.as_str());
    store.vocabulary(app, subject).unwrap_or_default()
}

/// O filtro de eco precisa das dicas na ordem usada pelo motor, mesmo que
/// a janela seja identificada tarde ou o dicionário mude durante a gravação.
pub struct LiveDictation<T = Live> {
    stream: T,
    words: Vec<String>,
}

impl<T> LiveDictation<T> {
    fn open(
        store: &Store,
        cfg: Config,
        current: impl FnOnce() -> Config,
        destination: Option<Receiver<Target>>,
        start: impl FnOnce(&Config, &[String]) -> Result<T>,
    ) -> Result<Self> {
        // Sem foco a tempo, o motor e o filtro de eco usam a ordem global.
        let target = destination.and_then(|rx| rx.recv_timeout(Duration::from_millis(80)).ok());
        let cfg = finish_config(cfg, &current(), target.as_ref().map_or("", |t| &t.app));
        let words = stt::clean_hints(&vocabulary(store, &cfg, target.as_ref()).words);
        let stream = start(&cfg, &words)?;
        Ok(Self { stream, words })
    }

    fn finish<R>(self, finish: impl FnOnce(T, &[String]) -> Result<R>) -> Result<R> {
        finish(self.stream, &self.words)
    }
}

/// Começa a transcrever junto com a gravação. Tudo numa thread: abrir o modelo pode levar segundos,
/// e o microfone já está gravando.
pub fn listen(
    app: &Arc<App>,
    cfg: &Config,
    tap: Tap,
    gain: f32,
    cancel: Arc<AtomicBool>,
    reservation: Option<Arc<local::Reservation>>,
    destination: Option<Receiver<Target>>,
) -> Option<JoinHandle<Option<LiveDictation>>> {
    let reservation = reservation?;
    let (app, cfg) = (Arc::clone(app), cfg.clone());
    Some(thread::spawn(move || {
        let _reservation = reservation;
        let screen = Arc::clone(&app);
        let id = Arc::clone(&cancel);
        let show = move |text: &str| screen.send(Msg::Partial(Arc::clone(&id), text.to_owned()));
        let partial = cfg.live_text.then(|| Box::new(show) as _);
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let live = LiveDictation::open(
            &app.store,
            cfg,
            || app.config(),
            destination,
            |cfg, words| Live::start(&cfg.stt, words, partial, &cancel),
        );
        match live {
            Ok(live) if !cancel.load(Ordering::Relaxed) => {
                tap.attach(live.stream.feeder(), gain);
                Some(live)
            }
            Ok(_) | Err(Error::Cancelled) => None,
            Err(e) => {
                eprintln!("prosa: transcrição local: {e}");
                None
            }
        }
    }))
}

/// Para a captura e reúne o que as threads auxiliares descobriram.
fn stop(app: &App, recording: Recording, whole: bool) -> Spoken {
    if whole {
        recording.capture.settle();
    }
    let elapsed = recording.started.elapsed();
    let take = recording.capture.finish();
    let (hush, sounds) = (recording.hush, app.config().sounds);
    thread::spawn(move || {
        drop(hush.join());
        if sounds {
            sounds::play(Sound::Stop);
        }
    });
    let Sensed {
        target,
        selection,
        field,
    } = recording.sensed.join().unwrap_or_default();
    let created_at = app::now_ms() - elapsed.as_millis() as i64;
    let entry = Entry {
        app: target.app.clone(),
        title: target.title.clone(),
        duration_ms: elapsed.as_millis() as u32,
        // Uma seleção sem identidade de campo só pode ser mantida depois de
        // reconhecer uma pergunta comum, nunca ao recusar uma edição local.
        selection: (recording.mode == Mode::Ask && field.is_some())
            .then(|| selection.clone().unwrap_or_default()),
        ..Entry::new(recording.mode, created_at, app::local_day(created_at))
    };
    Spoken {
        cfg: finish_config(recording.cfg, &app.config(), &target.app),
        reservation: recording.reservation,
        take,
        gain: recording.gain,
        live: recording.live,
        entry,
        language: recording.language,
        target,
        selection,
        field,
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

fn save(store: &Store, entry: &Entry) -> Result<()> {
    match entry.id {
        0 => Ok(()),
        _ => store.update(entry).map(drop),
    }
}

/// Com retenção "nunca" só a contagem vai para o disco, e só depois da entrega: um item cancelado
/// na hora de colar não conta, e aqui não há linha a corrigir depois.
fn count(store: &Store, entry: &Entry, retention: Retention) -> Result<()> {
    if retention == Retention::Never && entry.status == Status::Ok {
        store.insert(entry, retention)?;
    }
    Ok(())
}

/// Mantém os destinos anunciados ao começar e respeita novas restrições de privacidade. Vale de
/// novo antes de cada pedido: a pessoa pode ter desligado algo enquanto o Prosa transcrevia.
fn finish_config(mut cfg: Config, now: &Config, app: &str) -> Config {
    // Se a opção mudar durante a captura, o ditado em andamento fica literal.
    // Assim uma instrução local não passa a ser enviada à revisão.
    if now.cleanup_for(app) == Cleanup::Verbatim || cfg.developer_mode != now.developer_mode {
        cfg.cleanup = Cleanup::Verbatim;
        cfg.app_rules.iter_mut().for_each(|r| r.cleanup = None);
    }
    if cfg.retention != Retention::Never {
        cfg.retention = now.retention;
    }
    cfg.learn_style &= now.learn_style;
    cfg.skip_ready &= now.skip_ready;
    cfg.voice_profile &= now.voice_profile;
    cfg.short_words = cfg.short_words.max(now.short_words);
    cfg.learn_words &= now.learn_words;
    cfg.send_app_context &= now.send_app_context;
    cfg.keep_audio &= now.keep_audio;
    cfg.llm.web_search &= now.llm.web_search;
    cfg
}

pub fn discard(app: &App, recording: Recording) {
    let mut spoken = stop(app, recording, false);
    let cfg = spoken.cfg;
    // Sem áudio guardado não há o que repetir, e um item vazio só atrapalha.
    if cfg.retention == Retention::Never || !cfg.keep_audio {
        return;
    }
    let wav = audio::speech(&spoken.take.samples, cfg.whisper_boost)
        .map(|s| audio::encode_wav(&s))
        .unwrap_or_default();
    if wav.is_empty() {
        return;
    }
    if let Err(e) = open_entry(app, &cfg, &mut spoken.entry, &wav, text_in_use(CANCELLED)) {
        eprintln!("prosa: {e}");
    }
}

/// O item que permite repetir, se o áudio dele foi mesmo guardado.
pub fn local_command(entry: &Entry) -> bool {
    crate::edit::parse(entry.mode, &entry.raw).is_some()
        || (entry.mode == Mode::Dictate && crate::snippets::is_request(&entry.raw))
}

fn repeatable(entry: &Entry) -> Option<i64> {
    (entry.id > 0 && entry.audio.is_some() && !local_command(entry)).then_some(entry.id)
}

/// A abertura acontece antes de o usuário soltar o atalho. Por isso o total
/// de espera após a parada não é a soma das colunas.
struct Trace {
    generation: u64,
    stopped: Instant,
    opening: Duration,
    transcription: Duration,
    review: Option<Duration>,
    signal_db: f32,
}

impl Trace {
    fn start(
        mode: Mode,
        generation: u64,
        stopped: Instant,
        opening: Duration,
        samples: &[f32],
    ) -> Option<Self> {
        (mode == Mode::Dictate).then(|| Self {
            generation,
            stopped,
            opening,
            transcription: Duration::ZERO,
            review: None,
            signal_db: 20.0 * audio::rms(samples).clamp(1e-6, 1.0).log10(),
        })
    }

    fn finish(
        &self,
        stats: &crate::diagnostics::Diagnostics,
        result: &Result<Option<String>>,
        paste: Instant,
        end: Instant,
    ) -> Option<u64> {
        if !matches!(result, Ok(None)) {
            return None;
        }
        stats.record(
            self.generation,
            crate::diagnostics::Sample {
                opening: self.opening,
                transcription: self.transcription,
                review: self.review,
                paste: end.duration_since(paste),
                total: end.duration_since(self.stopped),
                signal_db: self.signal_db,
            },
        )
    }
}

/// `kept` recebe o item já guardado com áudio, para o caso de um pânico daqui em diante.
pub fn run(
    app: &Arc<App>,
    recording: Recording,
    stopped: Instant,
    job: u64,
    cancel: &AtomicBool,
    kept: &AtomicI64,
) -> After {
    let generation = recording.generation;
    let recorded_at = recording.started;
    let tuning = recording.tuning;
    let Spoken {
        cfg,
        reservation: _reservation,
        take,
        gain,
        live,
        mut entry,
        language,
        target,
        selection,
        field,
    } = stop(app, recording, true);
    let Take {
        samples,
        lost,
        refused,
        opening,
    } = take;
    let mut trace = Trace::start(entry.mode, generation, stopped, opening, &samples);
    let place = app::text_place(&cfg, entry.mode, &target.app);
    app.send(Msg::TextPlace(job, place));
    let speech = audio::speech_with_gain(&samples, cfg.whisper_boost);
    let mut heard = true;
    if let Some((_, wanted)) = &speech {
        if cfg.whisper_boost {
            if tuning.is_none() {
                app.set_gain(*wanted);
            }
            heard = live_suits(gain, *wanted, &samples);
        }
    }
    let wav = audio::encode_wav(speech.as_ref().map_or(&samples, |(pcm, _)| pcm));
    entry.provider = app::kind_name(cfg.stt.kind);
    // Repetir este item agora disputaria com o ditado que ainda vai escrever nele.
    let (mut stored, _busy) = app.open_item(|| {
        let stored = open_entry(app, &cfg, &mut entry, &wav, text_in_use(INTERRUPTED));
        (stored, entry.id)
    });
    kept.store(repeatable(&entry).unwrap_or(0), Ordering::Relaxed);

    let result = if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else if let Some(e) = refused {
        Err(e)
    } else if speech.is_some() {
        compose(
            app,
            &cfg,
            &mut entry,
            Request {
                wav: Some(&wav),
                live,
                heard,
                target: &target,
                selection: selection.as_deref(),
                field: field.as_ref(),
                language: language.as_deref(),
                cancel,
                recorded_at: Some(recorded_at),
                job: Some(job),
            },
            trace.as_mut(),
        )
    } else if !samples.is_empty() && samples.iter().all(|s| *s == 0.0) {
        Err(Error::Microphone(
            t!("não chegou nenhum som; veja se ele está mudo ou sem permissão").into(),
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
            return failed(&app.store, &mut entry, e);
        }
    };

    let snippet = matches!(outcome, Outcome::Snippet(..));
    if snippet && !lost.is_zero() {
        return failed(
            &app.store,
            &mut entry,
            Error::Insert(t!("Houve uma falha no áudio. Repita o atalho de texto.").into()),
        );
    }
    if matches!(outcome, Outcome::Edit { .. }) && !lost.is_zero() {
        return failed(
            &app.store,
            &mut entry,
            Error::Insert(t!("Houve uma falha no áudio. Repita o comando de edição.").into()),
        );
    }

    // Comandos locais só entram no histórico com resultado após a colagem confirmada.
    let private = snippet || matches!(outcome, Outcome::Edit { .. });
    entry.status = Status::Ok;
    let gap = incomplete(lost);
    entry.error.clone_from(&gap);
    if !private {
        stored = stored.and(save(&app.store, &entry));
    }
    let after = deliver(
        app,
        &cfg,
        &mut entry,
        Sensed {
            target,
            selection,
            field,
        },
        outcome,
        cancel,
        trace,
    );
    if matches!(after, After::Nothing) && lost.is_zero() {
        if private {
            stored = stored.and(save(&app.store, &entry));
        }
        if let (Some(previous), Some((pcm, applied))) = (tuning, speech) {
            app.voices.observe(
                previous,
                &cfg,
                &pcm,
                applied,
                prosa_core::store::count_words(&entry.raw),
            );
        }
    }
    stored = stored.and(count(&app.store, &entry, cfg.retention));
    if stored.is_ok() {
        learn_style(app, cfg, &entry);
    }
    match (after, stored) {
        (After::Nothing, Err(e)) => After::Failed(e.into()),
        (After::Nothing, Ok(())) => gap.map_or(After::Nothing, |text| {
            After::Warned(Notice { text, undo: None })
        }),
        (after, _) => after,
    }
}

/// Um estalo não importa; meia palavra, sim.
fn incomplete(lost: Duration) -> Option<String> {
    (lost > Duration::from_millis(150)).then(|| {
        let mut seconds = format!("{:.1}", lost.as_secs_f32());
        if prosa_i18n::current() != Lang::En {
            seconds = seconds.replace('.', ",");
        }
        t!(
            "O microfone falhou por {segundos} s. Confira se falta alguma palavra",
            segundos = seconds
        )
    })
}

fn failed(store: &Store, entry: &mut Entry, error: Error) -> After {
    entry.status = Status::Failed;
    entry.error = Some(capitalized(&error.to_string()));
    if let Err(e) = save(store, entry) {
        eprintln!("prosa: {e}");
    }
    After::Failed(Failure {
        error,
        entry: repeatable(entry),
    })
}

/// Depois de um pânico: `id` é o que `run` anotou em `kept`.
pub fn crashed(app: &App, id: i64) -> After {
    let entry = app.store.get(id).ok().flatten();
    match entry {
        Some(mut entry) if entry.status == Status::Failed => {
            failed(&app.store, &mut entry, Error::Internal)
        }
        entry => After::Failed(Failure {
            error: Error::Internal,
            entry: entry.as_ref().and_then(repeatable),
        }),
    }
}

fn deliver(
    app: &Arc<App>,
    cfg: &Config,
    entry: &mut Entry,
    Sensed {
        target,
        selection,
        field,
    }: Sensed,
    outcome: Outcome,
    cancel: &AtomicBool,
    trace: Option<Trace>,
) -> After {
    // Guardar pode ter demorado; aqui ainda dá para não abrir nem colar nada.
    if cancel.load(Ordering::Relaxed) {
        return failed(&app.store, entry, Error::Cancelled);
    }
    if matches!(outcome, Outcome::Edit { .. } | Outcome::Snippet(..)) {
        app.stop_corrections();
        let current = app.platform.editing_field(&target);
        if !crate::edit::same_field(field.as_ref(), current.as_ref()) {
            return failed(&app.store, entry, crate::edit::changed());
        }
    }
    let snippet = if let Outcome::Snippet(revision, _) = &outcome {
        let check = app.platform.active_target().and_then(|current| {
            crate::snippets::check_focus(&target, &current)?;
            let now = app.config();
            if !app.snippets.current(*revision)
                || now.cleanup_for(&target.app) == Cleanup::Verbatim
                || (now.short_words > 0
                    && prosa_core::store::count_words(&entry.raw) <= now.short_words)
            {
                return Err(Error::Cancelled);
            }
            Ok(())
        });
        if let Err(e) = check {
            return failed(&app.store, entry, e);
        }
        true
    } else {
        false
    };
    match outcome {
        Outcome::Edit { text, undo } => {
            let Some(original) = field else {
                return failed(&app.store, entry, crate::edit::changed());
            };
            let check = || -> Result<()> {
                let before = selection.as_deref().ok_or_else(crate::edit::changed)?;
                let now = app.platform.active_target()?;
                if !app.platform.still_focused(&target)
                    || !crate::edit::unchanged(&target, &now, before, Some(&original.selected))
                {
                    return Err(crate::edit::changed());
                }
                if let Some(why) =
                    paste(&*app.platform, cfg, &target, &text, cancel, Some(&original))?
                {
                    return Err(Error::Insert(why));
                }
                Ok(())
            };
            if let Err(e) = check() {
                return failed(&app.store, entry, e);
            }
            entry.text.clone_from(&text);
            app.edits.delivered(target, original, text, undo);
            After::Nothing
        }

        Outcome::Snippet(_, text) | Outcome::Write(text) => {
            let started = Instant::now();
            let result = paste(
                &*app.platform,
                cfg,
                &target,
                &text,
                cancel,
                if snippet { field.as_ref() } else { None },
            );
            let sample =
                trace.and_then(|t| t.finish(&app.diagnostics, &result, started, Instant::now()));
            if snippet {
                return match confirm_snippet(entry, text, result) {
                    Ok(()) => After::Nothing,
                    Err(e) => failed(&app.store, entry, e),
                };
            }
            let refused = match result {
                Ok(refused) => refused,
                Err(e) => return failed(&app.store, entry, e),
            };
            let Some(why) = refused else {
                if cfg.learn_words && app.config().learn_words && !local_command(entry) {
                    let remember_app =
                        entry.mode == Mode::Dictate && cfg.retention != Retention::Never;
                    app.watch_corrections(target, text, remember_app, sample);
                }
                return After::Nothing;
            };
            entry.error = Some(t!("Não colado. {motivo}", motivo = capitalized(&why)));
            if let Err(e) = save(&app.store, entry) {
                eprintln!("prosa: {e}");
            }
            After::Card(Card {
                title: t!(
                    "O texto não foi colado. {motivo}.",
                    motivo = capitalized(&why)
                ),
                source: String::new(),
                body: text,
                markdown: false,
            })
        }
        Outcome::Show(body) => After::Card(Card {
            title: entry.raw.trim().chars().take(300).collect(),
            source: selection.unwrap_or_default(),
            body,
            markdown: true,
        }),
        Outcome::Visit(url) => match app.platform.open_url(&url) {
            Ok(()) => After::Nothing,
            Err(_) => After::Card(Card {
                title: t!("Não consegui abrir o navegador").into(),
                source: String::new(),
                body: format!("[{url}]({url})"),
                markdown: true,
            }),
        },
    }
}

/// `Some` diz por que o texto não chegou e vai para o cartão; o único erro é o cancelamento.
fn paste(
    platform: &dyn Platform,
    cfg: &Config,
    target: &Target,
    text: &str,
    cancel: &AtomicBool,
    expected: Option<&EditField>,
) -> Result<Option<String>> {
    if target.editable == Some(false) {
        return Ok(Some(
            t!("O cursor não estava num campo que aceite texto").into(),
        ));
    }
    if text::needs_card(text, target, cfg) {
        return Ok(Some(text_in_use(MANY_LINES).into()));
    }
    match platform.insert_checked(target, text, cancel, expected) {
        Ok(Delivery::Pasted) => Ok(None),
        Err(Error::Cancelled) => Err(Error::Cancelled),
        Ok(Delivery::NotDelivered(why)) | Err(Error::Insert(why)) => Ok(Some(why)),
        Err(e) => Ok(Some(e.to_string())),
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
    recorded_at: Option<Instant>,
    /// `None` reaproveita a transcrição que já está no item.
    wav: Option<&'a [u8]>,
    /// A transcrição que acompanhou a gravação.
    live: Option<JoinHandle<Option<LiveDictation>>>,
    /// Ela recebeu a voz num volume bom. Se não, vale reler o áudio já amplificado.
    heard: bool,
    target: &'a Target,
    selection: Option<&'a str>,
    field: Option<&'a EditField>,
    language: Option<&'a str>,
    cancel: &'a AtomicBool,
    /// Gravação em andamento, para a faixa dizer quando o provedor está pesquisando.
    job: Option<u64>,
}

impl Request<'_> {
    fn vocabulary(&self, store: &Store, cfg: &Config, mode: Mode) -> Vocabulary {
        vocabulary(store, cfg, (mode == Mode::Dictate).then_some(self.target))
    }

    /// O mesmo vocabulário alimenta a leitura do WAV e a revisão. O fluxo ao
    /// vivo conserva a própria lista, que pode ter sido obtida antes do foco.
    fn recognize(
        &mut self,
        store: &Store,
        cfg: &Config,
        mode: Mode,
        read: impl FnOnce(&stt::Request, bool) -> Result<stt::Recognition>,
    ) -> Result<(Vocabulary, Option<stt::Recognition>)> {
        let hints = self.vocabulary(store, cfg, mode);
        let Some(wav) = self.wav else {
            return Ok((hints, None));
        };
        let live = if let Some(worker) = self.live.take() {
            while !worker.is_finished() {
                if self.cancel.load(Ordering::Relaxed) {
                    return Err(Error::Cancelled);
                }
                thread::sleep(Duration::from_millis(10));
            }
            worker.join().ok().flatten()
        } else {
            None
        };
        let ready = live.filter(|_| self.heard).map(|l| {
            l.finish(|stream, words| stt::finish_live_with_terms(stream, words, self.cancel))
        });
        let raw = transcript(ready, self.cancel, || {
            read(
                &stt::Request {
                    wav,
                    hints: &hints.words,
                    languages: &cfg.stt.languages,
                },
                self.job.is_none(),
            )
        })?;
        Ok((hints, Some(raw)))
    }
}

fn transcribe_wav(
    cfg: &Config,
    key: Option<&str>,
    request: &stt::Request,
    replay: bool,
    cancel: &AtomicBool,
) -> Result<stt::Recognition> {
    stt::recognize(&cfg.stt, key, request, cancel, replay)
}

/// O volume que a transcrição ao vivo recebeu serviu? Muito abaixo do bom, o motor toma a voz por
/// ruído e perde palavras; muito acima, o som distorce.
fn suits(used: f32, wanted: f32) -> bool {
    (0.3..=4.0).contains(&(wanted / used))
}

/// Um pico limitado ainda permite prévias. Para o texto final, usar o WAV
/// preparado com o volume medido sobre a fala inteira.
pub(crate) fn live_suits(used: f32, wanted: f32, samples: &[f32]) -> bool {
    suits(used, wanted) && !crate::capture::gain::would_clip(samples, used)
}

/// Aproveita a leitura ao vivo se ela estiver disponível e tiver dado certo.
fn transcript<T>(
    live: Option<Result<T>>,
    cancel: &AtomicBool,
    whole: impl FnOnce() -> Result<T>,
) -> Result<T> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    match live {
        Some(Err(e @ (Error::Cancelled | Error::NoSpeech))) => Err(e),
        Some(Ok(text)) => Ok(text),
        _ => whole(),
    }
}

/// A revisão trabalha sobre uma cópia. Uma resposta que altera os dados
/// protegidos não deve ser colada nem usada para aprender o estilo.
fn dictate(
    entry: &mut Entry,
    ctx: &Context,
    corrections: &[(String, String)],
    review: impl FnOnce(&Prompt) -> Result<String>,
) -> Result<String> {
    let cleanup = ctx.cfg.cleanup_for(&ctx.target.app);
    entry.cleanup = Some(cleanup);
    if cleanup == Cleanup::Verbatim {
        return Ok(text::clean(entry.raw.trim()));
    }
    if text::ready_as_spoken(&entry.raw, ctx) {
        entry.cleanup = Some(Cleanup::Verbatim);
        return Ok(text::as_spoken(&entry.raw, ctx.cfg));
    }
    if ctx.cfg.developer_mode {
        if let Some(code) = text::developer_text(&entry.raw, ctx.words) {
            entry.cleanup = Some(Cleanup::Verbatim);
            entry.uncertain.clear();
            return Ok(code);
        }
    }
    let working = text::apply_corrections(&entry.raw, corrections, ctx.words);
    if working == entry.raw && text::can_skip_light_review(&entry.raw, ctx) {
        entry.cleanup = Some(Cleanup::Verbatim);
        return Ok(text::as_spoken(&entry.raw, ctx.cfg));
    }
    let Some(prompt) = text::dictate_prompt(&working, ctx) else {
        return Ok(text::clean(entry.raw.trim()));
    };
    let reviewed = text::tidy(&review(&prompt)?, ctx.cfg);
    if reviewed.is_empty() || text::review_is_safe(&working, &reviewed, ctx.words, cleanup) {
        // O tratamento comum de resposta vazia continua sendo feito por compose.
        return Ok(text::dictionary_case(&entry.raw, reviewed, ctx));
    }
    entry.cleanup = Some(Cleanup::Verbatim);
    Ok(text::as_spoken(&entry.raw, ctx.cfg))
}

fn confirm_snippet(
    entry: &mut Entry,
    value: String,
    delivery: Result<Option<String>>,
) -> Result<()> {
    if let Some(why) = delivery? {
        return Err(Error::Insert(why));
    }
    entry.text = value;
    Ok(())
}

fn local_snippet(
    snippets: &crate::snippets::Snippets,
    entry: &Entry,
    ctx: &Context,
    recorded_at: Option<Instant>,
) -> Option<(u32, String)> {
    if entry.mode != Mode::Dictate
        || ctx.cfg.cleanup_for(&ctx.target.app) == Cleanup::Verbatim
        || text::ready_as_spoken(&entry.raw, ctx)
    {
        return None;
    }
    snippets.expand(&entry.raw, recorded_at?)
}

/// Preenche `raw` e `text` do item e diz o que fazer com o texto.
fn compose(
    app: &Arc<App>,
    cfg: &Config,
    entry: &mut Entry,
    mut r: Request,
    mut trace: Option<&mut Trace>,
) -> Result<Outcome> {
    entry.cleanup = (entry.mode == Mode::Dictate).then(|| cfg.cleanup_for(&r.target.app));
    let cancel = r.cancel;
    let started = Instant::now();
    let (mut hints, raw) = r.recognize(&app.store, cfg, entry.mode, |request, replay| {
        let key = app.stt_key(&cfg.stt)?;
        transcribe_wav(cfg, key.as_deref(), request, replay, cancel)
    })?;
    if let Some(t) = trace.as_mut() {
        t.transcription = started.elapsed();
    }
    if let Some(raw) = raw {
        entry.raw = raw.text;
        if entry.mode == Mode::Ask && r.job.is_some() {
            entry.selection =
                (!local_command(entry)).then(|| r.selection.unwrap_or_default().into());
        }
        entry.mark_uncertain(&raw.weak_terms);
        if r.job.is_some() {
            save(&app.store, entry)?;
        }
    }
    if r.cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    // Transcrever pode ter demorado: o que a pessoa restringiu nesse meio-tempo já vale.
    let current = finish_config(cfg.clone(), &app.config(), &r.target.app);
    if current.learn_words != cfg.learn_words
        || current.retention != cfg.retention
        || current.send_app_context != cfg.send_app_context
    {
        hints = r.vocabulary(&app.store, &current, entry.mode);
    }
    let cfg = &current;
    let style = match cfg.learn_style {
        true => app
            .store
            .style(text::category(r.target))
            .unwrap_or_default(),
        false => String::new(),
    };
    let ctx = Context {
        target: r.target,
        words: &hints.words,
        style: &style,
        cfg,
    };
    if let Some(command) = crate::edit::parse(entry.mode, &entry.raw) {
        if r.job.is_none() {
            return Err(crate::edit::changed());
        }
        let undo = command == crate::edit::Command::Undo;
        let text = app.edits.prepare(command, r.target, r.field)?;
        entry.uncertain.clear();
        return Ok(Outcome::Edit { text, undo });
    }
    if let Some((revision, value)) = local_snippet(&app.snippets, entry, &ctx, r.recorded_at) {
        crate::snippets::check_focus(r.target, &app.platform.active_target()?)?;
        entry.cleanup = Some(Cleanup::Verbatim);
        entry.uncertain.clear();
        return Ok(Outcome::Snippet(revision, value));
    }
    // Uma tentativa sem correspondência, com o limite curto ativo ou repetida
    // pelo histórico não deve revelar o nome do atalho ao revisor.
    if entry.mode == Mode::Dictate && crate::snippets::is_request(&entry.raw) {
        entry.cleanup = Some(Cleanup::Verbatim);
        entry.text = text::clean(entry.raw.trim());
        return Ok(Outcome::Write(entry.text.clone()));
    }
    let outcome = match entry.mode {
        Mode::Dictate => Outcome::Write(dictate(entry, &ctx, &hints.corrections, |prompt| {
            let started = Instant::now();
            let text = think(app, cfg, prompt, &r)?.text;
            if let Some(t) = trace {
                t.review = Some(started.elapsed());
            }
            Ok(text)
        })?),
        Mode::Translate => {
            let first = cfg.translate_targets.first().map(String::as_str);
            let lang = r.language.or(first).unwrap_or("en");
            entry.language = lang.into();
            let prompt = text::translate_prompt(&entry.raw, lang, &ctx);
            Outcome::Write(text::tidy(&think(app, cfg, &prompt, &r)?.text, cfg))
        }
        Mode::Ask => {
            let ask = |found: Option<&str>| {
                let prompt = text::ask_prompt(&entry.raw, r.selection, found, &ctx);
                think(app, cfg, &prompt, &r)
            };
            let mut reply = ask(None)?;
            let mut outcome = text::parse_ask(&reply.text, r.selection, &ctx);
            if outcome == AskOutcome::Search {
                let found = think(app, cfg, &text::search_prompt(&entry.raw, cfg), &r)?;
                reply = ask(Some(&found.text))?;
                reply.sources = found.sources;
                outcome = text::parse_ask(&reply.text, r.selection, &ctx);
            }
            match outcome {
                AskOutcome::Replace(t) | AskOutcome::Insert(t) => Outcome::Write(t),
                AskOutcome::Answer(t) => Outcome::Show(with_sources(t, &reply.sources)),
                AskOutcome::Open(url) => Outcome::Visit(url),
                AskOutcome::Search => {
                    return Err(Error::Provider {
                        provider: t!("A IA").into(),
                        message: t!("a busca não trouxe o que faltava").into(),
                    })
                }
            }
        }
    };
    let (Outcome::Edit { text, .. }
    | Outcome::Snippet(_, text)
    | Outcome::Write(text)
    | Outcome::Show(text)
    | Outcome::Visit(text)) = &outcome;
    if text.trim().is_empty() {
        return Err(Error::Provider {
            provider: t!("A IA").into(),
            message: t!("a resposta veio vazia").into(),
        });
    }
    entry.text.clone_from(text);
    Ok(outcome)
}

fn with_sources(mut body: String, sources: &[llm::Source]) -> String {
    if !sources.is_empty() {
        body += &format!("\n\n### {}\n", t!("Fontes"));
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
    let key = app.llm_key(&cfg.llm)?;
    llm::answer(&cfg.llm, key.as_deref(), prompt, r.cancel, &|on| {
        if let Some(job) = r.job {
            app.send(Msg::Searching(job, on));
        }
    })
}

/// O trecho de uma pergunta. Sem saber dele, repetir responderia a outra pergunta e tomaria o
/// lugar da resposta boa.
fn asked_about(entry: &Entry) -> Result<Option<&str>> {
    match (entry.mode, entry.selection.as_deref()) {
        (Mode::Ask, None) => Err(Error::Storage(
            t!("este item é de antes de o Prosa guardar o trecho selecionado; pergunte de novo")
                .into(),
        )),
        (_, selection) => Ok(selection.filter(|s| !s.is_empty())),
    }
}

fn replay_target(old: &Entry) -> Target {
    Target {
        app: old.app.clone(),
        title: old.title.clone(),
        ..Default::default()
    }
}

/// Refaz um item do histórico com o mesmo áudio e as preferências de agora. Não insere nada.
pub fn retry(app: &Arc<App>, id: i64) -> Result<Entry> {
    let gone = || Error::Storage(t!("o item não existe mais").into());
    let _busy = app.claim(id)?;
    let old = app.store.get(id)?.ok_or_else(gone)?;
    if local_command(&old) {
        return Err(crate::edit::changed());
    }
    let (cfg, _reservation) = app.speech_config();
    let wav = old
        .audio
        .as_ref()
        .and_then(|name| fs::read(app.store.audio_dir().join(name)).ok());
    if wav.is_none() && old.raw.is_empty() {
        return Err(Error::Storage(
            t!("o áudio deste item não foi guardado").into(),
        ));
    }
    let selection = asked_about(&old)?;
    let target = replay_target(&old);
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
        Request {
            wav: wav.as_deref(),
            live: None,
            heard: true,
            target: &target,
            selection,
            field: None,
            language,
            cancel: &AtomicBool::new(false),
            recorded_at: None,
            job: None,
        },
        None,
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
    learn_style(app, cfg, &entry);
    app.store.get(id)?.ok_or_else(gone)
}

/// O item pode ir à IA para ela aprender o estilo: é um ditado que ela já revisou, e o app não
/// passou a ser literal depois disso.
fn teaches(cfg: &Config, entry: &Entry) -> bool {
    entry.mode == Mode::Dictate
        && entry.status == Status::Ok
        && matches!(entry.cleanup, Some(Cleanup::Light | Cleanup::Full))
        && cfg.cleanup_for(&entry.app) != Cleanup::Verbatim
        // O histórico pode conter tentativas revisadas por versões anteriores.
        && !crate::snippets::is_request(&entry.raw)
}

fn category(entry: &Entry) -> &'static str {
    text::category(&Target {
        app: entry.app.clone(),
        title: entry.title.clone(),
        ..Default::default()
    })
}

const STYLE_MIN: usize = 5;
const STYLE_EVERY: usize = 10;

struct StyleBatch {
    current: String,
    after: i64,
    samples: Vec<Entry>,
}

impl StyleBatch {
    fn remaining(&self) -> usize {
        let needed = if self.current.is_empty() {
            STYLE_MIN
        } else {
            STYLE_EVERY
        };
        needed.saturating_sub(self.samples.len())
    }
}

fn style_samples(store: &Store, cfg: &Config, of: &str) -> Result<StyleBatch> {
    let (current, after) = store.style_state(of)?;
    let samples = store.style_samples(after, 20, |e| teaches(cfg, e) && category(e) == of)?;
    Ok(StyleBatch {
        current,
        after,
        samples,
    })
}

pub fn style_remaining(
    store: &Store,
    cfg: &Config,
) -> Result<std::collections::BTreeMap<&'static str, usize>> {
    ["chat", "email", "code", "docs", "other"]
        .into_iter()
        .map(|of| Ok((of, style_samples(store, cfg, of)?.remaining())))
        .collect()
}

/// Revê o perfil do tipo de app a partir das transcrições recentes, em segundo plano.
fn learn_style(app: &Arc<App>, cfg: Config, entry: &Entry) {
    if !cfg.learn_style || entry.id <= 0 || !teaches(&cfg, entry) {
        return;
    }
    let app = Arc::clone(app);
    let category = category(entry);
    thread::spawn(move || {
        // Um novo ditado pode acabar antes de a análise anterior voltar.
        static LEARNING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = app::lock(&LEARNING);
        let now = app.config();
        // Quem trocou de provedor enquanto a análise esperava não quer mais o anterior.
        if !now.learn_style
            || (now.llm.kind, &now.llm.base_url) != (cfg.llm.kind, &cfg.llm.base_url)
        {
            return;
        }
        let cfg = Config {
            cleanup: now.cleanup,
            app_rules: now.app_rules,
            interface: now.interface,
            ..cfg
        };
        let Ok(batch) = style_samples(&app.store, &cfg, category) else {
            return;
        };
        if batch.remaining() > 0 {
            return;
        }
        let last_id = batch.samples[0].id;
        let samples: Vec<String> = batch
            .samples
            .iter()
            .map(|e| e.raw.split_whitespace().collect::<Vec<_>>().join(" "))
            .map(|raw| raw.chars().take(600).collect())
            .collect();
        let prompt = text::style_prompt(&samples, &batch.current, &cfg);
        let Ok(key) = app.llm_key(&cfg.llm) else {
            return;
        };
        let Ok(reply) = llm::complete(&cfg.llm, key.as_deref(), &prompt, &AtomicBool::new(false))
        else {
            return;
        };
        // A pessoa pode ter desligado o aprendizado ou apagado o perfil enquanto isso.
        let profile: String = text::tidy(&reply, &cfg).chars().take(800).collect();
        if !profile.trim().is_empty()
            && app.config().learn_style
            && app
                .store
                .style_state(category)
                .is_ok_and(|s| s == (batch.current, batch.after))
        {
            let _ = app.store.style_set(category, &profile, last_id);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trocar_o_provedor_nao_muda_o_destino_da_gravacao() {
        use prosa_core::config::SttKind;
        let mut start = Config::default();
        start.stt.kind = SttKind::Local;
        start.stt.model = "small-q8_0".into();
        let mut now = start.clone();
        now.stt.kind = SttKind::Groq;
        now.stt.model.clear();
        now.retention = Retention::Never;
        let cfg = finish_config(start.clone(), &now, "");
        assert_eq!(cfg.stt, start.stt);
        assert_eq!(cfg.retention, Retention::Never);
        let cloud = finish_config(now.clone(), &start, "");
        assert_eq!(cloud.stt, now.stt);
        assert_eq!(cloud.retention, Retention::Never);
        now.llm.web_search = false;
        assert!(start.llm.web_search && !finish_config(start, &now, "").llm.web_search);
    }

    #[test]
    fn restricoes_novas_valem_para_o_ditado_em_andamento() {
        use prosa_core::config::{AppRule, Tone};
        let rule = |app: &str, cleanup| AppRule {
            app: app.into(),
            cleanup: Some(cleanup),
            tone: Tone::Auto,
            note: String::new(),
        };
        let start = Config {
            app_rules: vec![rule("slack", Cleanup::Full)],
            ..Config::default()
        };
        let mut now = start.clone();
        (now.send_app_context, now.learn_style) = (false, false);
        now.short_words = 12;
        assert_eq!(finish_config(start.clone(), &now, "slack").short_words, 12);
        assert_eq!(finish_config(now.clone(), &start, "slack").short_words, 12);
        now.cleanup = Cleanup::Verbatim;
        let cfg = finish_config(start.clone(), &now, "slack");
        assert!(!cfg.send_app_context && !cfg.learn_style);
        // A regra do app continua valendo mais que o nível geral.
        assert_eq!(cfg.cleanup_for("slack"), Cleanup::Full);
        now.app_rules[0].cleanup = Some(Cleanup::Verbatim);
        let cfg = finish_config(start.clone(), &now, "slack");
        assert_eq!(cfg.cleanup_for("slack"), Cleanup::Verbatim);
        // O contrário não vale: o que começou literal não vai para a IA.
        let cfg = finish_config(now, &start, "slack");
        assert_eq!(cfg.cleanup_for("slack"), Cleanup::Verbatim);
    }

    #[test]
    fn voz_muito_baixa_e_relida_so_na_primeira_vez() {
        assert!(suits(1.0, 1.0));
        assert!(suits(1.0, 2.5), "um pouco baixa ainda serve");
        assert!(!suits(1.0, 8.0));
        assert!(suits(8.0, 8.0), "o ditado seguinte já entra amplificado");
        assert!(!suits(8.0, 1.0), "voltou a falar normal: distorceu");
    }

    #[test]
    fn replay_uses_unaltered_audio_after_boost_would_clip() {
        assert!(live_suits(3.1, 1.0, &[0.3, -0.3]));
        assert!(!live_suits(3.1, 1.0, &[0.3, -0.4]));
        assert!(!live_suits(2.05, 1.0, &[0.5]));
        assert!(!live_suits(5.2, 1.0, &[0.01]));
        assert!(live_suits(5.2, 5.2, &[0.01]));
        assert!(live_suits(1.0, 1.0, &[1.0]));
    }

    #[test]
    fn avisa_quando_falta_um_pedaco_da_fala() {
        assert_eq!(incomplete(Duration::from_millis(50)), None);
        let text = incomplete(Duration::from_millis(420)).unwrap();
        assert!(text.contains("0,4 s"), "{text}");
    }

    #[test]
    fn so_repete_o_audio_quando_precisa() {
        let cancel = AtomicBool::new(false);
        let whole = || Ok("inteiro".to_string());
        assert_eq!(transcript(None, &cancel, whole).unwrap(), "inteiro");
        assert_eq!(
            transcript(Some(Err(Error::Internal)), &cancel, whole).unwrap(),
            "inteiro"
        );
        assert_eq!(
            transcript(Some(Ok("pronto".to_owned())), &cancel, || unreachable!()).unwrap(),
            "pronto"
        );
        for e in [Error::NoSpeech, Error::Cancelled] {
            assert!(transcript::<String>(Some(Err(e)), &cancel, || unreachable!()).is_err());
        }
        cancel.store(true, Ordering::Relaxed);
        assert!(matches!(
            transcript::<String>(Some(Err(Error::Internal)), &cancel, || unreachable!()),
            Err(Error::Cancelled)
        ));
    }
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

    /// `insert` devolve o que o teste pedir, ou "cancelado" se a marca estiver ligada. Este sistema
    /// não sabe o que está selecionado.
    struct Fake(Result<Delivery>);

    impl Platform for Fake {
        fn insert_checked(
            &self,
            target: &Target,
            _: &str,
            cancel: &AtomicBool,
            expected: Option<&EditField>,
        ) -> Result<Delivery> {
            if !self.field_matches(target, expected) {
                return Err(crate::edit::changed());
            }
            match cancel.load(Ordering::Relaxed) {
                true => Err(Error::Cancelled),
                false => self.0.clone(),
            }
        }
        fn active_target(&self) -> Result<Target> {
            unreachable!()
        }
        fn selected_text(&self, _: &Target) -> Result<Option<String>> {
            Err(Error::Insert("sem suporte".into()))
        }
        fn set_clipboard(&self, _: &str) -> Result<()> {
            unreachable!()
        }
        fn mute_others(&self) -> Result<Box<dyn Send>> {
            unreachable!()
        }
        fn listen(
            &self,
            _: &prosa_core::config::Shortcuts,
            _: Box<dyn Fn(prosa_core::platform::HotkeyEvent) + Send + Sync>,
        ) -> Result<Box<dyn Send>> {
            unreachable!()
        }
        fn permissions(&self) -> prosa_core::platform::Permissions {
            unreachable!()
        }
        fn request_permissions(&self) {}
        fn open_url(&self, _: &str) -> Result<()> {
            unreachable!()
        }
        fn set_autostart(&self, _: bool) -> Result<()> {
            unreachable!()
        }
    }

    #[test]
    fn losing_the_field_during_clipboard_setup_blocks_a_local_action() {
        let field = EditField {
            id: "field".into(),
            start: 1,
            selected: "abc".into(),
        };
        let result = paste(
            &Fake(Ok(Delivery::Pasted)),
            &Config::default(),
            &Target::default(),
            "oi",
            &AtomicBool::new(false),
            Some(&field),
        );
        assert!(matches!(result, Ok(Some(_))));
    }

    #[test]
    fn cancelling_during_the_paste_is_not_a_failed_paste() {
        let run = |reply, editable, cancelled| {
            let target = Target {
                editable,
                ..Default::default()
            };
            paste(
                &Fake(reply),
                &Config::default(),
                &target,
                "oi",
                &AtomicBool::new(cancelled),
                None,
            )
        };
        let moved = || Ok(Delivery::NotDelivered("a janela mudou".into()));
        assert!(matches!(run(Ok(Delivery::Pasted), None, false), Ok(None)));
        assert!(matches!(run(moved(), None, false), Ok(Some(why)) if why == "a janela mudou"));
        assert!(matches!(run(moved(), None, true), Err(Error::Cancelled)));
        let locked = run(Ok(Delivery::Pasted), Some(false), false);
        assert!(matches!(locked, Ok(Some(_))));
    }

    #[test]
    fn an_unknown_selection_is_never_overwritten() {
        let mut target = Target::default();
        assert_eq!(selected(&Fake(Ok(Delivery::Pasted)), &mut target), None);
        let ctx = Context {
            target: &target,
            words: &[],
            style: "",
            cfg: &Config::default(),
        };
        let outcome = text::parse_ask("[[prosa:insert]]\nmais curto", None, &ctx);
        assert_eq!(outcome, AskOutcome::Answer("mais curto".into()));
    }

    #[test]
    fn several_lines_never_reach_a_terminal() {
        let run = |text, terminal| {
            let cfg = Config::default();
            let target = Target {
                terminal,
                ..Default::default()
            };
            let fake = Fake(Ok(Delivery::Pasted));
            paste(&fake, &cfg, &target, text, &AtomicBool::new(false), None).unwrap()
        };
        assert_eq!(run("touch a\necho ok", true).as_deref(), Some(MANY_LINES));
        assert_eq!(run("touch a", true), None);
        assert_eq!(run("uma linha\noutra", false), None);
    }

    #[test]
    fn only_a_pasted_dictation_produces_a_sample() {
        use crate::diagnostics::Diagnostics;
        let diagnostics = Diagnostics::default();
        let start = Instant::now();
        let paste = start + Duration::from_millis(41);
        let end = paste + Duration::from_millis(7);
        let new = |mode| {
            Trace::start(
                mode,
                diagnostics.generation(),
                start,
                Duration::from_millis(11),
                &[0.5],
            )
        };
        assert!(new(Mode::Ask).is_none());
        assert!(new(Mode::Translate).is_none());
        let mut trace = new(Mode::Dictate).unwrap();
        assert!((trace.signal_db + 6.02).abs() < 0.01);
        trace.transcription = Duration::from_millis(20);
        for result in [Err(Error::Cancelled), Ok(Some("cartão".into()))] {
            assert!(trace.finish(&diagnostics, &result, paste, end).is_none());
        }
        assert!(trace.finish(&diagnostics, &Ok(None), paste, end).is_some());
        let data = serde_json::to_value(diagnostics.snapshot()).unwrap();
        assert_eq!(data["total"]["count"], 1);
        assert_eq!(data["total"]["median_ms"].as_f64(), Some(48.0));
        assert_eq!(data["paste"]["median_ms"].as_f64(), Some(7.0));
        assert_eq!(data["opening"]["median_ms"].as_f64(), Some(11.0));
        assert_eq!(data["transcription"]["median_ms"].as_f64(), Some(20.0));
        assert_eq!(data["review"]["count"], 0);
        diagnostics.clear();
        assert!(trace.finish(&diagnostics, &Ok(None), paste, end).is_none());
    }

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("prosa.db")).unwrap();
        (dir, store)
    }

    fn dictation(app: &str, raw: &str, cleanup: Option<Cleanup>) -> Entry {
        Entry {
            app: app.into(),
            raw: raw.into(),
            text: raw.into(),
            cleanup,
            ..Entry::new(Mode::Dictate, 0, 0)
        }
    }

    #[test]
    fn snippets_only_commit_after_a_confirmed_paste() {
        let (_dir, store) = store();
        let mut entry = Entry::new(Mode::Dictate, 1, 0);
        entry.raw = "Inserir meu atalho de texto assinatura.".into();
        assert!(crate::snippets::is_request(&entry.raw));
        assert!(!crate::snippets::is_request(
            "Uma frase comum com assinatura"
        ));
        entry.cleanup = Some(Cleanup::Verbatim);
        entry.id = store.insert(&entry, Retention::Forever).unwrap().unwrap();
        for refused in [Err(Error::Cancelled), Ok(Some("sem foco".into()))] {
            assert!(confirm_snippet(&mut entry, "privado".into(), refused).is_err());
            failed(&store, &mut entry, Error::Cancelled);
            assert!(store.get(entry.id).unwrap().unwrap().text.is_empty());
        }
        entry.status = Status::Ok;
        confirm_snippet(&mut entry, "privado".into(), Ok(None)).unwrap();
        save(&store, &entry).unwrap();
        assert_eq!(store.get(entry.id).unwrap().unwrap().text, "privado");
        assert!(!teaches(&Config::default(), &entry));
    }

    #[test]
    fn snippets_respect_mode_replay_literal_and_short_dictations() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("atalhos.json");
        std::fs::write(&file, r#"[{"name":"site","text":"https://example.test"}]"#).unwrap();
        let snippets = crate::snippets::Snippets::open(file);
        let target = Target::default();
        let raw = "Inserir meu atalho de texto site.";
        let check = |mode, cleanup, short_words, at| {
            let cfg = Config {
                cleanup,
                short_words,
                ..Default::default()
            };
            let ctx = Context {
                target: &target,
                cfg: &cfg,
                words: &[],
                style: "",
            };
            let mut entry = dictation("editor", raw, None);
            entry.mode = mode;
            local_snippet(&snippets, &entry, &ctx, at)
        };
        let at = Some(Instant::now());
        assert_eq!(
            check(Mode::Dictate, Cleanup::Light, 5, at),
            Some((0, "https://example.test".into()))
        );
        assert!(check(Mode::Dictate, Cleanup::Light, 6, at).is_none());
        assert!(check(Mode::Dictate, Cleanup::Verbatim, 0, at).is_none());
        assert!(check(Mode::Dictate, Cleanup::Full, 0, None).is_none());
        for mode in [Mode::Translate, Mode::Ask] {
            assert!(check(mode, Cleanup::Light, 0, at).is_none());
        }
    }

    fn audio_request<'a>(
        target: &'a Target,
        wav: &'a [u8],
        cancel: &'a AtomicBool,
        job: Option<u64>,
    ) -> Request<'a> {
        Request {
            wav: Some(wav),
            live: None,
            heard: true,
            target,
            selection: None,
            field: None,
            language: None,
            cancel,
            recorded_at: job.map(|_| Instant::now()),
            job,
        }
    }

    #[test]
    fn contextual_hints_reach_each_reader_and_stay_with_the_live_echo_filter() {
        use std::sync::mpsc::channel;
        let (_dir, store) = store();
        let cfg = Config::default();
        let cancel = AtomicBool::new(false);
        let mut old = dictation("editor", "", None);
        old.title = "Sicília — reunião privada".into();
        let target = Target {
            app: "editor".into(),
            title: "Sicília — reunião privada".into(),
            ..Target::default()
        };
        store.words_import("Sicília").unwrap();
        for _ in 0..2 {
            store.learn_correction("editor", "Tays", "Thaís").unwrap();
        }
        let globals: Vec<_> = (1..=120).rev().map(|i| format!("Termo{i}")).collect();
        let mut import = globals.clone();
        import.reverse();
        store.words_import(&import.join("\n")).unwrap();
        let contextual: Vec<_> = ["Sicília", "Thaís"]
            .map(String::from)
            .into_iter()
            .chain(globals.iter().cloned())
            .collect();
        let mut global = globals;
        global.extend(["Thaís".to_string(), "Sicília".to_string()]);

        for timely in [true, false] {
            let (send, receive) = channel();
            if timely {
                send.send(target.clone()).unwrap();
            }
            let expected = if timely { &contextual } else { &global };
            let live = LiveDictation::open(
                &store,
                cfg.clone(),
                || cfg.clone(),
                Some(receive),
                |_, words| {
                    assert_eq!(words, &expected[..100]);
                    Ok(words.to_vec())
                },
            )
            .unwrap();
            // O foco já é conhecido ao finalizar, mesmo que tenha chegado tarde.
            assert!(send.send(target.clone()).is_err());
            live.finish(|seen, echo| {
                assert_eq!(echo, seen);
                assert_eq!(echo, &expected[..100]);
                Ok("fala".to_owned())
            })
            .unwrap();
        }

        let replay = replay_target(&old);
        for (destination, job, mode, expected) in [
            (&target, Some(1), Mode::Dictate, &contextual),
            (&replay, None, Mode::Dictate, &contextual),
            (&target, Some(1), Mode::Ask, &global),
            (&target, Some(1), Mode::Translate, &global),
        ] {
            let mut request = audio_request(destination, b"wav", &cancel, job);
            let (_, raw) = request
                .recognize(&store, &cfg, mode, |req, is_replay| {
                    assert_eq!(is_replay, job.is_none());
                    assert_eq!(req.hints, expected);
                    assert_eq!(stt::clean_hints(req.hints), &expected[..100]);
                    Ok(stt::Recognition {
                        text: "fala".into(),
                        ..Default::default()
                    })
                })
                .unwrap();
            assert_eq!(raw.unwrap().text, "fala");
        }
    }

    #[test]
    #[ignore = "requer PROSA_TEST_MODEL apontando para o modelo Equilibrado (small-q8_0)"]
    fn contextual_dictionary_with_live_audio_and_history_replay() {
        use prosa_core::config::SttConfig;
        let (_dir, store) = store();
        let target = Target {
            app: "editor".into(),
            title: "Sicília — conversa particular".into(),
            ..Target::default()
        };
        let cfg = Config {
            stt: SttConfig {
                local_device: "cpu".into(),
                local_model_path: std::env::var("PROSA_TEST_MODEL").unwrap(),
                languages: vec!["pt-BR".into()],
                ..SttConfig::default()
            },
            ..Config::default()
        };
        let cancel = AtomicBool::new(false);
        let wav = include_bytes!("../../prosa-local/tests/audio/fala3.wav");
        for _ in 0..2 {
            app::save_corrections(
                &store,
                &cfg,
                &target.app,
                "viajei para a Sicilya no verão",
                "viajei para a Sicília no verão",
            );
        }
        store.words_import("Uber").unwrap();
        // Incluir no ensaio de voz uma grafia do projeto, junto à palavra
        // manual e à correção aprendida. O arquivo pode sumir após a prévia.
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("nome.ts"), "class Mediterrâneo {}").unwrap();
        let preview =
            prosa_core::project_words::scan(folder.path(), &store.project_known().unwrap())
                .unwrap();
        assert_eq!(preview.terms.len(), 1);
        drop(folder);
        store
            .project_import(&[preview.terms[0].word.clone()])
            .unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        send.send(target.clone()).unwrap();
        let live = LiveDictation::open(
            &store,
            cfg.clone(),
            || cfg.clone(),
            Some(receive),
            |cfg, words| {
                assert_eq!(words, ["Sicília", "Mediterrâneo", "Uber"]);
                Live::start(&cfg.stt, words, None, &cancel)
            },
        )
        .unwrap();
        let feeder = live.stream.feeder();
        for block in audio::decode_wav(wav).unwrap().chunks(320) {
            feeder.push(block);
        }
        drop(feeder);
        let mut streaming = audio_request(&target, wav, &cancel, Some(1));
        streaming.live = Some(thread::spawn(move || Some(live)));
        let mut old = dictation("editor", "", None);
        old.title.clone_from(&target.title);
        let replay = replay_target(&old);
        let full = audio_request(&target, wav, &cancel, Some(2));
        let retry = audio_request(&replay, wav, &cancel, None);
        for (i, mut r) in [streaming, full, retry].into_iter().enumerate() {
            let (v, raw) = r
                .recognize(&store, &cfg, Mode::Dictate, |req, is_replay| {
                    assert_ne!(i, 0, "o fluxo ao vivo não deve reler o WAV");
                    assert_eq!(is_replay, i == 2);
                    assert_eq!(req.hints, ["Sicília", "Mediterrâneo", "Uber"]);
                    transcribe_wav(&cfg, None, req, is_replay, &cancel)
                })
                .unwrap();
            assert_eq!(v.corrections, [("sicilya".into(), "Sicília".into())]);
            let raw = raw.unwrap().text;
            assert!(raw.contains("Sicília"), "{raw}");
            assert!(raw.contains("maior ilha do mar"), "{raw}");
        }
    }

    #[test]
    fn a_confirmed_correction_applies_to_the_recorded_misspelling_but_not_other_apps() {
        let (_dir, store) = store();
        let cfg = Config::default();
        let raw = "A Sicilya é a maior ilha do mar Mediterrâneo.";
        let correct = "A Sicília é a maior ilha do mar Mediterrâneo.";
        for _ in 0..2 {
            app::save_corrections(&store, &cfg, "editor", raw, correct);
        }
        for (app, expected) in [("editor", correct), ("chat", raw)] {
            let target = Target {
                app: app.into(),
                ..Target::default()
            };
            let v = vocabulary(&store, &cfg, Some(&target));
            let ctx = Context {
                cfg: &cfg,
                target: &target,
                words: &v.words,
                style: "",
            };
            let mut entry = dictation(app, raw, None);
            let out = dictate(&mut entry, &ctx, &v.corrections, |prompt| {
                assert!(prompt.user.contains(expected));
                Ok(expected.into())
            })
            .unwrap();
            assert_eq!(out, expected);
            assert_eq!(entry.raw, raw);
        }
    }

    #[test]
    fn vocabulary_respects_context_and_new_privacy_settings() {
        use prosa_core::store::WordSource;
        let (_dir, store) = store();
        let target = Target {
            app: "editor".into(),
            title: "Sicília — reunião privada".into(),
            ..Target::default()
        };
        store.word_add("Sicília", WordSource::Manual).unwrap();
        for _ in 0..2 {
            store.learn_correction("editor", "Tays", "Thaís").unwrap();
        }
        store.word_add("Outro", WordSource::Manual).unwrap();
        let mut cfg = Config::default();
        let words = vocabulary(&store, &cfg, Some(&target));
        assert_eq!(words.words, ["Sicília", "Thaís", "Outro"]);
        assert_eq!(words.corrections.len(), 1);
        assert_eq!(
            vocabulary(&store, &cfg, None).words,
            ["Outro", "Thaís", "Sicília"]
        );
        cfg.send_app_context = false;
        assert_eq!(
            vocabulary(&store, &cfg, Some(&target)).words,
            ["Thaís", "Outro", "Sicília"]
        );
        for now in [
            Config {
                learn_words: false,
                ..cfg.clone()
            },
            Config {
                retention: Retention::Never,
                ..cfg.clone()
            },
        ] {
            let effective = finish_config(cfg.clone(), &now, "editor");
            let v = vocabulary(&store, &effective, Some(&target));
            assert!(v.corrections.is_empty());
            assert_eq!(v.words[0], "Outro");
        }
    }

    #[test]
    fn developer_mode_formats_live_and_repeated_dictation_without_review_or_style_learning() {
        let (_dir, store) = store();
        let cfg = Config {
            developer_mode: true,
            short_words: 0,
            ..Config::default()
        };
        let cancel = AtomicBool::new(false);
        let target = Target {
            app: "editor".into(),
            ..Target::default()
        };
        store.words_import("ProSa2").unwrap();
        for (raw, expected) in [
            ("Código camel, case, nome do cliente.", "nomeDoCliente"),
            ("Código biblioteca prosa2", "ProSa2"),
            ("Código URL exemplo ponto com", "https://exemplo.com"),
            ("Código símbolo zeta.", "Código símbolo zeta."),
            (
                "Código URL… exemplo ponto com barra interno.",
                "https://exemplo.com/interno",
            ),
            (
                "Código URL. exemplo ponto com barra interno.",
                "https://exemplo.com/interno",
            ),
            (
                "Código camel case nome código símbolo seta",
                "Código camel case nome código símbolo seta",
            ),
        ] {
            let mut entry = dictation(&target.app, "", None);
            for step in 0..3 {
                let replay = replay_target(&entry);
                let dest = if step == 0 { &target } else { &replay };
                let mut req = audio_request(dest, b"audio", &cancel, (step == 0).then_some(1));
                if step == 2 {
                    req.wav = None;
                }
                let (hints, spoken) = req
                    .recognize(&store, &cfg, Mode::Dictate, |_, retry| {
                        assert_eq!(retry, step == 1);
                        Ok(stt::Recognition {
                            text: raw.to_owned(),
                            ..Default::default()
                        })
                    })
                    .unwrap();
                if let Some(spoken) = spoken {
                    entry.raw = spoken.text;
                }
                let ctx = Context {
                    target: dest,
                    words: &hints.words,
                    style: "Formal",
                    cfg: &cfg,
                };
                entry.text = dictate(
                    &mut entry,
                    &ctx,
                    &[("cliente".into(), "pessoa".into())],
                    |_| panic!("chamou a IA"),
                )
                .unwrap();
                entry.status = Status::Ok;
                assert_eq!(entry.text, expected);
                assert_eq!(entry.raw, raw);
                assert_eq!(entry.cleanup, Some(Cleanup::Verbatim));
                assert!(!teaches(&cfg, &entry));
                if step == 0 {
                    entry.id = store.insert(&entry, Retention::Forever).unwrap().unwrap();
                } else {
                    assert!(store.update(&entry).unwrap());
                }
                entry = store.get(entry.id).unwrap().unwrap();
                assert_eq!((&*entry.raw, &*entry.text), (raw, expected));
            }
        }
    }

    #[test]
    fn developer_mode_respects_verbatim_short_limits_and_changes_during_recording() {
        use prosa_core::config::AppRule;
        let target = Target {
            app: "editor".into(),
            ..Target::default()
        };
        let raw = "código camel case nome do cliente";
        let cfg = Config {
            developer_mode: true,
            ..Config::default()
        };
        let off = Config::default();
        let literal = Config {
            cleanup: Cleanup::Verbatim,
            ..cfg.clone()
        };
        let per_app = Config {
            app_rules: vec![AppRule {
                app: "editor".into(),
                cleanup: Some(Cleanup::Verbatim),
                tone: prosa_core::config::Tone::Auto,
                note: String::new(),
            }],
            ..cfg.clone()
        };
        for (settings, input, expected) in [
            (cfg.clone(), raw, "nomeDoCliente"),
            (cfg.clone(), "código símbolo seta", "código símbolo seta"),
            (
                Config {
                    short_words: 6,
                    ..cfg.clone()
                },
                raw,
                raw,
            ),
            (literal, raw, raw),
            (per_app, raw, raw),
            (finish_config(cfg.clone(), &off, "editor"), raw, raw),
            (finish_config(off.clone(), &cfg, "editor"), raw, raw),
        ] {
            let mut entry = dictation("editor", input, None);
            let ctx = Context {
                target: &target,
                words: &[],
                style: "",
                cfg: &settings,
            };
            assert_eq!(
                dictate(&mut entry, &ctx, &[], |_| panic!("revisão indevida")).unwrap(),
                expected
            );
            assert_eq!(entry.raw, input);
        }
        for (settings, input) in [
            (&off, raw),
            (&cfg, "Hoje escrevi código para a minha equipe"),
        ] {
            let ctx = Context {
                target: &target,
                words: &[],
                style: "",
                cfg: settings,
            };
            let mut entry = dictation("editor", input, None);
            let mut called = false;
            dictate(&mut entry, &ctx, &[], |_| {
                called = true;
                Ok(input.into())
            })
            .unwrap();
            assert!(called);
        }
    }

    #[test]
    fn dictionary_case_only_refines_unchanged_reviewed_prose() {
        let raw = "Confira o banco postgreSQL.";
        let expected = "Confira o banco PostgreSQL.";
        let target = Target::default();
        let words = ["PostgreSQL".into()];
        for cleanup in [Cleanup::Light, Cleanup::Full, Cleanup::Verbatim] {
            for short_words in [0, 5] {
                let cfg = Config {
                    short_words,
                    cleanup,
                    ..Config::default()
                };
                let ctx = Context {
                    cfg: &cfg,
                    target: &target,
                    words: &words,
                    style: "",
                };
                let mut entry = dictation("", raw, None);
                let reviewed = short_words == 0 && cleanup != Cleanup::Verbatim;
                let out = dictate(&mut entry, &ctx, &[], |prompt| {
                    assert!(reviewed && prompt.user.contains(raw));
                    Ok(raw.into())
                })
                .unwrap();
                assert_eq!(entry.raw, raw);
                assert_eq!(out, if reviewed { expected } else { raw });
            }
        }
    }

    #[test]
    fn full_review_protects_spoken_percentages_and_honors_edits_with_default_limits() {
        let cfg = Config::default();
        let ctx = Context {
            cfg: &cfg,
            target: &Target::default(),
            words: &["PostgreSQL".into()],
            style: "",
        };
        let raw = "O custo do postgreSQL caiu vinte e sete por cento.";
        for (reply, expected) in [
            (raw, "O custo do PostgreSQL caiu vinte e sete por cento."),
            (
                "O custo do PostgreSQL caiu 27%.",
                "O custo do PostgreSQL caiu 27%.",
            ),
            (
                "O custo do postgresql caiu 27%.",
                "O custo do postgresql caiu 27%.",
            ),
            ("O custo do PostgreSQL caiu 37%.", raw),
        ] {
            let mut entry = dictation("", raw, None);
            let out = dictate(&mut entry, &ctx, &[], |_| Ok(reply.into())).unwrap();
            assert_eq!(entry.raw, raw);
            assert_eq!(out, expected);
            assert_eq!(entry.cleanup == Some(Cleanup::Verbatim), expected == raw);
        }
    }

    #[test]
    fn verified_dictation_preserves_raw_and_rejects_changed_data() {
        let (_dir, store) = store();
        let target = Target {
            app: "editor".into(),
            ..Target::default()
        };
        let cfg = Config {
            short_words: 0,
            cleanup: Cleanup::Full,
            ..Config::default()
        };
        let raw = "fale com a Tays sobre AB-0017 em 12/03 por R$ 10,50";
        for _ in 0..2 {
            crate::app::save_corrections(
                &store,
                &cfg,
                "editor",
                "Fale com a Tays amanhã cedo",
                "Fale com a Thaís amanhã cedo",
            );
        }
        let v = vocabulary(&store, &cfg, Some(&target));
        let ctx = Context {
            cfg: &cfg,
            target: &target,
            words: &v.words,
            style: "",
        };
        let expected = "Fale com a Thaís sobre AB-0017 em 12/03 por R$ 10,50.";
        for reply in [
            expected.to_string(),
            expected.replace("Thaís", "Taís"),
            expected.replace("0017", "017"),
            expected.replace("12/03", "03/12"),
            expected.replace("10,50", "1050"),
        ] {
            let mut entry = dictation("editor", raw, Some(Cleanup::Full));
            let out = dictate(&mut entry, &ctx, &v.corrections, |prompt| {
                assert!(prompt.user.contains("fale com a Thaís sobre AB-0017"));
                assert!(!prompt.user.contains("Tays"));
                Ok(reply.clone())
            })
            .unwrap();
            assert_eq!(entry.raw, raw);
            if reply == expected {
                assert_eq!(out, expected);
                assert_eq!(entry.cleanup, Some(Cleanup::Full));
            } else {
                assert_eq!(out, raw);
                assert_eq!(entry.cleanup, Some(Cleanup::Verbatim));
            }
        }
    }

    #[test]
    fn reviewed_codes_and_percentages_only_reach_output_with_the_original_values() {
        let target = Target::default();
        let raw = "confira o código zero sete e a taxa de 10 %";
        for cleanup in [Cleanup::Light, Cleanup::Full] {
            let cfg = Config {
                short_words: 0,
                cleanup,
                ..Config::default()
            };
            let ctx = Context {
                cfg: &cfg,
                target: &target,
                words: &[],
                style: "",
            };
            for (reply, accept) in [
                ("Confira o código zero sete e a taxa de 10%.", true),
                (
                    "Confira o código 07 e a taxa de 10%.",
                    cleanup == Cleanup::Full,
                ),
                ("Confira o código zero oito e a taxa de 10 %.", false),
                ("Confira o código zero sete e a taxa de 10.", false),
            ] {
                let mut entry = dictation("editor", raw, Some(cleanup));
                let mut called = false;
                let result = dictate(&mut entry, &ctx, &[], |_| {
                    called = true;
                    Ok(reply.to_owned())
                })
                .unwrap();
                assert!(called);
                assert_eq!(entry.raw, raw);
                assert_eq!(result, if accept { reply } else { raw });
                assert_eq!(
                    entry.cleanup,
                    Some(if accept { cleanup } else { Cleanup::Verbatim })
                );
            }
        }
    }

    #[test]
    fn ready_sentence_skips_only_an_opted_in_light_review() {
        use prosa_core::config::AppRule;
        let target = Target {
            app: "editor".into(),
            ..Default::default()
        };
        let mut cfg = Config {
            cleanup: Cleanup::Light,
            short_words: 0,
            ..Config::default()
        };
        let run =
            |cfg: &Config, raw: &str, style: &str, pairs: &[(String, String)], expected: bool| {
                let ctx = Context {
                    cfg,
                    target: &target,
                    words: &[],
                    style,
                };
                let mut entry = dictation("editor", raw, None);
                let mut called = false;
                dictate(&mut entry, &ctx, pairs, |_| {
                    called = true;
                    Ok(raw.to_string())
                })
                .unwrap();
                assert_eq!(called, expected, "{raw}");
                assert_eq!(entry.raw, raw);
                assert_eq!(
                    entry.cleanup,
                    Some(if expected {
                        cfg.cleanup_for("editor")
                    } else {
                        Cleanup::Verbatim
                    })
                );
            };
        let ready = "Vamos encaminhar o relatório para a equipe.";
        run(&cfg, ready, "", &[], true);
        cfg.skip_ready = true;
        run(&cfg, ready, "", &[], false);
        run(&cfg, ready, "Nota do estilo", &[], true);
        run(
            &cfg,
            "Vou falar com Alen.",
            "",
            &[("alen".into(), "Alan".into())],
            true,
        );
        for text in [
            "Não tem ponto",
            "Está em 15 dias.",
            "A reunião será daqui a três dias.",
            "Escreva o título todo em maiúsculas.",
            "Coloque todo o texto em caixa alta.",
            "Prefiro caixa baixa.",
            "Separe por linhas.",
            "Ponha a frase entre parênteses.",
            "Make the text upper case.",
            "Pon el texto en letras mayúsculas.",
            "Precisamos de quarenta caixas.",
            "The meeting starts at five.",
            "Use uppercase letters.",
            "Llegamos en veinte minutos.",
            "Escribe en mayúsculas.",
            "Amanhã digo hoje.",
            "Amanhã quero dizer hoje.",
            "Amanhã não hoje.",
            "Escreva em negrito.",
            "First apples second oranges.",
            "Please scratch that.",
            "Mañana corrijo hoy.",
            "Primeira linha. Segunda linha.",
            "Abra um novo parágrafo.",
            "I mean tomorrow.",
            "Quiero decir ahora.",
            "Esse esse texto repetiu.",
        ] {
            run(&cfg, text, "", &[], true);
        }
        cfg.cleanup = Cleanup::Full;
        run(&cfg, ready, "", &[], true);
        cfg.cleanup = Cleanup::Light;
        cfg.app_rules.push(AppRule {
            app: "editor".into(),
            cleanup: None,
            tone: Default::default(),
            note: "Revisar".into(),
        });
        run(&cfg, ready, "", &[], true);
    }

    #[test]
    fn literal_and_short_dictations_never_apply_pairs_or_call_ai() {
        let raw = "Fale com Tays";
        let target = Target::default();
        let pairs = [("tays".into(), "Thaís".into())];
        for (cleanup, short_words) in [(Cleanup::Light, 3), (Cleanup::Verbatim, 0)] {
            let cfg = Config {
                cleanup,
                short_words,
                ..Config::default()
            };
            let ctx = Context {
                cfg: &cfg,
                target: &target,
                words: &[],
                style: "",
            };
            let mut entry = dictation("", raw, Some(cleanup));
            let out = dictate(&mut entry, &ctx, &pairs, |_| panic!("revisão indevida")).unwrap();
            assert_eq!(out, raw);
            assert_eq!(entry.cleanup, Some(Cleanup::Verbatim));
        }
    }

    #[test]
    fn literal_dictations_never_teach_the_style() {
        let (_dir, store) = store();
        for (app, raw, cleanup) in [
            ("slack", "fala revisada", Some(Cleanup::Full)),
            ("slack", "segredo literal", Some(Cleanup::Verbatim)),
            ("slack", "segredo antigo", None),
            (
                "slack",
                "Inserir meu atalho de testa assinatura.",
                Some(Cleanup::Full),
            ),
            (
                "discord",
                "segredo de app agora literal",
                Some(Cleanup::Light),
            ),
            ("code", "outro tipo de app", Some(Cleanup::Full)),
        ] {
            let entry = dictation(app, raw, cleanup);
            store.insert(&entry, Retention::Forever).unwrap();
        }
        let mut cfg = Config {
            app_rules: vec![prosa_core::config::AppRule {
                app: "discord".into(),
                cleanup: Some(Cleanup::Verbatim),
                tone: Default::default(),
                note: String::new(),
            }],
            ..Default::default()
        };
        let of = category(&dictation("slack", "", None));
        assert_eq!(of, category(&dictation("discord", "", None)));
        let batch = style_samples(&store, &cfg, of).unwrap();
        assert_eq!(batch.samples.len(), 1);
        assert_eq!(batch.samples[0].raw, "fala revisada");
        assert_eq!(style_remaining(&store, &cfg).unwrap()[of], STYLE_MIN - 1);
        assert!(!teaches(
            &cfg,
            &dictation("slack", "a", Some(Cleanup::Verbatim))
        ));
        assert!(!teaches(
            &cfg,
            &dictation("discord", "a", Some(Cleanup::Full))
        ));
        cfg.cleanup = Cleanup::Verbatim;
        assert!(style_samples(&store, &cfg, of).unwrap().samples.is_empty());
        assert_eq!(style_remaining(&store, &cfg).unwrap()[of], STYLE_MIN);
    }

    #[test]
    fn style_counts_new_reviews_of_each_category_even_after_reopening() {
        let (dir, store) = store();
        let cfg = Config::default();
        let add = |store: &Store, app, cleanup| {
            store
                .insert(&dictation(app, "oi", Some(cleanup)), Retention::Forever)
                .unwrap()
                .unwrap()
        };
        for _ in 0..4 {
            add(&store, "slack", Cleanup::Light);
            add(&store, "mail", Cleanup::Full);
            add(&store, "slack", Cleanup::Verbatim);
        }
        let remaining = style_remaining(&store, &cfg).unwrap();
        assert_eq!((remaining["chat"], remaining["email"]), (1, 1));
        let last = add(&store, "discord", Cleanup::Full);
        assert_eq!(last, 13);
        let batch = style_samples(&store, &cfg, "chat").unwrap();
        assert_eq!(batch.remaining(), 0);
        assert_eq!(batch.samples[0].id, last);
        // Uma falha na análise não consome os ditados.
        assert_eq!(style_remaining(&store, &cfg).unwrap()["chat"], 0);
        store.style_set("chat", "Breve.", last).unwrap();
        store.delete(&[last]).unwrap();
        drop(store);
        let store = Store::open(&dir.path().join("prosa.db")).unwrap();
        // Mesmo fora dos 200 ditados mais recentes, os quatro e-mails ainda contam.
        for _ in 0..201 {
            add(&store, "code", Cleanup::Full);
        }
        add(&store, "mail", Cleanup::Light);
        for _ in 0..9 {
            add(&store, "slack", Cleanup::Full);
        }
        let remaining = style_remaining(&store, &cfg).unwrap();
        assert_eq!((remaining["chat"], remaining["email"]), (1, 0));
        add(&store, "slack", Cleanup::Full);
        let batch = style_samples(&store, &cfg, "chat").unwrap();
        assert_eq!(batch.remaining(), 0);
        assert_eq!(batch.current, "Breve.");
        assert_eq!(batch.samples.len(), 10);
        assert!(batch.samples.iter().all(|e| e.id > last));
    }

    #[test]
    fn a_dictation_cancelled_at_the_paste_is_not_counted() {
        let (_dir, store) = store();
        let sessions = || store.stats(0, 45).unwrap().sessions;
        for retention in [Retention::Never, Retention::Forever] {
            let before = sessions();
            let mut entry = dictation("slack", "oi", Some(Cleanup::Full));
            if retention == Retention::Forever {
                entry.id = store.insert(&entry, retention).unwrap().unwrap();
            }
            failed(&store, &mut entry, Error::Cancelled);
            count(&store, &entry, retention).unwrap();
            assert_eq!(sessions(), before, "{retention:?}");
        }
        let entry = dictation("slack", "oi", Some(Cleanup::Full));
        count(&store, &entry, Retention::Never).unwrap();
        assert_eq!(sessions(), 1);
        count(&store, &entry, Retention::Forever).unwrap();
        assert_eq!(sessions(), 1);
    }

    #[test]
    fn only_kept_audio_and_known_selections_can_be_repeated() {
        let mut e = Entry::new(Mode::Ask, 0, 0);
        assert!(asked_about(&e).is_err());
        e.selection = Some(String::new());
        assert!(matches!(asked_about(&e), Ok(None)));
        e.selection = Some("trecho".into());
        assert!(matches!(asked_about(&e), Ok(Some("trecho"))));
        assert!(matches!(
            asked_about(&Entry::new(Mode::Dictate, 0, 0)),
            Ok(None)
        ));

        e.audio = Some("1.wav".into());
        assert_eq!(repeatable(&e), None); // retenção "nunca": sem linha no banco
        e.id = 7;
        assert_eq!(repeatable(&e), Some(7));
        e.raw = "Editar texto, desfazer".into();
        assert_eq!(repeatable(&e), None);
        e.mode = Mode::Dictate;
        assert_eq!(repeatable(&e), Some(7));
        e.raw = "Inserir meu atalho de texto assinatura".into();
        assert_eq!(repeatable(&e), None);
        e.raw = "Inserir meu atalho de testa assinatura.".into();
        assert!(local_command(&e));
        assert_eq!(repeatable(&e), None);
        e.raw = "Vou inserir meu atalho de texto assinatura.".into();
        assert_eq!(repeatable(&e), Some(7));
        e.raw.clear();
        e.audio = None;
        assert_eq!(repeatable(&e), None);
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
