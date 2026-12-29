//! Só guarda a posição da grafia incerta. O texto final pode ter passado por
//! revisão, então as posições do bruto não servem para recortar o resultado.
use super::*;

#[derive(Debug, Serialize)]
pub struct Uncertain {
    pub index: usize,
    /// A interface recorta strings JavaScript em unidades UTF-16.
    pub start: usize,
    pub word: String,
    pub alternatives: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Correction {
    pub entry: Entry,
    pub undo: String,
    pub learned: bool,
}

// Só índices e contadores. Apagar o histórico não deixa texto solto na memória.
pub(super) struct Undo {
    id: i64,
    index: usize,
    start: usize,
    end: usize,
    prior: Vec<usize>,
    changes: u64,
    version: i64,
    // ID da palavra, se foi criada, se houve uma observação por app.
    learned: Option<(i64, bool, bool)>,
}

fn stale() -> Error {
    Error::Storage(t!("A correção não está mais disponível. Confira o histórico.").into())
}

fn valid(s: &str) -> bool {
    (2..=40).contains(&s.chars().count())
        && s.chars().all(|c| c.is_alphabetic() || is_combining_mark(c))
        && s.starts_with(char::is_alphabetic)
}

fn terms(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace().map(prosa_local::review_term)
}

fn unique<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let mut matches = terms(text).filter(|s| *s == word);
    let one = matches.next()?;
    matches.next().is_none().then_some(one)
}

impl Entry {
    pub fn mark_uncertain(&mut self, weak: &[String]) {
        self.uncertain.clear();
        if self.mode != Mode::Dictate || weak.is_empty() {
            return;
        }
        // Um único percurso mesmo quando há várias dúvidas num áudio longo.
        // As observações por app usam minúsculas. Variações da mesma
        // chave em um único ditado são ambíguas e não contam duas vezes.
        let mut seen = std::collections::HashMap::new();
        for term in weak.iter().take(32).filter(|word| valid(word)) {
            seen.insert(term.to_lowercase(), (term, None));
        }
        for (index, word) in terms(&self.raw).enumerate() {
            let key = word.to_lowercase();
            if let Some((heard, previous)) = seen.get_mut(&key) {
                if previous.is_some() || word != *heard {
                    seen.remove(&key);
                } else {
                    *previous = Some(index);
                }
            }
        }
        self.uncertain
            .extend(seen.into_values().filter_map(|(_, i)| i));
        self.uncertain.sort_unstable();
    }

    fn locate(&self, index: usize) -> Option<(usize, &str)> {
        if self.mode != Mode::Dictate
            || self.status != Status::Ok
            || !self.uncertain.contains(&index)
        {
            return None;
        }
        let word = terms(&self.raw).nth(index)?;
        if !valid(word) {
            return None;
        }
        let found = unique(&self.text, word)?;
        Some((found.as_ptr() as usize - self.text.as_ptr() as usize, word))
    }
}

fn alternatives(word: &str, words: &[String]) -> Vec<String> {
    let target: Vec<_> = fold(word).chars().collect();
    let max = (target.len() / 3).min(2);
    let mut near = Vec::new();
    for candidate in words.iter().take(MAX_IMPORT) {
        if candidate == word || !valid(candidate) {
            continue;
        }
        let key: Vec<_> = fold(candidate).chars().collect();
        if key.len().abs_diff(target.len()) > max || key.first() != target.first() {
            continue;
        }
        let distance = crate::text::levenshtein(&target, &key);
        if distance <= max {
            near.push((distance, candidate));
        }
    }
    near.sort_by_key(|(distance, _)| *distance);
    near.into_iter().take(3).map(|(_, s)| s.clone()).collect()
}

fn save_text(tx: &Connection, entry: &Entry) -> Result<()> {
    tx.execute(
        "UPDATE history SET text = ?1, search = ?2, uncertain = ?3 WHERE id = ?4",
        params![
            entry.text,
            entry.search_text(),
            json(&entry.uncertain),
            entry.id
        ],
    )?;
    Ok(())
}

fn version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA data_version", [], |row| row.get(0))?)
}

impl Store {
    pub fn history_uncertain(
        &self,
        id: i64,
        expected: &str,
        learn: bool,
    ) -> Result<Vec<Uncertain>> {
        let e = self
            .get(id)?
            .filter(|e| e.text == expected)
            .ok_or_else(stale)?;
        if e.uncertain.is_empty() {
            return Ok(vec![]);
        }
        let vocabulary = self.vocabulary(if learn { &e.app } else { "" }, "")?;
        let mut marks: Vec<_> = e
            .uncertain
            .iter()
            .take(32)
            .filter_map(|&index| {
                let (at, word) = e.locate(index)?;
                Some(Uncertain {
                    index,
                    start: e.text[..at].encode_utf16().count(),
                    word: word.to_owned(),
                    alternatives: alternatives(word, &vocabulary.words),
                })
            })
            .collect();
        // A revisão pode inverter as palavras. A exibição segue o texto final.
        marks.sort_by_key(|m| m.start);
        Ok(marks)
    }

    pub fn history_correct(
        &self,
        id: i64,
        index: usize,
        expected: &str,
        word: &str,
        learn: bool,
    ) -> Result<Correction> {
        let replacement: String = word.trim().nfc().collect();
        if !valid(&replacement) {
            return Err(Error::Storage(
                t!("Use uma palavra de 2 a 40 letras.").into(),
            ));
        }
        let mut db = self.lock();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut entry = get(&tx, id)?
            .filter(|e| e.text == expected)
            .ok_or_else(stale)?;
        let (start, heard) = entry
            .locate(index)
            .filter(|(_, old)| *old != replacement)
            .ok_or_else(stale)?;
        let learned = if learn {
            let added = insert_word(&tx, &replacement, WordSource::Auto)?;
            let (word_id, saved): (i64, String) = tx.query_row(
                "SELECT id,word FROM words WHERE key=?1",
                [replacement.to_lowercase()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let app = entry.app.trim().to_lowercase();
            // Não ensinar a grafia contrária à escolha quando a mesma chave
            // já pertencia a outra capitalização do dicionário pessoal.
            if replacement != saved {
                None
            } else if !app.is_empty() {
                // Uma escolha explícita conta uma vez, como uma correção observada.
                tx.execute(
                    "INSERT INTO corrections(app, heard, word_id, hits) VALUES (?1,?2,?3,1)
                    ON CONFLICT(app,heard,word_id) DO UPDATE SET hits=hits+1",
                    params![app, heard.to_lowercase(), word_id],
                )?;
                Some((word_id, added, true))
            } else {
                added.then_some((word_id, true, false))
            }
        } else {
            None
        };
        let end = start + heard.len();
        // Só dúvidas ainda visíveis podem passar à próxima edição. Uma
        // substituição nunca pode criar o alvo de outra dúvida do bruto.
        let pending = entry
            .uncertain
            .iter()
            .copied()
            .filter(|&i| i != index && entry.locate(i).is_some())
            .collect();
        let prior = std::mem::replace(&mut entry.uncertain, pending);
        entry.text.replace_range(start..end, &replacement);
        save_text(&tx, &entry)?;
        let changes = tx.total_changes();
        let version = version(&tx)?;
        tx.commit()?;
        db.vocabulary = None;
        db.undo = Some(Undo {
            id,
            index,
            start,
            end: start + replacement.len(),
            prior,
            changes,
            version,
            learned,
        });
        Ok(Correction {
            entry,
            undo: changes.to_string(),
            learned: learned.is_some(),
        })
    }

    pub fn history_uncorrect(&self, id: i64, token: &str) -> Result<Entry> {
        let mut db = self.lock();
        let Database {
            undo, connection, ..
        } = &mut *db;
        let u = undo
            .as_ref()
            .filter(|u| u.id == id && u.changes.to_string() == token)
            .ok_or_else(stale)?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Qualquer escrita posterior (inclusive de outra conexão) invalida o recibo.
        if tx.total_changes() != u.changes || version(&tx)? != u.version {
            return Err(stale());
        }
        let mut entry = get(&tx, id)?.ok_or_else(stale)?;
        let heard = terms(&entry.raw).nth(u.index).ok_or_else(stale)?;
        entry.text.replace_range(u.start..u.end, heard);
        entry.uncertain.clone_from(&u.prior);
        save_text(&tx, &entry)?;
        if let Some((word_id, added, by_app)) = u.learned {
            if added {
                tx.execute("DELETE FROM words WHERE id=?1 AND auto=1", [word_id])?;
            } else if by_app {
                let keys = params![
                    entry.app.trim().to_lowercase(),
                    heard.to_lowercase(),
                    word_id
                ];
                if tx.execute(
                    "DELETE FROM corrections WHERE app=?1 AND heard=?2 AND word_id=?3 AND hits=1",
                    keys,
                )? == 0
                {
                    tx.execute("UPDATE corrections SET hits=hits-1 WHERE app=?1 AND heard=?2 AND word_id=?3 AND hits>1", keys)?;
                }
            }
        }
        tx.commit()?;
        db.vocabulary = None;
        db.undo = None;
        forget(&db);
        Ok(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::store;

    fn sample(s: &Store) -> Entry {
        let mut e = Entry::new(Mode::Dictate, 1234, 1);
        e.app = "Editor".into();
        e.raw = "envie para Sicillia hoje".into();
        e.text = "📨 Envie para Sicillia, hoje.".into();
        e.mark_uncertain(&["Sicillia".into()]);
        e.id = s.insert(&e, Retention::Forever).unwrap().unwrap();
        e
    }

    #[test]
    fn marks_survive_reopening_and_project_onto_the_reviewed_text_only_once() {
        let (dir, s) = store();
        let e = sample(&s);
        s.word_add("Sicília", WordSource::Manual).unwrap();
        drop(s);
        let s = Store::open(&dir.path().join("dados/prosa.db")).unwrap();
        let found = s.history_uncertain(e.id, &e.text, true).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].index, 2);
        assert_eq!(found[0].start, "📨 Envie para ".encode_utf16().count());
        assert_eq!(found[0].alternatives, ["Sicília"]);
        let mut e = s.get(e.id).unwrap().unwrap();
        assert_eq!(e.uncertain, [2]);
        for text in ["Já mudou.", "Sicillia e Sicillia", "Sicillia@teste.org"] {
            e.text = text.into();
            s.update(&e).unwrap();
            assert!(s.history_uncertain(e.id, text, true).unwrap().is_empty());
        }
    }

    #[test]
    fn migration_leaves_older_rows_unmarked_and_stores_only_indices() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let mut conn = Connection::open(&path).unwrap();
        migrate(&mut conn, &MIGRATIONS[..6]).unwrap();
        conn.execute_batch(
            "INSERT INTO history (created_at, day, mode, raw, text, app, title,
            duration_ms, words, language, provider, failed, search)
            VALUES (1,1,'dictate','Antes','Antes','','',10,1,'pt','local',0,'antes')",
        )
        .unwrap();
        drop(conn);
        let s = Store::open(&path).unwrap();
        let old = s.get(1).unwrap().unwrap();
        assert!(old.uncertain.is_empty());
        let e = sample(&s);
        let value: String = s
            .lock()
            .query_row("SELECT uncertain FROM history WHERE id=?1", [e.id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(value, "[2]");
        assert_eq!(serde_json::to_value(&e).unwrap()["uncertain"], true);
    }

    #[test]
    fn a_personal_spelling_cannot_be_replaced_or_taught_in_reverse() {
        let (_dir, s) = store();
        let e = sample(&s);
        s.word_add("SICÍLIA", WordSource::Manual).unwrap();
        let change = s
            .history_correct(e.id, 2, &e.text, "Sicília", true)
            .unwrap();
        assert!(!change.learned);
        assert_eq!(s.vocabulary("editor", "").unwrap().words, ["SICÍLIA"]);
        s.history_uncorrect(e.id, &change.undo).unwrap();
    }

    #[test]
    fn reversed_terms_follow_the_order_of_the_final_text() {
        let (_dir, s) = store();
        let mut e = sample(&s);
        e.text = "Hoje hoje, depois Sicillia".into();
        e.mark_uncertain(&["Sicillia".into(), "hoje".into()]);
        s.update(&e).unwrap();
        let found = s.history_uncertain(e.id, &e.text, false).unwrap();
        assert_eq!(found.iter().map(|w| w.index).collect::<Vec<_>>(), [3, 2]);
        assert!(found[0].start < found[1].start);
    }

    #[test]
    fn two_case_variants_cannot_teach_the_same_pair_twice_in_one_dictation() {
        let (_dir, s) = store();
        let mut e = sample(&s);
        e.raw = "Hiprland e hiprland".into();
        e.text = e.raw.clone();
        e.mark_uncertain(&["Hiprland".into(), "hiprland".into()]);
        s.update(&e).unwrap();
        assert!(s.history_uncertain(e.id, &e.text, true).unwrap().is_empty());
        for index in [0, 2] {
            assert!(s
                .history_correct(e.id, index, &e.text, "Hyprland", true)
                .is_err());
        }
        assert!(s.vocabulary("editor", "").unwrap().words.is_empty());
    }

    #[test]
    fn a_dotfile_is_never_a_word_in_either_version() {
        let (_dir, s) = store();
        let mut e = sample(&s);
        for raw in ["Abra .env", "Abra env"] {
            e.raw = raw.into();
            e.text = "Abra .env".into();
            e.mark_uncertain(&["env".into()]);
            if raw == e.text {
                assert!(e.uncertain.is_empty());
            }
            s.update(&e).unwrap();
            assert!(s.history_correct(e.id, 1, &e.text, "envio", true).is_err());
        }
        assert!(s.vocabulary("editor", "").unwrap().words.is_empty());
    }

    #[test]
    fn a_replacement_cannot_revive_a_mark_hidden_by_review() {
        let (_dir, s) = store();
        let mut e = sample(&s);
        e.raw = "Alfa Beta".into();
        e.text = "Alfa Gama".into();
        e.mark_uncertain(&["Alfa".into(), "Beta".into()]);
        s.update(&e).unwrap();
        let change = s.history_correct(e.id, 0, &e.text, "Beta", false).unwrap();
        assert_eq!(change.entry.text, "Beta Gama");
        assert!(s
            .history_uncertain(e.id, &change.entry.text, false)
            .unwrap()
            .is_empty());
        assert!(s
            .history_correct(e.id, 1, &change.entry.text, "Outra", true)
            .is_err());
        let restored = s.history_uncorrect(e.id, &change.undo).unwrap();
        assert_eq!(restored.text, e.text);
        assert_eq!(
            s.history_uncertain(e.id, &restored.text, false).unwrap()[0].index,
            0
        );
    }

    #[test]
    fn old_entries_no_retention_repeats_codes_and_other_modes_are_not_marked() {
        let (dir, s) = store();
        let mut e = sample(&s);
        e.uncertain.clear();
        s.update(&e).unwrap();
        assert!(s.history_uncertain(e.id, &e.text, true).unwrap().is_empty());
        for raw in [
            "projeto projeto",
            "AB-123",
            "https://teste.com",
            "@cliente",
            "X",
            "1234",
        ] {
            e.raw = raw.into();
            e.mark_uncertain(&[raw.split_whitespace().next().unwrap().to_owned()]);
            assert!(e.uncertain.is_empty());
        }
        for mode in [Mode::Ask, Mode::Translate] {
            e.raw = "projeto".into();
            e.mode = mode;
            e.mark_uncertain(&["projeto".into()]);
            assert!(e.uncertain.is_empty());
        }
        e.raw = "privado".into();
        assert!(s.insert(&e, Retention::Never).unwrap().is_none());
        assert!(!crate::store::tests::on_disk(dir.path(), "privado"));
    }

    #[test]
    fn correcting_and_undoing_preserve_raw_and_revert_only_the_added_observation() {
        let (_dir, s) = store();
        let e = sample(&s);
        s.word_add("Sicília", WordSource::Manual).unwrap();
        s.learn_correction("editor", "Sicillia", "Sicília").unwrap();
        let change = s
            .history_correct(e.id, 2, &e.text, "Sicília", true)
            .unwrap();
        assert!(change.learned);
        assert_eq!(change.entry.text, "📨 Envie para Sicília, hoje.");
        assert_eq!(change.entry.raw, e.raw);
        assert_eq!(change.entry.words, 4);
        assert_eq!(
            s.list(HistoryFilter::All, "Sicília", 50, 0).unwrap().len(),
            1
        );
        assert_eq!(s.vocabulary("editor", "").unwrap().corrections.len(), 1);
        assert!(s.vocabulary("other", "").unwrap().corrections.is_empty());
        assert!(s.history_uncorrect(e.id, "invalid").is_err());
        assert_eq!(
            s.history_uncorrect(e.id, &change.undo).unwrap().text,
            e.text
        );
        assert!(s.history_uncorrect(e.id, &change.undo).is_err());
        assert!(s.vocabulary("editor", "").unwrap().corrections.is_empty());
        assert_eq!(s.words(WordFilter::Manual, "").unwrap().len(), 1);
        assert_eq!(
            s.list(HistoryFilter::All, "Sicília", 50, 0).unwrap().len(),
            0
        );
    }

    #[test]
    fn correction_is_atomic_handles_learning_off_and_rejects_stale_or_invalid_requests() {
        let (_dir, s) = store();
        let e = sample(&s);
        for (index, expected, word) in [
            (1, &*e.text, "Outra"),
            (2, "antigo", "Palavra"),
            (2, &e.text, "a@b"),
            (2, &e.text, "Duas palavras"),
        ] {
            assert!(s
                .history_correct(e.id, index, expected, word, true)
                .is_err());
        }
        let update = s
            .history_correct(e.id, 2, &e.text, "Sicília", false)
            .unwrap();
        assert!(!update.learned);
        s.history_uncorrect(e.id, &update.undo).unwrap();
        assert!(s.words(WordFilter::All, "").unwrap().is_empty());
        let update = s
            .history_correct(e.id, 2, &e.text, "Sicília", true)
            .unwrap();
        assert_eq!(s.words(WordFilter::Auto, "").unwrap().len(), 1);
        s.history_uncorrect(e.id, &update.undo).unwrap();
        assert!(s.words(WordFilter::All, "").unwrap().is_empty());
        s.lock().execute_batch("CREATE TRIGGER fail BEFORE UPDATE ON history BEGIN SELECT RAISE(ABORT,'test'); END").unwrap();
        assert!(s
            .history_correct(e.id, 2, &e.text, "Sicília", true)
            .is_err());
        assert!(s.words(WordFilter::All, "").unwrap().is_empty());
        assert_eq!(s.get(e.id).unwrap().unwrap().text, e.text);
    }

    #[test]
    fn undo_never_overwrites_later_edits_even_from_another_connection() {
        let (dir, s) = store();
        let e = sample(&s);
        let change = s
            .history_correct(e.id, 2, &e.text, "Sicília", true)
            .unwrap();
        let other = Store::open(&dir.path().join("dados/prosa.db")).unwrap();
        let word = other.words(WordFilter::Auto, "").unwrap()[0].id;
        other.word_update(word, "MinhasPalavras").unwrap();
        assert!(s.history_uncorrect(e.id, &change.undo).is_err());
        assert_eq!(
            s.vocabulary("editor", "").unwrap().words,
            ["MinhasPalavras"]
        );
        s.delete(&[e.id]).unwrap();
        assert!(s.history_uncorrect(e.id, &change.undo).is_err());
        assert!(s.get(e.id).unwrap().is_none());
    }
}
