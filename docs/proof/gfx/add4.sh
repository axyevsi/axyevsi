#!/bin/bash
set -u
python3 /tmp/import4.py || exit 1
AXY=/opt/axysrc2/target/release/axy
REPO=/opt/axysrc2/repo
STAGE=/opt/x11stage
for p in libxfixes libxi libxinerama libxcursor; do
  "$AXY" repo-add "$STAGE/$p" "$REPO" >/tmp/ra_$p.log 2>&1 && echo "repo-add $p OK" || { echo "repo-add $p FAIL"; tail -5 /tmp/ra_$p.log; exit 1; }
done
ls "$REPO"/*.axy | wc -l
export AXY_ROOT=/opt/gfxroot AXY_REPOS="file://$REPO"
"$AXY" sync >/tmp/sync4.log 2>&1 && echo "SYNC OK" || { echo SYNC_FAIL; cat /tmp/sync4.log; exit 1; }
"$AXY" install libxfixes libxi libxinerama libxcursor > /tmp/i_xi.log 2>&1 && echo "INSTALL OK" || { echo INSTALL_FAIL; tail -30 /tmp/i_xi.log; exit 1; }
echo '--- installed count ---'
"$AXY" list 2>/dev/null | wc -l
echo '--- libs in gfxroot ---'
for f in libXfixes.so.3 libXi.so.6 libXcursor.so.1 libXinerama.so.1; do printf '%s: ' "$f"; ls -la /opt/gfxroot/usr/lib/$f 2>/dev/null | awk '{print $NF, $(NF-2)}'; done