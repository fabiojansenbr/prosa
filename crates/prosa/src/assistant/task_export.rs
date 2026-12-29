use super::{lock, t, Mutex, Phase, Session};
use std::{fs, io, path::PathBuf};

pub(crate) fn save(
    assistant: &Mutex<Session>,
    revision: Option<u64>,
    bytes: &[u8],
    choose: impl FnOnce() -> Option<PathBuf>,
) -> io::Result<Option<PathBuf>> {
    let check = || {
        let session = lock(assistant);
        if session.view.phase != Phase::Review
            || session.content.writing
            || session.content.outdated
            || revision != Some(session.view.revision)
        {
            return Err(io::Error::other(t!(
                "A sessão mudou. Revise a tarefa novamente antes de salvar."
            )));
        }
        Ok(session)
    };

    // O seletor pode ficar aberto durante uma reanálise ou troca de sessão.
    drop(check()?);
    let Some(path) = choose() else {
        return Ok(None);
    };
    // Mantém a revisão estável entre a última conferência e a gravação do VTODO.
    let _session = check()?;
    fs::write(&path, bytes)?;
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review() -> Mutex<Session> {
        let mut session = Session::default();
        session.view.phase = Phase::Review;
        session.view.revision = 7;
        Mutex::new(session)
    }

    #[test]
    fn stale_or_missing_revision_never_opens_the_picker() {
        let session = review();
        let reject = |revision| {
            assert!(save(&session, revision, b"old", || panic!("unexpected picker")).is_err());
        };
        reject(None);
        reject(Some(6));
        lock(&session).content.writing = true;
        reject(Some(7));
        lock(&session).content.writing = false;
        lock(&session).content.outdated = true;
        reject(Some(7));
        lock(&session).content.outdated = false;
        lock(&session).view.phase = Phase::Idle;
        reject(Some(7));
    }

    #[test]
    fn reanalysis_in_picker_cannot_overwrite_a_file_even_if_already_finished() {
        let session = review();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.ics");
        fs::write(&path, b"original").unwrap();
        let result = save(&session, Some(7), b"stale", || {
            session.try_lock().unwrap().view.revision += 2;
            Some(path.clone())
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
        assert_eq!(save(&session, Some(9), b"cancel", || None).unwrap(), None);
        assert_eq!(fs::read(&path).unwrap(), b"original");
        save(&session, Some(9), b"current", || Some(path.clone())).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"current");
    }
}
