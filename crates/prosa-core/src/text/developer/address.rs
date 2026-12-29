//! Formatação de texto. Não consulta o sistema de arquivos nem resolve o domínio.
use url::{Host, Url};

/// Não colar duas palavras comuns sem um separador explícito entre elas.
fn join(payload: &str, web: bool) -> Option<String> {
    let mut parts = payload.split_whitespace().peekable();
    let mut out = String::new();
    let separator = |c: char| "./\\_-:?=&#".contains(c);
    while let Some(word) = parts.next() {
        let mut next = |s: &str| parts.peek().is_some_and(|w| w.eq_ignore_ascii_case(s));
        let part = match word.to_lowercase().as_str() {
            "barra" | "slash" => "/",
            "ponto" | "punto" | "dot" => ".",
            "hífen" | "hifen" | "guion" | "guión" | "dash" | "hyphen" => "-",
            "underscore" | "sublinhado" => "_",
            "dois" if next("pontos") => {
                parts.next();
                ":"
            }
            "dos" if next("puntos") => {
                parts.next();
                ":"
            }
            "colon" => ":",
            "contrabarra" | "backslash" if !web => "\\",
            "contra" if !web && next("barra") => {
                parts.next();
                "\\"
            }
            "porta" | "puerto" | "port" if web => ":",
            "interrogação" | "interrogacao" | "interrogación" | "interrogacion" if web => "?",
            "question" if web && next("mark") => {
                parts.next();
                "?"
            }
            "igual" | "equals" if web => "=",
            "ampersand" if web => "&",
            "hash" if web => "#",
            _ => word,
        };
        if !out.is_empty() && !out.ends_with(separator) && !part.starts_with(separator) {
            return None;
        }
        if parts.peek().is_none() && part != word {
            return None;
        }
        out.push_str(part);
    }
    (!out.is_empty()).then_some(out)
}

pub(super) fn path(payload: &str) -> Option<String> {
    let path = join(payload, false)?;
    let mut body = path.as_str();
    if body.as_bytes().first()?.is_ascii_alphabetic() && body[1..].starts_with(':') {
        body = &body[2..];
        if !body.starts_with(['/', '\\']) {
            return None;
        }
    }
    if !body.chars().any(char::is_alphanumeric)
        || !body
            .chars()
            .all(|c| c.is_alphanumeric() || "./\\_-~+".contains(c))
        || body.contains("//")
        || body.ends_with('.')
    {
        return None;
    }
    Some(path)
}

pub(super) fn url(payload: &str) -> Option<String> {
    let (first, rest) = payload
        .split_once(char::is_whitespace)
        .unwrap_or((payload, ""));
    let address = if first.eq_ignore_ascii_case("http") || first.eq_ignore_ascii_case("https") {
        let tail = join(rest, true)?;
        format!(
            "{}://{}",
            first.to_ascii_lowercase(),
            tail.strip_prefix("://").unwrap_or(&tail)
        )
    } else {
        let address = join(payload, true)?;
        if address.contains("://") {
            address
        } else {
            format!("https://{address}")
        }
    };
    let (scheme, tail) = address.split_once("://")?;
    let authority = tail.split(['/', '?', '#']).next()?;
    // Url corrige algumas entradas inválidas e pode reinterpretar abreviações de IPv4.
    // Usar a análise apenas para conferir, preservando caixa, porta e zeros do original.
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
        || authority.is_empty()
        || authority.contains('@')
        || authority.ends_with(':')
        || address.contains(['\\', '<', '>', '"', '\x60'])
        || address.ends_with(['?', '#', '&', '='])
    {
        return None;
    }
    let parsed = Url::parse(&address).ok()?;
    match parsed.host()? {
        Host::Domain(name) if !domain(name) => return None,
        Host::Ipv4(ip) if authority.split(':').next()? != ip.to_string() => return None,
        _ => {}
    }
    Some(address)
}

fn domain(name: &str) -> bool {
    name == "localhost"
        || (name.contains('.')
            && name.len() <= 253
            && name.split('.').all(|label| {
                (1..=63).contains(&label.len())
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_preserve_case_digits_and_written_separators() {
        for (raw, expected) in [
            ("src barra main ponto rs", "src/main.rs"),
            ("src slash Main dot ts", "src/Main.ts"),
            ("src barra Main punto ts", "src/Main.ts"),
            (
                "barra API barra v001 barra dados hífen 03 ponto json",
                "/API/v001/dados-03.json",
            ),
            (
                "C dois pontos contra barra Usuários contrabarra Ana",
                r"C:\Usuários\Ana",
            ),
            ("ponto ponto barra src/App.svelte", "../src/App.svelte"),
            ("ponto env", ".env"),
        ] {
            assert_eq!(path(raw).as_deref(), Some(expected), "{raw}");
        }
        for raw in [
            "",
            "src barra",
            "dois arquivos",
            "a barra barra b",
            "a ponto",
            "a;rm",
            "http://host",
        ] {
            assert_eq!(path(raw), None, "{raw}");
        }
    }

    #[test]
    fn web_links_preserve_paths_ports_and_queries() {
        for (raw, expected) in [
            ("exemplo ponto com", "https://exemplo.com"),
            (
                "https exemplo ponto com barra API",
                "https://exemplo.com/API",
            ),
            (
                "http dois pontos barra barra localhost porta 0080 barra teste",
                "http://localhost:0080/teste",
            ),
            (
                "example dot org slash V2 question mark id equals 001",
                "https://example.org/V2?id=001",
            ),
            ("ejemplo punto es barra Inicio", "https://ejemplo.es/Inicio"),
            (
                "https://Example.com:443/Docs?id=07&lang=PT",
                "https://Example.com:443/Docs?id=07&lang=PT",
            ),
            ("127.0.0.1:8080", "https://127.0.0.1:8080"),
        ] {
            assert_eq!(url(raw).as_deref(), Some(expected), "{raw}");
        }
    }

    #[test]
    fn no_guesses_about_schemes_hosts_or_incomplete_instructions() {
        for raw in [
            "",
            "http",
            "exemplo ponto",
            "exemplo ponto com e depois",
            "example.com barra",
            "http:///foo.com",
            "https://a@b.com",
            "ftp://example.com",
            "example.com:70000",
            "127.1",
            "a..com",
            "-example.com",
            "x_.com",
            "https://",
            "example.com porta",
            "localhost porta teste",
            "javascript:alert(1)",
            "foo.com interrogação id igual",
        ] {
            assert_eq!(url(raw), None, "{raw}");
        }
    }
}
