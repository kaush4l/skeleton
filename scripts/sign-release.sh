#!/bin/sh
# Sign a release file with the OWNER's private key (docs/release-signing.md).
#
#   scripts/sign-release.sh FILE VERSION TARGET
#
# FILE     the release the packaging script made (a package or a tarball)
# VERSION  its version as three numbers, e.g. 0.2.0
# TARGET   the board it is for, e.g. mipsel-unknown-linux-musl
#
# Writes FILE.minisig beside FILE. The signature covers the file and, signed
# into it, the note "wick-release version=... target=...", so neither can be
# changed afterwards. Then it checks its own work with wickd, when a wickd
# is at hand.
#
# The private key is the owner's and stays on the owner's machine: this
# script never makes, prints, stores or uploads it. Set WICK_RELEASE_KEY to
# its file (default ~/.minisign/minisign.key, minisign's own place). The
# owner's one-time step, making the key and putting its public half into
# wickd, is in docs/release-signing.md. This is a stub on purpose: no
# production key exists yet, and a script that made one would be wrong.
set -eu

if [ "$#" -ne 3 ]; then
    echo "usage: scripts/sign-release.sh FILE VERSION TARGET" >&2
    exit 2
fi
file=$1
version=$2
target=$3
key=${WICK_RELEASE_KEY:-$HOME/.minisign/minisign.key}

if ! command -v minisign >/dev/null 2>&1; then
    echo "minisign is not installed (https://jedisct1.github.io/minisign/; brew install minisign)." >&2
    exit 1
fi
if [ ! -f "$file" ]; then
    echo "No such release file: $file" >&2
    exit 1
fi
if [ ! -f "$key" ]; then
    echo "No release key at $key." >&2
    echo "The owner makes it once with: minisign -G -p release.pub -s \"$key\"  (docs/release-signing.md)." >&2
    exit 1
fi
# Three whole numbers, the same as wickd reads (release.rs parse_version).
if ! printf '%s' "$version" | grep -Eq '^[0-9]{1,9}\.[0-9]{1,9}\.[0-9]{1,9}$'; then
    echo "VERSION must be three numbers like 0.2.0, not \"$version\"." >&2
    exit 1
fi
if ! printf '%s' "$target" | grep -Eq '^[A-Za-z0-9_.-]+$'; then
    echo "TARGET must be a target triple like mipsel-unknown-linux-musl, not \"$target\"." >&2
    exit 1
fi

# -S sign, -s the secret key, -x the signature file, -t the signed note.
# minisign asks for the key's password itself; it never passes through here.
minisign -S -s "$key" -m "$file" -x "$file.minisig" -t "wick-release version=$version target=$target"
echo "Signed: $file.minisig"

# Check what was just made, against the public key beside the private one.
pub=${WICK_RELEASE_PUB:-}
if [ -n "$pub" ] && [ -x "${WICK_WICKD:-target/release/wickd}" ]; then
    # owner-check-release exits 3 when the signature matches: it is a check
    # for the owner, never a trust decision (docs/release-signing.md).
    status=0
    "${WICK_WICKD:-target/release/wickd}" owner-check-release "$file" "$file.minisig" --key "$pub" || status=$?
    if [ "$status" -ne 3 ]; then
        echo "The signature did not check with wickd (exit $status)." >&2
        exit 1
    fi
else
    echo "Not checked with wickd: set WICK_RELEASE_PUB (the public key file) and WICK_WICKD (a built wickd) to check it here."
fi
