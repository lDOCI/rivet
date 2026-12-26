"""Simulate Moonraker replacing the directory, preserving the recovery copy."""
import copy
import runpy
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from zipfile import ZipFile


def sha(data):
    return hashlib.sha256(data).hexdigest()


def install(root, archive):
    keep = {n: (root / n).read_bytes() for n in ("rivet.good", "rolled-back")
            if (root / n).is_file()}
    if root.exists():
        shutil.rmtree(root)
    root.mkdir()
    for entry in archive.infolist():
        target = Path(archive.extract(entry, root))
        target.chmod(entry.external_attr >> 16 & 0o777)
    for name, body in keep.items():
        (root / name).write_bytes(body)
    assert os.access(root / "S80rivet", os.X_OK)
    assert sha((root / "rivet").read_bytes()) == (root / "rivet.sha256").read_text().split()[0]


def run(root, name, machine, valid=True):
    # Run the actual selector through the last rename. Stop before executing
    # a printer program on the build host.
    bootstrap = (root / name).read_text()
    last = 'exec "$dir/$name" "$@"'
    assert bootstrap.rstrip().endswith(last)
    shell = 'uname() { echo ' + machine + '; }\n' + bootstrap.rsplit(last, 1)[0]
    result = subprocess.run(["sh", "-c", shell, str(root / name)], capture_output=True)
    assert (result.returncode == 0) == valid, result.stderr


def previous(archive):
    # Distinct fixture representing the previous release, never executed.
    files = {name: archive.read(name) for name in archive.namelist()}
    manifest = json.loads(files["release_info.json"])
    manifest["version"] = "previous"
    files["release_info.json"] = json.dumps(manifest).encode()
    for cpu in ("arm", "mips"):
        for name in ("rivet", "rivet-watchdog"):
            key = name+"."+cpu
            old = sha(files[key])
            files[key] += b"previous"
            files[name] = files[name].replace(old.encode(), sha(files[key]).encode())
    files["rivet.sha256"] = (sha(files["rivet"])+"  rivet").encode()
    data = io.BytesIO()
    with ZipFile(data, "w") as out:
        for name, body in files.items():
            out.writestr(copy.copy(archive.getinfo(name)), body)
    return ZipFile(data)


def test(archive, old, root, machine, cpu, other):
    app = archive.read("rivet." + cpu)
    # Simulate the old, still-running watchdog restarting just the app.
    install(root, old)
    run(root, "rivet", machine)
    previous_app = (root / "rivet").read_bytes()
    assert app != previous_app
    (root / "rivet.good").write_bytes(previous_app)
    for operation in ("hot update", "cold boot", "Moonraker rollback"):
        source = old if operation == "Moonraker rollback" else archive
        install(root, source)
        assert json.loads((root/"release_info.json").read_text()) == json.loads(source.read("release_info.json"))
        names = ["rivet-watchdog", "rivet"]
        if operation == "hot update":
            names.reverse()
        for name in names:
            run(root, name, machine)
        assert (root / "rivet").read_bytes() == source.read("rivet."+cpu)
        assert (root / "rivet-watchdog").read_bytes() == source.read("rivet-watchdog."+cpu)
        assert (root / "rivet.good").read_bytes() == previous_app
        assert (root / "rivet.sha256").read_text().split()[0] == sha(source.read("rivet."+cpu))
        assert (root / ("rivet." + other)).exists()
        assert (root / ("rivet-watchdog." + other)).exists()
        print(machine, operation, "OK")
    for name in ("rivet", "rivet-watchdog"):
        install(root, archive)
        (root / (name+"."+cpu)).write_bytes(archive.read(name+"."+other))
        run(root, name, machine, False)
        assert (root / name).read_bytes() == archive.read(name)
        assert (root / "rivet.good").read_bytes() == previous_app
    install(root, archive)
    run(root, "rivet", "unknown", False)
    assert (root / "rivet").read_bytes() == archive.read("rivet")


def test_skipped_updates():
    check = runpy.run_path(str(Path(__file__).with_name("check-release-assets.py")))["check"]
    for tag, name in (("v0.1.22-alpha", "rivet-ad5m.zip"), ("v0.1.23-alpha", "rivet-ff.zip")):
        def draft(names):
            return dict(tag_name=tag, draft=True,
                        assets=[dict(name=n, state="uploaded") for n in names])
        check(draft([name, "usb.zip"]), tag)
        for invalid in (["usb.zip", name], [], [name, "rivet-ad5x.zip"],
                        [name, "rivet-ad5m.zip", "rivet-ff.zip"]):
            try:
                check(draft(invalid), tag)
            except ValueError:
                continue
            raise AssertionError(invalid)
    print("Bridge, skipped upgrade and first-asset rollback OK")


test_skipped_updates()
with tempfile.TemporaryDirectory() as work, ZipFile(sys.argv[1]) as archive:
    manifest = json.loads(archive.read("release_info.json"))
    assert manifest["target"] == "universal" and manifest["asset_name"] == "rivet-ff.zip"
    old = previous(archive)
    test(archive, old, Path(work)/"5m", "armv7l", "arm", "mips")
    test(archive, old, Path(work)/"5x", "mips", "mips", "arm")
