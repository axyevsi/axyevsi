#!/bin/bash
# v14_prepare.sh - live rootfs: installer tools + new binaries + boot-to-installer menu
set -u
ROOT=/opt/axyroot; STAGE=/opt/axystage; ISO=/opt/axyevsi.iso; BIOS=/usr/lib/syslinux/bios
install -Dm755 /opt/axysrc2/target/release/axyevsi-installer "$ROOT/usr/bin/axyevsi-installer"
install -Dm755 /opt/axysrc2/target/release/axy "$ROOT/usr/bin/axy"
install -Dm644 /opt/axysrc2/installer/assets/axyevsi-installer.desktop "$ROOT/usr/share/applications/axyevsi-installer.desktop"
install -Dm755 /tmp/session-launch-v14.sh "$ROOT/usr/bin/xyevi-session-launch"

# tools for real installation (parted, mkfs.*, xfs/btrfs, grub tools, genfstab, dracut ...)
if [ ! -f "$ROOT/.v14_tools" ]; then
  echo "extracting paccache into live rootfs (keep existing files)..."
  n=0
  for f in /tmp/paccache/*.pkg.tar.zst; do
    bsdtar -xf "$f" -C "$ROOT" -k \
      --exclude '.PKGINFO' --exclude '.BUILDINFO' --exclude '.MTREE' \
      --exclude '.INSTALL' --exclude '.CHANGELOG' 2>/dev/null
    n=$((n+1))
  done
  touch "$ROOT/.v14_tools"
  echo "extracted $n packages"
fi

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

# local offline repo on the ISO (dracut dmsquash-live mounts it at /run/initramfs/live)
rm -rf "$STAGE/repo"; mkdir -p "$STAGE/repo"
cp -a /opt/axysrc2/repo/. "$STAGE/repo/"
ls "$STAGE/repo" | wc -l
du -sh "$STAGE/repo" "$ROOT" 2>/dev/null
