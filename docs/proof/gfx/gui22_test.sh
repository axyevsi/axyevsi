#!/bin/bash
# gui22_test.sh — сквозной тест ISO v0.2.2: установка → «Перезагрузить» → загрузка с диска
set -u
IMG=/home/agent/gui22.img
sudo pkill -f qmp_gui.sock 2>/dev/null; sudo pkill -f qmp_final.sock 2>/dev/null; sleep 1
sudo rm -f /tmp/qmp_gui.sock /tmp/g22_*.ppm /tmp/g22_*.png "$IMG"
sudo rm -f /home/agent/gui_final.img /home/agent/testdisk.img
truncate -s 20G "$IMG"
sudo setsid qemu-system-x86_64 -m 2048 -smp 2 -cdrom /opt/axyevsi.iso -boot once=d \
  -drive file="$IMG",if=virtio,format=raw,cache=unsafe -vga std \
  -qmp unix:/tmp/qmp_gui.sock,server,nowait -usb -device usb-tablet -display none > /tmp/g22_qemu.log 2>&1 &
echo "waiting installer..."
sleep 178
sudo python3 /tmp/qmpgui.py shot g22_s1 click 1191 756 sleep 1.2 click 364 240 sleep 0.6 shot g22_s2 click 1191 756 sleep 1.2 shot g22_s3 click 1191 756 sleep 1.2 click 600 397 sleep 0.3 type axyevsi sleep 0.4 shot g22_s4 click 1162 756 sleep 1.2 shot g22_s5 click 1135 756
echo "install started $(date +%T)"
sleep 470
sudo python3 /tmp/qmpgui.py shot g22_before_reboot
sudo python3 /tmp/ppm2png.py /tmp/g22_before_reboot.ppm /tmp/g22_before_reboot.png >/dev/null 2>&1
echo "clicking reboot $(date +%T)"
sudo python3 /tmp/qmpgui.py click 1165 756 sleep 2
# ждём перезагрузки и входа в установленную систему
sleep 125
sudo python3 /tmp/qmpgui.py shot g22_rebooted 2>/dev/null
sudo python3 /tmp/ppm2png.py /tmp/g22_rebooted.ppm /tmp/g22_rebooted.png >/dev/null 2>&1
for n in s1 s2 s3 s4 s5 before_reboot rebooted; do sudo python3 /tmp/ppm2png.py /tmp/g22_$n.ppm /tmp/g22_$n.png >/dev/null 2>&1; done
ls -la /tmp/g22_*.png
sudo pkill -f qmp_gui.sock 2>/dev/null
echo GUI22_TEST_DONE
