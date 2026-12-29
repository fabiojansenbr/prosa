//! Grafias confirmadas neste aplicativo. A transcrição original permanece no histórico.
use std::{borrow::Cow, collections::HashMap};
use unicode_normalization::UnicodeNormalization;

/// Aplica apenas os pares que o banco confirmou para o destino. Uma única passagem
/// evita que o resultado de uma troca acione a seguinte.
pub fn apply_corrections<'a>(
    raw: &'a str,
    pairs: &[(String, String)],
    dictionary: &[String],
) -> Cow<'a, str> {
    if pairs.is_empty() {
        return Cow::Borrowed(raw);
    }
    let lower = raw.nfc().collect::<String>().to_lowercase();
    let mut confirmed = HashMap::new();
    for (heard, word) in pairs {
        if heard
            .chars()
            .filter(char::is_ascii_digit)
            .eq(word.chars().filter(char::is_ascii_digit))
        {
            confirmed.insert(heard.as_str(), word.as_str());
        }
    }

    // Conservar índices no original, inclusive quando NFC ou caixa mudam o tamanho.
    let mut spans = Vec::new();
    let mut at = 0;
    for part in raw.split_inclusive(char::is_whitespace) {
        at += part.len();
        let rest = part.trim_start_matches(['“', '‘', '«', '"', '\'', '(', '[', '{']);
        let token = rest.trim_end().trim_end_matches([
            '”', '’', '»', '"', '\'', ')', ']', '}', '.', ',', ':', '!', '?', '…', ';',
        ]);
        if !token.is_empty() {
            let start = at - rest.len();
            spans.push(start..start + token.len());
        }
    }

    let mut out = String::new();
    let mut copied = 0;
    let mut i = 0;
    while i < spans.len() {
        let start = spans[i].start;
        let mut replacement = None;
        // learned_words admite no máximo quatro palavras de cada lado.
        for j in i..(i + 4).min(spans.len()) {
            if j > i && &raw[spans[j - 1].end..spans[j].start] != " " {
                break;
            }
            let end = spans[j].end;
            let key = raw[start..end].nfc().collect::<String>().to_lowercase();
            if let Some(&word) = confirmed.get(key.as_str()) {
                // Duas grafias no mesmo ditado podem ser intencionais ("Sara e Sarah").
                let destination = word.to_lowercase();
                if key == destination || !super::mentions(&lower, &destination) {
                    replacement = Some((j, end, word));
                }
            }
        }
        if let Some((last, end, word)) = replacement {
            out.push_str(&raw[copied..start]);
            out.push_str(word);
            copied = end;
            i = last;
        }
        i += 1;
    }
    if copied == 0 {
        return Cow::Borrowed(raw);
    }
    out.push_str(&raw[copied..]);
    // A correção de um nome curto não pode modificar um nome composto cadastrado.
    if super::protection::preserves_names(raw, &out, dictionary) {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(raw)
    }
}

/// Só restaura a caixa mista cadastrada quando a revisão deixou a frase
/// intacta (salvo pontuação final). Não se sobrepõe a uma edição ou regra.
pub fn dictionary_case(raw: &str, mut reviewed: String, ctx: &super::Context) -> String {
    const END: [char; 3] = ['.', '!', '?'];
    const SENSITIVE: &[&str] = &[
        "senha",
        "password",
        "contraseña",
        "chave",
        "key",
        "clave",
        "token",
        "pin",
        "código",
        "code",
        "comando",
        "command",
        "sudo",
        "npm",
        "pip",
        "git",
        "brew",
        "cargo",
    ];
    if ctx.words.is_empty()
        || !reviewed.trim().contains(char::is_whitespace)
        || reviewed.contains(['`', '/', '\\', '=', '@', '$', '_'])
        || ctx.target.terminal
        || !ctx.style.is_empty()
        || ctx.cfg.rule_for(&ctx.target.app).is_some()
        || raw.trim().trim_end_matches(END) != reviewed.trim_end_matches(END)
    {
        return reviewed;
    }

    // Indexar apenas palavras isoladas do texto. Uma repetição pode
    // contrastar duas grafias. Não tocar em siglas, caminhos ou códigos.
    let mut candidates = HashMap::new();
    let mut at = 0;
    for chunk in reviewed.split_inclusive(char::is_whitespace) {
        let token = chunk
            .trim_end()
            .trim_end_matches(['.', ',', ':', ';', '!', '?']);
        let lower = token.to_lowercase();
        if super::REVIEW_CUES.contains(lower.as_str()) || SENSITIVE.contains(&lower.as_str()) {
            return reviewed;
        }
        if token.len() >= 4 && token.bytes().all(|b| b.is_ascii_alphabetic()) {
            candidates
                .entry(lower)
                .and_modify(|v| *v = None)
                .or_insert(Some((at, None)));
        }
        at += chunk.len();
    }
    if candidates.is_empty() {
        return reviewed;
    }
    for word in ctx.words {
        if !word.is_ascii() {
            continue;
        }
        let Some(slot) = candidates.get_mut(&word.to_ascii_lowercase()) else {
            continue;
        };
        if let Some((_, known)) = slot {
            if known.is_some() && *known != Some(word) {
                *slot = None;
            } else {
                *known = Some(word);
            }
        }
    }
    for (start, known) in candidates.into_values().flatten() {
        let Some(word) = known else { continue };
        let span = start..start + word.len();
        if word
            .as_bytes()
            .windows(2)
            .any(|p| p[0].is_ascii_lowercase() && p[1].is_ascii_uppercase())
            && reviewed[span.clone()].contains(char::is_lowercase)
            && &reviewed[span.clone()] != word
        {
            // Letras ASCII iguais ignorando caixa mantêm todos os índices.
            reviewed.replace_range(span, word);
        }
    }
    reviewed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Context;

    #[test]
    fn preserva_caixa_somente_em_termos_tecnicos_inequivocos() {
        let words = ["GitHub", "PostgreSQL", "TypeScript", "Sara", "CMake"].map(String::from);
        let ctx = Context {
            target: &Default::default(),
            words: &words,
            style: "",
            cfg: &Default::default(),
        };
        let raw = "Às vezes o Github,  postgreSQL e\ntypescript";
        assert_eq!(
            dictionary_case(raw, format!("{raw}."), &ctx),
            "Às vezes o GitHub,  PostgreSQL e\nTypeScript."
        );
        for text in [
            "Sem grafia técnica, sara e MARINA.",
            "Não troque Github e GitHub.",
            "Github e GITHUB.",
            "GITHUB no terminal.",
            "Coloque github em minúsculas.",
            "https://github.com @github github.com github@domain.org ~/.github github-2 github_2",
            "‘github’ `github` /github :github #github github2",
            "Confira o banco posto vsql.",
            "Github.",
            "A minha senha é Github.",
            "npm install github",
            "Veja o token github.",
        ] {
            assert_eq!(dictionary_case(text, text.into(), &ctx), text);
        }
        let raw = "Veja o Github.";
        let edited = "Veja o github.";
        assert_eq!(dictionary_case(raw, edited.into(), &ctx), edited);
        for protected in [
            Context {
                words: &["GitHub".into(), "Github".into(), "GitHub".into()],
                ..ctx
            },
            Context {
                target: &crate::platform::Target {
                    terminal: true,
                    ..Default::default()
                },
                ..ctx
            },
            Context {
                style: "manter caixa",
                ..ctx
            },
        ] {
            assert_eq!(dictionary_case(raw, raw.into(), &protected), raw);
        }
    }

    #[test]
    fn corrige_termos_inteiros_sem_alterar_espacos_ou_reaplicar_a_troca() {
        let pairs = [
            ("taís".into(), "Thaís".into()),
            ("hyper land".into(), "Hyprland".into()),
            ("hyprland".into(), "Outra".into()),
        ];
        let raw = "Olá, “TAI\u{301}S”!  Teste o hyper land.\nHyper\nland";
        assert_eq!(
            apply_corrections(raw, &pairs, &[]),
            "Olá, “Thaís”!  Teste o Hyprland.\nHyper\nland"
        );
    }

    #[test]
    fn uma_parte_de_outra_palavra_nao_e_um_segundo_nome() {
        let pairs = [("alen".into(), "Alan".into())];
        let words = ["Alan".into()];
        assert_eq!(
            apply_corrections("Alen fez o balanço.", &pairs, &words),
            "Alan fez o balanço."
        );
        assert_eq!(
            apply_corrections("Alen e Alan.", &pairs, &words),
            "Alen e Alan."
        );
    }

    #[test]
    fn preserva_nomes_distintos_codigos_e_enderecos() {
        let pairs = [
            ("tais".into(), "Thaís".into()),
            ("abc1".into(), "ABC2".into()),
        ];
        for raw in [
            "Tais e Thaís são pessoas diferentes.",
            "Detalhes: portais, Tais-01, tais@exemplo.com, @tais, tais.rs, abc1.",
            "https://exemplo.com/tais e tais_2",
        ] {
            assert_eq!(apply_corrections(raw, &pairs, &[]), raw);
        }
        assert_eq!(
            apply_corrections("Oi, Tais", &pairs, &["Tais".into()]),
            "Oi, Tais"
        );
    }

    #[test]
    fn uma_correcao_nao_pode_alterar_parte_de_um_nome_composto() {
        let pairs = [("sara".into(), "Sarah".into())];
        let words = ["Sara Mota".into(), "Sarah".into()];
        assert_eq!(
            apply_corrections("Ligue para Sara Mota.", &pairs, &words),
            "Ligue para Sara Mota."
        );
        assert_eq!(
            apply_corrections("Ligue para Sara.", &pairs, &words),
            "Ligue para Sarah."
        );
    }

    #[test]
    fn grafias_confirmadas_respeitam_o_termo_mais_longo_e_a_caixa() {
        let pairs = [
            ("hyper".into(), "Hiper".into()),
            ("hyper land".into(), "Hyprland".into()),
            ("github".into(), "GitHub".into()),
        ];
        assert_eq!(
            apply_corrections("Hyper land, github.", &pairs, &["GitHub".into()]),
            "Hyprland, GitHub."
        );
    }
}
