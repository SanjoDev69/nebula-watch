use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};
pub type Result<T> = std::result::Result<T, String>;
pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path).map_err(err)?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(err)?;
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
        .map_err(err)?;
    let mut version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)?;
    if version > 3 {
        return Err("Database was created by a newer version.".into());
    }
    if version == 0 {
        conn.execute_batch("BEGIN IMMEDIATE;").map_err(err)?;
        if let Err(e) = conn.execute_batch(include_str!("../migrations/001.sql")) {
            let _ = conn.execute_batch("ROLLBACK");
            return Err(err(e));
        }
        conn.execute_batch("COMMIT").map_err(err)?;
        version = 1;
    }
    if version == 1 {
        conn.execute_batch("BEGIN IMMEDIATE;").map_err(err)?;
        if let Err(e) = conn.execute_batch(include_str!("../migrations/002.sql")) {
            let _ = conn.execute_batch("ROLLBACK");
            return Err(err(e));
        }
        conn.execute_batch("COMMIT").map_err(err)?;
        version = 2;
    }
    if version == 2 {
        conn.execute_batch("BEGIN IMMEDIATE;").map_err(err)?;
        if let Err(e) = conn.execute_batch(include_str!("../migrations/003.sql")) {
            let _ = conn.execute_batch("ROLLBACK");
            return Err(err(e));
        }
        conn.execute_batch("COMMIT").map_err(err)?;
    }
    Ok(conn)
}
pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
pub fn setting(c: &Connection, key: &str) -> String {
    c.query_row(
        "SELECT value FROM settings WHERE key=?1",
        params![key],
        |r| r.get(0),
    )
    .unwrap_or_default()
}
pub fn set(c: &Connection, key: &str, value: &str) -> Result<()> {
    c.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value]).map_err(err)?;
    Ok(())
}
pub fn rows(c: &Connection, sql: &str, params: impl rusqlite::Params) -> Result<Vec<Value>> {
    let mut stmt = c.prepare(sql).map_err(err)?;
    let names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let iter = stmt
        .query_map(params, |r| {
            let mut obj = serde_json::Map::new();
            for (i, name) in names.iter().enumerate() {
                let v = match r.get_ref(i)? {
                    rusqlite::types::ValueRef::Null => Value::Null,
                    rusqlite::types::ValueRef::Integer(n) => json!(n),
                    rusqlite::types::ValueRef::Real(n) => json!(n),
                    rusqlite::types::ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                    rusqlite::types::ValueRef::Blob(_) => Value::Null,
                };
                obj.insert(name.clone(), v);
            }
            Ok(Value::Object(obj))
        })
        .map_err(err)?;
    iter.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}
pub fn category(c: &Connection, name: &str) -> i64 {
    let s = name.to_lowercase();
    let kind = if [
        "code",
        "codium",
        "idea",
        "terminal",
        "vim",
        "emacs",
        "sublime",
        "zed",
        "jetbrains",
        "konsole",
        "alacritty",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "Coding"
    } else if [
        "steam",
        "lutris",
        "minecraft",
        "wine",
        "gamescope",
        "proton",
        "game",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "Gaming"
    } else if ["firefox", "chrom", "browser", "read", "pdf"]
        .iter()
        .any(|k| s.contains(k))
    {
        "Research"
    } else if ["discord", "slack", "telegram", "signal", "mail"]
        .iter()
        .any(|k| s.contains(k))
    {
        "Communication"
    } else if ["office", "writer", "obsidian", "calendar", "notes"]
        .iter()
        .any(|k| s.contains(k))
    {
        "Productivity"
    } else {
        "Other"
    };
    c.query_row(
        "SELECT id FROM categories WHERE name=?1",
        params![kind],
        |r| r.get(0),
    )
    .unwrap_or(6)
}
