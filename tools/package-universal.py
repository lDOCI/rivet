#!/usr/bin/env python3
"""Build a single update asset. The transition release uses an old filename but advertises the next one."""
from hashlib import sha256
import json
from pathlib import Path
import runpy
import sys
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

TOOLS = Path(__file__).resolve().parent
ASSET = "rivet-ff.zip"


def build(parts, version, output):
    check = runpy.run_path(str(TOOLS / "check-printer-packages.py"))["check"]
    files = {}
    selector = (TOOLS / "install/universal.sh").read_text()
    for model, cpu in (("ad5m", "arm"), ("ad5x", "mips")):
        check(parts, version, model)
        with ZipFile(parts / f"rivet-{model}.zip") as z:
            for name, kind in (("rivet", "APP"), ("rivet-watchdog", "WD")):
                data = z.read(name)
                files[f"{name}.{cpu}"] = data
                key = f"@{kind}_{cpu.upper()}@"
                assert selector.count(key) == 1
                selector = selector.replace(key, sha256(data).hexdigest())
    files["rivet"] = files["rivet-watchdog"] = selector.encode()
    files["rivet.sha256"] = (sha256(files["rivet"]).hexdigest()+"  rivet\n").encode()
    init = (TOOLS / "install/S80rivet").read_text()
    if init.count("\npackage_cpu=arm\n") != 1:
        raise ValueError("Missing launcher CPU setting")
    files["S80rivet"] = init.replace("\npackage_cpu=arm\n", "\npackage_cpu=universal\n").encode()
    files["release_info.json"] = (json.dumps(dict(project_name="rivet", project_owner="lDOCI",
        version=version, asset_name=ASSET, target="universal"))+"\n").encode()
    output.mkdir(parents=True, exist_ok=True)
    target = output / ASSET
    tmp = target.with_suffix(".zip.tmp")
    with ZipFile(tmp, "w", ZIP_DEFLATED) as z:
        for name, body in files.items():
            entry = ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = (0o100644 if name.endswith((".sha256", ".json")) else 0o100755) << 16
            z.writestr(entry, body, compress_type=ZIP_DEFLATED)
    with ZipFile(tmp) as z:
        if set(z.namelist()) != files.keys() or any(z.read(k) != v for k,v in files.items()):
            raise ValueError("Universal archive verification failed")
    tmp.replace(target)
    print(target)


if __name__ == "__main__":
    build(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]))
