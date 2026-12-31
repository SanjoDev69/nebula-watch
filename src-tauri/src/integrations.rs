use crate::db::{self, Result};
use chrono::{Local, TimeZone};
use regex::Regex;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{
    io::{Cursor, Read},
    path::{Path, PathBuf},
};
fn safe_title(s: &str) -> bool {
    let s = s.to_lowercase().replace(['-', '_'], " ");
    ![
        "incognito",
        "private browsing",
        "private window",
        "inprivate",
        "tor browser",
        "firefox private",
        "private tab",
    ]
    .iter()
    .any(|x| s.contains(x))
}
pub fn import_aw(c: &Connection) -> Result<Value> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(4))
        .build();
    let buckets: Value = agent
        .get("http://127.0.0.1:5600/api/0/buckets")
        .call()
        .map_err(db::err)?
        .into_json()
        .map_err(db::err)?;
    let mut imported = 0;
    let mut skipped = 0;
    let obj = buckets
        .as_object()
        .ok_or("Invalid ActivityWatch response")?;
    let tx = c.unchecked_transaction().map_err(db::err)?;
    for (bucket, meta) in obj {
        if !(bucket.starts_with("aw-watcher-window") || meta["type"] == "currentwindow")
            || !bucket
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
        {
            continue;
        }
        let events: Value = agent
            .get(&format!(
                "http://127.0.0.1:5600/api/0/buckets/{bucket}/events?limit=1000"
            ))
            .call()
            .map_err(db::err)?
            .into_json()
            .map_err(db::err)?;
        for e in events.as_array().into_iter().flatten() {
            let Some(name) = e["data"]["app"].as_str() else {
                continue;
            };
            let title = e["data"]["title"].as_str().unwrap_or("");
            if !safe_title(title) || !safe_title(name) {
                skipped += 1;
                continue;
            }
            let Some(id) = e["id"].as_i64() else { continue };
            let Some(ts) = e["timestamp"]
                .as_str()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|d| d.timestamp())
            else {
                continue;
            };
            let dur = e["duration"].as_f64().unwrap_or(0.0).min(86400.0) as i64;
            if dur <= 0 || ts < 0 || ts + dur > db::now() + 5 {
                continue;
            }
            let overlap: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sessions WHERE start<?2 AND end>?1)",
                    params![ts, ts + dur],
                    |r| r.get(0),
                )
                .map_err(db::err)?;
            if overlap {
                skipped += 1;
                continue;
            }
            let identity = name.to_lowercase();
            let cat = db::category(&tx, name);
            tx.execute(
                "INSERT OR IGNORE INTO applications(identity,name,category_id) VALUES(?1,?2,?3)",
                params![identity, name, cat],
            )
            .map_err(db::err)?;
            let (app, cat, excluded): (i64, i64, bool) = tx
                .query_row(
                    "SELECT id,category_id,excluded FROM applications WHERE identity=?1",
                    params![identity],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .map_err(db::err)?;
            if excluded {
                skipped += 1;
                continue;
            }
            let key = format!("aw:{bucket}:{id}");
            imported+=tx.execute("INSERT OR IGNORE INTO sessions(app_id,title,start,end,active,idle,category_id,source,external_key) VALUES(?1,?2,?3,?4,?5,0,?6,'ActivityWatch import',?7)",params![app,if db::setting(&tx,"title_tracking")=="true"{title}else{""},ts,ts+dur,dur,cat,key]).map_err(db::err)?;
        }
    }
    tx.commit().map_err(db::err)?;
    Ok(
        json!({"imported":imported,"skipped":skipped,"note":"Latest 1,000 window events per bucket. Imported durations are window time; historical AFK is not reconciled."}),
    )
}
fn vdf_tokens(s: &str) -> Vec<String> {
    let re = Regex::new(r#""(?:\\.|[^"\\])*"|[{}]"#).unwrap();
    re.find_iter(s)
        .map(|m| {
            m.as_str()
                .trim_matches('"')
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
        })
        .collect()
}
fn parse_vdf(tokens: &[String], i: &mut usize) -> Value {
    let mut map = serde_json::Map::new();
    while *i < tokens.len() {
        let key = tokens[*i].clone();
        *i += 1;
        if key == "}" {
            break;
        }
        if *i >= tokens.len() {
            break;
        }
        let value = if tokens[*i] == "{" {
            *i += 1;
            parse_vdf(tokens, i)
        } else {
            let v = tokens[*i].clone();
            *i += 1;
            json!(v)
        };
        map.insert(key, value);
    }
    Value::Object(map)
}
fn read_vdf(p: &Path) -> Value {
    let s = std::fs::read_to_string(p).unwrap_or_default();
    let t = vdf_tokens(&s);
    parse_vdf(&t, &mut 0)
}
fn find_apps(v: &Value, out: &mut Vec<(String, i64, i64, Option<i64>)>) {
    if let Some(o) = v.as_object() {
        for (k, v) in o {
            if k.eq_ignore_ascii_case("apps") {
                if let Some(apps) = v.as_object() {
                    for (id, info) in apps {
                        if id.chars().all(|c| c.is_ascii_digit()) {
                            let num = |key: &str| {
                                info.get(key)
                                    .or_else(|| info.get(key.to_lowercase()))
                                    .and_then(Value::as_str)
                                    .and_then(|s| s.parse::<i64>().ok())
                                    .unwrap_or(0)
                            };
                            out.push((
                                id.clone(),
                                num("Playtime"),
                                num("Playtime2wks"),
                                Some(num("LastPlayed")).filter(|n| *n > 0),
                            ));
                        }
                    }
                }
            } else {
                find_apps(v, out)
            }
        }
    }
}
pub fn steam(c: &Connection) -> Result<Value> {
    let home = std::env::var_os("HOME").ok_or("Home directory unavailable")?;
    let home = PathBuf::from(home);
    let root = [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
    ]
    .into_iter()
    .find(|p| p.join("steamapps").is_dir())
    .ok_or("Steam installation not found")?;
    let mut libs = vec![root.clone()];
    let folders = read_vdf(&root.join("steamapps/libraryfolders.vdf"));
    if let Some(o) = folders["libraryfolders"].as_object() {
        for v in o.values() {
            if let Some(p) = v["path"].as_str().or_else(|| v.as_str()) {
                libs.push(PathBuf::from(p))
            }
        }
    }
    let mut names = std::collections::HashMap::new();
    for lib in libs {
        if let Ok(entries) = std::fs::read_dir(lib.join("steamapps")) {
            for ent in entries.flatten() {
                let path = ent.path();
                if path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.starts_with("appmanifest_") && s.ends_with(".acf"))
                    .unwrap_or(false)
                {
                    let v = read_vdf(&path);
                    let a = &v["AppState"];
                    if let (Some(id), Some(name)) = (a["appid"].as_str(), a["name"].as_str()) {
                        names.insert(id.to_string(), name.to_string());
                    }
                }
            }
        }
    }
    let mut stats = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join("userdata")) {
        for ent in entries.flatten() {
            find_apps(
                &read_vdf(&ent.path().join("config/localconfig.vdf")),
                &mut stats,
            )
        }
    }
    let tx = c.unchecked_transaction().map_err(db::err)?;
    let mut count = 0;
    for (id, minutes, recent, last) in stats {
        let title = names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("Steam app {id}"));
        tx.execute("INSERT INTO steam_stats(steam_id,title,minutes,recent_minutes,last_played,updated) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(steam_id) DO UPDATE SET title=excluded.title,minutes=max(steam_stats.minutes,excluded.minutes),recent_minutes=excluded.recent_minutes,last_played=excluded.last_played,updated=excluded.updated",params![id,title,minutes,recent,last,db::now()]).map_err(db::err)?;
        count += 1;
    }
    tx.commit().map_err(db::err)?;
    Ok(
        json!({"read":count,"note":"Local Steam snapshot. Steam totals may be incomplete or stale."}),
    )
}
pub fn document(bytes: Vec<u8>, name: &str) -> Result<String> {
    if bytes.len() > 10 * 1024 * 1024 {
        return Err("Document exceeds 10 MB".into());
    }
    let lower = name.to_lowercase();
    let text = if lower.ends_with(".pdf") {
        pdf_extract::extract_text_from_mem(&bytes).map_err(db::err)?
    } else if lower.ends_with(".docx") {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(db::err)?;
        let file = zip.by_name("word/document.xml").map_err(db::err)?;
        let mut xml = String::new();
        file.take(12 * 1024 * 1024)
            .read_to_string(&mut xml)
            .map_err(db::err)?;
        let xml = xml.replace("</w:p>", "\n").replace("</w:tc>", "\t");
        let mut out = String::new();
        let mut inside = false;
        for ch in xml.chars() {
            match ch {
                '<' => inside = true,
                '>' => inside = false,
                _ if !inside => out.push(ch),
                _ => (),
            }
        }
        out.replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
    } else {
        return Err("Choose a PDF or DOCX file".into());
    };
    Ok(text.chars().take(100_000).collect())
}
pub fn timetable(c: &Connection, text: &str, week: i64) -> Result<Vec<Value>> {
    let re = Regex::new(r"(?i)(\d{1,2}):(\d{2})\s*[-–—]\s*(\d{1,2}):(\d{2})").unwrap();
    let names = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let mut out = Vec::new();
    let mut day: Option<usize> = None;
    let local = chrono::DateTime::from_timestamp(week, 0)
        .ok_or("Invalid week")?
        .with_timezone(&Local)
        .date_naive();
    use chrono::Datelike;
    let local = local - chrono::Duration::days(local.weekday().num_days_from_monday() as i64);
    let mut occupied: Vec<(i64, i64)> = db::rows(
        c,
        "SELECT start,end FROM calendar_events WHERE end>?1 AND start<?2",
        params![week - 86400, week + 8 * 86400],
    )?
    .iter()
    .filter_map(|r| Some((r["start"].as_i64()?, r["end"].as_i64()?)))
    .collect();
    for line in text.lines() {
        let low = line.to_lowercase();
        if let Some(d) = names
            .iter()
            .position(|n| low.contains(n) || low.trim().starts_with(&n[..3]))
        {
            day = Some(d)
        }
        if let (Some(d), Some(m)) = (day, re.captures(line)) {
            let n = |i: usize| m[i].parse::<u32>().unwrap_or(99);
            let (h1, m1, h2, m2) = (n(1), n(2), n(3), n(4));
            if h1 > 23 || h2 > 23 || m1 > 59 || m2 > 59 || (h2 * 60 + m2) <= (h1 * 60 + m1) {
                continue;
            }
            let date = local + chrono::Duration::days(d as i64);
            let stamp = |h: u32, m: u32| {
                Local
                    .from_local_datetime(&date.and_hms_opt(h, m, 0).unwrap())
                    .earliest()
                    .map(|x| x.timestamp())
            };
            if let (Some(start), Some(end)) = (stamp(h1, m1), stamp(h2, m2)) {
                let title = re.replace(line, "").to_string();
                let title=Regex::new(r"(?i)\b(monday|tuesday|wednesday|thursday|friday|saturday|sunday|mon|tue|wed|thu|fri|sat|sun)\b").unwrap().replace_all(&title,"").trim_matches(|c:char|c.is_whitespace()||"|:-–".contains(c)).to_string();
                if !title.is_empty() {
                    occupied.push((start, end));
                    out.push(json!({"title":title,"start":start,"end":end}))
                }
            }
        } else if let Some(d) = day {
            let title=Regex::new(r"(?i)\b(monday|tuesday|wednesday|thursday|friday|saturday|sunday|mon|tue|wed|thu|fri|sat|sun)\b").unwrap().replace_all(line,"").trim_matches(|c:char|c.is_whitespace()||"|:-–".contains(c)).to_string();
            if title.is_empty() || title.len() > 150 {
                continue;
            }
            let date = local + chrono::Duration::days(d as i64);
            if let Some(base) = Local
                .from_local_datetime(&date.and_hms_opt(9, 0, 0).unwrap())
                .earliest()
            {
                for hour in 0..8 {
                    let start = base.timestamp() + hour * 3600;
                    let end = start + 3600;
                    if !occupied.iter().any(|(a, b)| *a < end && *b > start) {
                        occupied.push((start, end));
                        out.push(json!({"title":title,"start":start,"end":end,"inferred":true}));
                        break;
                    }
                }
            }
        }
    }
    Ok(out)
}
pub fn import_ics(c: &Connection, text: &str) -> Result<Value> {
    crate::calendar::import(c, text, None)
}
pub fn import_calendar(c: &Connection, text: &str, feed: Option<i64>) -> Result<Value> {
    crate::calendar::import(c, text, feed)
}
pub fn export_ics(c: &Connection) -> Result<String> {
    crate::calendar::export(c)
}
pub fn ai(p: &Value) -> Result<Value> {
    let provider = p["provider"].as_str().unwrap_or("");
    let model = p["model"].as_str().unwrap_or("");
    let prompt = p["prompt"].as_str().unwrap_or("");
    if model.is_empty() || prompt.len() > 100_000 {
        return Err("Enter a model and a short prompt".into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(60))
        .redirects(0)
        .build();
    let response = match provider {
        "ollama" | "llama.cpp" => {
            let base = p["url"].as_str().unwrap_or("").trim_end_matches('/');
            if !["http://127.0.0.1:", "http://localhost:", "http://[::1]:"]
                .iter()
                .any(|x| {
                    base.strip_prefix(x)
                        .and_then(|s| s.parse::<u16>().ok())
                        .map(|n| n > 0)
                        .unwrap_or(false)
                })
            {
                return Err("Use a loopback URL with a port".into());
            }
            if provider == "ollama" {
                agent
                    .post(&format!("{base}/api/generate"))
                    .send_json(json!({"model":model,"prompt":prompt,"stream":false}))
                    .map_err(db::err)?
                    .into_json::<Value>()
                    .map_err(db::err)?
            } else {
                agent
                    .post(&format!("{base}/v1/chat/completions"))
                    .send_json(json!({"model":model,"messages":[{"role":"user","content":prompt}]}))
                    .map_err(db::err)?
                    .into_json::<Value>()
                    .map_err(db::err)?
            }
        }
        "openai" | "anthropic" => {
            if p["consent"] != true {
                return Err("Explicit consent is required for hosted AI".into());
            }
            let key = p["key"].as_str().unwrap_or("");
            if key.is_empty() {
                return Err("API key required".into());
            }
            if provider == "openai" {
                agent
                    .post("https://api.openai.com/v1/chat/completions")
                    .set("Authorization", &format!("Bearer {key}"))
                    .send_json(json!({"model":model,"messages":[{"role":"user","content":prompt}]}))
                    .map_err(db::err)?
                    .into_json::<Value>()
                    .map_err(db::err)?
            } else {
                agent.post("https://api.anthropic.com/v1/messages").set("x-api-key",key).set("anthropic-version","2023-06-01").send_json(json!({"model":model,"max_tokens":2048,"messages":[{"role":"user","content":prompt}]})).map_err(db::err)?.into_json::<Value>().map_err(db::err)?
            }
        }
        _ => return Err("Unknown provider".into()),
    };
    let text = response["response"]
        .as_str()
        .or_else(|| response["choices"][0]["message"]["content"].as_str())
        .or_else(|| response["content"][0]["text"].as_str())
        .unwrap_or("");
    Ok(json!({"text":text}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web_urls_drop_query_and_refuse_private_destinations() {
        assert_eq!(
            web_page("https://example.org/a?token=secret#section")
                .unwrap()
                .1,
            "https://example.org/a"
        );
        assert!(web_page("http://secret@example.org/private").is_none());
        assert!(web_page("http://example.onion/hidden").is_none());
        assert!(web_page("https://example.org/Private-Browsing").is_none());
    }
    #[test]
    fn vdf() {
        let t = vdf_tokens(r#""apps" { "123" { "Playtime" "45" } }"#);
        let v = parse_vdf(&t, &mut 0);
        assert_eq!(v["apps"]["123"]["Playtime"], "45");
    }
}

pub fn fetch_feed(url: &str) -> Result<String> {
    if !url.starts_with("https://") || url.len() > 4096 || url.contains('@') {
        return Err("Use a private HTTPS calendar URL without embedded credentials".into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(8))
        .redirects(0)
        .build();
    let response = agent
        .get(url)
        .call()
        .map_err(|_| "Calendar feed could not be fetched".to_string())?;
    let mut text = String::new();
    response
        .into_reader()
        .take(10 * 1024 * 1024 + 1)
        .read_to_string(&mut text)
        .map_err(db::err)?;
    if text.len() > 10 * 1024 * 1024 || !text.contains("BEGIN:VCALENDAR") {
        return Err("Invalid or oversized calendar feed".into());
    }
    Ok(text)
}
pub fn sync_feeds(c: &Connection) -> Result<Vec<(i64, String)>> {
    let mut q = c
        .prepare("SELECT id,url FROM calendar_feeds WHERE updated<?1")
        .map_err(db::err)?;
    let it = q
        .query_map(params![db::now() - 900], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(db::err)?;
    it.collect::<rusqlite::Result<Vec<_>>>().map_err(db::err)
}
pub fn save_feed(c: &Connection, id: i64, text: &str) -> Result<Value> {
    let result = import_calendar(c, text, Some(id))?;
    c.execute(
        "UPDATE calendar_feeds SET updated=?1,last_error='' WHERE id=?2",
        params![db::now(), id],
    )
    .map_err(db::err)?;
    Ok(result)
}

pub fn feed_error(c: &Connection, id: i64, error: &str) -> Result<()> {
    c.execute(
        "UPDATE calendar_feeds SET last_error=?1 WHERE id=?2",
        params![error.chars().take(1000).collect::<String>(), id],
    )
    .map_err(db::err)?;
    Ok(())
}

fn fingerprint(v: &Value) -> String {
    // Stable FNV-1a fingerprint of the normalized record, used only for deduplication.
    let mut hash = 14695981039346656037u64;
    for b in v.to_string().bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    format!("{hash:016x}")
}
pub fn legacy(c: &Connection, bytes: Vec<u8>) -> Result<Value> {
    use std::io::Write;
    if bytes.len() > 20 * 1024 * 1024 || !bytes.starts_with(b"SQLite format 3\0") {
        return Err("Choose a SQLite snapshot under 20 MB".into());
    }
    let mut tmp = tempfile::NamedTempFile::new().map_err(db::err)?;
    tmp.write_all(&bytes).map_err(db::err)?;
    tmp.flush().map_err(db::err)?;
    let src = Connection::open_with_flags(tmp.path(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(db::err)?;
    src.execute_batch("PRAGMA trusted_schema=OFF;")
        .map_err(db::err)?;
    let has = |table: &str| -> bool {
        src.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            params![table],
            |r| r.get(0),
        )
        .unwrap_or(false)
    };
    let tx = c.unchecked_transaction().map_err(db::err)?;
    let mut count = 0;
    let mut skipped = 0;
    let mark = |key: &str| -> Result<bool> {
        Ok(tx
            .execute(
                "INSERT OR IGNORE INTO legacy_imports(key) VALUES(?1)",
                params![key],
            )
            .map_err(db::err)?
            > 0)
    };
    if has("tasks") {
        for r in db::rows(&src, "SELECT title,due,priority,done,notes FROM tasks", [])? {
            let Some(title) = r["title"].as_str().filter(|s| !s.trim().is_empty()) else {
                continue;
            };
            let key = format!("task:{}", fingerprint(&r));
            if !mark(&key)? {
                skipped += 1;
                continue;
            }
            tx.execute(
                "INSERT INTO tasks(title,due,priority,done,notes) VALUES(?1,?2,?3,?4,?5)",
                params![
                    title,
                    r["due"].as_f64().map(|n| n as i64),
                    r["priority"].as_str().unwrap_or("Normal"),
                    r["done"].as_i64().unwrap_or(0),
                    r["notes"].as_str().unwrap_or("")
                ],
            )
            .map_err(db::err)?;
            count += 1;
        }
    }
    if has("events") {
        for r in db::rows(&src, "SELECT title,start,end,notes FROM events", [])? {
            let (Some(title), Some(start), Some(end)) =
                (r["title"].as_str(), r["start"].as_f64(), r["end"].as_f64())
            else {
                continue;
            };
            if end <= start {
                continue;
            }
            let key = format!("legacy:event:{}", fingerprint(&r));
            let n=tx.execute("INSERT OR IGNORE INTO calendar_events(title,start,end,notes,source_key) VALUES(?1,?2,?3,?4,?5)",params![title,start as i64,end as i64,r["notes"].as_str().unwrap_or(""),key]).map_err(db::err)?;
            count += n;
            if n == 0 {
                skipped += 1
            }
        }
    }
    if has("focus") {
        for r in db::rows(
            &src,
            "SELECT title,start,end FROM focus WHERE end IS NOT NULL",
            [],
        )? {
            let (Some(start), Some(end)) = (r["start"].as_f64(), r["end"].as_f64()) else {
                continue;
            };
            if end <= start {
                continue;
            }
            if !mark(&format!("focus:{}", fingerprint(&r)))? {
                skipped += 1;
                continue;
            }
            tx.execute(
                "INSERT INTO focus_sessions(start,end,title,seconds) VALUES(?1,?2,?3,?4)",
                params![
                    start as i64,
                    end as i64,
                    r["title"].as_str().unwrap_or("Focus"),
                    (end - start) as i64
                ],
            )
            .map_err(db::err)?;
            count += 1;
        }
    }
    let mut activity = Vec::new();
    if has("activity") {
        activity.extend(db::rows(
            &src,
            "SELECT kind,name,start,end,'' title FROM activity WHERE kind='app'",
            [],
        )?);
    } else if has("sessions") {
        // PC Ledger's original schema differs from NebulaTrack's.
        if let Ok(rows) = db::rows(
            &src,
            "SELECT kind,identity name,start,end,title FROM sessions WHERE kind='app'",
            [],
        ) {
            activity.extend(rows)
        }
    }
    for r in activity {
        let (Some(name), Some(start), Some(end)) =
            (r["name"].as_str(), r["start"].as_f64(), r["end"].as_f64())
        else {
            continue;
        };
        if !safe_title(name)
            || !safe_title(r["title"].as_str().unwrap_or(""))
            || start < 0.0
            || end <= start
            || end > db::now() as f64
        {
            skipped += 1;
            continue;
        }
        let (start, end) = (start as i64, end as i64);
        if end <= start {
            continue;
        }
        let overlap: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sessions WHERE start<?2 AND end>?1)",
                params![start, end],
                |r| r.get(0),
            )
            .map_err(db::err)?;
        if overlap {
            skipped += 1;
            continue;
        }
        let identity = name.to_lowercase();
        let cat = db::category(&tx, name);
        tx.execute(
            "INSERT OR IGNORE INTO applications(identity,name,category_id) VALUES(?1,?2,?3)",
            params![identity, name, cat],
        )
        .map_err(db::err)?;
        let (app, cat, excluded): (i64, i64, bool) = tx
            .query_row(
                "SELECT id,category_id,excluded FROM applications WHERE identity=?1",
                params![identity],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(db::err)?;
        if excluded {
            skipped += 1;
            continue;
        }
        let key = format!("legacy:activity:{}", fingerprint(&r));
        let n=tx.execute("INSERT OR IGNORE INTO sessions(app_id,title,start,end,active,idle,category_id,source,external_key) VALUES(?1,?2,?3,?4,?5,0,?6,'Legacy import',?7)",params![app,if db::setting(&tx,"title_tracking")=="true"{r["title"].as_str().unwrap_or("")}else{""},start,end,end-start,cat,key]).map_err(db::err)?;
        count += n;
        if n == 0 {
            skipped += 1
        }
    }
    tx.commit().map_err(db::err)?;
    Ok(json!({"imported":count,"skipped":skipped}))
}

#[cfg(test)]
mod legacy_tests {
    use super::*;
    #[test]
    fn imports_pc_ledger_sessions_deduplicates_and_leaves_snapshot_intact() {
        let old = tempfile::NamedTempFile::new().unwrap();
        let source = Connection::open(old.path()).unwrap();
        source.execute_batch("CREATE TABLE sessions(kind TEXT,identity TEXT,title TEXT,start REAL,end REAL);
          INSERT INTO sessions VALUES('app','Code','main.rs',100.0,140.0);
          INSERT INTO sessions VALUES('web:tab','https://example.test','ordinary page',141.0,170.0);").unwrap();
        source
            .execute_batch(
                "CREATE TABLE tasks(title TEXT,due REAL,priority TEXT,done INTEGER,notes TEXT);
          INSERT INTO tasks VALUES('Study',200.0,'High',0,'');",
            )
            .unwrap();
        drop(source);
        let bytes = std::fs::read(old.path()).unwrap();
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let first = legacy(&c, bytes.clone()).unwrap();
        assert_eq!(first["imported"], 2);
        let second = legacy(&c, bytes).unwrap();
        assert_eq!(second["imported"], 0);
        let count: i64 = c
            .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let count: i64 = c
            .query_row("SELECT count(*) FROM tasks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let source = Connection::open(old.path()).unwrap();
        let count: i64 = source
            .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }
}

pub fn web_page(s: &str) -> Option<(String, String)> {
    if !safe_title(s) {
        return None;
    }
    let mut u = url::Url::parse(s).ok()?;
    if !["http", "https"].contains(&u.scheme())
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return None;
    }
    let domain = u.host_str()?.to_lowercase();
    if domain == "onion" || domain.ends_with(".onion") {
        return None;
    }
    u.set_query(None);
    u.set_fragment(None);
    Some((domain, u.to_string()))
}
fn save_web(
    c: &Connection,
    browser: &str,
    url_text: &str,
    title: &str,
    start: i64,
    end: i64,
    source: &str,
    key: &str,
) -> Result<bool> {
    if end < start || end - start > 86400 || end > db::now() + 60 {
        return Ok(false);
    }
    let Some((domain, url)) = web_page(url_text) else {
        return Ok(false);
    };
    if !safe_title(browser) || !safe_title(title) {
        return Ok(false);
    }
    let seconds = (end - start).max(1);
    Ok(c.execute("INSERT OR IGNORE INTO web_activity(browser,domain,url,title,start,end,seconds,source,external_key) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
  params![browser,domain,url,title,start,end,seconds,source,key]).map_err(db::err)?>0)
}
pub fn import_web(c: &Connection, since: i64) -> Result<Value> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(4))
        .build();
    let buckets: Value = agent
        .get("http://127.0.0.1:5600/api/0/buckets")
        .call()
        .map_err(db::err)?
        .into_json()
        .map_err(db::err)?;
    let mut imported = 0;
    let mut skipped = 0;
    for (bucket, meta) in buckets
        .as_object()
        .ok_or("Invalid ActivityWatch response")?
    {
        if !(bucket.starts_with("aw-watcher-web") || meta["type"] == "web.tab")
            || !bucket
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
        {
            continue;
        }
        let events: Value = agent
            .get(&format!(
                "http://127.0.0.1:5600/api/0/buckets/{bucket}/events?limit=1000"
            ))
            .call()
            .map_err(db::err)?
            .into_json()
            .map_err(db::err)?;
        let tx = c.unchecked_transaction().map_err(db::err)?;
        for e in events.as_array().into_iter().flatten() {
            let (Some(url), Some(raw), Some(id)) = (
                e["data"]["url"].as_str(),
                e["timestamp"].as_str(),
                e["id"].as_i64(),
            ) else {
                continue;
            };
            let Some(start) = chrono::DateTime::parse_from_rfc3339(raw)
                .ok()
                .map(|d| d.timestamp())
            else {
                continue;
            };
            let seconds = e["duration"].as_f64().unwrap_or(0.0).clamp(0.0, 86400.0) as i64;
            let end = start + seconds;
            if end < since {
                continue;
            }
            let start = start.max(since);
            let browser = e["data"]["browser"]
                .as_str()
                .or_else(|| e["data"]["app"].as_str())
                .unwrap_or("Browser");
            let title = e["data"]["title"].as_str().unwrap_or("");
            if save_web(
                &tx,
                browser,
                url,
                title,
                start,
                end,
                "ActivityWatch",
                &format!("aw-web:{bucket}:{id}"),
            )? {
                imported += 1
            } else {
                skipped += 1
            }
        }
        tx.commit().map_err(db::err)?;
    }
    Ok(json!({"imported":imported,"skipped":skipped}))
}

/// Import browser extension events queued by the native messaging host. The file is
/// renamed before parsing so the host can continue appending without truncation races.
pub fn import_browser_spool(c: &Connection, path: &std::path::Path, since: i64) -> Result<Value> {
    if !path.exists() {
        return Ok(json!({"imported":0,"skipped":0}));
    }
    let mut processing = path.to_path_buf();
    processing.set_extension("processing");
    if std::fs::rename(path, &processing).is_err() {
        return Ok(json!({"imported":0,"skipped":0}));
    }
    let text = match std::fs::read_to_string(&processing) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(processing);
            return Err(db::err(e));
        }
    };
    let tx = c.unchecked_transaction().map_err(db::err)?;
    let mut imported = 0;
    let mut skipped = 0;
    for line in text.lines().take(20_000) {
        let Ok(e) = serde_json::from_str::<Value>(line) else {
            skipped += 1;
            continue;
        };
        let (Some(url), Some(title), Some(browser), Some(start), Some(end), Some(key)) = (
            e["url"].as_str(),
            e["title"].as_str(),
            e["browser"].as_str(),
            e["start"].as_i64(),
            e["end"].as_i64(),
            e["id"].as_str(),
        ) else {
            skipped += 1;
            continue;
        };
        if e["private"] == true || end <= start || end - start > 120 || end <= since {
            skipped += 1;
            continue;
        }
        if save_web(
            &tx,
            browser,
            url,
            title,
            start.max(since),
            end,
            "NebulaTrack browser extension",
            &format!("nebula:{key}"),
        )? {
            imported += 1
        } else {
            skipped += 1
        }
    }
    tx.commit().map_err(db::err)?;
    let _ = std::fs::remove_file(processing);
    Ok(json!({"imported":imported,"skipped":skipped}))
}
