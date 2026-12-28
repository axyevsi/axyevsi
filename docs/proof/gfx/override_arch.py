#!/usr/bin/env python3
"""Replace outdated recipe-built base packages in the repo with Arch versions from /tmp/paccache."""
import glob
import json
import os
import re
import shutil
import subprocess
import sys

CACHE = "/tmp/paccache"
REPO = "/opt/axysrc2/repo"
INDEX = os.path.join(REPO, "index.json")
STAGE_ROOT = "/tmp/ovr_stage"
TMP_REPO = "/tmp/ovr_repotmp"
AXY = "/opt/axysrc2/target/release/axy"
WANT = {"bash", "coreutils", "glibc", "kmod", "ncurses", "readline", "sqlite", "systemd", "util-linux", "zlib"}


def read_pkginfo(arc):
    out = subprocess.run(["bsdtar", "-xOf", arc, ".PKGINFO"], capture_output=True, text=True, check=True).stdout
    info = {"depend": [], "provides": [], "license": []}
    for line in out.splitlines():
        m = re.match(r"^(\w+)\s*=\s*(.*)$", line)
        if not m:
            continue
        k, v = m.group(1), m.group(2).strip()
        if isinstance(info.get(k), list):
            info[k].append(v)
        else:
            info[k] = v
    return info


def dep_base(tok):
    return re.split(r"[<>=:]", tok.strip(), 1)[0].strip()


def ver_parts(pkgver):
    v = pkgver
    if ":" in v:
        v = v.split(":", 1)[1]
    rel = 1
    if "-" in v:
        ver, r = v.rsplit("-", 1)
        if r.isdigit():
            v = ver
            rel = int(r)
    return v, rel


def main():
    idx = json.load(open(INDEX))
    have = {p["name"]: p for p in idx["packages"]}
    prov = {}
    for p in idx["packages"]:
        for pr in p.get("provides", []) or []:
            prov.setdefault(dep_base(pr), p["name"])
    parsed = {}
    for arc in sorted(glob.glob(os.path.join(CACHE, "*.pkg.tar.zst"))):
        info = read_pkginfo(arc)
        if info.get("pkgname") in WANT:
            parsed[info["pkgname"]] = (arc, info)
    print("found:", sorted(parsed))
    shutil.rmtree(STAGE_ROOT, ignore_errors=True)
    for n in sorted(parsed):
        arc, info = parsed[n]
        deps = []
        for d in info["depend"]:
            b = dep_base(d)
            r = b if b in have else prov.get(b)
            if r and r != n and r not in deps:
                deps.append(r)
        ver, rel = ver_parts(info["pkgver"])
        stage = os.path.join(STAGE_ROOT, n)
        payload = os.path.join(stage, "payload")
        os.makedirs(payload)
        subprocess.run(["bsdtar", "-xf", arc, "-C", payload, "--exclude", ".PKGINFO", "--exclude", ".BUILDINFO",
                        "--exclude", ".MTREE", "--exclude", ".INSTALL", "--exclude", ".CHANGELOG"], check=True)
        m = {
            "name": n, "version": ver, "release": rel,
            "description": (info.get("pkgdesc") or n)[:300], "arch": info.get("arch", "x86_64"),
            "license": " AND ".join(info["license"]) or "unknown", "url": info.get("url", ""),
            "depends": sorted(deps), "provides": [dep_base(p) for p in info["provides"] if dep_base(p) != n],
            "conflicts": [], "files": [], "size": 0, "sha256": "",
        }
        with open(os.path.join(stage, "manifest.json"), "w") as fp:
            json.dump(m, fp, ensure_ascii=False, indent=2)
        have[n] = m
        print(f"staged {n} {ver}-{rel} deps={len(deps)}")
    shutil.rmtree(TMP_REPO, ignore_errors=True)
    os.makedirs(TMP_REPO)
    failed = 0
    for n in sorted(parsed):
        r = subprocess.run([AXY, "repo-add", os.path.join(STAGE_ROOT, n), TMP_REPO], capture_output=True, text=True)
        if r.returncode != 0:
            print("FAIL", n, r.stderr[:200])
            failed += 1
    if failed:
        sys.exit(1)
    tmp_idx = json.load(open(os.path.join(TMP_REPO, "index.json")))
    for p in tmp_idx["packages"]:
        have[p["name"]] = p
    idx["packages"] = list(have.values())
    for f in os.listdir(TMP_REPO):
        if f.endswith(".axy"):
            shutil.copy2(os.path.join(TMP_REPO, f), os.path.join(REPO, f))
    json.dump(idx, open(INDEX, "w"), ensure_ascii=False, indent=2)
    print("MERGED index=", len(idx["packages"]))


if __name__ == "__main__":
    main()
