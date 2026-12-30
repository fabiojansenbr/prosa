/// Declarar os comandos faz o Tauri negar cada um às janelas que não o listam em `capabilities`.
const COMMANDS: &[&str] = &[
    "assistant_status",
    "assistant_control",
    "assistant_outputs",
    "assistant_library",
    "assistant_clip",
    "assistant_models",
    "assistant_check",
    "assistant_install",
    "take_assistant",
    "assistant_content",
    "assistant_project",
    "about",
    "take_settings",
    "language",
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
    "history_uncertain",
    "history_correct",
    "history_uncorrect",
    "history_export_audio",
    "word_packs_list",
    "word_pack_set",
    "words_list",
    "word_add",
    "word_update",
    "words_delete",
    "words_import",
    "project_words_pick",
    "project_words_discard",
    "project_words_apply",
    "project_words_list",
    "project_words_remove",
    "stats",
    "diagnostics",
    "diagnostics_clear",
    "local_calibrate",
    "local_calibrate_cancel",
    "voice_profile_reset",
    "snippets_get",
    "snippets_set",
    "style_get",
    "style_reset",
    "microphones",
    "mic_test",
    "card_close",
    "permissions",
    "request_permissions",
    "set_key",
    "has_key",
    "test_stt",
    "test_llm",
    "local_status",
    "local_open",
    "local_retry_gpu",
    "local_download",
    "instant_download",
    "local_download_cancel",
    "local_delete",
    "cli_status",
    "copy",
    "omarchy_setup",
    "open_url",
    "save_file",
    "strip_controls",
    "strip_drag",
    "strip_ready",
    "strip_reload",
    "strip_painted",
    "system_theme",
    "update_status",
    "update_check",
    "update_install",
];

fn main() {
    if std::env::var_os("DEP_PROSA_WHISPER_WRAP_EXIT").is_some() {
        // O lançador prosa-cli não liga o Whisper.
        println!("cargo:rustc-link-arg-bin=prosa=-Wl,--wrap=exit");
    }
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=macos/escuta.m");
        cc::Build::new()
            .file("macos/escuta.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .flag("-mmacosx-version-min=13.0")
            .compile("escuta");
        for framework in ["AppKit", "CoreMedia", "ScreenCaptureKit"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    // Tarballs de distribuição não têm .git.
    if std::path::Path::new("../../.git").exists() {
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").args(args).output().ok()?;
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        };
        if let Some(hash) = git(&["rev-parse", "--short", "HEAD"]) {
            println!("cargo:rustc-env=PROSA_COMMIT={hash}");
            for name in [
                Some("HEAD".to_owned()),
                git(&["symbolic-ref", "-q", "HEAD"]),
            ]
            .into_iter()
            .flatten()
            {
                if let Some(path) = git(&["rev-parse", "--git-path", &name]) {
                    println!("cargo:rerun-if-changed={path}");
                }
            }
        }
    }
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("configuração do Tauri inválida");
}
