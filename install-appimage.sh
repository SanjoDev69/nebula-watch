#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 || ! -f "$1" ]]; then
  echo "Usage: $0 /path/to/NebulaTrack.AppImage" >&2
  exit 2
fi

source_app=$(realpath -- "$1")
app_dir="$HOME/Projects/NebulaTrack"
app_path="$app_dir/NebulaTrack.AppImage"
icon_dir="$HOME/.local/share/icons/hicolor/128x128/apps"
desktop_dir="$HOME/.local/share/applications"
desktop_path="$desktop_dir/nebulatrack.desktop"
icon_path="$icon_dir/nebulatrack.png"

if [[ "$source_app" != "$app_path" ]]; then
  install -Dm755 "$source_app" "$app_path"
elif [[ ! -x "$app_path" ]]; then
  chmod +x "$app_path"
fi
install -Dm644 "$(dirname -- "$0")/src-tauri/icons/128x128.png" "$icon_path"
mkdir -p "$desktop_dir"

escaped_app_path=${app_path//\\/\\\\}
escaped_app_path=${escaped_app_path//\"/\\\"}
cat > "$desktop_path" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=NebulaTrack
Comment=Local activity tracking and time planning
Exec="$escaped_app_path" --appimage-extract-and-run
Icon=$icon_path
Terminal=false
StartupNotify=true
Categories=Utility;
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$desktop_dir" >/dev/null 2>&1 || true
fi

echo "Installed NebulaTrack in the GNOME app grid."
echo "App: $app_path"
echo "Launcher: $desktop_path"
