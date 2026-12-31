use crate::db::{self, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use std::{
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
pub type Shared = Arc<Mutex<Connection>>;
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Sample {
    pub name: String,
    pub pid: Option<i64>,
    pub executable: Option<String>,
    pub title: Option<String>,
    #[serde(default)]
    pub idle: bool,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub idle_known: bool,
}
pub struct Monitor {
    pub status: Mutex<String>,
    pub sensor: Mutex<Option<(Sample, Instant)>>,
    pub stop: AtomicBool,
    pub private_pause: AtomicBool,
}
impl Monitor {
    pub fn new() -> Self {
        Self {
            status: Mutex::new("Waiting for a sensor".into()),
            sensor: Mutex::new(None),
            stop: AtomicBool::new(false),
            private_pause: AtomicBool::new(false),
        }
    }
    fn status(&self, s: &str) {
        if let Ok(mut v) = self.status.lock() {
            *v = s.into()
        }
    }
}
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(512).collect()
}
fn private(s: &str) -> bool {
    let s = s.to_lowercase().replace(['-', '_'], " ");
    [
        "incognito",
        "private browsing",
        "private window",
        "inprivate",
        "tor browser",
        "torbrowser",
        "firefox private",
        "private tab",
    ]
    .iter()
    .any(|v| s.contains(v))
}
fn is_private(s: &Sample) -> bool {
    s.private
        || private(&s.name)
        || private(s.executable.as_deref().unwrap_or(""))
        || private(s.title.as_deref().unwrap_or(""))
}
fn exe_for(pid: Option<i64>) -> Option<String> {
    let p = std::fs::read_link(format!("/proc/{}/exe", pid?)).ok()?;
    p.file_name().map(|s| s.to_string_lossy().into_owned())
}
fn process_cwd(pid: Option<i64>) -> Option<std::path::PathBuf> {
    std::fs::read_link(format!("/proc/{}/cwd", pid?))
        .ok()?
        .canonicalize()
        .ok()
}
fn repository_project(c: &Connection, pid: Option<i64>) -> Result<Option<i64>> {
    let Some(cwd) = process_cwd(pid) else {
        return Ok(None);
    };
    let mut stmt = c
        .prepare("SELECT id,repo_path FROM projects WHERE repo_path IS NOT NULL")
        .map_err(db::err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(db::err)?;
    let mut best = None;
    for row in rows {
        let (id, path) = row.map_err(db::err)?;
        if cwd.starts_with(&path)
            && best
                .as_ref()
                .map(|(_, len)| path.len() > *len)
                .unwrap_or(true)
        {
            best = Some((id, path.len()));
        }
    }
    Ok(best.map(|(id, _)| id))
}
fn steam_install_dirs() -> &'static Vec<(std::path::PathBuf, String)> {
    static DIRS: std::sync::OnceLock<Vec<(std::path::PathBuf, String)>> =
        std::sync::OnceLock::new();
    DIRS.get_or_init(|| {
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
            return Vec::new();
        };
        let roots = [
            home.join(".local/share/Steam"),
            home.join(".steam/steam"),
            home.join(".steam/root"),
        ];
        let Some(root) = roots.into_iter().find(|p| p.join("steamapps").is_dir()) else {
            return Vec::new();
        };
        let mut libraries = vec![root.clone()];
        if let Ok(text) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for line in text.lines() {
                let parts = line.split('"').collect::<Vec<_>>();
                if parts.len() >= 4 && parts[1] == "path" {
                    libraries.push(std::path::PathBuf::from(parts[3]));
                }
            }
        }
        let mut out = Vec::new();
        for library in libraries {
            let common = library.join("steamapps/common");
            let Ok(entries) = std::fs::read_dir(library.join("steamapps")) else {
                continue;
            };
            for entry in entries.flatten() {
                let file = entry.file_name().to_string_lossy().to_string();
                if !file.starts_with("appmanifest_") || !file.ends_with(".acf") {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(entry.path()) else {
                    continue;
                };
                let mut name = None;
                let mut install = None;
                for line in text.lines() {
                    let parts = line.split('"').collect::<Vec<_>>();
                    if parts.len() >= 4 {
                        if parts[1] == "name" {
                            name = Some(parts[3].to_string());
                        }
                        if parts[1] == "installdir" {
                            install = Some(parts[3].to_string());
                        }
                    }
                }
                if let (Some(name), Some(install)) = (name, install) {
                    let path = common
                        .join(&install)
                        .canonicalize()
                        .unwrap_or_else(|_| common.join(&install));
                    out.push((path, name));
                }
            }
        }
        out
    })
}
fn steam_process_game(pid: Option<i64>) -> Option<String> {
    let exe = std::fs::read_link(format!("/proc/{}/exe", pid?))
        .ok()?
        .canonicalize()
        .ok()?;
    steam_install_dirs()
        .iter()
        .find(|(dir, _)| exe.starts_with(dir))
        .map(|(_, name)| name.clone())
}

fn steam_game_title(c: &Connection, name: &str, executable: &str, title: &str) -> Option<String> {
    let title = clean(title);
    if title.is_empty() {
        return None;
    }
    let app = name.to_lowercase();
    let exe = executable.to_lowercase();
    let steam_game_window = app.contains("steam_app_") || exe.contains("steam_app_");
    if steam_game_window {
        let app_id = [app.as_str(), exe.as_str()].iter().find_map(|value| {
            value.split("steam_app_").nth(1).and_then(|tail| {
                tail.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<i64>()
                    .ok()
            })
        });
        if let Some(app_id) = app_id {
            if let Ok(name) = c.query_row(
                "SELECT title FROM steam_stats WHERE steam_id=?1",
                params![app_id.to_string()],
                |r| r.get::<_, String>(0),
            ) {
                return Some(name);
            }
        }
    }
    let steam_client = ["steam", "steamwebhelper", "steam.exe"]
        .iter()
        .any(|client| app == *client || exe == *client || exe.ends_with(&format!("/{client}")));
    let steam_ui_title = [
        "steam",
        "library",
        "store",
        "community",
        "downloads",
        "friends & chat",
        "settings",
        "news",
        "workshop",
        "big picture mode",
    ]
    .iter()
    .any(|ui| title.to_lowercase() == *ui);
    (steam_game_window || (steam_client && !steam_ui_title)).then_some(title)
}
#[cfg(unix)]
pub fn sensor_socket(m: Arc<Monitor>) {
    use std::{
        io::Read,
        os::unix::{
            fs::{FileTypeExt, PermissionsExt},
            net::UnixListener,
        },
    };
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else {
        return;
    };
    let path = std::path::PathBuf::from(dir).join("nebulatrack-sensor.sock");
    if path.exists() {
        if !std::fs::symlink_metadata(&path)
            .map(|m| m.file_type().is_socket())
            .unwrap_or(false)
        {
            return;
        }
        if std::os::unix::net::UnixStream::connect(&path).is_ok() {
            return;
        }
        let _ = std::fs::remove_file(&path);
    }
    let Ok(listener) = UnixListener::bind(&path) else {
        return;
    };
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    let _ = listener.set_nonblocking(true);
    thread::spawn(move || {
        while !m.stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                    let mut buf = String::new();
                    let _ = stream.take(8193).read_to_string(&mut buf);
                    if buf.len() <= 8192 {
                        if let Ok(s) = serde_json::from_str::<Sample>(&buf) {
                            if let Ok(mut v) = m.sensor.lock() {
                                *v = Some((s, Instant::now()))
                            }
                        }
                    }
                }
                Err(_) => thread::sleep(Duration::from_millis(150)),
            }
        }
        let _ = std::fs::remove_file(path);
    });
}
#[cfg(not(unix))]
pub fn sensor_socket(_: Arc<Monitor>) {}
fn command(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
fn x11() -> Option<Sample> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").unwrap_or_default() == "wayland"
        || std::env::var_os("DISPLAY").is_none()
    {
        return None;
    }
    let root = command("xprop", &["-root", "_NET_ACTIVE_WINDOW"])?;
    let id = root.split_whitespace().last()?;
    if id == "0x0" {
        return None;
    }
    let props = command(
        "xprop",
        &["-id", id, "_NET_WM_PID", "WM_CLASS", "_NET_WM_NAME"],
    )?;
    let line = |key: &str| {
        props
            .lines()
            .find(|l| l.starts_with(key))
            .unwrap_or("")
            .to_string()
    };
    let pid = line("_NET_WM_PID")
        .split_whitespace()
        .last()
        .and_then(|s| s.parse::<i64>().ok());
    let class = line("WM_CLASS")
        .split('"')
        .nth(1)
        .unwrap_or("Unknown")
        .to_string();
    let title = line("_NET_WM_NAME")
        .split('"')
        .nth(1)
        .unwrap_or("")
        .to_string();
    let idle_ms = command("xprintidle", &[]).and_then(|s| s.parse::<u64>().ok());
    let idle = idle_ms.map(|n| n >= 300_000).unwrap_or(false);
    Some(Sample {
        name: class,
        pid,
        executable: exe_for(pid),
        title: Some(title),
        idle,
        private: false,
        idle_known: idle_ms.is_some(),
    })
}
fn aw() -> Option<Sample> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_millis(800))
        .build();
    let buckets: serde_json::Value = agent
        .get("http://127.0.0.1:5600/api/0/buckets")
        .call()
        .ok()?
        .into_json()
        .ok()?;
    let obj = buckets.as_object()?;
    let window = obj
        .iter()
        .find(|(k, v)| k.starts_with("aw-watcher-window") || v["type"] == "currentwindow")?
        .0;
    // Bucket identifiers are encoded before being inserted into the URL.
    if !window
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
    {
        return None;
    }
    let events: serde_json::Value = agent
        .get(&format!(
            "http://127.0.0.1:5600/api/0/buckets/{window}/events?limit=1"
        ))
        .call()
        .ok()?
        .into_json()
        .ok()?;
    let event = events.as_array()?.first()?;
    let stamp = chrono::DateTime::parse_from_rfc3339(event["timestamp"].as_str()?)
        .ok()?
        .timestamp();
    let duration = event["duration"].as_f64().unwrap_or(0.0).max(0.0) as i64;
    if db::now() - (stamp + duration) > 15 || stamp > db::now() + 5 {
        return None;
    }
    let data = &event["data"];
    let mut idle = false;
    let mut idle_known = false;
    if let Some((key, _)) = obj
        .iter()
        .find(|(k, v)| k.starts_with("aw-watcher-afk") || v["type"] == "afkstatus")
    {
        if key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
        {
            if let Ok(r) = agent
                .get(&format!(
                    "http://127.0.0.1:5600/api/0/buckets/{key}/events?limit=1"
                ))
                .call()
            {
                if let Ok(v) = r.into_json::<serde_json::Value>() {
                    idle_known = v[0]["data"]["status"].is_string();
                    idle = v[0]["data"]["status"] == "afk"
                }
            }
        }
    }
    Some(Sample {
        name: data["app"].as_str()?.to_string(),
        pid: None,
        executable: None,
        title: data["title"].as_str().map(str::to_string),
        idle,
        private: false,
        idle_known,
    })
}
fn record(
    c: &Connection,
    s: &Sample,
    source: &str,
    start: i64,
    end: i64,
    titles: bool,
    last: &mut Option<(String, i64)>,
) -> Result<()> {
    let sampled_name = clean(&s.name);
    let fallback = exe_for(s.pid);
    let executable = clean(
        s.executable
            .as_deref()
            .or(fallback.as_deref())
            .unwrap_or(""),
    );
    let steam_game = steam_process_game(s.pid).or_else(|| {
        steam_game_title(
            c,
            &sampled_name,
            &executable,
            s.title.as_deref().unwrap_or(""),
        )
    });
    let name = steam_game.as_deref().unwrap_or(&sampled_name).to_string();
    if name.is_empty()
        || s.private
        || private(&name)
        || private(s.executable.as_deref().unwrap_or(""))
        || private(s.title.as_deref().unwrap_or(""))
    {
        *last = None;
        return Ok(());
    }
    let identity = if steam_game.is_some() {
        format!("steam-game:{}", name.to_lowercase())
    } else if executable.is_empty() {
        name.to_lowercase()
    } else {
        executable.to_lowercase()
    };
    let cat = db::category(
        c,
        if steam_game.is_some() {
            "Steam game"
        } else {
            &name
        },
    );
    c.execute("INSERT OR IGNORE INTO applications(identity,name,executable,category_id) VALUES(?1,?2,?3,?4)",params![identity,name,executable,cat]).map_err(db::err)?;
    let (app, cat, excluded): (i64, Option<i64>, bool) = c
        .query_row(
            "SELECT id,category_id,excluded FROM applications WHERE identity=?1",
            params![identity],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(db::err)?;
    if excluded {
        *last = None;
        return Ok(());
    }
    let projects: Vec<i64> = {
        let mut q=c.prepare("SELECT project_id FROM project_assignments WHERE app_id=?1 ORDER BY project_id LIMIT 2").map_err(db::err)?;
        let it = q.query_map(params![app], |r| r.get(0)).map_err(db::err)?;
        it.collect::<rusqlite::Result<Vec<_>>>().map_err(db::err)?
    };
    let project = if projects.len() == 1 {
        Some(projects[0])
    } else {
        repository_project(c, s.pid)?
    };
    let title = if titles {
        clean(s.title.as_deref().unwrap_or(""))
    } else {
        String::new()
    };
    let key = serde_json::to_string(&(app, s.pid, &title, cat, project, source, s.idle))
        .map_err(db::err)?;
    let secs = end - start;
    if secs <= 0 || secs > 8 {
        return Ok(());
    }
    if let Some((old, id)) = last.as_ref() {
        if *old == key {
            let changed=c.execute("UPDATE sessions SET end=?1,active=active+?2,idle=idle+?3 WHERE id=?4 AND end=?5",params![end,if s.idle{0}else{secs},if s.idle{secs}else{0},id,start]).map_err(db::err)?;
            if changed > 0 {
                return Ok(());
            }
        }
    }
    c.execute("INSERT INTO sessions(app_id,pid,executable,title,start,end,active,idle,category_id,project_id,source) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",params![app,s.pid,executable,title,start,end,if s.idle{0}else{secs},if s.idle{secs}else{0},cat,project,source]).map_err(db::err)?;
    let id = c.last_insert_rowid();
    let gaming: bool = c
        .query_row(
            "SELECT name='Gaming' FROM categories WHERE id=?1",
            params![cat],
            |r| r.get(0),
        )
        .optional()
        .map_err(db::err)?
        .unwrap_or(false);
    if gaming {
        c.execute(
            "INSERT OR IGNORE INTO gaming_sessions(session_id,title) VALUES(?1,?2)",
            params![id, name],
        )
        .map_err(db::err)?;
    }
    *last = Some((key, id));
    Ok(())
}
pub fn start(db: Shared, m: Arc<Monitor>) {
    sensor_socket(m.clone());
    thread::spawn(move || {
        let mut prev: Option<(Sample, String, i64)> = None;
        let mut last = None;
        let mut continuous = 0i64;
        while !m.stop.load(Ordering::Relaxed) {
            let settings = db.lock().ok().map(|c| {
                (
                    db::setting(&c, "tracking"),
                    db::setting(&c, "source"),
                    db::setting(&c, "title_tracking"),
                    db::setting(&c, "break_minutes"),
                )
            });
            if let Some((enabled, source, titles, break_minutes)) = settings {
                if enabled != "true" {
                    prev = None;
                    last = None;
                    continuous = 0;
                    m.private_pause.store(false, Ordering::Relaxed);
                    m.status("Paused");
                } else {
                    let gn = m.sensor.lock().ok().and_then(|v| {
                        v.as_ref()
                            .filter(|(_, t)| t.elapsed() < Duration::from_secs(6))
                            .map(|(s, _)| s.clone())
                    });
                    let found = if source == "auto" || source == "gnome" {
                        gn.map(|s| (s, "GNOME"))
                    } else {
                        None
                    };
                    let found = found.or_else(|| {
                        if source == "auto" || source == "activitywatch" {
                            aw().map(|s| (s, "ActivityWatch"))
                        } else {
                            None
                        }
                    });
                    let found = found.or_else(|| {
                        if source == "auto" || source == "x11" {
                            x11().map(|s| (s, "X11"))
                        } else {
                            None
                        }
                    });
                    let t = db::now();
                    if let Some((sample, src)) = found {
                        if is_private(&sample) {
                            prev = None;
                            last = None;
                            continuous = 0;
                            m.private_pause.store(true, Ordering::Relaxed);
                            m.status("Collection suspended · private browsing detected");
                            thread::sleep(Duration::from_secs(2));
                            continue;
                        }
                        m.private_pause.store(false, Ordering::Relaxed);
                        m.status(&format!(
                            "Tracking · {src}{}",
                            if sample.idle_known {
                                ""
                            } else {
                                " · idle unavailable"
                            }
                        ));
                        if let Some((old, oldsrc, at)) = prev.take() {
                            if t > at && t - at <= 8 && oldsrc == src {
                                if let Ok(c) = db.lock() {
                                    if record(&c, &old, &oldsrc, at, t, titles == "true", &mut last)
                                        .is_err()
                                    {
                                        last = None
                                    }
                                    if old.idle
                                        || old.private
                                        || private(&old.name)
                                        || private(old.title.as_deref().unwrap_or(""))
                                    {
                                        continuous = 0
                                    } else {
                                        continuous += t - at;
                                        let limit = break_minutes.parse::<i64>().unwrap_or(90) * 60;
                                        if continuous >= limit {
                                            let _ = crate::service::notice(
                                                &c,
                                                "Time for a screen break",
                                                &format!("break:{t}"),
                                            );
                                            continuous = 0;
                                        }
                                    }
                                }
                            } else {
                                last = None;
                                continuous = 0
                            }
                        }
                        prev = Some((sample, src.into(), t));
                    } else {
                        prev = None;
                        last = None;
                        continuous = 0;
                        m.private_pause.store(false, Ordering::Relaxed);
                        m.status("No active sensor · install GNOME sensor or start ActivityWatch");
                    }
                }
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(name: &str) -> Sample {
        Sample {
            name: name.into(),
            pid: None,
            executable: None,
            title: None,
            idle: false,
            private: false,
            idle_known: true,
        }
    }
    #[test]
    fn detects_tor_and_private_mode_names() {
        assert!(is_private(&sample("Tor-Browser")));
        let mut firefox = sample("firefox");
        firefox.title = Some("Mozilla Firefox — Private Browsing".into());
        assert!(is_private(&firefox));
    }
    #[test]
    fn merges_contiguous_samples_and_excludes_private() {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let mut last = None;
        let s = sample("Code");
        record(&c, &s, "test", 100, 102, true, &mut last).unwrap();
        record(&c, &s, "test", 102, 104, true, &mut last).unwrap();
        let (count, active): (i64, i64) = c
            .query_row("SELECT count(*),sum(active) FROM sessions", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((count, active), (1, 4));
        let mut p = sample("Firefox");
        p.title = Some("Private Browsing".into());
        record(&c, &p, "test", 104, 106, false, &mut last).unwrap();
        record(
            &c,
            &sample("Tor Browser"),
            "test",
            106,
            108,
            true,
            &mut last,
        )
        .unwrap();
        let count: i64 = c
            .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
        assert!(last.is_none());
    }
    #[test]
    fn ignores_sleep_and_respects_exclusions() {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let mut last = None;
        record(&c, &sample("Editor"), "test", 100, 200, true, &mut last).unwrap();
        record(&c, &sample("Editor"), "test", 200, 202, true, &mut last).unwrap();
        c.execute("UPDATE applications SET excluded=1", []).unwrap();
        record(&c, &sample("Editor"), "test", 202, 204, true, &mut last).unwrap();
        let active: i64 = c
            .query_row("SELECT sum(active) FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(active, 2);
    }
}
