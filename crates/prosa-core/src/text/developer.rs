//! Formatação de um trecho técnico por ditado. Não interpreta código nem abre URLs.
use super::{clean, fold};
use unicode_normalization::UnicodeNormalization;

mod address;

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Camel,
    Snake,
    Pascal,
    Path,
    Url,
    Symbol,
    Library,
}

/// None deixa o ditado seguir para a revisão normal. Depois de reconhecer
/// prefixo e categoria, mesmo um erro de sintaxe fica no aparelho.
pub fn developer_text(raw: &str, words: &[String]) -> Option<String> {
    let spoken = raw.trim();
    let phrase = spoken.strip_suffix('.').unwrap_or(spoken).trim_end();
    let (form, payload) = instruction(phrase)?;
    if spoken.len() > 512 || spoken.chars().any(char::is_control) {
        return Some(clean(spoken));
    }
    // Só uma instrução por vez. Não transformar a segunda em parte do nome.
    let mut remaining = payload;
    while !remaining.is_empty() {
        if instruction(remaining).is_some() {
            return Some(clean(spoken));
        }
        remaining = head(remaining).1;
    }
    let result = match form {
        Form::Camel | Form::Snake | Form::Pascal => identifier(form, payload),
        Form::Path => address::path(payload),
        Form::Url => address::url(payload),
        Form::Symbol => symbol(payload).map(str::to_owned),
        Form::Library => library(payload, words),
    };
    Some(result.unwrap_or_else(|| clean(spoken)))
}

fn head(s: &str) -> (&str, &str) {
    let (first, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
    (
        first.trim_end_matches([',', ':', '.', ';', '!', '?', '…', '—', '–']),
        rest.trim_start(),
    )
}

fn category(word: &str) -> Option<Form> {
    Some(match fold(word).as_str() {
        "camel" | "camelcase" | "camelo" => Form::Camel,
        "snake" | "snake_case" | "snakecase" | "sublinhado" => Form::Snake,
        "pascal" | "pascalcase" | "classe" => Form::Pascal,
        "caminho" | "path" | "ruta" => Form::Path,
        "url" | "endereco" => Form::Url,
        "simbolo" | "symbol" => Form::Symbol,
        "biblioteca" | "library" | "libreria" => Form::Library,
        _ => return None,
    })
}

fn instruction(phrase: &str) -> Option<(Form, &str)> {
    let (first, rest) = head(phrase);
    if !matches!(fold(first).as_str(), "codigo" | "code") {
        return None;
    }
    // Alguns transcritores unem "URL" ao começo do domínio com um hífen.
    if rest
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case("url-") || s.eq_ignore_ascii_case("url:"))
    {
        return Some((Form::Url, rest[4..].trim_start()));
    }
    let (kind, payload) = head(rest);
    let form = category(kind)?;
    if matches!(
        kind.to_ascii_lowercase().as_str(),
        "camel" | "snake" | "pascal"
    ) {
        let (case, name) = head(payload);
        return Some((
            form,
            if case.eq_ignore_ascii_case("case") {
                name
            } else {
                ""
            },
        ));
    }
    Some((form, payload))
}

fn identifier(kind: Form, payload: &str) -> Option<String> {
    let mut output = String::new();
    for (i, word) in payload.split_whitespace().enumerate() {
        let word = word.nfc().collect::<String>();
        if !word.chars().all(char::is_alphanumeric)
            || i == 0 && !word.starts_with(char::is_alphabetic)
            || i >= 16
        {
            return None;
        }
        if kind == Form::Snake && i != 0 {
            output.push('_');
        }
        let lower = fold(&word);
        if kind == Form::Snake || (kind == Form::Camel && i == 0) {
            output.push_str(&lower);
        } else if word
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            output.push_str(&word);
        } else {
            let mut chars = lower.chars();
            output.extend(chars.next()?.to_uppercase());
            output.push_str(chars.as_str());
        }
    }
    (!output.is_empty()).then_some(output)
}

fn symbol(payload: &str) -> Option<&'static str> {
    Some(match fold(payload).as_str() {
        "seta" | "arrow" | "flecha" => "=>",
        "seta fina" | "thin arrow" | "flecha fina" => "->",
        "igual" | "equals" => "=",
        "igual igual" | "double equals" | "doble igual" => "==",
        "triplo igual" | "triple equals" | "triple igual" => "===",
        "diferente" | "not equal" | "distinto" => "!=",
        "maior ou igual" | "greater or equal" | "mayor o igual" => ">=",
        "menor ou igual" | "less or equal" | "menor o igual" => "<=",
        "e logico" | "logical and" | "y logico" => "&&",
        "ou logico" | "logical or" | "o logico" => "||",
        "chaves" | "braces" | "llaves" => "{}",
        "abre parenteses" | "open parenthesis" | "abre parentesis" => "(",
        "fecha parenteses" | "close parenthesis" | "cierra parentesis" => ")",
        "parenteses" | "parentheses" | "parentesis" => "()",
        "colchetes" | "brackets" | "corchetes" => "[]",
        "ponto e virgula" | "semicolon" | "punto y coma" => ";",
        "dois pontos" | "colon" | "dos puntos" => ":",
        "arroba" | "at sign" => "@",
        "cerquilha" | "hash" | "almohadilla" => "#",
        "sublinhado" | "underscore" | "guion bajo" => "_",
        _ => return None,
    })
}

fn library(payload: &str, words: &[String]) -> Option<String> {
    if payload.is_empty() {
        return None;
    }
    // Uma grafia cadastrada pode decidir a caixa, mas não introduzir outro texto.
    let mut known = words
        .iter()
        .filter(|word| word.eq_ignore_ascii_case(payload));
    if let Some(word) = known.next() {
        if word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "@./_-+ ".contains(c))
            && known.all(|other| other == word)
        {
            return Some(word.clone());
        }
        return None;
    }
    Some(
        match payload.to_ascii_lowercase().as_str() {
            "react" => "React",
            "react native" => "React Native",
            "react dom" | "react-dom" => "react-dom",
            "vue" => "Vue",
            "svelte" => "Svelte",
            "angular" => "Angular",
            "node js" | "node.js" => "Node.js",
            "next js" | "next.js" => "Next.js",
            "typescript" | "type script" => "TypeScript",
            "javascript" | "java script" => "JavaScript",
            "numpy" | "num py" => "NumPy",
            "pandas" => "pandas",
            "pytorch" | "py torch" => "PyTorch",
            "tensorflow" | "tensor flow" => "TensorFlow",
            "fastapi" | "fast api" => "FastAPI",
            "django" => "Django",
            "flask" => "Flask",
            "tauri" => "Tauri",
            "serde" => "serde",
            "tokio" => "tokio",
            _ => return None,
        }
        .to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_in_the_three_languages() {
        for (raw, expected) in [
            ("Código camel, case, nome do cliente.", "nomeDoCliente"),
            ("Código Snake, case total da compra.", "total_da_compra"),
            ("Código Pascal, case, pedido de venda.", "PedidoDeVenda"),
            ("Código caminho src barra main ponto rs.", "src/main.rs"),
            ("código URL exemplo ponto com", "https://exemplo.com"),
            ("Código símbolo seta.", "=>"),
            ("Código Biblioteca React.", "React"),
            ("code camel case last payment date", "lastPaymentDate"),
            ("code snake case last payment date", "last_payment_date"),
            ("code pascal case last payment date", "LastPaymentDate"),
            ("code path src slash main dot rs", "src/main.rs"),
            ("code URL example dot com", "https://example.com"),
            ("code symbol arrow", "=>"),
            ("code library react", "React"),
            ("código camel case nombre del cliente", "nombreDelCliente"),
            ("código snake case nombre del cliente", "nombre_del_cliente"),
            ("código pascal case nombre del cliente", "NombreDelCliente"),
            ("código ruta src barra main punto rs", "src/main.rs"),
            ("código URL ejemplo punto com", "https://ejemplo.com"),
            ("código símbolo flecha", "=>"),
            ("código biblioteca react", "React"),
        ] {
            assert_eq!(developer_text(raw, &[]).as_deref(), Some(expected), "{raw}");
        }
    }

    #[test]
    fn portuguese_alternatives_acronyms_and_leading_zeroes() {
        for (raw, expected) in [
            ("Código camelo, nome do cliente.", "nomeDoCliente"),
            ("Código sublinhado total da compra.", "total_da_compra"),
            ("Código classe pedido de venda.", "PedidoDeVenda"),
            (
                "Código caminho pasta barra dados.texto",
                "pasta/dados.texto",
            ),
            ("Código endereço exemplo.com", "https://exemplo.com"),
            ("Código símbolo abre parênteses.", "("),
            ("Código Biblioteca Angular.", "Angular"),
            ("CÓDIGO: camelCase versão da API 007", "versaoDaAPI007"),
            ("Codigo snake_case código da ação 001", "codigo_da_acao_001"),
            ("code PascalCase HTTP client 02", "HTTPClient02"),
            ("code library node js", "Node.js"),
            (
                "Código URL. exemplo ponto com barra interno.",
                "https://exemplo.com/interno",
            ),
            ("Código url-exemplo.com", "https://exemplo.com"),
            ("Código… URL… exemplo ponto com", "https://exemplo.com"),
            ("Código! URL? exemplo ponto com", "https://exemplo.com"),
            ("Code? URL! example dot com", "https://example.com"),
            ("Code. Symbol. Arrow.", "=>"),
            ("código símbolo diferente", "!="),
        ] {
            assert_eq!(developer_text(raw, &[]).as_deref(), Some(expected), "{raw}");
        }
    }

    #[test]
    fn ordinary_dictation_is_not_a_command() {
        for input in [
            "Hoje escrevi código para minha equipe.",
            "O código sublinhado total da compra.",
            "Código de barras 001",
            "Code review starts tomorrow",
            "Use camel case nome do cliente",
            "código",
            "codebase library react",
            "Código de barras é necessário\npara identificar este produto.",
            &format!("Código de barras {}", "longo ".repeat(100)),
            "Explícame el código símbolo flecha",
        ] {
            assert_eq!(developer_text(input, &[]), None, "{input}");
        }
    }

    #[test]
    fn a_recognized_but_invalid_instruction_stays_literal() {
        for input in [
            "código camel case",
            "código snake case 007 registro",
            "code Pascal case work-in-progress",
            "código biblioteca",
            "code library unknown",
            "código símbolo zeta",
            "código caminho src barra mei 1.rs.",
            "code symbol arrow and then delete",
            "code path data slash",
            "code url javascript:alert(1)",
            "code URL https://user:pass@example.com",
            "code camel case email. Code library Angular.",
            "Código camel case nome código símbolo seta",
            "Código camel case código símbolo seta",
            "Code snake case name code library react",
            "code snake case line\ntwo",
            &format!("code camel case {}", "aa ".repeat(17)),
            &format!("code path src/{}", "x".repeat(512)),
        ] {
            assert_eq!(
                developer_text(input, &[]).as_deref(),
                Some(input.trim()),
                "{input}"
            );
        }
    }

    #[test]
    fn dictionary_only_selects_an_unambiguous_spelling() {
        assert_eq!(
            developer_text("código biblioteca react native", &["React Native".into()]).as_deref(),
            Some("React Native")
        );
        let raw = "código biblioteca prosa2";
        let words = ["ProSa2".into(), "ProSa3".into(), "Prosa2".into()];
        assert_eq!(developer_text(raw, &words[..2]).unwrap(), "ProSa2");
        assert_eq!(developer_text(raw, &words).unwrap(), raw);
        assert_eq!(developer_text(raw, &words[1..2]).unwrap(), raw);
    }
}
