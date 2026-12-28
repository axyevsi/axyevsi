#!/usr/bin/env python3
"""Minimal QMP client for GUI installer testing in QEMU."""
import json
import os
import socket
import sys
import time

SOCK = os.environ.get("QMP_SOCK", "/tmp/qmp_gui.sock")


class Qmp:
    def __init__(self):
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(SOCK)
        self.f = self.s.makefile("rwb")
        self._read()
        self.cmd("qmp_capabilities")

    def _read(self):
        while True:
            line = self.f.readline()
            if not line:
                raise RuntimeError("qmp closed")
            msg = json.loads(line)
            if "event" in msg:
                continue
            return msg

    def cmd(self, execute, arguments=None):
        req = {"execute": execute}
        if arguments is not None:
            req["arguments"] = arguments
        self.f.write((json.dumps(req) + "\n").encode())
        self.f.flush()
        return self._read()

    def shot(self, name):
        r = self.cmd("screendump", {"filename": f"/tmp/{name}.ppm"})
        time.sleep(0.5)
        return r

    def move(self, x, y):
        ax = int(x * 32767 / 1280)
        ay = int(y * 32767 / 800)
        return self.cmd("input-send-event", {"events": [
            {"type": "abs", "data": {"axis": "x", "value": ax}},
            {"type": "abs", "data": {"axis": "y", "value": ay}},
        ]})

    def click(self, x, y, wait=0.6):
        self.move(x, y)
        time.sleep(0.15)
        self.cmd("input-send-event", {"events": [{"type": "btn", "data": {"down": True, "button": "left"}}]})
        time.sleep(0.08)
        self.cmd("input-send-event", {"events": [{"type": "btn", "data": {"down": False, "button": "left"}}]})
        time.sleep(wait)

    def key(self, k, wait=0.05):
        # HMP sendkey via human-monitor-command
        self.cmd("human-monitor-command", {"command-line": f"sendkey {k}"})
        time.sleep(wait)

    def type_text(self, text):
        for ch in text:
            if ch == " ":
                k = "spc"
            elif ch == ".":
                k = "dot"
            elif ch == "-":
                k = "minus"
            elif ch == "_":
                k = "shift-minus"
            elif ch.isupper():
                k = "shift-" + ch.lower()
            else:
                k = ch
            self.key(k, 0.06)


if __name__ == "__main__":
    q = Qmp()
    args = sys.argv[1:]
    i = 0
    while i < len(args):
        a = args[i]
        if a == "shot":
            q.shot(args[i + 1]); i += 2
        elif a == "click":
            q.click(float(args[i + 1]), float(args[i + 2])); i += 3
        elif a == "type":
            q.type_text(args[i + 1]); i += 2
        elif a == "sleep":
            time.sleep(float(args[i + 1])); i += 2
        elif a == "raw":
            r = q.cmd(args[i + 1], json.loads(args[i + 2]) if i + 2 < len(args) else None)
            print(r); i += 2
        else:
            print("unknown", a); i += 1
