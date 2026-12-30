# Releasing

Releases are currently built and uploaded by a maintainer. CI checks the source but does not publish binaries.

1. Start from a clean checkout on a supported Linux x86_64 build host.
2. Update the version in `package.json` and `src-tauri/Cargo.toml`. Regenerate package lockfiles and review the dependency changes.
3. Add user-visible changes and known limitations to `CHANGELOG.md`.
4. Run the commands in [CONTRIBUTING.md](../CONTRIBUTING.md). Build the AppImage on the target Linux host with `npm run tauri -- build --bundles appimage`.
5. Test the AppImage on a graphical Linux session. Verify an empty first-run database, tracking pause/start, GNOME sensor guidance and an export.
6. Create a source ZIP without `node_modules`, `dist` or `src-tauri/target`.
7. Calculate SHA-256 checksums for the AppImage and source ZIP:

   ```sh
   sha256sum NebulaTrack-*.AppImage NebulaTrack-Source.zip > SHA256SUMS
   ```

8. Create a GitHub release with a matching version tag. Attach the AppImage, source ZIP and checksum file. Include release notes and important migration or privacy changes.

Build and verify on each supported target operating system. This release only supplies a Linux x86_64 AppImage.
