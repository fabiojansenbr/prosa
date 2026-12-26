//! O arquivo só pertence à instância que ganhou a trava do app.
use crate::{Error, Result};
use prosa_i18n::t;
use std::{
    fs, io,
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

static GUARD: OnceLock<Mutex<Guard>> = OnceLock::new();

struct Guard {
    path: PathBuf,
    users: usize,
    failed: bool,
    closing: bool,
}

fn storage(e: io::Error) -> Error {
    Error::Storage(t!(
        "não consegui registrar o uso da placa de vídeo ({motivo})",
        motivo = e
    ))
}

impl Guard {
    fn new(path: PathBuf) -> Self {
        Self {
            failed: path.exists(),
            path,
            users: 0,
            closing: false,
        }
    }

    fn enter(&mut self) -> Result<()> {
        if self.closing || self.failed {
            return Err(Error::Cancelled);
        }
        if self.users == 0 {
            fs::write(&self.path, b"").map_err(storage)?;
        }
        self.users += 1;
        Ok(())
    }

    fn leave(&mut self) {
        self.users -= 1;
        if self.users == 0 && !self.closing {
            if let Err(e) = fs::remove_file(&self.path) {
                eprintln!("prosa: {}", storage(e));
            }
        }
    }

    fn retry(&mut self) -> Result<()> {
        if self.failed {
            match fs::remove_file(&self.path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(storage(e)),
                _ => self.failed = false,
            }
        }
        Ok(())
    }

    fn close(&mut self) {
        self.closing = true;
        // Não apagar o registro de uma queda anterior. Só a pessoa pode liberar a placa.
        if self.users > 0 {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) fn init(path: PathBuf) {
    GUARD.get_or_init(|| Mutex::new(Guard::new(path)));
}

pub(super) fn failed() -> bool {
    GUARD.get().is_some_and(|g| super::lock(g).failed)
}

pub(super) fn retry() -> Result<()> {
    if let Some(g) = GUARD.get() {
        super::lock(g).retry()?;
    }
    Ok(())
}

pub(super) fn close() {
    if let Some(g) = GUARD.get() {
        super::lock(g).close();
    }
}

pub(super) struct Use(&'static Mutex<Guard>);

pub(super) fn protect(gpu: bool) -> Result<Option<Use>> {
    let Some(g) = GUARD.get().filter(|_| gpu) else {
        return Ok(None);
    };
    super::lock(g).enter()?;
    Ok(Some(Use(g)))
}

impl Drop for Use {
    fn drop(&mut self) {
        super::lock(self.0).leave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queda_bloqueia_ate_a_pessoa_tentar_de_novo() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("placa");
        let mut first = Guard::new(file.clone());
        first.enter().unwrap();
        first.enter().unwrap();
        first.leave();
        assert!(file.exists());
        first.leave();
        assert!(!file.exists());
        first.enter().unwrap();
        let mut next = Guard::new(file.clone());
        assert!(next.failed);
        assert!(next.enter().is_err());
        next.close();
        let mut retry = Guard::new(file.clone());
        retry.retry().unwrap();
        assert!(!file.exists());
        retry.enter().unwrap();
        retry.close();
        assert!(retry.enter().is_err());
        retry.leave();
        assert!(!Guard::new(file).failed);
    }
}
