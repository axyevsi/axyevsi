#!/bin/sh
# bootstrap/chroot-enter.sh — войти в собранную базовую систему.
set -eu
ROOT="${1:-/mnt/axyevsi}"

mount --bind /dev  "$ROOT/dev"  2>/dev/null || true
mount -t proc proc "$ROOT/proc" 2>/dev/null || true
mount -t sysfs sys "$ROOT/sys"  2>/dev/null || true
mount -t tmpfs tmpfs "$ROOT/run" 2>/dev/null || true

echo "==> entering chroot at $ROOT"
exec chroot "$ROOT" /usr/bin/bash
