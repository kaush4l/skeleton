#!/bin/sh
# shellcheck shell=sh
# Put wick-router on a DD-WRT router: run this from the unpacked bundle, as root:
#   sh install.sh
# It copies wickd to /jffs/usr/local/bin and the startup scripts to /jffs/etc/config,
# adds the user wick, and starts the helper and wickd. wickd starts in observe mode.
# It needs JFFS switched on (Administration, Management, JFFS2 Support) and about
# 12 MB free; DD-WRT runs the scripts in /jffs/etc/config at each boot.
# A signed release: WICK_SIGNATURE=<file> WICK_PACKAGE=<signed .tar.gz> sh install.sh (see verify_release in
# lib.sh); without them it says "NOT VERIFIED".
# WICK_ROOT=<folder> puts everything under that folder (for a trial run).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
. "$here/lib.sh"

[ -d "$here/files/jffs" ] || die "run this from the unpacked bundle (files/ is missing)"
[ -z "$ROOT" ] && [ ! -d /jffs ] && die "/jffs is not there: switch JFFS on first (docs/install.md)"
[ -e "$BIN" ] && die "wick-router is already installed here: use upgrade.sh"

verify_release "$here"
lay_down "$here"
start_all
say "installed; wickd starts in observe mode (docs/install.md)"
