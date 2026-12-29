//! A janela pede o seletor do sistema. Não recebe um caminho para ler depois.
//! Só as grafias da última prévia ficam autorizadas, até confirmar ou descartar.
use crate::app::{lock, App};
use prosa_core::{
    project_words::{scan, Candidate, Scan},
    store::{Import, ProjectBatch, Store},
};
use prosa_i18n::t;
use serde::Serialize;
use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex},
};
use tauri::State;
use tauri_plugin_dialog::DialogExt;

type Shared<'a> = State<'a, Arc<App>>;

#[derive(Serialize)]
pub struct Preview {
    token: String,
    name: String,
    files: usize,
    limited: bool,
    existing: usize,
    terms: Vec<Candidate>,
}

#[derive(Default)]
struct Pending {
    generation: u64,
    allowed: Vec<String>,
}

#[derive(Default)]
pub struct Session(Mutex<Pending>);

fn expired() -> String {
    t!("A seleção não é mais válida. Escolha a pasta de novo.").into()
}

fn invalid_folder() -> String {
    t!("Não foi possível preparar esta pasta.").into()
}

impl Session {
    /// Invalida inclusive uma leitura que ainda não terminou ao fechar a janela.
    pub fn clear(&self) -> u64 {
        let mut state = lock(&self.0);
        state.generation += 1;
        state.allowed.clear();
        state.generation
    }

    fn prepare(&self, generation: u64, path: &Path, store: &Store) -> Result<Preview, String> {
        if lock(&self.0).generation != generation {
            return Err(expired());
        }
        let known = store.project_known().map_err(|e| e.to_string())?;
        let Scan {
            files,
            limited,
            terms,
            existing,
        } = scan(path, &known).ok_or_else(invalid_folder)?;
        let mut state = lock(&self.0);
        if state.generation != generation {
            return Err(expired());
        }
        state.allowed = terms.iter().map(|term| term.word.clone()).collect();
        Ok(Preview {
            token: generation.to_string(),
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            files,
            limited,
            existing,
            terms,
        })
    }

    fn discard(&self, token: &str) {
        let mut state = lock(&self.0);
        if token == state.generation.to_string() {
            state.allowed.clear();
        }
    }

    fn apply(&self, token: &str, words: &[String], store: &Store) -> Result<Import, String> {
        let mut allowed = {
            let mut state = lock(&self.0);
            if token != state.generation.to_string() {
                return Err(expired());
            }
            std::mem::take(&mut state.allowed)
        };
        if words.is_empty() || words.len() > allowed.len() {
            return Err(expired());
        }
        // Só persistir grafias da prévia, na ordem de relevância da leitura.
        // A quantidade só coincide quando a seleção é um subconjunto sem repetições.
        let selected: HashSet<_> = words.iter().collect();
        allowed.retain(|word| selected.contains(word));
        if allowed.len() != words.len() {
            return Err(expired());
        }
        store.project_import(&allowed).map_err(|e| e.to_string())
    }
}

#[tauri::command(async)]
pub fn project_words_pick(app: Shared) -> Result<Option<Preview>, String> {
    let generation = app.project_words.clear();
    let Some(folder) = app.handle.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let path = folder.into_path().map_err(|_| invalid_folder())?;
    app.project_words
        .prepare(generation, &path, &app.store)
        .map(Some)
}

#[tauri::command]
pub fn project_words_discard(app: Shared, token: String) {
    app.project_words.discard(&token);
}

#[tauri::command(async)]
pub fn project_words_apply(
    app: Shared,
    token: String,
    words: Vec<String>,
) -> Result<Import, String> {
    app.project_words.apply(&token, &words, &app.store)
}

#[tauri::command(async)]
pub fn project_words_list(app: Shared) -> prosa_core::Result<Vec<ProjectBatch>> {
    app.store.project_batches()
}

#[tauri::command(async)]
pub fn project_words_remove(app: Shared, id: i64) -> prosa_core::Result<usize> {
    app.store.project_remove(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use prosa_core::store::{WordFilter, WordSource};
    use std::fs;

    struct Fixture {
        _dir: tempfile::TempDir,
        folder: std::path::PathBuf,
        session: Session,
        store: Store,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::open(&dir.path().join("dictionary.db")).unwrap();
            let folder = dir.path().join("projeto");
            fs::create_dir(&folder).unwrap();
            fs::write(
                folder.join("modelo.ts"),
                "export class PedidoCliente {}\nexport function calcularTotal() { return 99; }\n",
            )
            .unwrap();
            Self {
                _dir: dir,
                folder,
                store,
                session: Session::default(),
            }
        }

        fn pick(&self) -> Preview {
            self.session
                .prepare(self.session.clear(), &self.folder, &self.store)
                .unwrap()
        }

        fn apply(&self, token: &str, words: &[&str]) -> Result<Import, String> {
            let words = words.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            self.session.apply(token, &words, &self.store)
        }
    }

    #[test]
    fn preview_and_selection_are_local_until_confirmed_once() {
        let f = Fixture::new();
        let preview = f.pick();
        assert_eq!(preview.name, "projeto");
        assert_eq!(preview.files, 1);
        assert_eq!(preview.existing, 0);
        let json = serde_json::to_string(&preview).unwrap();
        for forbidden in ["modelo.ts", "return", "export", f.folder.to_str().unwrap()] {
            assert!(!json.contains(forbidden), "{json}");
        }
        for word in ["PedidoCliente", "calcularTotal"] {
            assert!(preview.terms.iter().any(|term| term.word == word));
        }
        assert!(f.store.vocabulary("editor", "").unwrap().words.is_empty());
        assert!(f.store.project_batches().unwrap().is_empty());
        // A confirmação usa só palavras da prévia, mesmo sem a pasta original.
        fs::remove_file(f.folder.join("modelo.ts")).unwrap();
        let result = f.apply(&preview.token, &["PedidoCliente"]).unwrap();
        assert_eq!(
            result,
            Import {
                added: 1,
                skipped: 0
            }
        );
        assert!(f.apply(&preview.token, &["calcularTotal"]).is_err());
        let hints = f.store.vocabulary("editor", "").unwrap();
        assert_eq!(hints.words, ["PedidoCliente"]);
        assert_eq!(
            prosa_core::text::developer_text("código biblioteca pedidocliente", &hints.words)
                .unwrap(),
            "PedidoCliente"
        );
        let batch = f.store.project_batches().unwrap().pop().unwrap();
        assert_eq!(f.store.project_remove(batch.id).unwrap(), 1);
        assert!(f.store.vocabulary("editor", "").unwrap().words.is_empty());
    }

    #[test]
    fn confirmation_preserves_relevance_even_when_picked_in_reverse_order() {
        let f = Fixture::new();
        fs::write(
            f.folder.join("outro.ts"),
            "export function calcularTotal() {}",
        )
        .unwrap();
        let p = f.pick();
        assert_eq!(p.terms[0].word, "calcularTotal");
        assert_eq!(p.terms[0].count, 2);
        f.apply(&p.token, &["PedidoCliente", "calcularTotal"])
            .unwrap();
        assert_eq!(
            f.store.vocabulary("", "").unwrap().words,
            ["calcularTotal", "PedidoCliente"]
        );
    }

    #[test]
    fn no_partial_inserts_for_unknown_repeated_or_tampered_terms() {
        let f = Fixture::new();
        for invalid in [
            vec![],
            vec!["PedidoCliente", "OutroNome"],
            vec!["PedidoCliente", "PedidoCliente"],
            vec!["pedidocliente"],
            vec!["PedidoCliente "],
        ] {
            let p = f.pick();
            assert!(f.apply(&p.token, &invalid).is_err());
        }
        assert!(f.store.words(WordFilter::All, "").unwrap().is_empty());
    }

    #[test]
    fn cancelled_stale_and_late_selections_cannot_replace_a_new_preview() {
        let f = Fixture::new();
        let first = f.pick();
        f.session.discard(&first.token);
        assert!(f.apply(&first.token, &["PedidoCliente"]).is_err());
        let old = f.pick();
        let generation = f.session.clear();
        let current = f.pick();
        assert!(f.session.prepare(generation, &f.folder, &f.store).is_err());
        f.session.discard(&old.token);
        assert!(f.apply(&old.token, &["PedidoCliente"]).is_err());
        assert!(f.apply(&current.token, &["PedidoCliente"]).is_ok());
        let last = f.pick();
        f.session.clear();
        assert!(f.apply(&last.token, &["calcularTotal"]).is_err());
        assert_eq!(f.store.vocabulary("", "").unwrap().words, ["PedidoCliente"]);
    }

    #[test]
    fn existing_words_and_changes_since_preview_never_belong_to_the_batch() {
        let f = Fixture::new();
        f.store
            .word_add("pedidocliente", WordSource::Manual)
            .unwrap();
        let p = f.pick();
        assert_eq!(p.existing, 1);
        assert!(p.terms.iter().all(|t| t.word != "PedidoCliente"));
        f.store.word_add("calcularTotal", WordSource::Auto).unwrap();
        assert_eq!(
            f.apply(&p.token, &["calcularTotal"]).unwrap(),
            Import {
                added: 0,
                skipped: 1
            }
        );
        assert!(f.store.project_batches().unwrap().is_empty());
        assert_eq!(f.store.words(WordFilter::All, "").unwrap().len(), 2);
    }
}
