#!/usr/bin/env bash
# Build the same source as ARM, but isolate build-std and the MIPS-only fontique fix.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
export CARGO_TARGET_DIR="$(mkdir -p "${CARGO_TARGET_DIR:-$root/target}" && cd "${CARGO_TARGET_DIR:-$root/target}" && pwd)"
export AD5X_SDK="${AD5X_SDK:-$CARGO_TARGET_DIR/ad5x-sdk}"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
verify() {
    python3 - "$1" "$2" <<'PY'
import hashlib,sys
with open(sys.argv[1],'rb') as f:
    h=hashlib.sha256()
    for block in iter(lambda:f.read(1048576),b''):
        h.update(block)
if h.hexdigest()!=sys.argv[2]:
    sys.exit('Invalid SHA256: '+sys.argv[1])
PY
}
if [[ ! -f "$AD5X_SDK/mipsel-buildroot-linux-gnu/sysroot/usr/lib/Scrt1.o" ]]; then
    archive="${AD5X_ARCHIVE:-$work/sdk.tar.gz}"
    if [[ ! -f "$archive" ]]; then
        curl -fL --retry 3 https://github.com/ghzserg/FF/releases/download/R/mipsel-zmod-ad5x.tar.gz -o "$archive"
    fi
    verify "$archive" e492d11f9e8a87c60b01f1221294d9ab72ec47e9c1f970be936e48d18c36156e
    mkdir -p "$AD5X_SDK"
    tar -xzf "$archive" -C "$AD5X_SDK" mipsel-buildroot-linux-gnu/sysroot lib/gcc/mipsel-buildroot-linux-gnu/13.3.0
fi
export AD5X_SDK="$(cd "$AD5X_SDK" && pwd)"
export AD5X_LLD="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/rust-lld"
export CARGO_TARGET_MIPSEL_AD5X_LINUX_GNU_LINKER="$root/tools/ad5x/link.sh"
# Keep the original crates.io lock and sources untouched, including on failure.
cp -R Cargo.toml Cargo.lock crates ui i18n assets "$work/"
crate="${AD5X_FONTIQUE:-$work/fontique.crate}"
if [[ ! -f "$crate" ]]; then
    curl -fsSL --retry 3 https://static.crates.io/crates/fontique/fontique-0.11.1.crate -o "$crate"
fi
verify "$crate" 6688bc1294fe7117d788937b6c53480169b29c566954af490830d4c09da9516a
cd "$work"
tar -xzf "$crate"
patch -d fontique-0.11.1 -p1 < "$root/tools/ad5x/fontique.patch"
printf '\n[patch.crates-io]\nfontique = { path = "fontique-0.11.1" }\n' >> Cargo.toml
python3 - <<'PY'
from pathlib import Path
p=Path('Cargo.lock')
s=p.read_text()
start=s.index('name = "fontique"\nversion = "0.11.1"\nsource = ')
p.write_text(s[:s.index('source = ',start)]+s[s.index('dependencies = [',start):])
PY
export RUSTC_BOOTSTRAP=1 RUSTFLAGS='-Zunstable-options -Cpanic=abort'
cargo build --locked -Zjson-target-spec -Zbuild-std=std,panic_abort \
    -p rivet -p rivet-watchdog --release --no-default-features --features fbdev \
    --target "$root/tools/ad5x/mipsel-ad5x-linux-gnu.json" "$@"
