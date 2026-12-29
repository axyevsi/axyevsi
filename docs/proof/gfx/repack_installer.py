#!/usr/bin/env python3
"""Rebuild only the axyevsi-installer package from target/release and merge into repo."""
import json
import os
import shutil
import subprocess
import sys

REPO = "/opt/axysrc2/repo"
INDEX = os.path.join(REPO, "index.json")
TMP_REPO = "/tmp/inst_repotmp"
STAGE = "/tmp/inst_stage2"
SRC = "/opt/axysrc2"
AXY = os.path.join(SRC, "target/release/axy")


def main():
    idx = json.load(open(INDEX))
    have = {p["name"]: p for p in idx["packages"]}
    m = dict(have["axyevsi-installer"])
    m["version"] = "0.2.2"
    m["release"] = 1
    old_m = have["axyevsi-installer"]
    old_file = os.path.join(REPO, f"axyevsi-installer-{old_m['version']}-{old_m['release']}.axy")
    shutil.rmtree(STAGE, ignore_errors=True)
    payload = os.path.join(STAGE, "axyevsi-installer", "payload")
    os.makedirs(os.path.join(payload, "usr/bin"))
    os.makedirs(os.path.join(payload, "usr/share/applications"))
    shutil.copy2(os.path.join(SRC, "target/release/axyevsi-installer"), os.path.join(payload, "usr/bin/axyevsi-installer"))
    shutil.copy2(os.path.join(SRC, "installer/assets/axyevsi-installer.desktop"), os.path.join(payload, "usr/share/applications/axyevsi-installer.desktop"))
    with open(os.path.join(STAGE, "axyevsi-installer", "manifest.json"), "w") as fp:
        json.dump(m, fp, ensure_ascii=False, indent=2)
    shutil.rmtree(TMP_REPO, ignore_errors=True)
    os.makedirs(TMP_REPO)
    r = subprocess.run([AXY, "repo-add", os.path.join(STAGE, "axyevsi-installer"), TMP_REPO], capture_output=True, text=True)
    if r.returncode != 0:
        print("FAIL", r.stderr[:400], r.stdout[:400])
        sys.exit(1)
    tmp_idx = json.load(open(os.path.join(TMP_REPO, "index.json")))
    for p in tmp_idx["packages"]:
        have[p["name"]] = p
    idx["packages"] = list(have.values())
    for f in os.listdir(TMP_REPO):
        if f.endswith(".axy"):
            shutil.copy2(os.path.join(TMP_REPO, f), os.path.join(REPO, f))
    if old_m["version"] != m["version"] and os.path.exists(old_file):
        os.remove(old_file)
    json.dump(idx, open(INDEX, "w"), ensure_ascii=False, indent=2)
    print("MERGED installer index=", len(idx["packages"]))


if __name__ == "__main__":
    main()
