//! Testes com um modelo de verdade. Não rodam sozinhos:
//!
//!     PROSA_TEST_MODEL=ggml-small-q8_0.bin cargo test --release --test modelo -- --ignored --test-threads 1
//!
//! `PROSA_TEST_DEVICE` escolhe o aparelho (`cpu`, por exemplo).
use prosa_local::{DeviceChoice, Dictation, Engine, Error, Options};
use std::{
    env, fs,
    path::PathBuf,
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

const RATE: usize = 16_000;
const SAID: [&str; 4] = [
    "você poderia manter uma mesa para quatro por favor",
    "eu quero pegar um uber quanto fica até minha casa",
    "a sicília é a maior ilha do mar mediterrâneo",
    "o tráfego é pesado no centro da cidade",
];

fn model() -> PathBuf {
    env::var_os("PROSA_TEST_MODEL")
        .expect("defina PROSA_TEST_MODEL")
        .into()
}

fn options() -> Options {
    Options {
        device: DeviceChoice::parse(&env::var("PROSA_TEST_DEVICE").unwrap_or_default()),
        ..Options::default()
    }
}

fn engine() -> Engine {
    Engine::load(&model(), options()).unwrap()
}

fn portuguese() -> Dictation {
    Dictation {
        languages: vec!["pt-BR".into()],
        words: vec![],
    }
}

/// Uma das frases de `SAID`, de 1 a 4.
fn phrase(i: usize) -> Vec<f32> {
    let path = format!("{}/tests/audio/fala{i}.wav", env!("CARGO_MANIFEST_DIR"));
    let wav = fs::read(path).unwrap();
    let (samples, _) = wav[44..].as_chunks();
    let samples = samples.iter().map(|&b| i16::from_le_bytes(b));
    samples.map(|s| s as f32 / 32_768.0).collect()
}

/// As quatro frases, cada uma seguida de uma pausa.
fn speech() -> Vec<f32> {
    let pause = vec![0.0; RATE / 2];
    (1..=4)
        .flat_map(|i| [phrase(i), pause.clone()].concat())
        .collect()
}

fn words(text: &str) -> Vec<String> {
    let words = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty());
    words.map(str::to_lowercase).collect()
}

/// Palavras erradas, a mais ou a menos.
fn errors(said: &str, heard: &str) -> usize {
    let (a, b) = (words(said), words(heard));
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let swap = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = swap.min(row[j] + 1).min(corner + 1);
        }
    }
    row[b.len()]
}

fn never() -> AtomicBool {
    AtomicBool::new(false)
}

/// Fala em tempo real, como o microfone.
fn speak(engine: &Engine, d: &Dictation, pcm: &[f32]) -> Result<String, Error> {
    let stream = engine.start_stream(d, None).unwrap();
    let start = Instant::now();
    for (i, block) in pcm.chunks(320).enumerate() {
        let due = Duration::from_millis(20) * (i as u32 + 1);
        thread::sleep(due.saturating_sub(start.elapsed()));
        stream.push(block);
    }
    stream.finish(&never())
}

#[test]
#[ignore = "precisa de modelo"]
fn the_same_words_at_once_and_while_speaking() {
    let engine = engine();
    let (pcm, said) = (speech(), SAID.join(" "));
    let whole = engine.transcribe(&pcm, &portuguese(), &never()).unwrap();
    assert!(errors(&said, &whole) <= 4, "{whole}");
    let live = speak(&engine, &portuguese(), &pcm).unwrap();
    assert!(errors(&said, &live) <= 4, "{live}");
    // Sem dizer o idioma, o texto é o mesmo.
    let detected = engine
        .transcribe(&pcm, &Dictation::default(), &never())
        .unwrap();
    assert!(errors(&said, &detected) <= 4, "{detected}");
}

#[test]
#[ignore = "precisa de modelo"]
fn the_live_text_grows_and_ends_like_the_final() {
    let engine = engine();
    let seen = Arc::new(Mutex::new(vec![]));
    let log = Arc::clone(&seen);
    let partial = Box::new(move |text: &str| log.lock().unwrap().push(text.to_owned()));
    let stream = engine.start_stream(&portuguese(), Some(partial)).unwrap();
    for block in speech().chunks(320) {
        stream.push(block);
        thread::sleep(Duration::from_millis(20));
    }
    let text = stream.finish(&never()).unwrap();
    let seen = seen.lock().unwrap();
    assert!(seen.len() >= 4, "{seen:?}");
    assert_eq!(seen.last(), Some(&text));
}

#[test]
#[ignore = "precisa de modelo"]
fn what_is_not_speech_gives_no_text() {
    let engine = engine();
    let mut seed = 1u32;
    let mut noise = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed as f32 / u32::MAX as f32 - 0.5
    };
    let tone = |t: f32, hz: f32| (t * hz * std::f32::consts::TAU).sin();
    let time = |i: usize| i as f32 / RATE as f32;
    let sounds: [(&str, Vec<f32>); 5] = [
        ("silêncio", vec![0.0; 6 * RATE]),
        ("chiado", (0..6 * RATE).map(|_| noise() * 0.1).collect()),
        (
            "zumbido",
            (0..6 * RATE).map(|i| tone(time(i), 60.0) * 0.2).collect(),
        ),
        (
            "acorde",
            (0..8 * RATE)
                .map(|i| {
                    let (t, beat) = (time(i), 1.0 - time(i) % 0.5 * 2.0);
                    let notes = [[262.0, 330.0, 392.0], [220.0, 262.0, 330.0]][t as usize / 2 % 2];
                    notes.iter().map(|&hz| tone(t, hz)).sum::<f32>() * 0.1 * beat
                })
                .collect(),
        ),
        (
            "batidas",
            (0..6 * RATE)
                .map(|i| if i % (RATE / 2) < 400 { 0.5 } else { 0.0 })
                .collect(),
        ),
    ];
    let d = Dictation {
        languages: vec!["pt".into()],
        words: ["Hyprland", "Omarchy", "Kauê Nakamura", "Tauri"]
            .map(String::from)
            .into(),
    };
    for (name, pcm) in &sounds {
        assert_eq!(
            engine.transcribe(pcm, &d, &never()),
            Err(Error::NoSpeech),
            "{name}"
        );
        let stream = engine.start_stream(&d, None).unwrap();
        stream.push(pcm);
        assert_eq!(
            stream.finish(&never()),
            Err(Error::NoSpeech),
            "{name}, falando"
        );
    }
}

#[test]
#[ignore = "precisa de modelo"]
fn replay_uses_the_saved_audio_without_changing_the_next_dictation() {
    let engine = engine();
    let pcm = phrase(4);
    let d = portuguese();
    let first = engine.transcribe(&pcm, &d, &never()).unwrap();
    let replay = engine.retranscribe(&pcm, &d, &never()).unwrap();
    assert!(errors(SAID[3], &replay) <= 2, "{replay}");
    assert_eq!(engine.transcribe(&pcm, &d, &never()).unwrap(), first);
}

#[test]
#[ignore = "precisa de modelo"]
fn the_dictionary_does_not_leak() {
    let engine = engine();
    let d = Dictation {
        words: ["Hyprland", "Omarchy", "Kauê Nakamura", "Tauri"]
            .map(String::from)
            .into(),
        ..portuguese()
    };
    let text = engine.transcribe(&speech(), &d, &never()).unwrap();
    assert!(errors(&SAID.join(" "), &text) <= 4, "{text}");
    let text = text.to_lowercase();
    for word in ["hyprland", "omarchy", "nakamura", "tauri"] {
        assert!(!text.contains(word), "{text}");
    }
}

#[test]
#[ignore = "precisa de modelo"]
fn cancel_is_immediate_and_the_next_dictation_works() {
    let engine = engine();
    engine.warm_up().unwrap();
    let stream = engine.start_stream(&portuguese(), None).unwrap();
    stream.push(&speech());
    thread::sleep(Duration::from_millis(100));
    let asked = Instant::now();
    stream.cancel();
    assert!(asked.elapsed() < Duration::from_millis(20));

    let cancel = Arc::new(never());
    let stream = engine.start_stream(&portuguese(), None).unwrap();
    stream.push(&speech());
    let later = Arc::clone(&cancel);
    let asked = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        later.store(true, Ordering::Relaxed);
        Instant::now()
    });
    assert_eq!(stream.finish(&cancel), Err(Error::Cancelled));
    assert!(asked.join().unwrap().elapsed() < Duration::from_millis(60));

    let text = engine
        .transcribe(&speech(), &portuguese(), &never())
        .unwrap();
    assert!(errors(&SAID.join(" "), &text) <= 4, "{text}");
}

#[test]
#[ignore = "precisa de modelo"]
fn an_idle_model_leaves_the_memory_and_comes_back() {
    let options = Options {
        idle_unload: Some(Duration::from_millis(300)),
        ..options()
    };
    let engine = Engine::load(&model(), options).unwrap();
    assert!(engine.is_loaded());
    thread::sleep(Duration::from_millis(1_500));
    assert!(!engine.is_loaded());
    let text = engine
        .transcribe(&speech(), &portuguese(), &never())
        .unwrap();
    assert!(errors(&SAID.join(" "), &text) <= 4, "{text}");
}

#[test]
#[ignore = "precisa de modelo"]
fn a_card_that_fails_midway_hands_over_to_the_processor() {
    let mut options = options();
    // Abrir e ler o primeiro trecho dá certo; depois a placa falha.
    options.break_gpu_after = Some(1);
    let engine = Engine::load(&model(), options).unwrap();
    let had_card = engine.device().id != "cpu";
    let text = speak(&engine, &portuguese(), &speech()).unwrap();
    assert!(errors(&SAID.join(" "), &text) <= 4, "{text}");
    assert!(
        !had_card || engine.device().id == "cpu",
        "{:?}",
        engine.device()
    );
}

#[test]
#[ignore = "precisa de modelo"]
fn a_card_that_rested_is_tried_again() {
    let mut options = options();
    options.break_gpu_after = Some(1);
    options.retry_gpu_after = Some(Duration::from_secs(1));
    let engine = Engine::load(&model(), options).unwrap();
    let card = engine.device();
    speak(&engine, &portuguese(), &speech()).unwrap();
    assert_eq!(engine.is_fallback(), card.id != "cpu");
    let limit = Instant::now() + Duration::from_secs(20);
    while engine.is_fallback() && Instant::now() < limit {
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(engine.device(), card);
    let text = speak(&engine, &portuguese(), &speech()).unwrap();
    assert!(errors(&SAID.join(" "), &text) <= 4, "{text}");
    assert_eq!(engine.device(), card);
}

/// Quem repete uma frase e segue falando não perde o que vem depois.
#[test]
#[ignore = "precisa de modelo"]
fn speech_after_a_repetition_is_kept() {
    let engine = engine();
    let breath = vec![0.0; RATE / 10];
    let mut pcm = [phrase(4), breath].concat().repeat(4);
    pcm.extend(phrase(2));
    let whole = engine.transcribe(&pcm, &portuguese(), &never()).unwrap();
    let live = speak(&engine, &portuguese(), &pcm).unwrap();
    for text in [whole, live] {
        assert!(words(&text).iter().any(|w| w == "tráfego"), "{text}");
        assert!(
            words(&text).ends_with(&["minha".into(), "casa".into()]),
            "{text}"
        );
    }
}

#[test]
#[ignore = "precisa de modelo"]
fn a_broken_microphone_does_not_spoil_the_next_dictation() {
    let engine = engine();
    let mut pcm = speech();
    for (i, bad) in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30]
        .into_iter()
        .enumerate()
    {
        pcm[RATE + i * 4_000] = bad;
    }
    for pcm in [pcm, vec![f32::NAN; 2 * RATE], speech()] {
        let stream = engine.start_stream(&portuguese(), None).unwrap();
        stream.push(&pcm);
        let text = stream.finish(&never());
        if pcm[0].is_nan() {
            assert_eq!(text, Err(Error::NoSpeech));
        } else {
            let text = text.unwrap();
            assert!(errors(&SAID.join(" "), &text) <= 4, "{text}");
        }
    }
}

#[test]
#[ignore = "precisa de modelo"]
fn a_panic_on_the_screen_does_not_cost_the_dictation() {
    let engine = engine();
    let broken = Box::new(|_: &str| panic!("defeito de propósito"));
    let stream = engine.start_stream(&portuguese(), Some(broken)).unwrap();
    stream.push(&speech());
    let text = stream.finish(&never()).unwrap();
    assert!(errors(&SAID.join(" "), &text) <= 4, "{text}");
    assert!(engine.is_loaded());
}

#[test]
#[ignore = "precisa de modelo"]
fn a_broken_file_is_an_error_and_not_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quebrado.bin");
    fs::write(&path, &fs::read(model()).unwrap()[..3_000_000]).unwrap();
    let open = |path| Engine::load(path, options()).err();
    assert_eq!(open(&path), Some(Error::BadModel));
    fs::write(&path, b"nada").unwrap();
    assert_eq!(open(&path), Some(Error::BadModel));
    assert_eq!(
        open(&dir.path().join("nenhum.bin")),
        Some(Error::MissingModel)
    );
}

/// Sair do programa em qualquer momento, com o modelo aberto ou ainda abrindo, não pode virar
/// relatório de erro do sistema.
#[test]
#[ignore = "precisa de modelo"]
fn leaving_at_any_moment_is_clean() {
    const CHILD: &str = "PROSA_TEST_CHILD";
    if let Some(wait) = env::var_os(CHILD) {
        thread::spawn(|| {
            let engine = engine();
            let _ = engine.warm_up();
            let _ = engine.transcribe(&speech(), &portuguese(), &never());
            std::mem::forget(engine);
        });
        let wait = wait.to_str().unwrap().parse().unwrap();
        thread::sleep(Duration::from_millis(wait));
        std::process::exit(0);
    }
    for wait in [0, 20, 60, 120, 250, 500, 900, 1_500, 3_000, 8_000] {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", "leaving_at_any_moment_is_clean", "--ignored"])
            .env(CHILD, wait.to_string())
            .status()
            .unwrap();
        assert!(status.success(), "saindo depois de {wait} ms: {status}");
    }
}

#[test]
#[ignore = "precisa de modelo"]
fn shutdown_joins_a_model_even_when_the_audio_sender_is_alive() {
    let group = prosa_local::EngineGroup::new();
    let engine = Arc::new(engine());
    group.track(&engine);
    let held = Arc::clone(&engine);
    let (sent, shown) = std::sync::mpsc::channel();
    let stream = held
        .start_stream(
            &portuguese(),
            Some(Box::new(move |s| {
                if !s.is_empty() {
                    let _ = sent.send(());
                }
            })),
        )
        .unwrap();
    let feeder = stream.feeder();
    feeder.push(&phrase(3));
    feeder.push(&vec![0.0; 2 * RATE]);
    shown
        .recv_timeout(Duration::from_secs(60))
        .expect("ditado ativo");
    drop(engine);
    group.shutdown();
    assert!(!held.is_loaded());
    assert_eq!(held.warm_up().unwrap_err(), Error::Cancelled);
    assert_eq!(stream.finish(&never()), Err(Error::Cancelled));
    drop(feeder);
}
