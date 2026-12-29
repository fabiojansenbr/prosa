use super::*;
use serde_json::{json, Value};

fn item(db: &Connection, group: &str) -> Meta {
    let mut meta = Meta {
        group: group.into(),
        created: now(),
        ..Default::default()
    };
    create(db, &mut meta).unwrap();
    meta
}

fn count(db: &Connection) -> i64 {
    db.query_row("SELECT count(*) FROM project_memory", [], |r| r.get(0))
        .unwrap()
}

fn request(db: &Connection, current: &Meta, action: Value) -> Value {
    let req = json!({"memory":{"id":current.id,"action":action}});
    let Request::Memory { id, action } = serde_json::from_value(req).unwrap() else {
        panic!()
    };
    assert_eq!(id, current.id);
    handle(db, current, &notes::Content::default(), action).unwrap()
}

#[test]
fn explicit_selection_is_bounded_and_never_restored_by_chat() {
    let db = open(Path::new(":memory:")).unwrap();
    let current = item(&db, "A");
    let ids: Vec<_> = (0..5).map(|_| item(&db, "A").id).collect();
    let foreign = item(&db, "B");
    let before = request(&db, &current, json!("inspect"));
    assert_eq!(before["saved"], json!([]));
    assert_eq!(before["related"].as_array().unwrap().len(), 5);
    let saved = request(
        &db,
        &current,
        json!({"save":{"sessions":ids[..4],"days":7}}),
    );
    assert_eq!(saved["saved"].as_array().unwrap().len(), 4);
    assert!(selected(&current, &[]).unwrap().is_empty());
    assert_eq!(selection(&db, &current, &ids[..4]).unwrap().len(), 4);
    for invalid in [
        ids.clone(),
        vec![ids[0]; 2],
        vec![current.id],
        vec![foreign.id],
        vec![999],
    ] {
        assert!(selection(&db, &current, &invalid).is_err());
        assert!(save(&db, &current, &invalid, 30).is_err());
        assert!(handle(
            &db,
            &current,
            &Default::default(),
            Action::Compare { sessions: invalid }
        )
        .is_err());
    }
    assert!(save(&db, &current, &[], 7).is_err());
    for days in [-1, 0, 1, 91] {
        assert!(save(&db, &current, &ids[..1], days).is_err());
    }
    assert_eq!(request(&db, &current, json!("inspect")), saved);
    assert!(handle(&db, &Meta::default(), &Default::default(), Action::Inspect).is_err());
    save(&db, &current, &ids[4..], 90).unwrap();
    assert_eq!(count(&db), 1);
}

#[test]
fn old_database_reopens_and_failed_replacement_rolls_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
    let legacy = Connection::open(&path).unwrap();
    legacy.execute_batch("CREATE TABLE sessions(id INTEGER PRIMARY KEY AUTOINCREMENT,meta TEXT NOT NULL, content TEXT NOT NULL);").unwrap();
    let current = item(&legacy, "A");
    let source = item(&legacy, "A");
    let replacement = item(&legacy, "A");
    drop(legacy);
    let db = open(&path).unwrap();
    save(&db, &current, &[source.id], 30).unwrap();
    db.execute_batch(
        "CREATE TEMP TRIGGER fail_save BEFORE INSERT ON project_memory
        BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;",
    )
    .unwrap();
    assert!(save(&db, &current, &[replacement.id], 7).is_err());
    drop(db);
    let db = open(&path).unwrap();
    let saved = request(&db, &current, json!("inspect"));
    assert_eq!(saved["saved"][0][0], source.id);
    let expiry = saved["saved"][0][1].as_i64().unwrap();
    prune(&db, 0, expiry - 1).unwrap();
    assert_eq!(count(&db), 1);
    prune(&db, 0, expiry).unwrap();
    assert_eq!(count(&db), 0);
    assert!(read(&db, source.id).is_ok());
    drop(db);
    assert_eq!(count(&open(&path).unwrap()), 0);
}

#[test]
fn delete_move_and_shorter_retention_remove_the_references() {
    let db = open(Path::new(":memory:")).unwrap();
    let a = item(&db, "A");
    let b = item(&db, "B");
    let other = item(&db, "B");
    let deleted = item(&db, "A");
    let moved = item(&db, "A");
    let mut short = Meta {
        group: "A".into(),
        days: 7,
        created: now(),
        ..Default::default()
    };
    create(&db, &mut short).unwrap();
    save(&db, &a, &[deleted.id, moved.id, short.id], 90).unwrap();
    save(&db, &b, &[other.id], 30).unwrap();
    db.execute("DELETE FROM sessions WHERE id=?", [deleted.id])
        .unwrap();
    assert_eq!(count(&db), 3);
    db.execute(
        "UPDATE sessions SET meta=json_set(meta,'$.group','B') WHERE id=?",
        [moved.id],
    )
    .unwrap();
    assert_eq!(count(&db), 2);
    let expiry = short.created + 7 * 86_400_000;
    assert_eq!(
        request(&db, &a, json!("inspect"))["saved"],
        json!([[short.id, expiry]])
    );
    prune(&db, 0, expiry).unwrap();
    assert_eq!(count(&db), 1);
    assert!(selection(&db, &a, &[short.id]).is_err());
    let sibling = item(&db, "A");
    save(&db, &a, &[sibling.id], 7).unwrap();
    request(&db, &a, json!("forget"));
    assert_eq!(count(&db), 1);
    assert!(read(&db, sibling.id).is_ok());
    assert_eq!(request(&db, &b, json!("inspect"))["saved"][0][0], other.id);
}

fn transcript(lines: &[&str]) -> notes::Content {
    notes::Content {
        lines: lines
            .iter()
            .enumerate()
            .map(|(i, text)| notes::Line {
                kind: "system".into(),
                at: i as u64 * 1000,
                text: text.to_string(),
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn local_comparison_resolves_both_original_lines_and_ignores_noise() {
    let db = open(Path::new(":memory:")).unwrap();
    let current = item(&db, "A");
    let other = item(&db, "A");
    let data = transcript(&[
        "Rejeitamos a proposta.",
        "Prazo: junho",
        "We approved X",
        "Aprobamos Y",
        "Aprovamos B?",
        "Budget: 10",
        "Aprovamos C",
    ]);
    let mut old = transcript(&[
        "ruído",
        "Aprovamos a proposta!",
        "Prazo: maio",
        "We rejected X",
        "Rechazamos Y",
        "Rejeitamos B",
        "Budget: 10",
        "Rejeitamos C",
        "Rejeitamos D",
    ]);
    old.lines[7].kind = "pause".into();
    db.execute(
        "UPDATE sessions SET content=? WHERE id=?",
        params![serde_json::to_string(&old).unwrap(), other.id],
    )
    .unwrap();
    let pairs = handle(
        &db,
        &current,
        &data,
        Action::Compare {
            sessions: vec![other.id],
        },
    )
    .unwrap();
    assert_eq!(pairs.as_array().unwrap().len(), 4);
    for i in 0..4 {
        assert_eq!(
            pairs[i],
            json!([
                {"session":current.id,"line":i,"at":1000*i,"text":data.lines[i].text},
                {"session":other.id,"line":i+1,"at":1000*(i+1),"text":old.lines[i+1].text}
            ])
        );
    }
    assert_eq!(count(&db), 0);
    assert_eq!(
        request(&db, &current, json!({"compare":{"sessions":[]}})),
        json!([])
    );
}

#[test]
fn memory_uses_only_metadata_and_never_copies_the_transcript() {
    let db = open(Path::new(":memory:")).unwrap();
    let current = item(&db, "A");
    let other = item(&db, "A");
    // Conteúdo deliberadamente ilegível. Só a comparação precisa desserializá-lo.
    db.execute(
        "UPDATE sessions SET content='invalid' WHERE id=?",
        [other.id],
    )
    .unwrap();
    save(&db, &current, &[other.id], 7).unwrap();
    assert_eq!(count(&db), 1);
    assert!(selection(&db, &current, &[other.id]).is_err());
    request(&db, &current, json!("forget"));
    assert_eq!(count(&db), 0);
}
