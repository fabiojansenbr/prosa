//! As listas acompanham a aplicação. Só a escolha de área e idioma fica no
//! banco, sem adquirir a propriedade de nenhuma palavra pessoal ou de projeto.
use super::*;
use std::{collections::HashSet, sync::LazyLock};

#[derive(Debug, Clone, Serialize)]
pub struct WordPack {
    pub topic: &'static str,
    pub lang: &'static str,
    pub words: Vec<&'static str>,
    pub enabled: bool,
}

static CATALOG: LazyLock<Vec<WordPack>> = LazyLock::new(|| {
    include_str!("packs.tsv")
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            WordPack {
                topic: fields.next().unwrap_or_default(),
                lang: fields.next().unwrap_or_default(),
                words: fields.collect(),
                enabled: false,
            }
        })
        .collect()
});

fn enabled(db: &Connection) -> Result<HashSet<(String, String)>> {
    let mut stmt = db.prepare_cached("SELECT topic, lang FROM word_packs")?;
    let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

impl Store {
    pub fn word_packs(&self) -> Result<Vec<WordPack>> {
        let active = enabled(&self.lock())?;
        let mut packs = CATALOG.clone();
        for pack in &mut packs {
            pack.enabled = active.contains(&(pack.topic.into(), pack.lang.into()));
        }
        Ok(packs)
    }

    /// Alterar uma lista é uma única instrução atômica. Repetir é inócuo.
    pub fn word_pack_set(&self, topic: &str, lang: &str, enable: bool) -> Result<()> {
        if !CATALOG.iter().any(|p| p.topic == topic && p.lang == lang) {
            return Err(Error::Storage(
                t!("Pacote de vocabulário desconhecido.").into(),
            ));
        }
        let mut db = self.lock();
        let sql = if enable {
            "INSERT INTO word_packs (topic, lang) VALUES (?1, ?2) ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM word_packs WHERE topic = ?1 AND lang = ?2"
        };
        if db.execute(sql, [topic, lang])? != 0 {
            db.vocabulary = None;
            if !enable {
                forget(&db);
            }
        }
        Ok(())
    }
}

// Intercalar áreas para que uma única lista não ocupe todo o orçamento
// de dicas do modelo. A grafia das palavras do usuário sempre prevalece.
pub(super) fn append(
    db: &Connection,
    words: &mut Vec<(String, String)>,
    corrections: &[(String, String)],
) -> Result<()> {
    let active = enabled(db)?;
    if active.is_empty() {
        return Ok(());
    }
    let packs: Vec<_> = CATALOG
        .iter()
        .filter(|p| active.contains(&(p.topic.into(), p.lang.into())))
        .collect();
    let mut keys: HashSet<_> = words.iter().map(|(word, _)| word.to_lowercase()).collect();
    // Um termo opcional não pode proteger a forma ouvida e impedir uma
    // correção já confirmada neste app. Palavras salvas permanecem intactas.
    let heard: HashSet<_> = corrections.iter().map(|(from, _)| from.as_str()).collect();
    let parts: HashSet<_> = heard.iter().flat_map(|from| phrases(from)).collect();
    let size = packs
        .iter()
        .map(|p| p.words.len())
        .max()
        .unwrap_or_default();
    for i in 0..size {
        for &word in packs.iter().filter_map(|p| p.words.get(i)) {
            let key = word.to_lowercase();
            if !parts.contains(key.as_str())
                && !phrases(&key).any(|part| heard.contains(part))
                && keys.insert(key)
            {
                words.push((word.into(), fold(word)));
            }
        }
    }
    Ok(())
}

// Ambos os lados já têm espaços normalizados. Verificar expressões inteiras
// e seus trechos sem comparar cada termo do pacote com todas as correções.
fn phrases(text: &str) -> impl Iterator<Item = &str> {
    std::iter::once(text)
        .chain(text.match_indices(' ').map(|(i, _)| &text[i + 1..]))
        .flat_map(|tail| {
            tail.match_indices(' ')
                .map(|(i, _)| &tail[..i])
                .chain(std::iter::once(tail))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::store;

    #[test]
    fn catalog_is_explicit_unique_normalized_and_off_by_default() {
        let (_dir, s) = store();
        let packs = s.word_packs().unwrap();
        assert_eq!(packs.len(), 12);
        assert!(packs.iter().all(|p| !p.enabled));
        for topic in ["technology", "medicine", "law", "engineering"] {
            for lang in ["pt", "en", "es"] {
                let pack = packs
                    .iter()
                    .find(|p| p.topic == topic && p.lang == lang)
                    .unwrap();
                assert_eq!(pack.words.len(), 24);
                let mut seen = HashSet::new();
                for word in &pack.words {
                    assert_eq!(clean_word(word).as_deref(), Some(*word));
                    assert!(seen.insert(word.to_lowercase()));
                }
                s.word_pack_set(topic, lang, true).unwrap();
                assert_eq!(s.vocabulary("", "").unwrap().words, pack.words);
                s.word_pack_set(topic, lang, false).unwrap();
            }
        }
        assert!(s.word_pack_set("inventado", "pt", true).is_err());
        assert!(s.word_pack_set("law", "fr", true).is_err());
        assert!(s.vocabulary("", "").unwrap().words.is_empty());
    }

    #[test]
    fn active_packs_interleave_terms_and_refresh_other_connections() {
        let (dir, s) = store();
        let path = dir.path().join("dados/prosa.db");
        let reader = Store::open(&path).unwrap();
        assert!(reader.vocabulary("", "").unwrap().words.is_empty());
        for _ in 0..2 {
            s.word_pack_set("technology", "pt", true).unwrap();
            s.word_pack_set("technology", "en", true).unwrap();
            s.word_pack_set("medicine", "es", true).unwrap();
        }
        drop(s);
        let s = Store::open(&path).unwrap();
        assert_eq!(
            s.word_packs().unwrap().iter().filter(|p| p.enabled).count(),
            3
        );
        for connection in [&reader, &s] {
            let words = connection.vocabulary("", "").unwrap().words;
            assert_eq!(&words[..3], ["Kubernetes", "anamnesis", "PostgreSQL"]);
            assert_eq!(words.iter().filter(|w| *w == "Kubernetes").count(), 1);
            assert!(words.contains(&"autenticação".into()));
            assert!(words.contains(&"authentication".into()));
        }
        for _ in 0..2 {
            s.word_pack_set("technology", "pt", false).unwrap();
        }
        let words = reader.vocabulary("", "").unwrap().words;
        assert!(!words.contains(&"autenticação".into()));
        assert!(words.contains(&"authentication".into()));
        assert!(words.contains(&"Kubernetes".into()));
    }

    #[test]
    fn personal_spellings_projects_and_corrections_outlive_removal() {
        let (_dir, s) = store();
        s.word_add("POSTGRESQL", WordSource::Manual).unwrap();
        s.project_import(&["Python".into()]).unwrap();
        s.word_pack_set("technology", "pt", true).unwrap();
        // Mesmo com o pacote ativo, a pessoa pode registrar a própria grafia.
        s.word_add("GITHUB", WordSource::Manual).unwrap().unwrap();
        for _ in 0..2 {
            s.learn_correction("editor", "kubernets", "Kubernetes")
                .unwrap();
        }
        let saved = s.words(WordFilter::All, "").unwrap();
        assert_eq!(saved.len(), 4);
        let active = s.vocabulary("editor", "").unwrap();
        assert_eq!(
            &active.words[..4],
            ["Kubernetes", "GITHUB", "Python", "POSTGRESQL"]
        );
        assert_eq!(active.words.len(), 24);
        assert_eq!(active.corrections.len(), 1);
        s.word_pack_set("technology", "pt", false).unwrap();
        let after = s.vocabulary("editor", "").unwrap();
        assert_eq!(after.words, active.words[..4]);
        assert_eq!(after.corrections, active.corrections);
        assert_eq!(s.words(WordFilter::All, "").unwrap(), saved);
        assert_eq!(s.project_batches().unwrap().len(), 1);
    }

    #[test]
    fn pack_cannot_veto_a_confirmed_app_correction_before_review() {
        use crate::{
            config::{Cleanup, Config},
            platform::Target,
            text,
        };

        let (_dir, s) = store();
        for _ in 0..2 {
            s.learn_correction("editor", "Rust", "Rusty").unwrap();
        }
        s.word_pack_set("technology", "pt", true).unwrap();
        let app = s.vocabulary("editor", "").unwrap();
        let cfg = Config {
            cleanup: Cleanup::Light,
            short_words: 0,
            ..Config::default()
        };
        let target = Target {
            app: "editor".into(),
            ..Target::default()
        };
        let ctx = text::Context {
            cfg: &cfg,
            target: &target,
            words: &app.words,
            style: "",
        };
        let raw = "Envie para Rust hoje";
        assert!(!text::ready_as_spoken(raw, &ctx));
        let working = text::apply_corrections(raw, &app.corrections, &app.words);
        assert_eq!(working, "Envie para Rusty hoje");
        assert!(text::dictate_prompt(&working, &ctx)
            .unwrap()
            .user
            .contains("Envie para Rusty hoje"));

        // Uma observação isolada não suspende a proteção em outro app.
        s.learn_correction("chat", "Rust", "Rusty").unwrap();
        let other = s.vocabulary("chat", "").unwrap();
        assert!(other.words.contains(&"Rust".into()));
        assert!(other.corrections.is_empty());
        // Uma palavra pessoal, inclusive composta, continua protegida.
        s.word_add("Rust hoje", WordSource::Manual).unwrap();
        let personal = s.vocabulary("editor", "").unwrap();
        assert_eq!(
            text::apply_corrections(raw, &personal.corrections, &personal.words),
            raw
        );
        s.word_add("Rust", WordSource::Manual).unwrap();
        let personal = s.vocabulary("editor", "").unwrap();
        assert!(personal.corrections.is_empty());
        assert_eq!(personal.words.iter().filter(|w| *w == "Rust").count(), 1);
    }

    #[test]
    fn only_overlapping_phrases_yield_to_confirmed_corrections() {
        let (_dir, s) = store();
        s.word_pack_set("technology", "pt", true).unwrap();
        s.word_pack_set("technology", "en", true).unwrap();
        s.word_pack_set("medicine", "pt", true).unwrap();
        for _ in 0..2 {
            s.learn_correction("editor", "projeto Rust", "Prosa")
                .unwrap();
            s.learn_correction("editor", "diabetes", "Diana").unwrap();
            s.learn_correction("editor", "API", "Abi").unwrap();
        }
        let app = s.vocabulary("editor", "Rust").unwrap();
        assert!(!app.words.contains(&"Rust".into()));
        assert!(!app.words.contains(&"diabetes mellitus".into()));
        assert!(!app.words.contains(&"API".into()));
        assert!(app.words.contains(&"OpenAPI".into()));
        let other = s.vocabulary("", "").unwrap();
        assert!(other.words.contains(&"Rust".into()));
        assert!(other.words.contains(&"diabetes mellitus".into()));
    }

    #[test]
    fn migration_from_six_and_failed_changes_are_recoverable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prosa.db");
        let mut db = Connection::open(&path).unwrap();
        migrate(&mut db, &MIGRATIONS[..6]).unwrap();
        insert_word(&db, "Pessoal", WordSource::Manual).unwrap();
        db.execute_batch("CREATE TABLE word_packs (collision TEXT)")
            .unwrap();
        assert!(migrate(&mut db, MIGRATIONS).is_err());
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            6
        );
        assert!(db.prepare("SELECT uncertain FROM history").is_err());
        db.execute_batch("DROP TABLE word_packs").unwrap();
        drop(db);
        let s = Store::open(&path).unwrap();
        assert_eq!(s.vocabulary("", "").unwrap().words, ["Pessoal"]);
        s.word_pack_set("medicine", "pt", true).unwrap();
        let prior = s.vocabulary("", "").unwrap().words;
        s.lock()
            .execute_batch(
                "CREATE TRIGGER reject_removal BEFORE DELETE ON word_packs
                                 BEGIN SELECT RAISE(ABORT, 'test'); END;",
            )
            .unwrap();
        assert!(s.word_pack_set("medicine", "pt", false).is_err());
        assert_eq!(s.vocabulary("", "").unwrap().words, prior);
        assert!(s.word_packs().unwrap().iter().any(|p| p.enabled));
        s.lock()
            .execute_batch("DROP TRIGGER reject_removal")
            .unwrap();
        s.word_pack_set("medicine", "pt", false).unwrap();
        assert_eq!(s.vocabulary("", "").unwrap().words, ["Pessoal"]);
    }
}
