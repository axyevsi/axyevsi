#!/usr/bin/env python3
"""Import Arch .pkg.tar.zst packages from /tmp/paccache into axyevsi stage.

Only packages whose name is not already present in the repo index are imported.
Usage: import_de.py [--max-disk-mb N]
"""
import glob
import json
import os
import re
import shutil
import subprocess
import sys

CACHE = "/tmp/paccache"
STAGE_ROOT = "/opt/x11stage"
REPO = "/opt/axysrc2/repo"
INDEX = os.path.join(REPO, "index.json")
TMP_REPO = "/tmp/de_repotmp"
AXY = "/opt/axysrc2/target/release/axy"


def read_pkginfo(arc):
    out = subprocess.run(
        ["bsdtar", "-xOf", arc, ".PKGINFO"], capture_output=True, text=True, check=True
    ).stdout
    info = {"depend": [], "provides": [], "license": [], "conflict": [], "optdepend": []}
    for line in out.splitlines():
        if not line or line.startswith("#"):
            continue
        m = re.match(r"^(\w+)\s*=\s*(.*)$", line)
        if not m:
            continue
        k, v = m.group(1), m.group(2).strip()
        if k in info and isinstance(info[k], list):
            info[k].append(v)
        else:
            info[k] = v
    return info


def dep_base(tok):
    # strip version requirements: foo>=1.2, libfoo.so=1-64, bar<3
    return re.split(r"[<>=]", tok.strip(), 1)[0].strip()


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
    existing = {p["name"] for p in idx["packages"]}
    prov_map_repo = {}
    for p in idx["packages"]:
        for pr in p.get("provides", []) or []:
            prov_map_repo.setdefault(dep_base(pr), p["name"])

    arcs = sorted(glob.glob(os.path.join(CACHE, "*.pkg.tar.zst")))
    print(f"archives in cache: {len(arcs)}")
    parsed = {}
    for arc in arcs:
        info = read_pkginfo(arc)
        name = info.get("pkgname")
        if not name:
            print("  [warn] no pkgname in", arc)
            continue
        parsed[name] = (arc, info)
    print(f"parsed packages: {len(parsed)}")

    new_names = sorted(n for n in parsed if n not in existing)
    new_set = set(new_names)
    print(f"new packages: {len(new_names)} (existing {len(parsed) - len(new_names)})")

    # base name -> provider map among all closure packages (name wins, then provides)
    prov_map = {n: n for n in parsed if n in existing or n in new_set}
    for n in sorted(parsed):
        if n not in existing and n not in new_set:
            continue
        for pr in parsed[n][1]["provides"]:
            b = dep_base(pr)
            if b and b not in prov_map:
                prov_map[b] = n

    def resolve_dep(tok):
        b = dep_base(tok)
        if not b:
            return None
        if b in existing:
            return b
        if b in new_set:
            return b
        if b in prov_map:
            return prov_map[b]
        if b in prov_map_repo:
            return prov_map_repo[b]
        return None

    os.makedirs(STAGE_ROOT, exist_ok=True)
    unresolved = {}
    manifests = {}
    for n in new_names:
        arc, info = parsed[n]
        deps = []
        for d in info["depend"]:
            r = resolve_dep(d)
            if r is None:
                unresolved.setdefault(d, []).append(n)
            elif r != n and r not in deps:
                deps.append(r)
        provides = []
        for pr in info["provides"]:
            b = dep_base(pr)
            if b and b != n and b not in provides:
                provides.append(b)
        ver, rel = ver_parts(str(info.get("pkgver", "0-1")))
        stage = os.path.join(STAGE_ROOT, n)
        if os.path.isdir(stage):
            shutil.rmtree(stage)
        payload = os.path.join(stage, "payload")
        os.makedirs(payload, exist_ok=True)
        subprocess.run(
            [
                "bsdtar", "-xf", arc, "-C", payload,
                "--exclude", ".PKGINFO", "--exclude", ".BUILDINFO",
                "--exclude", ".MTREE", "--exclude", ".INSTALL",
                "--exclude", ".CHANGELOG",
            ],
            check=True,
        )
        m = {
            "name": n,
            "version": ver,
            "release": rel,
            "description": (info.get("pkgdesc") or f"{n} (Arch Linux)")[:300],
            "arch": info.get("arch", "x86_64"),
            "license": " AND ".join(info["license"]) or "unknown",
            "url": info.get("url", ""),
            "depends": sorted(deps),
            "provides": provides,
            "conflicts": [],
            "files": [],
            "size": 0,
            "sha256": "",
        }
        with open(os.path.join(stage, "manifest.json"), "w") as fp:
            json.dump(m, fp, ensure_ascii=False, indent=2)
        manifests[n] = m
        print(f"[stage] {n} {ver}-{rel} deps={len(deps)} provides={len(provides)}", flush=True)

    if unresolved:
        print("UNRESOLVED deps (%d):" % len(unresolved))
        for d, users in sorted(unresolved.items()):
            print(f"  {d} <- {', '.join(users[:4])}{'...' if len(users) > 4 else ''}")
    json.dump(
        {"names": new_names, "unresolved": sorted(unresolved)},
        open("/tmp/de_import_summary.json", "w"),
        indent=2,
    )
    print("STAGE_DONE")


if __name__ == "__main__":
    main()
