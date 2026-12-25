//! Comandos que a interface chama. Os tipos estão em `ui/src/lib/api.ts`; quem pode chamar o
//! quê, em `capabilities/`. Tudo que toca disco, rede ou outro processo é `async`, isto é,
//! roda fora da thread principal.
use crate::{
    app::{lock, App, Status},
    capture::{self, Microphone},
    engine::Msg,
    panels, pipeline,
};
use base64::{prelude::BASE64_STANDARD, Engine as _};
use prosa_core::{
    config::{Config, LlmKind},
    llm::{self, CliStatus, Prompt},
    local,
    platform::Permissions,
    session::{Event, Mode},
    store::{Entry, HistoryFilter, Import, Stats, Style, Word, WordFilter, WordSource},
    stt, Error, Result,
};
use prosa_local::{
    devices,
    model::{self, MODELS},
};
use prosa_platform::omarchy_theme::{self, SystemTheme};
use serde::Serialize;
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

type Shared<'a> = State<'a, Arc<App>>;
/// Itens por página; igual a `PAGE` na interface.
const PAGE: u32 = 50;
/// Fala sintética curta, para testar a transcrição sem abrir o microfone.
const SAMPLE: &[u8] = include_bytes!("../assets/teste.wav");

fn storage(e: impl ToString) -> Error {
    Error::Storage(e.to_string())
}

#[tauri::command]
pub fn get_config(app: Shared) -> Config {
    app.config()
}

#[tauri::command(async)]
pub fn set_config(app: Shared, config: Config) -> Result<()> {
    app.set_config(config)
}

#[tauri::command]
pub fn get_status(app: Shared) -> Status {
    app.status()
}

#[tauri::command]
pub fn toggle(app: Shared, mode: Mode) {
    app.event(Event::Toggle(mode));
}

#[tauri::command]
pub fn cancel(app: Shared) {
    app.event(Event::Cancel);
}

#[tauri::command]
pub fn set_translate_target(app: Shared, lang: String) {
    app.send(Msg::Language(lang));
}

/// Tema ativo do Omarchy; `None` fora dele.
#[tauri::command(async)]
pub fn system_theme() -> Option<SystemTheme> {
    omarchy_theme::read()
}

#[tauri::command]
pub fn strip_controls(handle: AppHandle, controls: Vec<[f64; 4]>) {
    panels::set_strip_controls(&handle, controls);
}

#[tauri::command]
pub fn strip_ready(window: tauri::WebviewWindow) -> bool {
    panels::strip_ready(&window)
}

#[tauri::command]
pub fn strip_painted(handle: AppHandle) {
    panels::strip_painted(&handle);
}

#[tauri::command(async)]
pub fn history_list(
    app: Shared,
    filter: HistoryFilter,
    query: String,
    offset: u32,
) -> Result<Vec<Entry>> {
    app.store.list(filter, &query, PAGE, offset)
}

#[tauri::command(async)]
pub fn history_delete(app: Shared, ids: Vec<i64>) -> Result<()> {
    app.store.delete(&ids).map(drop)
}

#[tauri::command(async)]
pub fn history_clear(app: Shared) -> Result<()> {
    app.store.clear().map(drop)
}

#[tauri::command(async)]
pub fn history_retry(app: Shared, id: i64) -> Result<Entry> {
    pipeline::retry(&app, id)
}

fn ask_where(handle: &AppHandle, name: &str) -> Option<PathBuf> {
    let extension = name.rsplit('.').next().unwrap_or_default();
    handle
        .dialog()
        .file()
        .set_file_name(name)
        .add_filter(extension.to_uppercase(), &[extension])
        .blocking_save_file()
        .and_then(|p| p.into_path().ok())
}

#[tauri::command(async)]
pub fn history_export_audio(handle: AppHandle, app: Shared, id: i64) -> Result<Option<String>> {
    let audio = app.store.get(id)?.and_then(|e| e.audio);
    let audio = audio.ok_or_else(|| storage("o áudio deste item não foi guardado"))?;
    let Some(path) = ask_where(&handle, &format!("prosa-{audio}")) else {
        return Ok(None);
    };
    fs::copy(app.store.audio_dir().join(audio), &path).map_err(storage)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
pub fn save_file(handle: AppHandle, name: String, base64: String) -> Result<Option<String>> {
    let bytes = BASE64_STANDARD.decode(base64).map_err(storage)?;
    let Some(path) = ask_where(&handle, &name) else {
        return Ok(None);
    };
    fs::write(&path, bytes).map_err(storage)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
pub fn words_list(app: Shared, filter: WordFilter, query: String) -> Result<Vec<Word>> {
    app.store.words(filter, &query)
}

#[tauri::command(async)]
pub fn word_add(app: Shared, word: String) -> Result<Option<i64>> {
    app.store.word_add(&word, WordSource::Manual)
}

#[tauri::command(async)]
pub fn word_update(app: Shared, id: i64, word: String) -> Result<()> {
    match app.store.word_update(id, &word)? {
        true => Ok(()),
        false => Err(storage("a palavra não existe mais")),
    }
}

#[tauri::command(async)]
pub fn words_delete(app: Shared, ids: Vec<i64>) -> Result<()> {
    app.store.words_delete(&ids).map(drop)
}

#[tauri::command(async)]
pub fn words_import(app: Shared, csv: String) -> Result<Import> {
    app.store.words_import(&csv)
}

#[tauri::command(async)]
pub fn stats(app: Shared) -> Result<Stats> {
    let today = crate::app::local_day(crate::app::now_ms());
    app.store.stats(today, app.config().typing_wpm)
}

#[tauri::command(async)]
pub fn style_get(app: Shared) -> Result<Vec<Style>> {
    app.store.styles()
}

#[tauri::command(async)]
pub fn style_reset(app: Shared) -> Result<()> {
    app.store.style_reset()
}

#[tauri::command(async)]
pub fn microphones() -> Result<Vec<Microphone>> {
    capture::microphones()
}

#[tauri::command(async)]
pub fn mic_test(app: Shared, on: bool) -> Result<()> {
    let (reply, wait) = mpsc::channel();
    app.send(Msg::MicTest(on, reply));
    wait.recv().unwrap_or(Ok(()))
}

#[tauri::command(async)]
pub fn permissions(app: Shared) -> Permissions {
    app.platform.permissions()
}

#[tauri::command(async)]
pub fn request_permissions(app: Shared) {
    app.platform.request_permissions();
}

#[tauri::command(async)]
pub fn set_key(app: Shared, provider: String, key: String) -> Result<()> {
    app.set_key(&provider, &key)
}

#[tauri::command(async)]
pub fn has_key(app: Shared, provider: String) -> Result<bool> {
    app.has_key(&provider)
}

#[tauri::command(async)]
pub fn test_stt(app: Shared) -> Result<String> {
    let cfg = app.config().stt;
    let key = app.stt_key(&cfg)?;
    // A amostra é em português, qualquer que seja o idioma de quem usa.
    let request = stt::Request {
        wav: SAMPLE,
        hints: &[],
        languages: &["pt-BR".into()],
    };
    stt::transcribe(&cfg, key.as_deref(), &request, &AtomicBool::new(false))
}

/// O que a tela de modelos mostra da transcrição local.
#[derive(Serialize)]
pub struct LocalStatus {
    models: Vec<LocalModel>,
    devices: Vec<LocalDevice>,
    /// `id` do aparelho em uso; nulo enquanto nenhum modelo está aberto.
    device: Option<String>,
}

#[derive(Serialize)]
struct LocalModel {
    id: &'static str,
    name: &'static str,
    note: &'static str,
    size: u64,
    memory: u64,
    licence: &'static str,
    installed: bool,
    recommended: bool,
    /// É o que os ditados usam agora.
    chosen: bool,
}

#[derive(Serialize)]
struct LocalDevice {
    id: String,
    name: String,
}

#[tauri::command(async)]
pub fn local_status(app: Shared) -> LocalStatus {
    let found = devices();
    let best = model::recommended(&found[0]);
    let chosen = local::chosen(&app.config().stt);
    let models = MODELS.iter().map(|m| LocalModel {
        id: m.id,
        name: m.name,
        note: m.note,
        size: m.size,
        memory: m.memory,
        licence: m.licence,
        installed: m.installed(local::dir()),
        recommended: m == best,
        chosen: Some(m) == chosen,
    });
    LocalStatus {
        models: models.collect(),
        device: local::current().map(|e| e.device().id),
        devices: found
            .into_iter()
            .map(|d| LocalDevice {
                id: d.id,
                name: d.name,
            })
            .collect(),
    }
}

/// O download em andamento; um por vez.
static DOWNLOAD: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// Volta quando o modelo está pronto para uso. O progresso vai no evento `download`.
#[tauri::command(async)]
pub fn local_download(app: Shared, id: String) -> Result<()> {
    #[derive(Clone, Serialize)]
    struct Progress {
        id: &'static str,
        done: u64,
        total: u64,
    }
    let model = model::by_id(&id).ok_or(Error::Internal)?;
    let cancel = Arc::<AtomicBool>::default();
    if let Some(old) = lock(&DOWNLOAD).replace(Arc::clone(&cancel)) {
        old.store(true, Ordering::Relaxed);
    }
    let mut tell = |done, total| {
        app.emit(
            "download",
            Progress {
                id: model.id,
                done,
                total,
            },
        )
    };
    prosa_local::download(model, local::dir(), &cancel, &mut tell)?;
    app.open_local();
    Ok(())
}

/// O que já chegou fica guardado para continuar depois.
#[tauri::command]
pub fn local_download_cancel() {
    if let Some(cancel) = lock(&DOWNLOAD).take() {
        cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command(async)]
pub fn local_delete(app: Shared, id: String) -> Result<()> {
    let model = model::by_id(&id).ok_or(Error::Internal)?;
    // No Windows, um arquivo aberto não pode ser apagado.
    local::release();
    fs::remove_file(local::dir().join(model.file)).map_err(storage)?;
    app.open_local();
    Ok(())
}

#[tauri::command(async)]
pub fn test_llm(app: Shared) -> Result<String> {
    let cfg = app.config().llm;
    let key = app.llm_key(&cfg)?;
    let prompt = Prompt {
        system: "Você confirma que uma conexão funciona. Responda com uma frase curta.".into(),
        user: "Diga que está tudo funcionando.".into(),
        web_search: false,
    };
    llm::complete(&cfg, key.as_deref(), &prompt, &AtomicBool::new(false))
}

#[tauri::command(async)]
pub fn cli_status(kind: LlmKind) -> CliStatus {
    llm::cli_status(kind)
}

#[tauri::command(async)]
pub fn copy(app: Shared, text: String) -> Result<()> {
    app.platform.set_clipboard(&text)
}

#[tauri::command(async)]
pub fn open_url(app: Shared, url: String) -> Result<()> {
    app.platform.open_url(&url)
}

#[cfg(not(target_os = "linux"))]
#[tauri::command(async)]
pub fn omarchy_setup() -> Result<String> {
    Err(Error::NotConfigured("isto só existe no Linux".into()))
}

#[cfg(target_os = "linux")]
#[tauri::command(async)]
pub fn omarchy_setup(app: Shared) -> Result<String> {
    crate::hyprland::setup(&app.config().shortcuts)
}
