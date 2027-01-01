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
               "feeds":db::rows(c,"SELECT id,name,updated,last_error FROM calendar_feeds ORDER BY name",[])?,
               "settings":{"tracking":db::setting(c,"tracking")=="true","source":db::setting(c,"source"),"title_tracking":db::setting(c,"title_tracking")=="true","break_minutes":db::setting(c,"break_minutes"),"idle_seconds":db::setting(c,"idle_seconds"),"daily_focus_goal":db::setting(c,"daily_focus_goal").parse::<i64>().unwrap_or(60),"background_service":db::setting(c,"background_service")=="true","autostart":autostart_enabled()},
               "web_tracking":db::setting(c,"web_tracking")=="true",
        "status":m.status.lock().map(|s|s.clone()).unwrap_or_default()
              })),
        "background_service" => set_background_service(c, p["enabled"].as_bool().unwrap_or(false)),
        "sensor_health" => sensor_health(c, m),
        "backup_export" => backup_export(c),
        "backup_restore" => backup_restore(c, p["text"].as_str().ok_or("Backup file is empty")?),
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
            if let Some(n) = p["daily_focus_goal"].as_i64() {
                if !(15..=480).contains(&n) {
                    return Err("Daily focus goal must be 15–480 minutes".into());
                }
                db::set(c, "daily_focus_goal", &n.to_string())?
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
        "git_scan" => scan_git_projects(c, p["path"].as_str().unwrap_or("~/Projects")),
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
            match integrations::fetch_feed(&url) {
                Ok(text) => integrations::save_feed(c, i, &text),
                Err(e) => {
                    integrations::feed_error(c, i, &e)?;
                    Err(e)
                }
            }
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

fn set_background_service(c: &Connection, enabled: bool) -> Result<Value> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (c, enabled);
        return Err(
            "Background collection currently requires Linux with systemd user services".into(),
        );
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .ok_or("Home directory unavailable")?;
        let unit_dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("systemd/user");
        let unit_path = unit_dir.join("nebulatrack.service");
        if enabled {
            let image = std::env::var_os("APPIMAGE")
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_file())
                .unwrap_or_else(|| home.join("Projects/NebulaTrack/NebulaTrack.AppImage"));
            if !image.is_file() {
                return Err(format!(
                    "Cannot find NebulaTrack AppImage at {}",
                    image.display()
                ));
            }
            let escaped = image
                .to_string_lossy()
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            std::fs::create_dir_all(&unit_dir).map_err(db::err)?;
            let contents = format!("[Unit]\nDescription=NebulaTrack background activity collector\nAfter=default.target\n\n[Service]\nType=simple\nExecStartPre=/usr/bin/sleep 3\nExecStart=\"{escaped}\" --appimage-extract-and-run --background\nRestart=on-failure\nRestartSec=3\n\n[Install]\nWantedBy=default.target\n");
            std::fs::write(&unit_path, contents).map_err(db::err)?;
            db::set(c, "background_service", "true")?;
            let output = std::process::Command::new("systemctl")
                .args(["--user", "daemon-reload"])
                .output()
                .map_err(db::err)?;
            if !output.status.success() {
                db::set(c, "background_service", "false")?;
                return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
            }
            let output = std::process::Command::new("systemctl")
                .args(["--user", "enable", "nebulatrack.service"])
                .output()
                .map_err(db::err)?;
            if !output.status.success() {
                db::set(c, "background_service", "false")?;
                return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
            }
            let output = std::process::Command::new("systemctl")
                .args(["--user", "start", "--no-block", "nebulatrack.service"])
                .output()
                .map_err(db::err)?;
            if !output.status.success() {
                let _ = std::process::Command::new("systemctl")
                    .args(["--user", "disable", "nebulatrack.service"])
                    .status();
                db::set(c, "background_service", "false")?;
                return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
            }
            Ok(
                json!({"enabled":true,"message":"Background collection is starting. NebulaTrack will close in a moment; tracking continues and starts at login."}),
            )
        } else {
            let output = std::process::Command::new("systemctl")
                .args(["--user", "disable", "--now", "nebulatrack.service"])
                .output()
                .map_err(db::err)?;
            if !output.status.success() && unit_path.exists() {
                return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
            }
            let _ = std::fs::remove_file(&unit_path);
            let _ = std::process::Command::new("systemctl")
                .args(["--user", "daemon-reload"])
                .status();
            db::set(c, "background_service", "false")?;
            Ok(
                json!({"enabled":false,"message":"Background collection is off. Foreground collection resumes now."}),
            )
        }
    }
}

fn sensor_health(c: &Connection, m: &Monitor) -> Result<Value> {
    let background = db::setting(c, "background_service") == "true";
    let sensor_age = if background {
        db::setting(c, "sensor_seen")
            .parse::<i64>()
            .ok()
            .map(|seen| db::now().saturating_sub(seen).max(0) as u64)
    } else {
        m.sensor
            .lock()
            .ok()
            .and_then(|s| s.as_ref().map(|(_, at)| at.elapsed().as_secs()))
    };
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let gnome_extension = home
        .join(
            ".local/share/gnome-shell/extensions/nebulatrack-sensor@nebulatrack.org/metadata.json",
        )
        .is_file();
    let activitywatch = std::net::TcpStream::connect_timeout(
        &"127.0.0.1:5600".parse().unwrap(),
        std::time::Duration::from_millis(400),
    )
    .is_ok();
    let x11 = std::env::var_os("DISPLAY").is_some()
        && std::process::Command::new("xprop")
            .arg("-root")
            .arg("_NET_ACTIVE_WINDOW")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    let latest: Option<i64> = c
        .query_row("SELECT max(end) FROM sessions", [], |r| r.get(0))
        .map_err(db::err)?;
    let sessions: i64 = c
        .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
        .map_err(db::err)?;
    let apps: i64 = c
        .query_row("SELECT count(*) FROM applications", [], |r| r.get(0))
        .map_err(db::err)?;
    Ok(
        json!({"tracking":db::setting(c,"tracking")=="true","source":db::setting(c,"source"),"status":m.status.lock().map(|v|v.clone()).unwrap_or_default(),"gnome_extension":gnome_extension,"gnome_sample_age":sensor_age,"activitywatch":activitywatch,"x11":x11,"latest_activity":latest,"sessions":sessions,"apps":apps,"checked_at":db::now()}),
    )
}

const BACKUP_TABLES: &[&str] = &[
    "categories",
    "applications",
    "projects",
    "project_assignments",
    "activity_labels",
    "sessions",
    "gaming_sessions",
    "steam_stats",
    "dashboards",
    "settings",
    "tasks",
    "calendar_events",
    "calendar_feeds",
    "focus_sessions",
    "focus_runs",
    "notices",
    "legacy_imports",
    "web_activity",
];
fn backup_export(c: &Connection) -> Result<Value> {
    let mut tables = serde_json::Map::new();
    let mut rows_total = 0usize;
    for table in BACKUP_TABLES {
        let rows = db::rows(c, &format!("SELECT * FROM {table}"), [])?;
        rows_total += rows.len();
        tables.insert((*table).to_string(), json!(rows));
    }
    let text = serde_json::to_string(
        &json!({"format":"NebulaTrack backup","version":1,"created":db::now(),"tables":tables}),
    )
    .map_err(db::err)?;
    if text.len() > 200 * 1024 * 1024 {
        return Err("Backup exceeds 200 MB. Export a shorter activity range first.".into());
    }
    Ok(json!({"text":text,"rows":rows_total}))
}
fn backup_restore(c: &Connection, text: &str) -> Result<Value> {
    if text.len() > 200 * 1024 * 1024 {
        return Err("Backup exceeds 200 MB".into());
    }
    let backup: Value = serde_json::from_str(text).map_err(db::err)?;
    if backup["format"] != "NebulaTrack backup" || backup["version"] != 1 {
        return Err("This is not a supported NebulaTrack backup".into());
    }
    let tables = backup["tables"]
        .as_object()
        .ok_or("Backup tables are missing")?;
    for table in BACKUP_TABLES {
        if !tables.get(*table).and_then(Value::as_array).is_some() {
            return Err(format!("Backup is missing {table}"));
        }
    }
    let tx = c.unchecked_transaction().map_err(db::err)?;
    for table in BACKUP_TABLES.iter().rev() {
        tx.execute(&format!("DELETE FROM {table}"), [])
            .map_err(db::err)?;
    }
    let mut restored = 0usize;
    for table in BACKUP_TABLES {
        let mut info = tx
            .prepare(&format!("PRAGMA table_info({table})"))
            .map_err(db::err)?;
        let columns = info
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(db::err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db::err)?;
        drop(info);
        for row in tables[*table].as_array().unwrap() {
            let object = row.as_object().ok_or("Backup contains an invalid record")?;
            if object.len() != columns.len() || columns.iter().any(|k| !object.contains_key(k)) {
                return Err(format!("Backup columns do not match {table}"));
            }
            let names = columns.join(",");
            let marks = (1..=columns.len())
                .map(|n| format!("?{n}"))
                .collect::<Vec<_>>()
                .join(",");
            let values = columns
                .iter()
                .map(|key| match &object[key] {
                    Value::Null => rusqlite::types::Value::Null,
                    Value::Bool(v) => rusqlite::types::Value::Integer(i64::from(*v)),
                    Value::Number(v) => v
                        .as_i64()
                        .map(rusqlite::types::Value::Integer)
                        .or_else(|| v.as_f64().map(rusqlite::types::Value::Real))
                        .unwrap_or(rusqlite::types::Value::Null),
                    Value::String(v) => rusqlite::types::Value::Text(v.clone()),
                    other => rusqlite::types::Value::Text(other.to_string()),
                })
                .collect::<Vec<_>>();
            tx.execute(
                &format!("INSERT INTO {table}({names}) VALUES({marks})"),
                rusqlite::params_from_iter(values),
            )
            .map_err(db::err)?;
            restored += 1;
        }
    }
    tx.commit().map_err(db::err)?;
    Ok(json!({"restored":restored}))
}

fn scan_git_projects(c: &Connection, raw_path: &str) -> Result<Value> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .ok_or("Home directory unavailable")?;
    let expanded = if raw_path == "~" {
        home.clone()
    } else if let Some(rest) = raw_path.strip_prefix("~/") {
        home.join(rest)
    } else {
        std::path::PathBuf::from(raw_path)
    };
    let root = expanded.canonicalize().map_err(db::err)?;
    if !root.is_dir() {
        return Err("Choose a folder to scan".into());
    }
    let mut queue = std::collections::VecDeque::from([(root, 0usize)]);
    let mut found = Vec::new();
    while let Some((dir, depth)) = queue.pop_front() {
        if dir.join(".git").exists() {
            found.push(dir);
            continue;
        }
        if depth >= 5 || found.len() >= 500 {
            continue;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(v) => v,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|v| v.to_str()) else {
                continue;
            };
            if name.starts_with('.')
                || matches!(
                    name,
                    "node_modules" | "target" | "vendor" | "build" | "dist"
                )
            {
                continue;
            }
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                queue.push_back((path, depth + 1));
            }
        }
    }
    let mut added = 0;
    for path in &found {
        let full = path.to_string_lossy().to_string();
        let exists: bool = c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE repo_path=?1)",
                params![full],
                |r| r.get(0),
            )
            .map_err(db::err)?;
        if exists {
            continue;
        }
        let base = path
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("Git project");
        let mut name = base.to_string();
        let mut suffix = path
            .parent()
            .and_then(|v| v.file_name())
            .and_then(|v| v.to_str())
            .unwrap_or("workspace")
            .to_string();
        while c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE name=?1)",
                params![name],
                |r| r.get::<_, bool>(0),
            )
            .map_err(db::err)?
        {
            name = format!("{base} ({suffix})");
            suffix.push('_');
        }
        c.execute(
            "INSERT INTO projects(name,description,repo_path) VALUES(?1,'Git repository',?2)",
            params![name, full],
        )
        .map_err(db::err)?;
        added += 1;
    }
    Ok(json!({"found":found.len(),"added":added}))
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
                "[Desktop Entry]\nType=Application\nName=NebulaTrack\nComment=Local activity and time management\nExec=\"{exe}\" --appimage-extract-and-run\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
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
