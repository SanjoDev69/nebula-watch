#!/usr/bin/env python3
"""Register the browser extension's local host for Firefox and Chromium browsers."""
import argparse
import json
import os
import re
from pathlib import Path

HOST_NAME = "org.nebulatrack.browser"
FIREFOX_ID = "nebulatrack@nebulatrack.local"


def write_manifest(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chromium-id", help="Extension ID shown by chrome://extensions after loading the unpacked add-on")
    args = parser.parse_args()
    if args.chromium_id and not re.fullmatch(r"[a-p]{32}", args.chromium_id):
        parser.error("Chromium extension ID must be 32 letters from a to p")

    source = Path(__file__).resolve().parent
    host = source / "native-host.py"
    host.chmod(0o755)
    home = Path.home()
    firefox = home / ".mozilla/native-messaging-hosts" / f"{HOST_NAME}.json"
    write_manifest(firefox, {
        "name": HOST_NAME, "description": "NebulaTrack local browser activity sensor",
        "path": str(host), "type": "stdio", "allowed_extensions": [FIREFOX_ID]
    })
    print(f"Registered Firefox host: {firefox}")

    if args.chromium_id:
        roots = [
            home / ".config/google-chrome/NativeMessagingHosts",
            home / ".config/chromium/NativeMessagingHosts",
            home / ".config/BraveSoftware/Brave-Browser/NativeMessagingHosts",
        ]
        for root in roots:
            write_manifest(root / f"{HOST_NAME}.json", {
                "name": HOST_NAME, "description": "NebulaTrack local browser activity sensor",
                "path": str(host), "type": "stdio",
                "allowed_origins": [f"chrome-extension://{args.chromium_id}/"]
            })
        print("Registered Chromium native messaging host for Chrome, Chromium and Brave.")
    else:
        print("For Chrome/Chromium/Brave, rerun with --chromium-id ID after loading the add-on and copying its ID from chrome://extensions.")


if __name__ == "__main__":
    main()
