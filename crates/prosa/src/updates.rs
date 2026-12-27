//! Versões novas: procura, avisa e instala. A lista sai da página de versões do GitHub, e nada do
//! usuário vai no pedido. Um pacote só é instalado se tiver a assinatura do projeto.
use crate::{
    app::{lock, now_ms, App, Notice, Phase as Engine},
    engine::Msg,
    panels, paths,
};
use prosa_core::{config::UpdateMode, Error, Result};
use prosa_i18n::t;
use serde::Serialize;
use std::{
    env, fs,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex, OnceLock},
    thread,
    time::Duration,
};
use tauri::{async_runtime, AppHandle, Manager};
use tauri_plugin_updater::{Error as Failure, Update, Updater, UpdaterExt};

/// Quem é aberto no lugar da versão antiga espera ela soltar a trava dos dados.
pub const SUCCESSOR: &str = "PROSA_SUCESSOR";
const MINUTE: Duration = Duration::from_secs(60);
const HOUR_MS: i64 = 3_600_000;

/// Como esta cópia do Prosa recebe uma versão nova.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// Pelo pacman, que pede a senha de administrador.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Package,
    /// O próprio app se troca.
    App,
    /// Só pela página de versões: foi compilado ou copiado à mão.
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Checking,
    Downloading,
    Installing,
}

/// Evento `update`.
#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub way: Way,
    /// Se dá para instalar sem ninguém por perto.
    pub auto: bool,
    pub phase: Phase,
    /// A versão nova, se há uma.
    pub version: Option<String>,
    pub checked_at: Option<i64>,
    pub done: u64,
    pub total: u64,
    /// O que rodar no terminal quando a autorização do sistema não pôde ser pedida.
    pub command: Option<String>,
}

#[derive(Default)]
pub struct Updates(Mutex<Inner>);

struct Inner {
    phase: Phase,
    update: Option<Update>,
    checked_at: Option<i64>,
    done: u64,
    total: u64,
    command: Option<String>,
    /// O instalador do Windows já mandou o Prosa parar.
    stopped: bool,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            update: None,
            checked_at: None,
            done: 0,
            total: 0,
            command: None,
            stopped: false,
        }
    }
}

/// Devolve a fase a `Idle` por qualquer saída.
struct Work<'a>(&'a App);

impl<'a> Work<'a> {
    fn begin(app: &'a App, phase: Phase) -> Option<Self> {
        {
            let mut inner = lock(&app.updates.0);
            if inner.phase != Phase::Idle {
                return None;
            }
            inner.phase = phase;
        }
        tell(app);
        Some(Self(app))
    }
}

impl Drop for Work<'_> {
    fn drop(&mut self) {
        lock(&self.0.updates.0).phase = Phase::Idle;
        tell(self.0);
    }
}

fn tell(app: &App) {
    app.emit("update", status(app));
}

pub fn status(app: &App) -> Status {
    let way = way();
    let inner = lock(&app.updates.0);
    Status {
        way,
        // No macOS a troca pode custar as permissões, e no Linux ela pede a senha.
        auto: cfg!(windows) && way == Way::App,
        phase: inner.phase,
        version: inner.update.as_ref().map(|u| u.version.clone()),
        checked_at: inner.checked_at,
        done: inner.done,
        total: inner.total,
        command: inner.command.clone(),
    }
}

fn way() -> Way {
    static WAY: OnceLock<Way> = OnceLock::new();
    *WAY.get_or_init(find_way)
}

#[cfg(target_os = "linux")]
const INSTALLED: &str = "/usr/lib/prosa/prosa";
/// Roda como root: `packaging/aur/instalar-pacote`.
#[cfg(target_os = "linux")]
const INSTALLER: &str = "/usr/lib/prosa/instalar-pacote";

#[cfg(target_os = "linux")]
fn find_way() -> Way {
    let ours = env::current_exe().is_ok_and(|exe| exe.as_os_str() == INSTALLED);
    let owner = || Command::new("pacman").args(["-Qqo", INSTALLED]).output();
    if ours && owner().is_ok_and(|o| o.status.success() && o.stdout.trim_ascii() == b"prosa") {
        Way::Package
    } else {
        Way::Manual
    }
}

#[cfg(target_os = "macos")]
fn find_way() -> Way {
    match bundle() {
        // Aberto direto do download, o macOS o roda de uma pasta só de leitura.
        Some(app) if !app.to_string_lossy().contains("/AppTranslocation/") => Way::App,
        _ => Way::Manual,
    }
}

#[cfg(target_os = "macos")]
fn bundle() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let app = exe.parent()?.parent()?.parent()?;
    (app.extension()? == "app").then(|| app.to_owned())
}

#[cfg(windows)]
fn find_way() -> Way {
    use tauri::utils::{config::BundleType, platform::bundle_type};
    match bundle_type() {
        Some(BundleType::Nsis) => Way::App,
        _ => Way::Manual,
    }
}

fn failure(error: Failure) -> Error {
    match error {
        Failure::Reqwest(_) | Failure::Network(_) => Error::Network("GitHub".into()),
        Failure::ReleaseNotFound => {
            Error::Update(t!("não encontrei a lista de versões no GitHub").into())
        }
        Failure::Minisign(_)
        | Failure::Base64(_)
        | Failure::SignatureUtf8(_)
        | Failure::MissingSignedVersion
        | Failure::SignedVersionMismatch { .. } => {
            Error::Update(t!("o arquivo baixado não tem a assinatura do projeto").into())
        }
        other => Error::Update(other.to_string()),
    }
}

fn updater(handle: &AppHandle) -> std::result::Result<Updater, Failure> {
    let exiting = handle.clone();
    let mut builder = handle
        .updater_builder()
        .configure_client(|client| client.connect_timeout(MINUTE / 3).read_timeout(MINUTE))
        // No Windows quem encerra este processo é a própria instalação.
        .on_before_exit(move || {
            if let Some(app) = exiting.try_state::<Arc<App>>() {
                lock(&app.updates.0).stopped = true;
                app.shutdown();
            }
        });
    if cfg!(target_os = "linux") {
        builder = builder.target(format!("arch-{}", env::consts::ARCH));
    }
    // Só para ensaiar uma atualização com um servidor e uma chave de teste.
    #[cfg(debug_assertions)]
    if let (Ok(url), Ok(key)) = (
        env::var("PROSA_ENSAIO_LISTA"),
        env::var("PROSA_ENSAIO_CHAVE"),
    ) {
        builder = builder.pubkey(key).endpoints(vec![url.parse()?])?;
    }
    builder.build()
}

/// `Ok` também quando já há uma procura ou uma instalação em andamento.
pub async fn check(app: &App) -> Result<()> {
    if paths::PREVIEW {
        return Err(Error::Internal);
    }
    let Some(_work) = Work::begin(app, Phase::Checking) else {
        return Ok(());
    };
    let found = match updater(&app.handle).map_err(failure)?.check().await {
        Ok(found) => found,
        // Saiu versão nova, mas sem pacote para este sistema.
        Err(Failure::TargetNotFound(_) | Failure::TargetsNotFound(_)) => None,
        Err(e) => return Err(failure(e)),
    };
    let mut inner = lock(&app.updates.0);
    let old = inner.update.as_ref().map(|u| u.version.clone());
    if found.as_ref().map(|u| &u.version) != old.as_ref() {
        inner.command = None;
    }
    inner.update = found;
    inner.checked_at = Some(now_ms());
    Ok(())
}

/// Baixa, confere, espera o ditado em andamento, instala e abre a versão nova.
pub async fn install(app: &Arc<App>) -> Result<()> {
    if way() == Way::Manual {
        return Err(Error::Internal);
    }
    let Some(update) = lock(&app.updates.0).update.clone() else {
        return Err(Error::Internal);
    };
    let Some(_work) = Work::begin(app, Phase::Downloading) else {
        return Ok(());
    };
    let (mut done, mut shown) = (0u64, 0u64);
    let bytes = update
        .download(
            |chunk, total| {
                done += chunk as u64;
                let total = total.unwrap_or(0);
                if done - shown >= (total / 100).max(1 << 18) || done == total {
                    shown = done;
                    let mut inner = lock(&app.updates.0);
                    (inner.done, inner.total) = (done, total);
                    drop(inner);
                    tell(app);
                }
            },
            || {},
        )
        .await
        .map_err(failure)?;
    lock(&app.updates.0).phase = Phase::Installing;
    tell(app);
    let app = Arc::clone(app);
    async_runtime::spawn_blocking(move || {
        while app.status().state.phase != Engine::Idle || lock(&app.assistant).has_session() {
            thread::sleep(Duration::from_millis(300));
        }
        let replaced = replace(&app, &update, &bytes);
        // Parado e sem versão nova, o Prosa não ditaria mais: a versão atual volta.
        if replaced.is_err() && lock(&app.updates.0).stopped {
            let _ = fs::write(refused(), &update.version);
            restart(&app.handle)?;
        }
        replaced?;
        restart(&app.handle)
    })
    .await
    .map_err(|_| Error::Internal)?
}

fn blocked(e: impl ToString) -> Error {
    Error::Update(e.to_string())
}

#[cfg(not(target_os = "linux"))]
fn replace(_: &App, update: &Update, bytes: &[u8]) -> Result<()> {
    update.install(bytes).map_err(failure)
}

/// A versão cujo instalador não abriu; ela não é tentada de novo sem a pessoa pedir.
fn refused() -> PathBuf {
    paths::data_dir().join("versao-recusada")
}

fn downloads() -> PathBuf {
    paths::data_dir().join("atualizacao")
}

#[cfg(target_os = "linux")]
fn replace(app: &App, update: &Update, bytes: &[u8]) -> Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    let dir = downloads();
    fs::create_dir_all(&dir).map_err(blocked)?;
    let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(blocked)?;
    file.write_all(bytes).map_err(blocked)?;
    let path = dir.join(format!("prosa-{}.pkg.tar.zst", update.version));
    file.persist(&path).map_err(blocked)?;
    // O arquivo ainda pode mudar até a pessoa digitar a senha; a soma do que foi conferido, não.
    let sum = format!("{:x}", Sha256::digest(bytes));
    let ran = Command::new("pkexec")
        .arg(INSTALLER)
        .arg(&path)
        .arg(&sum)
        .env("LC_ALL", "C.UTF-8")
        .output();
    let result = match ran {
        Ok(out) if out.status.success() => return Ok(()),
        // A pessoa fechou a janela da senha.
        Ok(out) if out.status.code() == Some(126) => Err(Error::Cancelled),
        Ok(out) if out.status.code() == Some(127) => Err(blocked(t!(
            "o sistema não pôde pedir a senha de administrador"
        ))),
        Ok(out) => Err(blocked(reason(&String::from_utf8_lossy(&out.stderr)))),
        Err(_) => Err(blocked(t!(
            "o sistema não pôde pedir a senha de administrador"
        ))),
    };
    lock(&app.updates.0).command = Some(format!("sudo {INSTALLER} {} {sum}", quoted(&path)));
    result
}

/// Para colar num terminal.
#[cfg(any(target_os = "linux", test))]
fn quoted(path: &std::path::Path) -> String {
    let path = path.to_string_lossy();
    if path.contains(|c: char| !c.is_alphanumeric() && !"/._-+".contains(c)) {
        format!("'{}'", path.replace('\'', r"'\''"))
    } else {
        path.into()
    }
}

/// O primeiro erro que o pacman disse; os outros costumam ser consequência.
#[cfg(any(target_os = "linux", test))]
fn reason(stderr: &str) -> String {
    let mut lines = stderr.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.clone().find_map(|l| l.strip_prefix("error: "));
    first
        .or_else(|| lines.next_back())
        .unwrap_or("pacman")
        .to_owned()
}

fn restart(handle: &AppHandle) -> Result<()> {
    // Quem estava com a janela aberta a encontra aberta de novo.
    let hidden = !panels::main_open(handle);
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut open = Command::new("/usr/bin/open");
        open.args(["-n", "--env", &format!("{SUCCESSOR}=1")])
            .arg(bundle().ok_or(Error::Internal)?);
        if hidden {
            open.args(["--args", crate::cli::HIDDEN]);
        }
        open
    };
    #[cfg(not(target_os = "macos"))]
    let mut command = {
        // O arquivo que está rodando já foi trocado: o caminho dele não serve mais.
        #[cfg(target_os = "linux")]
        let exe = PathBuf::from(INSTALLED);
        #[cfg(not(target_os = "linux"))]
        let exe = env::current_exe().map_err(blocked)?;
        let mut open = Command::new(exe);
        open.env(SUCCESSOR, "1").env_remove(crate::HIDDEN);
        if hidden {
            open.arg(crate::cli::HIDDEN);
        }
        open
    };
    // O `open` só volta depois de o macOS aceitar abrir o app.
    #[cfg(target_os = "macos")]
    if !command.status().map_err(blocked)?.success() {
        return Err(blocked(t!("o macOS não abriu a versão nova")));
    }
    #[cfg(not(target_os = "macos"))]
    command.spawn().map_err(blocked)?;
    handle.exit(0);
    Ok(())
}

/// Um aviso por versão, mesmo que o Prosa seja aberto muitas vezes até a pessoa atualizar.
fn announce(app: &App, version: &str) {
    let file = paths::data_dir().join("versao-avisada");
    if fs::read_to_string(&file).is_ok_and(|seen| seen == version) {
        return;
    }
    let _ = fs::write(&file, version);
    app.send(Msg::Notice(Notice {
        text: t!(
            "O Prosa {versao} já saiu. Abra o Prosa para atualizar.",
            versao = version
        ),
        undo: None,
    }));
}

/// Procura um minuto depois de abrir e uma vez por dia; sem conexão, tenta de novo em uma hora.
/// O relógio é o do calendário: o outro para enquanto o computador dorme.
pub fn watch(app: &Arc<App>) {
    let app = Arc::clone(app);
    thread::spawn(move || {
        let _ = fs::remove_dir_all(downloads());
        let (mut next_check, mut next_install) = (0, 0);
        loop {
            thread::sleep(MINUTE);
            let mode = app.config().updates;
            if mode == UpdateMode::Never {
                continue;
            }
            if now_ms() >= next_check {
                let result = async_runtime::block_on(check(&app));
                next_check = now_ms()
                    + if result.is_ok() {
                        24 * HOUR_MS
                    } else {
                        HOUR_MS
                    };
                if let Err(e) = result {
                    eprintln!("prosa: {e}");
                }
            }
            let Status { version, auto, .. } = status(&app);
            let Some(version) = version else { continue };
            let failed = fs::read_to_string(refused()).is_ok_and(|v| v == version);
            if !auto || failed || mode != UpdateMode::Auto {
                announce(&app, &version);
            } else if now_ms() >= next_install && app.unattended() {
                if let Err(e) = async_runtime::block_on(install(&app)) {
                    eprintln!("prosa: {e}");
                    next_install = now_ms() + HOUR_MS;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_command_survives_odd_folders() {
        assert_eq!(quoted(Path::new("/home/ana/a.zst")), "/home/ana/a.zst");
        assert_eq!(quoted(Path::new("/home/d'or/a b")), r"'/home/d'\''or/a b'");
    }

    #[test]
    fn pacman_errors_are_summed_up() {
        let text = "loading packages...\nerror: failed to init transaction (unable to lock database)\nerror: could not lock database: File exists\n";
        assert_eq!(
            reason(text),
            "failed to init transaction (unable to lock database)"
        );
        assert_eq!(reason("algo\n\n"), "algo");
        assert_eq!(reason(""), "pacman");
    }
}
