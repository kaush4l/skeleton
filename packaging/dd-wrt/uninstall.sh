#!/bin/sh
# shellcheck shell=sh
# Take wick-router off a DD-WRT router, as root:
#   sh uninstall.sh
# wickd and the helper are stopped and the program and the scripts are removed. The
# settings and state in /jffs/wick stay, so putting wick back finds the router as it
# was; WICK_PURGE=1 sh uninstall.sh erases them too.
# WICK_ROOT=<folder> puts everything under that folder (for a trial run).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
. "$here/lib.sh"

stop_all
rm -f "$BIN"
for f in $STARTUPS $STAGES; do
	rm -f "$CONFIG/$f"
done
rmdir "$ROOT/jffs/usr/local/bin" "$ROOT/jffs/usr/local" 2>/dev/null || true
# The link wick-helper.startup made; the settings behind it are kept.
[ -L "$ROOT/etc/wick" ] && rm -f "$ROOT/etc/wick"
if [ "${WICK_PURGE:-0}" = "1" ]; then
	rm -rf "$ROOT/jffs/wick" "$ROOT/var/lib/wick" "$ROOT/var/lib/wick-helper"
	say "removed; erased the settings and the state"
else
	say "removed; kept /jffs/wick (WICK_PURGE=1 erases it)"
fi
