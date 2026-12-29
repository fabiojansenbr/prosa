//! Banco privado do Assistente. O ditado e o índice de arquivos não entram nele.
mod memory;

use super::*;
use rusqlite::{params, Connection};
use std::{fs, path::Path};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Options {
    title: String,
    group: String,
    days: i32,
    audio: bool,
    voices: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Meta {
    pub id: i64,
    pub title: String,
    pub group: String,
    pub created: i64,
    pub elapsed: u64,
    pub meeting: bool,
    pub interrupted: bool,
    pub audio: bool,
    pub voices: bool,
    pub gap: bool,
    pub days: i32,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn failure(_: impl std::fmt::Display) -> String {
    t!("Não foi possível acessar a biblioteca do Assistente.").into()
}

fn database() -> Result<Connection, String> {
    let dir = crate::paths::data_dir().join("assistant");
    fs::create_dir_all(&dir).map_err(failure)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(failure)?;
    }
    open(&dir.join("library.sqlite3")).map_err(failure)
}

fn open(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;
    CREATE TABLE IF NOT EXISTS sessions(id INTEGER PRIMARY KEY AUTOINCREMENT,meta TEXT NOT NULL, content TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS audio(id INTEGER REFERENCES sessions ON DELETE CASCADE, mic INTEGER, at INTEGER, pcm BLOB);
    CREATE INDEX IF NOT EXISTS clips ON audio(id,mic,at);")?;
    memory::init(&db)?;
    Ok(db)
}

fn create(db: &Connection, meta: &mut Meta) -> Result<(), String> {
    db.execute(
        "INSERT INTO sessions(meta,content) VALUES(?1,'{}')",
        [serde_json::to_string(meta).map_err(failure)?],
    )
    .map_err(failure)?;
    meta.id = db.last_insert_rowid();
    Ok(())
}

fn read(db: &Connection, id: i64) -> Result<(Meta, notes::Content), String> {
    let (raw, data): (String, String) = db
        .query_row("SELECT meta,content FROM sessions WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(failure)?;
    let mut meta: Meta = serde_json::from_str(&raw).map_err(failure)?;
    meta.id = id;
    Ok((meta, parse_content(&data)?))
}

fn parse_content(data: &str) -> Result<notes::Content, String> {
    let mut content: notes::Content = serde_json::from_str(data).map_err(failure)?;
    content.writing = false;
    Ok(content)
}

pub(super) fn delete(id: i64) -> Result<(), String> {
    database()?
        .execute("DELETE FROM sessions WHERE id=?", [id])
        .map_err(failure)?;
    Ok(())
}

fn pcm_samples(pcm: &[u8]) -> impl Iterator<Item = f32> + '_ {
    pcm.as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair) as f32 / 32_768.0)
}

pub(super) fn each_block(
    id: i64,
    consume: impl FnMut(bool, u64, &[f32]) -> Result<(), String>,
) -> Result<(), String> {
    read_blocks(&database()?, id, consume)
}

fn read_blocks(
    db: &Connection,
    id: i64,
    mut consume: impl FnMut(bool, u64, &[f32]) -> Result<(), String>,
) -> Result<(), String> {
    // O último lote do microfone pode ficar na fita até o fim da reunião.
    // Intercalar as duas leituras do índice clips evita ordenar os BLOBs.
    let mut stmt = db
        .prepare(
            "SELECT mic,at,pcm,rowid FROM audio WHERE id=?1 AND mic=0
             UNION ALL
             SELECT mic,at,pcm,rowid FROM audio WHERE id=?1 AND mic=1
             ORDER BY at,mic,rowid",
        )
        .map_err(failure)?;
    let mut rows = stmt.query([id]).map_err(failure)?;
    while let Some(row) = rows.next().map_err(failure)? {
        let pcm: Vec<u8> = row.get(2).map_err(failure)?;
        let samples: Vec<_> = pcm_samples(&pcm).collect();
        consume(
            row.get(0).map_err(failure)?,
            u64::try_from(row.get::<_, i64>(1).map_err(failure)?).map_err(failure)?,
            &samples,
        )?;
    }
    Ok(())
}

pub(super) fn save_copy(original: &Meta, copy: &notes::Content) -> Result<(Meta, Writer), String> {
    let db = database()?;
    let meta = insert_copy(&db, original, copy)?;
    Ok((meta.clone(), Writer::new(db, meta.id)))
}

fn insert_copy(db: &Connection, original: &Meta, copy: &notes::Content) -> Result<Meta, String> {
    // Mesma data e retenção. Nenhuma cópia do áudio ou de respostas antigas.
    let mut meta = original.clone();
    meta.audio = false;
    meta.voices = false;
    meta.interrupted = false;
    meta.title = format!(
        "{} · {}",
        original.title.chars().take(115).collect::<String>(),
        t!("Nova transcrição")
    );
    db.execute(
        "INSERT INTO sessions(meta,content) VALUES(?,?)",
        params![
            serde_json::to_string(&meta).map_err(failure)?,
            serde_json::to_string(copy).map_err(failure)?
        ],
    )
    .map_err(failure)?;
    meta.id = db.last_insert_rowid();
    Ok(meta)
}

enum Job {
    Save(Meta, Box<notes::Content>),
    Audio(bool, u64, Vec<u8>),
    Wait(mpsc::Sender<()>),
}
pub(super) struct Writer {
    tx: mpsc::SyncSender<Job>,
    error: Arc<AtomicBool>,
}
impl Writer {
    fn new(db: Connection, id: i64) -> Self {
        let (tx, rx) = mpsc::sync_channel(16);
        let error = Arc::new(AtomicBool::new(false));
        let failed = error.clone();
        thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                let result = match job {
                    Job::Save(meta, mut data) => {
                        data.card = Default::default();
                        data.warning.clear();
                        let Ok(meta) = serde_json::to_string(&meta) else {
                            failed.store(true, Ordering::Release);
                            continue;
                        };
                        let Ok(data) = serde_json::to_string(&data) else {
                            failed.store(true, Ordering::Release);
                            continue;
                        };
                        db.execute(
                            "UPDATE sessions SET meta=?1,content=?2 WHERE id=?3",
                            params![meta, data, id],
                        )
                    }
                    Job::Audio(mic, at, pcm) => db.execute(
                        "INSERT INTO audio VALUES(?,?,?,?)",
                        params![id, mic, at as i64, pcm],
                    ),
                    Job::Wait(done) => {
                        let _ = done.send(());
                        continue;
                    }
                };
                if !matches!(result, Ok(1)) {
                    failed.store(true, Ordering::Release)
                }
            }
        });
        Self { tx, error }
    }
    pub(super) fn failed(&self) -> bool {
        self.error.load(Ordering::Acquire)
    }
    fn send(&self, job: Job) {
        if self.tx.try_send(job).is_err() {
            self.error.store(true, Ordering::Release);
        }
    }
    fn flush(&self) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.tx.send(Job::Wait(tx)).map_err(failure)?;
        rx.recv().map_err(failure)?;
        if self.failed() {
            return Err(t!("Falha ao salvar. Exporte a sessão antes de fechar.").into());
        }
        Ok(())
    }
}

impl Session {
    pub(super) fn prepare_record(&mut self, options: Options, meeting: bool) -> Result<(), String> {
        if !matches!(options.days, -1 | 0 | 7 | 30 | 90) {
            return Err(failure(""));
        }
        let mut meta = Meta {
            title: options.title.trim().chars().take(140).collect(),
            group: options.group.trim().chars().take(90).collect(),
            days: options.days,
            created: now(),
            meeting,
            interrupted: true,
            voices: options.voices,
            audio: options.days >= 0 && options.audio,
            ..Default::default()
        };
        if meta.group.is_empty() {
            meta.group = self.view.project.clone()
        }
        if meta.title.is_empty() {
            meta.title = if meeting {
                t!("Reunião")
            } else {
                t!("Vídeo ou aula")
            }
            .into()
        }
        self.writer = if options.days >= 0 {
            let db = database()?;
            prune(&db, 0, now()).map_err(failure)?;
            create(&db, &mut meta)?;
            Some(Writer::new(db, meta.id))
        } else {
            None
        };
        self.view.record = meta;
        self.changed();
        Ok(())
    }
    pub(super) fn changed(&mut self) {
        self.view.revision += 1;
        if let Some(w) = &self.writer {
            self.view.record.elapsed = self.view.elapsed;
            self.view.record.gap = self.view.gap;

            w.send(Job::Save(
                self.view.record.clone(),
                Box::new(self.content.clone()),
            ));
        }
    }
    pub(super) fn flush_record(&self) -> Result<(), String> {
        if let Some(w) = &self.writer {
            w.flush()?
        }
        Ok(())
    }
}

/// PCM de cada origem, com relógio da sessão. Nunca cria arquivo para escuta temporária.
#[derive(Default)]
pub(super) struct Tape {
    samples: [Vec<f32>; 2],
    end: [u64; 2],
}
impl Tape {
    pub fn push(&mut self, app: &App, mic: bool, at: u64, pcm: &[f32]) {
        let i = usize::from(mic);
        self.samples[i].extend_from_slice(pcm);
        self.end[i] = at;
        if self.samples[i].len() >= 16000 {
            self.write(app, mic)
        }
    }
    pub fn write(&mut self, app: &App, mic: bool) {
        let i = usize::from(mic);
        if self.samples[i].is_empty() {
            return;
        }
        let wav = audio::encode_wav(&self.samples[i]);
        self.samples[i].clear();
        if let Some(w) = &lock(&app.assistant).writer {
            w.send(Job::Audio(mic, self.end[i], wav[44..].to_vec()));
        }
    }
}

#[tauri::command(async)]
pub fn assistant_clip(app: Shared, at: u64, mic: bool) -> Result<tauri::ipc::Response, String> {
    let id = {
        let s = lock(&app.assistant);
        if s.view.phase != Phase::Review || !s.view.record.audio || at > s.view.elapsed + 2000 {
            return Err(failure(""));
        }
        s.flush_record()?;
        s.view.record.id
    };
    let db = database()?;
    let mut stmt = db
        .prepare("SELECT at,pcm FROM audio WHERE id=? AND mic=? AND at>=? AND at<=? ORDER BY at")
        .map_err(failure)?;
    let rows = stmt
        .query_map(
            params![id, mic, at.saturating_sub(250) as i64, (at + 17500) as i64],
            |row| row.get::<_, Vec<u8>>(1),
        )
        .map_err(failure)?;
    let mut samples = vec![];
    for row in rows {
        samples.extend(pcm_samples(&row.map_err(failure)?));
    }
    if samples.is_empty() {
        return Err(t!("Sem áudio neste trecho.").into());
    }
    Ok(tauri::ipc::Response::new(audio::encode_wav(&samples)))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    List,
    Related,
    Memory {
        id: i64,
        action: memory::Action,
    },
    Excerpt {
        id: i64,
        line: usize,
    },
    Search {
        query: String,
    },
    Open {
        id: i64,
        intelligence: Box<Routing>,
    },
    Edit {
        id: i64,
        title: String,
        group: String,
    },
    Delete {
        id: i64,
    },
}

fn prune(db: &Connection, current: i64, stamp: i64) -> rusqlite::Result<()> {
    memory::expire(db, stamp)?;
    db.execute(
        "DELETE FROM sessions WHERE id!=? AND json_extract(meta,'$.days')>0
        AND json_extract(meta,'$.created')+json_extract(meta,'$.days')*86400000<=?",
        params![current, stamp],
    )?;
    Ok(())
}

fn list(db: &Connection, query: &str) -> Result<Vec<Meta>, String> {
    let query = query.trim().to_lowercase();
    let mut stmt = db
        .prepare("SELECT id,meta FROM sessions ORDER BY id DESC")
        .map_err(failure)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(failure)?;
    let mut items = vec![];
    for row in rows {
        let (id, raw) = row.map_err(failure)?;
        let mut meta: Meta = serde_json::from_str(&raw).map_err(failure)?;
        meta.id = id;
        if !query.is_empty()
            && !meta.title.to_lowercase().contains(&query)
            && !meta.group.to_lowercase().contains(&query)
        {
            let (_, content) = read(db, id)?;
            if !content.summary.to_lowercase().contains(&query)
                && !content
                    .lines
                    .iter()
                    .chain(&content.notes)
                    .any(|l| l.text.to_lowercase().contains(&query))
            {
                continue;
            }
        }
        items.push(meta);
    }
    Ok(items)
}

fn same_group(current: &Meta, item: &Meta) -> bool {
    current.id != item.id && !current.group.trim().is_empty() && current.group == item.group
}
fn selection_meta(db: &Connection, current: &Meta, ids: &[i64]) -> Result<Vec<Meta>, String> {
    if ids.len() > 4 || ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id)) {
        return Err(failure(""));
    }
    prune(db, current.id, now()).map_err(failure)?;
    ids.iter()
        .map(|&id| {
            let raw: String = db
                .query_row("SELECT meta FROM sessions WHERE id=?", [id], |r| r.get(0))
                .map_err(failure)?;
            let mut meta: Meta = serde_json::from_str(&raw).map_err(failure)?;
            meta.id = id;
            if !same_group(current, &meta) {
                return Err(failure(""));
            }
            Ok(meta)
        })
        .collect()
}

fn selection(
    db: &Connection,
    current: &Meta,
    ids: &[i64],
) -> Result<Vec<(Meta, notes::Content)>, String> {
    // Valide a seleção inteira antes de ler a primeira transcrição.
    selection_meta(db, current, ids)?
        .into_iter()
        .map(|meta| {
            let data: String = db
                .query_row(
                    "SELECT content FROM sessions WHERE id=? AND json_extract(meta,'$.group')=?",
                    params![meta.id, current.group],
                    |r| r.get(0),
                )
                .map_err(failure)?;
            Ok((meta, parse_content(&data)?))
        })
        .collect()
}

pub(super) fn selected(current: &Meta, ids: &[i64]) -> Result<Vec<(Meta, notes::Content)>, String> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    selection(&database()?, current, ids)
}

#[tauri::command(async)]
pub fn assistant_library(app: Shared, request: Request) -> Result<serde_json::Value, String> {
    let db = database()?;
    let mut s = lock(&app.assistant);
    if s.view.phase == Phase::Review {
        let current = &s.view.record;
        match request {
            Request::Memory { id, action } if id == current.id => {
                return memory::handle(&db, current, &s.content, action);
            }
            Request::Related => {
                prune(&db, current.id, now()).map_err(failure)?;
                let items: Vec<_> = list(&db, "")?
                    .into_iter()
                    .filter(|item| same_group(current, item))
                    .collect();
                return serde_json::to_value(items).map_err(failure);
            }
            Request::Excerpt { id, line } => {
                let rows = selection(&db, current, &[id])?;
                return serde_json::to_value(rows[0].1.lines.get(line).ok_or_else(|| failure(""))?)
                    .map_err(failure);
            }
            _ => {}
        }
    }
    if s.view.phase != Phase::Idle {
        return Err(t!("Assistente indisponível.").into());
    }
    prune(&db, 0, now()).map_err(failure)?;
    match request {
        Request::Related | Request::Excerpt { .. } | Request::Memory { .. } => {
            return Err(failure(""))
        }
        Request::List => return serde_json::to_value(list(&db, "")?).map_err(failure),
        Request::Search { query } => {
            return serde_json::to_value(list(&db, &query)?).map_err(failure)
        }
        Request::Open { id, intelligence } => {
            let (meta, content) = read(&db, id)?;
            let models = intelligence.resolve(&app.config().llm, s.index.is_some())?;
            s.view.models = models.labels();
            s.view.can_suggest = models.suggestions.is_some();
            s.models = models;
            s.view.meeting = meta.meeting;
            s.view.elapsed = meta.elapsed;
            s.view.gap = meta.gap;
            s.view.record = meta;
            s.view.phase = Phase::Review;
            s.content = content;
            s.writer = Some(Writer::new(db, id));
            s.view.revision += 1;
        }
        Request::Edit { id, title, group } => {
            let (mut meta, _) = read(&db, id)?;
            meta.title = title.trim().chars().take(140).collect();
            meta.group = group.trim().chars().take(90).collect();
            if meta.title.is_empty() {
                return Err(failure(""));
            }
            db.execute(
                "UPDATE sessions SET meta=? WHERE id=?",
                params![serde_json::to_string(&meta).map_err(failure)?, id],
            )
            .map_err(failure)?;
        }
        Request::Delete { id } => {
            db.execute("DELETE FROM sessions WHERE id=?", [id])
                .map_err(failure)?;
        }
    }
    Ok(serde_json::Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_merges_tracks_by_time_even_if_the_mic_tail_was_written_last() {
        let db = open(Path::new(":memory:")).unwrap();
        let mut meta = Meta::default();
        create(&db, &mut meta).unwrap();
        let pcm: Vec<u8> = (0..16000_i16)
            .flat_map(|i| ((i % 32 - 16) * 256).to_le_bytes())
            .collect();
        let insert = |mic: bool, at: i64, data: &[u8]| {
            db.execute(
                "INSERT INTO audio VALUES(?,?,?,?)",
                params![meta.id, mic, at, data],
            )
            .unwrap();
        };
        insert(true, 1000, &pcm);
        for second in 1..=10 {
            insert(false, second * 1000, &pcm);
        }
        insert(true, 1500, &pcm[..16000]);
        let mut order = vec![];
        let mut echo = echo::Echo::default();
        let mut clean = vec![];
        let mut feed = |mic, _, samples: &[f32]| {
            if mic {
                clean.extend_from_slice(samples);
            }
            Ok(())
        };
        read_blocks(&db, meta.id, |mic, at, samples| {
            order.push((mic, at));
            echo.push(mic, at, samples, &mut feed)
        })
        .unwrap();
        echo.finish(&mut feed).unwrap();
        assert_eq!(&order[..3], &[(false, 1000), (true, 1000), (true, 1500)]);
        assert_eq!(clean.len(), 24000);
        assert!(clean.iter().all(|x| x.abs() < 0.0001));
    }

    #[test]
    fn pcm_reads_complete_signed_little_endian_samples() {
        let pcm = [0, 128, 0, 0, 0, 64, 255, 127, 1];
        assert_eq!(
            pcm_samples(&pcm).collect::<Vec<_>>(),
            [-1.0, 0.0, 0.5, 32_767.0 / 32_768.0]
        );
    }

    #[test]
    fn project_selection_must_be_explicit_and_scoped() {
        let db = open(Path::new(":memory:")).unwrap();
        let mut a = Meta {
            group: "Prosa".into(),
            ..Default::default()
        };
        let mut b = a.clone();
        create(&db, &mut a).unwrap();
        create(&db, &mut b).unwrap();
        assert_eq!(selection(&db, &a, &[b.id]).unwrap().len(), 1);
        assert!(selection(&db, &a, &[a.id]).is_err());
        assert!(selection(&db, &a, &[b.id; 5]).is_err());
        a.group = "Other".into();
        assert!(selection(&db, &a, &[b.id]).is_err());
        a.group.clear();
        b.group.clear();
        assert!(!same_group(&a, &b));
    }
    #[test]
    fn new_transcript_preserves_source_and_retention_without_copying_audio() {
        let db = open(Path::new(":memory:")).unwrap();
        let mut source = Meta {
            title: "Reunião".into(),
            group: "Prosa".into(),
            created: 55,
            days: 7,
            audio: true,
            voices: true,
            ..Default::default()
        };
        create(&db, &mut source).unwrap();
        db.execute(
            "INSERT INTO audio VALUES (?,0,500,zeroblob(10))",
            [source.id],
        )
        .unwrap();
        db.execute(
            "UPDATE sessions SET content=? WHERE id=?",
            params![r#"{"summary":"Original"}"#, source.id],
        )
        .unwrap();
        let data = notes::Content {
            recognition: "small-q8_0 · en-US".into(),
            ..Default::default()
        };
        let copy = insert_copy(&db, &source, &data).unwrap();
        assert_ne!(source.id, copy.id);
        let (meta, saved) = read(&db, copy.id).unwrap();
        assert_eq!(meta.id, copy.id);
        assert_eq!(
            (meta.created, meta.days, meta.group),
            (55, 7, "Prosa".into())
        );
        assert!(!meta.audio && !meta.voices && saved.summary.is_empty());
        assert_eq!(saved.recognition, data.recognition);
        let (old, saved) = read(&db, source.id).unwrap();
        assert!(old.audio && old.voices);
        assert_eq!(saved.summary, "Original");
        db.execute("DELETE FROM sessions WHERE id=?", [copy.id])
            .unwrap();
        assert_eq!(
            db.query_row("SELECT id FROM audio", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            source.id
        );
    }

    #[test]
    fn recovery_retention_and_audio_are_isolated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let db = open(&path).unwrap();
        let mut meta = Meta {
            interrupted: true,
            days: 7,
            ..Default::default()
        };
        create(&db, &mut meta).unwrap();
        let mut keep = Meta::default();
        create(&db, &mut keep).unwrap();
        let writer = Writer::new(db, meta.id);
        let data = notes::Content {
            lines: vec![notes::Line {
                at: 50,
                kind: "system".into(),
                text: "hello".into(),
            }],
            writing: true,
            ..Default::default()
        };
        writer.send(Job::Save(meta.clone(), Box::new(data)));
        writer.send(Job::Audio(false, 500, vec![0; 12]));
        writer.flush().unwrap();
        drop(writer);
        let db = open(&path).unwrap();
        let (restored, content) = read(&db, meta.id).unwrap();
        assert!(restored.interrupted && !content.writing);
        assert_eq!(content.lines[0].text, "hello");
        assert_eq!(list(&db, "HELLO").unwrap().len(), 1);
        prune(&db, meta.id, 8 * 86400000).unwrap();
        assert!(read(&db, meta.id).is_ok());
        prune(&db, 0, 8 * 86400000).unwrap();
        assert!(read(&db, meta.id).is_err() && read(&db, keep.id).is_ok());
        assert_eq!(
            db.query_row("SELECT count(*) FROM audio", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
