# NebulaTrack

**A local-first Linux desktop activity tracker and time planner.**

NebulaTrack brings desktop analytics, project tracking, tasks, focus sessions and calendar planning into one app. Its interface is built with React, TypeScript and Apache ECharts. Tauri 2 and Rust handle the desktop window, collection and SQLite storage.

> NebulaTrack is in early development. Review the privacy and platform notes below before enabling collection.

## Features

- **Activity analytics** with date ranges, app categories, project assignments, session editing, daily/weekly/monthly charts and custom dashboards.
- **GNOME Wayland collection** through the optional GNOME Shell sensor, with ActivityWatch as a local source and X11 window detection where available. Settings includes source health checks, the last recorded activity and sensor guidance.
- **Optional browser history** from ActivityWatch's local web watcher. Page collection is separate, opt-in and kept out of desktop usage totals.
- **Optional browser sensor** for Chromium and Firefox, using native messaging to save focused-tab time locally.
- **Linux sign-in launch** so NebulaTrack can open automatically after desktop login.
- **Projects and gaming**, with tracked game sessions, Steam library playtime, Git repository discovery, and automatic project attribution when the focused process is running inside a detected repository.
- **Time planning** with tasks, priorities, reminders, focus sessions, break alerts and calendar events.
- **Calendar support** for ICS import/export and read-only HTTPS iCalendar feeds, including common recurrence rules and time zones.
- **PDF and DOCX timetable import** with editable schedule proposals before events are added.
- **Optional AI assistance** for local Ollama and llama.cpp servers or consent-based OpenAI and Anthropic requests. Review a response and explicitly save it as a Planner task.
- **Local history import** from ActivityWatch, Dayframe and PC Ledger databases, plus full JSON backup and confirmed restore.

## Download

The latest downloadable Linux x86_64 AppImage and SHA-256 checksum are on the [GitHub Releases page](https://github.com/SanjoDev69/nebula-watch/releases/latest). Make it executable if your download manager removed the executable bit, then run it.

```sh
chmod +x NebulaTrack-0.1.0-x86_64.AppImage
./NebulaTrack-0.1.0-x86_64.AppImage
```

Depending on your distribution, AppImage may require FUSE or the `APPIMAGE_EXTRACT_AND_RUN=1` setting. A SHA-256 checksum file should be attached with release assets. See [release instructions](docs/releasing.md).

## Build from source

Install Node.js 20 or newer, npm, a stable Rust toolchain and Tauri's Linux system dependencies for your distribution. See [Tauri's Linux prerequisites](https://v2.tauri.app/start/prerequisites/).

From the repository root:

```sh
npm ci
npm run tauri -- dev
```

Run the frontend checks with `npm run check`. Run Rust formatting and backend tests with:

```sh
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

Create a release executable with `npm run tauri -- build --no-bundle`. Create an AppImage with `npm run tauri -- build --bundles appimage`. Debian packaging is also configured with `--bundles deb` on a compatible host.

The AppImage is for Linux x86_64. Linux distributions provide different GTK, WebKitGTK and system library versions. Build on a suitably old supported distribution when you need compatibility with older systems.

To add a built AppImage to the GNOME app grid with a stable icon and launcher, run `./install-appimage.sh src-tauri/target/release/bundle/appimage/NebulaTrack_0.1.0_amd64.AppImage`. The script copies it to `~/Projects/NebulaTrack/NebulaTrack.AppImage` and installs a user-level launcher. Keep that file in place after enabling launch at sign-in.

## Start tracking

Collection starts **paused**. Open **Settings → Sensor and break settings**, choose a source and enable it. Collection continues while the app is open, including when its window is minimized. Closing NebulaTrack stops collection and reminders.

- **GNOME on Wayland** — install the optional sensor from the repository root using `./gnome-sensor/install.sh`. Enable it with `gnome-extensions enable nebulatrack-sensor@nebulatrack.org`. If GNOME does not list it yet, log out and back in. The sensor sends the focused application, process ID, window title (if enabled), and idle status through a user-local Unix socket. It does not collect arbitrary files, memory contents, or all system events. Its metadata includes GNOME Shell 45–51; test on your installed Shell release and report any incompatibility.
- **ActivityWatch** — start the local server and window watcher. The adapter reads ActivityWatch at `127.0.0.1:5600`. ActivityWatch API key authentication is not supported. Automatic source selection prefers GNOME, then ActivityWatch, then X11.
- **X11** — `xprop` is required. `xprintidle` is optional and provides idle information.
- **Other Wayland desktops** — use an ActivityWatch window watcher. Wayland does not provide one universal API for another app to inspect the focused window.

Samples arrive about every two seconds. Gaps longer than eight seconds are discarded to avoid counting sleep or downtime. GNOME and X11 use a five-minute idle threshold. ActivityWatch AFK status is used when available. Without idle information, NebulaTrack reports that limitation and tracked window time can include idle time.

### Live browser sensor (Linux)

The optional extension in `browser-extension/` supports Chrome, Chromium, Brave and Firefox. It samples the focused browser tab about once a minute and passes the event to NebulaTrack over the browser's local native-messaging channel.

1. For Chrome/Chromium/Brave, load the `browser-extension` directory as an unpacked extension in the browser's extensions page.
2. For Firefox, run `python3 browser-extension/prepare-firefox.py`, then load `browser-extension/firefox-test/manifest.json` from `about:debugging#/runtime/this-firefox` with **Load Temporary Add-on**. Firefox needs its own background-script manifest.
3. In Chrome/Chromium/Brave, copy the extension ID shown in `chrome://extensions`. Firefox uses the ID in its manifest.
4. Run `python3 browser-extension/install-native-host.py`. For Chromium browsers, add `--chromium-id YOUR_32_CHARACTER_EXTENSION_ID`.
5. Restart the browser if needed, open the extension's options, and turn collection on. Firefox temporary add-ons need to be loaded again after Firefox restarts.
6. In NebulaTrack, enable page URL collection in tracking settings.

Browser collection is off by default in the extension and separately requires app consent. Private tabs exposed as private by the browser and `.onion` addresses are skipped. Some browsers do not expose all private modes to extensions, so disable the sensor when using a mode that must remain untracked. The one-minute interval can miss brief visits.

### Launch at sign-in

On Linux, turn on **Launch when I sign in** in Settings. NebulaTrack adds or removes a user-level desktop autostart entry. Keep an AppImage at a stable location after enabling it. Tracking still stops when you close the app.

## Privacy and data

Activity history is stored in a per-user application data directory using SQLite. The default app workflow makes no network requests. ActivityWatch is contacted through its local API. Calendar feeds and AI providers make network requests only after you use those integrations. Hosted AI requests require explicit consent. API keys are kept in the current UI session and are not written to the database.

- Collection is paused when the app starts. You can pause it in Settings.
- Window titles can be disabled. You can exclude individual applications.
- When a sensor identifies a private/incognito window or Tor browser by name, executable or title, NebulaTrack suspends desktop and opted-in web collection. Sensors and browser watchers cannot identify every private window. Excluding a browser entirely is the stronger setting.
- Browser page collection is a separate opt-in. Query strings and fragments are stripped from stored URLs. Recognizable private pages and `.onion` domains are skipped. URL paths can still contain private information.
- Browser activity overlaps desktop application time. It is displayed separately and is not added to system usage totals.
- Historical deletion in the UI removes sessions fully contained in the selected range. It does not currently remove web history or imported source files.
- The one-time ActivityWatch window and web imports read at most 1,000 recent events per bucket. Imported window durations do not reconcile historical AFK time.

See [Architecture and data handling](docs/architecture.md) for the data flow and known limits. If you have a security concern, see [SECURITY.md](SECURITY.md).

## Planning and integrations

- **Tasks and focus** — create tasks with priority and due times, time focus sessions and set screen break alerts.
- **Timetable import** — drop a PDF or DOCX into the Planner. Recognized day and time ranges become editable blocks. An untimed entry with a known weekday receives a suggested one-hour slot between 09:00 and 17:00. Review suggestions before saving. Repetition supports up to 52 weeks. Scanned PDFs need OCR first.
- **Calendars** — import and export ICS files and connect read-only HTTPS calendar feeds. Each feed shows its last update and any sync error. Google Calendar, Outlook and Apple Calendar feeds work when their owner provides an iCalendar subscription URL; this is feed sync, not OAuth or write-back. Notion Calendar works when a subscribed ICS feed is available. Feeds refresh every 15 minutes while the app is open. Common daily, weekly, monthly and yearly recurrence rules and IANA time zones are supported. Unsupported recurrence rules are skipped. Expansion covers one year back through two years ahead. Remote deletions are not propagated automatically. Feed URLs are stored locally as secrets.
- **AI** — connect a local Ollama or llama.cpp server, or configure the optional OpenAI or Anthropic integration. Requests are never sent automatically. Review a response and click “Add response as task” to create a Planner item.
- **Backups** — Settings can export and restore all NebulaTrack records as a JSON backup. It includes private calendar feed URLs; keep the file private. Restore replaces the current NebulaTrack data after confirmation.
- **Git projects** — scan a chosen folder (default `~/Projects`) for `.git` repositories. Focused processes whose working directory is inside a detected repository are associated with that project; apps that do not expose a useful working directory can still be assigned manually.
- **History import** — import recent events from a running local ActivityWatch instance, or select a closed and checkpointed Dayframe or PC Ledger SQLite snapshot of up to 20 MB. The source database is copied for reading and is not modified. Overlapping app sessions are skipped.

## How scores are calculated

- **Total usage** is measured active foreground-window time. Idle intervals are stored separately and excluded from active totals.
- **Coding time** uses the Coding category for unlabelled sessions and the Coding label for sessions with an explicit label.
- **Gaming time** uses the Gaming category.
- **Productivity** is the share of time explicitly labelled coding, debugging, research, documentation or building/testing. It is a classification ratio, not an assessment of whether the work was useful.
- **Focus score** is the share of active time in continuous same-application runs of at least 25 minutes, scaled to 10. This is a simple estimate.

Project comparisons use the selected date range. Period comparisons use the immediately preceding equal-duration interval.

## Platform scope

This release is built and packaged for Linux x86_64. The AppImage does not bundle every platform's graphics and desktop integration libraries. GNOME Wayland sensor support is Linux-specific. Other platforms and desktop environments need their own active-window sensors and build validation.

## Contributing

Issues and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and the [project changelog](CHANGELOG.md). Release steps are in [docs/releasing.md](docs/releasing.md). GitHub Actions checks the frontend, Rust formatting and backend tests on pushes and pull requests.

NebulaTrack is MIT licensed. Dependencies keep their respective licenses.
