#!/bin/bash
# TEST HOOK (only in test ISO): real install to /dev/vda, results to kernel log (serial console).
say() { while IFS= read -r l; do echo "<2>[auto] $l" > /dev/kmsg; done; }
echo "<2>[auto] === AUTOTEST START ===" > /dev/kmsg
REPO=file:///run/initramfs/live/repo
echo "<2>[auto] REPO=$REPO" > /dev/kmsg
ls -la /dev/vda* 2>&1 | say
/usr/bin/axyevsi-installer install --real --disk /dev/vda --de xyevi --fs ext4 \
  --user user --password axyevsi --hostname axyevsi --timezone Europe/Moscow \
  --locale en_US.UTF-8 --keymap us --repo "$REPO" > /tmp/autotest_inst.log 2>&1
RC=$?
echo "<2>[auto] AUTOTEST_RC=$RC" > /dev/kmsg
sync
cat /tmp/autotest_inst.log | say
echo "<2>[auto] === AUTOTEST END ===" > /dev/kmsg
sync
sleep 2
poweroff -f
