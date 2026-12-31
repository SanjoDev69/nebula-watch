# Changelog

Changes that affect users are recorded here.

## 0.1.0

First downloadable Linux x86_64 release.

- Desktop usage analytics, app categories, project assignments, session editing and custom dashboards.
- GNOME Wayland collection, ActivityWatch import and X11 tracking where available.
- Optional Firefox and Chromium browser tracking with private-window safeguards.
- Steam library playtime alongside NebulaTrack's own tracked game time.
- Git repository discovery and project attribution for foreground processes whose working directory matches a repository.
- Focus goals and streaks, tasks, reminders, calendar planning, and PDF/DOCX timetable import.
- Read-only HTTPS iCalendar feeds with visible sync errors.
- Optional local Ollama and llama.cpp AI, plus consent-based OpenAI and Anthropic requests. AI responses can be explicitly saved as Planner tasks.
- Sensor health checks, local full backups, and confirmed restore.
- ActivityWatch and legacy database import.

### Install

Download `NebulaTrack-0.1.0-x86_64.AppImage` and `SHA256SUMS` from this release. Verify the checksum, make the AppImage executable, then launch it:

```sh
sha256sum -c SHA256SUMS
chmod +x NebulaTrack-0.1.0-x86_64.AppImage
./NebulaTrack-0.1.0-x86_64.AppImage --appimage-extract-and-run
```

This release targets Linux x86_64. Wayland tracking requires the optional GNOME sensor extension or ActivityWatch. Calendar feeds are read-only; hosted AI requires your own API key and explicit consent.
