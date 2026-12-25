#!/usr/bin/env bash
# Local AD5X update package. Does not publish or install anything.
set -euo pipefail
version="${1:?usage: tools/package-ad5x.sh VERSION [BIN_DIR] [OUT_DIR]}"
root="$(cd "$(dirname "$0")/.." && pwd)"
bin="${2:-${CARGO_TARGET_DIR:-$root/target}/mipsel-ad5x-linux-gnu/release}"
out="$(mkdir -p "${3:-$root/dist/ad5x}" && cd "${3:-$root/dist/ad5x}" && pwd)"
python3 - "$bin/rivet" "$bin/rivet-watchdog" <<'PY'
import pathlib,struct,sys
for name in sys.argv[1:]:
 b=pathlib.Path(name).read_bytes()[:52]
 if b[:6]!=b'\x7fELF\x01\x01' or struct.unpack_from('<H',b,18)[0]!=8 or not struct.unpack_from('<I',b,36)[0]&0x400:
  raise SystemExit(f'Expected AD5X MIPS little-endian NaN2008 binary: {name}')
PY
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp "$bin/rivet" "$bin/rivet-watchdog" "$root/tools/install/S80rivet" "$work/"
sed 's/^package_cpu=arm$/package_cpu=mips/' "$root/tools/install/S80rivet" > "$work/S80rivet"
grep -qx 'package_cpu=mips' "$work/S80rivet"
chmod 755 "$work/rivet" "$work/rivet-watchdog" "$work/S80rivet"
python3 - "$work" "$version" <<'PY'
import hashlib,json,pathlib,sys
p=pathlib.Path(sys.argv[1]);v=sys.argv[2]
(p/'rivet.sha256').write_text(hashlib.sha256((p/'rivet').read_bytes()).hexdigest()+'  rivet\n')
(p/'release_info.json').write_text(json.dumps({'project_name':'rivet','project_owner':'lDOCI','version':v,'asset_name':'rivet-ad5x.zip','target':'mipsel-ad5x-linux-gnu'})+'\n')
PY
rm -f "$out/rivet-ad5x.zip"
(cd "$work" && zip -qX "$out/rivet-ad5x.zip" rivet rivet-watchdog rivet.sha256 release_info.json S80rivet)
printf '%s\n' "$out/rivet-ad5x.zip"
