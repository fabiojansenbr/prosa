//! O que fazer com o texto que o Whisper devolve: juntar trechos e reconhecer o que não foi dito.

use std::ops::Range;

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

/// Junta duas leituras do mesmo áudio. Vale a nova, que viu a frase inteira, menos onde ela pulou
/// fala: um trecho todo, três palavras seguidas ou um número de `known`, que é a leitura antiga de cada
/// trecho. O fim de um trecho cortado no meio da fala, os que levam `true`, não conta: ali o Whisper
/// inventa.
pub fn merge(known: &[(&str, bool)], new: &str) -> String {
    let mut old = vec![];
    for (part, (text, _)) in known.iter().enumerate() {
        old.extend(
            text.split_whitespace()
                .map(|w| (part, w, words(w).concat())),
        );
    }
    let new: Vec<(&str, String)> = new
        .split_whitespace()
        .map(|w| (w, words(w).concat()))
        .collect();
    // Quantas palavras em comum, na mesma ordem, sobram de cada ponto em diante.
    let mut common = vec![vec![0u16; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i][j] = if old[i].2 == new[j].1 {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let mut out: Vec<&str> = vec![];
    let (mut i, mut j) = (0, 0);
    loop {
        // Daqui até a próxima palavra em comum, as leituras discordam.
        let (from, heard) = (i, j);
        while i < old.len() && j < new.len() && old[i].2 != new[j].1 {
            if common[i + 1][j] >= common[i][j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
        if i == old.len() || j == new.len() {
            (i, j) = (old.len(), new.len());
        }
        let part = |i: usize| old.get(i).map(|w| w.0);
        let same = from.checked_sub(1).and_then(part);
        let invented = same.is_some_and(|p| {
            let ends = part(i) != Some(p);
            known[p].1 && ends && part(i - 1) == Some(p)
        });
        if !invented && skipped(&old, from..i, &new[heard..j]) {
            out.extend(old[from..i].iter().map(|w| w.1));
        } else {
            out.extend(new[heard..j].iter().map(|w| w.0));
        }
        if i == old.len() {
            return out.join(" ");
        }
        out.push(new[j].0);
        (i, j) = (i + 1, j + 1);
    }
}

/// A leitura nova, com `heard` no lugar das palavras `gap` da antiga, deixou fala de fora?
fn skipped(old: &[(usize, &str, String)], gap: Range<usize>, heard: &[(&str, String)]) -> bool {
    if gap.is_empty() || heard.iter().any(|w| w.1.contains(char::is_numeric)) {
        // "Vinte e cinco mil" vira "25.000".
        return false;
    }
    let same = |other: Option<&[(usize, &str, String)]>| {
        other.is_some_and(|o| o.iter().zip(&old[gap.clone()]).all(|(a, b)| a.2 == b.2))
    };
    // O que se repetia ao lado era defeito da leitura antiga.
    let before = gap.start.checked_sub(gap.len());
    if same(before.map(|b| &old[b..gap.start])) || same(old.get(gap.end..gap.end + gap.len())) {
        return false;
    }
    let part = |i: usize| old.get(i).map(|w| w.0);
    let whole_part = gap.clone().any(|i| {
        let starts = i == 0 || part(i - 1) != part(i);
        let end = (i..old.len()).find(|&k| part(k) != part(i));
        starts && end.unwrap_or(old.len()) <= gap.end
    });
    // Um número que some sem nada no lugar faz falta, mesmo sozinho.
    let number = old[gap.clone()]
        .iter()
        .any(|w| w.2.contains(char::is_numeric));
    gap.len() >= heard.len() + 3 || heard.is_empty() && (whole_part || number)
}

/// Tira do fim o bloco de duas palavras ou mais que se repete logo depois de si mesmo.
pub fn undouble(text: &mut String) {
    let ends: Vec<usize> = text
        .split_whitespace()
        .map(|w| w.as_ptr() as usize - text.as_ptr() as usize + w.len())
        .collect();
    let said: Vec<String> = text.split_whitespace().map(|w| words(w).concat()).collect();
    let (size, times) = (2..=said.len() / 2)
        .map(|size| {
            let last = &said[said.len() - size..];
            let copies = said.rchunks_exact(size).take_while(|c| *c == last);
            (size, copies.count())
        })
        .max_by_key(|(size, times)| (size * (times - 1), *times))
        .unwrap_or_default();
    if times < 2 {
        return;
    }
    // A última cópia é a que traz a pontuação do fim da frase.
    let (first, last) = (said.len() - size * times, said.len() - size);
    let from = |word: usize| if word == 0 { 0 } else { ends[word - 1] };
    let tail = text.split_off(from(last));
    text.truncate(from(first));
    text.push_str(&tail);
    *text = text.trim().to_owned();
}

/// Emenda um corte feito no meio da fala. Sem ouvir o resto da frase, o Whisper põe um ponto ou inventa
/// um fim para ela. `longer` leu o mesmo começo e passou do corte: se ali ele concorda com `after`, o
/// que `before` tem de diferente no fim não foi dito. Devolve os dois lados corrigidos.
pub fn mend(before: &str, longer: &str, after: &str) -> Option<(String, String)> {
    let split = |t: &str| -> Vec<(String, String)> {
        let all = t
            .split_whitespace()
            .map(|w| (w.to_owned(), words(w).concat()));
        all.collect()
    };
    let (before, longer, after) = (split(before), split(longer), split(after));
    let same = |a: &[(String, String)], b: &[(String, String)]| {
        a.iter().zip(b).take_while(|(a, b)| a.1 == b.1).count()
    };
    let from = (0..before.len()).rfind(|&i| same(&before[i..], &longer) >= 3)?;
    let kept = same(&before[from..], &longer);
    let shared = same(&longer[kept..], &after);
    let whole = from + kept == before.len();
    if shared < if whole { 1 } else { 2 } {
        return None;
    }
    let text =
        |w: &[(String, String)]| w.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ");
    let mut left = text(&before[..from + kept - 1]);
    join(&mut left, &longer[kept - 1].0);
    let mut right = text(&longer[kept..kept + shared]);
    join(&mut right, &text(&after[shared..]));
    Some((left, right))
}

/// O texto é um pedaço do que foi dado como contexto, com três palavras ou mais?
pub fn is_echo(text: &str, given: &str) -> bool {
    let (text, given) = (words(text), words(given));
    text.len() >= 3 && given.windows(text.len()).any(|w| w == text)
}

/// O texto só tem palavras da lista, em qualquer ordem e quantidade?
pub fn is_only(text: &str, list: &str) -> bool {
    let (text, list) = (words(text), words(list));
    !text.is_empty() && text.iter().all(|w| list.contains(w))
}

/// As duas leituras têm quase as mesmas letras? "Cauê" e "Kauê" têm.
pub fn sounds_like(a: &str, b: &str) -> bool {
    let letters = |t: &str| words(t).concat().chars().collect::<Vec<_>>();
    let (a, b) = (letters(a), letters(b));
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let swap = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = swap.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()] * 2 <= a.len().max(b.len())
}

/// Quantas palavras diferentes há no texto.
pub fn variety(text: &str) -> usize {
    let mut all = words(text);
    all.sort();
    all.dedup();
    all.len()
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
    const STOCK: [&str; 29] = [
        "a cidade no brasil",
        "adiós",
        "ah",
        "amen",
        "amén",
        "amém",
        "aplausos",
        "boa noite",
        "buenas noches",
        "bye",
        "e aí",
        "gracias",
        "gracias por ver el video",
        "gracias por ver el vídeo",
        "good night",
        "mãe",
        "música",
        "o que é isso",
        "obrigada",
        "obrigado",
        "risos",
        "tchau",
        "thank you",
        "thank you for watching",
        "thanks",
        "thanks for watching",
        "vielen dank",
        "yeah",
        "you",
    ];
    // Abertura de telejornal que o Whisper aprendeu de legendas coreanas.
    let said = once(text);
    STOCK.contains(&said.as_str()) || said.starts_with("mbc 뉴스")
}

/// Despedidas e agradecimentos, que terminam muito ditado.
pub fn is_farewell(text: &str) -> bool {
    // "Thank you" fica de fora: é o que o Whisper mais ouve no ruído do fim em inglês.
    const FAREWELLS: [&str; 11] = [
        "adiós",
        "amén",
        "amém",
        "boa noite",
        "buenas noches",
        "bye",
        "good night",
        "gracias",
        "obrigada",
        "obrigado",
        "tchau",
    ];
    FAREWELLS.contains(&once(text).as_str())
}

/// "Tchau, tchau, tchau!" vale como uma vez só.
fn once(text: &str) -> String {
    let mut words = words(text);
    words.dedup();
    words.join(" ")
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
    fn a_cut_in_the_middle_of_a_sentence_leaves_no_mark() {
        let mended = |a, b, c| mend(a, b, c).map(|(a, b)| format!("{a} | {b}"));
        assert_eq!(
            mended(
                "É difícil porque eu compro o fluxo.",
                "É difícil porque o comportamento do",
                "O comportamento do motorista muda.",
            )
            .unwrap(),
            "É difícil porque | o comportamento do motorista muda."
        );
        assert_eq!(
            mended(
                "O meio mais eficiente.",
                "O meio mais eficiente para",
                "Para mover bens."
            )
            .unwrap(),
            "O meio mais eficiente | para mover bens."
        );
        // Sem acordo depois do corte, nada muda.
        assert_eq!(
            mended(
                "Eu fui ao mercado.",
                "Eu fui ao cinema ontem",
                "Depois voltei."
            ),
            None
        );
        assert_eq!(
            mended("Eu fui ao mercado.", "Eu fui ao mercado.", "Depois voltei."),
            None
        );
        assert_eq!(mended("", "", ""), None);
    }

    #[test]
    fn words_invented_at_a_cut_do_not_stay() {
        let known = [
            ("É difícil porque eu compro pão.", true),
            ("O comportamento muda.", false),
        ];
        let new = "É difícil porque o comportamento muda.";
        assert_eq!(merge(&known, new), new);
        // Um trecho inteiro nunca é invenção do corte.
        let all = "É difícil porque eu compro pão. O comportamento muda.";
        assert_eq!(merge(&known, "O comportamento muda."), all);
    }

    #[test]
    fn a_new_reading_corrects_words_but_does_not_skip_speech() {
        let merge = |known: &[&str], new: &str| {
            let known: Vec<_> = known.iter().map(|k| (*k, false)).collect();
            merge(&known, new)
        };
        // Conserta e pontua.
        let known = ["Eu fui ao.", "Mercado ontem."];
        let new = "Eu fui ao mercado ontem.";
        assert_eq!(merge(&known, new), new);
        // Pulou o meio, o fim e o começo.
        let known = [
            "Rode o comando.",
            "Git push origin main.",
            "Depois avise o time.",
        ];
        let all = known.join(" ");
        assert_eq!(merge(&known, "Rode o comando. Depois avise o time."), all);
        assert_eq!(merge(&known, "Rode o comando. Git push origin main."), all);
        assert_eq!(merge(&known, "Depois avise o time."), all);
        assert_eq!(merge(&known, ""), all);
        // Um trecho curto inteiro também conta; uma palavra a menos dentro da frase, não.
        assert_eq!(
            merge(&["Segue o anexo.", "Obrigado."], "Segue o anexo."),
            "Segue o anexo. Obrigado."
        );
        assert_eq!(
            merge(
                &["Segue o o anexo.", "Obrigado."],
                "Segue o anexo. Obrigado."
            ),
            "Segue o anexo. Obrigado."
        );
        // Número por extenso vira algarismo, e o que saiu repetido some.
        assert_eq!(
            merge(&["São vinte e cinco mil reais."], "São 25.000 reais."),
            "São 25.000 reais."
        );
        assert_eq!(
            merge(
                &["Pedi visto", "várias vezes,", "várias vezes."],
                "Pedi visto várias vezes."
            ),
            "Pedi visto várias vezes."
        );
        assert_eq!(
            merge(
                &["Como já se disse.", "Sobre isso. Oravec 2002."],
                "Como já se disse. Sobre isso."
            ),
            "Como já se disse. Sobre isso. Oravec 2002."
        );
        assert_eq!(merge(&[], "Oi."), "Oi.");
    }

    #[test]
    fn a_block_said_once_comes_out_once() {
        for (text, once) in [
            (
                "com seus vizinhos, com seus vizinhos,",
                "com seus vizinhos,",
            ),
            ("Falei várias vezes, várias vezes.", "Falei várias vezes."),
            ("a b a b a b.", "a b."),
            ("muito, muito", "muito, muito"),
            ("Nada se repete.", "Nada se repete."),
            ("", ""),
        ] {
            let mut text = text.to_owned();
            undouble(&mut text);
            assert_eq!(text, once);
        }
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
    fn dictionary_words_alone_need_a_second_opinion() {
        let list = "Hyprland, Kauê Nakamura, Fábio, Prosa";
        for text in [
            "Fábio.",
            "Fábio, Prosa.",
            "Prosa, Fábio, Fábio!",
            "Nakamura",
        ] {
            assert!(is_only(text, list), "{text}");
        }
        for text in ["", "...", "O Fábio saiu.", "Prosas"] {
            assert!(!is_only(text, list), "{text}");
        }
        for (a, b) in [
            ("Hyprland.", "Hyper Land"),
            ("Kauê.", "Cauê!"),
            ("Kauê Nakamura", "Cauã Nacamura"),
        ] {
            assert!(sounds_like(a, b), "{a} {b}");
        }
        for (a, b) in [
            ("Fábio.", ""),
            ("Fábio.", "O que é isso?"),
            ("Tauri", "Obrigado"),
        ] {
            assert!(!sounds_like(a, b), "{a} {b}");
        }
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
