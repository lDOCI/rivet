#!/bin/sh
# One-time entry point for both a cold boot and a running, pre-universal
# watchdog. Moonraker replaces the entire directory on every update.
set -eu
dir=$(dirname "$0")
name=${0##*/}
case "$(uname -m)" in
    arm*|aarch64) cpu=arm ;;
    mipsel*|mips|mips32*) cpu=mips ;;
    *) echo "Rivet: unsupported CPU" >&2; exit 1 ;;
esac
case "$name:$cpu" in
    rivet:arm) expected=@APP_ARM@ ;;
    rivet:mips) expected=@APP_MIPS@ ;;
    rivet-watchdog:arm) expected=@WD_ARM@ ;;
    rivet-watchdog:mips) expected=@WD_MIPS@ ;;
    *) exit 1 ;;
esac
file="$dir/$name.$cpu"
if command -v sha256sum >/dev/null; then
    actual=$(sha256sum "$file")
else
    actual=$(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$file")
fi
if [ "${actual%% *}" != "$expected" ]; then
    echo "Rivet: corrupt $name for $cpu" >&2
    exit 1
fi
chmod 755 "$file"
if [ "$name" = rivet ]; then
    printf '%s  rivet\n' "$expected" > "$dir/rivet.sha256.new"
    mv -f "$dir/rivet.sha256.new" "$dir/rivet.sha256"
fi
# Rename on the same filesystem. The running shell still owns the old inode.
mv -f "$file" "$dir/$name"
exec "$dir/$name" "$@"
