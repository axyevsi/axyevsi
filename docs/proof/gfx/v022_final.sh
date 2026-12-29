#!/bin/bash
# v022_final.sh - live-ISO v0.2.2: фирменное меню загрузчика, установщик на весь экран
set -u
ROOT=/opt/axyroot; STAGE=/opt/axystage; ISO=/opt/axyevsi.iso; BIOS=/usr/lib/syslinux/bios
install -Dm755 /opt/axysrc2/target/release/axyevsi-installer "$ROOT/usr/bin/axyevsi-installer"
install -Dm755 /opt/axysrc2/target/release/axy "$ROOT/usr/bin/axy"
install -Dm755 /opt/axysrc2/target/release/xyevi "$ROOT/usr/bin/xyevi"
install -Dm755 /opt/axysrc2/target/release/xyevi-shell "$ROOT/usr/bin/xyevi-shell"
rm -f "$ROOT/usr/bin/axyevsi-test-install.sh"
install -Dm755 /tmp/session-launch-v14.sh "$ROOT/usr/bin/xyevi-session-launch"
sed -i 's/\r$//' "$ROOT/usr/bin/xyevi-session-launch"

bash /tmp/gen_splash.sh "$STAGE/boot/isolinux/splash.png"
cat > "$STAGE/boot/isolinux/isolinux.cfg" <<'EOF'
UI vesamenu.c32
MENU TITLE axyevsi 0.2.2 (wine)
MENU RESOLUTION 1024 768
MENU BACKGROUND /boot/isolinux/splash.png
MENU WIDTH 72
MENU MARGIN 10
MENU ROWS 6
MENU TABMSGROW 20
MENU CMDLINEROW 20
MENU TIMEOUTROW 24
MENU COLOR SCREEN 37;40 #00000000 #00000000 none
MENU COLOR BORDER 37;40 #00000000 #00000000 none
MENU COLOR TITLE 37;40 #fff2d9e0 #00000000 none
MENU COLOR SEL 30;47 #ffffffff #e6a83d5a std
MENU COLOR UNSEL 37;40 #ffd98a9b #00000000 none
MENU COLOR HOTKEY 1;37;44 #fff2d9e0 #00000000 none
MENU COLOR TIMEOUT_MSG 37;40 #ffd98a9b #00000000 none
MENU COLOR TIMEOUT 37;40 #fff2d9e0 #00000000 none
TIMEOUT 80
DEFAULT install

LABEL install
  MENU LABEL Install axyevsi 0.2.2
  LINUX /live/vmlinuz
  INITRD /live/initramfs.img
  APPEND console=tty0 console=ttyS0 quiet loglevel=3 axy.installer=1 rd.live.image rd.live.dir=live rd.live.squashimg=rootfs.squashfs root=live:CDLABEL=AXYEVSI_WINE

LABEL live
  MENU LABEL Live desktop (try without installing)
  LINUX /live/vmlinuz
  INITRD /live/initramfs.img
  APPEND console=tty0 console=ttyS0 quiet loglevel=3 rd.live.image rd.live.dir=live rd.live.squashimg=rootfs.squashfs root=live:CDLABEL=AXYEVSI_WINE

LABEL local
  MENU LABEL Boot installed system from hard disk
  LOCALBOOT 0x80

LABEL safe
  MENU LABEL Safe mode (nomodeset)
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
removed=0
for f in os.listdir(repo):
    if f.endswith('.axy') and f not in need:
        os.remove(os.path.join(repo,f)); removed+=1
print('removed stale axy:', removed, 'files:', len([f for f in os.listdir(repo) if f.endswith('.axy')]))
PY
rm -rf "$STAGE/repo"; cp -a /opt/axysrc2/repo "$STAGE/repo"
rm -f "$STAGE/live/rootfs.squashfs"
mksquashfs "$ROOT" "$STAGE/live/rootfs.squashfs" -comp zstd -noappend -e boot -no-progress > /tmp/squash21f.log 2>&1 || { echo SQUASH_FAIL; tail -5 /tmp/squash21f.log; exit 1; }
MYBR=""; [ -f "$BIOS/isohdpfx.bin" ] && MYBR="-isohybrid-mbr $BIOS/isohdpfx.bin"
xorriso -as mkisofs -o "$ISO" -V AXYEVSI_WINE -R -J -joliet-long $MYBR \
  -b boot/isolinux/isolinux.bin -c boot/isolinux/boot.cat \
  -no-emul-boot -boot-load-size 4 -boot-info-table \
  "$STAGE" >/tmp/xorriso21f.log 2>&1 || { echo XORRISO_FAIL; tail -5 /tmp/xorriso21f.log; exit 1; }
chmod 644 "$ISO"; ls -la "$ISO"; sha256sum "$ISO" | tee /tmp/iso_sha256.txt
echo FINAL_V21_OK
