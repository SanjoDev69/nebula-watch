use crate::{
    analytics::{self, Filter},
    db::{self, Result},
    integrations,
    tracking::Monitor,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
fn string(p: &Value, k: &str) -> Result<String> {
    let s = p[k].as_str().unwrap_or("").trim();
    if s.is_empty() || s.len() > 500 {
        return Err(format!("Enter a valid {k}"));
    }
    Ok(s.to_string())
}
fn id(p: &Value, k: &str) -> Result<i64> {
    p[k].as_i64()
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("Invalid {k}"))
}
fn opt(p: &Value, k: &str) -> Option<i64> {
    p[k].as_i64().filter(|n| *n > 0)
}
fn changed(n: usize) -> Value {
    json!({"changed":n})
}
pub fn action(c: &Connection, m: &Monitor, op: &str, p: Value) -> Result<Value> {
    match op {
        "bootstrap" => Ok(json!({
               "apps":db::rows(c,"SELECT a.*,c.name category FROM applications a LEFT JOIN categories c ON c.id=a.category_id ORDER BY a.name",[])?,
               "categories":db::rows(c,"SELECT * FROM categories ORDER BY name",[])?,
               "projects":db::rows(c,"SELECT * FROM projects ORDER BY name",[])?,
               "assignments":db::rows(c,"SELECT * FROM project_assignments",[])?,
               "labels":db::rows(c,"SELECT * FROM activity_labels ORDER BY id",[])?,
               "tasks":db::rows(c,"SELECT * FROM tasks ORDER BY done, due IS NULL,due",[])?,
               "events":db::rows(c,"SELECT * FROM calendar_events ORDER BY start",[])?,
               "focus":db::rows(c,"SELECT * FROM focus_sessions ORDER BY start DESC LIMIT 100",[])?,
               "run":db::rows(c,"SELECT * FROM focus_runs WHERE finished=0 ORDER BY id DESC LIMIT 1",[])?,
               "notices":db::rows(c,"SELECT * FROM notices ORDER BY created DESC LIMIT 100",[])?,
               "dashboards":db::rows(c,"SELECT * FROM dashboards ORDER BY name",[])?,
               "steam":db::rows(c,"SELECT * FROM steam_stats ORDER BY minutes DESC",[])?,
               "feeds":db::rows(c,"SELECT id,name,updated FROM calendar_feeds ORDER BY name",[])?,
               "settings":{"tracking":db::setting(c,"tracking")=="true","source":db::setting(c,"source"),"title_tracking":db::setting(c,"title_tracking")=="true","break_minutes":db::setting(c,"break_minutes"),"idle_seconds":db::setting(c,"idle_seconds"),"autostart":autostart_enabled()},
               "web_tracking":db::setting(c,"web_tracking")=="true",
        "status":m.status.lock().map(|s|s.clone()).unwrap_or_default()
              })),
        "web_overview" => {
            let start = p["start"].as_i64().unwrap_or(0);
            let end = p["end"].as_i64().unwrap_or(db::now() + 1);
            if start < 0 || end <= start {
                return Err("Invalid date range".into());
            }
            let search = p["search"]
                .as_str()
                .unwrap_or("")
                .replace('%', "")
                .replace('_', "");
            Ok(json!({
              "totals":db::rows(c,"SELECT count(*) visits,count(DISTINCT domain) domains,count(DISTINCT url) pages,coalesce(sum(seconds),0) seconds FROM web_activity WHERE end>?1 AND start<?2",params![start,end])?.first().cloned().unwrap_or(Value::Null),
              "domains":db::rows(c,"SELECT domain,count(*) visits,count(DISTINCT url) pages,coalesce(sum(seconds),0) seconds FROM web_activity WHERE end>?1 AND start<?2 GROUP BY domain ORDER BY seconds DESC,visits DESC LIMIT 100",params![start,end])?,
              "pages":db::rows(c,"SELECT url,domain,title,count(*) visits,coalesce(sum(seconds),0) seconds,max(start) last_visit FROM web_activity WHERE end>?1 AND start<?2 AND (url LIKE ?3 OR title LIKE ?3) GROUP BY url,domain,title ORDER BY last_visit DESC LIMIT 500",params![start,end,format!("%{}%",search)])?,
              "recent":db::rows(c,"SELECT * FROM web_activity WHERE end>?1 AND start<?2 ORDER BY start DESC LIMIT 100",params![start,end])?
            }))
        }
        "web_import" => integrations::import_web(c, p["since"].as_i64().unwrap_or(0)),
        "overview" => {
            let f: Filter = serde_json::from_value(p).map_err(db::err)?;
            analytics::overview(c, &f)
        }
        "settings" => {
            if let Some(enabled) = p["autostart"].as_bool() {
                set_autostart(enabled)?;
                db::set(c, "autostart", if enabled { "true" } else { "false" })?;
            }
            if let Some(web) = p["web_tracking"].as_bool() {
                if web && db::setting(c, "web_tracking") != "true" {
                    db::set(c, "web_tracking_since", &db::now().to_string())?;
                }
                db::set(c, "web_tracking", if web { "true" } else { "false" })?;
            }
            for key in ["tracking", "title_tracking"] {
                if let Some(v) = p[key].as_bool() {
                    db::set(c, key, if v { "true" } else { "false" })?
                }
            }
            if let Some(s) = p["source"].as_str() {
                if !["auto", "gnome", "activitywatch", "x11"].contains(&s) {
                    return Err("Invalid source".into());
                }
                db::set(c, "source", s)?
            }
            if let Some(n) = p["break_minutes"].as_i64() {
                if !(15..=240).contains(&n) {
                    return Err("Break interval must be 15–240 minutes".into());
                }
                db::set(c, "break_minutes", &n.to_string())?
            }
            Ok(changed(1))
        }
        "category_add" => {
            let name = string(&p, "name")?;
            let color = string(&p, "color")?;
            if !regex::Regex::new("^#[0-9a-fA-F]{6}$")
                .unwrap()
                .is_match(&color)
            {
                return Err("Invalid color".into());
            }
            c.execute(
                "INSERT INTO categories(name,color) VALUES(?1,?2)",
                params![name, color],
            )
            .map_err(db::err)?;
            Ok(json!({"id":c.last_insert_rowid()}))
        }
        "app_update" => {
            let app = id(&p, "id")?;
            let cat = opt(&p, "category_id");
            let excluded = p["excluded"].as_bool().unwrap_or(false);
            c.execute(
                "UPDATE applications SET category_id=?1,excluded=?2 WHERE id=?3",
                params![cat, excluded, app],
            )
            .map_err(db::err)?;
            if p["apply_history"] == true {
                c.execute(
                    "UPDATE sessions SET category_id=?1 WHERE app_id=?2",
                    params![cat, app],
                )
                .map_err(db::err)?;
            }
            Ok(changed(1))
        }
        "project_save" => {
            let name = string(&p, "name")?;
            let color = p["color"].as_str().unwrap_or("#9275ff");
            let desc = p["description"].as_str().unwrap_or("");
            if let Some(i) = opt(&p, "id") {
                c.execute(
                    "UPDATE projects SET name=?1,color=?2,description=?3 WHERE id=?4",
                    params![name, color, desc, i],
                )
                .map_err(db::err)?;
            } else {
                c.execute(
                    "INSERT INTO projects(name,color,description) VALUES(?1,?2,?3)",
                    params![name, color, desc],
                )
                .map_err(db::err)?;
            }
            Ok(json!({"id":opt(&p,"id").unwrap_or_else(||c.last_insert_rowid())}))
        }
        "project_assign" => {
            let app = id(&p, "app_id")?;
            let project = id(&p, "project_id")?;
            let n = if p["assigned"] == true {
                c.execute(
                    "INSERT OR IGNORE INTO project_assignments(app_id,project_id) VALUES(?1,?2)",
                    params![app, project],
                )
            } else {
                c.execute(
                    "DELETE FROM project_assignments WHERE app_id=?1 AND project_id=?2",
                    params![app, project],
                )
            }
            .map_err(db::err)?;
            Ok(changed(n))
        }
        "session_get" => {
            let r=db::rows(c,"SELECT s.*,a.name FROM sessions s JOIN applications a ON a.id=s.app_id WHERE s.id=?1",params![id(&p,"id")?])?;
            r.into_iter().next().ok_or("Session not found".into())
        }
        "session_edit" => {
            let i = id(&p, "id")?;
            let start = p["start"].as_i64().ok_or("Invalid start")?;
            let end = p["end"].as_i64().ok_or("Invalid end")?;
            let active = p["active"].as_i64().ok_or("Invalid active time")?;
            if start < 0 || end <= start || active < 0 || active > end - start {
                return Err("Invalid session duration".into());
            }
            c.execute("UPDATE sessions SET start=?1,end=?2,active=?3,idle=?4,category_id=?5,project_id=?6,label_id=?7,title=?9 WHERE id=?8",
     params![start,end,active,end-start-active,opt(&p,"category_id"),opt(&p,"project_id"),opt(&p,"label_id"),i,p["title"].as_str().unwrap_or("").chars().take(512).collect::<String>()]).map_err(db::err)?;
            Ok(changed(1))
        }
        "sessions" => {
            let start = p["start"].as_i64().unwrap_or(0);
            let end = p["end"].as_i64().unwrap_or(db::now() + 1);
            let search = p["search"]
                .as_str()
                .unwrap_or("")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let sort = match p["sort"].as_str().unwrap_or("newest") {
                "longest" => "s.active DESC",
                "name" => "a.name COLLATE NOCASE",
                "oldest" => "s.start ASC",
                _ => "s.start DESC",
            };
            let sql=format!("SELECT s.*,a.name,coalesce(c.name,'Other') category FROM sessions s JOIN applications a ON a.id=s.app_id LEFT JOIN categories c ON c.id=s.category_id WHERE s.end>?1 AND s.start<?2 AND (a.name LIKE ?3 ESCAPE '\\' OR s.title LIKE ?3 ESCAPE '\\') AND (?4 IS NULL OR s.app_id=?4) AND (?5 IS NULL OR s.project_id=?5) AND (?6 IS NULL OR s.category_id=?6) ORDER BY {sort} LIMIT 200 OFFSET ?7");
            Ok(json!(db::rows(
                c,
                &sql,
                params![
                    start,
                    end,
                    format!("%{search}%"),
                    opt(&p, "app"),
                    opt(&p, "project"),
                    opt(&p, "category"),
                    p["offset"].as_i64().unwrap_or(0).max(0)
                ]
            )?))
        }
        "task_save" => {
            let title = string(&p, "title")?;
            let notes = p["notes"].as_str().unwrap_or("");
            let priority = match p["priority"].as_str() {
                Some("High") => "High",
                Some("Low") => "Low",
                _ => "Normal",
            };
            let due = p["due"].as_i64();
            let project = opt(&p, "project_id");
            let done = p["done"].as_bool().unwrap_or(false);
            if let Some(i) = opt(&p, "id") {
                c.execute("UPDATE tasks SET title=?1,notes=?2,due=?3,priority=?4,done=?5,project_id=?6 WHERE id=?7",params![title,notes,due,priority,done,project,i]).map_err(db::err)?;
            } else {
                c.execute("INSERT INTO tasks(title,notes,due,priority,done,project_id) VALUES(?1,?2,?3,?4,?5,?6)",params![title,notes,due,priority,done,project]).map_err(db::err)?;
            }
            Ok(changed(1))
        }
        "event_save" => {
            let title = string(&p, "title")?;
            let start = p["start"].as_i64().ok_or("Invalid start")?;
            let end = p["end"].as_i64().ok_or("Invalid end")?;
            if end <= start || start < 0 {
                return Err("End must follow start".into());
            }
            let reminder = p["reminder"].as_i64();
            let notes = p["notes"].as_str().unwrap_or("");
            if let Some(i) = opt(&p, "id") {
                c.execute("UPDATE calendar_events SET title=?1,start=?2,end=?3,notes=?4,reminder=?5,notified=0 WHERE id=?6",params![title,start,end,notes,reminder,i]).map_err(db::err)?;
            } else {
                c.execute("INSERT INTO calendar_events(title,start,end,notes,reminder) VALUES(?1,?2,?3,?4,?5)",params![title,start,end,notes,reminder]).map_err(db::err)?;
            }
            Ok(changed(1))
        }
        "events_batch" => {
            let items = p["items"].as_array().ok_or("Invalid blocks")?;
            if items.len() > 500 {
                return Err("Too many blocks".into());
            }
            let tx = c.unchecked_transaction().map_err(db::err)?;
            for item in items {
                let title = string(item, "title")?;
                let start = item["start"].as_i64().ok_or("Invalid start")?;
                let end = item["end"].as_i64().ok_or("Invalid end")?;
                if start < 0 || end <= start {
                    return Err("Invalid time block".into());
                }
                let overlap: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM calendar_events WHERE start<?2 AND end>?1)",
                        params![start, end],
                        |r| r.get(0),
                    )
                    .map_err(db::err)?;
                if overlap {
                    return Err(format!("Time block overlaps an event: {title}"));
                }
                tx.execute(
                    "INSERT INTO calendar_events(title,start,end) VALUES(?1,?2,?3)",
                    params![title, start, end],
                )
                .map_err(db::err)?;
            }
            tx.commit().map_err(db::err)?;
            Ok(changed(items.len()))
        }
        "focus_start" => {
            let title = p["title"].as_str().unwrap_or("Focus");
            let mins = p["minutes"].as_i64().unwrap_or(25);
            if !(1..=240).contains(&mins) {
                return Err("Invalid duration".into());
            }
            let running: bool = c
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM focus_runs WHERE finished=0)",
                    [],
                    |r| r.get(0),
                )
                .map_err(db::err)?;
            if running {
                return Err("A focus session is already running".into());
            }
            let t = db::now();
            c.execute(
                "INSERT INTO focus_runs(start,planned_end,title) VALUES(?1,?2,?3)",
                params![t, t + mins * 60, title],
            )
            .map_err(db::err)?;
            Ok(changed(1))
        }
        "focus_stop" => {
            finish_focus(c, false)?;
            Ok(changed(1))
        }
        "delete" => {
            let table = match p["table"].as_str() {
                Some("tasks") => "tasks",
                Some("events") => "calendar_events",
                Some("projects") => "projects",
                Some("sessions") => "sessions",
                Some("dashboards") => "dashboards",
                _ => return Err("Invalid table".into()),
            };
            let sql = format!("DELETE FROM {table} WHERE id=?1");
            Ok(changed(
                c.execute(&sql, params![id(&p, "id")?]).map_err(db::err)?,
            ))
        }
        "delete_history" => {
            let start = p["start"].as_i64().unwrap_or(0);
            let end = p["end"].as_i64().unwrap_or(db::now() + 1);
            if end <= start {
                return Err("Invalid range".into());
            }
            Ok(changed(
                c.execute(
                    "DELETE FROM sessions WHERE start>=?1 AND end<=?2",
                    params![start, end],
                )
                .map_err(db::err)?,
            ))
        }
        "dashboard_save" => {
            let name = string(&p, "name")?;
            let config = &p["config"];
            if !config["widgets"].is_array() {
                return Err("Invalid dashboard".into());
            }
            let text = serde_json::to_string(config).map_err(db::err)?;
            if text.len() > 100_000 {
                return Err("Dashboard too large".into());
            }
            if let Some(i) = opt(&p, "id") {
                c.execute(
                    "UPDATE dashboards SET name=?1,config=?2 WHERE id=?3",
                    params![name, text, i],
                )
                .map_err(db::err)?;
            } else {
                c.execute(
                    "INSERT INTO dashboards(name,config) VALUES(?1,?2)",
                    params![name, text],
                )
                .map_err(db::err)?;
            }
            Ok(changed(1))
        }
        "notice_read" => {
            c.execute("UPDATE notices SET read=1", [])
                .map_err(db::err)?;
            Ok(changed(1))
        }
        "feeds" => Ok(json!(db::rows(
            c,
            "SELECT id,name,updated FROM calendar_feeds ORDER BY name",
            []
        )?)),
        "feed_add" => {
            let name = string(&p, "name")?;
            let url = p["url"].as_str().ok_or("URL required")?;
            let text = integrations::fetch_feed(url)?;
            c.execute(
                "INSERT INTO calendar_feeds(name,url) VALUES(?1,?2)",
                params![name, url],
            )
            .map_err(db::err)?;
            integrations::save_feed(c, c.last_insert_rowid(), &text)
        }
        "feed_sync" => {
            let i = id(&p, "id")?;
            let url: String = c
                .query_row(
                    "SELECT url FROM calendar_feeds WHERE id=?1",
                    params![i],
                    |r| r.get(0),
                )
                .map_err(db::err)?;
            integrations::save_feed(c, i, &integrations::fetch_feed(&url)?)
        }
        "feed_delete" => Ok(changed(
            c.execute(
                "DELETE FROM calendar_feeds WHERE id=?1",
                params![id(&p, "id")?],
            )
            .map_err(db::err)?,
        )),
        "import_legacy" => {
            let bytes: Vec<u8> = serde_json::from_value(p["bytes"].clone()).map_err(db::err)?;
            integrations::legacy(c, bytes)
        }
        "steam" => integrations::steam(c),
        "import_aw" => integrations::import_aw(c),
        "document" => {
            let bytes: Vec<u8> = serde_json::from_value(p["bytes"].clone()).map_err(db::err)?;
            Ok(json!({"text":integrations::document(bytes,&string(&p,"name")?)?}))
        }
        "timetable" => Ok(
            json!({"blocks":integrations::timetable(c,p["text"].as_str().unwrap_or(""),p["week"].as_i64().ok_or("Invalid week")?)?}),
        ),
        "import_ics" => integrations::import_ics(c, p["text"].as_str().unwrap_or("")),
        "export_ics" => Ok(json!({"text":integrations::export_ics(c)?})),
        _ => Err("Unknown operation".into()),
    }
}

#[cfg(target_os = "linux")]
fn autostart_path() -> Result<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .ok_or("Could not find your user config folder")?;
    Ok(base.join("autostart").join("nebulatrack.desktop"))
}

pub fn autostart_enabled() -> bool {
    #[cfg(target_os = "linux")]
    {
        return autostart_path().map(|p| p.is_file()).unwrap_or(false);
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

pub fn set_autostart(enabled: bool) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        let path = autostart_path()?;
        if enabled {
            let exe = std::env::var_os("APPIMAGE")
                .map(std::path::PathBuf::from)
                .map(Ok)
                .unwrap_or_else(|| std::env::current_exe())
                .map_err(db::err)?;
            let exe = exe
                .to_string_lossy()
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            let parent = path.parent().ok_or("Invalid autostart path")?;
            std::fs::create_dir_all(parent).map_err(db::err)?;
            let contents = format!(
                "[Desktop Entry]\nType=Application\nName=NebulaTrack\nComment=Local activity and time management\nExec=\"{exe}\"\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
            );
            std::fs::write(path, contents).map_err(db::err)?;
        } else if path.exists() {
            std::fs::remove_file(path).map_err(db::err)?;
        }
        return Ok(());
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = enabled;
        Err("Automatic launch is currently supported on Linux. This can be enabled in a later platform build.".into())
    }
}
fn finish_focus(c: &Connection, automatic: bool) -> Result<()> {
    let run:Option<(i64,i64,i64,String)>=c.query_row("SELECT id,start,planned_end,title FROM focus_runs WHERE finished=0 ORDER BY id DESC LIMIT 1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(db::err)?;
    if let Some((id, start, end, title)) = run {
        let t = db::now().min(end).max(start);
        let tx = c.unchecked_transaction().map_err(db::err)?;
        tx.execute(
            "UPDATE focus_runs SET finished=1 WHERE id=?1 AND finished=0",
            params![id],
        )
        .map_err(db::err)?;
        if t > start {
            tx.execute(
                "INSERT INTO focus_sessions(start,end,title,seconds) VALUES(?1,?2,?3,?4)",
                params![start, t, title, t - start],
            )
            .map_err(db::err)?;
        }
        if automatic {
            notice(&tx, "Focus session complete", &format!("focus:{id}"))?;
        }
        tx.commit().map_err(db::err)?;
    }
    Ok(())
}
pub fn notice(c: &Connection, msg: &str, key: &str) -> Result<()> {
    let n = c
        .execute(
            "INSERT OR IGNORE INTO notices(message,created,dedup) VALUES(?1,?2,?3)",
            params![msg, db::now(), key],
        )
        .map_err(db::err)?;
    if n > 0 && cfg!(target_os = "linux") {
        let _ = std::process::Command::new("notify-send")
            .args(["NebulaTrack", msg])
            .spawn();
    }
    Ok(())
}
pub fn tick(c: &Connection) -> Result<()> {
    let t = db::now();
    let events=db::rows(c,"SELECT id,title FROM calendar_events WHERE notified=0 AND reminder IS NOT NULL AND reminder<=?1 AND end>?1",params![t])?;
    for e in events {
        let id = e["id"].as_i64().unwrap_or(0);
        notice(
            c,
            &format!("Calendar reminder: {}", e["title"].as_str().unwrap_or("")),
            &format!("event:{id}"),
        )?;
        c.execute(
            "UPDATE calendar_events SET notified=1 WHERE id=?1",
            params![id],
        )
        .map_err(db::err)?;
    }
    let tasks = db::rows(
        c,
        "SELECT id,title FROM tasks WHERE done=0 AND due IS NOT NULL AND due<=?1",
        params![t],
    )?;
    for task in tasks {
        notice(
            c,
            &format!("Task due: {}", task["title"].as_str().unwrap_or("")),
            &format!("task:{}", task["id"].as_i64().unwrap_or(0)),
        )?;
    }
    let finished: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM focus_runs WHERE finished=0 AND planned_end<=?1)",
            params![t],
            |r| r.get(0),
        )
        .map_err(db::err)?;
    if finished {
        finish_focus(c, true)?
    }
    Ok(())
}
