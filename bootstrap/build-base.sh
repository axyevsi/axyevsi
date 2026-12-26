#!/bin/sh
# bootstrap/build-base.sh — собрать базовую систему axyevsi в chroot-каталоге.
#
# ВНИМАНИЕ: запускать на Linux-хосте как root (или в отдельной VM).
# Скрипт собирает пакеты из recipes/ в порядке зависимостей через axybuild,
# кладёт результат в ./repo, затем ставит базовый набор в $ROOT через axy.
#
# Использование:
#   sudo ./bootstrap/build-base.sh /mnt/axyevsi
#
set -eu

ROOT="${1:-/mnt/axyevsi}"
HERE="$(cd "$(dirname "$0")/.." && pwd)"
REPO="$HERE/repo"
WORK="$HERE/work"
AXYBUILD="${AXYBUILD:-$HERE/target/release/axybuild}"
AXY="${AXY:-$HERE/target/release/axy}"

echo "==> bootstrap root: $ROOT"
echo "==> recipes: $HERE/recipes"

# Базовый набор в порядке сборки (зависимости раньше зависимых).
BASE_PKGS="linux-libc-headers glibc zlib ncurses bash coreutils"

mkdir -p "$ROOT" "$REPO" "$WORK"

# 1. Собрать базовые пакеты.
echo "==> building base packages..."
for pkg in $BASE_PKGS; do
    rec="$HERE/recipes/$pkg.axyscript"
    [ -f "$rec" ] || { echo "skip $pkg (no recipe)"; continue; }
    echo "--> $pkg"
    "$AXYBUILD" build "$rec" --repo "$REPO" --work "$WORK"
done

# 2. Поставить базовый набор в $ROOT.
echo "==> installing base set into $ROOT ..."
AXY_ROOT="$ROOT" AXY_REPOS="file://$REPO" "$AXY" sync
AXY_ROOT="$ROOT" AXY_REPOS="file://$REPO" "$AXY" install $BASE_PKGS

# 3. Минимальная структура каталогов.
echo "==> creating directory skeleton..."
mkdir -p "$ROOT"/{dev,proc,sys,run,tmp,etc,root,home,var/{log,lib,spool},usr/{bin,sbin,lib,share}}
chmod 1777 "$ROOT/tmp"

# 4. /etc/os-release
cat > "$ROOT/etc/os-release" <<EOF
NAME="axyevsi"
ID=axyevsi
PRETTY_NAME="axyevsi Linux"
VERSION="0.1 (wine)"
HOME_URL="https://axyevsi.org"
EOF

echo "==> base bootstrap done."
echo "    chroot: sudo chroot $ROOT /usr/bin/bash"
