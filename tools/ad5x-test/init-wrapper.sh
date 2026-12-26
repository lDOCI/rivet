#!/bin/sh
set -eu
exec python3 /srv/rivet-ad5x-test/installer.py service "${1:-}"
