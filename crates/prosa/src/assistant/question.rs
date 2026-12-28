//! Só a fala estabilizada do sistema passa por este filtro. A consulta manual é livre.

/// O Whisper pode juntar várias frases. Só a última pergunta vai para o índice e o cartão.
/// Pontos dentro de nomes como "app.rs" e números de versão não separam frases.
pub(super) fn detect(text: &str, at: u64, last: &mut Option<(u64, String)>) -> Option<String> {
    let elapsed = last
        .as_ref()
        .map_or(u64::MAX, |(time, _)| at.saturating_sub(*time));
    if elapsed < 2_000 {
        return None;
    }
    let recent = elapsed < 30_000;
    let mut start = 0;
    let mut found = None;
    for (i, mark) in text
        .match_indices(['.', '?', '!', '\n'])
        .chain([(text.len(), "")])
    {
        let end = i + mark.len();
        if mark == "." && text[end..].starts_with(char::is_alphanumeric) {
            continue;
        }
        let sentence = text[start..end].trim();
        start = end;
        let lower = sentence.to_lowercase();
        let words: Vec<_> = lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        if direct(&words, mark == "?", recent)
            && !prosa_core::assistant::topics(sentence).is_empty()
        {
            found = Some((sentence, words.join(" ")));
        }
    }
    let (sentence, key) = found?;
    if recent
        && last
            .as_ref()
            .is_some_and(|(_, previous)| key.starts_with(previous))
    {
        return None;
    }
    *last = Some((at, key));
    Some(sentence.to_owned())
}

fn direct(words: &[&str], marked: bool, recent: bool) -> bool {
    // Uma confirmação no fim de uma afirmação também costuma vir com interrogação.
    if matches!(
        words,
        [
            ..,
            "né" | "ne" | "certo" | "ok" | "beleza" | "entendeu" | "right" | "verdad"
        ] | [.., "né" | "ne", "gente" | "pessoal"]
            | [.., "não", "é"]
    ) {
        return false;
    }
    let words = match words {
        ["então" | "mas" | "pessoal" | "gente" | "so", rest @ ..] => rest,
        _ => words,
    };
    // Cumprimentos e testes de áudio pedem uma resposta dos participantes.
    if matches!(
        words,
        [
            "como",
            "vai" | "está" | "estão" | "tá",
            "você" | "vocês" | "pessoal"
        ] | ["como", "você" | "vocês", "vai" | "está" | "estão" | "tá"]
            | [.., "me", "ouvir" | "ouvindo" | "escutar" | "escutando"]
            | ["can", "you", "hear", "me"]
            | ["how", "are", "you"]
    ) {
        return false;
    }
    let [first, second, _, ..] = words else {
        return false;
    };
    // Mesmo sem pontuação, aceitar construções diretas. "Como eu disse" e
    // "Quando a gente terminar" começam como perguntas, mas não bastam.
    let clear = matches!(
        (*first, *second),
        ("qual" | "quais", "é" | "são" | "o" | "a" | "os" | "as")
            | (
                "como" | "onde" | "quando" | "quem",
                "funciona" | "fica" | "está" | "é" | "posso" | "devo" | "faz"
            )
            | ("por", "que")
            | (
                "what" | "how" | "where" | "when" | "why" | "who",
                "is" | "are" | "do" | "does" | "can"
            )
            | (
                "cómo" | "dónde" | "cuál" | "qué",
                "funciona" | "está" | "es" | "puedo"
            )
    ) || matches!(
        words,
        ["o", "que", "é" | "faz" | "significa" | "acontece", ..]
    ) || (*first == "como"
        && *second != "qualquer"
        && ["ar", "er", "ir"].iter().any(|s| second.ends_with(s)));
    if clear {
        return true;
    }
    if !marked {
        return false;
    }
    const INTERROGATIVES: &[&str] = &[
        "como", "qual", "quais", "quando", "quanto", "quantos", "quanta", "quantas", "onde",
        "quem", "que", "what", "how", "when", "why", "where", "who", "which", "cómo", "qué",
        "cuándo", "cuál", "cuáles", "dónde", "quién", "cuánto",
    ];
    const AUXILIARIES: &[&str] = &[
        "tem", "existe", "há", "posso", "pode", "podemos", "dá", "is", "are", "can", "does", "do",
        "hay", "puedo",
    ];
    const VERBS: &[&str] = &[
        "suporta", "aceita", "funciona", "permite", "precisa", "consegue", "usa", "tem", "pode",
    ];
    let follow_up = recent
        && matches!(
            words,
            ["e", "no" | "na" | "em", ..] | ["and", "on" | "in", ..] | ["y", "en", ..]
        );
    follow_up
        || INTERROGATIVES.contains(first)
        || AUXILIARIES.contains(first)
        || matches!(words, ["o", "que", ..])
        || words.iter().take(4).any(|w| VERBS.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversation_is_not_a_lookup() {
        for text in [
            "pais",
            "Pais?",
            "Os meus pais?",
            "Tá bom. Precisar de alguma coisa vai me falando.",
            "O que a gente decidiu foi manter o cadastro.",
            "Como você está?",
            "Como vocês estão?",
            "Você consegue me ouvir?",
            "Como qualquer outro projeto, temos testes.",
            "Can you hear me?",
            "É nossa, é loucura, né, gente?",
            "O Prosa funciona, né?",
            "Tudo bem?",
            "Bom dia, pessoal?",
            "Como é que é?",
            "Como funciona isso?",
            "Como eu disse, vamos revisar.",
            "Quando a gente terminar, aviso.",
            "O cadastro tem um campo país.",
            "Certo? Meus pais chegaram.",
            "E no Windows?",
            "It works, right?",
            "¿Todo bien?",
        ] {
            assert_eq!(detect(text, 0, &mut None), None, "{text}");
        }
    }

    #[test]
    fn direct_questions_with_a_subject() {
        for text in [
            "Como funciona o Prosa?",
            "Qual é o prazo",
            "Onde fica o cadastro",
            "Como configurar o login",
            "O Prosa suporta Linux?",
            "Tem suporte para OAuth?",
            "Qual o país?",
            "How does login work?",
            "¿Dónde está la configuración?",
        ] {
            assert_eq!(detect(text, 0, &mut None).as_deref(), Some(text), "{text}");
        }
    }

    #[test]
    fn only_the_question_is_searched_and_deduplicated() {
        let mut previous = None;
        let text = "Meus pais chegaram. Onde fica app.rs? Obrigado!";
        assert_eq!(
            detect(text, 1000, &mut previous).as_deref(),
            Some("Onde fica app.rs?")
        );
        assert!(detect("Qual o prazo?", 2000, &mut previous).is_none());
        assert!(detect("Certo? Onde fica app.rs?", 6000, &mut previous).is_none());
        assert!(detect("E no Windows?", 9000, &mut previous).is_some());
        assert!(detect("E no Linux?", 40000, &mut previous).is_none());
        assert!(detect("Onde fica app.rs?", 50000, &mut previous).is_some());
    }
}
