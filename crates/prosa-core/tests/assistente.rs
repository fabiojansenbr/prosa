use prosa_core::{
    audio,
    config::{SttConfig, SttKind},
    local, stt,
};
use prosa_local::window::Window;
use std::sync::atomic::AtomicBool;

#[test]
#[ignore = "requer PROSA_ASSISTANT_MODEL com um arquivo Whisper"]
fn transcreve_amostra_em_janelas_sem_microfone() {
    let tmp = tempfile::tempdir().unwrap();
    local::set_dir(tmp.path().join("modelos"), || {});
    let cfg = SttConfig {
        kind: SttKind::Local,
        local_device: "cpu".into(),
        local_model_path: std::env::var("PROSA_ASSISTANT_MODEL").unwrap(),
        ..Default::default()
    };
    let samples = audio::decode_wav(include_bytes!("../../prosa/assets/teste.wav")).unwrap();
    let mut w = Window::default();
    let mut text = String::new();
    for block in samples
        .chunks(800)
        .chain(std::iter::repeat_n(&[0.; 800][..], 35))
    {
        for part in w.push(block, true) {
            if !part.provisional {
                let req = stt::Request {
                    wav: &audio::encode_wav(&part.pcm),
                    languages: &[],
                    hints: &[],
                };
                text.push_str(&stt::transcribe(&cfg, None, &req, &AtomicBool::new(false)).unwrap());
            }
        }
    }
    assert!(text.split_whitespace().count() >= 2, "{text}");
    local::shutdown();
}
