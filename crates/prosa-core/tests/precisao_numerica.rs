//! Pares rotulados na entrada do revisor, após a transcrição.
use prosa_core::{config::Cleanup, text::review_is_safe};

#[test]
fn preserves_numeric_content_and_rejects_changes() {
    for n in 1..=250 {
        let next = n + 1;
        let cases = [
            (format!("pedido AB{n:05}"), format!("pedido AB{n:04}")),
            (format!("lote {n:05}"), format!("lote {next:05}")),
            (format!("total R$ {n},05"), format!("total R$ {n},50")),
            (
                format!("dia 07/08/{}", 2000 + n),
                format!("dia 08/07/{}", 2000 + n),
            ),
        ];
        for (original, altered) in cases {
            for cleanup in [Cleanup::Light, Cleanup::Full] {
                assert!(
                    review_is_safe(&original, &format!("{original}."), &[], cleanup),
                    "{original}"
                );
                assert!(
                    !review_is_safe(&original, &altered, &[], cleanup),
                    "{original} => {altered}"
                );
            }
        }
    }
}

#[test]
fn two_spoken_code_digits_keep_zeros_order_and_repetitions() {
    for (raw, formatted, changed, regrouped, shortened) in [
        (
            "código zero sete",
            "Código 07.",
            "código zero oito",
            "código 70",
            "código 7",
        ),
        (
            "code one two",
            "Code 12.",
            "code one three",
            "code 21",
            "code 2",
        ),
        (
            "clave cero cinco",
            "Clave 05.",
            "clave cero seis",
            "clave 50",
            "clave 5",
        ),
        (
            "PIN três três",
            "PIN 33.",
            "PIN três quatro",
            "PIN 333",
            "PIN 3",
        ),
    ] {
        for level in [Cleanup::Light, Cleanup::Full] {
            assert!(review_is_safe(raw, &format!("{raw}."), &[], level), "{raw}");
            for wrong in [changed, regrouped, shortened] {
                assert!(!review_is_safe(raw, wrong, &[], level), "{raw} => {wrong}");
            }
        }
        assert!(review_is_safe(raw, formatted, &[], Cleanup::Full), "{raw}");
        assert!(
            !review_is_safe(raw, formatted, &[], Cleanup::Light),
            "{raw}"
        );
    }
}

#[test]
fn mixed_code_digits_protect_both_positions() {
    for (raw, formatted, changed, missing) in [
        ("código zero 7", "Código 07.", "código um 7", "código 7"),
        ("code 0 seven", "Code 07.", "code 0 eight", "code 0"),
        ("clave cero 5", "Clave 05.", "clave dos 5", "clave 5"),
        ("PIN 4 dois", "PIN 42.", "PIN 4 três", "PIN 4"),
    ] {
        for level in [Cleanup::Light, Cleanup::Full] {
            assert!(review_is_safe(raw, &format!("{raw}."), &[], level), "{raw}");
            for wrong in [changed, missing] {
                assert!(!review_is_safe(raw, wrong, &[], level), "{raw} => {wrong}");
            }
        }
        assert!(review_is_safe(raw, formatted, &[], Cleanup::Full), "{raw}");
        assert!(
            !review_is_safe(raw, formatted, &[], Cleanup::Light),
            "{raw}"
        );
    }
}

#[test]
fn every_two_digit_code_can_only_be_joined_to_its_exact_value() {
    for (label, digits) in [
        (
            "código",
            "zero um dois três quatro cinco seis sete oito nove",
        ),
        ("code", "zero one two three four five six seven eight nine"),
        (
            "clave",
            "cero uno dos tres cuatro cinco seis siete ocho nueve",
        ),
    ] {
        let words: Vec<_> = digits.split_whitespace().collect();
        for (a, first) in words.iter().enumerate() {
            for (b, last) in words.iter().enumerate() {
                let formatted = format!("{label} {a}{b}");
                let wrong_first = format!("{label} {}{b}", (a + 1) % 10);
                let wrong_last = format!("{label} {a}{}", (b + 1) % 10);
                for raw in [
                    format!("{label} {first} {last}"),
                    format!("{label} {a} {last}"),
                    format!("{label} {first} {b}"),
                ] {
                    for level in [Cleanup::Full, Cleanup::Light] {
                        assert_eq!(
                            review_is_safe(&raw, &formatted, &[], level),
                            level == Cleanup::Full,
                            "{raw} => {formatted}"
                        );
                        for changed in [&wrong_first, &wrong_last] {
                            assert!(
                                !review_is_safe(&raw, changed, &[], level),
                                "{raw} => {changed}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn percent_spacing_does_not_change_the_value() {
    for level in [Cleanup::Light, Cleanup::Full] {
        for (raw, reviewed) in [
            ("taxa de 10 %", "Taxa de 10%."),
            ("taxa de 10%", "Taxa de 10 %."),
            ("10 % e 12,5%", "10% e 12,5 %."),
        ] {
            assert!(
                review_is_safe(raw, reviewed, &[], level),
                "{raw} => {reviewed}"
            );
        }
    }
}

#[test]
fn percent_cannot_be_dropped_added_or_moved_to_another_value() {
    for level in [Cleanup::Light, Cleanup::Full] {
        for (raw, changed) in [
            ("taxa de 10 %", "Taxa de 10."),
            ("taxa de 10", "Taxa de 10 %."),
            ("taxa de 10%", "Taxa de 10."),
            ("taxa de 10", "Taxa de 10%."),
            ("10 % e 12", "10 e 12 %."),
            ("10 e 12%", "10% e 12."),
            ("10 % e 10", "10 e 10 %."),
        ] {
            assert!(
                !review_is_safe(raw, changed, &[], level),
                "{raw} => {changed}"
            );
        }
    }
}

/// Transcrições brutas do Preciso. Uma troca na última casa deve ser barrada
/// mesmo se o motor tiver errado ou repetido o código antes da revisão.
#[test]
fn protects_the_digits_actually_recognized_from_synthetic_speech() {
    for readings in [
        include_str!("codigos-sinteticos.jsonl"),
        include_str!("codigos-sinteticos-r6.jsonl"),
    ] {
        check_readings(readings);
    }
}

fn check_readings(readings: &str) {
    let mut seen = std::collections::HashSet::new();
    let mut no_digits = Vec::new();
    for line in readings.lines() {
        let (reference, raw): (String, String) = serde_json::from_str(line).unwrap();
        assert!(reference.len() == 4 && reference.bytes().all(|b| b.is_ascii_digit()));
        let mut changed = raw.clone();
        if let Some(at) = raw.rfind(|c: char| c.is_ascii_digit()) {
            let digit = if raw.as_bytes()[at] == b'0' { "1" } else { "0" };
            changed.replace_range(at..at + 1, digit);
        } else {
            // Sem algarismos para trocar, tente inserir um código que não foi reconhecido.
            no_digits.push(reference.clone());
            changed.push_str(" 1234");
        }
        assert!(seen.insert(reference));
        for level in [Cleanup::Light, Cleanup::Full] {
            assert!(review_is_safe(&raw, &raw, &[], level), "{raw}");
            assert!(
                !review_is_safe(&raw, &changed, &[], level),
                "{raw} => {changed}"
            );
        }
    }
    assert_eq!(seen.len(), 1000);
    assert_eq!(no_digits, ["8988", "9199"]);
}

#[test]
fn brazilian_percentages_keep_the_value_even_with_an_article() {
    let small: Vec<_> = "zero um dois três quatro cinco seis sete oito nove dez onze doze treze quatorze quinze dezesseis dezessete dezoito dezenove".split_whitespace().collect();
    let tens: Vec<_> = "vinte trinta quarenta cinquenta sessenta setenta oitenta noventa"
        .split_whitespace()
        .collect();
    for value in 0..=100 {
        let phrase = match value {
            0..=19 => small[value].to_string(),
            100 => "cem".into(),
            _ if value % 10 == 0 => tens[value / 10 - 2].to_string(),
            _ => format!("{} e {}", tens[value / 10 - 2], small[value % 10]),
        };
        let raw = format!("O contribuinte ganhará um desconto de {phrase} por cento.");
        let correct = format!("O contribuinte ganhará um desconto de {value}%.");
        let wrong = format!(
            "O contribuinte ganhará um desconto de {}%.",
            (value + 1) % 101
        );
        for level in [Cleanup::Full, Cleanup::Light] {
            assert!(review_is_safe(&raw, &raw, &[], level), "{raw}");
            assert_eq!(
                review_is_safe(&raw, &correct, &[], level),
                level == Cleanup::Full,
                "{raw}"
            );
            assert!(!review_is_safe(&raw, &wrong, &[], level), "{raw}");
            assert!(
                !review_is_safe(&raw, &correct.replace('%', ""), &[], level),
                "{raw}"
            );
        }
    }
}

#[test]
fn spoken_percentages_are_not_partial_numbers_or_codes() {
    for (raw, correct) in [
        ("taxa de catorze por cento", "Taxa de 14 %."),
        ("taxa de 22 por cento", "Taxa de 22%."),
        (
            "taxas de dez por cento e vinte por cento",
            "Taxas de 10% e 20%.",
        ),
        (
            "desconto de vinte e duas por cento no item 86",
            "Desconto de 22% no item 86.",
        ),
    ] {
        assert!(review_is_safe(raw, correct, &[], Cleanup::Full), "{raw}");
    }
    for (raw, wrong) in [
        (
            "taxa de vinte e três por cento",
            "Taxa de vinte e quatro por cento.",
        ),
        ("taxa de cento e vinte por cento", "Taxa de 20%."),
        ("taxa de dois vírgula cinco por cento", "Taxa de 5%."),
        (
            "taxa de dez. Por cento e vinte pedidos",
            "Taxa de 10% e vinte pedidos.",
        ),
        ("taxa de vinte e\ntrês por cento", "Taxa de 23%."),
        ("taxa de dez por cento", "Taxa de 10% e 15%."),
        ("dez por cento e vinte por cento", "20% e 10%"),
        ("taxa de menos cinco por cento", "Taxa de 5%."),
        ("menos cinco por cento", "menos nove por cento"),
        (
            "dois vírgula cinco por cento",
            "dois vírgula sete por cento",
        ),
        ("cento e vinte por cento", "cento e dez por cento"),
        ("taxa de 07 por cento", "Taxa de 7%."),
        ("um pedido de dez", "um pedido de 10%"),
        ("um pedido de dez", "um pedido de dez por cento"),
    ] {
        for level in [Cleanup::Full, Cleanup::Light] {
            assert!(review_is_safe(raw, raw, &[], level), "{raw}");
            assert!(!review_is_safe(raw, wrong, &[], level), "{raw}");
        }
    }
}
