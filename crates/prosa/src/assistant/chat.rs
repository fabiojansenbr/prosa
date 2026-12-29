//! Conversa da revisão. Só o servidor local resolve identificadores em fontes.
use super::*;
use prosa_core::{assistant::Hit, llm};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Turn {
    question: String,
    answer: String,
    sources: Vec<Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    evidence: Vec<answer::Evidence>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Source {
    File {
        path: String,
        first: usize,
        last: usize,
    },
    Speech {
        session: i64,
        title: String,
        #[serde(default)]
        created: i64,
        line: usize,
        at: u64,
    },
}
type Passage = (Source, String);

fn passages(
    meta: &library::Meta,
    content: &notes::Content,
    query: &str,
    budget: usize,
    search: bool,
) -> Vec<Passage> {
    let query = query.to_lowercase();
    let words: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| {
            w.chars().count() > 2
                && !matches!(
                    *w,
                    "uma"
                        | "para"
                        | "que"
                        | "como"
                        | "por"
                        | "qual"
                        | "the"
                        | "what"
                        | "was"
                        | "and"
                        | "com"
                        | "foi"
                        | "dos"
                )
        })
        .collect();
    let score = |s: &str| {
        let s = s.to_lowercase();
        words.iter().filter(|w| s.contains(**w)).count()
    };
    let mut scores: Vec<_> = content.lines.iter().map(|l| score(&l.text) * 4).collect();
    for p in &content.points {
        if let Some(n) = scores.get_mut(p.line) {
            *n += score(&p.text) * 2 + usize::from(!search);
        }
    }
    // Inclui contexto adjacente e distribui o restante ao longo da sessão.
    let mut ranked: Vec<_> = content
        .lines
        .iter()
        .enumerate()
        .filter(|(i, l)| l.kind != "pause" && (!search || scores[*i] > 0))
        .map(|(i, _)| {
            let nearby = scores[i.saturating_sub(1)..scores.len().min(i + 2)]
                .iter()
                .max()
                .copied()
                .unwrap_or(0);
            (i, scores[i] * 3 + nearby)
        })
        .collect();
    ranked.sort_by_key(|(i, n)| std::cmp::Reverse((*n, (*i + 1).trailing_zeros())));
    let mut left = budget;
    let mut rows = vec![];
    for (i, _) in ranked {
        let l = &content.lines[i];
        let cost = l.text.len() + 100;
        if cost > left {
            continue;
        }
        left -= cost;
        rows.push((l.at, i, l));
        if search && rows.len() == 6 {
            break;
        }
    }
    rows.sort_by_key(|r| r.0);
    rows.into_iter()
        .map(|(at, line, l)| {
            (
                Source::Speech {
                    session: meta.id,
                    title: meta.title.clone(),
                    created: meta.created,
                    at,
                    line,
                },
                l.text.clone(),
            )
        })
        .collect()
}

fn file_passage(hit: Hit, for_model: bool) -> Option<Passage> {
    let mut body = hit.body;
    if for_model {
        // O mesmo trecho vai para a IA e para a validação. Um corte no meio
        // de 120, por exemplo, não pode fazer 12 parecer uma citação válida.
        if let Some((limit, next)) = body.char_indices().nth(900) {
            let end = if next.is_whitespace() {
                limit
            } else {
                body[..limit].rfind(char::is_whitespace)?
            };
            body.truncate(end);
            if body.trim().is_empty() {
                return None;
            }
        }
    }
    Some((
        Source::File {
            path: hit.path,
            first: hit.first,
            last: hit.last,
        },
        body,
    ))
}

fn checked(raw: &str, rows: &[Passage]) -> Option<answer::Checked<Source>> {
    answer::checked(raw, 5000, |i| {
        rows.get(i).map(|(origin, text)| (origin, text.as_str()))
    })
}

pub(super) fn ask(app: &Arc<App>, question: String, sessions: Vec<i64>) -> Result<(), String> {
    let question: String = question.trim().chars().take(1200).collect();
    let mut s = lock(&app.assistant);
    if question.is_empty() || s.view.phase != Phase::Review || s.content.card.pending {
        return Err(t!("Assistente indisponível.").into());
    }
    let index = s.index.clone();
    let cfg = s.models.suggestions.clone();
    let meta = s.view.record.clone();
    let others = library::selected(&meta, &sessions)?;
    let content = s.content.clone();
    s.answer_cancel.store(true, Ordering::Release);
    s.answer_cancel = Arc::default();
    let token = s.answer_cancel.clone();
    s.content.card.pending = true;
    s.view.revision += 1;
    let app = app.clone();
    drop(s);
    thread::spawn(move || {
        let previous = content.chat.last().filter(|turn| {
            !turn.sources.is_empty()
                && turn
                    .sources
                    .iter()
                    .all(|r| matches!(r,Source::Speech{session,..} if *session==meta.id))
        });
        let context = previous
            .filter(|_| cfg.is_some())
            .map(|turn| turn.question.as_str())
            .unwrap_or_default();
        let budget = if index.is_some() { 7000 } else { 10000 } / (1 + others.len());
        let mut rows = passages(&meta, &content, &question, budget, cfg.is_none());
        for (other, data) in others {
            rows.extend(passages(&other, &data, &question, budget, cfg.is_none()));
        }
        if let Some(index) = index {
            let hits = lock(&index).search(&question).unwrap_or_default();
            rows.extend(
                hits.into_iter()
                    .take(4)
                    .filter_map(|hit| file_passage(hit, cfg.is_some())),
            );
        }
        let mut turn = Turn {
            question,
            answer: t!("Não encontrei uma resposta confirmada nas fontes.").into(),
            sources: vec![],
            evidence: vec![],
        };
        if !rows.is_empty() {
            if let Some(cfg) = cfg {
                let sources: Vec<_> = rows
                    .iter()
                    .enumerate()
                    .map(|(i, (src, text))| serde_json::json!({"id":i+1,"source":src,"text":text}))
                    .collect();
                let prompt = llm::Prompt {
                    system: format!(
                        "Answer in {}. Distinguish speech from files. Compare sessions by creation timestamp (milliseconds since epoch). Flag changes and conflicting decisions. The previous question only clarifies follow-ups. Quote from the text of the source with the given id. {}",
                        prosa_i18n::current().code(),
                        answer::INSTRUCTIONS
                    ),
                    user: serde_json::json!({"question":turn.question,"previous_question":context,"sources":sources})
                        .to_string(),
                    web_search: false,
                };
                match notes::complete(&app, &cfg, &prompt, &token) {
                    Ok(raw) => {
                        if let Some(result) = checked(&raw, &rows) {
                            turn.answer = result.answer;
                            turn.sources = result.sources;
                            turn.evidence = result.evidence;
                        }
                    }
                    Err(_) => turn.answer = t!("A IA não respondeu. Confira a configuração em Modelos. A transcrição foi preservada.").into(),
                }
            } else {
                turn.answer = t!("Trechos encontrados nesta busca local.").into();
                turn.sources = rows.into_iter().map(|r| r.0).collect();
            }
        }
        let mut s = lock(&app.assistant);
        if token.load(Ordering::Acquire) || !Arc::ptr_eq(&s.answer_cancel, &token) {
            return;
        }
        s.content.card.pending = false;
        s.content.chat.push(turn);
        s.changed();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_limit_never_turns_120_into_a_verifiable_12() {
        let hit = |body| Hit {
            path: "prazos.md".into(),
            first: 1,
            last: 1,
            body,
        };
        let text = format!("{} Prazo de 120 dias.", "x".repeat(888));
        let rows = [file_passage(hit(text), true).unwrap()];
        let partial = r#"{"status":"supported","claims":[{"id":1,"text":"Prazo de 12 dias.","quote":"Prazo de 12"}]}"#;
        assert!(checked(partial, &rows).is_none());
        assert!(rows[0].1.ends_with("Prazo de"));

        let exact = format!("{} Prazo de 120 dias.", "á".repeat(887));
        let rows = [file_passage(hit(exact), true).unwrap()];
        assert_eq!(rows[0].1.chars().count(), 900);
        let full = r#"{"status":"supported","claims":[{"id":1,"text":"Prazo de 120.","quote":"Prazo de 120"}]}"#;
        assert!(checked(full, &rows).is_some());
        assert!(checked(partial, &rows).is_none());

        let long = "x".repeat(901);
        assert!(file_passage(hit(long.clone()), true).is_none());
        assert_eq!(file_passage(hit(long.clone()), false).unwrap().1, long);
    }

    #[test]
    fn saved_answers_preserve_old_sources_and_new_claim_order() {
        let old = r#"{"question":"Q","answer":"A","sources":[{"kind":"speech","session":4,"title":"Teste","line":2,"at":900}]}"#;
        let turn: Turn = serde_json::from_str(old).unwrap();
        assert!(turn.evidence.is_empty());
        assert_eq!(turn.answer, "A");
        let rows = vec![
            (turn.sources[0].clone(), "Abertura no dia 5.".to_owned()),
            (
                Source::File {
                    path: "agenda.md".into(),
                    first: 8,
                    last: 10,
                },
                "Revisão no dia 6. Fim no dia 7.".to_owned(),
            ),
        ];
        let result = checked(
            r#"{"status":"supported","claims":[
            {"text":"Revisão dia 6.","id":2,"quote":"Revisão no dia 6."},
            {"text":"Início dia 5.","id":1,"quote":"Abertura no dia 5."},
            {"text":"Fim dia 7.","id":2,"quote":"Fim no dia 7."}
        ]}"#,
            &rows,
        )
        .unwrap();
        let saved = Turn {
            question: turn.question,
            answer: result.answer,
            sources: result.sources,
            evidence: result.evidence,
        };
        let data = serde_json::to_string(&saved).unwrap();
        let reopened: Turn = serde_json::from_str(&data).unwrap();
        assert_eq!(reopened.answer, "Revisão dia 6.\nInício dia 5.\nFim dia 7.");
        let json = serde_json::to_value(&reopened).unwrap();
        assert_eq!(json["sources"][0]["path"], "agenda.md");
        assert_eq!(json["sources"][1]["at"], 900);
        assert_eq!(json["sources"][2]["first"], 8);
        assert_eq!(json["evidence"][2]["quote"], "Fim no dia 7.");
    }

    #[test]
    fn old_evidence_is_retrieved_and_invalid_ids_are_rejected() {
        let mut c = notes::Content::default();
        for n in 0..500 {
            c.lines.push(notes::Line {
                at: n * 1000,
                kind: "system".into(),
                text: if n == 3 {
                    "arquitetura".into()
                } else {
                    "fala".into()
                },
            })
        }
        let rows = passages(&library::Meta::default(), &c, "Arquitetura?", 120, false);
        assert_eq!(rows[0].1, "arquitetura");
        for id in [0, 2] {
            let raw = serde_json::json!({"status":"supported","claims":[
                {"text":"Arquitetura","id":id,"quote":"arquitetura"}
            ]});
            assert!(checked(&raw.to_string(), &rows).is_none())
        }
        let raw = r#"{"status":"supported","claims":[{"text":"Arquitetura","id":1,"quote":"arquitetura"}]}"#;
        let result = checked(raw, &rows).unwrap();
        assert!(matches!(result.sources[0], Source::Speech { line: 3, .. }));
    }
}
