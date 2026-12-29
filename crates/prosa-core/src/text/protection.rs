//! Conferência local do texto revisado antes da colagem.
use super::Cleanup;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// Uma correção aprendida pode acrescentar termos, mas nunca consumir os que
/// já estavam presentes, mesmo que a fala tenha uma sugestão de autocorreção.
pub(super) fn preserves_names(original: &str, candidate: &str, words: &[String]) -> bool {
    let original = normalized(original);
    let candidate = normalized(candidate);
    let before = parts(&original);
    let names = Names::new(words, &before);
    let mut found = names.in_order(&parts(&candidate)).into_iter();
    names
        .in_order(&before)
        .into_iter()
        .all(|term| found.any(|next| next == term))
}

/// Compara dados já reconhecidos. A revisão completa pode converter números
/// por extenso em algarismos se ainda não havia nenhum número a conferir.
pub fn review_is_safe(original: &str, reviewed: &str, words: &[String], cleanup: Cleanup) -> bool {
    if reviewed.trim().is_empty() {
        return false;
    }
    // A caixa da parte alfabética de um código também pode importar.
    let codes = |word: &&str| has_number(word) && word.contains(char::is_uppercase);
    let mut known = parts(original).into_iter().filter(codes).peekable();
    if known.peek().is_some() && !known.eq(parts(reviewed).into_iter().filter(codes)) {
        return false;
    }
    let original = normalized(original);
    let reviewed = normalized(reviewed);
    let mut before = parts(&original);
    let after = parts(&reviewed);
    let names = Names::new(words, &before);
    // "Sara, digo, Sarah" deixa de obrigar o modelo a repetir Sara. Uma
    // negativa simples ("Sara, não Sarah") nunca abre essa exceção.
    before = corrected(&before, &names);
    if names.in_order(&before) != names.in_order(&after) {
        return false;
    }
    let full = cleanup == Cleanup::Full;
    let expected = numbers(&original, &before, full);
    let actual = numbers(&reviewed, &after, full);
    expected == actual || (full && expected.is_empty() && can_format_numbers(&before, &actual))
}

// Só aceitar valores novos se a própria fala contiver indícios de quantidade.
// Não tentamos interpretar toda a aritmética de números por extenso.
fn can_format_numbers(before: &[&str], actual: &[String]) -> bool {
    for word in actual {
        // Uma quantidade por si só não autoriza inventar uma porcentagem.
        // As formas portuguesas já reconhecidas estão em numbers.
        if (word.ends_with('%') || word.ends_with("por cento"))
            && !before.contains(&"percent")
            && !before
                .windows(2)
                .any(|w| matches!(w, ["per", "cent"] | ["por", "ciento"]))
        {
            return false;
        }
        let currency: &[&str] = match word.as_str() {
            "r$" => &["real", "reais"],
            "$" | "us$" => &["dólar", "dólares", "dollar", "dollars", "pesos"],
            "€" => &["euro", "euros"],
            "£" => &["libra", "libras", "pound", "pounds"],
            "¥" => &["iene", "ienes", "yen", "yuan"],
            _ => &[],
        };
        if !currency.is_empty() && !before.iter().any(|w| currency.contains(w)) {
            return false;
        }
        // "dois" não pode se tornar um identificador inventado.
        if has_number(word) && word.starts_with(char::is_alphabetic) {
            return false;
        }
    }
    let mut quantities = before
        .iter()
        .flat_map(|word| word.split('-'))
        .filter(|part| spoken_digit(part).is_some() || QUANTITIES.contains(part));
    let Some(word) = quantities.next() else {
        return false;
    };
    // Quantidades compostas continuam com a verificação geral acima.
    let Some(first) = simple_value(word) else {
        return true;
    };
    if quantities.next().is_some() {
        return true;
    }
    // Um único valor por extenso não justifica um segundo valor.
    let mut values = actual.iter().filter(|s| has_number(s));
    let Some(number) = values.next() else {
        return false;
    };
    if values.next().is_some() {
        return false;
    }
    let whole = number
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap_or_default();
    // Formatar sete reais como R$ 7,00 é permitido. Acrescentar centavos não é.
    if actual.iter().any(|s| s.contains(['$', '€', '£', '¥'])) {
        let suffix = &number[whole.len()..];
        return whole == first.to_string() && matches!(suffix, "" | ",00" | ".00" | ",0" | ".0");
    }
    whole == first.to_string()
        || ((number.contains(':') || number.ends_with('h')) && whole == (12 + first).to_string())
}

fn normalized(text: &str) -> String {
    let text: String = text.to_lowercase().nfc().collect();
    // Só uma lista de fato permite gerar marcadores. "1.0" é uma versão.
    let mut next = 1;
    let mut lines = vec![];
    for line in text.lines() {
        let trimmed = line.trim_start();
        let item = trimmed.strip_prefix(&format!("{next}. "));
        if item.is_some() {
            next += 1;
        }
        lines.push(item.unwrap_or(line));
    }
    if next > 2 {
        lines.join("\n")
    } else {
        text
    }
}

fn parts(text: &str) -> Vec<&str> {
    text.split_whitespace()
        .flat_map(|word| {
            let numeric = has_number(word);
            word.split(move |c| !numeric && matches!(c, ',' | ';' | ':' | '/'))
        })
        .flat_map(|word| word.split_inclusive(['$', '€', '£', '¥']))
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric() && !"+-−#%$€£¥".contains(c)))
        .filter(|s| !s.is_empty())
        .collect()
}

// Só indexar entradas que poderiam ocorrer no ditado. Evita varrer toda a
// transcrição para cada termo de um dicionário importado.
struct Names(HashMap<String, Vec<Vec<String>>>);

impl Names {
    fn new(words: &[String], before: &[&str]) -> Self {
        let seen: HashSet<_> = before.iter().copied().collect();
        let mut names = Self(HashMap::new());
        for word in words {
            let normalized: String = word.to_lowercase().nfc().collect();
            let term = parts(&normalized);
            if let Some(first) = term.first().filter(|first| seen.contains(**first)) {
                names
                    .0
                    .entry(first.to_string())
                    .or_default()
                    .push(term.into_iter().map(str::to_owned).collect());
            }
        }
        names
    }

    fn in_order(&self, words: &[&str]) -> Vec<&[String]> {
        let mut matches = vec![];
        for (i, word) in words.iter().enumerate() {
            if let Some(terms) = self.0.get(*word) {
                for term in terms {
                    if words[i..]
                        .get(..term.len())
                        .is_some_and(|slice| slice == term.as_slice())
                    {
                        matches.push(term.as_slice());
                    }
                }
            }
        }
        matches
    }
}

fn corrected<'a>(words: &[&'a str], names: &Names) -> Vec<&'a str> {
    let mut out = vec![];
    for (i, &word) in words.iter().enumerate() {
        let n = match &words[i + 1..] {
            ["digo", ..] => 1,
            ["não", "quer", "dizer", ..]
            | ["no", "i", "mean", ..]
            | ["no", "mejor", "dicho", ..] => 3,
            ["não", "melhor", ..]
            | ["no", "perdón", ..]
            | ["quer", "dizer", ..]
            | ["no", "wait", ..]
            | ["i", "mean", ..]
            | ["quiero", "decir", ..]
            | ["mejor", "dicho", ..] => 2,
            _ => 0,
        };
        if n != 0 {
            if let Some(&next) = words.get(i + n + 1) {
                if (has_number(word) && has_number(next))
                    || (names.0.contains_key(word) && names.0.contains_key(next))
                {
                    continue;
                }
            }
        }
        out.push(word);
    }
    out
}

fn has_number(word: &str) -> bool {
    word.chars().any(char::is_numeric)
}

static QUANTITIES: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    "dez onze doze treze catorze quatorze quinze dezesseis dezessete dezoito dezenove
    vinte trinta quarenta cinquenta sessenta setenta oitenta noventa cem cento duzentos
    trezentos quatrocentos quinhentos seiscentos setecentos oitocentos novecentos mil
    milhão milhões bilhão bilhões
    ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen
    twenty thirty forty fifty sixty seventy eighty ninety hundred thousand million billion
    diez once doce trece catorce quince dieciséis diecisiete dieciocho diecinueve veinte
    veintiuno veintidós veintitrés veinticuatro veinticinco veintiséis veintisiete veintiocho
    veintinueve treinta cuarenta cincuenta sesenta setenta ochenta noventa cien ciento
    doscientos trescientos cuatrocientos quinientos seiscientos setecientos ochocientos
    novecientos millón millones"
        .split_whitespace()
        .collect()
});

/// A revisão leve pode precisar interpretar quantidades ou instruções de lista.
pub(super) fn spoken_number(word: &str) -> bool {
    spoken_digit(word).is_some()
        || QUANTITIES.contains(word)
        || matches!(
            word,
            "dezasseis"
                | "dezassete"
                | "dezanove"
                | "duzentas"
                | "trezentas"
                | "quatrocentas"
                | "quinhentas"
                | "seiscentas"
                | "setecentas"
                | "oitocentas"
                | "novecentas"
                | "milhar"
                | "milhares"
                | "trilhão"
                | "trilhões"
                | "bilião"
                | "biliões"
                | "un"
                | "veintiún"
                | "veintiuna"
                | "doscientas"
                | "trescientas"
                | "cuatrocientas"
                | "quinientas"
                | "seiscientas"
                | "setecientas"
                | "ochocientas"
                | "novecientas"
                | "billón"
                | "billones"
                | "trillion"
        )
}

fn spoken_digit(word: &str) -> Option<char> {
    Some(match word {
        "zero" | "cero" => '0',
        "um" | "uma" | "one" | "uno" | "una" => '1',
        "dois" | "duas" | "two" | "dos" => '2',
        "três" | "three" | "tres" => '3',
        "quatro" | "four" | "cuatro" => '4',
        "cinco" | "five" => '5',
        "seis" | "six" => '6',
        "sete" | "seven" | "siete" => '7',
        "oito" | "eight" | "ocho" => '8',
        "nove" | "nine" | "nueve" => '9',
        _ => return None,
    })
}

fn simple_value(word: &str) -> Option<u32> {
    match word {
        "dez" | "ten" | "diez" => Some(10),
        _ => spoken_digit(word)?.to_digit(10),
    }
}

// Os termos de parts e corrected são fatias ordenadas do mesmo texto.
// Consultar o intervalo original distingue "7 um" de "7. Um exemplo".
fn together(text: &str, left: &str, right: &str) -> bool {
    let start = left.as_ptr() as usize - text.as_ptr() as usize + left.len();
    let end = right.as_ptr() as usize - text.as_ptr() as usize;
    text[start..end]
        .chars()
        .all(|c| matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
}

// Uma porcentagem completa vale como um dado, mesmo quando há artigos
// ou outros números na frase. Não interpretar o fim de uma quantidade
// maior ("cento e vinte") ou de uma fração ("dois vírgula cinco").
fn pt_percent(text: &str, words: &[&str], at: usize) -> Option<(u32, usize)> {
    let rest = &words[at..];
    let (value, n) = match rest {
        [value, "por", "cento", ..] if value.bytes().all(|b| b.is_ascii_digit()) => {
            let n: u32 = value.parse().ok()?;
            if n > 100 || n.to_string() != *value {
                return None;
            }
            (n, 3)
        }
        [value, "por", "cento", ..] => (pt_integer(value)?, 3),
        [tens, "e", unit, "por", "cento", ..] => {
            let a = pt_integer(tens)?;
            let b = pt_integer(unit)?;
            if !(20..=90).contains(&a) || a % 10 != 0 || !(1..=9).contains(&b) {
                return None;
            }
            (a + b, 5)
        }
        _ => return None,
    };
    if !rest[..n].windows(2).all(|p| together(text, p[0], p[1])) {
        return None;
    }
    let previous = &words[..at];
    if matches!(
        previous,
        [.., "vírgula" | "ponto" | "menos" | "mais" | "+" | "-" | "−"]
    ) || (!previous.ends_with(&["por", "cento", "e"])
        && matches!(previous, [.., prev, "e"] if spoken_number(prev) || has_number(prev)))
        || matches!(previous, [.., prev] if spoken_number(prev) || has_number(prev))
    {
        return None;
    }
    Some((value, n))
}

fn pt_integer(word: &str) -> Option<u32> {
    Some(match word {
        "zero" | "um" | "uma" | "dois" | "duas" | "três" | "quatro" | "cinco" | "seis" | "sete"
        | "oito" | "nove" | "dez" => simple_value(word)?,
        "onze" => 11,
        "doze" => 12,
        "treze" => 13,
        "catorze" | "quatorze" => 14,
        "quinze" => 15,
        "dezesseis" => 16,
        "dezessete" => 17,
        "dezoito" => 18,
        "dezenove" => 19,
        "vinte" => 20,
        "trinta" => 30,
        "quarenta" => 40,
        "cinquenta" => 50,
        "sessenta" => 60,
        "setenta" => 70,
        "oitenta" => 80,
        "noventa" => 90,
        "cem" => 100,
        _ => return None,
    })
}

fn numbers(text: &str, words: &[&str], full: bool) -> Vec<String> {
    let mut data: Vec<String> = vec![];
    let mut rest = words;
    while let Some((&word, tail)) = rest.split_first() {
        let offset = words.len() - rest.len();
        let previous = words[..offset].last().copied();
        if let Some((value, count)) = pt_percent(text, words, offset) {
            let (phrase, next) = rest.split_at(count);
            data.push(if full {
                format!("{value}%")
            } else {
                phrase.join(" ")
            });
            rest = next;
            continue;
        }
        // Se a expressão escapou da gramática acima, não autorizar
        // conversões numéricas com base apenas na palavra "cento".
        if word == "por" && tail.first() == Some(&"cento") {
            let count = words[..offset]
                .iter()
                .rev()
                .take_while(|&&part| {
                    has_number(part)
                        || spoken_number(part)
                        || matches!(
                            part,
                            "e" | "vírgula" | "ponto" | "mais" | "menos" | "+" | "-" | "−"
                        )
                })
                .count();
            data.push(words[offset - count..offset + 2].join(" "));
            rest = &tail[1..];
            continue;
        }
        // Vincular o símbolo ao valor adjacente, inclusive se o valor se repetir.
        if word == "%" {
            if let Some(number) = data.last_mut().filter(|_| {
                previous.is_some_and(|prev| has_number(prev) && together(text, prev, word))
            }) {
                number.push('%');
            } else {
                data.push(word.to_owned());
            }
            rest = tail;
            continue;
        }
        if full && tail.first() == Some(&"%") && together(text, word, tail[0]) {
            if let Some(value) = simple_value(word) {
                data.push(format!("{value}%"));
                rest = &tail[1..];
                continue;
            }
        }
        // Um rótulo explícito permite pares curtos e mistos ("código zero 7").
        // Fora desse contexto, "um" pode ser artigo e "dos" uma preposição.
        let labeled = matches!(
            previous,
            Some("código" | "codigo" | "code" | "clave" | "pin")
        );
        if labeled || spoken_digit(word).is_some() {
            let digits: String = rest
                .iter()
                .map_while(|s| {
                    if labeled && s.len() == 1 && s.as_bytes()[0].is_ascii_digit() {
                        s.chars().next()
                    } else {
                        spoken_digit(s)
                    }
                })
                .collect();
            let minimum = if labeled { 2 } else { 3 };
            if digits.len() >= minimum {
                let (code, next) = rest.split_at(digits.len());
                // "código 7 dos pedidos" não dita 72. Em caso de ambiguidade
                // preservar a sequência, sem autorizar a junção de partes.
                let ambiguous = labeled && previous != Some("clave") && code.contains(&"dos");
                let separated = code
                    .windows(2)
                    .any(|pair| !together(text, pair[0], pair[1]));
                data.push(if full && !ambiguous && !separated {
                    digits
                } else {
                    code.join(" ")
                });
                rest = next;
                continue;
            }
        }
        rest = tail;
        if full {
            // O modelo pode juntar algarismos soltos e reagrupar um telefone brasileiro.
            if let [number, ..] = tail {
                if word.len() == 2
                    && word.bytes().all(|b| b.is_ascii_digit())
                    && phone(number, &[5, 4])
                {
                    data.push(format!("{word}{}", number.replace('-', "")));
                    rest = &tail[1..];
                    continue;
                }
            }
            if phone(word, &[2, 1, 4, 2, 2]) {
                data.push(word.replace('-', ""));
                continue;
            }
            if word.len() == 1 && has_number(word) {
                let count = words[offset..]
                    .windows(2)
                    .take_while(|pair| {
                        pair[1].len() == 1
                            && has_number(pair[1])
                            && together(text, pair[0], pair[1])
                    })
                    .count();
                data.push(format!("{word}{}", tail[..count].concat()));
                rest = &tail[count..];
                continue;
            }
        }
        if has_number(word)
            || word.contains(['$', '€', '£', '¥'])
            || matches!(word, "+" | "-" | "−") && tail.first().is_some_and(|s| has_number(s))
        {
            data.push(word.to_owned());
        }
    }
    data
}

fn phone(word: &str, shape: &[usize]) -> bool {
    word.len() == shape.iter().sum::<usize>() + shape.len() - 1
        && word.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        && word.split('-').map(str::len).eq(shape.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn safe(raw: &str, reviewed: &str, level: Cleanup) -> bool {
        let words = ["Sara", "Sarah", "Maria Clara", "João", "C++"].map(String::from);
        review_is_safe(raw, reviewed, &words, level)
    }

    #[test]
    fn learned_changes_can_add_but_never_remove_known_terms() {
        let words = ["Sara", "Sarah", "João", "Maria Clara"].map(String::from);
        assert!(preserves_names("sara e mar", "Sara e Maria Clara", &words));
        assert!(!preserves_names("Sara, digo, Sarah", "Sarah.", &words));
        assert!(!preserves_names(
            "Maria Clara e João",
            "Maria e João.",
            &words
        ));
    }

    #[test]
    fn keeps_dictionary_names_in_sequence_as_whole_terms() {
        for (raw, reviewed) in [
            ("chame a Sara", "Chame a Sarah."),
            ("Sara e Sarah", "Sarah e Sara"),
            ("Sara e Sarah", "Sara e Sara."),
            ("Sara,Sarah", "Sarah,Sarah"),
            ("Sara e Sara", "Sara."),
            ("a Maria Clara ligou", "A Maria ligou."),
            ("João", "Joao"),
            ("aprendi C++", "Aprendi C."),
        ] {
            assert!(!safe(raw, reviewed, Cleanup::Full), "{raw}");
        }
        assert!(safe(
            "oi sara e maria clara",
            "Oi, Sara e Maria Clara!",
            Cleanup::Light
        ));
        assert!(safe("de Saragoça", "De Zaragoza.", Cleanup::Full));
        assert!(safe("o joa\u{303}o", "O João.", Cleanup::Full));
    }

    #[test]
    fn protects_digit_order_separators_signs_codes_and_currency() {
        for (raw, reviewed) in [
            ("pague R$ 10,50", "Pague R$ 1050."),
            ("R$ 10,50", "US$ 10,50"),
            ("R$ 10,50", "10,50"),
            ("chega 12/03", "Chega 03/12."),
            ("às 10:15", "Às 10:51."),
            ("código AB-0017", "Código AB-017."),
            ("AB-0017", "AC-0017"),
            ("extensão 1122", "Extensão 122."),
            ("v2.1.0", "v2.1"),
            ("-10", "10"),
            ("50%", "50"),
            ("402, não 404", "402"),
            ("reunião às 10", "Reunião."),
            ("12 e 34", "1 e 234"),
            ("diga algo", ""),
        ] {
            for level in [Cleanup::Light, Cleanup::Full] {
                assert!(!safe(raw, reviewed, level), "{raw} -> {reviewed}");
            }
        }
        assert!(safe(
            "AB-0017, 12/03 e R$ 10,50",
            "AB-0017, 12/03 e R$10,50.",
            Cleanup::Full
        ));
    }

    #[test]
    fn allows_spoken_corrections_without_erasing_a_contrast() {
        assert!(safe("Sara, digo, Sarah", "Sarah.", Cleanup::Full));
        assert!(safe(
            "ligue às 3, quer dizer, 4",
            "Ligue às 4.",
            Cleanup::Light
        ));
        assert!(!safe(
            "ligue às 3, quer dizer, 4",
            "Ligue às 3.",
            Cleanup::Full
        ));
        assert!(!safe("Sara, não Sarah", "Sarah.", Cleanup::Full));
    }

    #[test]
    fn digit_words_in_identifiers_keep_leading_zeros_and_repetitions() {
        for (raw, digits, wrong) in [
            ("código zero zero quatro dois", "0042", "042"),
            ("gate code one one two two", "1122", "122"),
            ("clave cero uno dos tres", "0123", "0124"),
        ] {
            assert!(safe(raw, digits, Cleanup::Full));
            assert!(!safe(raw, wrong, Cleanup::Full));
            assert!(!safe(raw, digits, Cleanup::Light));
            assert!(safe(raw, raw, Cleanup::Light));
        }
        assert!(!safe("one one two two", "one two two", Cleanup::Light));
    }

    #[test]
    fn correction_cues_in_the_three_languages_preserve_only_the_final_number() {
        for cue in [
            "não, quer dizer",
            "não, melhor",
            "no, perdón",
            "no, I mean",
            "no, wait",
            "no, mejor dicho",
        ] {
            let raw = format!("sala 402, {cue}, 404");
            for level in [Cleanup::Light, Cleanup::Full] {
                assert!(safe(&raw, "Sala 404.", level), "{raw}");
                assert!(!safe(&raw, "Sala 402.", level), "{raw}");
                assert!(!safe(&raw, "Sala 405.", level), "{raw}");
            }
        }
        for contrast in ["402, não 404", "402, no 404", "402, not 404"] {
            assert!(!safe(contrast, "404", Cleanup::Full));
        }
    }

    #[test]
    fn codes_respect_sentence_boundaries_and_ambiguous_words() {
        for (raw, wrong) in [
            ("código 7 dos pedidos", "código 72 dos pedidos"),
            ("código dos 2 pedidos", "código 22 pedidos"),
            ("código 7. Um exemplo", "código 71. Um exemplo"),
            ("código 7\num exemplo", "código 71 um exemplo"),
            ("taxas de 1, 2 %", "taxas de 12%"),
            ("taxa de dez %", "taxa de 11%"),
        ] {
            assert!(safe(raw, raw, Cleanup::Full));
            assert!(!safe(raw, wrong, Cleanup::Full), "{raw}");
        }
        assert!(safe("clave dos cinco", "Clave 25.", Cleanup::Full));
        assert!(safe("taxa de dez %", "Taxa de 10%.", Cleanup::Full));
    }

    #[test]
    fn full_cleanup_requires_evidence_before_adding_figures() {
        for (raw, reviewed) in [
            ("orçamento em aberto", "Orçamento de R$ 10,50."),
            ("envie o pedido", "Envie o pedido AB-0017."),
            ("ligue para a equipe", "Ligue para a equipe às 12:30."),
            ("um pedido", "Um pedido de R$ 100."),
            ("sala dois", "Sala AB-0017."),
            ("sala dois", "Sala 402."),
            ("sala dois", "Sala 2 e 999."),
            ("sete reais", "R$ 7,99"),
            ("dez reais", "R$ 9.999"),
            ("two dollars", "$2.05"),
            ("tres euros", "3,10 €"),
            ("código AB-0017", "Código ab-0017."),
        ] {
            assert!(!safe(raw, reviewed, Cleanup::Full), "{raw}");
        }
        for (raw, reviewed) in [
            ("pague doze mil e quinhentos reais", "Pague R$ 12.500."),
            ("custou um real", "Custou R$ 1,00."),
            ("sete reais", "R$ 7,00"),
            ("two dollars", "$2.00"),
            ("tres euros", "3 €"),
            ("ten dollars", "$10"),
            ("diez euros", "10 €"),
            ("às três da tarde", "Às 15h."),
            ("sala dois", "Sala 2."),
            ("primeiro um lanche depois café", "1. Um lanche\n2. Café"),
            ("version zero point three point zero", "Version 0.3.0."),
        ] {
            assert!(safe(raw, reviewed, Cleanup::Full), "{raw}");
        }
    }

    #[test]
    fn allows_layout_and_full_cleanup_formatting() {
        for (raw, reviewed) in [
            (
                "primeiro sala 402 depois sala 404",
                "1. Sala 402\n2. Sala 404",
            ),
            ("pin 0 0 4 2", "PIN 0042."),
            ("order zero zero four two", "Order 0042."),
            ("ligue 21-9-9876-54-32", "Ligue (21) 99876-5432."),
            ("dez reais", "R$ 10"),
        ] {
            assert!(safe(raw, reviewed, Cleanup::Full), "{raw}");
        }
        assert!(!safe(
            "order zero zero four two",
            "Order 0042.",
            Cleanup::Light
        ));
        assert!(!safe("pin 0 0 4 2", "PIN 0042.", Cleanup::Light));
    }
}
