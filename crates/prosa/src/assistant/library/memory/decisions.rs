//! Comparação local e conservadora. Nunca usa texto gerado pelo modelo como fala.
use super::{notes, Meta, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Serialize)]
pub(super) struct Speech<'a> {
    text: &'a str,
    session: i64,
    line: usize,
    at: u64,
}

// A chave inclui o objeto inteiro. "Aprovamos A" e "Rejeitamos B" não formam um par.
fn decision(text: &str) -> Option<(String, String)> {
    if text.contains(['?', '¿', ';', '\n']) {
        return None;
    }
    let normalized = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    let phrase = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    let phrase = phrase
        .strip_prefix("decisão: ")
        .or_else(|| phrase.strip_prefix("decision: "))
        .or_else(|| phrase.strip_prefix("decisión: "))
        .unwrap_or(&phrase);
    for (prefix, approved) in [
        ("aprovamos ", true),
        ("aprobamos ", true),
        ("we approved ", true),
        ("we approve ", true),
        ("rejeitamos ", false),
        ("rechazamos ", false),
        ("we rejected ", false),
        ("we reject ", false),
        ("não aprovamos ", false),
        ("no aprobamos ", false),
        ("we did not approve ", false),
    ] {
        if let Some(subject) = phrase.strip_prefix(prefix) {
            return Some((format!("approval {subject}"), approved.to_string()));
        }
    }
    for (suffix, approved) in [
        (" aprovado", true),
        (" aprovada", true),
        (" approved", true),
        (" aprobado", true),
        (" aprobada", true),
        (" rejeitado", false),
        (" rejeitada", false),
        (" rejected", false),
        (" rechazado", false),
        (" rechazada", false),
    ] {
        if let Some(subject) = phrase.strip_suffix(suffix) {
            return Some((format!("approval {subject}"), approved.to_string()));
        }
    }
    // Só comparamos valores explícitos de campos de decisão conhecidos.
    let (field, value) = phrase.split_once(':')?;
    let value = value.trim();
    if !value.is_empty()
        && matches!(
            field.trim(),
            "prazo"
                | "deadline"
                | "plazo"
                | "orçamento"
                | "budget"
                | "presupuesto"
                | "data de entrega"
                | "delivery date"
                | "fecha de entrega"
        )
    {
        return Some((field.trim().to_owned(), value.to_owned()));
    }
    None
}

pub(super) fn compare<'a>(
    current: &Meta,
    content: &'a notes::Content,
    others: &'a [(Meta, notes::Content)],
) -> Vec<[Speech<'a>; 2]> {
    let mut pairs = Vec::new();
    let mut previous: HashMap<String, Vec<(String, Speech)>> = HashMap::new();
    let sessions = std::iter::once((current, content)).chain(others.iter().map(|(m, c)| (m, c)));
    for (meta, data) in sessions {
        // Uma posição por assunto em cada sessão. Não comparamos uma fala consigo mesma.
        let mut here = HashMap::new();
        for (line, row) in data.lines.iter().enumerate() {
            if !matches!(row.kind.as_str(), "mic" | "system") {
                continue;
            }
            let Some((key, value)) = decision(&row.text) else {
                continue;
            };
            here.insert(
                key,
                (
                    value,
                    Speech {
                        text: &row.text,
                        session: meta.id,
                        line,
                        at: row.at,
                    },
                ),
            );
        }
        let mut rows: Vec<_> = here.into_iter().collect();
        rows.sort_by_key(|(_, (_, speech))| speech.line);
        for (key, (value, speech)) in rows {
            let entries = previous.entry(key).or_default();
            for (old, source) in entries.iter() {
                if *old != value {
                    pairs.push([*source, speech]);
                    if pairs.len() == 20 {
                        return pairs;
                    }
                }
            }
            entries.push((value, speech));
        }
    }
    pairs
}
