#!/bin/sh
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
unset LD_PRELOAD LD_LIBRARY_PATH
out=/usr/data/rivet-ad5x-diagnostics-$(date +%Y%m%d-%H%M%S).tar.gz
if [ -f /ZMOD ]; then
    python3 - < "$HERE/diagnostics.py"
    cp /tmp/rivet-ad5x-diagnostics.tar.gz "$out"
else
    MOD=/usr/data/.mod/.zmod
    chroot "$MOD" /usr/bin/env python3 - < "$HERE/diagnostics.py"
    cp "$MOD/tmp/rivet-ad5x-diagnostics.tar.gz" "$out"
fi
printf 'Diagnostics: %s\n' "$out"
