#!/bin/bash
# Checks every front end on every target this machine has, then checks that
# each invalid combination is refused by its compile_error!. Prints one line
# per case and exits 1 if any case went the wrong way.
#
#   scripts/check.sh            # the full matrix
#   SKIP_NEG=1 scripts/check.sh # only the builds that must pass
#
# Windows is listed but skipped unless its rust target is installed
# (docs/features.md has the exact commands).
set -u
cd "$(dirname "$0")/.."
log=${CHECK_LOG:-/Volumes/Backup/dry-build/skeleton/scratch/check.log}
mkdir -p "$(dirname "$log")" && : > "$log"
bad=0
have() { rustup target list --installed | grep -qx "$1"; }

ok() { # name, cargo args...
  local name=$1; shift; local s=$SECONDS
  if cargo check "$@" >>"$log" 2>&1; then echo "pass  $name ($((SECONDS - s))s)  cargo check $*"
  else echo "FAIL  $name  cargo check $*  (see $log)"; bad=1; fi
}
refused() { # name, expected message fragment, cargo args...
  local name=$1 want=$2; shift 2
  if cargo check "$@" 2>&1 | grep '^error: ' | grep -qF "$want"; then echo "pass  refused: $name"
  else echo "FAIL  not refused as expected: $name  cargo check $*"; bad=1; fi
}

ok "core + tui tests build"   --workspace --all-targets
ok "tui (default)"            -p skeleton
ok "desktop"                  -p skeleton --no-default-features --features desktop
ok "gpui"                     -p skeleton --no-default-features --features gpui
ok "desktop+gpui+tui"         -p skeleton --features desktop,gpui
ok "web (wasm32)"             -p skeleton --features web --target wasm32-unknown-unknown
ok "mobile (iOS device)"      -p skeleton --features mobile --target aarch64-apple-ios
ok "mobile (iOS simulator)"   -p skeleton --features mobile --target aarch64-apple-ios-sim
if have x86_64-pc-windows-msvc; then
  ok "desktop (Windows)"      -p skeleton --features desktop --target x86_64-pc-windows-msvc
  ok "gpui (Windows)"         -p skeleton --features gpui --target x86_64-pc-windows-msvc
else
  echo "skip  Windows: rustup target add x86_64-pc-windows-msvc (see docs/features.md)"
fi

if [ -z "${SKIP_NEG:-}" ]; then
  refused "no front end"        "no front end"                 -p skeleton --no-default-features
  refused "web on a native host" "needs --target wasm32"       -p skeleton --features web
  refused "wasm without web"    "wasm32 has only"              -p skeleton --target wasm32-unknown-unknown
  refused "iOS without mobile"  "iOS and Android have only"    -p skeleton --target aarch64-apple-ios
  # On wasm32 the desktop deps (getrandom via wry) fail before this guard; on
  # the host the guard speaks first.
  refused "web + desktop"       "runs alone"                   -p skeleton --features web,desktop
  refused "desktop + mobile"    "one platform per binary"      -p skeleton --features desktop,mobile
  refused "mobile + gpui"       "phone app and runs alone"     -p skeleton --features mobile,gpui
  refused "gpui on iOS"         "wired for macOS, Windows and Linux" -p skeleton --no-default-features --features gpui --target aarch64-apple-ios
  refused "desktop on iOS"      "use \`mobile\` on iOS"        -p skeleton --features desktop --target aarch64-apple-ios
fi
exit $bad
