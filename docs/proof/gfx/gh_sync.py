#!/usr/bin/env python3
"""Sync local repo assets to a GitHub release (upload new/changed, delete replaced).
Usage: gh_sync.py <owner/repo> <release_id> <dir> [--token-file /tmp/ghtok]
Uploads index.json last.
"""
import concurrent.futures as cf
import json
import os
import sys
import time
import urllib.parse
import urllib.request

API = "https://api.github.com"
UPLOADS = "https://uploads.github.com"


def req(method, url, token, data=None, extra=None):
    last = None
    for attempt in range(4):
        try:
            r = urllib.request.Request(url, data=data, method=method)
            r.add_header("Authorization", f"Bearer {token}")
            r.add_header("Accept", "application/vnd.github+json")
            r.add_header("User-Agent", "axyevsi-sync")
            for k, v in (extra or {}).items():
                r.add_header(k, v)
            with urllib.request.urlopen(r, timeout=300) as resp:
                body = resp.read()
                return resp.status, (json.loads(body) if body else None)
        except urllib.error.HTTPError as e:
            last = e
            body = e.read().decode("utf-8", "replace")[:300]
            if e.code in (422, 409, 502, 503, 504) and attempt < 3:
                time.sleep(2 * (attempt + 1))
                continue
            raise RuntimeError(f"{method} {url} -> HTTP {e.code}: {body}") from None
        except Exception as e:
            last = e
            time.sleep(2 * (attempt + 1))
    raise RuntimeError(f"{method} {url} failed: {last}")


def list_assets(repo, rid, token):
    assets = {}
    page = 1
    while True:
        st, data = req(
            "GET",
            f"{API}/repos/{repo}/releases/{rid}/assets?per_page=100&page={page}",
            token,
        )
        if not data:
            break
        for a in data:
            assets[a["name"]] = a
        if len(data) < 100:
            break
        page += 1
    return assets


def upload(repo, rid, token, path):
    name = os.path.basename(path)
    size = os.path.getsize(path)
    with open(path, "rb") as f:
        data = f.read()
    url = f"{UPLOADS}/repos/{repo}/releases/{rid}/assets?name={urllib.parse.quote(name)}"
    st, res = req(
        "POST",
        url,
        token,
        data=data,
        extra={"Content-Type": "application/octet-stream", "Content-Length": str(size)},
    )
    return name, size, st


def main():
    repo, rid, directory = sys.argv[1], sys.argv[2], sys.argv[3]
    token = open("/tmp/ghtok").read().strip()
    files = sorted(
        os.path.join(directory, f)
        for f in os.listdir(directory)
        if f.endswith(".axy") or f == "index.json"
    )
    index_path = os.path.join(directory, "index.json")
    payload = [f for f in files if f != index_path]
    existing = list_assets(repo, rid, token)
    print(f"remote assets: {len(existing)}, local payload: {len(payload)}", flush=True)

    # Delete stale assets that are not local package files / index.json
    local_names = {os.path.basename(f) for f in files}
    stale = [
        a
        for n, a in existing.items()
        if n not in local_names and (n.endswith(".axy") or n == "index.json")
    ]
    todo = []
    for f in payload + [index_path]:
        name = os.path.basename(f)
        sz = os.path.getsize(f)
        a = existing.get(name)
        if a is not None and int(a.get("size", -1)) == sz:
            continue
        todo.append((f, a))

    # deletes first (changed names + stale)
    for f, a in todo:
        if a is not None:
            req("DELETE", f"{API}/repos/{repo}/releases/assets/{a['id']}", token)
    for a in stale:
        req("DELETE", f"{API}/repos/{repo}/releases/assets/{a['id']}", token)
    print(f"deleted: {sum(1 for _, a in todo if a is not None) + len(stale)}", flush=True)

    # upload payload in parallel, then index.json last
    payload_todo = [f for f, _ in todo if f != index_path]
    done = 0
    errors = []
    with cf.ThreadPoolExecutor(max_workers=6) as ex:
        futs = {ex.submit(upload, repo, rid, token, f): f for f in payload_todo}
        for fut in cf.as_completed(futs):
            f = futs[fut]
            try:
                name, size, st = fut.result()
                done += 1
                if done % 25 == 0 or done == len(payload_todo):
                    print(f"  uploaded {done}/{len(payload_todo)} ({name}, {size} B, HTTP {st})", flush=True)
            except Exception as e:
                errors.append((os.path.basename(f), str(e)))
                print(f"  [ERR] {os.path.basename(f)}: {e}", flush=True)
    # retry errors sequentially once
    for name, _ in list(errors):
        f = os.path.join(directory, name)
        try:
            upload(repo, rid, token, f)
            print(f"  [retry ok] {name}", flush=True)
        except Exception as e:
            print(f"  [retry FAIL] {name}: {e}", flush=True)
    if os.path.join(directory, "index.json") in [f for f, _ in todo]:
        name, size, st = upload(repo, rid, token, index_path)
        print(f"uploaded index.json ({size} B, HTTP {st})", flush=True)

    existing2 = list_assets(repo, rid, token)
    missing = sorted(n for n in local_names if n not in existing2 and (n.endswith(".axy") or n == "index.json"))
    print(f"DONE remote={len(existing2)} missing={len(missing)}")
    if missing:
        print("MISSING:", " ".join(missing[:30]))


if __name__ == "__main__":
    main()
