use prosa_core::{config::SttConfig, local};
use std::fs;

#[test]
fn arquivo_antigo_e_queda_da_placa() {
    let tmp = tempfile::tempdir().unwrap();
    let marker = tmp.path().join("prosa-placa");
    fs::write(&marker, []).unwrap();
    local::set_dir(tmp.path().join("modelos"), || {});
    let mut cfg: SttConfig = serde_json::from_str(
        r#"{"kind":"local","base_url":"http://127.0.0.1:8080","model":"large-v3-turbo"}"#,
    )
    .unwrap();
    assert!(local::fell_back());
    assert!(local::prepare(&cfg));
    assert!(local::devices().is_empty());
    assert!(local::state().device.is_none());
    cfg.local_model_path = tmp.path().join("ausente.bin").display().to_string();
    assert!(local::prepare(&cfg));
    assert!(local::state().error.is_some());
    assert!(marker.exists());
    local::retry_gpu().unwrap();
    assert!(!marker.exists());
    assert!(!local::fell_back());
}
