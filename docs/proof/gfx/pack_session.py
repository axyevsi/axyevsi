#!/usr/bin/env python3
"""Pack axyevsi-session (session launcher + systemd unit + xorg.conf) into the repo."""
import json
import os
import shutil
import subprocess
import sys

REPO = "/opt/axysrc2/repo"
INDEX = os.path.join(REPO, "index.json")
TMP_REPO = "/tmp/sess_repotmp"
STAGE = "/tmp/session_stage"
SRC = "/tmp/session_pkg"
NAME = "axyevsi-session"
AXY = "/opt/axysrc2/target/release/axy"

MANIFEST = {
    "name": NAME,
    "version": "0.2.0",
    "release": 1,
    "description": "Графическая сессия axyevsi: xyevi/Hyprland/Niri/XFCE, автозапуск через systemd",
    "arch": "x86_64",
    "license": "MIT",
    "url": "https://axyevsi.org",
    "depends": ["glibc", "bash", "coreutils", "util-linux", "xorg-server", "xyevi", "xyevi-shell", "dbus", "kmod"],
    "provides": [],
    "conflicts": [],
    "files": [],
    "size": 0,
    "sha256": "",
}


def main():
    shutil.rmtree(STAGE, ignore_errors=True)
    payload = os.path.join(STAGE, NAME, "payload")
    shutil.copytree(SRC, payload)
    os.chmod(os.path.join(payload, "usr/bin/axyevsi-session"), 0o755)
    with open(os.path.join(STAGE, NAME, "manifest.json"), "w") as fp:
        json.dump(MANIFEST, fp, ensure_ascii=False, indent=2)
    shutil.rmtree(TMP_REPO, ignore_errors=True)
    os.makedirs(TMP_REPO)
    r = subprocess.run([AXY, "repo-add", os.path.join(STAGE, NAME), TMP_REPO], capture_output=True, text=True)
    if r.returncode != 0:
        print("repo-add FAILED:", r.stderr[:400], r.stdout[:400])
        sys.exit(1)
    print(r.stdout.strip()[:300])
    tmp_idx = json.load(open(os.path.join(TMP_REPO, "index.json")))
    idx = json.load(open(INDEX))
    have = {p["name"]: p for p in idx["packages"]}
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
