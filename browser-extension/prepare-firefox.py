#!/usr/bin/env python3
"""Prepare a Firefox-compatible temporary add-on from the shared sensor files."""
import json
import shutil
from pathlib import Path

root = Path(__file__).resolve().parent
target = root / "firefox-test"
target.mkdir(exist_ok=True)
for name in ("worker.js", "options.html", "options.js"):
    shutil.copy2(root / name, target / name)
manifest = json.loads((root / "manifest.firefox.json").read_text(encoding="utf-8"))
(target / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
print(f"Firefox add-on ready: {target / 'manifest.json'}")
