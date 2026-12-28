//! Onde o Prosa guarda cada coisa. `PROSA_HOME` junta tudo numa pasta só, para testes e uso
//! portátil.
use interprocess::local_socket::{prelude::*, Name};
use std::{env, fs, io, path::PathBuf};

/// Somente o binário de teste do Omarchy. Definir uma variável ao abrir o
/// Prosa instalado não muda a identidade dele.
pub const PREVIEW: bool = cfg!(target_os = "linux") && option_env!("PROSA_OMARCHY_TESTE").is_some();

pub const TITLE: &str = if PREVIEW { "Prosa Assistente" } else { "Prosa" };

/// O perfil acompanha a versão física, inclusive quando o lançador muda de destino.
/// Não usar PROSA_HOME herdado nem recorrer às pastas da instalação principal.
pub fn init_preview() -> io::Result<()> {
    let dir = env::current_exe()?
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)?
        .to_owned();
    let profile = dir.join("perfil");
    if !dir.join(".prosa-assistente").is_file() || profile.canonicalize()? != profile {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // Antes de iniciar qualquer thread. A plataforma também usa PROSA_HOME para áudio.
    unsafe {
        env::set_var("PROSA_HOME", profile);
    }
    Ok(())
}

fn portable() -> Option<PathBuf> {
    env::var_os("PROSA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn within(base: Option<PathBuf>) -> PathBuf {
    portable().unwrap_or_else(|| base.unwrap_or_else(env::temp_dir).join("prosa"))
}

pub fn config_dir() -> PathBuf {
    within(dirs::config_dir())
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

/// O idioma vem antes de tudo que mostra texto, inclusive na linha de comando.
pub fn load_language() {
    #[derive(serde::Deserialize)]
    struct Saved {
        interface: Option<String>,
    }
    let saved = fs::read(config_file())
        .ok()
        .and_then(|text| serde_json::from_slice::<Saved>(&text).ok());
    // Um arquivo sem o campo é de quando só havia português.
    let setting = saved.map_or(String::new(), |s| s.interface.unwrap_or("pt".into()));
    prosa_i18n::set(prosa_i18n::Lang::choose(&setting));
}

pub fn data_dir() -> PathBuf {
    within(dirs::data_local_dir())
}

/// Pasta que só o usuário acessa e que some ao sair da sessão, onde o sistema tem uma.
fn runtime_dir() -> PathBuf {
    portable()
        .or_else(dirs::runtime_dir)
        .unwrap_or_else(data_dir)
}

/// Junto dos dados, que é o que a trava protege: duas sessões do mesmo usuário podem ter pastas de
/// execução diferentes.
pub fn lock_file() -> PathBuf {
    data_dir().join("prosa.lock")
}

#[cfg(unix)]
pub fn socket_file() -> PathBuf {
    runtime_dir().join("prosa.sock")
}

#[cfg(unix)]
pub fn socket() -> io::Result<Name<'static>> {
    use interprocess::local_socket::GenericFilePath;
    socket_file().to_fs_name::<GenericFilePath>()
}

/// O pipe é do computador inteiro; o nome do usuário evita encontrar o Prosa de outra conta.
#[cfg(windows)]
pub fn socket() -> io::Result<Name<'static>> {
    use interprocess::local_socket::GenericNamespaced;
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    runtime_dir().hash(&mut hasher);
    format!("prosa-{:016x}", hasher.finish()).to_ns_name::<GenericNamespaced>()
}

pub fn prepare() -> io::Result<()> {
    for dir in [config_dir(), data_dir(), runtime_dir()] {
        fs::create_dir_all(dir)?;
    }
    Ok(())
}
