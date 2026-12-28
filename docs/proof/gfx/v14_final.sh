#!/bin/bash
# v14_final.sh - финальный live-ISO v0.2.0: загрузка сразу в графический установщик
set -u
ROOT=/opt/axyroot; STAGE=/opt/axystage; ISO=/opt/axyevsi.iso; BIOS=/usr/lib/syslinux/bios
install -Dm755 /opt/axysrc2/target/release/axyevsi-installer "$ROOT/usr/bin/axyevsi-installer"
install -Dm755 /opt/axysrc2/target/release/axy "$ROOT/usr/bin/axy"
install -Dm755 /opt/axysrc2/target/release/xyevi "$ROOT/usr/bin/xyevi"
install -Dm755 /opt/axysrc2/target/release/xyevi-shell "$ROOT/usr/bin/xyevi-shell"
# чистим тестовый хук и ставим чистый лаунчер сессии
rm -f "$ROOT/usr/bin/axyevsi-test-install.sh"
install -Dm755 /tmp/session-launch-v14.sh "$ROOT/usr/bin/xyevi-session-launch"
sed -i 's/\r$//' "$ROOT/usr/bin/xyevi-session-launch"

cat > "$STAGE/boot/isolinux/isolinux.cfg" <<'EOF'
UI vesamenu.c32
MENU TITLE axyevsi live
TIMEOUT 30
DEFAULT install

LABEL install
  MENU LABEL Установка axyevsi
  LINUX /live/vmlinuz
  INITRD /live/initramfs.img
  APPEND console=tty0 console=ttyS0 quiet loglevel=3 axy.installer=1 rd.live.image rd.live.dir=live rd.live.squashimg=rootfs.squashfs root=live:CDLABEL=AXYEVSI_WINE

LABEL live
  MENU LABEL axyevsi live (рабочий стол)
  LINUX /live/vmlinuz
  INITRD /live/initramfs.img
  APPEND console=tty0 console=ttyS0 quiet loglevel=3 rd.live.image rd.live.dir=live rd.live.squashimg=rootfs.squashfs root=live:CDLABEL=AXYEVSI_WINE

LABEL safe
  MENU LABEL axyevsi live (safe mode)
  LINUX /live/vmlinuz
  INITRD /live/initramfs.img
  APPEND nomodeset rd.live.image rd.live.dir=live rd.live.squashimg=rootfs.squashfs root=live:CDLABEL=AXYEVSI_WINE
EOF

# чистим устаревшие .axy (не входящие в индекс)
python3 - <<'PY'
import json, os
repo='/opt/axysrc2/repo'
idx=json.load(open(os.path.join(repo,'index.json')))
need={f"{p['name']}-{p['version']}-{p['release']}.axy" for p in idx['packages']}
# точное имя файла может отличаться из-за epoch-нормализации: оставляем по префиксу name-
prefixes={p['name']+'-' for p in idx['packages']}
removed=0
for f in os.listdir(repo):
    if not f.endswith('.axy'): continue
    if f in need: continue
    # файл устарел, если нет пакета с таким именем и версией, совпадающей с индексом
    name=None
    for p in idx['packages']:
        # repo-add naming: name-version-release.axy (version without epoch)
        if f == f"{p['name']}-{p['version']}-{p['release']}.axy":
            name=f; break
    if name is None:
        os.remove(os.path.join(repo,f)); removed+=1
print('removed stale axy:', removed, 'files:', len([f for f in os.listdir(repo) if f.endswith('.axy')]))
PY
rm -rf "$STAGE/repo"; cp -a /opt/axysrc2/repo "$STAGE/repo"
rm -f "$STAGE/live/rootfs.squashfs"
mksquashfs "$ROOT" "$STAGE/live/rootfs.squashfs" -comp zstd -noappend -e boot -no-progress > /tmp/squash14f.log 2>&1 || { echo SQUASH_FAIL; tail -5 /tmp/squash14f.log; exit 1; }
MYBR=""; [ -f "$BIOS/isohdpfx.bin" ] && MYBR="-isohybrid-mbr $BIOS/isohdpfx.bin"
xorriso -as mkisofs -o "$ISO" -V AXYEVSI_WINE -R -J -joliet-long $MYBR \
  -b boot/isolinux/isolinux.bin -c boot/isolinux/boot.cat \
  -no-emul-boot -boot-load-size 4 -boot-info-table \
  "$STAGE" >/tmp/xorriso14f.log 2>&1 || { echo XORRISO_FAIL; tail -5 /tmp/xorriso14f.log; exit 1; }
chmod 644 "$ISO"; ls -la "$ISO"; sha256sum "$ISO" | tee /tmp/iso_sha256.txt
echo FINAL_V14_OK
