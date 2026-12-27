#!/usr/bin/env python3
import os, sys, json, subprocess, shutil

STAGE_ROOT = "/opt/x11stage"
REPO_NAMES = set("libx11 libxext libxrender libxau libxdmcp libxfixes libxi libxcursor libxinerama default-cursors".split())
PKGS = [
    ("libxfixes", "6.0.2-1", "libx11 xorgproto glibc"),
    ("libxi", "1.8.4-1", "libxext libxfixes libx11 glibc xorgproto"),
    ("libxinerama", "1.1.6-1", "libxext libx11 glibc xorgproto"),
    ("libxcursor", "1.2.3-1", "libxfixes libxrender libx11 glibc xorgproto"),
]

def ql(pkg):
    out = subprocess.run(["pacman", "-Ql", pkg], capture_output=True, text=True)
    if out.returncode != 0:
        raise RuntimeError(out.stderr)
    return [ln.split(None, 1)[1].strip() for ln in out.stdout.splitlines() if len(ln.split(None, 1)) == 2 and not ln.split(None, 1)[1].strip().endswith('/')]

def qi(pkg, field):
    out = subprocess.run(["pacman", "-Qi", pkg], capture_output=True, text=True).stdout
    for line in out.splitlines():
        h, _, v = line.partition(':')
        if h.strip() == field:
            return v.strip()
    return ""

real = {p for p, _, _ in PKGS}
for pkg, ver, deps in PKGS:
    ver = ver.split(":", 1)[-1]
    if ver.count("-") == 1 and ver.rsplit("-", 1)[1].isdigit():
        ver = ver.rsplit("-", 1)[0]
    stage = os.path.join(STAGE_ROOT, pkg)
    payload = os.path.join(stage, "payload")
    if os.path.isdir(stage):
        shutil.rmtree(stage)
    os.makedirs(payload, exist_ok=True)
    copied = 0
    for f in ql(pkg):
        dst = payload + f
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        if os.path.islink(f):
            if os.path.lexists(dst): os.remove(dst)
            os.symlink(os.readlink(f), dst); copied += 1
        elif os.path.isfile(f):
            shutil.copy2(f, dst); copied += 1
    dset = [d for d in deps.split() if d in REPO_NAMES]
    manifest = {
        "name": pkg, "version": ver, "release": 1,
        "description": (qi(pkg, "Description") or f"{pkg} (repackaged from Arch)")[:200],
        "arch": "x86_64", "license": qi(pkg, "Licenses") or "unknown", "url": qi(pkg, "URL") or "",
        "depends": dset, "provides": [], "conflicts": [], "files": [], "size": 0, "sha256": "",
    }
    with open(os.path.join(stage, "manifest.json"), "w") as fp:
        json.dump(manifest, fp, ensure_ascii=False, indent=2)
    print(f"[ok] {pkg} {ver}: files={copied} depends={dset}")