#!/usr/bin/env python3
"""Clean live rootfs from the bulk extraction, then add only tool closures needed by the installer."""
import glob
import os
import re
import shutil
import subprocess
import sys

ROOT = "/opt/axyroot"
CACHE = "/tmp/paccache"
REF = "/tmp/session-launch-v14.sh"  # files newer than this were created by the extraction
KEEP = {
    "usr/bin/axyevsi-installer",
    "usr/bin/axy",
    "usr/bin/xyevi-session-launch",
    "usr/share/applications/axyevsi-installer.desktop",
    ".v14_tools",
}
TOOLS = ["grub", "efibootmgr", "dosfstools", "xfsprogs", "btrfs-progs", "parted",
         "arch-install-scripts", "dracut", "e2fsprogs", "cpio"]


def read_info(arc):
    info = {"depend": [], "provides": []}
    out = subprocess.run(["bsdtar", "-xOf", arc, ".PKGINFO"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        m = re.match(r"^(depend|provides|pkgname)\s*=\s*(.*)$", line)
        if not m:
            continue
        k, v = m.group(1), m.group(2).strip()
        if isinstance(info.get(k), list):
            info[k].append(v)
        else:
            info[k] = v
    return info


def base(tok):
    return re.split(r"[<>=:]", tok.strip(), 1)[0].strip()


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "clean"
    if mode == "clean":
        ref_t = os.path.getmtime(REF)
        removed = 0
        # remove newly created files
        for dirpath, dirnames, filenames in os.walk(ROOT):
            rel_dir = os.path.relpath(dirpath, ROOT).replace("\\", "/")
            for fn in filenames:
                full = os.path.join(dirpath, fn)
                rel = (rel_dir + "/" + fn).lstrip("./")
                if rel in KEEP:
                    continue
                if os.path.islink(full):
                    continue
                try:
                    st = os.lstat(full)
                    # newly added files have ctime >= extraction start; original files are older
                    if st.st_ctime >= ref_t:
                        os.remove(full)
                        removed += 1
                except OSError:
                    pass
        print("removed new files:", removed)
        return

    # closure computation
    parsed = {}
    for arc in glob.glob(os.path.join(CACHE, "*.pkg.tar.zst")):
        info = read_info(arc)
        parsed[info["pkgname"]] = (arc, info)
    prov = {n: n for n in parsed}
    for n, (arc, info) in parsed.items():
        for pr in info["provides"]:
            b = base(pr)
            prov.setdefault(b, n)
    need = set()
    stack = list(TOOLS)
    while stack:
        n = stack.pop()
        if n in need:
            continue
        if n not in parsed:
            print("  [not in cache]", n)
            continue
        need.add(n)
        for d in parsed[n][1]["depend"]:
            b = base(d)
            target = b if b in parsed else prov.get(b)
            if target:
                stack.append(target)
    print("closure packages:", len(need))
    print(" ".join(sorted(need)))
    for n in sorted(need):
        arc = parsed[n][0]
        subprocess.run(["bsdtar", "-xf", arc, "-C", ROOT, "-k", "--exclude", ".PKGINFO",
                        "--exclude", ".BUILDINFO", "--exclude", ".MTREE", "--exclude", ".INSTALL",
                        "--exclude", ".CHANGELOG"], stderr=subprocess.DEVNULL)
    open(os.path.join(ROOT, ".v14_tools"), "w").write("tools closure: " + " ".join(sorted(need)) + "\n")
    print("extracted tools closure")


if __name__ == "__main__":
    main()
