#!/bin/sh
set -eu
dir="${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/nebulatrack-sensor@nebulatrack.org"
mkdir -p "$dir"
cp "$(dirname "$0")/metadata.json" "$(dirname "$0")/extension.js" "$dir/"
printf 'Installed sensor to %s\n' "$dir"
printf 'Log out and back in if GNOME does not list it, then run:\n'
printf 'gnome-extensions enable nebulatrack-sensor@nebulatrack.org\n'
