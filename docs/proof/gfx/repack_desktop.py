#!/usr/bin/env python3
"""Repack xyevi + xyevi-shell (fresh binaries, version 0.2.1) and axyevsi-session into the repo."""
import json
import os
import shutil
import subprocess
import sys

REPO = "/opt/axysrc2/repo"
INDEX = os.path.join(REPO, "index.json")
SRC = "/opt/axysrc2"
AXY = os.path.join(SRC, "target/release/axy")
TMP_REPO = "/tmp/desk_repotmp"
STAGE = "/tmp/desk_stage"
VERSION = "0.2.1"


def stage_pkg(idx_have, name, files, version=VERSION):
    old = idx_have[name]
    m = dict(old)
    m["version"] = version
    m["release"] = 1
    d = os.path.join(STAGE, name)
    payload = os.path.join(d, "payload")
    shutil.rmtree(d, ignore_errors=True)
    for src, dst in files:
        target = os.path.join(payload, dst)
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copy2(src, target)
    with open(os.path.join(d, "manifest.json"), "w") as fp:
        json.dump(m, fp, ensure_ascii=False, indent=2)
    old_file = os.path.join(REPO, f"{name}-{old['version']}-{old['release']}.axy")
    return m, old_file


def main():
    idx = json.load(open(INDEX))
    have = {p["name"]: p for p in idx["packages"]}
    shutil.rmtree(STAGE, ignore_errors=True)
    os.makedirs(STAGE)
    items = []
    items.append(stage_pkg(have, "xyevi", [
        (os.path.join(SRC, "target/release/xyevi"), "usr/bin/xyevi"),
        (os.path.join(SRC, "desktop/xyevi/config.kdl"), "etc/xyevi/config.kdl"),
    ]))
    items.append(stage_pkg(have, "xyevi-shell", [
        (os.path.join(SRC, "target/release/xyevi-shell"), "usr/bin/xyevi-shell"),
    ]))
    # axyevsi-session
    sess = dict(have["axyevsi-session"])
    sess["version"] = VERSION
    sess["release"] = 1
    d = os.path.join(STAGE, "axyevsi-session")
    shutil.copytree("/tmp/session_pkg", os.path.join(d, "payload"))
    os.chmod(os.path.join(d, "payload/usr/bin/axyevsi-session"), 0o755)
    with open(os.path.join(d, "manifest.json"), "w") as fp:
        json.dump(sess, fp, ensure_ascii=False, indent=2)
    old_sess = have["axyevsi-session"]
    items.append((sess, os.path.join(REPO, f"axyevsi-session-{old_sess['version']}-{old_sess['release']}.axy")))

    shutil.rmtree(TMP_REPO, ignore_errors=True)
    os.makedirs(TMP_REPO)
    for m, old_file in items:
        r = subprocess.run([AXY, "repo-add", os.path.join(STAGE, m["name"]), TMP_REPO], capture_output=True, text=True)
        if r.returncode != 0:
            print("FAIL", m["name"], r.stderr[:300], r.stdout[:300])
            sys.exit(1)
        if old_file.endswith(tuple(f"{v}.axy" for v in [])):
            pass
        if os.path.basename(old_file) != f"{m['name']}-{m['version']}-{m['release']}.axy" and os.path.exists(old_file):
            os.remove(old_file)
    tmp_idx = json.load(open(os.path.join(TMP_REPO, "index.json")))
    for p in tmp_idx["packages"]:
        have[p["name"]] = p
    idx["packages"] = list(have.values())
    for f in os.listdir(TMP_REPO):
        if f.endswith(".axy"):
            shutil.copy2(os.path.join(TMP_REPO, f), os.path.join(REPO, f))
    json.dump(idx, open(INDEX, "w"), ensure_ascii=False, indent=2)
    print("MERGED desktop index=", len(idx["packages"]))


if __name__ == "__main__":
    main()
