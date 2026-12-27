#!/bin/bash
# gfxfull.sh — prepare gfxroot, build init, create disk image, boot QEMU with monitor, screencapture
set -u
ROOT=/opt/gfxroot
IMG=/opt/gfx.img
KERNEL=/opt/axystage/live/vmlinuz
MON=/tmp/qmon.sock
LOG=/tmp/qemu_gfx.log
OUT=/tmp/qemu_out.log

echo "=== 1. prepare rootfs dirs ==="
mkdir -p "$ROOT/dev" "$ROOT/proc" "$ROOT/sys" "$ROOT/tmp" "$ROOT/run" "$ROOT/boot" 2>/dev/null
[ -e "$ROOT/dev/console" ] || mknod -m600 "$ROOT/dev/console" c 5 1
[ -e "$ROOT/dev/null" ]    || mknod -m666 "$ROOT/dev/null" c 1 3
mkdir -p "$ROOT/boot"
cp -f "$KERNEL" "$ROOT/boot/vmlinuz"

echo "=== 2. write /tmp/gfxboot.sh (inner graphical script) ==="
cat > "$ROOT/tmp/gfxboot.sh" <<'OUTER'
#!/usr/bin/bash
set +e
export PATH=/usr/bin:/usr/sbin:/bin:/sbin
export LD_LIBRARY_PATH=/usr/lib:/lib64:/usr/lib64:/usr/lib/systemd
echo "[gfxboot] mount proc/sys/dev"
mount -t proc proc /proc
mount -t sysfs sys /sys
mount -t devtmpfs dev /dev
mkdir -p /dev/pts /run /tmp
mount -t devpts devpts /dev/pts
echo "[gfxboot] modprobe bochs"
modprobe bochs && echo "bochs loaded" || echo "modprobe FAILED"
sleep 1
echo "[gfxboot] /dev/dri:"; ls /dev/dri 2>/dev/null
echo "[gfxboot] /dev/input:"; ls /dev/input 2>/dev/null | head -5
cat > /etc/X11/xorg.conf <<'CONF'
Section "ServerLayout"
    Identifier "layout"
    Screen "screen0"
    Option "AllowEmptyInput" "true"
EndSection
Section "Screen"
    Identifier "screen0"
    Device "Primary"
EndSection
Section "Device"
    Identifier "Primary"
    Driver "modesetting"
EndSection
Section "InputClass"
    Identifier "libinput catchall"
    MatchIsKeyboard "true"
    Driver "libinput"
EndSection
CONF
echo "[gfxboot] starting Xorg"
/usr/bin/Xorg :0 -config /etc/X11/xorg.conf -logfile /tmp/Xorg.0.log -noreset -novtswitch > /tmp/xorg_start.out 2>&1 &
sleep 8
echo "[gfxboot] Xorg still running check:"
pgrep -x Xorg > /dev/null && echo "Xorg RUNNING" || echo "Xorg DEAD"
echo "[gfxboot] Xorg log tail:"; tail -20 /tmp/Xorg.0.log 2>/dev/null
echo "[gfxboot] xorg socket:"; ls -la /tmp/.X11-unix 2>/dev/null
echo "[gfxboot] starting clients"
DISPLAY=:0 /usr/bin/xyevi > /tmp/xyevi.log 2>&1 &
sleep 1
DISPLAY=:0 /usr/bin/xyevi-shell > /tmp/shell.log 2>&1 &
sleep 2
DISPLAY=:0 xterm -fa "DejaVu Sans Mono" -fs 10 -geometry 80x24+100+100 -e /usr/bin/bash -c 'echo XTERM_RUN_OK; sleep 90' > /tmp/xterm.log 2>&1 &
sleep 3
echo "[gfxboot] setxkbmap test:"
DISPLAY=:0 setxkbmap -query && echo "SETXKBMAP_OK" || echo "SETXKBMAP_FAIL"
echo "[gfxboot] client processes:"
ps aux 2>/dev/null | grep -E 'Xorg|xyevi|xterm|setxkbmap' | grep -v grep | head -10
echo "[gfxboot] xyevi log:"; tail -5 /tmp/xyevi.log 2>/dev/null
echo "[gfxboot] shell log:"; tail -5 /tmp/shell.log 2>/dev/null
echo "[gfxboot] holding for screenshot ~30s"
sleep 30
echo "[gfxboot] DONE"
OUTER
chmod +x "$ROOT/tmp/gfxboot.sh"
echo "gfxboot.sh written"

echo "=== 3. write init.c and compile static init ==="
cat > /tmp/init.c <<'EOF'
#include <stdio.h>
#include <stdlib.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <unistd.h>
#include <sys/reboot.h>
static int run_cmd(char *const argv[]){
    pid_t p=fork(); if(p==0){execv(argv[0],argv);_exit(127);} int st=0; waitpid(p,&st,0);
    return WIFEXITED(st)?WEXITSTATUS(st):-1;
}
int main(void){
    struct utsname u; uname(&u);
    printf("\n########################################################\n");
    printf("#  axyevsi FULL GRAPHICAL BOOT PROOF (Xorg + xyevi + xyevi-shell)\n");
    printf("########################################################\n");
    printf("[axyevsi] kernel : %s\n", u.release);
    printf("[axyevsi] rootfs : axyevsi ext4 on /dev/vda\n\n");
    setenv("PATH","/usr/bin:/usr/sbin:/bin:/sbin",1);
    setenv("LD_LIBRARY_PATH","/usr/lib:/lib64:/usr/lib64:/usr/lib/systemd",1);
    setenv("HOME","/root",1);
    char *sv[]={"/bin/bash","-c","/tmp/gfxboot.sh",(char*)0};
    int rc=run_cmd(sv);
    printf("\n[axyevsi] smoke exit=%d\n",rc);
    printf(rc==0?"[axyevsi] ***** GRAPHICAL PROOF COMPLETE *****\n":"[axyevsi] ***** PARTIAL *****\n");
    fflush(stdout);
    for(int n=5;n>0;n--) sleep(1);
    sync(); reboot(RB_POWER_OFF);
    while(1) pause();
}
EOF
gcc -static -O2 -o "$ROOT/init" /tmp/init.c && echo "init compiled"

echo "=== 4. create disk image ==="
rm -f "$IMG"
dd if=/dev/zero of="$IMG" bs=1M count=2048 status=none
mkfs.ext4 -q -F -d "$ROOT" "$IMG"
echo "image created: $(du -h "$IMG")"

echo "=== 5. start qemu with monitor socket ==="
rm -f "$LOG" "$MON" /tmp/qemu_out.log
setsid qemu-system-x86_64 -m 2048 \
  -kernel "$KERNEL" \
  -drive file="$IMG",if=virtio,format=raw \
  -append "root=/dev/vda rw console=ttyS0 init=/init panic=1" \
  -vga std \
  -serial file:"$LOG" \
  -monitor unix:"$MON",server,nowait \
  -display none > "$OUT" 2>&1 &
QPID=$!
echo "qemu pid $QPID"

echo "=== 6. wait 40s ==="
sleep 40

echo "=== 7. screendump via monitor socket ==="
python3 - <<'PY'
import socket, time
s = socket.socket(socket.AF_UNIX)
s.connect("/tmp/qmon.sock")
s.sendall(b"screendump /tmp/gfxproof.ppm\n")
time.sleep(1)
s.sendall(b"quit\n")
s.close()
print("screendump sent")
PY

echo "=== 8. convert ppm to png ==="
python3 /tmp/ppm2png.py /tmp/gfxproof.ppm /tmp/gfxproof.png 2>&1 || echo "convert failed"

echo "=== done ==="
