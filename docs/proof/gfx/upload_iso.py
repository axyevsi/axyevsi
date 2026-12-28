#!/usr/bin/env python3
"""Upload /opt/axyevsi.iso to GitHub release as axyevsi-0.1.0-live.iso (replace old asset)."""
import json
import subprocess
import sys

REPO = "axyevsi/axyevsi"
RID = "499851066"
NAME = "axyevsi-0.1.0-live.iso"
ISO = "/opt/axyevsi.iso"
TOKEN = open("/tmp/ghtok").read().strip()


def curl_json(method, url):
    out = subprocess.run(
        ["curl", "-sS", "-X", method, "-H", f"Authorization: Bearer {TOKEN}",
         "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: axyevsi-sync", url],
        capture_output=True, text=True, check=True,
    ).stdout
    return json.loads(out) if out.strip() else None


def main():
    page = 1
    assets = []
    while True:
        data = curl_json("GET", f"https://api.github.com/repos/{REPO}/releases/{RID}/assets?per_page=100&page={page}")
        if not data:
            break
        assets += data
        if len(data) < 100:
            break
        page += 1
    for a in assets:
        if a["name"] == NAME:
            print("delete old asset", a["id"], a["size"], flush=True)
            curl_json("DELETE", f"https://api.github.com/repos/{REPO}/releases/assets/{a['id']}")
    size = __import__("os").path.getsize(ISO)
    print(f"uploading {ISO} ({size} bytes)...", flush=True)
    url = f"https://uploads.github.com/repos/{REPO}/releases/{RID}/assets?name={NAME}"
    r = subprocess.run(
        ["curl", "-sS", "--max-time", "1800", "-X", "POST",
         "-H", f"Authorization: Bearer {TOKEN}", "-H", "Accept: application/vnd.github+json",
         "-H", "Content-Type: application/octet-stream", "-H", f"Content-Length: {size}",
         "--data-binary", f"@{ISO}", url],
        capture_output=True, text=True,
    )
    if r.returncode != 0:
        print("curl failed:", r.returncode, r.stderr[:300])
        sys.exit(1)
    res = json.loads(r.stdout)
    print("uploaded:", res.get("name"), res.get("size"), res.get("state"), res.get("browser_download_url"))
    if res.get("size") != size:
        print("SIZE MISMATCH")
        sys.exit(1)


if __name__ == "__main__":
    main()
