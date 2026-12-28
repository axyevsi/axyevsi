#!/usr/bin/env python3
"""demo=3 (installer showcase): skip xterm and force tiling mode so the installer gets the full 1280x712 window."""
import re

p = "/opt/axyroot/usr/bin/xyevi-session-launch"
s = open(p).read()
changed = False

# 1. skip xterm in demo=3
if "axy.demo=3_NOXTERM" not in s:
    m = re.search(r"\nxterm -bg .*?/tmp/xterm\.log 2>&1 &\n", s, re.S)
    assert m, "xterm block not found"
    block = m.group(0)
    wrapped = (
        '\nif grep -q "axy.demo=3" /proc/cmdline 2>/dev/null; then :; else # axy.demo=3_NOXTERM'
        + block
        + "fi\n"
    )
    s = s[: m.start()] + wrapped + s[m.end():]
    changed = True

# 2. force tiling config for demo=3 before starting xyevi
if "axy.demo=3_TILING" not in s:
    marker = "/usr/bin/xyevi > /tmp/xyevi.log 2>&1 &"
    assert marker in s, "xyevi start not found"
    inject = (
        'if grep -q "axy.demo=3" /proc/cmdline 2>/dev/null; then # axy.demo=3_TILING\n'
        "  mkdir -p /root/.config/xyevi; cp /etc/xyevi/config.kdl /root/.config/xyevi/config.kdl\n"
        "fi\n"
    )
    s = s.replace(marker, inject + marker, 1)
    changed = True

if changed:
    open(p, "w").write(s)
    print("patched: demo=3 no-xterm + tiling config")
else:
    print("already patched")
