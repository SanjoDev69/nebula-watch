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
}
#[tauri::command]
async fn action(op: String, params: Value, state: State<'_, AppState>) -> Result<Value, String> {
    let db = state.db.clone();
    let m = state.monitor.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if op == "ai" {
            return integrations::ai(&params);
        }
        let c = db.lock().map_err(|_| "Database is busy".to_string())?;
        service::action(&c, &m, &op, params)
    })
    .await
    .map_err(|e| e.to_string())?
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
            tracking::start(db.clone(), monitor.clone());
            let worker = db.clone();
            let browser_spool = dir.join("browser-events.jsonl");
            let stop = monitor.clone();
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
                                let _ =
                                    integrations::import_browser_spool(&c, &browser_spool, since);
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
            app.manage(AppState { db, monitor });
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
