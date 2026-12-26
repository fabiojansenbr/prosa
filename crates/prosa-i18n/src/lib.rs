//! Idioma da interface. O texto em português é a própria chave: `t!("Cancelado")` procura a
//! tradução em `textos/en.json` ou `textos/es.json` e, sem ela, mostra o português.
//!
//! `tests/textos.rs` recusa um texto sem tradução ou com uma lacuna `{assim}` a menos.
use std::{
    collections::HashMap,
    fmt::Display,
    sync::{
        atomic::{AtomicU8, Ordering},
        LazyLock,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    Pt,
    En,
    Es,
}

pub const ALL: [Lang; 3] = [Lang::Pt, Lang::En, Lang::Es];

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Self::Pt => "pt",
            Self::En => "en",
            Self::Es => "es",
        }
    }

    /// `pt_BR.UTF-8`, `es-419`, `en`. `None` para um idioma que a interface não tem.
    pub fn parse(tag: &str) -> Option<Self> {
        let base = tag.split(['-', '_', '.']).next()?.to_ascii_lowercase();
        ALL.into_iter().find(|l| l.code() == base)
    }

    /// O escolhido nas preferências; vazio ou desconhecido segue o sistema, e na falta dele, inglês.
    pub fn choose(setting: &str) -> Self {
        Self::parse(setting).unwrap_or_else(|| {
            sys_locale::get_locales()
                .find_map(|l| Self::parse(&l))
                .unwrap_or(Self::En)
        })
    }
}

/// Português até alguém escolher: é o idioma em que os testes conferem os textos.
static CURRENT: AtomicU8 = AtomicU8::new(Lang::Pt as u8);

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    ALL[usize::from(CURRENT.load(Ordering::Relaxed))]
}

type Catalog = HashMap<String, String>;

fn read(json: &str) -> Catalog {
    serde_json::from_str(json).unwrap_or_default()
}

static EN: LazyLock<Catalog> = LazyLock::new(|| read(include_str!("../textos/en.json")));
static ES: LazyLock<Catalog> = LazyLock::new(|| read(include_str!("../textos/es.json")));

pub fn text_in(lang: Lang, pt: &'static str) -> &'static str {
    let catalog = match lang {
        Lang::Pt => return pt,
        Lang::En => &*EN,
        Lang::Es => &*ES,
    };
    catalog.get(pt).map_or(pt, String::as_str)
}

pub fn text(pt: &'static str) -> &'static str {
    text_in(current(), pt)
}

/// Uma passada só: um valor que contenha `{chaves}` não é preenchido de novo.
pub fn fill(pt: &'static str, values: &[(&str, &dyn Display)]) -> String {
    let mut rest = text(pt);
    let mut out = String::with_capacity(rest.len() + 32);
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let found = after.split_once('}').and_then(|(name, tail)| {
            let (_, value) = values.iter().find(|(key, _)| *key == name)?;
            Some((value, tail))
        });
        if let Some((value, tail)) = found {
            out.push_str(&value.to_string());
            rest = tail;
        } else {
            out.push('{');
            rest = after;
        }
    }
    out + rest
}

/// `t!("Cancelado")` ou `t!("Sem conexão com {quem}", quem = nome)`.
#[macro_export]
macro_rules! t {
    ($pt:literal) => { $crate::text($pt) };
    ($pt:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::fill($pt, &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+])
    };
}

/// Marca um texto traduzível onde só cabe uma constante; quem o mostra chama `text`.
#[macro_export]
macro_rules! nt {
    ($pt:literal) => {
        $pt
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_tags() {
        for (tag, lang) in [
            ("pt_BR.UTF-8", Some(Lang::Pt)),
            ("pt-PT", Some(Lang::Pt)),
            ("es-419", Some(Lang::Es)),
            ("EN", Some(Lang::En)),
            ("C.UTF-8", None),
            ("ptx", None),
            ("", None),
        ] {
            assert_eq!(Lang::parse(tag), lang, "{tag}");
        }
        assert_eq!(Lang::choose("es"), Lang::Es);
    }

    #[test]
    fn values_are_not_filled_twice() {
        assert_eq!(t!("de {a} para {b}", a = "{b}", b = 2), "de {b} para 2");
        assert_eq!(t!("busca {q} e {a", a = 1), "busca {q} e {a");
    }
}
