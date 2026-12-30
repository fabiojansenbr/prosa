//! Prosa: ditado por voz. Sem argumentos abre o app; com argumentos, fala com o que está aberto.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use prosa_i18n::t;
mod app;
mod assistant;
mod capture;
mod cli;
mod commands;
mod diagnostics;
mod edit;
mod engine;
#[cfg(target_os = "linux")]
mod glow;
#[cfg(target_os = "linux")]
mod hyprland;
mod panels;
mod paths;
mod pipeline;
mod project_words;
mod snippets;
mod sounds;
mod tray;
mod updates;
mod vault;
mod voice;

use app::App;
use cli::Request;
use engine::{Engine, Msg};
use prosa_core::platform::Platform;
use std::{
    env,
    error::Error,
    fs::{File, TryLockError},
    process::ExitCode,
    sync::{mpsc, Arc},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

/// Abrir só na bandeja: início com a sessão e scripts do Omarchy.
const HIDDEN: &str = "PROSA_HIDDEN";

fn main() -> ExitCode {
    #[cfg(feature = "ensaio-microfones")]
    if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--ensaio-microfones")) {
        return match capture::ensaio::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Ensaio interrompido. {e}");
                ExitCode::FAILURE
            }
        };
    }
    if paths::PREVIEW {
        if let Err(error) = paths::init_preview() {
            eprintln!("Prosa Assistente: {error}");
            return ExitCode::FAILURE;
        }
    }
    paths::load_language();
    let args: Vec<String> = env::args().skip(1).collect();
    if paths::PREVIEW && args == ["--perfil-teste"] {
        println!("{}", paths::data_dir().display());
        return ExitCode::SUCCESS;
    }
    if let Some(code) = cli::run(&args) {
        return code;
    }
    let hidden = env::var_os(HIDDEN).is_some() || args.iter().any(|a| a == cli::HIDDEN);
    let lock = paths::prepare().and_then(|()| File::create(paths::lock_file()));
    // A trava dura até o processo acabar, mesmo que ele caia.
    let _lock = match lock.map(|f| (take(&f), f)) {
        Ok((Ok(()), file)) => file,
        Ok((Err(TryLockError::WouldBlock), _)) => {
            return if hidden || show_running() {
                ExitCode::SUCCESS
            } else {
                eprintln!("prosa: {}", t!("já está aberto, mas não respondeu"));
                ExitCode::FAILURE
            };
        }
        Ok((Err(TryLockError::Error(e)), _)) | Err(e) => {
            eprintln!(
                "prosa: {}",
                t!("não consegui usar a pasta de dados: {motivo}", motivo = e)
            );
            return ExitCode::FAILURE;
        }
    };

    let built = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            assistant::assistant_status,
            assistant::assistant_control,
            assistant::assistant_outputs,
            assistant::library::assistant_library,
            assistant::library::assistant_clip,
            assistant::models::assistant_models,
            assistant::models::assistant_check,
            assistant::models::assistant_install,
            assistant::take_assistant,
            assistant::assistant_content,
            assistant::assistant_project,
            commands::about,
            commands::take_settings,
            commands::language,
            commands::get_config,
            commands::set_config,
            commands::get_status,
            commands::toggle,
            commands::cancel,
            commands::set_translate_target,
            commands::strip_controls,
            commands::strip_drag,
            commands::strip_ready,
            commands::strip_reload,
            commands::strip_painted,
            commands::system_theme,
            commands::history_list,
            commands::history_delete,
            commands::history_clear,
            commands::history_retry,
            commands::history_uncertain,
            commands::history_correct,
            commands::history_uncorrect,
            commands::history_export_audio,
            commands::word_packs_list,
            commands::word_pack_set,
            commands::words_list,
            commands::word_add,
            commands::word_update,
            commands::words_delete,
            commands::words_import,
            project_words::project_words_pick,
            project_words::project_words_discard,
            project_words::project_words_apply,
            project_words::project_words_list,
            project_words::project_words_remove,
            commands::stats,
            commands::diagnostics,
            commands::diagnostics_clear,
            commands::local_calibrate,
            commands::local_calibrate_cancel,
            commands::voice_profile_reset,
            snippets::snippets_get,
            snippets::snippets_set,
            commands::style_get,
            commands::style_reset,
            commands::microphones,
            commands::mic_test,
            commands::card_close,
            commands::permissions,
            commands::request_permissions,
            commands::set_key,
            commands::has_key,
            commands::test_stt,
            commands::test_llm,
            commands::local_status,
            commands::local_open,
            commands::local_retry_gpu,
            commands::local_download,
            commands::instant_download,
            commands::local_download_cancel,
            commands::local_delete,
            commands::cli_status,
            commands::copy,
            commands::omarchy_setup,
            commands::omarchy_sync,
            commands::open_url,
            commands::save_file,
            commands::update_status,
            commands::update_check,
            commands::update_install,
        ])
        .setup(move |tauri| {
            let handle = tauri.handle();
            #[cfg(target_os = "macos")]
            handle.set_activation_policy(tauri::ActivationPolicy::Accessory)?;
            #[cfg(target_os = "macos")]
            let hidden = hidden || prosa_platform::macos::launched_at_login();
            if let Err(e) = start(handle, hidden) {
                eprintln!("prosa: {e}");
                let exit = handle.clone();
                handle
                    .dialog()
                    .message(e.to_string())
                    .title(t!("O Prosa não conseguiu abrir"))
                    .kind(MessageDialogKind::Error)
                    .show(move |_| exit.exit(1));
            }
            Ok(())
        })
        .build(tauri::generate_context!());
    let tauri = match built {
        Ok(tauri) => tauri,
        Err(e) => {
            eprintln!("prosa: {e}");
            return ExitCode::FAILURE;
        }
    };
    tauri.run(|handle, event| match event {
        // Fechar a última janela não encerra o app; só a bandeja, `prosa quit` ou a sessão.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::Exit => {
            if let Some(app) = handle.try_state::<Arc<App>>() {
                app.shutdown();
            }
        }
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } if panels::main_closed(handle, &label) => {
            if let Some(app) = handle.try_state::<Arc<App>>() {
                app.project_words.clear();
                app.send(Msg::MicTest(false, mpsc::channel().0));
            }
        }
        RunEvent::WindowEvent {
            event: WindowEvent::ThemeChanged(_),
            ..
        } => panels::retheme(handle),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => panels::show_main(handle),
        _ => {}
    });
    ExitCode::SUCCESS
}

/// Depois de uma atualização, a versão antiga ainda pode estar guardando o que tinha em mãos.
fn take(file: &File) -> Result<(), TryLockError> {
    let patience = if env::var_os(updates::SUCCESSOR).is_some() {
        Duration::from_secs(20)
    } else {
        Duration::ZERO
    };
    let deadline = Instant::now() + patience;
    loop {
        match file.try_lock() {
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
}

/// Pede à instância aberta que mostre a janela; ela pode ainda estar abrindo.
fn show_running() -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if cli::send(&Request::Show).is_ok() {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    false
}

fn platform() -> Arc<dyn Platform> {
    #[cfg(target_os = "linux")]
    return Arc::new(prosa_platform::linux::Linux::new());
    #[cfg(target_os = "macos")]
    return Arc::new(prosa_platform::macos::MacOs::new());
    #[cfg(windows)]
    return Arc::new(prosa_platform::windows::Windows::new());
}

fn start(handle: &AppHandle, hidden: bool) -> Result<(), Box<dyn Error>> {
    #[cfg(unix)]
    exit_on_signal(handle.clone());
    let (to_engine, inbox) = mpsc::channel();
    let app = Arc::new(App::new(handle.clone(), platform(), to_engine)?);
    let notify = Arc::downgrade(&app);
    prosa_core::local::set_dir(paths::data_dir().join("modelos"), move || {
        if let Some(app) = notify.upgrade() {
            app.emit("local", ());
        }
    });
    handle.manage(Arc::clone(&app));
    Engine::spawn(Arc::clone(&app), inbox)?;
    panels::create_strip(handle)?;

    let cli_app = Arc::clone(&app);
    cli::serve(move |request| answer(&cli_app, request))?;
    if let Err(e) = tray::create(handle, Arc::clone(&app)) {
        eprintln!("prosa: bandeja: {e}");
    }
    app.housekeeping();
    app.watch_local();
    if paths::PREVIEW {
        assistant::OPEN.store(true, std::sync::atomic::Ordering::Release);
    } else {
        updates::watch(&app);
    }
    #[cfg(target_os = "linux")]
    {
        let theme_app = Arc::clone(&app);
        prosa_platform::omarchy_theme::watch(move |theme| {
            theme_app.emit("system_theme", theme);
            panels::retheme(&theme_app.handle);
        });
    }
    if !hidden {
        panels::show_main(handle);
    }
    Ok(())
}

fn answer(app: &App, request: Request) -> Result<String, &'static str> {
    if let Some(event) = request.event() {
        let language = match request {
            Request::Translate { lang, .. } if app.config().translate_targets.contains(&lang) => {
                Some(lang)
            }
            Request::Translate { .. } => {
                return Err(t!("Escolha um idioma de Traduzir para nos Ajustes."))
            }
            _ => None,
        };
        app.send(Msg::Event(event, Instant::now(), language));
        return Ok(String::new());
    }
    match request {
        Request::Show => panels::show_main(&app.handle),
        Request::Quit
            if paths::PREVIEW
                && (app::lock(&app.assistant).has_session()
                    || app.status().state.phase != app::Phase::Idle) =>
        {
            return Err(t!(
                "Encerre o ditado ou feche a sessão do Assistente antes de sair."
            ));
        }
        Request::Quit => app.handle.exit(0),
        Request::Status { json: true } => return Ok(app.bar_json()),
        Request::Status { json: false } => {
            return Ok(match app.status().state.phase {
                app::Phase::Idle => t!("parado"),
                app::Phase::Recording => t!("gravando"),
                app::Phase::Processing => t!("escrevendo"),
                app::Phase::Searching => t!("pesquisando"),
            }
            .into())
        }
        _ => {}
    }
    Ok(String::new())
}

/// Fim da sessão ou `kill`: sai como pela bandeja, guardando o que estiver em andamento.
#[cfg(unix)]
fn exit_on_signal(handle: AppHandle) {
    use signal_hook::{
        consts::{SIGHUP, SIGINT, SIGTERM},
        iterator::Signals,
    };
    match Signals::new([SIGHUP, SIGINT, SIGTERM]) {
        Ok(mut signals) => {
            thread::spawn(move || {
                if signals.forever().next().is_some() {
                    prosa_core::local::closing();
                    handle.exit(0);
                }
            });
        }
        Err(e) => eprintln!("prosa: sinais: {e}"),
    }
}
