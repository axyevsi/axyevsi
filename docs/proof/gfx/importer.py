#!/usr/bin/env python3
"""Repackage host Arch packages into axyevsi .axy packages.
Reads /tmp/x11_pkgs.txt (pkg|version|deps...) produced by resolve3.py.
Builds /opt/x11stage/<pkg>/{manifest.json,payload/} for each.
"""
import os, sys, json, subprocess, shutil

STAGE_ROOT = "/opt/x11stage"
LIST = "/tmp/x11_pkgs.txt"

def ql(pkg):
    """Return list of absolute file paths owned by pkg (exclude pure dirs)."""
    out = subprocess.run(["pacman","-Ql",pkg],capture_output=True,text=True)
    if out.returncode != 0:
        raise RuntimeError(f"pacman -Ql {pkg} failed: {out.stderr}")
    files = []
    for line in out.stdout.splitlines():
        parts = line.split(None, 1)
        if len(parts) != 2:
            continue
        path = parts[1].strip()
        if path.endswith('/'):
            continue  # directory entry
        files.append(path)
    return files

def qi(pkg, field):
    out = subprocess.run(["pacman","-Qi",pkg],capture_output=True,text=True).stdout
    for line in out.splitlines():
        if line.startswith(field):
            head, _, val = line.partition(':')
            if head.strip() == field:
                return val.strip()
    return ""

def strip_epoch(v):
    # Arch version may look like "2:1.2.3" -> "1.2.3"
    return v.split(':',1)[1] if ':' in v else v

def main():
    entries = []
    for line in open(LIST):
        line = line.strip()
        if not line:
            continue
        pkg, ver, deps = (line.split('|') + ["",""])[:3]
        entries.append((pkg, strip_epoch(ver), deps.split()))

    import_names = {p for p,_,_ in entries}
    # sanity: version must not contain a space (would indicate a mis-parsed line)
    bad = [(p,v) for p,v,_ in entries if (' ' in v or not v)]
    if bad:
        print("[FATAL] malformed version in input list:", bad, file=sys.stderr)
        sys.exit(2)
    os.makedirs(STAGE_ROOT, exist_ok=True)

    summary = []
    for pkg, ver, deps in entries:
        stage = os.path.join(STAGE_ROOT, pkg)
        payload = os.path.join(stage, "payload")
        if os.path.isdir(stage):
            shutil.rmtree(stage)
        os.makedirs(payload, exist_ok=True)

        files = ql(pkg)
        copied = missing = 0
        for f in files:
            src = f  # absolute on host
            dst = payload + f
            try:
                if os.path.islink(src):
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    link = os.readlink(src)
                    if os.path.lexists(dst):
                        os.remove(dst)
                    os.symlink(link, dst)
                    copied += 1
                elif os.path.isfile(src):
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    shutil.copy2(src, dst)
                    copied += 1
                else:
                    missing += 1
            except Exception as e:
                missing += 1
                print(f"  [warn] {pkg}: {f}: {e}", file=sys.stderr)

        # depends: only intra-import names (bare), base libs are physically present
        dset = [d for d in deps if d in import_names]
        manifest = {
            "name": pkg,
            "version": ver,
            "release": 1,
            "description": (qi(pkg,"Description") or f"{pkg} (repackaged from Arch)")[:200],
            "arch": "x86_64",
            "license": qi(pkg,"Licenses") or "unknown",
            "url": qi(pkg,"URL") or "",
            "depends": dset,
            "provides": [],
            "conflicts": [],
            "files": [],
            "size": 0,
            "sha256": "",
        }
        with open(os.path.join(stage, "manifest.json"), "w") as fp:
            json.dump(manifest, fp, ensure_ascii=False, indent=2)
        summary.append((pkg, ver, copied, missing, len(dset)))

    print(f"[ok] staged {len(summary)} packages into {STAGE_ROOT}")
    tot = sum(s[2] for s in summary)
    print(f"[ok] total files copied = {tot}")
    miss = [s for s in summary if s[3]]
    if miss:
        print(f"[warn] {len(miss)} pkgs had missing files:")
        for p,v,c,m,d in miss:
            print(f"   {p}: copied {c}, missing {m}")

if __name__ == "__main__":
    main()
