#!/bin/sh
# shellcheck shell=sh
# Put a newer wick-router over the installed one, from the unpacked new bundle, as root:
#   sh upgrade.sh
# wickd and the helper are stopped, the program and the scripts are replaced, and both
# start again. Settings and state (/jffs/wick) are not touched.
# A signed release: WICK_SIGNATURE=<file> WICK_PACKAGE=<signed .tar.gz> sh upgrade.sh (see verify_release in
# lib.sh); without them it says "NOT VERIFIED".
# WICK_ROOT=<folder> puts everything under that folder (for a trial run).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
. "$here/lib.sh"

[ -d "$here/files/jffs" ] || die "run this from the unpacked bundle (files/ is missing)"
[ -e "$BIN" ] || die "wick-router is not installed here: use install.sh"

verify_release "$here"
stop_all
lay_down "$here"
start_all
say "upgraded"
