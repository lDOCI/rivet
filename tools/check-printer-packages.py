"""Refuse incomplete, mixed-version or cross-architecture releases."""
import hashlib
import json
from pathlib import Path
import struct
import sys
import zipfile


def check(directory, version, model):
    asset = f"rivet-{model}.zip"
    cpu, machine = {"ad5m": ("arm", 40), "ad5x": ("mips", 8)}[model]
    with zipfile.ZipFile(directory / asset) as archive:
        files = {"rivet", "rivet-watchdog", "S80rivet", "rivet.sha256", "release_info.json"}
        if sorted(archive.namelist()) != sorted(files):
            raise ValueError(f"{asset}: incorrect file list")
        info = json.loads(archive.read("release_info.json"))
        for key, expected in (("asset_name", asset), ("version", version),
                              ("project_name", "rivet"), ("project_owner", "lDOCI")):
            if info.get(key) != expected:
                raise ValueError(f"{asset}: unexpected {key}")
        if model == "ad5x" and info.get("target") != "mipsel-ad5x-linux-gnu":
            raise ValueError(f"{asset}: wrong target")
        if f"package_cpu={cpu}" not in archive.read("S80rivet").decode().splitlines():
            raise ValueError(f"{asset}: wrong launcher")
        for name in ("rivet", "rivet-watchdog"):
            data = archive.read(name)
            if (data[:6] != b"\x7fELF\x01\x01" or len(data) < 52 or
                    struct.unpack_from("<H", data, 18)[0] != machine):
                raise ValueError(f"{asset}: {name} has the wrong architecture")
            if machine == 8 and not (struct.unpack_from("<I", data, 36)[0] & 0x400):
                raise ValueError(f"{asset}: {name} lacks NaN2008")
            if name == "rivet" and hashlib.sha256(data).hexdigest() != archive.read("rivet.sha256").decode().split()[0]:
                raise ValueError(f"{asset}: checksum mismatch")
    print(f"{asset}: {version} {cpu} OK")


if __name__ == "__main__":
    for model in sys.argv[3:] or ("ad5m", "ad5x"):
        check(Path(sys.argv[1]), sys.argv[2], model)
