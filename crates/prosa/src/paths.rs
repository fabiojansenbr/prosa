//! Onde o Prosa guarda cada coisa. `PROSA_HOME` junta tudo numa pasta só, para testes e uso
//! portátil.
use interprocess::local_socket::{prelude::*, Name};
use std::{env, fs, io, path::PathBuf};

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
