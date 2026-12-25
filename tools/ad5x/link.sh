#!/bin/sh
set -eu
SYSROOT="$AD5X_SDK/mipsel-buildroot-linux-gnu/sysroot"
GCCDIR="$AD5X_SDK/lib/gcc/mipsel-buildroot-linux-gnu/13.3.0"
if [ "${1:-}" = -flavor ]; then shift 2; fi
exec "$AD5X_LLD" -flavor gnu \
  --sysroot="$SYSROOT" -m elf32ltsmip --dynamic-linker=/lib/ld-linux-mipsn8.so.1 \
  -L"$GCCDIR" -L"$SYSROOT/usr/lib" -L"$SYSROOT/lib" \
  "$SYSROOT/usr/lib/Scrt1.o" "$SYSROOT/usr/lib/crti.o" "$GCCDIR/crtbeginS.o" \
  "$@" --as-needed -lgcc_s -lgcc --no-as-needed "$GCCDIR/crtendS.o" "$SYSROOT/usr/lib/crtn.o"
