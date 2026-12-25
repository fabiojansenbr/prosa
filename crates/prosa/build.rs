/// Declarar os comandos faz o Tauri negar cada um às janelas que não o listam em `capabilities`.
const COMMANDS: &[&str] = &[
    "get_config",
    "set_config",
    "get_status",
    "toggle",
    "cancel",
    "set_translate_target",
    "history_list",
    "history_delete",
    "history_clear",
    "history_retry",
    "history_export_audio",
    "words_list",
    "word_add",
    "word_update",
    "words_delete",
    "words_import",
    "stats",
    "style_get",
    "style_reset",
    "microphones",
    "mic_test",
    "permissions",
    "request_permissions",
    "set_key",
    "has_key",
    "test_stt",
    "test_llm",
    "local_status",
    "local_download",
    "local_download_cancel",
    "local_delete",
    "cli_status",
    "copy",
    "omarchy_setup",
    "open_url",
    "save_file",
    "strip_controls",
    "strip_ready",
    "strip_painted",
    "system_theme",
];

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("configuração do Tauri inválida");
}
