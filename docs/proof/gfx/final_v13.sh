#!/bin/bash
# final_v13.sh - live ISO with graphical installer (axyevsi-installer) in rootfs + demo=3 screenshot
set -u
ROOT=/opt/axyroot; STAGE=/opt/axystage; ISO=/opt/axyevsi.iso; BIOS=/usr/lib/syslinux/bios
install -Dm755 /opt/axysrc2/target/release/xyevi "$ROOT/usr/bin/xyevi"
install -Dm755 /opt/axysrc2/target/release/xyevi-shell "$ROOT/usr/bin/xyevi-shell"
install -Dm755 /opt/axysrc2/target/release/axyevsi-installer "$ROOT/usr/bin/axyevsi-installer"
install -Dm644 /opt/axysrc2/installer/assets/axyevsi-installer.desktop "$ROOT/usr/share/applications/axyevsi-installer.desktop"
install -Dm755 /opt/axysrc2/target/release/xyevi /opt/gfxroot/usr/bin/xyevi
install -Dm755 /opt/axysrc2/target/release/xyevi-shell /opt/gfxroot/usr/bin/xyevi-shell

# demo=3 -> запустить графический установщик (dry-run) для скриншота live-сессии
python3 - <<'PY'
p='/opt/axyroot/usr/bin/xyevi-session-launch'
s=open(p).read()
if 'axy.demo=3' not in s:
    old='''if grep -q "axy.demo=2" /proc/cmdline 2>/dev/null; then
  /usr/bin/xyevi-shell demo2 > /tmp/xyevi-shell.log 2>&1 &'''
    new='''if grep -q "axy.demo=3" /proc/cmdline 2>/dev/null; then
  /usr/bin/axyevsi-installer gui > /tmp/installer.log 2>&1 &
elif grep -q "axy.demo=2" /proc/cmdline 2>/dev/null; then
  /usr/bin/xyevi-shell demo2 > /tmp/xyevi-shell.log 2>&1 &'''
    assert old in s, 'session launcher pattern not found'
    open(p,'w').write(s.replace(old,new))
print('session launcher patched for demo=3')
PY
# demo=3: не запускать xterm, чтобы установщик занял весь экран
[ -f /tmp/patch_demo3_no_xterm.py ] && python3 /tmp/patch_demo3_no_xterm.py

build_iso() {
  local MYBR=""; [ -f "$BIOS/isohdpfx.bin" ] && MYBR="-isohybrid-mbr $BIOS/isohdpfx.bin"
  xorriso -as mkisofs -o "$ISO" -V AXYEVSI_WINE -R -J -joliet-long $MYBR \
    -b boot/isolinux/isolinux.bin -c boot/isolinux/boot.cat \
    -no-emul-boot -boot-load-size 4 -boot-info-table \
    "$STAGE" >/tmp/xorriso_v13.log 2>&1
  chmod 644 "$ISO"
}
rm -f "$STAGE/live/rootfs.squashfs"
mksquashfs "$ROOT" "$STAGE/live/rootfs.squashfs" -comp zstd -noappend -e boot -no-progress > /tmp/squash_v13.log 2>&1 \
  || { echo SQUASH_FAIL; exit 1; }

shot_installer() {
  local out="$1"; local LOG=/tmp/qemu_v13.log; local MON=/tmp/qmon_v13.sock; local OUT=/tmp/qemu_v13_out.log
  rm -f "$LOG" "$MON" "/tmp/$out.ppm" "/tmp/$out.png"
  setsid qemu-system-x86_64 -m 2048 -cdrom /opt/axyevsi.iso -boot d -vga std \
    -serial file:"$LOG" -monitor unix:"$MON",server,nowait -display none > "$OUT" 2>&1 &
  for i in $(seq 1 55); do sleep 5; if grep -qa 'xorg key lines' "$LOG" 2>/dev/null; then echo "$out marker ~$((i*5))s"; break; fi; done
  sleep 22
  sudo python3 - "$MON" "$out" <<'PY'
import socket, time, sys
mon, out = sys.argv[1], sys.argv[2]
s=socket.socket(socket.AF_UNIX); s.connect(mon)
s.sendall(('screendump /tmp/%s.ppm\n' % out).encode()); time.sleep(1)
s.sendall(b'quit\n'); s.close()
PY
  sleep 2
  if [ -f "/tmp/$out.ppm" ]; then python3 /tmp/ppm2png.py "/tmp/$out.ppm" "/tmp/$out.png"; ls -la "/tmp/$out.png"; else echo "NO_PPM $out"; fi
}

cp -f "$STAGE/boot/isolinux/isolinux.cfg" /tmp/isolinux.cfg.bak13
sed -i 's#APPEND console=tty0 console=ttyS0 quiet loglevel=3#APPEND console=tty0 console=ttyS0 quiet loglevel=3 axy.demo=3#' "$STAGE/boot/isolinux/isolinux.cfg"
build_iso; shot_installer v13_installer
cp -f /tmp/isolinux.cfg.bak13 "$STAGE/boot/isolinux/isolinux.cfg"
build_iso && echo ISO_FINAL_OK
echo FINAL_V13_DONE
