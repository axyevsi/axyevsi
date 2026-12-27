#!/usr/bin/env python3
import os, sys, json, subprocess, shutil
STAGE_ROOT = "/opt/x11stage"
PKGS = [("yyjson", [], "yyjson"), ("fastfetch", ["yyjson"], "fastfetch")]
def pkgver(pkg):
    v = subprocess.run(["pacman","-Q",pkg],capture_output=True,text=True).stdout.split()[1]
    v = v.split(':',1)[-1]
    if v.count('-') == 1 and v.rsplit('-',1)[1].isdigit():
        v = v.rsplit('-',1)[0]
    return v
def ql(pkg):
    out = subprocess.run(["pacman","-Ql",pkg],capture_output=True,text=True)
    if out.returncode != 0: raise RuntimeError(out.stderr)
    r=[]
    for ln in out.stdout.splitlines():
        parts=ln.split(None,1)
        if len(parts)==2 and not parts[1].strip().endswith('/'):
            r.append(parts[1].strip())
    return r
def qi(pkg, field):
    for line in subprocess.run(["pacman","-Qi",pkg],capture_output=True,text=True).stdout.splitlines():
        h,_,v=line.partition(':')
        if h.strip()==field: return v.strip()
    return ""
for pkg, deps, _ in PKGS:
    ver = pkgver(pkg)
    stage = os.path.join(STAGE_ROOT, pkg); payload = os.path.join(stage, "payload")
    if os.path.isdir(stage): shutil.rmtree(stage)
    os.makedirs(payload, exist_ok=True)
    copied=0
    for f in ql(pkg):
        dst=payload+f; os.makedirs(os.path.dirname(dst), exist_ok=True)
        if os.path.islink(f):
            if os.path.lexists(dst): os.remove(dst)
            os.symlink(os.readlink(f), dst); copied+=1
        elif os.path.isfile(f):
            shutil.copy2(f, dst); copied+=1
    m={"name":pkg,"version":ver,"release":1,"description":(qi(pkg,"Description") or pkg)[:200],
       "arch":"x86_64","license":qi(pkg,"Licenses") or "unknown","url":qi(pkg,"URL") or "",
       "depends":deps,"provides":[],"conflicts":[],"files":[],"size":0,"sha256":""}
    json.dump(m, open(os.path.join(stage,"manifest.json"),"w"), ensure_ascii=False, indent=2)
    print("[ok]", pkg, ver, "files", copied, "depends", deps)