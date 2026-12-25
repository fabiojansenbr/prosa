//! Fala um arquivo ao motor em tempo real e mede quanto o texto final demora.
//!
//!     cargo run --release --example medir -- MODELO.bin AUDIO.wav [opções]
//!
//! `--aparelho auto|cpu|ID` · `--soltar MS`: silêncio entre a última palavra e soltar a tecla ·
//! `--vezes N` · `--threads N` · `--idioma pt,en` (vazio detecta) · `--palavras "Kauê, Hyprland"` ·
//! `--parcial`: mostra o texto durante a fala · `--json ARQUIVO`: acrescenta uma linha por medida
//!
//! O áudio é WAV PCM de 16 bits, 16 kHz, mono. O silêncio do fim do arquivo é descartado, para o
//! relógio começar na última palavra.
use prosa_local::{DeviceChoice, Dictation, Engine, OnPartial, Options};
use std::{
    env, fs,
    io::Write,
    sync::atomic::AtomicBool,
    thread,
    time::{Duration, Instant},
};

const RATE: usize = 16_000;
const BLOCK: usize = RATE / 50;

struct Args {
    files: Vec<String>,
    options: Vec<(String, String)>,
}

impl Args {
    fn read() -> Self {
        let (mut files, mut options) = (vec![], vec![]);
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.strip_prefix("--") {
                Some("parcial") => options.push(("parcial".into(), String::new())),
                Some(name) => options.push((name.into(), args.next().unwrap_or_default())),
                None => files.push(arg),
            }
        }
        Self { files, options }
    }

    fn get(&self, name: &str) -> Option<&str> {
        let found = self.options.iter().find(|o| o.0 == name);
        found.map(|o| o.1.as_str())
    }

    fn number(&self, name: &str, default: u64) -> u64 {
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

fn read_wav(path: &str) -> Vec<f32> {
    let wav = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let number = |at: usize| u32::from_le_bytes(wav[at..at + 4].try_into().unwrap());
    let plain = &wav[36..40] == b"data" && wav[34] == 16 && wav[22] == 1;
    assert!(
        plain && number(24) == RATE as u32,
        "{path}: preciso de WAV de 16 kHz, mono, 16 bits"
    );
    let (samples, _) = wav[44..].as_chunks();
    let samples = samples.iter().map(|&b| i16::from_le_bytes(b));
    samples.map(|s| f32::from(s) / 32_768.0).collect()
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

/// Processos esperando pelo processador, na média do último minuto.
#[cfg(unix)]
fn load() -> f64 {
    let mut out = [0f64; 3];
    // SAFETY: a função escreve no máximo três números.
    unsafe { libc::getloadavg(out.as_mut_ptr(), 3) };
    out[0]
}

#[cfg(not(unix))]
fn load() -> f64 {
    f64::NAN
}

/// Memória do processo em MB, contando a que a placa usa no Apple Silicon.
#[cfg(target_os = "macos")]
fn memory() -> f64 {
    // SAFETY: a estrutura é a que a chamada pede, e só é lida depois de preenchida.
    unsafe {
        let mut info: libc::rusage_info_v4 = std::mem::zeroed();
        libc::proc_pid_rusage(libc::getpid(), 4, &mut info as *mut _ as *mut _);
        info.ri_phys_footprint as f64 / 1e6
    }
}

#[cfg(target_os = "linux")]
fn memory() -> f64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"));
    let kb = line.and_then(|l| l.split_whitespace().next()?.parse::<f64>().ok());
    kb.map_or(f64::NAN, |kb| kb * 1.024e-3)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn memory() -> f64 {
    f64::NAN
}

fn main() {
    let args = Args::read();
    let [model, audios @ ..] = &args.files[..] else {
        println!("uso: medir MODELO.bin AUDIO.wav [opções]\n\nAparelhos deste computador:");
        for d in prosa_local::devices() {
            let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
            let (free, total) = (gb(d.memory_free), gb(d.memory_total));
            println!("  {} ({}), {free:.1} de {total:.1} GB livres", d.id, d.name);
        }
        return;
    };
    let options = Options {
        device: DeviceChoice::parse(args.get("aparelho").unwrap_or_default()),
        threads: args.number("threads", 0) as usize,
        ..Options::default()
    };
    let started = Instant::now();
    let engine = Engine::load(model.as_ref(), options).unwrap_or_else(|e| panic!("{e}"));
    let opened = started.elapsed();
    let started = Instant::now();
    let speed = engine.warm_up().unwrap_or_else(|e| panic!("{e}"));
    let warmed = started.elapsed();
    let device = engine.device();
    let name = model.rsplit(['/', '\\']).next().unwrap_or(model);
    println!(
        "{name} em {} ({:?}); abrir {} ms, aquecer {} ms, 5 s de fala {} ms, memória {:.0} MB",
        device.name,
        device.backend,
        opened.as_millis(),
        warmed.as_millis(),
        speed.five_seconds.as_millis(),
        memory(),
    );

    let dictation = Dictation {
        languages: args.list("idioma"),
        words: args.list("palavras"),
    };
    let release = args.number("soltar", 0);
    let mut times = vec![];
    for path in audios {
        let mut pcm = read_wav(path);
        pcm.truncate(until_last_word(&pcm).len());
        let spoken = pcm.len();
        pcm.resize(spoken + release as usize * RATE / 1000, 0.0);
        for _ in 0..args.number("vezes", 1) {
            let partial = args
                .get("parcial")
                .map(|_| Box::new(|text: &str| println!("  ... {text}")) as OnPartial);
            let stream = engine.start_stream(&dictation, partial).unwrap();
            let start = Instant::now();
            let mut slowest = Duration::ZERO;
            for (i, block) in pcm.chunks(BLOCK).enumerate() {
                let due = Duration::from_secs_f64((i * BLOCK + block.len()) as f64 / RATE as f64);
                thread::sleep(due.saturating_sub(start.elapsed()));
                let pushing = Instant::now();
                stream.push(block);
                slowest = slowest.max(pushing.elapsed());
            }
            let asked = Instant::now();
            let text = stream.finish(&AtomicBool::new(false));
            let ms = asked.elapsed().as_secs_f64() * 1e3;
            let text = text.unwrap_or_else(|e| format!("[{e}]"));
            let seconds = spoken as f64 / RATE as f64;
            println!(
                "{seconds:5.1} s de fala · fim até o texto {ms:4.0} ms · carga {:.1} · push {} µs · {text}",
                load(),
                slowest.as_micros(),
            );
            if let Some(log) = args.get("json") {
                let line = serde_json::json!({
                    "modelo": name, "aparelho": device.id, "arquivo": path, "fala_s": seconds,
                    "ms": ms, "soltar_ms": release, "carga": load(), "texto": text,
                });
                let file = fs::OpenOptions::new().create(true).append(true).open(log);
                writeln!(file.unwrap(), "{line}").unwrap();
            }
            times.push(ms);
        }
    }
    times.sort_by(f64::total_cmp);
    if let Some(worst) = times.last() {
        println!(
            "{} medidas: mediana {:.0} ms, pior {worst:.0} ms, memória {:.0} MB, aparelho {}",
            times.len(),
            times[times.len() / 2],
            memory(),
            engine.device().id,
        );
    }
}
