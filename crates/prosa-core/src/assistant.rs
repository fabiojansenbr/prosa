//! Base de uma única sessão. A busca só enxerga o conteúdo pré-selecionado.
use ignore::WalkBuilder;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const MAX_FILE: u64 = 256 * 1024;
const MAX_TOTAL: u64 = 16 * 1024 * 1024;
const MAX_FILES: usize = 1800;

#[derive(Clone, Serialize, Default)]
pub struct Preview {
    pub name: String,
    pub files: Vec<String>,
    pub skipped: Vec<String>,
    pub limited: bool,
}

pub struct Selection {
    root: PathBuf,
    pub preview: Preview,
}

fn supported(path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    !name.starts_with('.')
        && ![
            "secret",
            "credential",
            "password",
            "passwd",
            "private",
            "token",
            "id_rsa",
            "apikey",
            "api_key",
            "keyring",
            "vault",
            "lock.json",
            "min.js",
        ]
        .iter()
        .any(|w| name.contains(w))
        && matches!(
            ext.as_str(),
            "md" | "rst"
                | "txt"
                | "rs"
                | "py"
                | "ts"
                | "tsx"
                | "js"
                | "jsx"
                | "svelte"
                | "vue"
                | "go"
                | "java"
                | "cs"
                | "cpp"
                | "c"
                | "h"
                | "swift"
                | "kt"
                | "rb"
                | "toml"
                | "sql"
                | "php"
                | "dart"
                | "html"
                | "css"
        )
}

impl Selection {
    pub fn scan(root: &Path) -> Option<Self> {
        if !root.is_dir() || root.is_symlink() {
            return None;
        }
        let root = root.canonicalize().ok()?;
        let mut preview = Preview {
            name: root.file_name()?.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mut bytes = 0;
        let walk = WalkBuilder::new(&root)
            .follow_links(false)
            .require_git(false)
            .parents(false)
            .max_depth(Some(20))
            .sort_by_file_name(|a, b| a.cmp(b))
            .filter_entry(|e| {
                e.depth() == 0
                    || !matches!(
                        e.file_name().to_string_lossy().to_lowercase().as_str(),
                        "vendor"
                            | "node_modules"
                            | "target"
                            | "release"
                            | "build"
                            | "dist"
                            | "coverage"
                            | "__pycache__"
                            | "venv"
                            | "out"
                            | "third_party"
                            | "credentials"
                            | "secrets"
                    )
            })
            .build();
        for item in walk.flatten().take(30000) {
            let path = item.path();
            if !item.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let Some(name) = path.strip_prefix(&root).ok().and_then(Path::to_str) else {
                continue;
            };
            let Ok(metadata) = item.metadata() else {
                continue;
            };
            if !supported(path) || metadata.len() > MAX_FILE || metadata.len() == 0 {
                if preview.skipped.len() < 80 {
                    preview.skipped.push(name.into())
                }
                continue;
            }
            bytes += metadata.len();
            if bytes > MAX_TOTAL || preview.files.len() >= MAX_FILES {
                preview.limited = true;
                break;
            }
            preview.files.push(name.into());
        }
        Some(Self { root, preview })
    }

    pub fn build(self) -> rusqlite::Result<Index> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch("PRAGMA temp_store=MEMORY; CREATE VIRTUAL TABLE docs USING fts5(path, first UNINDEXED, last UNINDEXED, body, tokenize='unicode61 remove_diacritics 2')")?;
        let tx = db.transaction()?;
        let mut bytes = 0;
        let mut files = 0;
        for name in self.preview.files {
            let path = self.root.join(&name);
            // Uma troca por link entre a prévia e a confirmação não amplia o escopo.
            if path.canonicalize().ok().as_ref() != Some(&path) || !path.is_file() {
                continue;
            }
            let Ok(file) = fs::File::open(&path) else {
                continue;
            };
            let mut data = String::new();
            if file.take(MAX_FILE + 1).read_to_string(&mut data).is_err()
                || data.len() as u64 > MAX_FILE
                || data.contains('\0')
                || data.contains("PRIVATE KEY-----")
            {
                continue;
            }
            bytes += data.len() as u64;
            if bytes > MAX_TOTAL {
                break;
            }
            let mut body = String::new();
            let mut first = 1;
            let mut last = 0;
            for (n, line) in data.lines().enumerate() {
                if !body.is_empty()
                    && (body.len() + line.len() > 1800
                        || line.starts_with("## ")
                        || n + 1 - first >= 36)
                {
                    tx.execute(
                        "INSERT INTO docs VALUES(?1,?2,?3,?4)",
                        params![name, first as i64, last as i64, body],
                    )?;
                    first = n + 1;
                    body.clear();
                }
                last = n + 1;
                let lower = line.to_lowercase();
                if line.len() <= 1800
                    && ![
                        "password=",
                        "password =",
                        "api_key",
                        "apikey",
                        "access_token",
                        "authorization:",
                        "sk-proj-",
                        "ghp_",
                        "-----begin",
                    ]
                    .iter()
                    .any(|x| lower.contains(x))
                {
                    body.push_str(line);
                }
                body.push('\n');
            }
            if !body.trim().is_empty() {
                tx.execute(
                    "INSERT INTO docs VALUES(?1,?2,?3,?4)",
                    params![name, first as i64, last as i64, body],
                )?;
            }
            files += 1;
        }
        tx.commit()?;
        Ok(Index { db, files })
    }
}

pub struct Index {
    db: Connection,
    pub files: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct Hit {
    pub path: String,
    pub first: usize,
    pub last: usize,
    pub body: String,
}

fn keyword(word: &str) -> bool {
    const COMMON: &[&str] = &[
        "que", "qual", "como", "tem", "com", "sem", "isso", "para", "uma", "por", "das", "dos",
        "nos", "esta", "pode", "ele", "the", "and", "how", "what", "does", "los", "las", "del",
        "con",
    ];
    word.chars().count() >= 3 && !COMMON.contains(&word)
}

/// Palavras que identificam o assunto, tanto na pergunta falada quanto na resposta local.
pub fn topics(question: &str) -> Vec<String> {
    const QUESTION_WORDS: &[&str] = &[
        "onde", "quando", "quais", "quem", "quanto", "quantos", "quanta", "quantas", "nas",
        "sobre", "isto", "aqui", "agora", "assim", "voce", "voces", "gente", "pessoal", "entao",
        "sao", "fica", "funciona", "faz", "posso", "devo", "existe", "can", "are", "you", "this",
        "that", "why", "when", "where", "who", "which", "work", "works", "for", "donde", "cuando",
        "cual", "cuales", "quien", "cuanto", "puedo",
    ];
    crate::text::fold(question)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| keyword(w) && !QUESTION_WORDS.contains(w))
        .map(str::to_owned)
        .collect()
}

/// Sem modelo, citar uma explicação escrita no projeto. Uma ocorrência no nome de
/// arquivo, num identificador ou no meio de uma palavra não é uma resposta.
pub fn local_answer(question: &str, hits: &[Hit]) -> Option<(String, usize)> {
    let terms = topics(question);
    if terms.is_empty() {
        return None;
    }
    for (id, hit) in hits.iter().enumerate() {
        let doc =
            hit.path.ends_with(".md") || hit.path.ends_with(".txt") || hit.path.ends_with(".rst");
        let mut fenced = false;
        let mut heading = false;
        for line in hit.body.lines().map(str::trim).filter(|s| !s.is_empty()) {
            if line.starts_with("```") || line.starts_with("~~~") {
                fenced = !fenced;
                heading = false;
                continue;
            }
            if fenced {
                continue;
            }
            let prose = if doc {
                line.trim_start_matches(['#', '-', '*', ' '])
            } else if let Some(comment) =
                line.strip_prefix("//").or_else(|| line.strip_prefix("# "))
            {
                comment.trim_start_matches(['/', '!', ' '])
            } else {
                heading = false;
                continue;
            };
            let lower = crate::text::fold(prose);
            let words: Vec<_> = lower.split(|c: char| !c.is_alphanumeric()).collect();
            let matches = terms.iter().all(|w| words.contains(&w.as_str()));
            if (doc && line.starts_with('#')) || prose.ends_with('?') {
                heading = matches;
                continue;
            }
            let relevant = heading || matches;
            heading = false;
            if relevant
                && (3..=70).contains(&prose.split_whitespace().count())
                && !prose.contains(['{', '}', ';', '|', '<', '>', '?'])
                && !prose.ends_with(':')
                && !prose.starts_with(['[', '`'])
            {
                return Some((prose.to_owned(), id));
            }
        }
    }
    None
}

impl Index {
    pub fn search(&self, question: &str) -> rusqlite::Result<Vec<Hit>> {
        let mut words = vec![];
        let query = crate::text::fold(question);
        for word in query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| keyword(w))
        {
            let term = format!("\"{word}\"*");
            if !words.contains(&term) {
                words.push(term)
            }
            if words.len() == 14 {
                break;
            }
        }
        if words.is_empty() {
            return Ok(vec![]);
        }
        let mut stmt=self.db.prepare("SELECT path,first,last,body FROM docs WHERE docs MATCH ?1 ORDER BY bm25(docs,0.4,0,0,1) LIMIT 5")?;
        let rows = stmt.query_map([words.join(" OR ")], |r| {
            Ok(Hit {
                path: r.get(0)?,
                first: r.get::<_, i64>(1)? as usize,
                last: r.get::<_, i64>(2)? as usize,
                body: r.get(3)?,
            })
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_answers_require_prose_about_the_whole_subject() {
        let mut hits = [Hit {
            path: "prazo.ts".into(),
            body: "const prazo = 30;\n// O prazo de pagamento é de 30 dias.".into(),
            first: 1,
            last: 2,
        }];
        assert_eq!(
            local_answer("Qual é o prazo de pagamento?", &hits),
            Some(("O prazo de pagamento é de 30 dias.".into(), 0))
        );
        assert_eq!(local_answer("Qual o prazo de entrega?", &hits), None);
        hits[0].path = "manual.md".into();
        hits[0].body = "```ts\nconst prazo = 30\n```\nA paisagem mudou ontem.".into();
        assert_eq!(local_answer("Qual o prazo?", &hits), None);
        assert_eq!(local_answer("Qual o país?", &hits), None);
    }

    #[test]
    fn preview_excludes_ignored_hidden_and_generated_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir(dir.join("vendor")).unwrap();
        fs::write(dir.join(".gitignore"), "local.md\n").unwrap();
        for f in [
            "local.md",
            "credentials.txt",
            ".hidden.md",
            "vendor/lib.rs",
            "app.rs",
        ] {
            fs::write(dir.join(f), "ignore").unwrap()
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("app.rs"), dir.join("ref.rs")).unwrap();
        let s = Selection::scan(dir).unwrap();
        assert_eq!(s.preview.files, ["app.rs"]);
    }

    #[test]
    fn query_returns_only_local_sources_with_real_lines() {
        for name in ["Aurora", "Caju"] {
            let tmp = tempfile::tempdir().unwrap();
            fs::write(
                tmp.path().join("README.md"),
                format!("# {name}\n## Modelos\nTranscrição local com Whisper.\n"),
            )
            .unwrap();
            let index = Selection::scan(tmp.path()).unwrap().build().unwrap();
            let hits = index
                .search("como funciona a transcricao? \" OR *")
                .unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!((hits[0].first, hits[0].last), (2, 3));
            assert!(index.search("lançamento").unwrap().is_empty());
            assert_eq!(index.search(name).unwrap().len(), 1);
            assert!(index
                .search(if name == "Caju" { "Aurora" } else { "Caju" })
                .unwrap()
                .is_empty())
        }
    }
}
