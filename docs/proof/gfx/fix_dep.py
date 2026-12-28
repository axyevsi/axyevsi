#!/usr/bin/env python3
"""Remove deps from staged packages and re-add them to the repo index.
Usage: fix_dep.py <pkgname> [dep_to_drop ...]
"""
import json
import os
import shutil
import subprocess
import sys

REPO = "/opt/axysrc2/repo"
INDEX = os.path.join(REPO, "index.json")
STAGE_ROOT = "/opt/x11stage"
TMP_REPO = "/tmp/fix_repotmp"
AXY = "/opt/axysrc2/target/release/axy"


def main():
    name = sys.argv[1]
    drop = set(sys.argv[2:])
    stage = os.path.join(STAGE_ROOT, name)
    mp = os.path.join(stage, "manifest.json")
    m = json.load(open(mp))
    before = list(m["depends"])
    m["depends"] = [d for d in m["depends"] if d.split(">=")[0].split("=")[0] not in drop]
    print(name, "deps:", len(before), "->", len(m["depends"]), "dropped:", sorted(set(before) - set(m["depends"])))
    json.dump(m, open(mp, "w"), ensure_ascii=False, indent=2)
    shutil.rmtree(TMP_REPO, ignore_errors=True)
    os.makedirs(TMP_REPO)
    r = subprocess.run([AXY, "repo-add", stage, TMP_REPO], capture_output=True, text=True)
    if r.returncode != 0:
        print("repo-add FAILED:", r.stderr[:300])
        sys.exit(1)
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
