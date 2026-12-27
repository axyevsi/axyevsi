#!/usr/bin/env python3
import subprocess, sys, re, os, glob
from collections import OrderedDict

LOCAL = "/var/lib/pacman/local"

def real_version(pkg):
    # exact match via pacman -Q (handles hyphenated names correctly)
    out = subprocess.run(["pacman","-Q",pkg],capture_output=True,text=True)
    if out.returncode != 0:
        return None
    line = out.stdout.strip().splitlines()[0] if out.stdout.strip() else ""
    # format: "<name> <version>-<rel>"
    if " " not in line:
        return None
    name, verrel = line.split(" ", 1)
    if name != pkg:
        return None
    parts = verrel.rsplit("-", 1)
    if len(parts) != 2:
        return None
    return parts[0]

def qi(pkg, field):
    out = subprocess.run(["pacman","-Qi",pkg],capture_output=True,text=True).stdout
    for line in out.splitlines():
        m = re.match(rf'^{re.escape(field)}\s*:\s*(.*)$', line)
        if m:
            return m.group(1).strip()
    return None

def norm(dep):
    dep = dep.strip()
    if not dep or dep=="None": return None
    dep = re.split(r'[<>=]', dep)[0].split(':')[0].strip()
    return dep or None

# exclusion: our base-14 real counterparts + build-only + skeleton packages
EXCLUDE = {"glibc","zlib","ncurses","bash","coreutils","readline","sqlite",
           "linux-api-headers","filesystem"}

targets = ["xorg-server","xorg-xinit","xterm","mesa","xkeyboard-config","ttf-dejavu",
           "xorg-setxkbmap","xorg-xrdb","xorg-xauth","xorg-xkbcomp","xorg-xmodmap",
           "xorg-fonts-encodings"]

seen = OrderedDict()
def resolve(p):
    if p in seen: return
    ver = real_version(p)
    if ver is None:
        return  # virtual/provided -> skip (satisfied by runtime libs of real pkgs)
    seen[p] = None
    deps_field = qi(p,"Depends On") or ""
    real_deps = []
    for d in deps_field.split():
        d = norm(d)
        if not d: continue
        if real_version(d) is None: continue
        real_deps.append(d)
        resolve(d)
    seen[p] = real_deps

for t in targets:
    if real_version(t) is None:
        print(f"[warn] not installed: {t}", file=sys.stderr)
        continue
    resolve(t)

pkgs = [p for p in seen if real_version(p)]
import_list = [p for p in pkgs if p not in EXCLUDE]

# topo order
order=[]; state={}
def topo(p):
    st=state.get(p,0)
    if st: return
    state[p]=1
    for d in seen.get(p,[]) or []:
        if d in seen and real_version(d): topo(d)
    state[p]=2; order.append(p)
for p in import_list: topo(p)
order=[p for p in order if p in import_list]

def isize(pkg):
    v = qi(pkg,"Installed Size")
    if not v: return 0
    num,unit=v.split()
    num=float(num)
    mult={"B":1,"KiB":1024,"MiB":1024**2,"GiB":1024**3}[unit]
    return int(num*mult)

total=sum(isize(p) for p in order)
lines=[]
for p in order:
    deps=[d for d in (seen.get(p) or []) if d in import_list]
    lines.append(f"{p}|{real_version(p)}|{' '.join(deps)}")
open("/tmp/x11_pkgs.txt","w").write("\n".join(lines)+"\n")

print(f"[ok] REAL closure={len(pkgs)}  IMPORT={len(order)}  total_installed={total/1024/1024:.0f} MiB", file=sys.stderr)
print("--- import list ---")
print(" ".join(order))
print("--- sizes (top 15) ---")
for p in sorted(order,key=lambda x:-isize(x))[:15]:
    print(f"  {p:24s} {isize(p)/1024/1024:6.1f} MiB")
print("(END)")
