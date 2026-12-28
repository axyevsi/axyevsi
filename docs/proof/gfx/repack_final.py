#!/usr/bin/env python3
"""Repack axyevsi-installer (fresh binary) and add `axy` + `linux` packages to the repo."""
import json
import os
import shutil
import subprocess
import sys

REPO = "/opt/axysrc2/repo"
INDEX = os.path.join(REPO, "index.json")
TMP_REPO = "/tmp/fin_repotmp"
STAGE = "/tmp/fin_stage"
SRC = "/opt/axysrc2"
AXY = os.path.join(SRC, "target/release/axy")


def make_stage(name, manifest, files):
    d = os.path.join(STAGE, name, "payload")
    shutil.rmtree(os.path.join(STAGE, name), ignore_errors=True)
    for src, dst in files:
        target = os.path.join(d, dst)
        os.makedirs(os.path.dirname(target), exist_ok=True)
        if os.path.isdir(src):
            shutil.copytree(src, target, symlinks=True)
        else:
            shutil.copy2(src, target)
    with open(os.path.join(STAGE, name, "manifest.json"), "w") as fp:
        json.dump(manifest, fp, ensure_ascii=False, indent=2)


def main():
    idx = json.load(open(INDEX))
    have = {p["name"]: p for p in idx["packages"]}

    # 1. installer
    inst = dict(have["axyevsi-installer"])
    make_stage(
        "axyevsi-installer",
        inst,
        [
            (os.path.join(SRC, "target/release/axyevsi-installer"), "usr/bin/axyevsi-installer"),
            (os.path.join(SRC, "installer/assets/axyevsi-installer.desktop"), "usr/share/applications/axyevsi-installer.desktop"),
        ],
    )

    # 2. axy package manager
    axy_m = {
        "name": "axy",
        "version": "0.1.0",
        "release": 1,
        "description": "axy — пакетный менеджер axyevsi (sync/install/remove/upgrade/repo-add)",
        "arch": "x86_64",
        "license": "MIT",
        "url": "https://axyevsi.org",
        "depends": ["glibc"],
        "provides": [],
        "conflicts": [],
        "files": [],
        "size": 0,
        "sha256": "",
    }
    make_stage("axy", axy_m, [(os.path.join(SRC, "target/release/axy"), "usr/bin/axy")])

    # 3. linux kernel + modules
    kver = "7.3.11-axyevsi"
    linux_m = {
        "name": "linux",
        "version": "7.3.11",
        "release": 1,
        "description": "Ядро Linux 7.3.11-axyevsi и модули",
        "arch": "x86_64",
        "license": "GPL-2.0-only",
        "url": "https://axyevsi.org",
        "depends": [],
        "provides": ["kernel"],
        "conflicts": [],
        "files": [],
        "size": 0,
        "sha256": "",
    }
    make_stage(
        "linux",
        linux_m,
        [
            ("/opt/axystage/live/vmlinuz", f"boot/vmlinuz-{kver}"),
            (f"/opt/axyroot/usr/lib/modules/{kver}", f"usr/lib/modules/{kver}"),
        ],
    )

    shutil.rmtree(TMP_REPO, ignore_errors=True)
    os.makedirs(TMP_REPO)
    names = ["axyevsi-installer", "axy", "linux"]
    for n in names:
        r = subprocess.run([AXY, "repo-add", os.path.join(STAGE, n), TMP_REPO], capture_output=True, text=True)
        if r.returncode != 0:
            print(f"[FAIL] {n}: {r.stderr.strip()[:300]}")
            sys.exit(1)
        print(f"[repo-add] {n}: {r.stdout.strip()[:160]}", flush=True)
    tmp_idx = json.load(open(os.path.join(TMP_REPO, "index.json")))
    for p in tmp_idx["packages"]:
        have[p["name"]] = p
    idx["packages"] = list(have.values())
    for f in os.listdir(TMP_REPO):
        if f.endswith(".axy"):
            shutil.copy2(os.path.join(TMP_REPO, f), os.path.join(REPO, f))
    json.dump(idx, open(INDEX, "w"), ensure_ascii=False, indent=2)
    axy_files = [f for f in os.listdir(REPO) if f.endswith(".axy")]
    print(f"MERGED index={len(idx['packages'])} axy_files={len(axy_files)}")


if __name__ == "__main__":
    main()
