#!/bin/bash
# gui_final_test.sh — полный сквозной тест финального ISO: GUI-установка → «Перезагрузить» → рабочий стол с диска
set -u
IMG=/home/agent/gui_final.img
LOG=/tmp/gui_final_qemu.log
sudo pkill -f qmp_gui.sock 2>/dev/null; sudo pkill -f qmp_final.sock 2>/dev/null; sleep 1
sudo rm -f /tmp/qmp_final.sock /tmp/gf_*.ppm /tmp/gf_*.png "$IMG"
truncate -s 20G "$IMG"
sudo setsid qemu-system-x86_64 -m 2048 -smp 2 -cdrom /opt/axyevsi.iso -boot once=d \
  -drive file="$IMG",if=virtio,format=raw,cache=unsafe -vga std \
  -qmp unix:/tmp/qmp_final.sock,server,nowait -usb -device usb-tablet -display none -no-reboot > "$LOG" 2>&1 &
echo "waiting for installer..."
sleep 178
sudo env QMP_SOCK=/tmp/qmp_final.sock python3 /tmp/qmpgui.py shot gf_s1 click 1191 756 sleep 1.2 click 364 240 sleep 0.6 shot gf_s2 click 1191 756 sleep 1.2 shot gf_s3 click 1191 756 sleep 1.2 click 600 397 sleep 0.3 type axyevsi sleep 0.4 shot gf_s4 click 1162 756 sleep 1.2 shot gf_s5 click 1135 756
echo "installation started $(date +%T)"
sleep 430
sudo env QMP_SOCK=/tmp/qmp_final.sock python3 /tmp/qmpgui.py shot gf_done_before
sudo python3 /tmp/ppm2png.py /tmp/gf_done_before.ppm /tmp/gf_done_before.png >/dev/null 2>&1
sudo env QMP_SOCK=/tmp/qmp_final.sock python3 /tmp/qmpgui.py click 1160 756
echo "clicked reboot $(date +%T)"
sleep 120
sudo env QMP_SOCK=/tmp/qmp_final.sock python3 /tmp/qmpgui.py shot gf_rebooted 2>/dev/null
sudo python3 /tmp/ppm2png.py /tmp/gf_rebooted.ppm /tmp/gf_rebooted.png >/dev/null 2>&1
for n in s1 s2 s3 s4 s5 done_before rebooted; do sudo python3 /tmp/ppm2png.py /tmp/gf_$n.ppm /tmp/gf_$n.png >/dev/null 2>&1; done
ls -la /tmp/gf_*.png
sudo pkill -f qmp_final.sock 2>/dev/null
echo GUI_FINAL_TEST_DONE
