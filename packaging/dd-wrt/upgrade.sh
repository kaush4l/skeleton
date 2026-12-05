#!/bin/sh
# shellcheck shell=sh
# Put a newer wick-router over the installed one, from the unpacked new bundle, as root:
#   sh upgrade.sh
# wickd and the helper are stopped, the program and the scripts are replaced, and both
# start again. Settings and state (/jffs/wick) are not touched.
# WICK_ROOT=<folder> puts everything under that folder (for a trial run).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
. "$here/lib.sh"

[ -d "$here/files/jffs" ] || die "run this from the unpacked bundle (files/ is missing)"
[ -e "$BIN" ] || die "wick-router is not installed here: use install.sh"

stop_all
lay_down "$here"
start_all
say "upgraded"
