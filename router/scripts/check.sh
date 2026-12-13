#!/bin/sh
# Every gate, in order, the same on a laptop and in CI (docs/judging DP-01):
#
#   0. the compiler         rustc must be RUST_VERSION (rust-toolchain.toml says why)
#   0b. no local paths      no tracked file holds a path under someone's home folder
#   1. formatting           cargo fmt $ROUTER_CRATES --check
#   2. lints                cargo clippy $ROUTER_CRATES --all-targets -- -D warnings, for the
#                           base router image and for --features full (docs/addons.md)
#   3. tests                cargo test --locked $ROUTER_CRATES --features wickd/full, then
#                           wickd's own tests again with the base alone
#   3b. the soak            one minute of mixed clients against wickd: nothing breaks,
#                           memory settles (K-40)
#   4. the board binary     cargo build --release --locked -p wickd --target aarch64-unknown-linux-musl,
#                           the base (its size against the budget below) and full (its size
#                           said); no home folder named in either
#   4b. the MIPS binary     (WICK_REQUIRE_MIPS=1 fails when zig or rust-src is missing)
#                           the base for mipsel-unknown-linux-musl (tier 3: build-std on this
#                           compiler, linked by zig through scripts/zig-mipsel-cc.sh): static
#                           MIPS32 little-endian, under the same budget. Runs when zig is
#                           installed and says plainly when it is not
#   4c. the packages        scripts/package.sh makes the OpenWrt 25.12 apk (staged: the tree
#                           and the `apk mkpkg` recipe; the .apk itself only where apk-tools
#                           is installed), the OpenWrt .ipk and the DD-WRT bundle, first from
#                           the aarch64 binary of 4 (the Redmi AX6S), then from the MIPS
#                           binary of 4b, and
#                           scripts/test-package.sh checks them off the device: contents,
#                           modes, sh -n, shellcheck (when installed; WICK_REQUIRE_SHELLCHECK=1
#                           fails when it is not), and a dry run of
#                           install, upgrade and uninstall in a temporary folder. The MIPS
#                           packages are NOT CHECKED when 4b was not
#   5. supply chain         cargo deny check (advisories, licences, bans, sources)
#                           cargo audit (RustSec advisories)
#
# Steps 1 to 4c must pass (4b, and the MIPS part of 4c, only when zig is installed). Step 5 runs when cargo-deny or cargo-audit is
# installed and says plainly when it is not (it never pretends to have
# checked). Set WICK_REQUIRE_SUPPLY_CHAIN=1 (CI does) to fail when either
# is missing. Exit code 0 means every gate that ran passed.
set -eu

cd "$(dirname "$0")/.."

# The router lives in router/ of a workspace it shares with the app
# (crates/app, crates/core): these gates check the router's three crates,
# and cargo writes to the workspace's target folder, one level up.
ROUTER_CRATES="-p wick-core -p wick-router -p wickd"
TARGET="../target"

# The largest the board binary may be, in bytes. It was 4,572,368 before
# the round-2 fixes; TLS added about 1.5 MB, the other four fixers about
# 480 KB together (jobs, firewall, UI, housekeeping), the integration about
# 90 KB: 6,712,112 when the five were joined (2026-12-01).
# Raised from 7,000,000 to 8,000,000 at the batch-5 (parity) integration,
# 2026-12-01: the six parity builders added about 980 KB (7,714,168 bytes
# merged at opt-level "s"); opt-level "z" then brought it to about 6.6 MB
# (Cargo.toml says why). The board has gigabytes of storage; the budget
# that matters there is memory (idle RSS, 20 MB). The limit still makes a
# large growth a decision someone writes down.
# Raised from 8,000,000 to 12,000,000 on 2026-12-01 by the owner ("the
# binary can be 10 - 12 MB", A153): the swarm's lanes brought it to about
# 7.7 MB, and what is planned next (more networks, Tailscale, relays,
# observability) needs room. 12,000,000 is the limit. Above
# BOARD_BINARY_AIM the gate still passes and says so, so the last 2 MB are
# spent on purpose. Inside a firmware image the binary is compressed: xz
# takes it to about 39 % (6,949,808 bytes became 2.69 MB,
# docs/dropin/dd-wrt.md), so 12 MB is under 5 MB of flash.
BOARD_BINARY_MOST=12000000
BOARD_BINARY_AIM=10000000
BOARD_TARGET=aarch64-unknown-linux-musl
MIPS_TARGET=mipsel-unknown-linux-musl

# The compiler the gates last passed with. Move it on purpose, with the
# gates, never by accident (docs/standard.md M-04).
RUST_VERSION=1.100.0

say() { printf '\n== %s\n' "$1"; }

say "0. the compiler"
found=$(rustc --version | cut -d' ' -f2)
echo "rustc $found (wanted $RUST_VERSION)"
if [ "$found" != "$RUST_VERSION" ]; then
    echo "The gates run with rustc $RUST_VERSION, not $found. Use it (rustup toolchain install $RUST_VERSION,"
    echo "then RUSTUP_TOOLCHAIN=$RUST_VERSION), or move RUST_VERSION here on purpose after the gates pass."
    exit 1
fi

say "0b. no local paths"
# A path under a home folder names the account of whoever wrote it (DOC-20,
# and the round-2 privacy fix before it). The fixture sanitizer covers the
# recordings; this covers every tracked file. Write `<local checkout>` or
# `scratchpad/` instead. Tests use made-up accounts under /home, which this
# does not look at.
if git rev-parse --git-dir >/dev/null 2>&1; then
    if git grep -nIE '/Users/[A-Za-z]|-Users-[A-Za-z]' -- . ':!scripts/check.sh'; then
        echo "A tracked file holds a path under someone's home folder."
        exit 1
    fi
    echo "none"
else
    echo "NOT CHECKED: this is not a git checkout."
fi

say "0c. no merge leftovers"
if git rev-parse --git-dir >/dev/null 2>&1; then
    # A merge committed with its conflict markers still in a file: the glossary
    # carried three such lines through five merges before a builder saw them.
    if git grep -nIE '^(<<<<<<<|>>>>>>>)( |$)' -- . ':!scripts/check.sh'; then
        echo "A tracked file still holds the markers of a merge conflict."
        exit 1
    fi
    echo "none"
else
    echo "NOT CHECKED: this is not a git checkout."
fi

say "1. formatting"
cargo fmt $ROUTER_CRATES --check

# The base router image and the build with every add-on (docs/addons.md):
# both are linted, tested and built, so neither rots.
BASE_FEATURES="--no-default-features --features wickd/base"
FULL_FEATURES="--features wickd/full"

say "2. lints (base, then full)"
# shellcheck disable=SC2086
cargo clippy $ROUTER_CRATES --all-targets $BASE_FEATURES -- -D warnings
# shellcheck disable=SC2086
cargo clippy $ROUTER_CRATES --all-targets $FULL_FEATURES -- -D warnings

say "3. tests (full, then wickd with the base alone)"
# shellcheck disable=SC2086
cargo test --locked $ROUTER_CRATES $FULL_FEATURES
# shellcheck disable=SC2086
cargo test --locked -p wickd $BASE_FEATURES

say "3b. the soak (K-40)"
# One minute of mixed clients against wickd itself: no answer may break and
# memory must settle. The test is marked ignored, so the ordinary run skips
# it; the gate builds the release tests once and runs it here. For a longer
# soak set WICK_SOAK_SECONDS (1800 is half an hour). Set to 0 it is switched
# off, and the gate says so: it never pretends to have checked.
if [ "${WICK_SOAK_SECONDS:-60}" = "0" ]; then
    echo "NOT CHECKED: the soak is switched off (WICK_SOAK_SECONDS=0)."
else
    WICK_SOAK_SECONDS="${WICK_SOAK_SECONDS:-60}" cargo test --release --locked -p wickd --features full soak_mixed -- --ignored --nocapture
fi

say "4. the board binary ($BOARD_TARGET)"
if ! rustup target list --installed 2>/dev/null | grep -qx "$BOARD_TARGET"; then
    echo "The $BOARD_TARGET target is not installed for this toolchain."
    echo "Install it once: rustup target add $BOARD_TARGET"
    exit 1
fi
# The builder's home folder must not be in the binary (SEC-17): panic
# locations in dependencies and the standard library name their source
# files by absolute path (~/.cargo/registry/..., ~/.rustup/...), which
# names whoever built it. rustc's --remap-path-prefix rewrites them.
# Cargo's own `trim-paths` profile option is not stable in cargo 1.100, and
# a config file cannot name $HOME, so the flag is given here, as one more
# entry of the board target's rustflags (--config arrays join the one in
# .cargo/config.toml, so +crt-static stays). The last matching prefix wins:
# the cargo and rustup homes first get short names, then anything else
# under $HOME becomes ~.
remap="'--remap-path-prefix=$HOME=~', '--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo', '--remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup'"
# The full build first, its size said; then the base, the shipped image,
# which the budget and the checks below are for (it is built last, so
# target/$BOARD_TARGET/release/wickd is the base).
cargo build --release --locked -p wickd --features full --target "$BOARD_TARGET" --config "target.$BOARD_TARGET.rustflags = [$remap]"
binary="$TARGET/$BOARD_TARGET/release/wickd"
full_size=$(wc -c < "$binary" | tr -d ' ')
echo "$binary (full, every add-on): $full_size bytes"
check_homes() {
    homes=$(strings -a "$1" | grep -cE '/Users/|/home/' || true)
    echo "strings naming a home folder: $homes"
    if [ "$homes" -gt 0 ]; then
        echo "The board binary names a home folder (SEC-17): the build's --remap-path-prefix missed one."
        strings -a "$1" | grep -E '/Users/|/home/' | sed -E 's#(/Users|/home)/[^/]+#\1/<someone>#' | sort -u | head -5
        exit 1
    fi
    if strings "$1" 2>/dev/null | grep -q "example-passphrase"; then
        echo "The board binary holds the simulated machine's fixtures; it must not (WB2-16)."
        exit 1
    fi
}
check_homes "$binary"
cargo build --release --locked -p wickd --no-default-features --features base --target "$BOARD_TARGET" --config "target.$BOARD_TARGET.rustflags = [$remap]"
size=$(wc -c < "$binary" | tr -d ' ')
echo "$binary (base, the router image): $size bytes (budget $BOARD_BINARY_MOST, aim $BOARD_BINARY_AIM)"
if [ "$size" -gt "$BOARD_BINARY_MOST" ]; then
    echo "The board binary is larger than its budget."
    exit 1
fi
if [ "$size" -gt "$BOARD_BINARY_AIM" ]; then
    echo "NOTE: the board binary is above its aim of $BOARD_BINARY_AIM bytes. It passes; what is left of the budget is for what is already planned."
fi
check_homes "$binary"

say "4b. the MIPS binary ($MIPS_TARGET)"
# MT7621 and MT7628 routers (docs/addons.md, "MIPS"). The target has no
# prebuilt standard library, so cargo builds it (-Zbuild-std; RUSTC_BOOTSTRAP
# lets the pinned compiler take that flag, which is only for this step), and
# zig links it: its musl, start-up files and unwinder, no cross toolchain.
# WICK_REQUIRE_MIPS=1 (CI) makes a missing zig or rust-src a failure, not a NOT CHECKED.
if ! command -v zig >/dev/null 2>&1; then
    echo "NOT CHECKED: zig not installed (docs/addons.md, \"MIPS\")."
    if [ "${WICK_REQUIRE_MIPS:-0}" = "1" ]; then
        echo "The MIPS build is required here (WICK_REQUIRE_MIPS=1) and could not run."
        exit 1
    fi
elif ! rustup component list --installed 2>/dev/null | grep -q '^rust-src'; then
    echo "NOT CHECKED: the rust-src component is not installed (rustup component add rust-src)."
    if [ "${WICK_REQUIRE_MIPS:-0}" = "1" ]; then
        echo "The MIPS build is required here (WICK_REQUIRE_MIPS=1) and could not run."
        exit 1
    fi
else
    RUSTC_BOOTSTRAP=1 cargo build -Zbuild-std=std,panic_unwind --release --locked -p wickd \
        --no-default-features --features base --target "$MIPS_TARGET" \
        --config "target.$MIPS_TARGET.linker = \"$PWD/scripts/zig-mipsel-cc.sh\"" \
        --config "target.$MIPS_TARGET.rustflags = ['-C', 'target-feature=+crt-static', '-C', 'link-self-contained=no', $remap]"
    mips_binary="$TARGET/$MIPS_TARGET/release/wickd"
    mips_kind=$(file -b "$mips_binary")
    echo "$mips_kind"
    case "$mips_kind" in
        "ELF 32-bit LSB"*MIPS*"MIPS32 rel2"*"statically linked"*) ;;
        *)
            echo "The MIPS binary is not a static MIPS32 little-endian program."
            exit 1
            ;;
    esac
    mips_size=$(wc -c < "$mips_binary" | tr -d ' ')
    echo "$mips_binary (base, MIPS): $mips_size bytes (budget $BOARD_BINARY_MOST)"
    if [ "$mips_size" -gt "$BOARD_BINARY_MOST" ]; then
        echo "The MIPS binary is larger than its budget."
        exit 1
    fi
    check_homes "$mips_binary"
    mips_built=1
fi

say "4c. the packages (OpenWrt apk, OpenWrt .ipk, DD-WRT bundle)"
# docs/install.md. The aarch64 packages come first (the target is the Redmi AX6S) and are made from the base binary of step 4 (the
# last one built there); the MIPS ones from 4b. The tests build their own made-up pair
# too, so the dry runs of install, upgrade and uninstall never need a router.
package_folder="$(cd "$TARGET" && pwd)/package"
rm -rf "${package_folder:?}"
sh scripts/package.sh --binary "$TARGET/$BOARD_TARGET/release/wickd" --arch aarch64_cortex-a53 --out "$package_folder/aarch64_cortex-a53"
sh scripts/test-package.sh "$package_folder/aarch64_cortex-a53"
if [ "${mips_built:-0}" = "1" ]; then
    sh scripts/package.sh --binary "$TARGET/$MIPS_TARGET/release/wickd" --arch mipsel_24kc --out "$package_folder/mipsel_24kc"
    sh scripts/test-package.sh "$package_folder/mipsel_24kc"
else
    echo "NOT CHECKED: the MIPS packages (step 4b did not build the MIPS binary)."
fi

say "5. supply chain"
missing=0
if cargo deny --version >/dev/null 2>&1; then
    cargo deny check --config deny.toml
else
    echo "NOT CHECKED: cargo-deny is not installed (cargo install --locked cargo-deny)."
    missing=1
fi
if cargo audit --version >/dev/null 2>&1; then
    cargo audit --deny warnings
else
    echo "NOT CHECKED: cargo-audit is not installed (cargo install --locked cargo-audit)."
    missing=1
fi
if [ "$missing" -ne 0 ] && [ "${WICK_REQUIRE_SUPPLY_CHAIN:-0}" = "1" ]; then
    echo "The supply-chain check is required here and could not run."
    exit 1
fi

say "done"
