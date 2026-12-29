//! Vocabulário local. Uma passagem sobre a pasta, sem guardar arquivos ou caminhos.
use crate::assistant::{excluded, supported, MAX_FILE, MAX_FILES, MAX_TOTAL};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::Path,
};
use unicode_normalization::UnicodeNormalization;

#[cfg(windows)]
mod windows;

const MAX_TERMS: usize = 300;
const MAX_UNIQUE: usize = 10_000;
const MAX_ENTRIES: usize = 30_000;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Identifier,
    Library,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Candidate {
    pub word: String,
    pub kind: Kind,
    pub count: usize,
}

#[derive(Debug, Default)]
pub struct Scan {
    pub files: usize,
    pub existing: usize,
    pub limited: bool,
    pub terms: Vec<Candidate>,
}

fn local_dir(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    if windows::reparse_point(meta) {
        return false;
    }
    meta.is_dir()
}

// Revalidar na abertura, inclusive quando o nome foi consultado na listagem.
fn open_local(path: &Path) -> Option<(fs::File, u64)> {
    if path.canonicalize().as_deref().ok() != Some(path) {
        return None;
    }
    let mut open = fs::OpenOptions::new();
    open.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = open.open(path).ok()?;
    let meta = file.metadata().ok()?;
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::nlink(&meta) != 1 {
        return None;
    }
    #[cfg(windows)]
    if !windows::single_link(&file, path) {
        return None;
    }
    (meta.is_file() && meta.len() <= MAX_FILE).then_some((file, meta.len()))
}

fn sensitive(s: &str) -> bool {
    if s.contains("AKIA") || s.contains("ASIA") {
        return true;
    }
    let lower = s.to_ascii_lowercase();
    [
        "secret",
        "password",
        "passwd",
        "senha",
        "privatekey",
        "private_key",
        "credential",
        "apikey",
        "api_key",
        "api-key",
        "token",
        "accesskey",
        "access_key",
        "authorization",
        "bearer ",
        "sk-",
        "ghp_",
        "github_pat_",
        "xoxb-",
        "-----begin",
    ]
    .iter()
    .any(|s| lower.contains(s))
}

#[derive(Default)]
struct Reader {
    scan: Scan,
    terms: HashMap<String, Candidate>,
    bytes: u64,
    files: usize,
    entries: usize,
    stopped: bool,
}

impl Reader {
    fn charge(&mut self, size: u64) -> bool {
        if self.bytes + size > MAX_TOTAL {
            self.scan.limited = true;
            self.stopped = true;
            return false;
        }
        self.bytes += size;
        true
    }

    // Abrir as regras nós mesmos. O iterador automático também pode consultar
    // diretórios ancestrais e descartar erros de leitura das exclusões.
    fn rule_file(&mut self, dir: &Path, path: &Path) -> Option<Gitignore> {
        if self.stopped {
            return Some(Gitignore::empty());
        }
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Gitignore::empty()),
            Ok(meta) if meta.is_file() => (),
            _ => return None,
        }
        let (file, size) = open_local(path)?;
        if !self.charge(size) {
            return Some(Gitignore::empty());
        }
        let mut data = String::new();
        if file.take(size).read_to_string(&mut data).ok()? as u64 != size
            || path.symlink_metadata().ok()?.len() != size
            || data.contains('\0')
        {
            return None;
        }
        let mut builder = GitignoreBuilder::new(dir);
        for line in data.trim_start_matches('\u{feff}').lines() {
            builder.add_line(None, line).ok()?;
        }
        builder.build().ok()
    }

    fn rules(&mut self, dir: &Path) -> Option<[Gitignore; 3]> {
        let mut exclude = Gitignore::empty();
        // Um .git de worktree pode apontar para fora da pasta. Não resolver
        // referências ou links enquanto procuramos o arquivo de exclusões.
        let mut info = dir.to_owned();
        for name in [".git", "info"] {
            info.push(name);
            match info.symlink_metadata() {
                Ok(meta) if local_dir(&meta) => (),
                Ok(meta) if name == ".git" && meta.is_file() => break,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                _ => return None,
            }
            if name == "info" {
                exclude = self.rule_file(dir, &info.join("exclude"))?;
            }
        }
        // A prioridade da fonte vem antes da proximidade da regra.
        Some([
            self.rule_file(dir, &dir.join(".ignore"))?,
            self.rule_file(dir, &dir.join(".gitignore"))?,
            exclude,
        ])
    }

    fn directory(
        &mut self,
        dir: &Path,
        rules: &mut Vec<[Gitignore; 3]>,
        depth: usize,
    ) -> Option<()> {
        if dir.canonicalize().ok()? != dir {
            return None;
        }
        let local = self.rules(dir)?;
        let local_len = local.len();
        let inherited = rules.len();
        if local.iter().any(|r| !r.is_empty()) {
            rules.push(local);
        }
        // Contar antes de filtrar e de ordenar, inclusive ocultos e ignorados.
        let mut entries = Vec::new();
        if !self.stopped {
            for item in fs::read_dir(dir).ok()? {
                if self.entries == MAX_ENTRIES {
                    self.scan.limited = true;
                    break;
                }
                self.entries += 1;
                entries.push(item.ok()?);
            }
        }
        entries.sort_by_cached_key(|item| item.file_name());
        for item in entries {
            if self.stopped {
                break;
            }
            let name = item.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || excluded(&name) || sensitive(&name) {
                continue;
            }
            #[cfg(windows)]
            if !windows::visible(&item) {
                continue;
            }
            #[cfg(target_os = "macos")]
            if !item
                .metadata()
                .is_ok_and(|m| std::os::macos::fs::MetadataExt::st_flags(&m) & libc::UF_HIDDEN == 0)
            {
                continue;
            }
            let Ok(kind) = item.file_type() else { continue };
            let path = item.path();
            if kind.is_symlink()
                || (0..local_len)
                    .flat_map(|i| rules.iter().rev().map(move |layer| &layer[i]))
                    .map(|r| r.matched(&path, kind.is_dir()))
                    .find(|m| !m.is_none())
                    .is_some_and(|m| m.is_ignore())
            {
                continue;
            }
            if kind.is_dir() {
                if depth + 1 >= 20 || self.entries == MAX_ENTRIES {
                    self.scan.limited = true;
                } else {
                    self.directory(&path, rules, depth + 1)?;
                }
            } else if kind.is_file() && supported(&path) {
                self.source(&path);
            }
        }
        rules.truncate(inherited);
        Some(())
    }

    fn source(&mut self, path: &Path) {
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if matches!(
            ext.as_str(),
            "txt" | "rst" | "md" | "toml" | "sql" | "html" | "css"
        ) {
            return;
        }
        if self.files >= MAX_FILES {
            self.scan.limited = true;
            self.stopped = true;
            return;
        }
        let Some((file, size)) = open_local(path) else {
            return;
        };
        if size == 0 || !self.charge(size) {
            return;
        }
        self.files += 1;
        let mut data = String::new();
        if file.take(size).read_to_string(&mut data).ok() != Some(size as usize)
            || data.chars().any(|c| c.is_control() && !c.is_whitespace())
            || data.contains("PRIVATE KEY-----")
        {
            return;
        }
        self.scan.files += 1;
        extract(&data, &ext, &mut self.terms, &mut self.scan.limited);
    }
}

pub fn scan(root: &Path, known: &HashSet<String>) -> Option<Scan> {
    if !local_dir(&root.symlink_metadata().ok()?) {
        return None;
    }
    let root = root.canonicalize().ok()?;
    root.file_name()?; // não aceitar a raiz de um volume
    let mut reader = Reader::default();
    reader.directory(&root, &mut Vec::new(), 0)?;
    let Reader {
        mut terms,
        mut scan,
        ..
    } = reader;
    let total = terms.len();
    terms.retain(|key, _| !known.contains(key));
    scan.existing = total - terms.len();
    scan.terms = terms.into_values().collect();
    scan.terms
        .sort_by(|a, b| b.count.cmp(&a.count).then(a.word.cmp(&b.word)));
    scan.limited |= scan.terms.len() > MAX_TERMS;
    scan.terms.truncate(MAX_TERMS);
    Some(scan)
}

fn extract(data: &str, ext: &str, terms: &mut HashMap<String, Candidate>, limited: &mut bool) {
    let mut block = None;
    for line in data.lines() {
        let code = code_prefix(line, &mut block, ext);
        if line.len() > 1_800 || code.is_empty() || sensitive(line) {
            continue;
        }
        let Some((word, kind)) = declaration(code) else {
            continue;
        };
        let word: String = word.nfc().collect();
        if !valid(&word, kind) {
            continue;
        }
        let key = word.to_lowercase();
        if let Some(existing) = terms.get_mut(&key) {
            existing.count += 1;
        } else if terms.len() < MAX_UNIQUE {
            terms.insert(
                key,
                Candidate {
                    word,
                    kind,
                    count: 1,
                },
            );
        } else {
            *limited = true;
        }
    }
}

fn valid(word: &str, kind: Kind) -> bool {
    let allowed = if kind == Kind::Library { "_.-" } else { "_" };
    (3..=48).contains(&word.chars().count())
        && word.starts_with(char::is_alphabetic)
        && word
            .chars()
            .all(|c| c.is_alphanumeric() || allowed.contains(c))
        && !(word.len() >= 12 && word.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
        && word.chars().filter(char::is_ascii_digit).count() <= 4
        && !matches!(
            word,
            "main"
                | "self"
                | "super"
                | "crate"
                | "std"
                | "default"
                | "test"
                | "data"
                | "value"
                | "result"
                | "index"
                | "type"
                | "void"
                | "true"
                | "false"
                | "null"
                | "None"
        )
}

// Aberturas e fechamentos são ASCII. Nunca usar um índice de byte para
// recortar a string original, exceto no início de um comentário.
enum Block {
    Comment(usize),
    Quoted(&'static [u8]),
    Raw(usize),
}

fn code_prefix<'a>(line: &'a str, block: &mut Option<Block>, ext: &str) -> &'a str {
    // Se a linha começou dentro de um bloco, o texto anterior ao fechamento
    // não pode se passar por declaração, mesmo que o bloco acabe nesta linha.
    let mut end = if block.is_none() { line.len() } else { 0 };
    let mut bytes = line.as_bytes();
    while let Some((&ch, tail)) = bytes.split_first() {
        match block {
            Some(Block::Comment(depth)) => {
                if bytes.starts_with(b"*/") {
                    *depth -= 1;
                    if *depth == 0 {
                        *block = None;
                    }
                    bytes = &bytes[2..];
                } else if ext == "rs" && bytes.starts_with(b"/*") {
                    *depth += 1;
                    bytes = &bytes[2..];
                } else {
                    bytes = tail;
                }
            }
            Some(Block::Quoted(close)) => {
                if bytes.starts_with(close) {
                    bytes = &bytes[close.len()..];
                    *block = None;
                } else if ch == b'\\' && !tail.is_empty() {
                    bytes = &tail[1..];
                } else {
                    bytes = tail;
                }
            }
            Some(Block::Raw(hashes)) => {
                if ch == b'"' && tail.iter().take_while(|&&c| c == b'#').count() >= *hashes {
                    bytes = &tail[*hashes..];
                    *block = None;
                } else {
                    bytes = tail;
                }
            }
            None => {
                if bytes.starts_with(b"//") || (ch == b'#' && matches!(ext, "py" | "rb" | "php")) {
                    end = end.min(line.len() - bytes.len());
                    break;
                }
                if bytes.starts_with(b"/*") || bytes.starts_with(b"<!--") {
                    end = end.min(line.len() - bytes.len());
                    if ch == b'/' {
                        *block = Some(Block::Comment(1));
                        bytes = &bytes[2..];
                    } else {
                        *block = Some(Block::Quoted(b"-->"));
                        bytes = &bytes[4..];
                    }
                    continue;
                }
                if ch == b'\'' && ext == "rs" {
                    // Aspas e crases em caracteres não abrem strings. Um
                    // lifetime como 'a não tem a aspa de fechamento.
                    bytes = match tail {
                        [b'\\', _, b'\'', rest @ ..] | [_, b'\'', rest @ ..] => rest,
                        _ => tail,
                    };
                    continue;
                }
                if ch == b'r' && ext == "rs" {
                    let hashes = tail.iter().take_while(|&&c| c == b'#').count();
                    if tail.get(hashes) == Some(&b'"') {
                        *block = Some(Block::Raw(hashes));
                        bytes = &tail[hashes + 1..];
                        continue;
                    }
                }
                let close: &[u8] = match ch {
                    b'"' if bytes.starts_with(b"\"\"\"") => b"\"\"\"",
                    b'\'' if bytes.starts_with(b"'''") => b"'''",
                    b'"' => b"\"",
                    b'\'' => b"'",
                    b'`' => b"`",
                    _ => {
                        bytes = tail;
                        continue;
                    }
                };
                *block = Some(Block::Quoted(close));
                bytes = &bytes[close.len()..];
            }
        }
    }
    line[..end].trim()
}

// Nomes declarados e imports explícitos. Não buscar em expressões,
// comentários, dados de configuração nem em strings arbitrárias.
fn declaration(line: &str) -> Option<(&str, Kind)> {
    let mut parts = line.split_whitespace();
    let mut keyword = parts.next()?;
    while matches!(
        keyword,
        "pub"
            | "pub(crate)"
            | "export"
            | "default"
            | "async"
            | "public"
            | "private"
            | "static"
            | "abstract"
            | "final"
    ) {
        keyword = parts.next()?;
    }
    let token = parts.next()?;
    if matches!(keyword, "import" | "from" | "use") {
        let module = if keyword == "import" && line.contains(" from ") {
            line.split_once(" from ")?.1.trim()
        } else {
            token
        };
        let module = module.trim_matches([';', '"', '\'']);
        let name = module.split([':', '/']).next()?;
        return Some((name, Kind::Library));
    }
    if !matches!(
        keyword,
        "fn" | "func"
            | "def"
            | "class"
            | "struct"
            | "enum"
            | "interface"
            | "type"
            | "trait"
            | "function"
            | "fun"
            | "const"
            | "let"
            | "var"
            | "val"
            | "record"
            | "protocol"
            | "mod"
    ) {
        return None;
    }
    let name = if token == "mut" { parts.next()? } else { token };
    Some((
        name.split(['(', '<', ':', '=', '{', ';']).next()?,
        Kind::Identifier,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(root: &Path) -> Scan {
        scan(root, &HashSet::new()).unwrap()
    }

    #[test]
    fn declarations_are_unique_normalized_counted_and_sorted() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(root.join("app.ts"), "import React from 'react';\nexport class PedidoCliente {}\nexport async function calcularTotal() {}").unwrap();
        fs::write(root.join("lib.rs"), "use serde::Serialize;\npub struct PedidoCliente;\nfn calcularTotal() {}\nstruct AçãoAtual;").unwrap();
        fs::write(root.join("core.py"), "from numpy import array\nclass Ac\u{327}a\u{303}oAtual:\nclass pedidocliente:\nimport React").unwrap();
        let result = read(root);
        assert_eq!(result.files, 3);
        assert_eq!(
            result
                .terms
                .iter()
                .map(|t| (t.word.as_str(), t.kind, t.count))
                .collect::<Vec<_>>(),
            [
                ("PedidoCliente", Kind::Identifier, 3),
                ("AçãoAtual", Kind::Identifier, 2),
                ("calcularTotal", Kind::Identifier, 2),
                ("react", Kind::Library, 2),
                ("numpy", Kind::Library, 1),
                ("serde", Kind::Library, 1),
            ]
        );
    }

    #[test]
    fn hidden_ignored_generated_sensitive_and_binary_files_do_not_contribute() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert_eq!(read(root).files, 0);
        assert!(scan(&root.join("missing"), &HashSet::new()).is_none());
        for file in [
            ".hidden.ts",
            ".cache/app.ts",
            "app.min.js",
            "target/foo.rs",
            "vendor/a.rs",
            "node_modules/dep/index.js",
            "private.ts",
            "secrets/app.ts",
            "config-api-key.ts",
            "credentials.ts",
            "token.py",
            "a.sql",
            "README.md",
            "data.txt",
            "tmp/rootIgnored.rs",
            "src/local.rs",
            "src/dev.rs",
            "src/dev/ignored.rs",
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "class Nope {}").unwrap();
        }
        fs::write(root.join(".gitignore"), "tmp/\n").unwrap();
        fs::write(root.join("src/.gitignore"), "local.rs\ndev/\n").unwrap();
        fs::write(root.join("src/.ignore"), "dev.rs\n").unwrap();
        fs::write(root.join("a.ts"), b"class Nope {}\0").unwrap();
        fs::write(root.join("b.ts"), b"class Nope {}\n\xff").unwrap();
        fs::write(
            root.join("c.ts"),
            "class Nope {}\n-----BEGIN PRIVATE KEY-----",
        )
        .unwrap();
        fs::write(
            root.join("d.ts"),
            format!("class Nope {{}}\n{}", " ".repeat(MAX_FILE as usize)),
        )
        .unwrap();
        let result = read(root);
        assert_eq!(result.files, 0);
        assert!(result.terms.is_empty());
    }

    #[test]
    fn rust_char_literals_do_not_expose_multiline_strings() {
        for literal in [r#"'"'"#, r#"'\"'"#, r#"b'"'"#, "'`'", r#"'\''"#] {
            let source = format!(
                "fn exemplo() {{ let aspas = {literal};\n let texto = r#\"\nclass ClienteReservado\n\"#;\n}}\nstruct Publico;"
            );
            let mut terms = HashMap::new();
            extract(&source, "rs", &mut terms, &mut false);
            assert!(!terms.contains_key("clientereservado"), "{source}");
            assert!(terms.contains_key("publico"), "{source}");
        }
    }

    #[test]
    fn only_code_outside_multiline_literals_and_comments_is_visible() {
        for (ext, source) in [
            ("rs", "fn exemplo<'a>() {}\nstruct Publico;"),
            (
                "rs",
                "let message = r#\"\nclass ClienteReservado\n\"#;\nstruct Publico;",
            ),
            (
                "rs",
                "let message = br###\"\n\"#\nclass ClienteReservado\n\"###;\nstruct Publico;",
            ),
            (
                "rs",
                "let message = \"\nclass ClienteReservado\n\";\nstruct Publico;",
            ),
            (
                "rs",
                "/* aviso /* interno */\nclass ClienteReservado\n*/\nstruct Publico;",
            ),
            (
                "ts",
                "let msg = `\\`\nclass ClienteReservado\n`;\nclass Publico {}",
            ),
            ("ts", "/* \" */\n// \"\nclass Publico {}"),
            (
                "py",
                "texto = \"\"\"\nclass ClienteReservado\n\"\"\"\nclass Publico:",
            ),
            (
                "vue",
                "<!-- exemplo\nclass ClienteReservado\n-->\nclass Publico {}",
            ),
            (
                "rb",
                "msg = 'mensagem\nclass ClienteReservado\n'\nclass Publico",
            ),
        ] {
            let mut block = None;
            let visible: Vec<_> = source
                .lines()
                .map(|line| code_prefix(line, &mut block, ext))
                .filter(|prefix| prefix.starts_with("class ") || prefix.starts_with("struct "))
                .collect();
            assert_eq!(visible.len(), 1, "{source} → {visible:?}");
            assert!(visible[0].contains("Publico"), "{source}");
        }
    }

    #[test]
    fn no_values_comments_multiline_strings_credentials_or_personal_data() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(
            tmp.path().join("sample.ts"),
            r#"
            // class Nope
            /* note
            class Nope {}
            */
            const value = 'NomePrivado <people@example.test>';
            const data = `
              import 'naoSugerir';
              class Nope
            `;
            const apiKey = 'not-a-key';
            const password = 'not-a-password';
            const senha = 'not-a-password';
            const personalAccessToken = 'fake';
            const customer = 'ghp_FAKE';
            const confidential = 'sk-proj-FAKE';
            const header = 'Authorization: Bearer fake';
            const Test123456789 = 42;
            function calcularTotal() {}
        "#,
        )
        .unwrap();
        fs::write(
            tmp.path().join("test.py"),
            "\"\"\"\nclass Nope:\n\"\"\"\n# import Nope",
        )
        .unwrap();
        let result = read(tmp.path());
        assert_eq!(result.terms.len(), 1, "{result:?}");
        assert_eq!(result.terms[0].word, "calcularTotal");
        assert_eq!(
            serde_json::to_value(result.terms).unwrap(),
            serde_json::json!([{"word":"calcularTotal","kind":"identifier","count":1}])
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_and_hard_links_cannot_import_another_folder() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let forbidden = other.path().join("outside.ts");
        fs::write(&forbidden, "class Nope {}").unwrap();
        symlink(&forbidden, root.path().join("indirect.ts")).unwrap();
        symlink(other.path(), root.path().join("linked")).unwrap();
        fs::hard_link(&forbidden, root.path().join("hard.ts")).unwrap();
        assert!(scan(&root.path().join("linked"), &HashSet::new()).is_none());
        assert_eq!(read(root.path()).files, 0);
        fs::hard_link(&forbidden, root.path().join(".ignore")).unwrap();
        assert!(scan(root.path(), &HashSet::new()).is_none());
        fs::remove_file(root.path().join(".ignore")).unwrap();
        symlink(&forbidden, root.path().join(".gitignore")).unwrap();
        assert!(scan(root.path(), &HashSet::new()).is_none());
    }

    #[test]
    fn ignore_files_are_scoped_to_the_selected_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("selected");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(tmp.path().join(".gitignore"), "*.ts\n{invalid").unwrap();
        fs::write(root.join(".gitignore"), "\u{feff}src/*.ts\n").unwrap();
        fs::write(root.join("src/.gitignore"), "!public.ts").unwrap();
        fs::write(root.join("src/public.ts"), "class Visivel {}").unwrap();
        fs::write(root.join("src/private-name.ts"), "class Outro {}").unwrap();
        fs::write(root.join("src/local.ts"), "class Oculto {}").unwrap();
        assert_eq!(
            read(&root)
                .terms
                .iter()
                .map(|term| term.word.as_str())
                .collect::<Vec<_>>(),
            ["Visivel"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn git_exclude_cannot_follow_an_external_link() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("selected");
        fs::create_dir_all(root.join(".git")).unwrap();
        symlink(tmp.path(), root.join(".git/info")).unwrap();
        assert!(scan(&root, &HashSet::new()).is_none());
    }

    #[test]
    fn hidden_entries_and_ignore_rules_consume_the_same_budget_as_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        fs::write(root.join(".hidden"), "").unwrap();
        fs::write(root.join(".hidden2"), "").unwrap();
        let mut reader = Reader {
            entries: MAX_ENTRIES - 1,
            ..Reader::default()
        };
        reader.directory(&root, &mut Vec::new(), 0).unwrap();
        assert!(reader.scan.limited);
        assert_eq!(reader.entries, MAX_ENTRIES);
        fs::write(root.join(".gitignore"), "# comentario").unwrap();
        fs::write(root.join("app.ts"), "class Oculto {}").unwrap();
        let mut reader = Reader {
            bytes: MAX_TOTAL - 20,
            ..Reader::default()
        };
        reader.directory(&root, &mut Vec::new(), 0).unwrap();
        assert!(reader.scan.limited);
        assert!(reader.terms.is_empty());
        assert_eq!(reader.bytes, MAX_TOTAL - 8);
        let mut reader = Reader {
            bytes: MAX_TOTAL - 1,
            ..Reader::default()
        };
        reader.directory(&root, &mut Vec::new(), 0).unwrap();
        assert!(reader.scan.limited);
        assert!(reader.terms.is_empty());
        assert!(reader.stopped);
    }

    #[test]
    fn ignore_takes_priority_over_a_nested_git_exception() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join(".ignore"), "*.ts").unwrap();
        fs::write(root.join("src/.gitignore"), "!modelo.ts").unwrap();
        fs::write(root.join("src/modelo.ts"), "class Oculto {}").unwrap();
        assert!(read(root).terms.is_empty());
        fs::write(root.join("src/.ignore"), "!modelo.ts").unwrap();
        assert_eq!(read(root).terms[0].word, "Oculto");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_hidden_flag_blocks_files_and_subtrees() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join("src")).unwrap();
        for name in ["modelo.ts", "src/app.ts"] {
            fs::write(root.join(name), "class Oculto {}").unwrap();
        }
        assert_eq!(read(root).files, 2);
        assert!(std::process::Command::new("/usr/bin/chflags")
            .args(["hidden", "modelo.ts", "src"])
            .current_dir(root)
            .status()
            .unwrap()
            .success());
        assert!(read(root).terms.is_empty());
    }

    #[test]
    fn invalid_rules_cannot_expose_ignored_names() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let sub = root.join("src");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("app.ts"), "class NaoExibir {}").unwrap();
        fs::write(sub.join(".gitignore"), "{foo").unwrap();
        assert!(scan(root, &HashSet::new()).is_none());
        fs::write(sub.join(".gitignore"), b"# \xff\napp.ts").unwrap();
        assert!(scan(root, &HashSet::new()).is_none());
        fs::remove_file(sub.join(".gitignore")).unwrap();
        fs::create_dir_all(root.join(".git/info")).unwrap();
        fs::write(root.join(".git/info/exclude"), "/src/app.ts").unwrap();
        assert!(read(root).terms.is_empty());
        fs::write(root.join(".ignore"), b"\xff").unwrap();
        assert!(scan(root, &HashSet::new()).is_none());
    }

    #[test]
    fn imported_names_do_not_take_the_last_slot_from_new_suggestions() {
        let tmp = tempfile::tempdir().unwrap();
        let mut source = String::new();
        let mut known = HashSet::new();
        for i in 0..MAX_TERMS {
            let name = format!("ProjectClass{i}");
            source.push_str(&format!("class {name}\nclass {name}\n"));
            known.insert(name.to_lowercase());
        }
        source.push_str("class NewClass\n");
        fs::write(tmp.path().join("index.ts"), source).unwrap();
        let all = read(tmp.path());
        assert!(all.limited);
        assert_eq!(all.terms.len(), MAX_TERMS);
        assert!(all.terms.iter().all(|t| t.count == 2));
        let result = scan(tmp.path(), &known).unwrap();
        assert!(!result.limited);
        assert_eq!(result.existing, MAX_TERMS);
        assert_eq!(result.terms.len(), 1);
        assert_eq!(result.terms[0].word, "NewClass");
    }
}
