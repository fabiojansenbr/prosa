//! Histórico, dicionário, estilo e estatísticas em SQLite, só nesta máquina.
//!
//! Instantes são milissegundos Unix. Dias são o número de dias desde 1970-01-01 no
//! fuso do usuário (ver [`local_day`]): quem chama conhece o fuso, este módulo não.
use crate::{
    config::{Cleanup, Retention},
    session::Mode,
    Error, Result,
};
use prosa_i18n::t;
use rusqlite::{
    named_params, params, Connection, OptionalExtension, Row, ToSql, TransactionBehavior,
};
use serde::{Deserialize, Serialize, Serializer};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Linhas aproveitadas por importação; as demais contam como ignoradas.
pub const MAX_IMPORT: usize = 3000;
const MAX_WORD_CHARS: usize = 100;
const HEATMAP_WEEKS: i64 = 53;
const DAY_MS: i64 = 86_400_000;

/// A posição é a versão (`user_version`). Só se acrescenta; nunca se edita uma publicada.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        created_at INTEGER NOT NULL,
        day INTEGER NOT NULL,
        mode TEXT NOT NULL,
        raw TEXT NOT NULL,
        text TEXT NOT NULL,
        app TEXT NOT NULL,
        title TEXT NOT NULL,
        duration_ms INTEGER NOT NULL,
        words INTEGER NOT NULL,
        language TEXT NOT NULL,
        provider TEXT NOT NULL,
        failed INTEGER NOT NULL,
        error TEXT,
        audio TEXT,
        search TEXT NOT NULL
    );
    CREATE INDEX history_created ON history(created_at);
    CREATE INDEX history_audio ON history(audio) WHERE audio IS NOT NULL;
    CREATE TABLE daily (
        day INTEGER PRIMARY KEY,
        sessions INTEGER NOT NULL,
        words INTEGER NOT NULL,
        duration_ms INTEGER NOT NULL
    );
    CREATE TABLE words (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        word TEXT NOT NULL,
        key TEXT NOT NULL UNIQUE,
        search TEXT NOT NULL,
        auto INTEGER NOT NULL
    );
    CREATE TABLE style (category TEXT PRIMARY KEY, text TEXT NOT NULL);
",
    "ALTER TABLE history ADD COLUMN selection TEXT;",
    "ALTER TABLE history ADD COLUMN cleanup TEXT;",
    "ALTER TABLE style ADD COLUMN last_id INTEGER NOT NULL DEFAULT 0;
     UPDATE style SET last_id = COALESCE((SELECT MAX(id) FROM history), 0);",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Ok,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Definido por [`Store::insert`].
    pub id: i64,
    pub created_at: i64,
    pub day: i64,
    #[serde(serialize_with = "serialize_mode")]
    pub mode: Mode,
    /// Transcrição como veio do modelo de fala.
    pub raw: String,
    /// Texto final, entregue ao usuário.
    pub text: String,
    pub app: String,
    pub title: String,
    pub duration_ms: u32,
    /// Palavras faladas. Calculado ao gravar; o valor informado é ignorado.
    pub words: u32,
    pub language: String,
    pub provider: String,
    pub status: Status,
    /// Mensagem para o usuário. Pode existir com `Status::Ok` (texto pronto, mas não colado).
    pub error: Option<String>,
    /// Arquivo dentro de [`Store::audio_dir`], absoluto ou relativo a ela.
    pub audio: Option<String>,
    /// Trecho selecionado no modo Perguntar; vazio se não havia. `None` em itens antigos, dos
    /// quais não se sabe.
    pub selection: Option<String>,
    /// Nível de limpeza que valeu no ditado ([`Config::cleanup_for`]). `None` nos outros modos
    /// e em itens antigos, dos quais não se sabe.
    ///
    /// [`Config::cleanup_for`]: crate::config::Config::cleanup_for
    pub cleanup: Option<Cleanup>,
}

impl Entry {
    pub fn new(mode: Mode, created_at: i64, day: i64) -> Self {
        Self {
            id: 0,
            created_at,
            day,
            mode,
            raw: String::new(),
            text: String::new(),
            app: String::new(),
            title: String::new(),
            duration_ms: 0,
            words: 0,
            language: String::new(),
            provider: String::new(),
            status: Status::Ok,
            error: None,
            audio: None,
            selection: None,
            cleanup: None,
        }
    }

    fn from_row(r: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            created_at: r.get("created_at")?,
            day: r.get("day")?,
            mode: match r.get_ref("mode")?.as_str()? {
                "ask" => Mode::Ask,
                "translate" => Mode::Translate,
                _ => Mode::Dictate,
            },
            raw: r.get("raw")?,
            text: r.get("text")?,
            app: r.get("app")?,
            title: r.get("title")?,
            duration_ms: r.get("duration_ms")?,
            words: r.get("words")?,
            language: r.get("language")?,
            provider: r.get("provider")?,
            status: if r.get("failed")? {
                Status::Failed
            } else {
                Status::Ok
            },
            error: r.get("error")?,
            audio: r.get("audio")?,
            selection: r.get("selection")?,
            cleanup: match r.get_ref("cleanup")?.as_str_or_null()? {
                Some("verbatim") => Some(Cleanup::Verbatim),
                Some("light") => Some(Cleanup::Light),
                Some("full") => Some(Cleanup::Full),
                _ => None,
            },
        })
    }

    fn spoken_words(&self) -> u32 {
        count_words(if self.raw.trim().is_empty() {
            &self.text
        } else {
            &self.raw
        })
    }

    fn search_text(&self) -> String {
        fold(&[&*self.text, &self.raw, &self.app, &self.title].join("\n"))
    }

    /// Quanto o item soma às estatísticas: sessões, palavras e duração. Falha não soma.
    fn usage(&self, words: u32) -> [i64; 3] {
        match self.status {
            Status::Ok => [1, words.into(), self.duration_ms.into()],
            Status::Failed => [0; 3],
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryFilter {
    #[default]
    All,
    Dictate,
    Ask,
    Translate,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordSource {
    Manual,
    /// Aprendida de uma correção do usuário.
    Auto,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordFilter {
    #[default]
    All,
    Manual,
    Auto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Word {
    pub id: i64,
    pub word: String,
    pub source: WordSource,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Import {
    pub added: usize,
    /// Repetidas, vazias, longas demais ou além de [`MAX_IMPORT`].
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Style {
    pub category: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeatDay {
    /// `AAAA-MM-DD`.
    pub date: String,
    pub sessions: i64,
    pub words: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    pub sessions: i64,
    pub words: i64,
    /// Minutos falados.
    pub minutes: f64,
    /// `words / minutes`; zero sem duração.
    pub avg_wpm: u32,
    /// `max(0, words / typing_wpm - minutes)`: o tempo de digitar as mesmas palavras
    /// menos o tempo falando.
    pub saved_minutes: f64,
    pub typing_wpm: u32,
    pub active_days: i64,
    /// Dias seguidos até hoje, ou até ontem se hoje ainda não houve uso.
    pub current_streak: i64,
    pub longest_streak: i64,
    /// 26 semanas, a primeira começando num domingo e a última terminando hoje.
    pub heatmap: Vec<HeatDay>,
}

/// Pode ser compartilhado entre threads.
pub struct Store {
    db: Mutex<Connection>,
    audio_dir: PathBuf,
}

impl Store {
    /// Abre ou cria o banco. Os áudios ficam na pasta `audio`, ao lado dele.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            create_private_dir(parent).map_err(disk)?;
        }
        let audio_dir = path.with_file_name("audio");
        create_private_dir(&audio_dir).map_err(disk)?;
        restrict(&audio_dir, 0o700).map_err(disk)?;
        // Criado antes do SQLite, que dá ao -wal e ao -shm a permissão deste arquivo.
        create_private_file(path).map_err(disk)?;
        restrict(path, 0o600).map_err(disk)?;

        let mut db = Connection::open(path)?;
        // secure_delete: texto apagado pelo usuário não pode sobrar em páginas livres.
        db.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA secure_delete = ON;",
        )?;
        migrate(&mut db, MIGRATIONS)?;
        Ok(Self {
            db: Mutex::new(db),
            audio_dir,
        })
    }

    pub fn audio_dir(&self) -> &Path {
        &self.audio_dir
    }

    /// Grava o item e soma o uso do dia. Com `Retention::Never` só a contagem fica: o
    /// áudio é apagado e o retorno é `None`.
    pub fn insert(&self, e: &Entry, retention: Retention) -> Result<Option<i64>> {
        let mut db = self.lock();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let words = e.spoken_words();
        add_usage(&tx, e.day, e.usage(words))?;
        if retention == Retention::Never {
            tx.commit()?;
            self.remove_audio(&db, e.audio.as_deref(), 0)?;
            return Ok(None);
        }
        tx.execute(
            "INSERT INTO history (created_at, day, mode, raw, text, app, title, duration_ms,
                words, language, provider, failed, error, audio, selection, cleanup, search)
             VALUES (:created_at, :day, :mode, :raw, :text, :app, :title, :duration_ms,
                :words, :language, :provider, :failed, :error, :audio, :selection, :cleanup,
                :search)",
            named_params! {
                ":created_at": e.created_at, ":day": e.day, ":mode": mode_name(e.mode),
                ":raw": e.raw, ":text": e.text, ":app": e.app, ":title": e.title,
                ":duration_ms": e.duration_ms, ":words": words, ":language": e.language,
                ":provider": e.provider, ":failed": e.status == Status::Failed,
                ":error": e.error, ":audio": e.audio, ":selection": e.selection,
                ":cleanup": e.cleanup.map(cleanup_name),
                ":search": e.search_text(),
            },
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(Some(id))
    }

    pub fn get(&self, id: i64) -> Result<Option<Entry>> {
        get(&self.lock(), id)
    }

    /// Mais recentes primeiro. Todos os termos da busca precisam aparecer no texto, na
    /// transcrição, no app ou no título, sem diferenciar acento nem maiúscula.
    pub fn list(
        &self,
        filter: HistoryFilter,
        query: &str,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<Entry>> {
        let filter = match filter {
            HistoryFilter::All => "all",
            HistoryFilter::Dictate => "dictate",
            HistoryFilter::Ask => "ask",
            HistoryFilter::Translate => "translate",
            HistoryFilter::Failed => "failed",
        };
        let db = self.lock();
        let mut stmt = db.prepare_cached(
            "SELECT * FROM history
             WHERE (?1 = 'all' OR mode = ?1 OR (?1 = 'failed' AND failed))
               AND NOT EXISTS (SELECT 1 FROM json_each(?2) WHERE instr(search, value) = 0)
             ORDER BY created_at DESC, id DESC LIMIT ?3 OFFSET ?4",
        )?;
        let rows = stmt.query_map(params![filter, terms(query), limit, offset], |r| {
            Entry::from_row(r)
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Ditados que já passaram pela IA e por isso podem ir a ela de novo para aprender o estilo,
    /// os mais recentes primeiro. Ficam de fora os literais e os de nível desconhecido.
    pub fn style_samples(
        &self,
        after: i64,
        limit: usize,
        accept: impl Fn(&Entry) -> bool,
    ) -> Result<Vec<Entry>> {
        let db = self.lock();
        let mut stmt = db.prepare_cached(
            "SELECT * FROM history
             WHERE id > ?1 AND mode = 'dictate' AND NOT failed AND cleanup IN ('light', 'full')
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([after], Entry::from_row)?;
        // O limite vale para a categoria, mesmo se outros apps forem muito mais usados.
        Ok(rows
            .filter(|row| row.as_ref().map_or(true, &accept))
            .take(limit)
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Regrava o item `e.id` (por exemplo, após repetir a transcrição) e corrige as
    /// estatísticas do dia original; `created_at` e `day` não mudam. `false` se ele não
    /// existe mais. O áudio anterior é apagado se o item deixou de apontar para ele.
    pub fn update(&self, e: &Entry) -> Result<bool> {
        let mut db = self.lock();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Some(old) = get(&tx, e.id)? else {
            return Ok(false);
        };
        let words = e.spoken_words();
        let (before, after) = (old.usage(old.words), e.usage(words));
        add_usage(&tx, old.day, std::array::from_fn(|i| after[i] - before[i]))?;
        tx.execute(
            "UPDATE history SET mode = :mode, raw = :raw, text = :text, app = :app,
                title = :title, duration_ms = :duration_ms, words = :words,
                language = :language, provider = :provider, failed = :failed,
                error = :error, audio = :audio, selection = :selection, cleanup = :cleanup,
                search = :search
             WHERE id = :id",
            named_params! {
                ":id": e.id, ":mode": mode_name(e.mode),
                ":raw": e.raw, ":text": e.text, ":app": e.app, ":title": e.title,
                ":duration_ms": e.duration_ms, ":words": words, ":language": e.language,
                ":provider": e.provider, ":failed": e.status == Status::Failed,
                ":error": e.error, ":audio": e.audio, ":selection": e.selection,
                ":cleanup": e.cleanup.map(cleanup_name),
                ":search": e.search_text(),
            },
        )?;
        tx.commit()?;
        if old.audio != e.audio {
            self.remove_audio(&db, old.audio.as_deref(), e.id)?;
        }
        Ok(true)
    }

    /// Apaga itens e seus áudios. As estatísticas, que não guardam texto, permanecem.
    pub fn delete(&self, ids: &[i64]) -> Result<usize> {
        self.delete_where("id IN (SELECT value FROM json_each(?1))", json(ids))
    }

    pub fn clear(&self) -> Result<usize> {
        self.delete_where("?1", true)
    }

    /// Apaga o que passou do prazo; `Never` apaga tudo.
    pub fn purge(&self, retention: Retention, now: i64) -> Result<usize> {
        let days = match retention {
            Retention::Forever => return Ok(0),
            Retention::Never => return self.clear(),
            Retention::Year => 365,
            Retention::Month => 30,
            Retention::Week => 7,
            Retention::Day => 1,
        };
        self.delete_where("created_at < ?1", now - days * DAY_MS)
    }

    /// Mais recentes primeiro.
    pub fn words(&self, filter: WordFilter, query: &str) -> Result<Vec<Word>> {
        let auto = match filter {
            WordFilter::All => None,
            WordFilter::Manual => Some(false),
            WordFilter::Auto => Some(true),
        };
        let db = self.lock();
        let mut stmt = db.prepare_cached(
            "SELECT id, word, auto FROM words
             WHERE (?1 IS NULL OR auto = ?1)
               AND NOT EXISTS (SELECT 1 FROM json_each(?2) WHERE instr(search, value) = 0)
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![auto, terms(query)], |r| {
            Ok(Word {
                id: r.get(0)?,
                word: r.get(1)?,
                source: if r.get(2)? {
                    WordSource::Auto
                } else {
                    WordSource::Manual
                },
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// `None` se a palavra já existe, sem diferenciar maiúsculas.
    pub fn word_add(&self, word: &str, source: WordSource) -> Result<Option<i64>> {
        let word = clean_word(word).ok_or_else(invalid_word)?;
        let db = self.lock();
        Ok(insert_word(&db, &word, source)?.then(|| db.last_insert_rowid()))
    }

    /// Corrige uma palavra, que passa a contar como manual. `false` se ela não existe mais.
    pub fn word_update(&self, id: i64, word: &str) -> Result<bool> {
        let word = clean_word(word).ok_or_else(invalid_word)?;
        let db = self.lock();
        let key = word.to_lowercase();
        let taken: bool = db.query_row(
            "SELECT EXISTS (SELECT 1 FROM words WHERE key = ?1 AND id <> ?2)",
            params![key, id],
            |r| r.get(0),
        )?;
        if taken {
            return Err(Error::Storage(t!(
                "“{palavra}” já está no dicionário",
                palavra = word
            )));
        }
        let changed = db.execute(
            "UPDATE words SET word = ?2, key = ?3, search = ?4, auto = 0 WHERE id = ?1",
            params![id, word, key, fold(&word)],
        )?;
        forget(&db);
        Ok(changed > 0)
    }

    pub fn words_delete(&self, ids: &[i64]) -> Result<usize> {
        let db = self.lock();
        let deleted = db.execute(
            "DELETE FROM words WHERE id IN (SELECT value FROM json_each(?1))",
            [json(ids)],
        )?;
        forget(&db);
        Ok(deleted)
    }

    /// Importa a primeira coluna. Aceita vírgula, ponto e vírgula ou tabulação, e um
    /// cabeçalho como "palavra" ou "word", que não entra na contagem.
    pub fn words_import(&self, csv: &str) -> Result<Import> {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .delimiter(delimiter(csv))
            .from_reader(csv.as_bytes());
        let mut db = self.lock();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut result = Import::default();
        let mut first = true;
        for record in reader.records() {
            let record =
                record.map_err(|e| Error::Storage(t!("CSV inválido: {motivo}", motivo = e)))?;
            let cell = record.get(0).unwrap_or_default();
            if std::mem::take(&mut first) && is_header(cell) {
                continue;
            }
            let room = result.added + result.skipped < MAX_IMPORT;
            let added = match clean_word(cell).filter(|_| room) {
                Some(word) => insert_word(&tx, &word, WordSource::Manual)?,
                None => false,
            };
            if added {
                result.added += 1;
            } else {
                result.skipped += 1;
            }
        }
        tx.commit()?;
        Ok(result)
    }

    /// Perfil de escrita aprendido, um texto legível por categoria de app.
    pub fn styles(&self) -> Result<Vec<Style>> {
        let db = self.lock();
        let mut stmt = db.prepare_cached(
            "SELECT category, text FROM style WHERE category <> '' ORDER BY category",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Style {
                category: r.get(0)?,
                text: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Vazio quando ainda não há perfil para a categoria.
    pub fn style(&self, category: &str) -> Result<String> {
        Ok(self.style_state(category)?.0)
    }

    /// Perfil e último ditado que não conta mais: já analisado ou anterior a [`Self::style_mark`].
    pub fn style_state(&self, category: &str) -> Result<(String, i64)> {
        Ok(self.lock().query_row(
            "SELECT COALESCE((SELECT text FROM style WHERE category = ?1), ''),
                    COALESCE((SELECT MAX(last_id) FROM style WHERE category IN (?1, '')), 0)",
            [category],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    /// Texto em branco remove a categoria.
    pub fn style_set(&self, category: &str, text: &str, last_id: i64) -> Result<()> {
        let db = self.lock();
        match text.trim() {
            "" => db.execute("DELETE FROM style WHERE category = ?1", [category])?,
            text => db.execute(
                "INSERT INTO style (category, text, last_id) VALUES (?1, ?2, ?3)
                 ON CONFLICT (category) DO UPDATE SET text = excluded.text, last_id = excluded.last_id",
                params![category, text, last_id],
            )?,
        };
        forget(&db);
        Ok(())
    }

    /// Apaga os perfis. Os ditados de antes não ensinam de novo.
    pub fn style_reset(&self) -> Result<()> {
        let mut db = self.lock();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("DELETE FROM style", [])?;
        style_mark(&tx)?;
        tx.commit()?;
        forget(&db);
        Ok(())
    }

    /// Daqui em diante, só os próximos ditados ensinam. Os perfis ficam.
    pub fn style_mark(&self) -> Result<()> {
        style_mark(&self.lock())
    }

    pub fn stats(&self, today: i64, typing_wpm: u32) -> Result<Stats> {
        let db = self.lock();
        let (sessions, words, ms): (i64, i64, i64) = db.query_row(
            "SELECT COALESCE(SUM(sessions), 0), COALESCE(SUM(words), 0),
                COALESCE(SUM(duration_ms), 0) FROM daily",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let minutes = ms as f64 / 60_000.0;
        let saved_minutes = if typing_wpm == 0 {
            0.0
        } else {
            (words as f64 / f64::from(typing_wpm) - minutes).max(0.0)
        };

        let days = db
            .prepare("SELECT day FROM daily WHERE sessions > 0 ORDER BY day")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<i64>>>()?;
        let (current_streak, longest_streak) = streaks(&days, today);

        // O dia zero (1970-01-01) foi uma quinta-feira.
        let sunday = today - (today + 4).rem_euclid(7);
        let heatmap = db
            .prepare(
                "WITH RECURSIVE span(d) AS (
                    SELECT ?1 UNION ALL SELECT d + 1 FROM span WHERE d < ?2
                 )
                 SELECT date(d * 86400, 'unixepoch'), COALESCE(sessions, 0), COALESCE(words, 0)
                 FROM span LEFT JOIN daily ON day = d ORDER BY d",
            )?
            .query_map([sunday - (HEATMAP_WEEKS - 1) * 7, today], |r| {
                Ok(HeatDay {
                    date: r.get(0)?,
                    sessions: r.get(1)?,
                    words: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        Ok(Stats {
            sessions,
            words,
            minutes,
            avg_wpm: if ms > 0 {
                (words as f64 / minutes).round() as u32
            } else {
                0
            },
            saved_minutes,
            typing_wpm,
            active_days: days.len() as i64,
            current_streak,
            longest_streak,
            heatmap,
        })
    }

    // Um pânico em outra thread já desfez a transação dela; a conexão segue utilizável.
    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// O áudio sai antes da linha: se ele não puder ser apagado, o item continua no
    /// histórico e o erro aparece, em vez de sobrar uma gravação que ninguém mais vê.
    fn delete_where(&self, condition: &str, param: impl ToSql) -> Result<usize> {
        let mut db = self.lock();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let rows = tx
            .prepare(&format!("SELECT id, audio FROM history WHERE {condition}"))?
            .query_map([param], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<(i64, Option<String>)>>>()?;
        let mut deleted = 0;
        let mut failure = None;
        for (id, audio) in rows {
            match self.remove_audio(&tx, audio.as_deref(), id) {
                Ok(()) => deleted += tx.execute("DELETE FROM history WHERE id = ?1", [id])?,
                Err(e) => failure = Some(e),
            }
        }
        tx.commit()?;
        if deleted > 0 {
            forget(&db);
        }
        failure.map_or(Ok(deleted), Err)
    }

    /// Ignora caminhos fora da pasta de áudio e arquivos usados por outro item que não `id`.
    fn remove_audio(&self, db: &Connection, audio: Option<&str>, id: i64) -> Result<()> {
        let Some(audio) = audio else { return Ok(()) };
        let shared: bool = db.query_row(
            "SELECT EXISTS (SELECT 1 FROM history WHERE audio = ?1 AND id <> ?2)",
            params![audio, id],
            |r| r.get(0),
        )?;
        if shared {
            return Ok(());
        }
        match remove_inside(&self.audio_dir, Path::new(audio)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(disk(e)),
            _ => Ok(()),
        }
    }
}

/// Dia local de um instante. `utc_offset_secs` é positivo a leste de Greenwich.
pub fn local_day(unix_ms: i64, utc_offset_secs: i32) -> i64 {
    (unix_ms + i64::from(utc_offset_secs) * 1000).div_euclid(DAY_MS)
}

/// Palavras separadas por espaço; ideogramas e kana, que não usam espaço, contam um a um.
pub fn count_words(text: &str) -> u32 {
    let is_cjk = |c: char| {
        matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
            && c.is_alphanumeric()
    };
    let cjk = text.chars().filter(|&c| is_cjk(c)).count();
    let spaced = text
        .split(|c: char| c.is_whitespace() || is_cjk(c))
        .filter(|w| w.contains(char::is_alphanumeric))
        .count();
    (cjk + spaced) as u32
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Storage(e.to_string())
    }
}

// Sem `From<io::Error>`: em outros módulos, erro de E/S não é falha ao gravar dados.
fn disk(e: io::Error) -> Error {
    Error::Storage(e.to_string())
}

fn migrate(db: &mut Connection, migrations: &[&str]) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: usize = tx.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))? as usize;
    let pending = migrations.get(version..).ok_or_else(|| {
        Error::Storage(t!("os dados foram criados por uma versão mais nova do Prosa").into())
    })?;
    for sql in pending {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", migrations.len() as u32)?;
    Ok(tx.commit()?)
}

fn get(db: &Connection, id: i64) -> Result<Option<Entry>> {
    Ok(db
        .query_row("SELECT * FROM history WHERE id = ?1", [id], |r| {
            Entry::from_row(r)
        })
        .optional()?)
}

/// Tira também do WAL o texto apagado; se houver leitor ativo, fica para depois.
fn forget(db: &Connection) {
    let _ = db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
}

fn add_usage(db: &Connection, day: i64, usage: [i64; 3]) -> Result<()> {
    if usage != [0; 3] {
        db.execute(
            "INSERT INTO daily (day, sessions, words, duration_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (day) DO UPDATE SET sessions = sessions + excluded.sessions,
                words = words + excluded.words, duration_ms = duration_ms + excluded.duration_ms",
            params![day, usage[0], usage[1], usage[2]],
        )?;
    }
    Ok(())
}

/// `days` em ordem crescente e sem repetição. Devolve a sequência atual e a maior.
fn streaks(days: &[i64], today: i64) -> (i64, i64) {
    let (mut current, mut longest, mut run) = (0, 0, 0);
    let mut previous = None;
    for &day in days {
        run = if previous == Some(day - 1) {
            run + 1
        } else {
            1
        };
        longest = longest.max(run);
        if day == today || day == today - 1 {
            current = run;
        }
        previous = Some(day);
    }
    (current, longest)
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Dictate => "dictate",
        Mode::Ask => "ask",
        Mode::Translate => "translate",
    }
}

fn cleanup_name(cleanup: Cleanup) -> &'static str {
    match cleanup {
        Cleanup::Verbatim => "verbatim",
        Cleanup::Light => "light",
        Cleanup::Full => "full",
    }
}

fn serialize_mode<S: Serializer>(mode: &Mode, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(mode_name(*mode))
}

/// Minúsculas e sem acentos.
fn fold(text: &str) -> String {
    text.nfkd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn terms(query: &str) -> String {
    json(&fold(query).split_whitespace().collect::<Vec<_>>())
}

fn json<T: Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".into())
}

/// Espaços normalizados e acentos compostos; `None` se vazia ou longa demais.
fn clean_word(word: &str) -> Option<String> {
    let word: String = word
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .nfc()
        .collect();
    (!word.is_empty() && word.chars().count() <= MAX_WORD_CHARS).then_some(word)
}

fn invalid_word() -> Error {
    Error::Storage(t!(
        "a palavra precisa ter de 1 a {max} caracteres",
        max = MAX_WORD_CHARS
    ))
}

/// O marco vale para todas as categorias e fica na linha sem nome.
fn style_mark(db: &Connection) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO style (category, text, last_id)
         VALUES ('', '', COALESCE((SELECT MAX(id) FROM history), 0))",
        [],
    )?;
    Ok(())
}

fn insert_word(db: &Connection, word: &str, source: WordSource) -> Result<bool> {
    let added = db
        .prepare_cached(
            "INSERT INTO words (word, key, search, auto) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (key) DO NOTHING",
        )?
        .execute(params![
            word,
            word.to_lowercase(),
            fold(word),
            source == WordSource::Auto
        ])?;
    Ok(added > 0)
}

/// O separador que aparece primeiro fora de aspas na primeira linha.
fn delimiter(csv: &str) -> u8 {
    let mut quoted = false;
    for b in csv.bytes() {
        match b {
            b'"' => quoted = !quoted,
            b',' | b';' | b'\t' if !quoted => return b,
            b'\n' if !quoted => break,
            _ => {}
        }
    }
    b','
}

fn is_header(cell: &str) -> bool {
    matches!(
        fold(cell.trim()).as_str(),
        "palavra"
            | "palavras"
            | "palabra"
            | "palabras"
            | "termo"
            | "termos"
            | "word"
            | "words"
            | "term"
            | "terms"
    )
}

/// Apaga `path` se, resolvidos `..` e links, a pasta dele estiver dentro de `dir`.
fn remove_inside(dir: &Path, path: &Path) -> io::Result<()> {
    let path = dir.join(path);
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Ok(());
    };
    let parent = parent.canonicalize()?;
    if !parent.starts_with(dir.canonicalize()?) {
        return Ok(());
    }
    let file = parent.join(name);
    if file.symlink_metadata()?.is_dir() {
        return Ok(());
    }
    fs::remove_file(file)
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

fn create_private_file(path: &Path) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop)
}

#[cfg(unix)]
fn restrict(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn restrict(_: &Path, _: u32) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    const NOW: i64 = 1_798_113_600_000; // 2026-12-24 12:00 UTC
    const TODAY: i64 = 20_811;

    fn store() -> (TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("dados/prosa.db")).unwrap();
        (dir, store)
    }

    fn entry(mode: Mode, raw: &str) -> Entry {
        Entry {
            raw: raw.into(),
            text: raw.into(),
            duration_ms: 60_000,
            ..Entry::new(mode, NOW, TODAY)
        }
    }

    fn add(s: &Store, e: &Entry) -> i64 {
        s.insert(e, Retention::Forever).unwrap().unwrap()
    }

    fn found(s: &Store, filter: HistoryFilter, query: &str) -> Vec<i64> {
        let items = s.list(filter, query, 100, 0).unwrap();
        items.iter().map(|e| e.id).collect()
    }

    fn audio(s: &Store, name: &str) -> (PathBuf, Option<String>) {
        let path = s.audio_dir().join(name);
        fs::write(&path, b"RIFF").unwrap();
        let text = path.to_str().unwrap().to_string();
        (path, Some(text))
    }

    #[test]
    fn reopens_with_data_and_every_field() {
        let (dir, s) = store();
        let mut e = Entry {
            text: "Olá, mundo.".into(),
            app: "firefox".into(),
            title: "Correio".into(),
            language: "pt".into(),
            provider: "groq".into(),
            status: Status::Failed,
            error: Some("Sem conexão".into()),
            audio: Some("a.wav".into()),
            selection: Some("trecho".into()),
            cleanup: Some(Cleanup::Light),
            ..entry(Mode::Translate, "olá mundo")
        };
        e.id = add(&s, &e);
        e.words = 2;
        drop(s);
        let s = Store::open(&dir.path().join("dados/prosa.db")).unwrap();
        assert_eq!(s.get(e.id).unwrap(), Some(e.clone()));
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(
            (&json["mode"], &json["status"], &json["cleanup"]),
            (&"translate".into(), &"failed".into(), &"light".into())
        );
    }

    #[test]
    fn uses_wal_and_refuses_newer_database() {
        let (dir, s) = store();
        let mode: String = s
            .lock()
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        s.lock().pragma_update(None, "user_version", 999).unwrap();
        drop(s);
        let reopened = Store::open(&dir.path().join("dados/prosa.db"));
        assert!(matches!(reopened, Err(Error::Storage(m)) if m.contains("mais nova")));
    }

    #[test]
    fn migrations_apply_only_what_is_missing_and_roll_back_together() {
        let mut db = Connection::open_in_memory().unwrap();
        let (a, b) = ("CREATE TABLE a (x)", "CREATE TABLE b (x)");
        let version = |db: &Connection| -> u32 {
            db.query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap()
        };
        migrate(&mut db, &[a]).unwrap();
        assert!(migrate(&mut db, &[a, b, "quebrada"]).is_err());
        assert_eq!(version(&db), 1);
        migrate(&mut db, &[a, b]).unwrap();
        assert_eq!(version(&db), 2);
    }

    #[test]
    fn first_version_gains_the_new_columns_without_losing_items() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dados/prosa.db");
        fs::create_dir(path.parent().unwrap()).unwrap();
        let mut db = Connection::open(&path).unwrap();
        migrate(&mut db, &MIGRATIONS[..1]).unwrap();
        db.execute_batch(
            "INSERT INTO history (created_at, day, mode, raw, text, app, title, duration_ms, words,
                language, provider, failed, search)
             VALUES (1, 0, 'ask', 'oi', 'oi', '', '', 1, 1, '', '', 0, 'oi');
             INSERT INTO style VALUES ('chat', 'Breve.')",
        )
        .unwrap();
        drop(db);
        let s = Store::open(&path).unwrap();
        assert_eq!(s.style_state("chat").unwrap(), ("Breve.".into(), 1));
        let old = &s.list(HistoryFilter::Ask, "", 9, 0).unwrap()[0];
        assert_eq!((old.raw.as_str(), &old.selection), ("oi", &None));
        assert_eq!(old.cleanup, None);

        // O trecho segue o destino do item: some do disco com ele e nunca é gravado com "nunca".
        let mut e = entry(Mode::Ask, "resuma");
        e.selection = Some("segredo absoluto".into());
        s.insert(&e, Retention::Never).unwrap();
        assert!(!on_disk(dir.path(), "segredo"));
        add(&s, &e);
        assert!(on_disk(dir.path(), "segredo"));
        s.purge(Retention::Day, NOW + 2 * DAY_MS).unwrap();
        assert!(!on_disk(dir.path(), "segredo"));
    }

    #[cfg(unix)]
    #[test]
    fn files_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prosa.db");
        fs::write(&path, b"").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        let s = Store::open(&path).unwrap();
        add(&s, &entry(Mode::Dictate, "oi"));
        for name in ["prosa.db", "prosa.db-wal", "prosa.db-shm"] {
            assert_eq!(mode(&dir.path().join(name)), 0o600, "{name}");
        }
        assert_eq!(mode(s.audio_dir()), 0o700);
    }

    #[test]
    fn filters_and_searches_without_accents() {
        let (_d, s) = store();
        let a = add(&s, &entry(Mode::Dictate, "Reunião às três com João"));
        let mut e = entry(Mode::Ask, "qual a cotação? 100%");
        e.app = "Firefox".into();
        let b = add(&s, &e);
        let mut e = entry(Mode::Translate, "");
        e.status = Status::Failed;
        let c = add(&s, &e);

        use HistoryFilter::*;
        assert_eq!(found(&s, All, ""), [c, b, a]);
        assert_eq!(found(&s, Dictate, ""), [a]);
        assert_eq!(found(&s, Ask, ""), [b]);
        assert_eq!(found(&s, Translate, ""), [c]);
        assert_eq!(found(&s, Failed, ""), [c]);
        assert_eq!(found(&s, All, "joao REUNIAO"), [a]);
        assert_eq!(found(&s, All, "João ausente"), [0; 0]);
        assert_eq!(found(&s, All, "firefox cotação"), [b]);
        assert_eq!(found(&s, All, "0%"), [b]);
        assert_eq!(found(&s, All, "%a"), [0; 0]);
        assert_eq!(found(&s, All, "'\"\\"), [0; 0]);
        assert_eq!(found(&s, Ask, "joao"), [0; 0]);
    }

    #[test]
    fn pages_newest_first() {
        let (_d, s) = store();
        for i in 0..5 {
            let mut e = entry(Mode::Dictate, "x");
            e.created_at = NOW - i;
            add(&s, &e);
        }
        let page = |offset| -> Vec<i64> {
            let items = s.list(HistoryFilter::All, "", 2, offset).unwrap();
            items.iter().map(|e| NOW - e.created_at).collect()
        };
        assert_eq!(
            (page(0), page(2), page(4)),
            (vec![0, 1], vec![2, 3], vec![4])
        );
    }

    #[test]
    fn retry_updates_text_search_and_stats_once() {
        let (_d, s) = store();
        let mut e = entry(Mode::Dictate, "");
        e.status = Status::Failed;
        e.id = add(&s, &e);
        assert_eq!(s.stats(TODAY, 45).unwrap().sessions, 0);

        e.raw = "agora foi bem".into();
        e.status = Status::Ok;
        e.day = TODAY + 9; // ignorado: vale o dia da fala
        assert!(s.update(&e).unwrap());
        e.raw = "agora foi".into();
        assert!(s.update(&e).unwrap());

        let st = s.stats(TODAY, 45).unwrap();
        assert_eq!((st.sessions, st.words, st.minutes), (1, 2, 1.0));
        assert_eq!((st.active_days, st.current_streak), (1, 1));
        assert_eq!(found(&s, HistoryFilter::All, "agora"), [e.id]);
        e.id = 999;
        assert!(!s.update(&e).unwrap());
    }

    #[test]
    fn delete_removes_audio_only_inside_the_audio_dir() {
        let (dir, s) = store();
        let outside = dir.path().join("documento.wav");
        fs::write(&outside, b"x").unwrap();
        let (inside, inside_ref) = audio(&s, "a.wav");
        let sub = s.audio_dir().join("sub");
        fs::create_dir(&sub).unwrap();
        let paths = [
            inside_ref,
            Some(outside.to_str().unwrap().into()),
            Some("../../documento.wav".into()),
            Some("sub".into()),
            Some("..".into()),
            Some("sumiu.wav".into()),
            Some("nada/sumiu.wav".into()),
            None,
        ];
        let ids: Vec<i64> = paths
            .into_iter()
            .map(|audio| {
                add(
                    &s,
                    &Entry {
                        audio,
                        ..entry(Mode::Dictate, "x")
                    },
                )
            })
            .collect();
        assert_eq!(s.delete(&ids).unwrap(), ids.len());
        assert!(!inside.exists());
        assert!(outside.exists() && sub.exists());
        assert_eq!(s.delete(&ids).unwrap(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_folder_does_not_escape_the_audio_dir() {
        let (dir, s) = store();
        let private = dir.path().join("privado");
        fs::create_dir(&private).unwrap();
        fs::write(private.join("x.wav"), b"x").unwrap();
        std::os::unix::fs::symlink(&private, s.audio_dir().join("atalho")).unwrap();
        let mut e = entry(Mode::Dictate, "x");
        e.audio = Some("atalho/x.wav".into());
        add(&s, &e);
        assert_eq!(s.clear().unwrap(), 1);
        assert!(private.join("x.wav").exists());
    }

    #[cfg(unix)]
    #[test]
    fn keeps_the_entry_when_its_audio_cannot_be_deleted() {
        use std::os::unix::fs::PermissionsExt;
        let (_d, s) = store();
        let locked = s.audio_dir().join("travada");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("x.wav"), b"x").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
        // Root ignora permissões; nesse caso não há o que verificar.
        let is_root = fs::File::create(locked.join("teste")).is_ok();
        let mut e = entry(Mode::Dictate, "x");
        e.audio = Some("travada/x.wav".into());
        let stuck = add(&s, &e);
        add(&s, &entry(Mode::Dictate, "y"));
        let result = s.clear();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
        if !is_root {
            assert!(result.is_err());
            assert_eq!(found(&s, HistoryFilter::All, ""), [stuck]);
            assert_eq!(s.clear().unwrap(), 1);
        }
    }

    #[test]
    fn shared_and_replaced_audio() {
        let (_d, s) = store();
        let (path, audio) = audio(&s, "a.wav");
        let mut e = entry(Mode::Dictate, "x");
        e.audio = audio;
        e.id = add(&s, &e);
        let other = add(&s, &e);
        s.delete(&[other]).unwrap();
        assert!(path.exists());
        e.audio = None;
        s.update(&e).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn purge_by_age() {
        for (retention, kept) in [
            (Retention::Forever, 5),
            (Retention::Year, 4),
            (Retention::Month, 3),
            (Retention::Week, 2),
            (Retention::Day, 1),
            (Retention::Never, 0),
        ] {
            let (_d, s) = store();
            for days in [0, 2, 8, 31, 366] {
                let mut e = entry(Mode::Dictate, "x");
                e.created_at = NOW - days * DAY_MS;
                add(&s, &e);
            }
            assert_eq!(s.purge(retention, NOW).unwrap(), 5 - kept);
            assert_eq!(found(&s, HistoryFilter::All, "").len(), kept);
            assert_eq!(s.stats(TODAY, 45).unwrap().sessions, 5);
        }
    }

    #[test]
    fn never_keeps_only_anonymous_counts() {
        let (dir, s) = store();
        let (path, audio) = audio(&s, "a.wav");
        let mut e = entry(Mode::Dictate, "segredo absoluto");
        e.audio = audio;
        assert_eq!(s.insert(&e, Retention::Never).unwrap(), None);
        assert!(!path.exists());
        assert!(found(&s, HistoryFilter::All, "").is_empty());
        assert_eq!(s.stats(TODAY, 45).unwrap().words, 2);
        assert!(!on_disk(dir.path(), "segredo"));
    }

    #[test]
    fn deleted_text_leaves_the_disk() {
        let (dir, s) = store();
        add(&s, &entry(Mode::Dictate, "segredo absoluto"));
        assert!(on_disk(dir.path(), "segredo"));
        s.clear().unwrap();
        assert!(!on_disk(dir.path(), "segredo"));
    }

    #[test]
    fn deleted_words_and_style_leave_the_disk() {
        let (dir, s) = store();
        let gone = |needle: &str| !on_disk(dir.path(), needle);
        let id = |w: &str| s.word_add(w, WordSource::Manual).unwrap().unwrap();

        let (kept, secret) = (id("Hyprland"), id("palavrasecreta"));
        assert!(!gone("palavrasecreta"));
        assert_eq!(s.words_delete(&[secret]).unwrap(), 1);
        assert!(gone("palavrasecreta"));
        assert!(s.word_update(kept, "Omarchy").unwrap());
        assert!(gone("Hyprland") && !gone("Omarchy"));

        s.style_set("chat", "perfilsecreto", 7).unwrap();
        s.style_set("chat", " ", 7).unwrap();
        assert!(gone("perfilsecreto"));
        s.style_set("email", "outrosegredo", 7).unwrap();
        assert!(!gone("outrosegredo"));
        s.style_reset().unwrap();
        assert!(gone("outrosegredo"));
    }

    #[test]
    fn style_samples_leave_out_literal_and_unknown_items() {
        let (_d, s) = store();
        let item = |mode, cleanup, status| {
            let e = Entry {
                cleanup,
                status,
                ..entry(mode, "a gente fecha")
            };
            add(&s, &e)
        };
        use Cleanup::*;
        item(Mode::Dictate, Some(Verbatim), Status::Ok);
        item(Mode::Dictate, None, Status::Ok);
        item(Mode::Dictate, Some(Full), Status::Failed);
        item(Mode::Ask, Some(Full), Status::Ok);
        let light = item(Mode::Dictate, Some(Light), Status::Ok);
        let full = item(Mode::Dictate, Some(Full), Status::Ok);
        let ids = |limit| -> Vec<i64> {
            let items = s.style_samples(0, limit, |_| true).unwrap();
            items.iter().map(|e| e.id).collect()
        };
        assert_eq!(ids(100), [full, light]);
        assert_eq!(ids(1), [full]);
        assert_eq!(s.style_samples(light, 10, |_| true).unwrap().len(), 1);
        assert_eq!(
            s.style_samples(0, 1, |e| e.id == light).unwrap()[0].id,
            light
        );

        // Repetido no nível literal, deixa de servir de amostra.
        let mut e = s.get(full).unwrap().unwrap();
        e.cleanup = Some(Verbatim);
        s.update(&e).unwrap();
        assert_eq!(s.get(full).unwrap().unwrap().cleanup, Some(Verbatim));
        assert_eq!(ids(100), [light]);
    }

    fn on_disk(dir: &Path, needle: &str) -> bool {
        ["prosa.db", "prosa.db-wal"].iter().any(|name| {
            let bytes = fs::read(dir.join("dados").join(name)).unwrap_or_default();
            bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
        })
    }

    #[test]
    fn dictionary_is_unique_ignoring_case() {
        let (_d, s) = store();
        let a = s
            .word_add("  Ação   Já ", WordSource::Auto)
            .unwrap()
            .unwrap();
        assert_eq!(s.word_add("AÇÃO já", WordSource::Manual).unwrap(), None);
        assert_eq!(
            s.word_add("ac\u{327}a\u{303}o já", WordSource::Manual)
                .unwrap(),
            None
        );
        let b = s.word_add("Acao ja", WordSource::Manual).unwrap().unwrap();
        assert!(s.word_add("  ", WordSource::Manual).is_err());
        assert!(s.word_add(&"x".repeat(101), WordSource::Manual).is_err());

        assert_eq!(s.words(WordFilter::All, "acao").unwrap().len(), 2);
        let auto = s.words(WordFilter::Auto, "").unwrap();
        assert_eq!((auto.len(), auto[0].word.as_str()), (1, "Ação Já"));

        assert!(s.word_update(b, "ação JÁ").is_err());
        assert!(s.word_update(a, "AÇÃO JÁ").unwrap());
        assert!(!s.word_update(999, "nova").unwrap());
        assert!(s.words(WordFilter::Auto, "").unwrap().is_empty());
        assert_eq!(s.words(WordFilter::Manual, "").unwrap().len(), 2);
        assert_eq!(s.words_delete(&[a, b, 999]).unwrap(), 2);
        assert!(s.words(WordFilter::All, "").unwrap().is_empty());
    }

    #[test]
    fn imports_csv() {
        let (_d, s) = store();
        s.word_add("Hyprland", WordSource::Manual).unwrap();
        let csv = "\u{feff}Palavra;nota\r\n\"Silva; João\";x\r\n\"diz \"\"oi\"\"\"\r\n\
                   hyprland;repetida\r\n;vazia\r\n\r\nOmarchy";
        let result = s.words_import(csv).unwrap();
        assert_eq!((result.added, result.skipped), (3, 2));
        let words = s.words(WordFilter::All, "").unwrap();
        let words: Vec<_> = words.iter().map(|w| w.word.as_str()).collect();
        assert_eq!(words, ["Omarchy", "diz \"oi\"", "Silva; João", "Hyprland"]);
        assert_eq!(s.words_import("").unwrap(), Import::default());
        assert_eq!(s.words_import("\"a,b\",c\nTauri").unwrap().added, 2);
    }

    #[test]
    fn import_stops_at_the_limit() {
        let (_d, s) = store();
        let csv: String = (0..MAX_IMPORT + 7).map(|i| format!("termo{i}\n")).collect();
        let result = s.words_import(&format!("word\n{csv}")).unwrap();
        assert_eq!((result.added, result.skipped), (MAX_IMPORT, 7));
    }

    #[test]
    fn style_profile() {
        let (_d, s) = store();
        assert_eq!(s.style("email").unwrap(), "");
        s.style_set("email", "Frases curtas.", 7).unwrap();
        s.style_set("email", " Saudação breve. ", 7).unwrap();
        s.style_set("chat", "Informal.", 7).unwrap();
        assert_eq!(s.style("email").unwrap(), "Saudação breve.");
        s.style_set("chat", " ", 7).unwrap();
        assert_eq!(s.styles().unwrap().len(), 1);
        s.style_reset().unwrap();
        assert!(s.styles().unwrap().is_empty());
    }

    #[test]
    fn a_mark_keeps_profiles_and_retires_older_dictations() {
        let (_d, s) = store();
        s.style_set("chat", "Informal.", 0).unwrap();
        let add = || {
            s.insert(&entry(Mode::Dictate, "oi"), Retention::Forever)
                .unwrap()
                .unwrap()
        };
        let old = add();
        s.style_mark().unwrap();
        assert_eq!(s.style_state("chat").unwrap(), ("Informal.".into(), old));
        assert_eq!(s.styles().unwrap().len(), 1);
        let new = add();
        s.style_reset().unwrap();
        assert_eq!(s.style_state("chat").unwrap(), (String::new(), new));
        assert_eq!(s.style_state("email").unwrap(), (String::new(), new));
        // O perfil novo não faz os ditados de antes contarem outra vez.
        s.style_set("chat", "Breve.", new + 1).unwrap();
        assert_eq!(s.style_state("chat").unwrap().1, new + 1);
    }

    #[test]
    fn stats_formula_and_heatmap() {
        let (_d, s) = store();
        let empty = s.stats(TODAY, 45).unwrap();
        assert_eq!(
            (empty.words, empty.avg_wpm, empty.saved_minutes),
            (0, 0, 0.0)
        );

        for day in [TODAY, TODAY - 1, TODAY - 400] {
            let mut e = entry(Mode::Dictate, &"palavra ".repeat(150));
            e.day = day;
            add(&s, &e);
        }
        let st = s.stats(TODAY, 45).unwrap();
        assert_eq!((st.words, st.minutes, st.avg_wpm), (450, 3.0, 150));
        assert_eq!(st.saved_minutes, 7.0); // 450 / 45 - 3
        assert_eq!(
            (st.active_days, st.current_streak, st.longest_streak),
            (3, 2, 2)
        );
        assert_eq!(s.stats(TODAY, 0).unwrap().saved_minutes, 0.0);
        assert_eq!(s.stats(TODAY, 300).unwrap().saved_minutes, 0.0);

        // 24/12/2026 é quinta: 52 semanas inteiras mais de domingo a quinta.
        assert_eq!(st.heatmap.len(), 52 * 7 + 5);
        assert_eq!(st.heatmap[0].date, "2025-12-21");
        let last = st.heatmap.last().unwrap();
        assert_eq!(
            (last.date.as_str(), last.words, last.sessions),
            ("2026-12-24", 150, 1)
        );
        assert_eq!(st.heatmap.iter().map(|d| d.sessions).sum::<i64>(), 2);
    }

    #[test]
    fn streak_survives_until_the_end_of_today() {
        assert_eq!(streaks(&[], 10), (0, 0));
        assert_eq!(streaks(&[1, 2, 3, 8, 9], 10), (2, 3));
        assert_eq!(streaks(&[1, 2, 3, 8, 9, 10], 10), (3, 3));
        assert_eq!(streaks(&[7, 8], 10), (0, 2));
        assert_eq!(streaks(&[9, 10, 11], 10), (2, 3)); // viagem para oeste
    }

    #[test]
    fn local_day_follows_the_offset() {
        assert_eq!(local_day(NOW, 0), TODAY);
        let night = NOW + 13 * 3_600_000; // 25/12 01:00 UTC
        assert_eq!(local_day(night, 0), TODAY + 1);
        assert_eq!(local_day(night, -3 * 3600), TODAY);
        assert_eq!(local_day(-1, 0), -1);
    }

    #[test]
    fn counts_words() {
        assert_eq!(count_words("Olá, mundo — tudo bem?"), 4);
        assert_eq!(count_words("guarda-chuva 3,5"), 2);
        assert_eq!(count_words("今日は Rust を書く。"), 7);
        assert_eq!(count_words(" ... "), 0);
    }

    #[test]
    fn is_shareable_between_threads() {
        let (_d, s) = store();
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..10 {
                        add(&s, &entry(Mode::Dictate, "a b"));
                    }
                });
            }
        });
        assert_eq!(s.stats(TODAY, 45).unwrap().words, 80);
    }
}
