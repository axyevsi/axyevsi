#!/usr/bin/env python3
"""Pack staged DE packages with `axy repo-add` into a temp repo and merge into main repo."""
import json
import os
import shutil
import subprocess
import sys

STAGE_ROOT = "/opt/x11stage"
REPO = "/opt/axysrc2/repo"
INDEX = os.path.join(REPO, "index.json")
TMP_REPO = "/tmp/de_repotmp"
AXY = "/opt/axysrc2/target/release/axy"


def main():
    names = json.load(open("/tmp/de_import_summary.json"))["names"]
    shutil.rmtree(TMP_REPO, ignore_errors=True)
    os.makedirs(TMP_REPO)
    done = []
    for i, n in enumerate(names, 1):
        stage = os.path.join(STAGE_ROOT, n)
        r = subprocess.run([AXY, "repo-add", stage, TMP_REPO], capture_output=True, text=True)
        if r.returncode != 0:
            print(f"[FAIL] repo-add {n}: {r.stderr.strip()[:200]}")
            continue
        done.append(n)
        if i % 20 == 0 or i == len(names):
            print(f"  repacked {i}/{len(names)}", flush=True)
    tmp_idx = json.load(open(os.path.join(TMP_REPO, "index.json")))
    new_pkgs = {p["name"]: p for p in tmp_idx["packages"]}
    idx = json.load(open(INDEX))
    have = {p["name"]: p for p in idx["packages"]}
    for n, p in new_pkgs.items():
        have[n] = p
    idx["packages"] = list(have.values())
    for f in os.listdir(TMP_REPO):
        if f.endswith(".axy"):
            shutil.copy2(os.path.join(TMP_REPO, f), os.path.join(REPO, f))
    json.dump(idx, open(INDEX, "w"), ensure_ascii=False, indent=2)
    axy_files = [f for f in os.listdir(REPO) if f.endswith(".axy")]
    print(f"MERGED new={len(new_pkgs)} failed={len(names) - len(done)} index={len(idx['packages'])} axy_files={len(axy_files)}")


if __name__ == "__main__":
    main()
