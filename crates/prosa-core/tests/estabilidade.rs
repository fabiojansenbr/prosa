//! Item 5.2. Somente fixtures, servidores de loopback e bancos temporários.
use prosa_core::{
    audio,
    config::{Cleanup, Retention, SttConfig, SttKind},
    session::Mode,
    store::{Entry, HistoryFilter, Status, Store, WordFilter},
    stt, Error,
};
use prosa_local::window::Window;
use rusqlite::Connection;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::{self, Command},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const WAV: &[u8] = include_bytes!("../../prosa-local/tests/audio/fala3.wav");
const DAY: i64 = 86_400_000;

fn dictation(text: &str, ms: i64) -> Entry {
    let mut e = Entry::new(Mode::Dictate, ms, ms / DAY);
    e.raw = text.into();
    e.text = text.into();
    e.duration_ms = 1_000;
    e
}

fn save(store: &Store, entry: &Entry) -> i64 {
    store.insert(entry, Retention::Forever).unwrap().unwrap()
}

fn all(store: &Store) -> Vec<Entry> {
    store.list(HistoryFilter::All, "", 1000, 0).unwrap()
}

#[test]
#[ignore = "carga contínua em série com scripts/estabilidade.py"]
fn carga_continua_com_previa_historico_e_retencao() {
    const CYCLES: i64 = 600;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prosa.db");
    let store = Store::open(&path).unwrap();
    let pcm = audio::decode_wav(WAV).unwrap();
    let rate = audio::TARGET_RATE as usize;
    let pause = vec![0.; 2 * rate];
    let mut window = Window::for_meeting();
    let mut longest = 0;
    let mut previews = 0;
    let mut recorded_ms = 0;
    for i in 0..CYCLES {
        let mut committed = 0;
        let before = previews;
        for block in pcm.chunks(800).chain(pause.chunks(800)) {
            for clip in window.push(block, true) {
                longest = longest.max(clip.pcm.len());
                assert!(clip.pcm.len() <= pcm.len() + pause.len());
                if clip.provisional {
                    previews += 1;
                    continue;
                }
                assert!(clip.pcm.len() > 2 * rate);
                let mut e = dictation(&format!("Trecho {i}"), i * 8_000);
                e.duration_ms = (clip.pcm.len() * 1000 / rate) as u32;
                recorded_ms += i64::from(e.duration_ms);
                save(&store, &e);
                committed += 1;
            }
        }
        assert!(previews > before, "ciclo sem prévia {i}");
        assert_eq!(committed, 1, "ciclo {i}");
        assert!(window.finish().is_none());
    }
    drop(store);
    let store = Store::open(&path).unwrap();
    let stats = store.stats(0, 45).unwrap();
    assert_eq!((stats.sessions, stats.words), (CYCLES, 2 * CYCLES));
    assert_eq!(stats.minutes, recorded_ms as f64 / 60_000.);
    let items = all(&store);
    assert_eq!(items.len(), CYCLES as usize);
    for (i, e) in items.iter().rev().enumerate() {
        assert_eq!(e.text, format!("Trecho {i}"));
    }
    assert_eq!(
        store
            .list(HistoryFilter::Dictate, "trecho 599", 2, 0)
            .unwrap(),
        items[..1]
    );
    assert_eq!(store.purge(Retention::Day, DAY + 300 * 8_000).unwrap(), 300);
    assert_eq!(all(&store).last().unwrap().text, "Trecho 300");
    assert_eq!(store.clear().unwrap(), 300);
    assert_eq!(store.stats(0, 45).unwrap().sessions, CYCLES);
    eprintln!("{CYCLES} ciclos, {previews} prévias, maior trecho {longest} amostras, {recorded_ms} ms gravados");
}

// Confere o WAV integral no corpo multipart antes de interromper ou responder.
fn receive(listener: &TcpListener) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(5);
    listener.set_nonblocking(true).unwrap();
    let socket = loop {
        match listener.accept() {
            Ok((socket, _)) => break socket,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("pedido ausente: {e}"),
        }
    };
    socket.set_nonblocking(false).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reader = BufReader::new(socket);
    let mut headers = String::new();
    while !headers.ends_with("\r\n\r\n") {
        assert!(reader.read_line(&mut headers).unwrap() > 0);
        assert!(headers.len() < 8192);
    }
    assert!(headers.starts_with("POST /audio/transcriptions "));
    let len = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("Content-Length")
                .then(|| value.trim().parse::<usize>().unwrap())
        })
        .unwrap();
    assert!(len < WAV.len() + 4096);
    let mut body = vec![0; len];
    reader.read_exact(&mut body).unwrap();
    assert!(body.windows(WAV.len()).any(|part| part == WAV));
    reader.into_inner()
}

fn respond(mut socket: TcpStream, text: &str) {
    let body = format!(r#"{{"text":"{text}"}}"#);
    write!(
        socket,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
}

#[test]
fn rede_interrompida_cancelamento_e_repeticao_do_mesmo_wav() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prosa.db");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let cfg = SttConfig {
        kind: SttKind::Custom,
        base_url: format!("http://{}", listener.local_addr().unwrap()),
        ..Default::default()
    };
    let cancel = AtomicBool::new(false);
    let (done, cancelled) = mpsc::channel();
    thread::scope(|scope| {
        let cancel_flag = &cancel;
        let server = scope.spawn(move || {
            drop(receive(&listener)); // Cai antes de responder.
            let late = receive(&listener);
            cancel_flag.store(true, Ordering::Relaxed);
            cancelled.recv_timeout(Duration::from_secs(5)).unwrap();
            let next = receive(&listener);
            respond(late, "resposta descartada");
            respond(next, "retomada confirmada");
        });
        let store = Store::open(&path).unwrap();
        let req = stt::Request {
            wav: WAV,
            hints: &[],
            languages: &[],
        };
        let error = stt::transcribe(&cfg, None, &req, &cancel).unwrap_err();
        assert!(matches!(error, Error::Network(_)));
        let mut e = dictation("", 0);
        e.status = Status::Failed;
        e.error = Some(error.to_string());
        e.audio = Some("pendente.wav".into());
        fs::write(store.audio_dir().join("pendente.wav"), WAV).unwrap();
        let id = save(&store, &e);
        drop(store);

        let store = Store::open(&path).unwrap();
        let mut pending = store.get(id).unwrap().unwrap();
        assert_eq!(pending.status, Status::Failed);
        let wav = fs::read(store.audio_dir().join(pending.audio.as_ref().unwrap())).unwrap();
        let req = stt::Request { wav: &wav, ..req };
        assert!(matches!(
            stt::retranscribe(&cfg, None, &req, &cancel),
            Err(Error::Cancelled)
        ));
        done.send(()).unwrap();
        assert_eq!(store.get(id).unwrap().unwrap(), pending);
        assert_eq!(store.stats(0, 45).unwrap().sessions, 0);
        let text = stt::retranscribe(&cfg, None, &req, &AtomicBool::new(false)).unwrap();
        server.join().unwrap();
        assert_eq!(text, "retomada confirmada");
        pending.raw = text.clone();
        pending.text = text;
        pending.error = None;
        pending.status = Status::Ok;
        for _ in 0..2 {
            assert!(store.update(&pending).unwrap());
        }
        let stats = store.stats(0, 45).unwrap();
        assert_eq!((stats.sessions, stats.words), (1, 2));
        pending.words = 2; // Calculado pelo banco na atualização.
        assert_eq!(
            store.list(HistoryFilter::All, "confirmada", 2, 0).unwrap(),
            [pending]
        );
        assert_eq!(store.clear().unwrap(), 1);
        assert_eq!(fs::read_dir(store.audio_dir()).unwrap().count(), 0);
    });
}

fn on_disk(dir: &Path, marker: &str) -> bool {
    fs::read_dir(dir).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        path.is_file()
            && fs::read(path)
                .unwrap()
                .windows(marker.len())
                .any(|w| w == marker.as_bytes())
    })
}

#[test]
fn limpeza_por_idade_e_sem_retencao_preserva_contagens() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prosa.db");
    let store = Store::open(&path).unwrap();
    let shared = store.audio_dir().join("comum.wav");
    let outside = dir.path().join("fora.wav");
    fs::write(&shared, WAV).unwrap();
    fs::write(&outside, WAV).unwrap();
    let marker = "marcadorApagavel022";
    let mut e = dictation(marker, DAY - 1);
    e.audio = Some("comum.wav".into());
    let expired = save(&store, &e);
    e.created_at = DAY;
    e.day = 1;
    let boundary = save(&store, &e);
    assert!(on_disk(dir.path(), marker));
    assert_eq!(store.purge(Retention::Day, 2 * DAY).unwrap(), 1);
    assert!(store.get(expired).unwrap().is_none());
    assert!(store.get(boundary).unwrap().is_some());
    assert_eq!(fs::read(&shared).unwrap(), WAV);
    e.audio = Some("../fora.wav".into());
    save(&store, &e);
    let transient = store.audio_dir().join("efemero.wav");
    fs::write(&transient, WAV).unwrap();
    let mut never = dictation("marcadorNunca022", DAY);
    never.audio = Some("efemero.wav".into());
    assert_eq!(store.insert(&never, Retention::Never).unwrap(), None);
    assert!(!transient.exists());
    assert!(!on_disk(dir.path(), &never.raw));
    assert_eq!(store.clear().unwrap(), 2);
    assert_eq!(store.clear().unwrap(), 0);
    assert!(!shared.exists());
    assert_eq!(fs::read(&outside).unwrap(), WAV);
    assert!(!on_disk(dir.path(), marker));
    drop(store);
    let store = Store::open(&path).unwrap();
    assert!(all(&store).is_empty());
    let stats = store.stats(1, 45).unwrap();
    assert_eq!((stats.sessions, stats.words), (4, 4));
}

fn version(db: &Connection) -> i64 {
    db.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn migracao_da_031_reverte_falha_e_pode_ser_repetida() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prosa.db");
    let fresh = dir.path().join("nova/prosa.db");
    drop(Store::open(&fresh).unwrap());
    let current = version(&Connection::open(fresh).unwrap());
    assert!(current > 4);
    // Esquema publicado (4b1c99e), independente da lista de migrações atual.
    let db = Connection::open(&path).unwrap();
    db.execute_batch("
        CREATE TABLE history (
            id INTEGER PRIMARY KEY AUTOINCREMENT, created_at INTEGER NOT NULL,
            day INTEGER NOT NULL, mode TEXT NOT NULL, raw TEXT NOT NULL, text TEXT NOT NULL,
            app TEXT NOT NULL, title TEXT NOT NULL, duration_ms INTEGER NOT NULL,
            words INTEGER NOT NULL, language TEXT NOT NULL, provider TEXT NOT NULL,
            failed INTEGER NOT NULL, error TEXT, audio TEXT, search TEXT NOT NULL,
            selection TEXT, cleanup TEXT);
        CREATE INDEX history_created ON history(created_at);
        CREATE INDEX history_audio ON history(audio) WHERE audio IS NOT NULL;
        CREATE TABLE daily (day INTEGER PRIMARY KEY, sessions INTEGER NOT NULL,
                            words INTEGER NOT NULL, duration_ms INTEGER NOT NULL);
        CREATE TABLE words (id INTEGER PRIMARY KEY AUTOINCREMENT, word TEXT NOT NULL,
            key TEXT NOT NULL UNIQUE, search TEXT NOT NULL, auto INTEGER NOT NULL);
        CREATE TABLE style (category TEXT PRIMARY KEY, text TEXT NOT NULL, last_id INTEGER NOT NULL DEFAULT 0);
        PRAGMA user_version=4;
        INSERT INTO history VALUES (8, 0, 0, 'dictate', 'teste', 'Teste.', '', '', 1000,
            1, 'pt', 'custom', 0, NULL, 'legado.wav', 'teste', NULL, 'light');
        INSERT INTO daily VALUES (0, 1, 1, 1000);
        INSERT INTO words VALUES (3, 'Legado', 'legado', 'legado', 0);
        INSERT INTO style VALUES ('chat', 'Breve.', 8);
        CREATE INDEX words_project ON words(auto);
    ").unwrap();
    drop(db);
    fs::create_dir(dir.path().join("audio")).unwrap();
    fs::write(dir.path().join("audio/legado.wav"), WAV).unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Storage(_))));
    let db = Connection::open(&path).unwrap();
    assert_eq!(version(&db), 4);
    assert!(db.prepare("SELECT * FROM corrections").is_err());
    assert!(db.prepare("SELECT project_batch FROM words").is_err());
    db.execute_batch("DROP INDEX words_project").unwrap();
    drop(db);

    for _ in 0..2 {
        let store = Store::open(&path).unwrap();
        let e = store.get(8).unwrap().unwrap();
        assert!(e.uncertain.is_empty());
        assert!(store.word_packs().unwrap().iter().all(|pack| !pack.enabled));
        assert_eq!(
            (e.raw.as_str(), e.text.as_str(), e.cleanup),
            ("teste", "Teste.", Some(Cleanup::Light))
        );
        assert_eq!(
            fs::read(store.audio_dir().join(e.audio.unwrap())).unwrap(),
            WAV
        );
        assert_eq!(store.style_state("chat").unwrap(), ("Breve.".into(), 8));
        assert_eq!(store.stats(0, 45).unwrap().sessions, 1);
        assert_eq!(store.vocabulary("", "").unwrap().words, ["Legado"]);
        assert_eq!(store.words(WordFilter::Manual, "").unwrap()[0].id, 3);
        assert!(store.project_batches().unwrap().is_empty());
        assert_eq!(version(&Connection::open(&path).unwrap()), current);
    }
    eprintln!("esquema 4 → {current}, reabertura sem duplicação");
    let db = Connection::open(&path).unwrap();
    db.pragma_update(None, "user_version", current + 1).unwrap();
    drop(db);
    assert!(matches!(Store::open(&path), Err(Error::Storage(_))));
    let db = Connection::open(path).unwrap();
    assert_eq!(version(&db), current + 1);
    assert_eq!(
        db.query_row("SELECT text FROM history WHERE id=8", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Teste."
    );
}

#[test]
fn recupera_wal_apos_saida_com_transacao_aberta() {
    // Um segundo filtro exato do libtest identifica só a chamada do subprocesso.
    // Nenhuma variável herdada pode ativar a saída abrupta no diretório do usuário.
    const CHILD: &str = "__prosa_subprocesso_wal_022";
    if std::env::args_os().any(|arg| arg == CHILD) {
        // O subprocesso cria um banco exclusivo e sai sem fechar as conexões.
        let path = Path::new("falha.db");
        fs::File::create_new(path).unwrap();
        let store = Store::open(path).unwrap();
        save(&store, &dictation("confirmado", 0));
        let db = Connection::open(path).unwrap();
        db.execute_batch(
            "PRAGMA cache_size=4;
            BEGIN IMMEDIATE;
            UPDATE history SET text='interrompido';
            DELETE FROM daily;
            CREATE TABLE incompleta AS SELECT zeroblob(262144) AS dados;",
        )
        .unwrap();
        process::exit(73);
    }
    let dir = tempfile::tempdir().unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "recupera_wal_apos_saida_com_transacao_aberta",
            CHILD,
        ])
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(73));
    assert!(dir.path().join("falha.db-wal").metadata().unwrap().len() > 0);
    let path = dir.path().join("falha.db");
    let store = Store::open(&path).unwrap();
    let db = Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert!(db.prepare("SELECT * FROM incompleta").is_err());
    assert_eq!(all(&store).len(), 1);
    assert_eq!(all(&store)[0].text, "confirmado");
    assert_eq!(store.stats(0, 45).unwrap().sessions, 1);

    // Uma falha no INSERT ocorre depois da atualização de daily, na mesma transação.
    db.execute_batch(
        "CREATE TRIGGER falhar BEFORE INSERT ON history
                      BEGIN SELECT RAISE(ABORT, 'falha simulada'); END;",
    )
    .unwrap();
    let entry = dictation("recuperado", 1000);
    assert!(matches!(
        store.insert(&entry, Retention::Forever),
        Err(Error::Storage(_))
    ));
    assert_eq!(store.stats(0, 45).unwrap().sessions, 1);
    db.execute_batch("DROP TRIGGER falhar").unwrap();
    save(&store, &entry);
    assert_eq!(all(&store).len(), 2);
    assert_eq!(store.stats(0, 45).unwrap().sessions, 2);
}

#[test]
fn versao_futura_preserva_arquivo_modo_e_diretorio() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("futuro.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA journal_mode=DELETE;
        PRAGMA user_version=999;
        CREATE TABLE futuro (dado TEXT);
        INSERT INTO futuro VALUES ('sentinela');",
    )
    .unwrap();
    drop(db);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    }
    let before = fs::read(&path).unwrap();
    let mode = fs::metadata(&path).unwrap().permissions();
    assert!(matches!(Store::open(&path), Err(Error::Storage(_))));
    let db = Connection::open(&path).unwrap();
    let journal: String = db
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    drop(db);
    assert_eq!(
        (
            journal.as_str(),
            fs::metadata(&path).unwrap().permissions(),
            dir.path().join("audio").exists(),
            fs::read(&path).unwrap() == before
        ),
        ("delete", mode, false, true)
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn exclusao_abortada_preserva_todos_os_wavs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prosa.db");
    let store = Store::open(&path).unwrap();
    let db = Connection::open(&path).unwrap();
    let mut ids = vec![];
    for name in ["primeiro.wav", "segundo.wav", "terceiro.wav"] {
        fs::write(store.audio_dir().join(name), WAV).unwrap();
        let mut e = dictation(name, 0);
        e.audio = Some(name.into());
        ids.push(save(&store, &e));
    }
    let before = all(&store);
    db.execute_batch(
        "CREATE TRIGGER falhar BEFORE DELETE ON history
        WHEN (SELECT count(*) FROM history) = 2
        BEGIN SELECT RAISE(ABORT, 'falha na segunda linha'); END;",
    )
    .unwrap();
    let check = || {
        assert_eq!(all(&store), before);
        for item in &before {
            let name = item.audio.as_ref().unwrap();
            assert_eq!(
                fs::read(store.audio_dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}")),
                WAV
            );
        }
        assert_eq!(fs::read_dir(store.audio_dir()).unwrap().count(), 3);
    };
    assert!(matches!(store.delete(&ids), Err(Error::Storage(_))));
    check();
    // Ao adiar a restrição, todos os DELETEs passam e só o COMMIT falha.
    db.execute_batch("DROP TRIGGER falhar;
        CREATE TABLE referencia (item INTEGER REFERENCES history(id) DEFERRABLE INITIALLY DEFERRED);").unwrap();
    db.execute("INSERT INTO referencia VALUES (?1)", [ids[2]])
        .unwrap();
    assert!(matches!(store.clear(), Err(Error::Storage(_))));
    check();
    db.execute_batch("DROP TABLE referencia;").unwrap();
    assert_eq!(store.clear().unwrap(), 3);
    assert!(all(&store).is_empty());
    assert_eq!(fs::read_dir(store.audio_dir()).unwrap().count(), 0);
}

// Monta um diário confirmado e o estado do disco que existiria no instante
// da interrupção, sem acrescentar opções de injeção de falhas ao aplicativo.
fn reserve_file(db: &Connection, dir: &Path, id: i64) -> std::path::PathBuf {
    let token: String = db
        .query_row(
            "INSERT INTO pending_audio(id) VALUES (?1) RETURNING hex(token)",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    dir.join(format!(".prosa-{token}.pending"))
}

#[test]
fn queda_durante_exclusao_recupera_antes_e_descarta_depois_do_commit() {
    const BEFORE: &str = "__prosa_antes_022";
    const AFTER: &str = "__prosa_depois_022";
    let committed = std::env::args_os().any(|s| s == AFTER);
    if committed || std::env::args_os().any(|s| s == BEFORE) {
        let db = Connection::open("lote.db").unwrap();
        let dir = Path::new("audio");
        let a = reserve_file(&db, dir, 1);
        let b = reserve_file(&db, dir, 2);
        db.execute_batch("BEGIN IMMEDIATE; DELETE FROM history;")
            .unwrap();
        fs::rename(dir.join("sub/primeiro.wav"), a).unwrap();
        fs::rename(dir.join("segundo.wav"), b).unwrap();
        if committed {
            db.execute_batch("COMMIT").unwrap();
        }
        process::exit(73);
    }
    for phase in [BEFORE, AFTER] {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("lote.db");
        let store = Store::open(&path).unwrap();
        let dir = store.audio_dir().to_owned();
        fs::create_dir(dir.join("sub")).unwrap();
        let first = dir.join("sub/primeiro.wav");
        let second = dir.join("segundo.wav");
        fs::write(&first, WAV).unwrap();
        fs::write(&second, b"segundo").unwrap();
        let mut e = dictation("lote", 0);
        e.audio = Some("sub/primeiro.wav".into());
        assert_eq!(save(&store, &e), 1);
        e.audio = Some(second.to_str().unwrap().into());
        assert_eq!(save(&store, &e), 2);
        drop(store);
        let foreign = dir.join(".prosa-00000000000000000000000000000000.pending");
        fs::write(&foreign, b"outro arquivo").unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "queda_durante_exclusao_recupera_antes_e_descarta_depois_do_commit",
                phase,
            ])
            .current_dir(tmp.path())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(73));
        assert!(!first.exists() && !second.exists());
        // Outro banco pode compartilhar a pasta de áudio, sem direito sobre o lote.
        drop(Store::open(&tmp.path().join("outro.db")).unwrap());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
        for _ in 0..2 {
            let store = Store::open(&path).unwrap();
            if phase == BEFORE {
                assert_eq!(all(&store).len(), 2);
                assert_eq!(fs::read(&first).unwrap(), WAV);
                assert_eq!(fs::read(&second).unwrap(), b"segundo");
                assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
            } else {
                assert!(all(&store).is_empty());
                assert!(!first.exists() && !second.exists());
                assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
            }
            assert_eq!(fs::read(&foreign).unwrap(), b"outro arquivo");
            let db = Connection::open(&path).unwrap();
            assert_eq!(
                db.query_row("SELECT COUNT(*) FROM pending_audio", [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                0
            );
        }
    }
}

#[test]
fn recuperacao_nao_sobrescreve_destino_nem_escapa_da_pasta() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("prosa.db");
    let store = Store::open(&path).unwrap();
    let dir = store.audio_dir().to_owned();
    let mut e = dictation("controle", 0);
    e.audio = Some("original.wav".into());
    let id = save(&store, &e);
    drop(store);
    let db = Connection::open(&path).unwrap();
    let staged = reserve_file(&db, &dir, id);
    fs::write(&staged, WAV).unwrap();
    let dest = dir.join("original.wav");
    fs::write(&dest, b"ocupado").unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Storage(_))));
    assert_eq!(fs::read(&dest).unwrap(), b"ocupado");
    assert_eq!(fs::read(&staged).unwrap(), WAV);
    fs::remove_file(&dest).unwrap();
    db.execute("UPDATE history SET audio='../fora.wav'", [])
        .unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Storage(_))));
    assert!(!tmp.path().join("fora.wav").exists());
    assert_eq!(fs::read(&staged).unwrap(), WAV);
    db.execute("UPDATE history SET audio='original.wav'", [])
        .unwrap();
    drop(Store::open(&path).unwrap());
    assert_eq!(fs::read(&dest).unwrap(), WAV);
    assert!(!staged.exists());
}

#[cfg(unix)]
#[test]
fn recuperacao_nao_segue_links() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("prosa.db");
    let store = Store::open(&path).unwrap();
    let dir = store.audio_dir().to_owned();
    let mut e = dictation("controle", 0);
    e.audio = Some("sub/item.wav".into());
    let id = save(&store, &e);
    drop(store);
    let db = Connection::open(&path).unwrap();
    let staged = reserve_file(&db, &dir, id);
    fs::write(&staged, WAV).unwrap();
    symlink(tmp.path(), dir.join("sub")).unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Storage(_))));
    assert!(!tmp.path().join("item.wav").exists());
    assert_eq!(fs::read(&staged).unwrap(), WAV);
    fs::remove_file(dir.join("sub")).unwrap();
    fs::create_dir(dir.join("sub")).unwrap();
    let foreign = tmp.path().join("alheio");
    fs::write(&foreign, b"privado").unwrap();
    symlink(&foreign, dir.join("sub/item.wav")).unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Storage(_))));
    assert!(dir.join("sub/item.wav").is_symlink());
    assert_eq!(fs::read(&staged).unwrap(), WAV);
    db.execute("DELETE FROM history", []).unwrap();
    fs::remove_file(&staged).unwrap();
    symlink(&foreign, &staged).unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Storage(_))));
    assert!(staged.is_symlink());
    assert_eq!(fs::read(&foreign).unwrap(), b"privado");
}

#[test]
fn caminhos_equivalentes_preservam_audio_ate_a_ultima_referencia() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("prosa.db")).unwrap();
    let wav = store.audio_dir().join("comum.wav");
    let absolute = wav.to_str().unwrap().to_owned();
    let mut entry = dictation("compartilhado", 0);
    for (first, last) in [
        ("comum.wav", absolute.as_str()),
        (absolute.as_str(), "./comum.wav"),
        ("./comum.wav", "comum.wav"),
    ] {
        fs::write(&wav, WAV).unwrap();
        entry.audio = Some(first.to_owned());
        let id = save(&store, &entry);
        entry.audio = Some(last.to_owned());
        let kept = save(&store, &entry);
        assert_eq!(store.delete(&[id]).unwrap(), 1);
        assert_eq!(fs::read(&wav).unwrap(), WAV);
        let mut remaining = store.get(kept).unwrap().unwrap();
        remaining.audio = Some(first.to_owned());
        assert!(store.update(&remaining).unwrap());
        assert_eq!(fs::read(&wav).unwrap(), WAV);
        assert_eq!(store.insert(&entry, Retention::Never).unwrap(), None);
        assert_eq!(fs::read(&wav).unwrap(), WAV);
        assert_eq!(store.delete(&[kept]).unwrap(), 1);
        assert!(!wav.exists());
    }

    fs::write(&wav, WAV).unwrap();
    for name in ["comum.wav", "./comum.wav", &absolute] {
        entry.audio = Some(name.into());
        save(&store, &entry);
    }
    assert_eq!(store.clear().unwrap(), 3);
    assert_eq!(fs::read_dir(store.audio_dir()).unwrap().count(), 0);
}
