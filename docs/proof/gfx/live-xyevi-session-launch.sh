#!/bin/bash
# Запуск live-сессии axyevsi.
#   axy.installer=1 — графический установщик на весь экран (реальный режим доступен)
#   axy.demo=3      — установщик в демо-режиме (dry-run) для скриншотов
#   axy.demo=2/1    — демо-рабочий стол xyevi-shell
#   без параметров  — обычный live-рабочий стол xyevi
log() { echo "<2>[launch] $*" > /dev/kmsg; }
kmsgfile() { while IFS= read -r l; do echo "<2>[launch] $l" > /dev/kmsg; done; }
CMDLINE=$(cat /proc/cmdline 2>/dev/null)
MODE=desktop
case "$CMDLINE" in
  *axy.installer=1*) MODE=installer ;;
  *axy.demo=3*) MODE=installer_demo ;;
esac
log "start v14 (mode=$MODE)"
export PATH=/usr/bin:/usr/sbin:/bin:/sbin
export HOME=/root
export XDG_RUNTIME_DIR=/run/user/0
export SLINT_BACKEND=winit-software
mkdir -p "$XDG_RUNTIME_DIR" /tmp/.X11-unix 2>/dev/null
chmod 1777 /tmp/.X11-unix 2>/dev/null
rm -f /tmp/.X11-unix/X0 /tmp/.X0-lock
modprobe bochs 2>&1 | kmsgfile
sleep 1
log "dri: $(ls /dev/dri 2>/dev/null | tr '\n' ' ')"
for i in $(seq 1 10); do [ -e /dev/dri/card0 ] && break; sleep 1; done
/usr/bin/Xorg :0 -config /etc/X11/xorg.conf -logfile /tmp/Xorg.0.log -noreset > /tmp/xorg.out 2>&1 &
XPID=$!
log "xorg pid $XPID"
for i in $(seq 1 45); do
  [ -S /tmp/.X11-unix/X0 ] && break
  sleep 1
done
log "after loop socket=$(ls /tmp/.X11-unix 2>/dev/null | tr '\n' ' ')"
if ! kill -0 "$XPID" 2>/dev/null; then
  log "xorg dead; xorg.0.log tail:"
  tail -60 /tmp/Xorg.0.log 2>/dev/null | kmsgfile
  exit 1
fi
log "xorg alive"
export DISPLAY=:0
setxkbmap -query 2>&1 | kmsgfile
xrdb -merge /etc/X11/Xresources 2>/dev/null || true
if [ "$MODE" != "desktop" ]; then
  # tiling: установщик получает окно 1280x712 целиком
  mkdir -p /root/.config/xyevi
  cp /etc/xyevi/config.kdl /root/.config/xyevi/config.kdl
fi
/usr/bin/xyevi > /tmp/xyevi.log 2>&1 &
sleep 1
/usr/bin/xyevi-shell wallpaper > /tmp/xyevi-wallpaper.log 2>&1 &
sleep 1
if [ "$MODE" = "installer" ]; then
  # реальный режим доступен; переключатель в UI можно выключить (демо)
  /usr/bin/axyevsi-installer gui --real > /tmp/installer.log 2>&1 &
  log "installer started (gui --real)"
elif [ "$MODE" = "installer_demo" ]; then
  /usr/bin/axyevsi-installer gui > /tmp/installer.log 2>&1 &
  log "installer started (gui demo)"
else
  /usr/bin/xyevi-shell dock > /tmp/xyevi-dock.log 2>&1 &
  sleep 1
  if grep -q "axy.demo=2" /proc/cmdline 2>/dev/null; then
    /usr/bin/xyevi-shell demo2 > /tmp/xyevi-shell.log 2>&1 &
  elif grep -q "axy.demo=1" /proc/cmdline 2>/dev/null; then
    /usr/bin/xyevi-shell demo > /tmp/xyevi-shell.log 2>&1 &
  else
    /usr/bin/xyevi-shell > /tmp/xyevi-shell.log 2>&1 &
  fi
  sleep 1
  # приветственная карточка горячих клавиш (закрывается любой клавишей/кликом)
  /usr/bin/xyevi-shell hotkeys > /tmp/xyevi-hotkeys.log 2>&1 &
  sleep 1
  xterm -bg '#1B0710' -fg '#F2D9E0' -fa "DejaVu Sans Mono" -fs 10 -geometry 92x30 -e /usr/bin/bash -c 'L=/usr/share/axyevsi/ascii/logo-ansi.txt; if [ -f "$L" ]; then /usr/bin/fastfetch --logo "$L" --color-keys "#A83D5A" --color-title "#D04D6D" --color-separator "#7A1F3D"; else /usr/bin/fastfetch; fi; exec /usr/bin/bash' > /tmp/xterm.log 2>&1 &
fi
log "clients spawned"
sleep 10
log "--- xyevi.log ---"; tail -20 /tmp/xyevi.log 2>/dev/null | kmsgfile
log "--- xyevi-shell.log ---"; tail -20 /tmp/xyevi-shell.log 2>/dev/null | kmsgfile
log "--- xyevi-dock.log ---"; tail -10 /tmp/xyevi-dock.log 2>/dev/null | kmsgfile
log "--- xyevi-wallpaper.log ---"; tail -10 /tmp/xyevi-wallpaper.log 2>/dev/null | kmsgfile
log "--- installer.log ---"; tail -20 /tmp/installer.log 2>/dev/null | kmsgfile
log "--- xorg key lines ---"; grep -E 'VT|vt|modeset|screen|EE|WW|Fatal|modesetting' /tmp/Xorg.0.log 2>/dev/null | tail -25 | kmsgfile
wait "$XPID"
log "xorg exited"
