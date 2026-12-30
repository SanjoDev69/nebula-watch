# Contributing

Thanks for helping improve NebulaTrack. Start with a small, reproducible change and keep activity data private.

## Before you open an issue or pull request

- Search for an existing issue or pull request first.
- Describe a specific user-visible problem or improvement.
- Do not attach real activity databases, browser histories, window titles, URLs, calendar files or API keys. Create a small synthetic fixture that contains no personal data if a test needs input.
- For a tracking report, include your Linux distribution, desktop environment, Wayland or X11 session, selected sensor and the status shown in Settings. Remove personal paths and hostnames.

## Development

Install Node.js 20 or newer, npm, stable Rust and the Linux dependencies required by Tauri. See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm ci
npm run tauri -- dev
```

Before submitting changes, run:

```sh
npm run check
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

Use an isolated temporary data directory when manually checking the app. Do not place personal activity exports in the repository. Database schema changes belong in a numbered SQL migration and should include a test for the affected behavior.

## Pull requests

Explain the change, its user impact and verification results. Update the README or architecture notes when a feature, privacy behavior, platform requirement or limitation changes. Mention unsupported desktop APIs instead of implying broad support. Keep pull requests focused so they are easier to review.

## License

Contributed changes are distributed under the repository's MIT license.
