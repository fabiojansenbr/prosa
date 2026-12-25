//! Cada execução usa uma pasta própria. O modelo de teste é só de leitura.
use prosa_core::{
    config::{SttConfig, SttKind},
    local, stt, Error,
};
use std::{
    env,
    sync::{atomic::AtomicBool, mpsc},
    thread,
    time::Duration,
};

#[test]
#[ignore = "precisa de modelo e de um processo só para este teste"]
fn wav_do_historico_e_saida_durante_a_abertura() {
    let tmp = tempfile::tempdir().unwrap();
    let (notify, changes) = mpsc::channel();
    local::set_dir(tmp.path().join("modelos"), move || {
        notify.send(local::state().opening).unwrap();
    });
    let cfg = SttConfig {
        kind: SttKind::Local,
        local_model_path: env::var("PROSA_TEST_MODEL").unwrap(),
        local_device: "cpu".into(),
        ..SttConfig::default()
    };
    let req = stt::Request {
        wav: include_bytes!("../../prosa-local/tests/audio/fala3.wav"),
        hints: &[],
        languages: &["pt-BR".into()],
    };
    assert!(matches!(
        stt::transcribe(&cfg, None, &req, &AtomicBool::new(true)),
        Err(Error::Cancelled)
    ));
    assert!(changes.try_recv().is_err());
    let text = stt::transcribe(&cfg, None, &req, &AtomicBool::new(false)).unwrap();
    assert!(text.to_lowercase().contains("maior ilha do mar"), "{text}");
    assert_eq!(local::state().device.as_deref(), Some("cpu"));
    assert!(local::prepare(&SttConfig {
        kind: SttKind::Groq,
        ..SttConfig::default()
    }));
    assert!(local::state().device.is_none());
    assert_eq!(changes.try_iter().collect::<Vec<_>>(), [true, false, false]);
    let opening = thread::spawn(move || local::prepare(&cfg));
    assert!(changes.recv_timeout(Duration::from_secs(5)).unwrap());
    local::shutdown();
    assert!(opening.join().unwrap());
    assert!(!tmp.path().join("prosa-placa").exists());
}
