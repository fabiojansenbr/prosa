//! Confere o catálogo contra o código: todo `t!("...")` do projeto tem de estar traduzido.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

type Catalog = BTreeMap<String, String>;

fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(fs::read_to_string(path).unwrap());
        }
    }
}

/// O literal que abre `code`, já sem os escapes.
fn literal(code: &str) -> Option<String> {
    let mut chars = code.trim_start().strip_prefix('"')?.chars().peekable();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                '\n' => while chars.next_if(|c| c.is_whitespace()).is_some() {},
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
}

fn used() -> BTreeSet<String> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = vec![];
    for name in ["prosa", "prosa-core", "prosa-local", "prosa-platform"] {
        sources(&crates.join(name).join("src"), &mut files);
    }
    let mut keys = BTreeSet::new();
    for file in &files {
        for (at, _) in file.match_indices("t!(") {
            // `nt!(` conta; `assert!(` e `format!(` também terminam assim, e não.
            let before = file[..at].strip_suffix('n').unwrap_or(&file[..at]);
            if before.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let rest = &file[at + 3..];
            keys.insert(literal(rest).unwrap_or_else(|| {
                panic!("t! precisa de um literal: {rest:.60}");
            }));
        }
    }
    keys
}

fn gaps(text: &str) -> BTreeSet<&str> {
    text.split('{')
        .skip(1)
        .filter_map(|s| s.split_once('}'))
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn every_text_has_both_translations() {
    let keys = used();
    let mut wrong = vec![];
    for (lang, json) in [
        ("en", include_str!("../textos/en.json")),
        ("es", include_str!("../textos/es.json")),
    ] {
        let catalog: Catalog = serde_json::from_str(json).unwrap();
        for key in &keys {
            match catalog.get(key) {
                None => wrong.push(format!("{lang} falta: {key}")),
                Some(text) if gaps(text) != gaps(key) => {
                    wrong.push(format!("{lang} com lacunas diferentes: {key}"))
                }
                Some(_) => {}
            }
        }
        for key in catalog.keys().filter(|k| !keys.contains(*k)) {
            wrong.push(format!("{lang} sobra: {key}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
