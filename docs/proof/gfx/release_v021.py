#!/usr/bin/env python3
"""Create GitHub release v0.2.1 for axyevsi/axyevsi and upload the live ISO."""
import json
import os
import subprocess
import sys
import time

REPO = "axyevsi/axyevsi"
TAG = "v0.2.1"
NAME = "axyevsi 0.2.1 (wine) — исправление перезагрузки, новый загрузчик и рабочий стол"
ASSET = "axyevsi-0.2.1-live.iso"
ISO = "/opt/axyevsi.iso"
BODY = "/tmp/v021_release_body.md"
TOKEN = open("/tmp/ghtok").read().strip()
API = "https://api.github.com"


def curl(method, url, body=None, ctype="application/json", max_time="120"):
    cmd = ["curl", "-sS", "--max-time", max_time, "-X", method,
           "-H", f"Authorization: Bearer {TOKEN}", "-H", "Accept: application/vnd.github+json",
           "-H", "User-Agent: axyevsi-release"]
    data = None
    if body is not None:
        data = body if isinstance(body, bytes) else body.encode("utf-8")
        cmd += ["-H", f"Content-Type: {ctype}", "--data-binary", "@-"]
    r = subprocess.run(cmd + [url], input=data, capture_output=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.decode("utf-8", "replace")[:300])
    out = r.stdout.decode("utf-8", "replace")
    try:
        return json.loads(out)
    except Exception:
        raise RuntimeError("bad response: " + out[:300])


def main():
    # wait for repo sync to finish (if still running)
    for _ in range(120):
        log = "/tmp/gh_sync2.log"
        if os.path.exists(log) and "SYNC_RC" in open(log, errors="replace").read():
            break
        time.sleep(5)
    print("repo sync log tail:", open("/tmp/gh_sync2.log", errors="replace").read().strip().splitlines()[-3:], flush=True)

    # existing release?
    rel = None
    try:
        rel = curl("GET", f"{API}/repos/{REPO}/releases/tags/{TAG}")
    except Exception:
        rel = None
    if not isinstance(rel, dict) or "id" not in rel:
        payload = {
            "tag_name": TAG,
            "target_commitish": "master",
            "name": NAME,
            "body": open(BODY, encoding="utf-8").read(),
            "draft": False,
            "prerelease": False,
            "make_latest": "true",
        }
        rel = curl("POST", f"{API}/repos/{REPO}/releases", json.dumps(payload))
        if "id" not in rel:
            print("release create failed:", rel)
            sys.exit(1)
        print("created release", rel["id"], rel["html_url"], flush=True)
    else:
        print("release exists", rel["id"], rel["html_url"], flush=True)
    rid = str(rel["id"])
    # remove existing asset with same name
    assets = curl("GET", f"{API}/repos/{REPO}/releases/{rid}/assets?per_page=100")
    for a in assets if isinstance(assets, list) else []:
        if a.get("name") == ASSET:
            curl("DELETE", f"{API}/repos/{REPO}/releases/assets/{a['id']}")
    size = os.path.getsize(ISO)
    print(f"uploading {ASSET} ({size} bytes) to release {rid}...", flush=True)
    url = f"https://uploads.github.com/repos/{REPO}/releases/{rid}/assets?name={ASSET}"
    r = subprocess.run(
        ["curl", "-sS", "--max-time", "2400", "-X", "POST",
         "-H", f"Authorization: Bearer {TOKEN}", "-H", "Accept: application/vnd.github+json",
         "-H", "Content-Type: application/octet-stream", "-H", f"Content-Length: {size}",
         "--data-binary", f"@{ISO}", url],
        capture_output=True,
    )
    out = r.stdout.decode("utf-8", "replace")
    try:
        res = json.loads(out)
    except Exception:
        print("upload bad response:", out[:300], r.stderr.decode("utf-8", "replace")[:300])
        sys.exit(1)
    print("uploaded:", res.get("name"), res.get("size"), res.get("state"), res.get("browser_download_url"), flush=True)
    if res.get("size") != size:
        print("SIZE MISMATCH")
        sys.exit(1)
    print("RELEASE_DONE")


if __name__ == "__main__":
    main()
