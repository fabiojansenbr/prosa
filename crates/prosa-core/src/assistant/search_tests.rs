use super::*;

fn build(files: &[(&str, &str)]) -> Index {
    let dir = tempfile::tempdir().unwrap();
    for (path, data) in files {
        fs::write(dir.path().join(path), data).unwrap();
    }
    Selection::scan(dir.path()).unwrap().build().unwrap()
}

// O caminho não dá pistas. O mesmo arquivo tem dois assuntos em trechos diferentes.
const FILES: &[(&str, &str)] = &[
    ("a.md", "# Jacarandá\n## Plano\nThe Jacarandá payment deadline is Friday.\n## Riscos\nO custo da entrega do Jacarandá é baixo."),
    ("b.md", "El plazo de pago de Cedro vence el lunes."),
    ("c.txt", "A reunião do Ipê será na sala verde."),
    ("d.md", "La copia de seguridad del Roble se guarda cada noche."),
    ("e.rs", "// A autenticação exige uma chave física.\nfn validar_sessao() {}"),
    ("f.md", "The release budget is frozen until May."),
    ("g.md", "O responsável pela implantação é o time azul."),
    ("h.md", "El atajo de teclado abre el panel."),
    ("i.txt", "A duração da gravação é de vinte minutos."),
    ("j.md", "The transcript is stored locally."),
    ("k.md", "El reembolso se procesa en siete días."),
];

type Case = (&'static str, &'static str, usize, usize);

const LITERAL: &[Case] = &[
    ("Jacaranda payment deadline", "a.md", 2, 3),
    ("Qual o custo da entrega?", "a.md", 4, 5),
    ("¿Cuál es el plazo de pago de Cedro?", "b.md", 1, 1),
    ("reuniao Ipe", "c.txt", 1, 1),
    ("validar_sessao", "e.rs", 1, 2),
    ("What is the release budget?", "f.md", 1, 1),
];

const SYNONYMS: &[Case] = &[
    (
        "Qual a data limite de pagamento do Jacarandá?",
        "a.md",
        2,
        3,
    ),
    ("¿Cuál es el plazo de pago de Jacarandá?", "a.md", 2, 3),
    ("Cedro payment deadline", "b.md", 1, 1),
    ("Onde é o encontro do Ipê?", "c.txt", 1, 1),
    ("Where is the Roble backup?", "d.md", 1, 1),
    ("¿Cómo funciona el inicio de sesión?", "e.rs", 1, 2),
    ("Qual o orçamento do lançamento?", "f.md", 1, 1),
    ("Who is responsible for deployment?", "g.md", 1, 1),
    ("Qual o atalho de teclado?", "h.md", 1, 1),
    ("¿Cuál es la duración de la grabación?", "i.txt", 1, 1),
    ("Onde fica a transcrição?", "j.md", 1, 1),
    ("How does the refund work?", "k.md", 1, 1),
];

const UNANSWERED: &[&str] = &[
    "Qual é o prazo de entrega?",
    "Payment deadline for Ipê?",
    "¿Cuál es el presupuesto de la reunión?",
    "Onde fica o backup do Cedro?",
    "Qual o custo de pagamento do Jacarandá?",
    "Where is the recording transcript?",
    "¿Cuál es el atajo de autenticación?",
    "Qual o telefone do responsável?",
    "What is the warranty?",
    "Como funciona?",
];

// Controle da versão anterior, com os mesmos trechos e o mesmo BM25.
fn lexical(index: &Index, question: &str) -> Vec<Hit> {
    let mut terms = vec![];
    let query = crate::text::fold(question);
    for word in query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| keyword(w))
    {
        let term = format!("\"{word}\"*");
        if !terms.contains(&term) {
            terms.push(term);
        }
        if terms.len() == 14 {
            break;
        }
    }
    if terms.is_empty() {
        return vec![];
    }
    index.lookup(&terms.join(" OR "), false, &[]).unwrap()
}

fn measure(label: &str, search: impl Fn(&str) -> Vec<Hit>) -> [usize; 3] {
    let mut result = [0; 3];
    for (i, cases) in [LITERAL, SYNONYMS].into_iter().enumerate() {
        let mut any = 0;
        for &(question, path, start, end) in cases {
            let hits = search(question);
            let rank = hits
                .iter()
                .position(|h| (h.path.as_str(), h.first, h.last) == (path, start, end));
            result[i] += usize::from(rank == Some(0));
            any += usize::from(rank.is_some());
            if rank != Some(0) {
                eprintln!("{label} | {question} → {rank:?} (índice a partir de zero)");
            }
        }
        eprintln!(
            "{label} | {} ({}) top1={} top5={any}",
            ["literal", "sinônimos"][i],
            cases.len(),
            result[i]
        );
    }
    result[2] = UNANSWERED.iter().filter(|q| search(q).is_empty()).count();
    eprintln!(
        "{label} | sem resposta ({}) vazias={}",
        UNANSWERED.len(),
        result[2]
    );
    result
}

#[test]
fn source_accuracy() {
    let index = build(FILES);
    let before = measure("lexical", |q| lexical(&index, q));
    let after = measure("híbrida", |q| index.search(q).unwrap());
    assert_eq!(after, [LITERAL.len(), SYNONYMS.len(), UNANSWERED.len()]);
    assert!(before[1] < after[1] && before[2] < after[2]);
}

#[test]
fn literal_body_outranks_synonyms_and_paths_without_duplicates() {
    let index = build(&[
        ("a.md", "Reunião reunião reunião reunião."),
        ("b.md", "Encontro de segunda."),
        ("c.md", "Encontro de terça."),
        ("d.md", "Reunión de jueves."),
        ("e.md", "Reunión de viernes."),
        ("f.md", "Reunião da semana."),
        ("meeting.md", "Sem conteúdo útil."),
        (
            "z.md",
            "The meeting was scheduled for next Tuesday at noon.",
        ),
    ]);
    let paths = || {
        index
            .search("meeting")
            .unwrap()
            .into_iter()
            .map(|h| h.path)
            .collect::<Vec<_>>()
    };
    let hits = paths();
    assert_eq!(hits[0], "z.md");
    assert!(!hits.iter().any(|p| p == "meeting.md"));
    assert_eq!(hits, paths());
    assert_eq!(hits.len(), 5);
    assert_eq!(
        hits.iter().collect::<std::collections::HashSet<_>>().len(),
        5
    );
}

#[test]
fn local_answers_require_whole_concepts_and_original_prose() {
    let index = build(FILES);
    for &(question, path, _, _) in SYNONYMS {
        let hits = index.search(&topics(question).join(" ")).unwrap();
        let (answer, id) = local_answer(question, &hits).unwrap_or_else(|| panic!("{question}"));
        assert_eq!(hits[id].path, path);
        assert!(hits[id].body.contains(&answer));
    }

    let index = build(&[
        ("backup.md", "A segurança de cada cópia é verificada."),
        ("b.md", "Uma paisagem muito bonita."),
        ("c.rs", "fn gerarRelatorio() {}\nfn loginUsuario() {}"),
    ]);
    assert!(index.search("respaldo").unwrap().is_empty());
    assert!(index.search("país").unwrap().is_empty());
    for q in ["backup", "login", "gerar"] {
        let hits = index.search(q).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(local_answer(q, &hits), None);
    }
}

#[test]
fn searches_stay_within_the_session_and_filtered_lines() {
    let index = build(&[
        (
            "a.txt",
            "password=backup\n## Texto\nA reunião começa agora.",
        ),
        ("credentials.md", "O backup é diário."),
        ("b.md", "Arquivo\0backup"),
    ]);
    assert!(index.search("respaldo").unwrap().is_empty());
    let other = build(&[("b.md", "Backup diário.")]);
    assert_eq!(other.search("respaldo").unwrap().len(), 1);
    assert!(other.search("meeting").unwrap().is_empty());
    let hits = index.search("meeting").unwrap();
    assert_eq!((hits[0].first, hits[0].last), (2, 3));
    assert_eq!(hits[0].body, "## Texto\nA reunião começa agora.\n");
}

#[test]
fn treats_fts_syntax_as_data_and_never_truncates_away_a_qualifier() {
    let text =
        "alfa bravo charlie delta echo foxtrot golf hotel india juliet kilo lima mike november";
    let index = build(&[("a.md", text)]);
    assert_eq!(index.search(text).unwrap().len(), 1);
    assert!(index.search(&format!("{text} ausente")).unwrap().is_empty());
    assert!(index
        .search("alfa \" OR * NOT (bravo) NEAR")
        .unwrap()
        .is_empty());
    assert!(index.search("??? * : ()").unwrap().is_empty());
    assert_eq!(index.search(&"alfa ".repeat(100)).unwrap().len(), 1);
}

#[test]
fn compound_identifiers_precede_concept_expansion() {
    let index = build(&[
        ("a.md", "O backup é manual."),
        ("z.rs", "fn copia_seguranca() {}"),
    ]);
    for query in [
        "copia_seguranca",
        "Onde fica copia_seguranca()?",
        "copia seguranca",
    ] {
        let hits = index.search(query).unwrap();
        let paths: Vec<_> = hits.iter().map(|h| h.path.as_str()).collect();
        assert_eq!(paths, ["z.rs", "a.md"], "{query}");
    }
    assert!(index.search("copia_seguranca externo").unwrap().is_empty());
}

#[test]
fn exact_identifier_wins_before_the_result_limit() {
    let index = build(&[
        ("a.rs", "fn copia_seguranca_extra() {}"),
        ("b.rs", "fn nova_copia_seguranca() {}"),
        ("c.rs", "fn copia_seguranca_v2() {}"),
        ("d.txt", "copia seguranca"),
        ("e.md", "copia-seguranca"),
        ("f.rs", "fn copia_de_seguranca() {}"),
        ("g.md", "Backup automático."),
        ("h.rs", "fn copia_2_seguranca() {}"),
        ("i.rs", "fn copia_com_seguranca() {}"),
        ("z.rs", "fn copia_seguranca() { salvar_arquivo(); }"),
    ]);
    for (query, path) in [
        ("copia_seguranca", "z.rs"),
        ("copia_de_seguranca", "f.rs"),
        ("copia_seguranca_v2", "c.rs"),
        ("nova_copia_seguranca", "b.rs"),
        ("copia_2_seguranca", "h.rs"),
        ("copia_com_seguranca", "i.rs"),
    ] {
        let hits = index.search(query).unwrap();
        assert_eq!(hits[0].path, path, "{query}");
        assert!(hits.len() <= 5);
    }
}
