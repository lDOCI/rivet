"""Run a real printer watchdog under QEMU against disposable child programs."""
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import time

for scenario in ("bad checksum", "two crashes"):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        good = b'#!/bin/sh\necho restored > "$1"\nsleep 1\n'
        broken = b'#!/bin/sh\necho failed >> "$1.bad"\nexit 1\n'
        for name, body in (("rivet", broken), ("rivet.good", good)):
            (root/name).write_bytes(body)
            (root/name).chmod(0o755)
        expected = broken if scenario == "two crashes" else good
        (root/"rivet.sha256").write_text(hashlib.sha256(expected).hexdigest()+"  rivet\n")
        log = root/"console"
        child = subprocess.Popen([*sys.argv[1:], "--dir", tmp, "--log", str(log),
                                  "--child-pid", str(root/"pid"), "--", str(root/"status")])
        try:
            end = time.monotonic() + 25
            while not (root/"status").exists() and time.monotonic() < end and child.poll() is None:
                time.sleep(0.1)
            assert (root/"status").exists(), log.read_text() if log.exists() else child.poll()
            assert (root/"rolled-back").is_file() and (root/"rivet").read_bytes() == good
            bad = root/"status.bad"
            assert (bad.read_text().count("failed") if bad.exists() else 0) == (2 if scenario == "two crashes" else 0)
            print(scenario, "restored OK")
        finally:
            child.kill()
            child.wait()
