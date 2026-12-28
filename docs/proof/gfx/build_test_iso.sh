#!/bin/bash
# build_test_iso.sh - test ISO with autotest hook (axy.autotest=1 boots straight into real CLI install)
set -u
ROOT=/opt/axyroot; STAGE=/opt/axystage; BIOS=/usr/lib/syslinux/bios; ISO=/opt/test14.iso
install -Dm755 /tmp/test-install.sh "$ROOT/usr/bin/axyevsi-test-install.sh"
cp -f "$STAGE/boot/isolinux/isolinux.cfg" /tmp/isolinux_v14.cfg
# hook at the very start of session launcher
python3 - <<'PY'
p='/opt/axyroot/usr/bin/xyevi-session-launch'
s=open(p).read()
if 'axy.autotest=1' not in s:
    marker='CMDLINE=$(cat /proc/cmdline 2>/dev/null)\n'
    assert marker in s
    s=s.replace(marker, marker+'if echo "$CMDLINE" | grep -q "axy.autotest=1"; then exec /usr/bin/axyevsi-test-install.sh; fi\n',1)
    open(p,'w').write(s)
print('test hook ok')
PY
rm -f "$STAGE/live/rootfs.squashfs"
mksquashfs "$ROOT" "$STAGE/live/rootfs.squashfs" -comp zstd -noappend -e boot -no-progress > /tmp/squash14.log 2>&1 || { echo SQUASH_FAIL; tail -5 /tmp/squash14.log; exit 1; }
ls -la "$STAGE/live/rootfs.squashfs"
MYBR=""; [ -f "$BIOS/isohdpfx.bin" ] && MYBR="-isohybrid-mbr $BIOS/isohdpfx.bin"
xorriso -as mkisofs -o "$ISO" -V AXYEVSI_WINE -R -J -joliet-long $MYBR \
  -b boot/isolinux/isolinux.bin -c boot/isolinux/boot.cat \
  -no-emul-boot -boot-load-size 4 -boot-info-table \
  "$STAGE" >/tmp/xorriso14.log 2>&1 || { echo XORRISO_FAIL; tail -5 /tmp/xorriso14.log; exit 1; }
chmod 644 "$ISO"; ls -la "$ISO"
echo TEST_ISO_OK
