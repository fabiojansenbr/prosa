//! O que fazer com o texto que o Whisper devolve: juntar trechos e reconhecer o que não foi dito.

/// Repetição no fim da sequência: devolve o tamanho do bloco e quantas vezes ele aparece seguido.
pub fn repeats(tokens: &[i32]) -> Option<(usize, usize)> {
    (1..=tokens.len() / 2).find_map(|size| {
        let last = &tokens[tokens.len() - size..];
        let times = tokens
            .rchunks_exact(size)
            .take_while(|c| *c == last)
            .count();
        // "Não, não, não, não" é fala; a mesma frase três vezes seguidas, não.
        let limit = match size {
            1 => 8,
            2..=4 => 5,
            5..=8 => 4,
            _ => 3,
        };
        (times >= limit).then_some((size, times))
    })
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// O texto é um pedaço do que foi dado como contexto, com três palavras ou mais?
pub fn is_echo(text: &str, given: &str) -> bool {
    let (text, given) = (words(text), words(given));
    text.len() >= 3 && given.windows(text.len()).any(|w| w == text)
}

/// Só descarta o que ninguém ditaria: rótulos de som entre colchetes e créditos de legenda.
pub fn is_artifact(text: &str) -> bool {
    let text = text.trim();
    if !text.chars().any(char::is_alphanumeric) {
        return true;
    }
    let marks = ['[', ']', '(', ')', '*', '♪'];
    if text.starts_with(marks) && text.ends_with(marks) {
        return true;
    }
    let lower = text.to_lowercase();
    lower.contains("amara.org") && lower.split_whitespace().count() <= 9
}

/// Frases curtas que o Whisper inventa quando só há ruído ou música.
pub fn is_stock(text: &str) -> bool {
    const STOCK: [&str; 14] = [
        "a cidade no brasil",
        "amém",
        "aplausos",
        "boa noite",
        "e aí",
        "mãe",
        "música",
        "o que é isso",
        "obrigada",
        "obrigado",
        "risos",
        "tchau",
        "thank you",
        "you",
    ];
    let mut words = words(text);
    // "Tchau, tchau, tchau!" vale como uma vez só.
    words.dedup();
    STOCK.contains(&words.join(" ").as_str())
}

/// Emenda um trecho no texto. O Whisper põe ponto no fim de todo trecho, mesmo cortado no meio da
/// frase; se o seguinte continua em minúscula, a frase não tinha acabado.
pub fn join(text: &mut String, next: &str) {
    let next = next.trim();
    if next.is_empty() {
        return;
    }
    if text.is_empty() {
        text.push_str(next);
        return;
    }
    let mark = next.starts_with([',', '.', '?', '!', ';', ':', '…']);
    let goes_on = mark || next.starts_with(char::is_lowercase);
    if goes_on && text.ends_with('.') && !text.ends_with("..") {
        text.pop();
    }
    if !mark || text.is_empty() {
        text.push(' ');
    }
    text.push_str(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repetition_is_a_loop_only_when_nobody_would_say_it() {
        assert_eq!(repeats(&[1, 2, 3, 4]), None);
        assert_eq!(repeats(&[9, 1, 1, 1, 1]), None);
        assert_eq!(repeats(&[1; 8]), Some((1, 8)));
        let phrase: Vec<i32> = (0..12).collect();
        assert_eq!(repeats(&phrase.repeat(2)), None);
        assert_eq!(repeats(&phrase.repeat(3)), Some((12, 3)));
        assert_eq!(repeats(&[]), None);
    }

    #[test]
    fn echo_needs_three_words_in_order() {
        let given = "Hyprland, Omarchy, Kauê Nakamura.";
        assert!(is_echo("hyprland omarchy kauê", given));
        assert!(!is_echo("Hyprland, Omarchy.", given));
        assert!(!is_echo("Omarchy, Hyprland, Kauê", given));
        assert!(!is_echo("", given));
    }

    #[test]
    fn labels_and_credits_are_not_speech() {
        for text in [
            "",
            " ... ",
            "[Música]",
            "*risos*",
            "Legendas pela comunidade Amara.org",
        ] {
            assert!(is_artifact(text), "{text}");
        }
        for text in ["Obrigado.", "Coloque (sim) aqui", "Ok"] {
            assert!(!is_artifact(text), "{text}");
        }
    }

    #[test]
    fn stock_phrases_are_only_the_whole_text() {
        for text in ["E aí", "Tchau, tchau!", "Obrigado.", "Música"] {
            assert!(is_stock(text), "{text}");
        }
        assert!(!is_stock("Obrigado pela ajuda"));
        assert!(!is_stock(""));
    }

    #[test]
    fn a_sentence_cut_in_the_middle_is_sewn_back() {
        let mut text = String::new();
        for next in [
            "Eu fui ao mercado.",
            "e comprei pão.",
            "",
            " Depois voltei.",
        ] {
            join(&mut text, next);
        }
        assert_eq!(text, "Eu fui ao mercado e comprei pão. Depois voltei.");
    }
}
