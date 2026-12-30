//! Comandos que a interface chama. Os tipos estão em `ui/src/lib/api.ts`; quem pode chamar o
//! quê, em `capabilities/`. Tudo que toca disco, rede ou outro processo é `async`, isto é,
//! roda fora da thread principal.
use crate::{
    app::{lock, App, Status},
    assistant::instant,
    capture::{self, Microphone},
    engine::Msg,
    panels, pipeline, updates,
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
use prosa_i18n::t;
use prosa_local::model::{self, MODELS};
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
/// Frase curta do Common Voice, de domínio público, para testar a transcrição sem abrir o microfone.
const SAMPLE: &[u8] = include_bytes!("../assets/teste.wav");

fn storage(e: impl ToString) -> Error {
    Error::Storage(e.to_string())
}

pub fn version() -> String {
    let version = env!("CARGO_PKG_VERSION");
    // O pacote diz de qual entrega ele é; fora dele vale o commit.
    match (option_env!("PROSA_RELEASE"), option_env!("PROSA_COMMIT")) {
        (Some(release), _) => format!("{version}-{release}"),
        (None, Some(hash)) => format!("{version} ({hash})"),
        _ => version.into(),
    }
}

#[derive(Serialize)]
pub struct About {
    version: String,
    os: &'static str,
    desktop: &'static str,
}

// Nunca repassar o conteúdo de variáveis de ambiente ao relatório.
fn desktop(value: &str) -> &'static str {
    value
        .split(':')
        .find_map(|part| {
            [
                "Hyprland", "GNOME", "KDE", "sway", "XFCE", "Cinnamon", "LXQt", "MATE", "COSMIC",
                "niri",
            ]
            .into_iter()
            .find(|name| name.eq_ignore_ascii_case(part))
        })
        .unwrap_or("Outro")
}

#[tauri::command]
pub fn about() -> About {
    let desktop = match std::env::consts::OS {
        "macos" => "Aqua",
        "windows" => "Windows",
        _ if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() => "Hyprland",
        _ => desktop(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()),
    };
    About {
        version: version(),
        os: std::env::consts::OS,
        desktop,
    }
}

#[tauri::command]
pub fn card_close(app: Shared) {
    app.hide_card();
}

#[tauri::command]
pub fn take_settings() -> bool {
    crate::tray::SETTINGS.swap(false, Ordering::Relaxed)
}

/// O idioma em uso, já resolvido: `pt`, `en` ou `es`.
#[tauri::command]
pub fn language() -> &'static str {
    prosa_i18n::current().code()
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

/// `pill` é a área da cápsula dentro da janela: x, y, largura e altura.
#[tauri::command]
pub fn strip_drag(window: tauri::WebviewWindow, origin: [f64; 2], pill: [f64; 4]) -> Result<()> {
    panels::drag_strip(window, origin, pill).map_err(|_| Error::Internal)
}

#[tauri::command]
pub fn strip_ready(window: tauri::WebviewWindow) -> bool {
    panels::strip_ready(&window)
}

#[tauri::command]
pub fn strip_reload(window: tauri::WebviewWindow) {
    panels::strip_reload(&window);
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
    let mut page = app.store.list(filter, &query, PAGE, offset)?;
    // No disco ele já consta como interrompido, para o caso de o Prosa cair.
    for entry in &mut page {
        entry.local_command = pipeline::local_command(entry);
        if app.is_busy(entry.id) {
            entry.error = Some(pipeline::UNDER_WAY.into());
        }
    }
    Ok(page)
}

#[tauri::command(async)]
pub fn history_delete(app: Shared, ids: Vec<i64>) -> Result<()> {
    app.edits.clear();
    app.store.delete(&ids).map(drop)
}

#[tauri::command(async)]
pub fn history_clear(app: Shared) -> Result<()> {
    app.edits.clear();
    app.store.clear().map(drop)
}

#[tauri::command(async)]
pub fn history_retry(app: Shared, id: i64) -> Result<Entry> {
    let entry = pipeline::retry(&app, id);
    app.emit("history", ());
    entry
}

fn learning_enabled(app: &App) -> bool {
    let cfg = app.config();
    cfg.learn_words && cfg.retention != prosa_core::config::Retention::Never
}

#[tauri::command(async)]
pub fn history_uncertain(
    app: Shared,
    id: i64,
    expected: String,
) -> Result<Vec<prosa_core::store::Uncertain>> {
    app.store
        .history_uncertain(id, &expected, learning_enabled(&app))
}

#[tauri::command(async)]
pub fn history_correct(
    app: Shared,
    id: i64,
    index: usize,
    expected: String,
    word: String,
    learn: bool,
) -> Result<prosa_core::store::Correction> {
    let _busy = app.claim(id)?;
    app.store
        .history_correct(id, index, &expected, &word, learn && learning_enabled(&app))
}

#[tauri::command(async)]
pub fn history_uncorrect(app: Shared, id: i64, token: String) -> Result<Entry> {
    let _busy = app.claim(id)?;
    app.store.history_uncorrect(id, &token)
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
    let audio = audio.ok_or_else(|| storage(t!("o áudio deste item não foi guardado")))?;
    let Some(path) = ask_where(&handle, &format!("prosa-{audio}")) else {
        return Ok(None);
    };
    fs::copy(app.store.audio_dir().join(audio), &path).map_err(storage)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
pub fn save_file(
    handle: AppHandle,
    app: Shared,
    name: String,
    base64: String,
    task_revision: Option<u64>,
) -> Result<Option<String>> {
    let bytes = BASE64_STANDARD.decode(base64).map_err(storage)?;
    if name.to_ascii_lowercase().ends_with(".ics") || task_revision.is_some() {
        return crate::assistant::task_export::save(&app.assistant, task_revision, &bytes, || {
            ask_where(&handle, &name)
        })
        .map(|path| path.map(|p| p.to_string_lossy().into_owned()))
        .map_err(storage);
    }
    let Some(path) = ask_where(&handle, &name) else {
        return Ok(None);
    };
    fs::write(&path, bytes).map_err(storage)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
pub fn word_packs_list(app: Shared) -> Result<Vec<prosa_core::store::WordPack>> {
    app.store.word_packs()
}

#[tauri::command(async)]
pub fn word_pack_set(app: Shared, topic: String, lang: String, enabled: bool) -> Result<()> {
    app.store.word_pack_set(&topic, &lang, enabled)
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
        false => Err(storage(t!("a palavra não existe mais"))),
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
pub fn diagnostics(app: Shared) -> crate::diagnostics::Snapshot {
    local::refresh();
    app.diagnostics.snapshot()
}

#[tauri::command]
pub fn diagnostics_clear(app: Shared) {
    app.diagnostics.clear();
    app.emit("diagnostics-changed", ());
}

#[tauri::command(async)]
pub fn local_calibrate(app: Shared) -> Result<Vec<local::calibration::Measurement>> {
    let result = local::calibration::run(&app.config().stt);
    // O teste libera o motor ocioso antes de abrir o próximo.
    app.open_local();
    result
}

#[tauri::command]
pub fn local_calibrate_cancel() {
    local::calibration::cancel();
}

#[tauri::command]
pub fn voice_profile_reset(app: Shared) {
    app.voices.clear();
}

#[tauri::command(async)]
pub fn style_get(app: Shared) -> Result<StyleStatus> {
    Ok(StyleStatus {
        profiles: app.store.styles()?,
        remaining: pipeline::style_remaining(&app.store, &app.config())?,
    })
}

#[derive(Serialize)]
pub struct StyleStatus {
    profiles: Vec<Style>,
    remaining: std::collections::BTreeMap<&'static str, usize>,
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
    let (config, _reservation) = app.speech_config();
    let cfg = config.stt;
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
    /// A memória dos modelos é a de uma placa com memória própria.
    on_card: bool,
    devices: Vec<LocalDevice>,
    /// `id` do aparelho em uso; nulo enquanto nenhum modelo está aberto.
    device: Option<String>,
    ready: bool,
    opening: bool,
    /// O modelo aberto é o de antes: a troca espera o ditado em andamento.
    pending: bool,
    free: Option<u64>,
    lighter: Option<&'static str>,
    fell_back: bool,
    error: Option<String>,
    /// O modelo das legendas instantâneas do Assistente.
    instant: instant::Status,
}

#[derive(Serialize)]
struct LocalModel {
    id: &'static str,
    name: &'static str,
    note: &'static str,
    size: u64,
    /// No aparelho em que os ditados rodam agora, ou no que seria usado.
    memory: u64,
    licence: &'static str,
    installed: bool,
    /// Bytes de um download interrompido, que continua de onde parou.
    partial: u64,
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
    let cfg = app.config().stt;
    local::request_devices(&cfg);
    local::refresh();
    let state = local::state();
    let fell_back = local::fell_back();
    let found = local::devices();
    let preferred = if fell_back {
        "cpu"
    } else {
        cfg.local_device.trim()
    };
    let device = found
        .iter()
        .find(|d| d.id == preferred)
        .or_else(|| found.first());
    let best = device.map_or(&MODELS[2], model::recommended);
    // Se a placa falhou, quem trabalha é outro aparelho.
    let working = found
        .iter()
        .find(|d| state.device.as_ref() == Some(&d.id))
        .or(device);
    let chosen = local::chosen(&cfg);
    let models = MODELS.iter().map(|m| LocalModel {
        id: m.id,
        name: prosa_i18n::text(m.name),
        note: prosa_i18n::text(m.note),
        size: m.size,
        memory: working.map_or(m.memory, |d| m.memory_on(d)),
        licence: m.licence,
        installed: m.installed(local::dir()),
        partial: partial(m, local::dir()),
        recommended: m == best,
        chosen: Some(m) == chosen,
    });
    let open = state.device.is_some();
    let current = local::serves(&state, &cfg);
    LocalStatus {
        models: models.collect(),
        on_card: working.is_some_and(|d| !d.integrated && d.backend != prosa_local::Backend::Cpu),
        ready: open && current,
        pending: open && !current,
        opening: state.opening,
        free: free_space(local::dir()),
        lighter: state.lighter,
        fell_back,
        error: state.error,
        instant: instant::status(local::dir()),
        device: state.device,
        devices: if found.is_empty() {
            vec![LocalDevice {
                id: "cpu".into(),
                name: t!("Processador").into(),
            }]
        } else {
            found
                .iter()
                .map(|d| LocalDevice {
                    id: d.id.clone(),
                    name: d.name.clone(),
                })
                .collect()
        },
    }
}

/// Traz de volta à memória o modelo que saiu dela por falta de uso.
#[tauri::command(async)]
pub fn local_open(app: Shared) {
    app.open_local();
}

#[tauri::command(async)]
pub fn local_retry_gpu(app: Shared) -> Result<()> {
    local::retry_gpu()?;
    app.open_local();
    Ok(())
}

fn free_space(dir: &std::path::Path) -> Option<u64> {
    let dir = if dir.exists() { dir } else { dir.parent()? };
    #[cfg(unix)]
    {
        let stat = rustix::fs::statvfs(dir).ok()?;
        stat.f_bavail.checked_mul(stat.f_frsize)
    }
    #[cfg(windows)]
    {
        use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let path: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
        let mut bytes = 0;
        // O caminho termina em zero e o resultado tem espaço para um inteiro de 64 bits.
        let ok = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut bytes, null_mut(), null_mut()) };
        (ok != 0).then_some(bytes)
    }
}

pub(crate) fn partial(model: &model::Model, dir: &std::path::Path) -> u64 {
    if model.installed(dir) {
        return 0;
    }
    fs::metadata(dir.join(format!("{}.part", model.file)))
        .ok()
        .map(|m| m.len())
        .filter(|&n| n <= model.size)
        .unwrap_or(0)
}

fn check_space(model: &model::Model, dir: &std::path::Path, free: Option<u64>) -> Result<()> {
    if model.installed(dir) {
        return Ok(());
    }
    let done = partial(model, dir);
    if let Some(bytes) = free {
        let missing = (model.size - done).saturating_sub(bytes);
        if missing > 0 {
            return Err(storage(t!(
                "falta espaço para baixar o modelo. Libere mais {mb} MB e tente de novo",
                mb = missing.div_ceil(1_000_000)
            )));
        }
    }
    Ok(())
}

/// O download em andamento; um por vez.
static DOWNLOAD: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

struct Download(Arc<AtomicBool>);

impl Download {
    fn start() -> Result<Self> {
        let mut slot = lock(&DOWNLOAD);
        if slot.is_some() {
            return Err(storage(t!("aguarde o download em andamento terminar")));
        }
        let cancel = Arc::<AtomicBool>::default();
        *slot = Some(Arc::clone(&cancel));
        Ok(Self(cancel))
    }
}

impl Drop for Download {
    fn drop(&mut self) {
        *lock(&DOWNLOAD) = None;
    }
}

#[derive(Clone, Serialize)]
struct Progress {
    id: &'static str,
    done: u64,
    total: u64,
}

/// Volta quando o modelo está pronto para uso. O progresso vai no evento `download`.
#[tauri::command(async)]
pub fn local_download(app: Shared, id: String) -> Result<()> {
    let model = model::by_id(&id).ok_or(Error::Internal)?;
    let download = Download::start()?;
    check_space(model, local::dir(), free_space(local::dir()))?;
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
    let result = prosa_local::download(model, local::dir(), &download.0, &mut tell);
    drop(download);
    if let Err(e) = result {
        app.emit("local", ());
        return Err(e.into());
    }
    app.open_local();
    Ok(())
}

/// Baixa o modelo das legendas instantâneas. O evento `download` soma os três arquivos, e
/// `local_download_cancel` interrompe.
#[tauri::command(async)]
pub fn instant_download(app: Shared) -> Result<()> {
    let download = Download::start()?;
    let dir = local::dir();
    let free = free_space(dir);
    for file in &instant::FILES {
        check_space(file, dir, free)?;
    }
    let mut tell = |done, total| {
        app.emit(
            "download",
            Progress {
                id: instant::ID,
                done,
                total,
            },
        )
    };
    let result = instant::download(dir, &download.0, &mut tell);
    drop(download);
    app.emit("local", ());
    Ok(result?)
}

/// O que já chegou fica guardado para continuar depois.
#[tauri::command]
pub fn local_download_cancel() {
    if let Some(cancel) = lock(&DOWNLOAD).as_ref() {
        cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command(async)]
pub fn local_delete(app: Shared, id: String) -> Result<()> {
    let model = model::by_id(&id).ok_or(Error::Internal)?;
    let slot = lock(&DOWNLOAD);
    if slot.is_some() {
        return Err(storage(t!(
            "aguarde o download terminar antes de apagar o modelo"
        )));
    }
    let result = local::delete(model);
    drop(slot);
    app.open_local();
    result
}

#[tauri::command(async)]
pub fn test_llm(app: Shared) -> Result<String> {
    let cfg = app.config().llm;
    let key = app.llm_key(&cfg)?;
    let prompt = Prompt {
        system: t!("Você confirma que uma conexão funciona. Responda com uma frase curta.").into(),
        user: t!("Diga que está tudo funcionando.").into(),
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
    Err(Error::NotConfigured(t!("isto só existe no Linux").into()))
}

#[cfg(target_os = "linux")]
#[tauri::command(async)]
pub fn omarchy_setup(app: Shared) -> Result<String> {
    crate::hyprland::setup(&app.config().shortcuts)
}

/// `None` fora do Hyprland ou para quem ainda não gravou os atalhos nele.
#[tauri::command(async)]
pub fn omarchy_sync(app: Shared) -> Result<Option<String>> {
    #[cfg(target_os = "linux")]
    return crate::hyprland::sync(&app.config().shortcuts);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        Ok(None)
    }
}

#[tauri::command(async)]
pub fn update_status(app: Shared) -> updates::Status {
    updates::status(&app)
}

#[tauri::command]
pub async fn update_check(app: Shared<'_>) -> Result<()> {
    let app = Arc::clone(&app);
    updates::check(&app).await
}

/// Dá certo e o Prosa fecha: quem chamou só recebe resposta se algo falhar.
#[tauri::command]
pub async fn update_install(app: Shared<'_>) -> Result<()> {
    let app = Arc::clone(&app);
    updates::install(&app).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_does_not_expose_environment_values() {
        assert_eq!(desktop("user:gnome"), "GNOME");
        assert_eq!(desktop("/home/user/secret"), "Outro");
    }

    #[test]
    fn conta_so_o_que_falta_baixar() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert!(free_space(&dir.join("modelos")).is_some());
        let model = model::Model {
            size: 10,
            ..MODELS[0]
        };
        let part = dir.join(format!("{}.part", model.file));
        fs::write(&part, b"1234").unwrap();
        assert_eq!(partial(&model, dir), 4);
        assert!(check_space(&model, dir, Some(6)).is_ok());
        let err = check_space(&model, dir, Some(5)).unwrap_err();
        assert!(err.to_string().contains("falta espaço"));
        assert!(check_space(&model, dir, None).is_ok());
        fs::write(&part, [0; 11]).unwrap();
        assert!(check_space(&model, dir, Some(9)).is_err());
        fs::write(dir.join(model.file), [0; 10]).unwrap();
        assert!(check_space(&model, dir, Some(0)).is_ok());
    }

    #[test]
    fn cancelar_nao_libera_o_arquivo_antes_da_hora() {
        let first = Download::start().unwrap();
        assert!(Download::start().is_err());
        assert!(!first.0.load(Ordering::Relaxed));
        local_download_cancel();
        assert!(first.0.load(Ordering::Relaxed));
        assert!(Download::start().is_err());
        drop(first);
        assert!(Download::start().is_ok());
    }
}
