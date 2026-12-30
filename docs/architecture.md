# Architecture and data handling

## Main parts

- `src/` is the React and TypeScript interface. It displays database-backed summaries and sends typed application actions through Tauri's IPC bridge.
- `src-tauri/src/db.rs` opens the local SQLite database and applies SQL migrations from `src-tauri/migrations/`.
- `tracking.rs` selects a GNOME sensor sample, a local ActivityWatch window event or an X11 window sample. It merges adjacent samples for the same app and rejects gaps longer than eight seconds.
- `analytics.rs` clips sessions to a requested date interval and calculates category, project, app, label and local-calendar-day totals.
- `integrations.rs` handles PDF/DOCX extraction, local ActivityWatch API reads, Steam file snapshots, legacy database imports and optional AI requests.
- `calendar.rs` imports and exports ICS, expands supported recurrence rules and writes locally stored events.
- `service.rs` validates actions before reading or updating the database and runs due reminders.

The primary database tables cover apps, categories, projects and assignments, activity sessions and labels, Steam snapshots, saved dashboards, tasks, focus sessions, calendar events and browser page activity. SQLite indexes support session time-range queries. Database schema versions use `PRAGMA user_version` and numbered migration files.

## Tracking path

1. Collection starts paused. A user enables it in Settings.
2. The tracker polls approximately every two seconds. The GNOME Shell sensor can send focus-window metadata over `$XDG_RUNTIME_DIR/nebulatrack-sensor.sock`. The socket is created with user-only permissions. ActivityWatch is queried at loopback. X11 uses `xprop` and optionally `xprintidle`.
3. Samples are merged into app sessions. Idle duration is stored separately. Private-mode metadata suspends collection while it is detectable. Samples separated by a long sleep or shutdown gap are discarded rather than counted.
4. The interface requests summaries for a date range. Browser page visits are stored separately because they overlap foreground app sessions.

Automatic sensor choice is GNOME, ActivityWatch, then X11. A missing Wayland sensor is reported in the UI instead of being filled with fabricated activity.

## Privacy boundaries

- The default mode stores data locally and starts paused.
- Browser URL collection is a separate explicit setting. Query strings and fragments are removed. URL paths and page titles may still contain sensitive information.
- Recognizable private-window signals and `.onion` domains are skipped. Sensor and browser metadata cannot guarantee that every private session is identified.
- Optional HTTPS calendars and hosted AI can send data outside the device after user configuration and use. Local AI server URLs are restricted to loopback. AI requests are not initiated automatically.
- SQLite database and feed data are stored in the current user's app data directory. The OS account and filesystem remain part of the privacy boundary.

## Known limitations

- Closing the app stops collection, feed updates and reminder checks. Login autostart and an independent system service are not currently provided.
- GNOME Shell sensor support targets versions 45–49. Other Wayland environments need their own ActivityWatch window watcher.
- ActivityWatch API key authentication is not implemented.
- Historical ActivityWatch window imports read up to 1,000 recent events per bucket and cannot reconcile historical AFK time.
- Browser history needs the ActivityWatch web watcher. The one-time import also reads up to 1,000 recent events from each web bucket.
- Unsupported calendar recurrence rules are skipped. Remote calendar deletions do not remove previous local imports.
- Steam data comes from local VDF files and may be stale or incomplete.
- Hosted AI provider availability, terms, model behavior and charges are controlled by those services.

## Verification

The Rust tests use in-memory databases and temporary SQLite snapshots. JavaScript logic tests cover date ranges, task slot suggestions and weekly repetitions. The GitHub Actions workflow runs the frontend build and these test suites. Native window behavior still requires a graphical Linux session for end-to-end verification.
