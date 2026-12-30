//! Bancada do estudo do tinyasr: o mesmo áudio para o Whisper do Prosa e para o tinyasr.
//!
//!     bancada arquivo [opções] AUDIO.wav ...   cada WAV inteiro, um por vez: texto e velocidade
//!     bancada ditado  [opções] AUDIO.wav ...   cada WAV falado em tempo real: do fim da fala ao texto
//!     bancada aovivo  [opções] AUDIO.wav       um WAV longo em tempo real, pelo caminho do Assistente
//!     bancada idioma  [opções] AUDIO.wav ...   detecção de idioma do tinylid
//!     bancada longo   [opções] AUDIO.wav       o mesmo WAV várias vezes seguidas na sessão ao vivo do
//!                                              tinyasr, sem esperar o relógio: memória em sessão longa
//!
//! Comuns: `--motor whisper|tinyasr` · `--modelo ARQUIVO` · `--idioma pt` · `--saida ARQUIVO.jsonl` ·
//! `--lista ARQUIVO` (um WAV por linha) · `--palavras "Kauê, Hyprland"` · `--threads N`
//!
//! Whisper: `--aparelho auto|cpu|ID` · no `aovivo`, `--reuniao` usa a janela de reunião e
//! `--legendas` a prévia a cada 0,9 s (a do app com tradução local).
//!
//! tinyasr: `--vad silero_vad.onnx` · `--feixe N` (4) · `--economico` (`low_cpu`) ·
//! `--sem-contexto` ignora `--palavras` · `--reforco N` é o bônus por token das palavras (zero usa o
//! padrão da biblioteca, 1,3) · no `longo`, `--voltas N` (10) e `--pistas N` (1) sessões ao mesmo
//! tempo sobre o mesmo modelo
//!
//! idioma: `--lid tinylid.bin` · `--vad` · `--candidatos pt,en,es` · `--segundos 5`
//!
//! O áudio é WAV PCM de 16 bits, 16 kHz, mono. Cada medida sai em uma linha JSON, e a última linha
//! é o resumo da rodada. O tempo de CPU conta todas as threads do processo, não o que a placa de
//! vídeo trabalhou.
use prosa_local::{window::Window, DeviceChoice, Dictation, Engine, OnPartial, Options};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Write,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tinyasr::{Event, Word};

const RATE: usize = 16_000;
const BLOCK: usize = RATE / 50;

struct Args {
    mode: String,
    files: Vec<String>,
    options: Vec<(String, String)>,
}

const FLAGS: [&str; 4] = ["reuniao", "legendas", "economico", "sem-contexto"];

impl Args {
    fn read() -> Self {
        let mut args = env::args().skip(1);
        let mode = args.next().unwrap_or_default();
        let (mut files, mut options) = (vec![], vec![]);
        while let Some(arg) = args.next() {
            match arg.strip_prefix("--") {
                Some(name) if FLAGS.contains(&name) => options.push((name.into(), String::new())),
                Some(name) => options.push((name.into(), args.next().unwrap_or_default())),
                None => files.push(arg),
            }
        }
        let mut out = Self {
            mode,
            files,
            options,
        };
        if let Some(list) = out.get("lista") {
            let text = fs::read_to_string(list).unwrap_or_else(|e| panic!("{list}: {e}"));
            let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
            out.files.extend(lines.map(str::to_owned));
        }
        out
    }

    fn get(&self, name: &str) -> Option<&str> {
        let found = self.options.iter().find(|o| o.0 == name);
        found.map(|o| o.1.as_str())
    }

    fn need(&self, name: &str) -> &str {
        self.get(name)
            .unwrap_or_else(|| panic!("falta --{name}; veja o começo de src/main.rs"))
    }

    fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    fn number(&self, name: &str, default: usize) -> usize {
        self.get(name)
            .map_or(default, |v| v.parse().expect("número"))
    }

    fn list(&self, name: &str) -> Vec<String> {
        let list = self.get(name).unwrap_or_default().split(',');
        list.map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

/// Aceita os blocos extras que o ffmpeg escreve antes do áudio.
fn read_wav(path: &str) -> Vec<f32> {
    let wav = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let number = |at: usize| u32::from_le_bytes(wav[at..at + 4].try_into().unwrap()) as usize;
    assert!(
        wav.len() > 44 && &wav[..4] == b"RIFF" && &wav[8..12] == b"WAVE",
        "{path}: não é WAV"
    );
    let (mut at, mut format) = (12, false);
    while at + 8 <= wav.len() {
        let size = number(at + 4).min(wav.len() - at - 8);
        let body = &wav[at + 8..at + 8 + size];
        match &wav[at..at + 4] {
            b"fmt " => {
                let field = |i: usize| u16::from_le_bytes([body[i], body[i + 1]]);
                let rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                format = field(0) == 1 && field(2) == 1 && rate == RATE as u32 && field(14) == 16;
            }
            b"data" => {
                assert!(format, "{path}: preciso de WAV de 16 kHz, mono, 16 bits");
                let samples = body.chunks_exact(2);
                return samples
                    .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0)
                    .collect();
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    panic!("{path}: WAV sem áudio")
}

/// Até a última palavra: o último décimo de segundo com volume de fala.
fn until_last_word(pcm: &[f32]) -> &[f32] {
    let level = |w: &[f32]| (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt();
    let levels: Vec<f32> = pcm.chunks(BLOCK).map(level).collect();
    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    let voice = sorted[(sorted.len() - 1) * 95 / 100] * 0.08;
    let last = levels
        .windows(3)
        .rposition(|w| w.iter().all(|&l| l >= voice));
    &pcm[..last.map_or(pcm.len(), |i| ((i + 3) * BLOCK).min(pcm.len()))]
}

/// Memória do processo agora e no pico, em MB. No Apple Silicon conta a que a placa usa.
#[cfg(target_os = "macos")]
fn memory() -> (f64, f64) {
    // SAFETY: a estrutura é a que a chamada pede, e só é lida depois de preenchida.
    unsafe {
        let mut info: libc::rusage_info_v4 = std::mem::zeroed();
        libc::proc_pid_rusage(libc::getpid(), 4, &mut info as *mut _ as *mut _);
        (
            info.ri_phys_footprint as f64 / 1e6,
            info.ri_lifetime_max_phys_footprint as f64 / 1e6,
        )
    }
}

#[cfg(not(target_os = "macos"))]
fn memory() -> (f64, f64) {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |name: &str| {
        let line = status.lines().find_map(|l| l.strip_prefix(name));
        let kb = line.and_then(|l| l.split_whitespace().next()?.parse::<f64>().ok());
        kb.map_or(f64::NAN, |kb| kb * 1.024e-3)
    };
    (field("VmRSS:"), field("VmHWM:"))
}

/// Segundos de processador gastos pelo processo até agora, somando as threads.
#[cfg(unix)]
fn cpu() -> f64 {
    // SAFETY: a chamada preenche a estrutura inteira.
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut usage);
        usage
    };
    let seconds = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 * 1e-6;
    seconds(usage.ru_utime) + seconds(usage.ru_stime)
}

#[cfg(not(unix))]
fn cpu() -> f64 {
    f64::NAN
}

fn join(words: &[Word], out: &mut String) {
    for w in words {
        if !out.is_empty() && !w.join {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
}

fn text_of(words: &[Word]) -> String {
    let mut out = String::new();
    join(words, &mut out);
    out
}

struct Output(Option<fs::File>);

impl Output {
    fn open(args: &Args) -> Self {
        Self(args.get("saida").map(|path| {
            let file = fs::OpenOptions::new().create(true).append(true).open(path);
            file.unwrap_or_else(|e| panic!("{path}: {e}"))
        }))
    }

    fn line(&mut self, value: &Value) {
        match &mut self.0 {
            Some(file) => writeln!(file, "{value}").expect("escrever a saída"),
            None => println!("{value}"),
        }
    }
}

/// O Whisper como o Prosa abre, já aquecido.
struct Whisper {
    engine: Engine,
    dictation: Dictation,
    summary: Value,
}

impl Whisper {
    fn open(args: &Args) -> Self {
        let model = args.need("modelo");
        let options = Options {
            device: DeviceChoice::parse(args.get("aparelho").unwrap_or("auto")),
            threads: args.number("threads", 0),
            ..Options::default()
        };
        let started = Instant::now();
        let engine = Engine::load(model.as_ref(), options).expect("abrir o modelo");
        let opened = started.elapsed();
        let started = Instant::now();
        let speed = engine.warm_up().expect("aquecer");
        let device = engine.device();
        let summary = json!({
            "motor": "whisper",
            "modelo": model.rsplit('/').next(),
            "aparelho": device.id,
            "abrir_ms": opened.as_millis() as u64,
            "aquecer_ms": started.elapsed().as_millis() as u64,
            "cinco_segundos_ms": speed.five_seconds.as_millis() as u64,
        });
        let dictation = Dictation {
            languages: args.list("idioma"),
            words: args.list("palavras"),
        };
        Self {
            engine,
            dictation,
            summary,
        }
    }
}

/// O tinyasr aberto, com uma passagem de aquecimento.
struct Tiny {
    models: tinyasr::Models,
    lang: String,
    beam: usize,
    low_cpu: bool,
    words: Vec<String>,
    boost: f32,
    summary: Value,
}

impl Tiny {
    fn open(args: &Args) -> Self {
        let (model, vad) = (args.need("modelo"), args.need("vad"));
        let started = Instant::now();
        let mut models = tinyasr::Models::load_file(model, vad).expect("abrir o modelo");
        let threads = args.number("threads", 1);
        models.set_threads(threads);
        let opened = started.elapsed();
        let lang = args.need("idioma").to_owned();
        let beam = args.number("feixe", tinyasr::DEFAULT_BEAM);
        let started = Instant::now();
        // Dois segundos de tom: a primeira passagem aloca os buffers e sobe as threads.
        let tone: Vec<f32> = (0..2 * RATE)
            .map(|i| (i as f32 * 0.05).sin() * 0.1)
            .collect();
        let mut warm = tinyasr::Transcription::new(&models, &lang, beam).expect("idioma");
        warm.push(&tone);
        warm.finish();
        warm.by_ref().for_each(drop);
        let words = if args.has("sem-contexto") {
            vec![]
        } else {
            args.list("palavras")
        };
        let boost = args
            .get("reforco")
            .map_or(0.0, |v| v.parse().expect("número"));
        let summary = json!({
            "motor": "tinyasr",
            "modelo": model.rsplit('/').next(),
            "aparelho": "cpu",
            "reforco": boost,
            "threads": threads,
            "feixe": beam,
            "economico": args.has("economico"),
            "abrir_ms": opened.as_millis() as u64,
            "aquecer_ms": started.elapsed().as_millis() as u64,
        });
        Self {
            models,
            lang,
            beam,
            low_cpu: args.has("economico"),
            words,
            boost,
            summary,
        }
    }

    fn phrases(&self) -> Vec<&str> {
        self.words.iter().map(String::as_str).collect()
    }

    /// Sem relógio, a sessão estima o próprio custo: serve para áudio entregue mais rápido que a fala.
    fn session(&self, clock: Option<Instant>) -> tinyasr::Session<'_> {
        let options = tinyasr::Options {
            clock: clock
                .map(|c| Box::new(move || c.elapsed().as_secs_f64()) as Box<dyn Fn() -> f64>),
            beam: self.beam,
            low_cpu: self.low_cpu,
            ..Default::default()
        };
        let mut session = tinyasr::Session::new(&self.models, &self.lang, options).expect("idioma");
        if !self.words.is_empty() {
            session.set_context_phrases(&self.phrases(), self.boost);
        }
        session
    }

    fn transcribe(&self, pcm: &[f32]) -> String {
        let mut job =
            tinyasr::Transcription::new(&self.models, &self.lang, self.beam).expect("idioma");
        if !self.words.is_empty() {
            job.set_context_phrases(&self.phrases(), self.boost);
        }
        job.push(pcm);
        job.finish();
        let mut text = String::new();
        for piece in job {
            join(&piece, &mut text);
        }
        text
    }
}

enum Motor {
    Whisper(Whisper),
    Tiny(Box<Tiny>),
}

impl Motor {
    fn open(args: &Args) -> Self {
        match args.need("motor") {
            "whisper" => Self::Whisper(Whisper::open(args)),
            "tinyasr" => Self::Tiny(Box::new(Tiny::open(args))),
            other => panic!("motor desconhecido: {other}"),
        }
    }

    fn summary(&self) -> Value {
        match self {
            Self::Whisper(w) => w.summary.clone(),
            Self::Tiny(t) => t.summary.clone(),
        }
    }
}

fn finish_summary(mut summary: Value, extra: Value, out: &mut Output) {
    let (now, peak) = memory();
    let fields = summary.as_object_mut().unwrap();
    fields.insert("resumo".into(), true.into());
    fields.insert("memoria_mb".into(), now.round().into());
    fields.insert("pico_mb".into(), peak.round().into());
    fields.extend(extra.as_object().unwrap().clone());
    println!("{summary}");
    if out.0.is_some() {
        out.line(&summary);
    }
}

/// Cada arquivo inteiro, com o motor aquecido.
fn whole(args: &Args) {
    let motor = Motor::open(args);
    let mut out = Output::open(args);
    let (mut audio, mut work) = (0.0, 0.0);
    let cpu0 = cpu();
    for path in &args.files {
        let pcm = read_wav(path);
        let start = Instant::now();
        let (text, error) = match &motor {
            Motor::Whisper(w) => {
                match w
                    .engine
                    .transcribe(&pcm, &w.dictation, &AtomicBool::new(false))
                {
                    Ok(text) => (text, None),
                    Err(e) => (String::new(), Some(e.to_string())),
                }
            }
            Motor::Tiny(t) => (t.transcribe(&pcm), None),
        };
        let seconds = start.elapsed().as_secs_f64();
        audio += pcm.len() as f64 / RATE as f64;
        work += seconds;
        out.line(&json!({
            "arquivo": path, "fala_s": pcm.len() as f64 / RATE as f64,
            "ms": seconds * 1e3, "texto": text, "erro": error,
        }));
    }
    let extra = json!({
        "modo": "arquivo", "arquivos": args.files.len(), "audio_s": audio, "trabalho_s": work,
        "vezes_tempo_real": audio / work, "cpu_s": cpu() - cpu0,
    });
    finish_summary(motor.summary(), extra, &mut out);
}

/// Fala cada arquivo ao motor no ritmo de um microfone e mede do fim da fala ao texto.
fn dictate(args: &Args) {
    let motor = Motor::open(args);
    let mut out = Output::open(args);
    let mut times = vec![];
    for path in &args.files {
        let mut pcm = read_wav(path);
        pcm.truncate(until_last_word(&pcm).len());
        let seconds = pcm.len() as f64 / RATE as f64;
        let cpu0 = cpu();
        let start = Instant::now();
        let wait = |i: usize, block: &[f32]| {
            let due = Duration::from_secs_f64((i * BLOCK + block.len()) as f64 / RATE as f64);
            thread::sleep(due.saturating_sub(start.elapsed()));
        };
        // Micros desde o começo da fala até o primeiro texto na tela; zero é nenhum.
        let first = Arc::new(AtomicU64::new(0));
        let partials = Arc::new(AtomicUsize::new(0));
        let (text, ms) = match &motor {
            Motor::Whisper(w) => {
                let (first, partials) = (first.clone(), partials.clone());
                let partial: OnPartial = Box::new(move |text: &str| {
                    if !text.trim().is_empty() {
                        partials.fetch_add(1, Ordering::Relaxed);
                        let micros = start.elapsed().as_micros() as u64;
                        let _ =
                            first.compare_exchange(0, micros, Ordering::Relaxed, Ordering::Relaxed);
                    }
                });
                let stream = w
                    .engine
                    .start_stream(&w.dictation, Some(partial))
                    .expect("ditado");
                for (i, block) in pcm.chunks(BLOCK).enumerate() {
                    wait(i, block);
                    stream.push(block);
                }
                let asked = Instant::now();
                let text = stream.finish(&AtomicBool::new(false));
                (
                    text.unwrap_or_else(|e| format!("ERRO: {e}")),
                    asked.elapsed(),
                )
            }
            Motor::Tiny(t) => {
                let mut session = t.session(Some(start));
                let mut text = String::new();
                let take = |events: Vec<Event>, text: &mut String| {
                    for event in events {
                        match event {
                            Event::Commit(words) => join(&words, text),
                            Event::Partial { open, tail }
                                if !(open.is_empty() && tail.is_empty()) =>
                            {
                                partials.fetch_add(1, Ordering::Relaxed);
                                let micros = start.elapsed().as_micros() as u64;
                                let _ = first.compare_exchange(
                                    0,
                                    micros,
                                    Ordering::Relaxed,
                                    Ordering::Relaxed,
                                );
                            }
                            _ => {}
                        }
                    }
                };
                for (i, block) in pcm.chunks(BLOCK).enumerate() {
                    wait(i, block);
                    take(session.push(block), &mut text);
                }
                let asked = Instant::now();
                take(session.finish(), &mut text);
                (text, asked.elapsed())
            }
        };
        let ms = ms.as_secs_f64() * 1e3;
        let first = first.load(Ordering::Relaxed);
        out.line(&json!({
            "arquivo": path, "fala_s": seconds, "fim_ms": ms, "texto": text,
            "primeiro_texto_s": (first > 0).then_some(first as f64 * 1e-6),
            "parciais": partials.load(Ordering::Relaxed),
            "cpu_s": cpu() - cpu0,
        }));
        times.push(ms);
        // O motor termina o trabalho de fundo antes da próxima fala.
        thread::sleep(Duration::from_millis(300));
    }
    times.sort_by(f64::total_cmp);
    let extra = json!({
        "modo": "ditado", "arquivos": times.len(),
        "fim_mediana_ms": times.get(times.len() / 2),
        "fim_p95_ms": times.get(times.len() * 95 / 100),
        "fim_pior_ms": times.last(),
    });
    finish_summary(motor.summary(), extra, &mut out);
}

/// Um áudio longo no ritmo real, pelo caminho que o Assistente usa. Cada texto que chegaria à tela
/// vira uma linha com a hora (`t`, segundos desde o começo) e o trecho de áudio que ele cobre.
fn live(args: &Args) {
    let motor = Motor::open(args);
    let out = Mutex::new(Output::open(args));
    let pcm = read_wav(&args.files[0]);
    let seconds = pcm.len() as f64 / RATE as f64;
    let (tx, rx) = mpsc::channel::<(usize, Vec<f32>)>();
    let fed = AtomicUsize::new(0);
    let cpu0 = cpu();
    let start = Instant::now();
    let emit = |kind: &str, from: f64, to: f64, text: &str, read_ms: Option<f64>| {
        let line = json!({
            "t": start.elapsed().as_secs_f64(), "tipo": kind, "de": from, "ate": to,
            "texto": text, "leitura_ms": read_ms,
        });
        out.lock().unwrap().line(&line);
    };
    let mut end_ms = 0.0;
    thread::scope(|scope| {
        scope.spawn(|| {
            for (i, block) in pcm.chunks(BLOCK).enumerate() {
                let end = i * BLOCK + block.len();
                let due = Duration::from_secs_f64(end as f64 / RATE as f64);
                thread::sleep(due.saturating_sub(start.elapsed()));
                fed.store(end, Ordering::Release);
                if tx.send((end, block.to_vec())).is_err() {
                    break;
                }
            }
            drop(tx);
        });
        match &motor {
            Motor::Whisper(w) => {
                let mut window = if args.has("reuniao") {
                    Window::for_meeting()
                } else {
                    Window::default()
                };
                let captions = args.has("legendas");
                // Como no app: sem prévia depois de uma leitura lenta ou com áudio acumulado.
                let quick = std::cell::Cell::new(true);
                let read = |excerpt: prosa_local::window::Excerpt, at: usize| {
                    let from = at as f64 / RATE as f64 - excerpt.ago_ms as f64 * 1e-3;
                    let to = from + excerpt.pcm.len() as f64 / RATE as f64;
                    let reading = Instant::now();
                    let text =
                        w.engine
                            .transcribe(&excerpt.pcm, &w.dictation, &AtomicBool::new(false));
                    let took = reading.elapsed();
                    quick.set(took < Duration::from_millis(1400));
                    let kind = if excerpt.provisional {
                        "parcial"
                    } else {
                        "final"
                    };
                    let text = text.unwrap_or_default();
                    if !text.is_empty() {
                        emit(kind, from, to, &text, Some(took.as_secs_f64() * 1e3));
                    }
                };
                let mut last = 0;
                for (at, block) in rx {
                    last = at;
                    let preview = quick.get() && fed.load(Ordering::Acquire) - at < RATE / 2;
                    let excerpts = if captions {
                        window.captions(&block, preview)
                    } else {
                        window.push(&block, preview)
                    };
                    for excerpt in excerpts {
                        read(excerpt, at);
                    }
                }
                let asked = Instant::now();
                if let Some(excerpt) = window.finish() {
                    read(excerpt, last);
                }
                end_ms = asked.elapsed().as_secs_f64() * 1e3;
            }
            Motor::Tiny(t) => {
                let mut session = t.session(Some(start));
                let take = |events: Vec<Event>| {
                    for event in events {
                        match event {
                            Event::Commit(words) if !words.is_empty() => {
                                let (from, to) = (words[0].start, words[words.len() - 1].end);
                                emit("final", from.into(), to.into(), &text_of(&words), None);
                            }
                            Event::Partial { open, tail } => {
                                let words: Vec<Word> = open.into_iter().chain(tail).collect();
                                if let (Some(a), Some(b)) = (words.first(), words.last()) {
                                    emit(
                                        "parcial",
                                        a.start.into(),
                                        b.end.into(),
                                        &text_of(&words),
                                        None,
                                    );
                                }
                            }
                            _ => {}
                        }
                    }
                };
                for (_, block) in rx {
                    take(session.push(&block));
                }
                let asked = Instant::now();
                take(session.finish());
                end_ms = asked.elapsed().as_secs_f64() * 1e3;
            }
        }
    });
    let used = cpu() - cpu0;
    let extra = json!({
        "modo": "aovivo", "audio_s": seconds, "cpu_s": used,
        "cpu_de_um_nucleo": used / seconds, "fim_ms": end_ms,
        "reuniao": args.has("reuniao"), "legendas": args.has("legendas"),
    });
    finish_summary(motor.summary(), extra, &mut out.into_inner().unwrap());
}

/// O mesmo áudio várias vezes pela sessão ao vivo do tinyasr, o mais rápido que der. Uma linha por
/// volta da primeira pista, com a memória do processo naquele ponto.
fn long(args: &Args) {
    let Motor::Tiny(tiny) = Motor::open(args) else {
        panic!("o modo longo é só do tinyasr");
    };
    let out = Mutex::new(Output::open(args));
    let pcm = read_wav(&args.files[0]);
    let seconds = pcm.len() as f64 / RATE as f64;
    let (laps, tracks) = (args.number("voltas", 10), args.number("pistas", 1));
    let cpu0 = cpu();
    let start = Instant::now();
    let said: Vec<usize> = thread::scope(|scope| {
        let handles: Vec<_> = (0..tracks)
            .map(|track| {
                let (tiny, pcm, out) = (&tiny, &pcm, &out);
                scope.spawn(move || {
                    let mut session = tiny.session(None);
                    let mut total = 0;
                    let count = |events: Vec<Event>| -> usize {
                        let commits = events.into_iter().filter_map(|e| match e {
                            Event::Commit(words) => Some(words.len()),
                            _ => None,
                        });
                        commits.sum()
                    };
                    for lap in 1..=laps {
                        let mut words = 0;
                        // Blocos de 100 ms, como chegam de uma captura.
                        for block in pcm.chunks(RATE / 10) {
                            words += count(session.push(block));
                        }
                        if lap == laps {
                            words += count(session.finish());
                        }
                        total += words;
                        if track == 0 {
                            let (now, peak) = memory();
                            out.lock().unwrap().line(&json!({
                                "volta": lap, "audio_s": lap as f64 * seconds, "palavras": words,
                                "memoria_mb": now.round(), "pico_mb": peak.round(),
                                "trabalho_s": start.elapsed().as_secs_f64(),
                            }));
                        }
                    }
                    total
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let work = start.elapsed().as_secs_f64();
    let extra = json!({
        "modo": "longo", "audio_s": laps as f64 * seconds, "pistas": tracks, "palavras_por_pista": said,
        "trabalho_s": work, "vezes_tempo_real": laps as f64 * seconds / work, "cpu_s": cpu() - cpu0,
    });
    finish_summary(tiny.summary.clone(), extra, &mut out.into_inner().unwrap());
}

/// O tinylid escolhe entre os candidatos ouvindo só o começo de cada arquivo.
fn language(args: &Args) {
    let mut out = Output::open(args);
    let mut lid = tinyasr::lid::Model::from_file(args.need("lid")).expect("abrir o tinylid");
    let vad = fs::read(args.need("vad")).expect("ler o VAD");
    lid.set_vad(&vad).expect("VAD");
    let candidates = args.list("candidatos");
    let candidates: Vec<&str> = candidates.iter().map(String::as_str).collect();
    let limit = args.number("segundos", 5) * RATE;
    for path in &args.files {
        let pcm = read_wav(path);
        let heard = &pcm[..pcm.len().min(limit)];
        let start = Instant::now();
        let found = lid.detect(heard, &candidates);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let (code, p) = found.unzip();
        out.line(&json!({ "arquivo": path, "idioma": code, "p": p, "ms": ms }));
    }
    let extra = json!({ "modo": "idioma", "arquivos": args.files.len() });
    finish_summary(json!({ "motor": "tinylid" }), extra, &mut out);
}

fn main() {
    let args = Args::read();
    match args.mode.as_str() {
        "arquivo" => whole(&args),
        "ditado" => dictate(&args),
        "aovivo" => live(&args),
        "idioma" => language(&args),
        "longo" => long(&args),
        _ => eprintln!("uso: bancada arquivo|ditado|aovivo|idioma|longo [opções] AUDIO.wav ..."),
    }
}
