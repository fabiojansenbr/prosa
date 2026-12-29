//! Atalhos de texto. O conteúdo não faz parte de Config, do vocabulário ou de prompts.
use crate::app::{lock, App};
use prosa_core::{platform::Target, text, Error, Result};
use prosa_i18n::t;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::File,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};
use tauri::State;

const MAX_COUNT: usize = 100;
const MAX_FILE: u64 = 2 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snippet {
    name: String,
    text: String,
}

#[derive(Default, Clone, Serialize)]
pub struct List {
    revision: u32,
    items: Vec<Snippet>,
}

#[derive(Default)]
struct Index {
    list: List,
    names: HashMap<String, usize>,
    changed: Option<Instant>,
}

pub struct Snippets {
    file: PathBuf,
    state: Mutex<Option<Index>>,
}

fn storage() -> Error {
    Error::Storage(t!("Não foi possível acessar os atalhos de texto locais.").into())
}

fn key(name: &str) -> String {
    text::fold(&name.split_whitespace().collect::<Vec<_>>().join(" "))
}

const PREFIXES: [&str; 3] = [
    "inserir meu atalho de texto",
    "insert my saved text shortcut",
    "insertar mi atajo de texto",
];

// Expandir exige a frase exata, sem pontuação entre o prefixo e o nome.
fn spoken(raw: &str) -> Option<String> {
    if raw.len() > 512 {
        return None;
    }
    let folded = key(raw.trim().trim_end_matches(['.', '!', '?', '…']));
    PREFIXES.iter().find_map(|prefix| {
        folded
            .strip_prefix(prefix)?
            .strip_prefix(' ')
            .map(str::to_owned)
    })
}

// O motor pode pontuar a frase ou trocar a última palavra do comando
// ("texto" por "testa"). As quatro primeiras já reservam o ditado para
// tratamento local. Somente spoken aceita a expansão, com o prefixo inteiro.
pub(crate) fn is_request(raw: &str) -> bool {
    let words = raw
        .split(|c: char| !c.is_alphanumeric() && !('\u{300}'..='\u{36f}').contains(&c))
        .filter(|s| !s.is_empty());
    PREFIXES.iter().any(|prefix| {
        let mut input = words.clone();
        prefix.split_whitespace().take(4).all(|expected| {
            input
                .next()
                .is_some_and(|word| text::fold(word) == expected)
        })
    })
}

// O título cobre terminais integrados identificados pelo editor.
pub(crate) fn safe(target: &Target) -> bool {
    !target.terminal
        && !target.app.is_empty()
        && !target.id.is_empty()
        && target.editable != Some(false)
        && ![&target.app, &target.title].iter().any(|part| {
            part.split(|ch: char| !ch.is_alphanumeric()).any(|word| {
                matches!(
                    word.to_ascii_lowercase().as_str(),
                    "terminal" | "powershell" | "pwsh" | "cmd" | "bash" | "zsh" | "fish"
                )
            })
        })
}

pub fn check_focus(target: &Target, current: &Target) -> Result<()> {
    if target.id != current.id
        || target.app != current.app
        || target.title != current.title
        || !safe(target)
        || !safe(current)
    {
        return Err(Error::Insert(
            t!("O atalho de texto exige um campo em foco fora do terminal.").into(),
        ));
    }
    Ok(())
}

impl Index {
    fn new(mut items: Vec<Snippet>) -> Result<Self> {
        if items.len() > MAX_COUNT {
            return Err(Error::Storage(
                t!("É possível guardar até 100 atalhos de texto.").into(),
            ));
        }
        let mut names = HashMap::new();
        for (i, item) in items.iter_mut().enumerate() {
            item.name = item.name.split_whitespace().collect::<Vec<_>>().join(" ");
            item.text = item.text.replace("\r\n", "\n");
            let name = key(&item.name);
            if name.is_empty()
                || item.name.chars().count() > 64
                || !name.chars().all(|c| c.is_alphanumeric() || c == ' ')
                || item.text.trim().is_empty()
                || item.text.chars().count() > 4000
                || item.text.chars().any(|c| c.is_control() && c != '\n')
            {
                return Err(Error::Storage(
                    t!("Confira o nome e o texto do atalho.").into(),
                ));
            }
            if names.insert(name, i).is_some() {
                return Err(Error::Storage(
                    t!("Já existe um atalho de texto com esse nome.").into(),
                ));
            }
        }
        Ok(Self {
            list: List { items, revision: 0 },
            names,
            changed: None,
        })
    }

    fn read(path: &Path) -> Result<Self> {
        match path.symlink_metadata() {
            Ok(meta) if meta.is_file() && meta.len() <= MAX_FILE => (),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            _ => return Err(storage()),
        }
        let file = File::open(path).map_err(|_| storage())?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| storage())?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(storage());
        }
        Self::new(serde_json::from_slice(&bytes).map_err(|_| storage())?)
    }
}

impl Snippets {
    pub fn open(file: PathBuf) -> Self {
        Self {
            state: Mutex::new(Index::read(&file).ok()),
            file,
        }
    }

    pub fn enabled(&self) -> bool {
        lock(&self.state)
            .as_ref()
            .is_some_and(|index| !index.names.is_empty())
    }

    fn get(&self) -> Result<List> {
        let mut guard = lock(&self.state);
        if guard.is_none() {
            *guard = Some(Index::read(&self.file)?);
        }
        Ok(guard.as_ref().ok_or_else(storage)?.list.clone())
    }

    fn replace(&self, revision: u32, items: Vec<Snippet>) -> Result<List> {
        let mut next = Index::new(items)?;
        let mut guard = lock(&self.state);
        let old = guard.as_ref().ok_or_else(storage)?;
        if revision != old.list.revision {
            return Err(Error::Storage(
                t!("Os atalhos mudaram. Reabra Estilo e tente de novo.").into(),
            ));
        }
        next.list.revision = revision.checked_add(1).ok_or_else(storage)?;
        let mut tmp = tempfile::NamedTempFile::new_in(self.file.parent().ok_or_else(storage)?)
            .map_err(|_| storage())?;
        serde_json::to_writer(tmp.as_file_mut(), &next.list.items).map_err(|_| storage())?;
        tmp.as_file().sync_all().map_err(|_| storage())?;
        tmp.persist(&self.file).map_err(|_| storage())?;
        next.changed = Some(Instant::now());
        let list = next.list.clone();
        *guard = Some(next);
        Ok(list)
    }

    /// A revisão deve ser conferida novamente antes da inserção.
    pub fn expand(&self, raw: &str, started: Instant) -> Option<(u32, String)> {
        let name = spoken(raw)?;
        let guard = lock(&self.state);
        let index = guard.as_ref()?;
        if index.changed.is_some_and(|at| at >= started) {
            return None;
        }
        let i = *index.names.get(&name)?;
        Some((index.list.revision, index.list.items[i].text.clone()))
    }

    pub fn current(&self, revision: u32) -> bool {
        lock(&self.state)
            .as_ref()
            .is_some_and(|index| revision == index.list.revision)
    }
}

#[tauri::command(async)]
pub fn snippets_get(app: State<'_, Arc<App>>) -> Result<List> {
    app.snippets.get()
}

#[tauri::command(async)]
pub fn snippets_set(app: State<'_, Arc<App>>, revision: u32, items: Vec<Snippet>) -> Result<List> {
    app.snippets.replace(revision, items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, text: &str) -> Snippet {
        Snippet {
            name: name.into(),
            text: text.into(),
        }
    }

    #[test]
    fn exact_whole_phrases_only_with_safe_unicode_collisions() {
        let tmp = tempfile::tempdir().unwrap();
        let snippets = Snippets::open(tmp.path().join("atalhos.json"));
        let text = "Atenciosamente,\nEquipe\nhttps://example.test";
        snippets
            .replace(0, vec![item("Minha   Ação", text)])
            .unwrap();
        let at = Instant::now() + std::time::Duration::from_secs(1);
        for raw in [
            "Inserir meu atalho de texto minha acao.",
            "insert my saved text shortcut MINHA AÇÃO!",
            "insertar mi atajo de texto Minha ação",
        ] {
            assert_eq!(snippets.expand(raw, at), Some((1, text.into())));
        }
        for raw in [
            "Minha Ação",
            "inserir meu atalho de testo minha ação",
            "vou inserir meu atalho de texto minha ação",
            "inserir meu atalho de texto minha ação depois",
            "inserir meu atalho de texto minha ação. Outra frase",
            "inserir meu atalho de texto minha",
            "inserir meu atalho de texto outra ação",
        ] {
            assert!(snippets.expand(raw, at).is_none(), "{raw}");
        }
        assert!(snippets
            .replace(1, vec![item("Minha Ação", "a"), item("minha AÇÃO", "b")])
            .is_err());
        assert!(snippets.current(1));
    }

    #[test]
    fn punctuation_blocks_ambiguous_expansion_but_not_local_handling() {
        let tmp = tempfile::tempdir().unwrap();
        let snippets = Snippets::open(tmp.path().join("atalhos.json"));
        snippets
            .replace(0, vec![item("endereço pessoal", "Rua Um")])
            .unwrap();
        let at = Instant::now() + std::time::Duration::from_secs(1);
        for raw in [
            "Inserir meu atalho de texto, endereço pessoal.",
            "Inserir meu atalho de texto:endereço pessoal",
            "Inserir meu atalho, de texto endereço pessoal.",
            "Insert my saved text shortcut — endereço pessoal!",
            "“Insert my saved text shortcut endereço pessoal”",
            "¿Insertar mi atajo de texto endereço pessoal?",
            "Insertar mi atajo de texto… endereço pessoal.",
            "Insertar mi atajo de texto",
        ] {
            assert!(is_request(raw), "o revisor receberia {raw}");
            assert!(snippets.expand(raw, at).is_none(), "{raw}");
        }
        let long = format!("Inserir meu atalho de texto {}", "x".repeat(512));
        assert!(is_request(&long));
        assert!(snippets.expand(&long, at).is_none());
    }

    #[test]
    fn an_uncertain_last_command_word_stays_local_without_expansion() {
        let tmp = tempfile::tempdir().unwrap();
        let snippets = Snippets::open(tmp.path().join("atalhos.json"));
        snippets
            .replace(0, vec![item("assinatura", "privado")])
            .unwrap();
        let at = Instant::now() + std::time::Duration::from_secs(1);
        for raw in [
            "Inserir meu atalho de testa assinatura.",
            "Inserir meu atalho de testo assinatura.",
            "Inserir meu atalho de assinatura.",
            "Insert my saved text short cut assinatura.",
            "¿Insertar mi atajo de sexto assinatura?",
            "Insert my saved text shortcuts tomorrow.",
            "Insertar mi atajo de textos habituales.",
        ] {
            assert!(is_request(raw), "o revisor receberia {raw}");
            assert!(snippets.expand(raw, at).is_none(), "{raw}");
        }
        for raw in [
            "Vou inserir meu atalho de texto endereço pessoal.",
            "Inserir meu atalho depois da legenda.",
            "Insert my saved texts in the editor.",
            "Insertar mi atajo desde el menú.",
        ] {
            assert!(!is_request(raw), "{raw}");
            assert!(snippets.expand(raw, at).is_none(), "{raw}");
        }
    }

    #[test]
    fn local_persistence_stale_changes_and_removal() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("atalhos.json");
        let snippets = Snippets::open(file.clone());
        let before = Instant::now();
        let raw = "inserir meu atalho de texto resposta";
        assert!(snippets.get().unwrap().items.is_empty());
        assert!(!snippets.enabled());
        snippets
            .replace(0, vec![item("resposta", "Bom dia!\r\nTudo bem?")])
            .unwrap();
        assert!(snippets.enabled());
        assert!(snippets.expand(raw, before).is_none());
        assert!(snippets.replace(0, vec![]).is_err());
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&file.metadata().unwrap().permissions())
                & 0o077,
            0
        );
        let reloaded = Snippets::open(file.clone());
        assert_eq!(
            reloaded.expand(raw, Instant::now()).unwrap().1,
            "Bom dia!\nTudo bem?"
        );
        reloaded.replace(0, vec![item("resposta", "Olá!")]).unwrap();
        assert!(!reloaded.current(0));
        assert_eq!(reloaded.get().unwrap().items[0].text, "Olá!");
        reloaded.replace(1, vec![]).unwrap();
        assert!(!reloaded.enabled());
        assert!(Snippets::open(file).get().unwrap().items.is_empty());
    }

    #[test]
    fn corruption_and_failed_replace_preserve_previous_data() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("atalhos.json");
        std::fs::write(&file, b"[").unwrap();
        let snippets = Snippets::open(file.clone());
        assert!(snippets.get().is_err());
        assert!(snippets.replace(0, vec![]).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"[");
        std::fs::write(&file, b"[]").unwrap();
        assert!(snippets.get().unwrap().items.is_empty());
        assert!(!snippets.enabled());
        snippets.replace(0, vec![item("local", "Rua Um")]).unwrap();
        std::fs::rename(&file, tmp.path().join("backup")).unwrap();
        std::fs::create_dir(file).unwrap();
        assert!(snippets.replace(1, vec![]).is_err());
        assert_eq!(snippets.get().unwrap().items[0].text, "Rua Um");
        assert!(snippets.current(1));
    }

    #[test]
    fn invalid_names_controls_and_limits_are_rejected() {
        for invalid in [
            item("", "x"),
            item("x", "  "),
            item("x", "a\tb"),
            item("nome!", "x"),
            item("nome", "x\0y"),
            item(&"a".repeat(65), "x"),
            item("a", &"a".repeat(4001)),
        ] {
            assert!(Index::new(vec![invalid]).is_err());
        }
        let items = (0..=100).map(|i| item(&format!("nome {i}"), "x")).collect();
        assert!(Index::new(items).is_err());
        assert!(Index::new(vec![item(&"a".repeat(64), &"a".repeat(4000))]).is_ok());
    }

    #[test]
    fn both_focus_checks_reject_unknown_terminal_or_different_targets() {
        let origin = Target {
            id: "12".into(),
            app: "editor".into(),
            title: "a".into(),
            ..Target::default()
        };
        assert!(check_focus(&origin, &origin).is_ok());
        for next in [
            Target::default(),
            Target {
                terminal: true,
                ..origin.clone()
            },
            Target {
                editable: Some(false),
                ..origin.clone()
            },
            Target {
                id: "34".into(),
                ..origin.clone()
            },
            Target {
                app: "outro".into(),
                ..origin.clone()
            },
            Target {
                title: "outra".into(),
                ..origin.clone()
            },
            Target {
                title: "Terminal — projeto".into(),
                ..origin.clone()
            },
        ] {
            assert!(check_focus(&origin, &next).is_err());
            assert!(check_focus(&next, &origin).is_err());
            if next.terminal || next.title.contains("Terminal") || next.id.is_empty() {
                assert!(check_focus(&next, &next).is_err());
            }
        }
    }
}
