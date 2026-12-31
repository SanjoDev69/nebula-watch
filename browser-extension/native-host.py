#!/usr/bin/env python3
"""Minimal allow-listed WebExtension native messaging host for NebulaTrack."""
import json
import os
import struct
import sys
import time
from pathlib import Path


def app_data_dir():
    if sys.platform == "win32":
        base = Path(os.environ.get("APPDATA", Path.home() / "AppData/Roaming"))
    elif sys.platform == "darwin":
        base = Path.home() / "Library/Application Support"
    else:
        base = Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local/share"))
    return base / "org.nebulatrack.desktop"


def read_exact(stream, count):
    parts = bytearray()
    while len(parts) < count:
        chunk = stream.read(count - len(parts))
        if not chunk:
            return None
        parts.extend(chunk)
    return bytes(parts)


def main():
    target = app_data_dir() / "browser-events.jsonl"
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        target.parent.chmod(0o700)
    except OSError:
        pass
    while True:
        header = read_exact(sys.stdin.buffer, 4)
        if header is None:
            return
        size = struct.unpack("<I", header)[0]
        if size == 0 or size > 16384:
            return
        payload = read_exact(sys.stdin.buffer, size)
        if payload is None:
            return
        try:
            event = json.loads(payload.decode("utf-8"))
            url = event.get("url", "")
            title = event.get("title", "")
            browser = event.get("browser", "Browser")
            start, end = int(event["start"]), int(event["end"])
            now = int(time.time())
            if (event.get("private") or not isinstance(url, str) or not url.startswith(("http://", "https://"))
                    or not isinstance(title, str) or not isinstance(browser, str)
                    or end <= start or end - start > 120 or end > now + 60 or start < 0):
                continue
            safe = {"id": str(event.get("id", ""))[:120], "url": url[:4096], "title": title[:512],
                    "browser": browser[:80], "start": start, "end": end, "private": False}
            with target.open("a", encoding="utf-8") as spool:
                spool.write(json.dumps(safe, separators=(",", ":")) + "\n")
        except (AttributeError, ValueError, TypeError, KeyError, UnicodeError, OSError):
            continue


if __name__ == "__main__":
    main()
