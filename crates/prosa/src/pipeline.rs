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
    platform::{Delivery, Platform, Target},
    session::Mode,
    store::{Entry, Status, Store, WordFilter},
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
    pub live: Option<JoinHandle<Option<Live>>>,
}

/// O que estava na tela quando a gravação começou.
#[derive(Default)]
pub struct Sensed {
    pub target: Target,
    pub selection: Option<String>,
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
    Write(String),
    Show(String),
    Visit(String),
}

struct Spoken {
    cfg: Config,
    reservation: Option<Arc<local::Reservation>>,
    take: Take,
    gain: f32,
    live: Option<JoinHandle<Option<Live>>>,
    entry: Entry,
    language: Option<String>,
    target: Target,
    selection: Option<String>,
}

fn words(app: &App) -> Vec<String> {
    let words = app.store.words(WordFilter::All, "").unwrap_or_default();
    words.into_iter().map(|w| w.word).collect()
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
) -> Option<JoinHandle<Option<Live>>> {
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
        match Live::start(&cfg.stt, &words(&app), partial, &cancel) {
            Ok(live) if !cancel.load(Ordering::Relaxed) => {
                tap.attach(live.feeder(), gain);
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
    let Sensed { target, selection } = recording.sensed.join().unwrap_or_default();
    let created_at = app::now_ms() - elapsed.as_millis() as i64;
    let entry = Entry {
        app: target.app.clone(),
        title: target.title.clone(),
        duration_ms: elapsed.as_millis() as u32,
        selection: (recording.mode == Mode::Ask).then(|| selection.clone().unwrap_or_default()),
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
    if now.cleanup_for(app) == Cleanup::Verbatim {
        cfg.cleanup = Cleanup::Verbatim;
        cfg.app_rules.iter_mut().for_each(|r| r.cleanup = None);
    }
    if cfg.retention != Retention::Never {
        cfg.retention = now.retention;
    }
    cfg.learn_style &= now.learn_style;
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
fn repeatable(entry: &Entry) -> Option<i64> {
    (entry.id > 0 && entry.audio.is_some()).then_some(entry.id)
}

/// `kept` recebe o item já guardado com áudio, para o caso de um pânico daqui em diante.
pub fn run(
    app: &Arc<App>,
    recording: Recording,
    job: u64,
    cancel: &AtomicBool,
    kept: &AtomicI64,
) -> After {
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
    } = stop(app, recording, true);
    let Take {
        samples,
        lost,
        refused,
    } = take;
    let place = app::text_place(&cfg, entry.mode, &target.app);
    app.send(Msg::TextPlace(job, place));
    let speech = audio::speech(&samples, cfg.whisper_boost);
    let mut heard = true;
    if cfg.whisper_boost && speech.is_some() {
        let wanted = audio::missing_gain(&samples);
        app.set_gain(wanted);
        heard = suits(gain, wanted);
    }
    let wav = audio::encode_wav(speech.as_deref().unwrap_or(&samples));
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
                language: language.as_deref(),
                cancel,
                job: Some(job),
            },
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

    // O texto fica guardado antes de qualquer tentativa de inserir.
    entry.status = Status::Ok;
    let gap = incomplete(lost);
    entry.error.clone_from(&gap);
    stored = stored.and(save(&app.store, &entry));
    let after = deliver(app, &cfg, &mut entry, target, selection, outcome, cancel);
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
    target: Target,
    selection: Option<String>,
    outcome: Outcome,
    cancel: &AtomicBool,
) -> After {
    // Guardar pode ter demorado; aqui ainda dá para não abrir nem colar nada.
    if cancel.load(Ordering::Relaxed) {
        return failed(&app.store, entry, Error::Cancelled);
    }
    match outcome {
        Outcome::Write(text) => {
            let refused = match paste(&*app.platform, cfg, &target, &text, cancel) {
                Ok(refused) => refused,
                Err(e) => return failed(&app.store, entry, e),
            };
            let Some(why) = refused else {
                if cfg.learn_words && app.config().learn_words {
                    app.watch_corrections(target, text);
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
) -> Result<Option<String>> {
    if target.editable == Some(false) {
        return Ok(Some(
            t!("O cursor não estava num campo que aceite texto").into(),
        ));
    }
    if text::needs_card(text, target, cfg) {
        return Ok(Some(text_in_use(MANY_LINES).into()));
    }
    match platform.insert(target, text, cancel) {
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
    /// `None` reaproveita a transcrição que já está no item.
    wav: Option<&'a [u8]>,
    /// A transcrição que acompanhou a gravação.
    live: Option<JoinHandle<Option<Live>>>,
    /// Ela recebeu a voz num volume bom. Se não, vale reler o áudio já amplificado.
    heard: bool,
    target: &'a Target,
    selection: Option<&'a str>,
    language: Option<&'a str>,
    cancel: &'a AtomicBool,
    /// Gravação em andamento, para a faixa dizer quando o provedor está pesquisando.
    job: Option<u64>,
}

/// O volume que a transcrição ao vivo recebeu serviu? Muito abaixo do bom, o motor toma a voz por
/// ruído e perde palavras; muito acima, o som distorce.
fn suits(used: f32, wanted: f32) -> bool {
    (0.3..=4.0).contains(&(wanted / used))
}

/// Só uma falha do motor justifica reler o áudio inteiro.
fn transcript(
    live: Option<Result<String>>,
    cancel: &AtomicBool,
    whole: impl FnOnce() -> Result<String>,
) -> Result<String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    match live {
        Some(Err(e @ (Error::Cancelled | Error::NoSpeech))) => Err(e),
        Some(Ok(text)) => Ok(text),
        _ => whole(),
    }
}

/// Preenche `raw` e `text` do item e diz o que fazer com o texto.
fn compose(app: &Arc<App>, cfg: &Config, entry: &mut Entry, mut r: Request) -> Result<Outcome> {
    let words = words(app);
    entry.cleanup = (entry.mode == Mode::Dictate).then(|| cfg.cleanup_for(&r.target.app));
    if let Some(wav) = r.wav {
        let request = stt::Request {
            wav,
            hints: &words,
            languages: &cfg.stt.languages,
        };
        let key = app.stt_key(&cfg.stt)?;
        let live = if let Some(worker) = r.live.take() {
            while !worker.is_finished() {
                if r.cancel.load(Ordering::Relaxed) {
                    return Err(Error::Cancelled);
                }
                thread::sleep(Duration::from_millis(10));
            }
            worker.join().ok().flatten()
        } else {
            None
        };
        let ready = live
            .filter(|_| r.heard)
            .map(|l| stt::finish_live(l, &words, r.cancel));
        entry.raw = transcript(ready, r.cancel, || {
            if r.job.is_none() {
                stt::retranscribe(&cfg.stt, key.as_deref(), &request, r.cancel)
            } else {
                stt::transcribe(&cfg.stt, key.as_deref(), &request, r.cancel)
            }
        })?;
        if r.job.is_some() {
            save(&app.store, entry)?;
        }
    }
    if r.cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    // Transcrever pode ter demorado: o que a pessoa restringiu nesse meio-tempo já vale.
    let cfg = &finish_config(cfg.clone(), &app.config(), &r.target.app);
    if entry.mode == Mode::Dictate {
        entry.cleanup = Some(cfg.cleanup_for(&r.target.app));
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
        // O limite também vale ao repetir pelo Histórico.
        Mode::Dictate
            if entry.cleanup != Some(Cleanup::Verbatim)
                && text::ready_as_spoken(&entry.raw, &ctx) =>
        {
            // Sem revisão, também não serve para a IA aprender o estilo.
            entry.cleanup = Some(Cleanup::Verbatim);
            Outcome::Write(text::as_spoken(&entry.raw, cfg))
        }
        Mode::Dictate => Outcome::Write(match text::dictate_prompt(&entry.raw, &ctx) {
            Some(prompt) => text::tidy(&think(app, cfg, &prompt, &r)?.text, cfg),
            None => text::clean(entry.raw.trim()),
        }),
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
    let (Outcome::Write(text) | Outcome::Show(text) | Outcome::Visit(text)) = &outcome;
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

/// Refaz um item do histórico com o mesmo áudio e as preferências de agora. Não insere nada.
pub fn retry(app: &Arc<App>, id: i64) -> Result<Entry> {
    let gone = || Error::Storage(t!("o item não existe mais").into());
    let _busy = app.claim(id)?;
    let old = app.store.get(id)?.ok_or_else(gone)?;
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
    let target = Target {
        app: old.app.clone(),
        title: old.title.clone(),
        ..Default::default()
    };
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
            transcript(Some(Ok("pronto".into())), &cancel, || unreachable!()).unwrap(),
            "pronto"
        );
        for e in [Error::NoSpeech, Error::Cancelled] {
            assert!(transcript(Some(Err(e)), &cancel, || unreachable!()).is_err());
        }
        cancel.store(true, Ordering::Relaxed);
        assert!(matches!(
            transcript(Some(Err(Error::Internal)), &cancel, || unreachable!()),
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
        fn insert(&self, _: &Target, _: &str, cancel: &AtomicBool) -> Result<Delivery> {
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
            paste(&fake, &cfg, &target, text, &AtomicBool::new(false)).unwrap()
        };
        assert_eq!(run("touch a\necho ok", true).as_deref(), Some(MANY_LINES));
        assert_eq!(run("touch a", true), None);
        assert_eq!(run("uma linha\noutra", false), None);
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
    fn literal_dictations_never_teach_the_style() {
        let (_dir, store) = store();
        for (app, raw, cleanup) in [
            ("slack", "fala revisada", Some(Cleanup::Full)),
            ("slack", "segredo literal", Some(Cleanup::Verbatim)),
            ("slack", "segredo antigo", None),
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
