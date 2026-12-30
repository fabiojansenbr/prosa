//! PROSA_TEST_MODEL=/caminho/ggml-small-q8_0.bin cargo test --release -p prosa-core --test primeiro_ditado -- --ignored --nocapture
use prosa_core::{config::SttConfig, local};
use std::{
    sync::{atomic::AtomicBool, mpsc},
    thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requer modelo local"]
fn reserva_durante_abertura_preserva_primeiro_ditado() {
    let temp = tempfile::tempdir().unwrap();
    let (opening, opened) = mpsc::channel();
    local::set_dir(temp.path().join("modelos"), move || {
        if local::state().opening {
            opening.send(()).unwrap();
        }
    });
    let mut cfg = SttConfig {
        local_model_path: std::env::var("PROSA_TEST_MODEL").unwrap(),
        local_device: "cpu".into(),
        local_threads: 2,
        languages: vec!["pt".into()],
        ..Default::default()
    };
    let pcm: Vec<_> = include_bytes!("../../prosa-local/tests/audio/fala3.wav")[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&v| f32::from(i16::from_le_bytes(v)) / 32768.)
        .collect();
    let transcribe = |cfg: &SttConfig| {
        let cancel = AtomicBool::new(false);
        let live = local::Live::start(cfg, &[], None, &cancel).unwrap();
        let feeder = live.feeder();
        for chunk in pcm.chunks(320) {
            feeder.push(chunk);
        }
        live.finish(&cancel).unwrap()
    };
    let background = cfg.clone();
    let start = Instant::now();
    let preparing = thread::spawn(move || local::prepare(&background));
    opened.recv_timeout(Duration::from_secs(10)).unwrap();
    let reservation = local::reserve(&mut cfg).unwrap();
    assert!(preparing.join().unwrap());
    let load = start.elapsed();
    assert!(local::serves(&local::state(), &cfg));
    let first = transcribe(&cfg);
    let total = start.elapsed();
    drop(reservation);
    assert!(!first.trim().is_empty());
    assert_eq!(first, transcribe(&cfg));
    eprintln!("abertura={load:?}, até o primeiro texto={total:?}, texto={first:?}");
    local::shutdown();
}
