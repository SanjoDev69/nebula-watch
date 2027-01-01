mod analytics;
mod calendar;
mod db;
mod integrations;
mod service;
mod tracking;
use serde_json::Value;
use std::{
    sync::{atomic::Ordering, Arc},
    time::Duration,
};
use tauri::{Manager, State};
struct AppState {
    db: tracking::Shared,
    monitor: Arc<tracking::Monitor>,
    app: tauri::AppHandle,
}
#[tauri::command]
async fn action(op: String, params: Value, state: State<'_, AppState>) -> Result<Value, String> {
    if op == "app_quit" {
        state.app.exit(0);
        return Ok(serde_json::json!({"quitting":true}));
    }
    let db = state.db.clone();
    let m = state.monitor.clone();
    let disable_background = op == "background_service" && params["enabled"] == false;
    tauri::async_runtime::spawn_blocking(move || {
        if op == "ai" {
            return integrations::ai(&params);
        }
        let c = db.lock().map_err(|_| "Database is busy".to_string())?;
        let result = service::action(&c, &m, &op, params);
        drop(c);
        if result.is_ok() && disable_background {
            tracking::start(db.clone(), m.clone());
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
pub fn run_background() {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let data_dir = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"))
        .join("org.nebulatrack.desktop");
    if std::fs::create_dir_all(&data_dir).is_err() {
        std::process::exit(2);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&data_dir, std::fs::Permissions::from_mode(0o700));
    }
    let connection = match db::open(&data_dir.join("nebulatrack.sqlite")) {
        Ok(c) => c,
        Err(_) => std::process::exit(2),
    };
    let shared = Arc::new(std::sync::Mutex::new(connection));
    let monitor = Arc::new(tracking::Monitor::new());
    tracking::start(shared.clone(), monitor.clone());
    let worker = shared.clone();
    let status_monitor = monitor.clone();
    let browser_spool = data_dir.join("browser-events.jsonl");
    std::thread::spawn(move || {
        let mut cycles = 0u32;
        loop {
            if let Ok(c) = worker.lock() {
                let _ = service::tick(&c);
                let status = status_monitor
                    .status
                    .lock()
                    .map(|v| v.clone())
                    .unwrap_or_else(|_| "Collector running".into());
                let _ = db::set(&c, "sensor_status", &status);
                if let Some(age) = status_monitor
                    .sensor
                    .lock()
                    .ok()
                    .and_then(|v| v.as_ref().map(|(_, at)| at.elapsed().as_secs()))
                {
                    let _ = db::set(
                        &c,
                        "sensor_seen",
                        &(db::now() as u64).saturating_sub(age).to_string(),
                    );
                }
            }
            if cycles % 90 == 0 {
                let feeds = worker
                    .lock()
                    .ok()
                    .and_then(|c| integrations::sync_feeds(&c).ok())
                    .unwrap_or_default();
                for (id, url) in feeds {
                    if let Ok(c) = worker.lock() {
                        match integrations::fetch_feed(&url) {
                            Ok(text) => {
                                let _ = integrations::save_feed(&c, id, &text);
                            }
                            Err(error) => {
                                let _ = integrations::feed_error(&c, id, &error);
                            }
                        }
                    }
                }
            }
            if cycles % 3 == 0 && !monitor.private_pause.load(Ordering::Relaxed) {
                if let Ok(c) = worker.lock() {
                    if db::setting(&c, "web_tracking") == "true" {
                        let since = db::setting(&c, "web_tracking_since")
                            .parse::<i64>()
                            .unwrap_or_else(|_| db::now());
                        let _ = integrations::import_web(&c, since);
                        let _ = integrations::import_browser_spool(&c, &browser_spool, since);
                    }
                }
            }
            cycles = cycles.wrapping_add(1);
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
            }
            let c = db::open(&dir.join("nebulatrack.sqlite")).map_err(std::io::Error::other)?;
            let db = Arc::new(std::sync::Mutex::new(c));
            let monitor = Arc::new(tracking::Monitor::new());
            let background = db
                .lock()
                .map(|c| db::setting(&c, "background_service") == "true")
                .unwrap_or(false);
            if background {
                if let Ok(mut status) = monitor.status.lock() {
                    *status = "Background collector is enabled".into();
                }
            } else {
                tracking::start(db.clone(), monitor.clone());
            }
            let worker = db.clone();
            let browser_spool = dir.join("browser-events.jsonl");
            let stop = monitor.clone();
            if !background {
                let mut cycles = 0u32;
                std::thread::spawn(move || {
                    while !stop.stop.load(Ordering::Relaxed) {
                        if let Ok(c) = worker.lock() {
                            let _ = service::tick(&c);
                        }
                        if cycles % 90 == 0 {
                            let feeds = worker
                                .lock()
                                .ok()
                                .and_then(|c| integrations::sync_feeds(&c).ok())
                                .unwrap_or_default();
                            for (id, url) in feeds {
                                if stop.stop.load(Ordering::Relaxed) {
                                    return;
                                }
                                if let Ok(c) = worker.lock() {
                                    match integrations::fetch_feed(&url) {
                                        Ok(text) => {
                                            let _ = integrations::save_feed(&c, id, &text);
                                        }
                                        Err(error) => {
                                            let _ = integrations::feed_error(&c, id, &error);
                                        }
                                    }
                                }
                            }
                        }
                        cycles = cycles.wrapping_add(1);
                        if cycles % 3 == 0 {
                            let consent = worker
                                .lock()
                                .ok()
                                .map(|c| db::setting(&c, "web_tracking") == "true")
                                .unwrap_or(false);
                            if consent && !stop.private_pause.load(Ordering::Relaxed) {
                                let since = worker
                                    .lock()
                                    .ok()
                                    .and_then(|c| {
                                        db::setting(&c, "web_tracking_since").parse::<i64>().ok()
                                    })
                                    .unwrap_or_else(db::now);
                                if let Ok(c) = worker.lock() {
                                    let _ = integrations::import_web(&c, since);
                                    let _ = integrations::import_browser_spool(
                                        &c,
                                        &browser_spool,
                                        since,
                                    );
                                }
                            }
                        }
                        for _ in 0..10 {
                            if stop.stop.load(Ordering::Relaxed) {
                                return;
                            }
                            std::thread::sleep(Duration::from_secs(1));
                        }
                    }
                });
            }
            app.manage(AppState {
                db,
                monitor,
                app: app.handle().clone(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![action])
        .build(tauri::generate_context!())
        .expect("Could not start NebulaTrack");
    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            if let Some(s) = app.try_state::<AppState>() {
                s.monitor.stop.store(true, Ordering::Relaxed);
            }
        }
    });
}
