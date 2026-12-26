#!/bin/sh
# Stock /usr/data need not be mounted at the same path inside Z-Mod.
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
case "${1:-}" in install|check|return|return-stock) action=$1 ;; *) echo 'Usage: sh launch.sh install|check|return|return-stock'; exit 1 ;; esac
unset LD_PRELOAD LD_LIBRARY_PATH
script="$HERE/installer.py"
if [ -f /ZMOD ]; then
    [ -r "$script" ] || script=/srv/rivet-ad5x-test/installer.py
    exec python3 "$script" "$action"
fi
MOD=/usr/data/.mod/.zmod
[ -x "$MOD/bin/sh" ] || { echo 'Z-Mod environment not found'; exit 1; }
if [ ! -r "$script" ]; then
    case "$action" in return|return-stock) exec chroot "$MOD" /usr/bin/env python3 /srv/rivet-ad5x-test/installer.py "$action" ;; esac
    echo 'Installer script is missing'; exit 1
fi
# An exec keeps Ctrl+C delivery unambiguous. Python cleans this unique disk copy
# after completion/recovery. The permanently retained recovery is a different dir.
stage=$(mktemp -d "$MOD/srv/rivet-ad5x-package.XXXXXX")
case "$action" in
 return|return-stock) cp "$script" "$HERE/manifest.json" "$stage/" || { rm -rf "$stage"; exit 1; } ;;
 *) cp -R "$HERE/." "$stage/" || { rm -rf "$stage"; exit 1; } ;;
esac
exec chroot "$MOD" /usr/bin/env python3 "/srv/${stage##*/}/installer.py" "$action"
