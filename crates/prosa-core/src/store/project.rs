//! Uma importação só é dona das palavras que inseriu e que ninguém editou.
use super::*;
use std::collections::HashSet;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ProjectBatch {
    pub id: i64,
    pub count: usize,
    pub examples: Vec<String>,
}

impl Store {
    /// As mesmas chaves NFC em minúsculas que impedem duplicatas ao confirmar.
    pub fn project_known(&self) -> Result<HashSet<String>> {
        let db = self.lock();
        let mut query = db.prepare_cached("SELECT key FROM words")?;
        let rows = query.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Recebe os termos na ordem de prioridade da prévia.
    pub fn project_import(&self, words: &[String]) -> Result<Import> {
        insert(&mut self.lock(), words).map(|(result, _)| result)
    }

    pub fn project_batches(&self) -> Result<Vec<ProjectBatch>> {
        let db = self.lock();
        let mut query = db.prepare_cached(
            "SELECT project_batch, word FROM words WHERE project_batch IS NOT NULL
             ORDER BY project_batch DESC, id DESC",
        )?;
        let mut rows = query.query([])?;
        let mut batches = Vec::<ProjectBatch>::new();
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            if let Some(batch) = batches.last_mut().filter(|b| b.id == id) {
                batch.count += 1;
                if batch.examples.len() < 3 {
                    batch.examples.push(row.get(1)?);
                }
            } else {
                batches.push(ProjectBatch {
                    id,
                    count: 1,
                    examples: vec![row.get(1)?],
                });
            }
        }
        Ok(batches)
    }

    pub fn project_remove(&self, id: i64) -> Result<usize> {
        let mut db = self.lock();
        let deleted = db.execute("DELETE FROM words WHERE project_batch = ?1", [id])?;
        if deleted > 0 {
            db.vocabulary = None;
            forget(&db);
        }
        Ok(deleted)
    }
}

/// O ID da primeira palavra nova identifica a importação. AUTOINCREMENT impede
/// reuso, mesmo que essa palavra seja editada ou apagada antes das outras.
/// Sem palavras novas, não resta nenhum registro da importação.
pub(super) fn insert(db: &mut Database, words: &[String]) -> Result<(Import, Option<i64>)> {
    // A palavra mais recente vem primeiro no vocabulário. Inverter só depois
    // de deduplicar para manter a primeira grafia escolhida.
    let mut seen = HashSet::new();
    let unique = words
        .iter()
        .take(MAX_IMPORT)
        .filter_map(|raw| clean_word(raw))
        .filter(|w| seen.insert(w.to_lowercase()))
        .collect::<Vec<_>>();
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut ids = Vec::new();
    for word in unique.iter().rev() {
        if insert_word(&tx, word, WordSource::Project)? {
            ids.push(tx.last_insert_rowid());
        }
    }
    let batch = ids.first().copied();
    if let Some(id) = batch {
        tx.execute(
            "UPDATE words SET project_batch = ?1 WHERE id IN (SELECT value FROM json_each(?2))",
            params![id, json(&ids)],
        )?;
    }
    tx.commit()?;
    if batch.is_some() {
        db.vocabulary = None;
    }
    let result = Import {
        added: ids.len(),
        skipped: words.len() - ids.len(),
    };
    Ok((result, batch))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::{on_disk, store};

    #[test]
    fn project_import_owns_only_new_words_and_releases_edited_ones() {
        let (dir, s) = store();
        s.word_add("Pessoal", WordSource::Manual).unwrap();
        s.learn_correction("editor", "ouvida", "Aprendida").unwrap();
        s.words_import("Planilha").unwrap();
        let candidates = [
            "pessoal",
            "APRENDIDA",
            "planilha",
            "OutroTermo",
            "Recriar",
            "Renomear",
            "Ação",
            "ac\u{327}a\u{303}o",
            "",
            "  ",
        ]
        .map(String::from);
        assert_eq!(
            s.project_import(&candidates).unwrap(),
            Import {
                added: 4,
                skipped: 6
            }
        );
        assert_eq!(s.project_import(&candidates).unwrap().added, 0);
        assert_eq!(
            s.project_known().unwrap(),
            HashSet::from(
                [
                    "pessoal",
                    "aprendida",
                    "planilha",
                    "ação",
                    "renomear",
                    "recriar",
                    "outrotermo"
                ]
                .map(String::from)
            ),
        );
        let batches = s.project_batches().unwrap();
        assert_eq!(batches.len(), 1);
        let first = &batches[0];
        assert_eq!(first.count, 4);
        assert_eq!(first.examples, ["OutroTermo", "Recriar", "Renomear"]);
        assert_eq!(s.words(WordFilter::Manual, "").unwrap().len(), 2);
        assert_eq!(s.words(WordFilter::Auto, "").unwrap()[0].word, "Aprendida");
        let project = s.words(WordFilter::Project, "").unwrap();
        assert_eq!(project.len(), 4);
        assert_eq!(
            &s.vocabulary("", "").unwrap().words[..4],
            ["OutroTermo", "Recriar", "Renomear", "Ação"]
        );
        assert!(project.iter().all(|w| w.source == WordSource::Project));
        assert_eq!(
            s.words(WordFilter::Project, "acao").unwrap()[0].id,
            first.id
        );

        // A primeira palavra empresta seu ID ao lote, mas pode deixá-lo.
        assert!(s.word_update(first.id, "Planilha").is_err());
        assert_eq!(s.project_batches().unwrap()[0].count, 4);
        s.word_update(first.id, "AÇÃO").unwrap();
        s.word_update(project[2].id, "Renomeada").unwrap();
        s.words_delete(&[project[1].id]).unwrap();
        s.word_add("Recriar", WordSource::Manual).unwrap();
        s.project_import(&["OutroTermo".into(), "Segunda".into()])
            .unwrap();
        let batches = s.project_batches().unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].examples, ["Segunda"]);
        assert_eq!(batches[1].examples, ["OutroTermo"]);

        drop(s);
        let s = Store::open(&dir.path().join("dados/prosa.db")).unwrap();
        assert_eq!(s.project_batches().unwrap(), batches);
        assert_eq!(s.project_remove(first.id).unwrap(), 1);
        assert_eq!(s.project_remove(first.id).unwrap(), 0);
        assert_eq!(s.project_batches().unwrap(), batches[..1]);
        assert_eq!(s.project_remove(batches[0].id).unwrap(), 1);
        assert!(s.project_batches().unwrap().is_empty());
        let left = s.words(WordFilter::All, "").unwrap();
        assert_eq!(
            left.iter().map(|w| w.word.as_str()).collect::<Vec<_>>(),
            [
                "Recriar",
                "Renomeada",
                "AÇÃO",
                "Planilha",
                "Aprendida",
                "Pessoal"
            ]
        );
        assert_eq!(s.words(WordFilter::Manual, "").unwrap().len(), 5);
        assert_eq!(s.words(WordFilter::Auto, "").unwrap().len(), 1);
        let new_id = s
            .word_add("OutroTermo", WordSource::Project)
            .unwrap()
            .unwrap();
        assert!(new_id > batches[0].id);
        assert_eq!(s.project_remove(first.id).unwrap(), 0);
        assert_eq!(s.project_batches().unwrap()[0].id, new_id);
        s.words_delete(&[new_id]).unwrap();
        assert!(s.project_batches().unwrap().is_empty());
    }

    #[test]
    fn failed_batch_does_not_leave_words_or_ownership_and_can_be_retried() {
        let (_dir, s) = store();
        s.word_add("Pessoal", WordSource::Manual).unwrap();
        s.lock()
            .execute_batch(
                "CREATE TRIGGER fail BEFORE UPDATE OF project_batch ON words
             WHEN NEW.word = 'Primeiro' BEGIN SELECT RAISE(ABORT, 'test'); END;",
            )
            .unwrap();
        let new = ["Primeiro".into(), "Segundo".into()];
        assert!(s.project_import(&new).is_err());
        assert_eq!(s.words(WordFilter::All, "").unwrap().len(), 1);
        assert!(s.project_batches().unwrap().is_empty());
        s.lock().execute_batch("DROP TRIGGER fail;").unwrap();
        assert_eq!(s.project_import(&new).unwrap().added, 2);
        let batch = s.project_batches().unwrap().pop().unwrap();
        assert_eq!(batch.examples, ["Primeiro", "Segundo"]);
        s.lock()
            .execute_batch(
                "CREATE TRIGGER fail BEFORE DELETE ON words
             WHEN OLD.word = 'Primeiro' BEGIN SELECT RAISE(ABORT, 'test'); END;",
            )
            .unwrap();
        assert!(s.project_remove(batch.id).is_err());
        assert_eq!(s.project_batches().unwrap(), [batch]);
    }

    #[test]
    fn project_removal_updates_both_connections_and_erases_associations() {
        let (dir, s) = store();
        let reader = Store::open(&dir.path().join("dados/prosa.db")).unwrap();
        for db in [&s, &reader] {
            assert!(db.vocabulary("editor", "").unwrap().words.is_empty());
        }
        s.project_import(&["ProjetoLocal".into()]).unwrap();
        for db in [&s, &reader] {
            assert_eq!(db.vocabulary("editor", "").unwrap().words, ["ProjetoLocal"]);
        }
        for _ in 0..2 {
            s.learn_correction("editor", "projetolocalouvido", "ProjetoLocal")
                .unwrap();
        }
        assert_eq!(
            reader.vocabulary("editor", "").unwrap().corrections.len(),
            1
        );
        let id = s.project_batches().unwrap()[0].id;
        assert!(on_disk(dir.path(), "ProjetoLocal"));
        assert_eq!(s.project_remove(id).unwrap(), 1);
        for db in [&s, &reader] {
            let current = db.vocabulary("editor", "").unwrap();
            assert!(current.words.is_empty() && current.corrections.is_empty());
        }
        assert!(!on_disk(dir.path(), "ProjetoLocal"));
        assert!(!on_disk(dir.path(), "projetolocalouvido"));
    }

    #[test]
    fn migrating_from_v5_preserves_sources_and_rolls_back_partial_schema() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prosa.db");
        let mut db = Connection::open(&path).unwrap();
        migrate(&mut db, &MIGRATIONS[..5]).unwrap();
        insert_word(&db, "Pessoal", WordSource::Manual).unwrap();
        insert_word(&db, "Aprendida", WordSource::Auto).unwrap();
        db.execute_batch(
            "INSERT INTO corrections VALUES ('editor', 'ouvida', 2, 2);
             CREATE INDEX words_project ON words(word);",
        )
        .unwrap();
        assert!(migrate(&mut db, MIGRATIONS).is_err());
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            5
        );
        assert!(db.prepare("SELECT project_batch FROM words").is_err());
        db.execute_batch("DROP INDEX words_project;").unwrap();
        drop(db);
        let s = Store::open(&path).unwrap();
        assert!(s.project_batches().unwrap().is_empty());
        assert_eq!(s.words(WordFilter::Manual, "").unwrap()[0].word, "Pessoal");
        assert_eq!(s.words(WordFilter::Auto, "").unwrap()[0].word, "Aprendida");
        assert_eq!(s.vocabulary("editor", "").unwrap().corrections.len(), 1);
    }
}
