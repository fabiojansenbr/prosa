//! Memória local de uma seleção. A conversa só recebe IDs marcados na pergunta.
mod decisions;

use super::*;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Inspect,
    Save { sessions: Vec<i64>, days: i32 },
    Forget,
    Compare { sessions: Vec<i64> },
}

pub(super) fn init(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS project_memory(
            session INTEGER PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
            project TEXT NOT NULL, expires INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS memory_project ON project_memory(project);
        CREATE TRIGGER IF NOT EXISTS forget_moved_session AFTER UPDATE OF meta ON sessions
        WHEN json_extract(OLD.meta,'$.group') IS NOT json_extract(NEW.meta,'$.group')
        BEGIN DELETE FROM project_memory WHERE session=OLD.id; END;",
    )
}

pub(super) fn expire(db: &Connection, stamp: i64) -> rusqlite::Result<()> {
    db.execute("DELETE FROM project_memory WHERE expires<=?", [stamp])?;
    Ok(())
}

fn forget(db: &Connection, current: &Meta) -> Result<(), String> {
    db.execute(
        "DELETE FROM project_memory WHERE project=?",
        [&current.group],
    )
    .map_err(failure)?;
    Ok(())
}

fn save(db: &Connection, current: &Meta, sessions: &[i64], days: i32) -> Result<(), String> {
    if sessions.is_empty() || !matches!(days, 7 | 30 | 90) {
        return Err(failure(""));
    }
    let tx = db.unchecked_transaction().map_err(failure)?;
    let rows = selection_meta(&tx, current, sessions)?;
    let until = now() + i64::from(days) * 86_400_000;
    forget(&tx, current)?;
    for item in rows {
        let expires = if item.days > 0 {
            until.min(
                item.created
                    .saturating_add(i64::from(item.days) * 86_400_000),
            )
        } else {
            until
        };
        tx.execute(
            "INSERT INTO project_memory(session,project,expires) VALUES(?,?,?)",
            params![item.id, current.group, expires],
        )
        .map_err(failure)?;
    }
    tx.commit().map_err(failure)
}

pub(super) fn handle(
    db: &Connection,
    current: &Meta,
    content: &notes::Content,
    action: Action,
) -> Result<serde_json::Value, String> {
    if current.group.trim().is_empty() {
        return Err(failure(""));
    }
    prune(db, current.id, now()).map_err(failure)?;
    match action {
        Action::Save { sessions, days } => save(db, current, &sessions, days)?,
        Action::Forget => forget(db, current)?,
        Action::Inspect => {}
        Action::Compare { sessions } => {
            let others = selection(db, current, &sessions)?;
            return serde_json::to_value(decisions::compare(current, content, &others))
                .map_err(failure);
        }
    }
    let related: Vec<_> = list(db, "")?
        .into_iter()
        .filter(|item| same_group(current, item))
        .collect();
    let mut query = db
        .prepare("SELECT session,expires FROM project_memory WHERE project=? ORDER BY session")
        .map_err(failure)?;
    let saved = query
        .query_map([&current.group], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(failure)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(failure)?;
    Ok(serde_json::json!({ "related": related, "saved": saved }))
}

#[cfg(test)]
mod tests;
