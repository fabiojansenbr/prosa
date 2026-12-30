//! Edições sobre uma seleção explícita no modo Perguntar. Não envia teclas de edição.
use crate::app::lock;
use prosa_core::{
    platform::{EditField, Target},
    session::Mode,
    Error, Result,
};
use prosa_i18n::t;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const TTL: Duration = Duration::from_secs(120);
const MAX_BYTES: usize = 32 * 1024;

struct Undo {
    at: Instant,
    target: Target,
    before: EditField,
    after: String,
}

#[derive(Default)]
pub struct Memory(Arc<Mutex<Option<Undo>>>);

impl Memory {
    pub fn clear(&self) {
        lock(&self.0).take();
    }

    pub fn delivered(&self, target: Target, before: EditField, after: String, undo: bool) {
        if undo {
            self.clear();
            return;
        }
        let old = lock(&self.0).replace(Undo {
            at: Instant::now(),
            target,
            before,
            after,
        });
        if old.is_some() {
            return;
        }
        // Um único temporizador serve também às edições que substituírem esta.
        let slot = Arc::clone(&self.0);
        if std::thread::Builder::new()
            .spawn(move || loop {
                let remaining = {
                    let mut state = lock(&slot);
                    let Some(edit) = state.as_ref() else { return };
                    let Some(delay) = TTL.checked_sub(edit.at.elapsed()) else {
                        state.take();
                        return;
                    };
                    delay
                };
                std::thread::sleep(remaining);
            })
            .is_err()
        {
            self.clear();
        }
    }

    pub fn prepare(
        &self,
        command: Command,
        target: &Target,
        field: Option<&EditField>,
    ) -> Result<String> {
        let field = field
            .filter(|f| !f.id.is_empty() && valid(&f.selected) && editable(target))
            .ok_or_else(changed)?;
        let before = field.selected.as_str();
        let result = match command {
            Command::Undo => {
                let state = lock(&self.0);
                return state.as_ref()
                    .filter(|last| last.at.elapsed() < TTL && last.target.id == target.id
                        && last.target.app == target.app && last.target.title == target.title && last.after == before
                        && last.before.id == field.id && last.before.start == field.start)
                    .map(|last| last.before.selected.clone())
                    .ok_or_else(|| Error::Insert(t!("Selecione o resultado da última edição na mesma janela em até dois minutos.").into()));
            }
            command => transform(command, before),
        };
        result.filter(|text| valid(text) && text != before)
            .ok_or_else(|| Error::Insert(t!("Confira o comando em Estilo. O trecho deve aparecer uma única vez na seleção.").into()))
    }
}

pub fn changed() -> Error {
    Error::Insert(
        t!("Selecione o texto em um campo editável e mantenha a mesma seleção e janela.").into(),
    )
}

fn valid(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= MAX_BYTES
        && !s
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
}

fn editable(t: &Target) -> bool {
    crate::snippets::safe(t)
}

pub fn same_field(initial: Option<&EditField>, current: Option<&EditField>) -> bool {
    initial.is_some_and(|f| !f.id.is_empty() && Some(f) == current)
}

pub fn unchanged(initial: &Target, now: &Target, before: &str, current: Option<&str>) -> bool {
    editable(initial)
        && editable(now)
        && initial.id == now.id
        && initial.app == now.app
        && initial.title == now.title
        && current == Some(before)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command<'a> {
    Remove(&'a str),
    Replace(&'a str, &'a str),
    Paragraph(&'a str),
    List,
    Undo,
    Invalid,
}

fn strip<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let start = input.get(..prefix.len())?;
    let tail = &input[prefix.len()..];
    let separator = |c: char| c.is_whitespace() || ",:;.!?…–—-".contains(c);
    (start.to_lowercase() == prefix && (tail.is_empty() || tail.starts_with(separator))).then(
        || {
            // Em "-5" e ".env", o sinal faz parte do argumento.
            let tail = tail.trim_start();
            tail.strip_prefix(separator)
                .filter(|rest| rest.starts_with(char::is_whitespace))
                .map_or(tail, str::trim_start)
        },
    )
}

/// Um prefixo reservado com argumentos inválidos nunca vira uma pergunta à IA.
pub fn parse(mode: Mode, raw: &str) -> Option<Command<'_>> {
    if mode != Mode::Ask {
        return None;
    }
    let raw = raw.trim().trim_end_matches(['.', '!', '?', '…']).trim_end();
    let plain = strip(raw, "editar texto");
    let args = plain.or_else(|| strip(raw, "prosa"))?;
    let mut reserved = false;
    for (prefix, erase, replace, by, paragraph, list, undo) in [
        (
            "editar",
            "apagar",
            "substituir",
            "por",
            "abrir parágrafo antes de",
            "criar lista",
            "desfazer",
        ),
        (
            "edit",
            "delete",
            "replace",
            "with",
            "new paragraph before",
            "make a list",
            "undo",
        ),
        (
            "editar",
            "borrar",
            "sustituir",
            "por",
            "nuevo párrafo antes de",
            "crear lista",
            "deshacer",
        ),
    ] {
        let rest = match plain {
            Some(rest) if prefix == "editar" => rest,
            Some(_) => continue,
            None => match strip(args, prefix) {
                Some(rest) => rest,
                None => continue,
            },
        };
        reserved = true;
        if rest.to_lowercase() == list {
            return Some(Command::List);
        }
        if rest.to_lowercase() == undo {
            return Some(Command::Undo);
        }
        if let Some(term) = strip(rest, erase) {
            return Some(Command::Remove(term));
        }
        if let Some(term) = strip(rest, paragraph).or_else(|| strip(rest, "nova linha antes de")) {
            return Some(Command::Paragraph(term));
        }
        if let Some(args) = strip(rest, replace) {
            let separators = args.match_indices(' ').filter_map(|(offset, _)| {
                let tail = &args[offset + 1..];
                let (word, new) = tail.split_once(' ')?;
                word.eq_ignore_ascii_case(by)
                    .then_some((args[..offset].trim(), new.trim()))
            });
            let mut unique = separators.peekable();
            let Some((term, new)) = unique.next() else {
                return Some(Command::Invalid);
            };
            if unique.peek().is_some() {
                return Some(Command::Invalid);
            }
            return Some(Command::Replace(term, new));
        }
    }
    reserved.then_some(Command::Invalid)
}

// Manter os índices na grafia original mesmo quando minúsculas mudam de tamanho.
fn locate<'a>(s: &'a str, term: &str) -> Option<(&'a str, &'a str, &'a str)> {
    if !valid(term) || term.len() > 256 {
        return None;
    }
    // Uma marca combinante ou parte de identificador não é uma fronteira.
    let word = |c: char| !c.is_whitespace() && !",.;:!?()[]{}«»“”\"".contains(c);
    let mut found = None;
    let key = term.to_lowercase();
    let length = term.chars().count();
    for (i, _) in s.char_indices() {
        if s[..i].ends_with(word) {
            continue;
        }
        let tail = &s[i..];
        let n = tail.char_indices().nth(length).map_or(tail.len(), |p| p.0);
        if !tail[n..].starts_with(word) && tail[..n].to_lowercase() == key {
            if found.is_some() {
                return None;
            }
            found = Some((&s[..i], &tail[..n], &tail[n..]));
        }
    }
    found
}

fn transform(command: Command, s: &str) -> Option<String> {
    match command {
        Command::Remove(term) => {
            let (left, _, right) = locate(s, term)?;
            let left = if right.is_empty() || right.starts_with([' ', '.', ',', ';', ':', '!', '?'])
            {
                left.strip_suffix(' ').unwrap_or(left)
            } else {
                left
            };
            let right = if left.is_empty() {
                right.trim_start_matches(' ')
            } else {
                right
            };
            Some(format!("{left}{right}"))
        }
        Command::Replace(term, new) if valid(new) => {
            let (left, _, right) = locate(s, term)?;
            Some(format!("{left}{new}{right}"))
        }
        Command::Paragraph(term) => {
            let (left, matched, right) = locate(s, term)?;
            let left = left.trim_end_matches(' ');
            if left.is_empty() || left.ends_with(['\r', '\n']) {
                return None;
            }
            Some(format!("{left}\n\n{matched}{right}"))
        }
        Command::List => {
            let items: Vec<_> = s
                .split(['\n', ';'])
                .map(str::trim)
                .filter(|i| !i.is_empty())
                .collect();
            if items.len() < 2
                || items.iter().any(|i| {
                    ["- ", "* ", "• "]
                        .iter()
                        .any(|prefix| i.starts_with(prefix))
                })
            {
                return None;
            }
            Some(
                items
                    .into_iter()
                    .map(|i| format!("• {i}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Target {
        Target {
            id: "42".into(),
            app: "editor".into(),
            editable: Some(true),
            ..Target::default()
        }
    }

    fn sample(text: &str) -> EditField {
        EditField {
            id: "body".into(),
            start: 3,
            selected: text.into(),
        }
    }

    fn apply(command: &str, selection: &str) -> Option<String> {
        let command = parse(Mode::Ask, command)?;
        Memory::default()
            .prepare(command, &editor(), Some(&sample(selection)))
            .ok()
    }

    #[test]
    fn punctuation_that_belongs_to_the_operand_is_preserved() {
        assert_eq!(
            apply("Editar texto, substituir -5 por 0", "Valores -5 e 5").as_deref(),
            Some("Valores 0 e 5")
        );
        assert_eq!(
            apply("Editar texto, substituir .env por x", "Abra .env ou env").as_deref(),
            Some("Abra x ou env")
        );
    }

    #[test]
    fn selection_and_field_identity_are_both_required() {
        let field = |id: &str, start| EditField {
            id: id.into(),
            start,
            selected: "x".into(),
        };
        let first = field("a", 1);
        assert!(!same_field(None, None));
        assert!(same_field(Some(&first), Some(&first)));
        assert!(!same_field(Some(&first), Some(&field("b", 1))));
        assert!(!same_field(Some(&first), Some(&field("a", 2))));
        assert!(apply("Editar texto, apagar Cafe", "Cafe\u{301} quente").is_none());
    }

    #[test]
    fn portuguese_transcriptions_from_the_voice_fixture() {
        for (raw, text, expected) in [
            ("Editar texto, apagar ontem.", "Viajei ontem.", "Viajei."),
            (
                "Editar texto, substituir hoje por amanhã.",
                "Vou hoje",
                "Vou amanhã",
            ),
            ("Editar texto, criar lista", "um; dois", "• um\n• dois"),
            (
                "Editar texto, nova linha antes de depois.",
                "Antes. Depois",
                "Antes.\n\nDepois",
            ),
            ("Prosa editar. Apagar ontem.", "Até ontem aqui", "Até aqui"),
        ] {
            assert_eq!(apply(raw, text).as_deref(), Some(expected));
        }
        assert_eq!(
            parse(Mode::Ask, "Editar texto, desfazer"),
            Some(Command::Undo)
        );
    }

    #[test]
    fn ordinary_words_and_other_modes_never_trigger_edits() {
        for sentence in [
            "Apagar tudo",
            "Prosa",
            "Desfazer",
            "A prosa editar este texto",
            "Prosa editorial",
            "Prosa editaríamos",
            "Faça uma lista",
        ] {
            assert_eq!(parse(Mode::Ask, sentence), None);
        }
        for mode in [Mode::Dictate, Mode::Translate] {
            assert_eq!(parse(mode, "Prosa editar criar lista"), None);
        }
        assert_eq!(
            parse(Mode::Ask, "Prosa editar algo desconhecido"),
            Some(Command::Invalid)
        );
    }

    #[test]
    fn exact_operations_with_transcription_punctuation() {
        for (command, before, expected) in [
            (
                "Prosa, editar: apagar muito.",
                "Gostei muito disso!",
                "Gostei disso!",
            ),
            (
                "Prosa editar substituir Ana por João.",
                "Olá, ANA!",
                "Olá, João!",
            ),
            (
                "Prosa editar abrir parágrafo antes de depois.",
                "Ontem. Depois disso",
                "Ontem.\n\nDepois disso",
            ),
            (
                "Prosa editar criar lista",
                "arroz; feijão\nmilho",
                "• arroz\n• feijão\n• milho",
            ),
            ("Prosa edit replace old WITH new", "Old house", "new house"),
            (
                "Prosa editar sustituir jueves por viernes",
                "El jueves",
                "El viernes",
            ),
            ("Prosa editar borrar esto", "Esto sí", "sí"),
            (
                "Prosa edit new paragraph before final",
                "Start. Final",
                "Start.\n\nFinal",
            ),
            ("Prosa editar crear lista", "té;café", "• té\n• café"),
        ] {
            assert_eq!(
                apply(command, before).as_deref(),
                Some(expected),
                "{command}"
            );
        }
    }

    #[test]
    fn no_ambiguous_partial_empty_or_unsafe_replacements() {
        for (command, text) in [
            ("apagar sim", "sim SIM"),
            ("apagar Ana", "Anabela e Joana"),
            ("apagar tudo", "tudo"),
            ("apagar", "texto"),
            ("substituir isso por aquilo por outro", "isso"),
            ("substituir isso por", "isso"),
            ("substituir nome por \x1bcomando", "nome"),
            ("criar lista", "apenas um"),
            ("criar lista", "• a\n• b"),
            ("abrir parágrafo antes de começo", "Começo da frase"),
        ] {
            assert!(
                apply(&format!("Prosa editar {command}"), text).is_none(),
                "{command}"
            );
        }
        assert!(apply(
            "Prosa editar apagar fim",
            &format!("{} fim", "a".repeat(MAX_BYTES))
        )
        .is_none());
    }

    #[test]
    fn changing_window_selection_or_editability_prevents_paste() {
        let start = editor();
        assert!(unchanged(&start, &editor(), "a", Some("a")));
        for now in [
            Target {
                terminal: true,
                ..editor()
            },
            Target {
                id: "43".into(),
                ..editor()
            },
            Target {
                app: "browser".into(),
                ..editor()
            },
            Target {
                title: "other".into(),
                ..editor()
            },
            Target {
                editable: Some(false),
                ..editor()
            },
        ] {
            assert!(!unchanged(&start, &now, "a", Some("a")));
        }
        assert!(!unchanged(&start, &editor(), "a", Some("b")));
        assert!(!unchanged(&start, &editor(), "a", None));
    }

    #[test]
    fn undo_requires_the_delivered_text_in_the_same_window_and_expires() {
        let memory = Memory::default();
        let ask = |t: &Target, s: &str| memory.prepare(Command::Undo, t, Some(&sample(s)));
        assert!(ask(&editor(), "fim").is_err());
        memory.delivered(editor(), sample("início"), "fim".into(), false);
        assert!(ask(
            &Target {
                title: "outro documento".into(),
                ..editor()
            },
            "fim"
        )
        .is_err());
        for other in [
            EditField {
                id: "subject".into(),
                ..sample("fim")
            },
            EditField {
                start: 7,
                ..sample("fim")
            },
        ] {
            assert!(memory
                .prepare(Command::Undo, &editor(), Some(&other))
                .is_err());
        }
        assert!(ask(
            &Target {
                id: "99".into(),
                ..editor()
            },
            "fim"
        )
        .is_err());
        assert!(ask(&editor(), "FIM").is_err());
        assert_eq!(ask(&editor(), "fim").unwrap(), "início");
        memory.delivered(editor(), sample("fim"), "início".into(), true);
        assert!(ask(&editor(), "fim").is_err());
        memory.delivered(editor(), sample("antes"), "depois".into(), false);
        lock(&memory.0).as_mut().unwrap().at -= TTL;
        assert!(ask(&editor(), "depois").is_err());
    }
}
