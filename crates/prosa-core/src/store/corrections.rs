//! A grafia correta pertence ao dicionário. A associação com o que se ouviu
//! só vale no aplicativo em que a pessoa fez a correção.
use super::*;

pub(super) const TERMS: &str = "SELECT w.word, w.search FROM words w LEFT JOIN
    (SELECT word_id, sum(hits) AS uses FROM corrections
     WHERE app = ?1 GROUP BY word_id) c ON w.id = c.word_id
    ORDER BY c.uses DESC, w.id DESC";

#[derive(Debug, Default)]
pub struct Vocabulary {
    /// Termos para a transcrição e a revisão, do mais relevante ao menos relevante.
    pub words: Vec<String>,
    /// Pares (ouvido em minúsculas, grafia cadastrada) exclusivos da correção local.
    pub corrections: Vec<(String, String)>,
}

/// Uma só consulta por conexão, sem título e sem a prioridade temporária do assunto.
pub(super) struct Cached {
    app: String,
    version: i64,
    words: Vec<(String, String)>,
    corrections: Vec<(String, String)>,
}

impl Store {
    /// Registra uma observação por ditado. Só uma palavra nova recebe um ID para desfazer.
    pub fn learn_correction(&self, app: &str, heard: &str, word: &str) -> Result<Option<i64>> {
        let app = app.trim();
        // Um endereço ou caminho corrigido não deve virar um atalho persistente.
        let Some(heard) = clean_word(heard)
            .filter(|old| !app.is_empty() && !old.contains(['@', '/', '\\', ':', '.']))
        else {
            return self.word_add(word, WordSource::Auto);
        };
        let word = clean_word(word).ok_or_else(invalid_word)?;
        let mut db = self.lock();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let added = insert_word(&tx, &word, WordSource::Auto)?.then(|| tx.last_insert_rowid());
        tx.execute(
            "INSERT INTO corrections (app, heard, word_id, hits)
             SELECT ?1, ?2, id, 1 FROM words WHERE key = ?3
             ON CONFLICT (app, heard, word_id) DO UPDATE SET hits = hits + 1",
            params![
                app.to_lowercase(),
                heard.to_lowercase(),
                word.to_lowercase()
            ],
        )?;
        tx.commit()?;
        // Mesmo sem palavra nova, o contador pode ter confirmado um par.
        db.vocabulary = None;
        Ok(added)
    }

    /// O assunto só ordena as palavras existentes. Não vira dica nem fica no banco.
    /// Com app vazio, nenhuma associação participa da escolha.
    pub fn vocabulary(&self, app: &str, subject: &str) -> Result<Vocabulary> {
        let cached = self.lock().for_app(app.trim().to_lowercase())?;
        // A classificação por título não mantém a conexão ocupada.
        let subject = fold(subject);
        let mut words = Vec::with_capacity(cached.words.len());
        let mut others = Vec::new();
        for (word, search) in &cached.words {
            if subject.is_empty() || crate::text::mentions(&subject, search) {
                words.push(word.clone());
            } else {
                others.push(word.clone());
            }
        }
        words.extend(others);
        Ok(Vocabulary {
            words,
            corrections: cached.corrections.clone(),
        })
    }
}

impl Database {
    fn for_app(&mut self, app: String) -> Result<Arc<Cached>> {
        // data_version só muda por escritas em outras conexões. As nossas
        // invalidam a lista explicitamente e só quando afetam o dicionário.
        let version = self
            .prepare_cached("PRAGMA data_version")?
            .query_row([], |r| r.get(0))?;
        if let Some(list) = &self.vocabulary {
            if list.version == version && list.app == app {
                return Ok(Arc::clone(list));
            }
        }
        self.vocabulary = None;
        // As consultas precisam ver a mesma versão do dicionário.
        let tx = self.transaction()?;
        let list = Arc::new(Cached::read(&tx, app, version)?);
        tx.commit()?;
        self.vocabulary = Some(Arc::clone(&list));
        Ok(list)
    }
}

impl Cached {
    fn read(db: &Connection, app: String, version: i64) -> Result<Self> {
        let mut corrections = Vec::new();
        if !app.is_empty() {
            // Uma grafia concorrente ou um nome já cadastrado bloqueiam a troca.
            // Se só muda a caixa (github → GitHub), o ID é o mesmo.
            let mut pairs = db.prepare_cached(
                "SELECT c.heard, w.word FROM (
                    SELECT heard, min(word_id) AS word_id FROM corrections
                    WHERE app = ?1 GROUP BY heard HAVING count(*) = 1 AND max(hits) >= 2
                 ) c JOIN words w ON w.id = c.word_id
                 WHERE NOT EXISTS (SELECT 1 FROM words WHERE key = c.heard AND id <> c.word_id)",
            )?;
            corrections = pairs
                .query_map([&app], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
        }
        let mut words = db
            .prepare_cached(TERMS)?
            .query_map([&app], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        packs::append(db, &mut words, &corrections)?;
        Ok(Self {
            app,
            version,
            words,
            corrections,
        })
    }
}
