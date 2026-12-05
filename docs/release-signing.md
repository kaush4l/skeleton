# Signed releases

wick never installs a program it cannot check. Every release (a package or a
tarball) comes with a signature file, and `wickd` refuses the release unless
the signature is the owner's, the file is whole, and the version is not older
than what is installed. This page says how, and what the owner does once.

The code is `packages/router/src/release.rs`; the command is
`wickd verify-release`; the signing script is `scripts/sign-release.sh`.
Decision: A97 in [architecture.md](architecture.md).

## What is checked, in order

1. **Signed at all.** No signature file, an empty one, or a missing key is
   "not signed".
2. **Whole signature file.** Four lines. A file cut short is refused.
3. **The key id.** The signature names the key it was made with. If it is not
   the key wickd trusts, it is refused before any work is done.
4. **The file.** Ed25519 over the BLAKE2b-512 hash of the file. A file cut
   short, longer, or changed by one byte is refused. A forger who copies our
   key id still fails here, because the signature itself is wrong.
5. **The note.** A second signature covers the first and a short note,
   `wick-release version=0.2.0 target=mipsel-unknown-linux-musl`. Nobody can
   edit the version or target without breaking it. The note is read only after
   this check.
6. **The target.** When the installer says which board it is (`--target`),
   the note must say the same, so a release for another board is refused.
7. **Never older.** The note's version must not be older than the installed
   one (compared as numbers: 0.10.0 is newer than 0.9.0). The same version is
   allowed (installing again). An older one is refused unless the owner types
   `--allow-older`. An old release was signed too; replaying it would bring
   back a bug that was fixed.
8. **The floor.** The version must not be below `MIN_VERSION` in
   `packages/router/src/release.rs` (0.1.0 today). Nothing lifts it, not even
   `--allow-older`. When a release fixes something dangerous, the owner raises
   the floor in the same change, so the releases before the fix can never be
   put back, even by a signed `--allow-older`.

The file itself is read safely (SEC-5). It is opened **once**, with
`O_NOFOLLOW` (a symbolic link is refused) and `O_NONBLOCK` (a pipe cannot make
the check wait), and the open handle is asked what it is (fstat): only a
regular file passes, so a pipe, a device or a folder is refused at once. The
bytes that are checked are the bytes of that one handle, and the answer
carries their BLAKE2b-512 digest. The signature file and the key file are
opened the same way, and the key file's owner and mode are read from the open
handle, not from the path a second time (SEC-7).

Nothing is installed or written by the check. It answers yes, with what it
verified (including the digest), or no, with a sentence.

## The format

It is [minisign](https://jedisct1.github.io/minisign/)'s, so the owner signs
with the ordinary program and nobody has to trust a format of ours. Scheme
`ED` (minisign's default: Ed25519, RFC 8032, over the file's BLAKE2b-512).
The old unhashed `Ed` scheme is refused: one scheme, one path to check.

```text
untrusted comment: <anything; never read>
<base64: "ED", key id (8 bytes), signature (64 bytes)>
trusted comment: wick-release version=0.2.0 target=mipsel-unknown-linux-musl
<base64: signature (64 bytes) over the first signature and the note>
```

Public key file: `untrusted comment: ...`, then one line, base64 of `"Ed"`,
key id (8 bytes), public key (32 bytes). A file may list up to four keys, one
line each (see "Rotation and revocation"). Base64 must be canonical: padding
only at the end and the spare bits of the last character zero, so a signature
has one text only. The tests build signatures by this
description with a test-only key. As a second check by a different
implementation, a file signed with OpenSSL following the same description
(`openssl dgst -blake2b512`, `openssl pkeyutl -sign -rawin`) verified in
`wickd verify-release`, and the same file cut by one byte was refused
(2026-12-04). The real `minisign` program was not installed on the machine
that wrote this, so a signature made by it has not been tried; do that once
with the first real key (step 4 below).

Ed25519 is checked with `verify_strict` of `ed25519-dalek` (pure Rust, the same
project as the WireGuard key code; it was already in the build for MIPS, so
no new crate). `blake2` is the crate the journal already uses. Neither needs a
C compiler, so both build for `mipsel-unknown-linux-musl`.

## Which key wickd trusts

1. The key built into the program: `RELEASE_SIGNING_KEY` in
   `packages/router/src/programs/wickd.rs`, the key line of minisign's public
   key file. When it is set, it is the only key; a file never overrides it.
2. Otherwise the keys in the file `/etc/wick/release.pub` (one key line
   each, at most four). It must be owned by root and writable by no one
   else, and must not be a symbolic link; any other is not trusted (whoever
   could write it could make wickd trust their own releases).
3. Otherwise there is no key, and every release is refused as unsigned.

Today (2026-12-04) the key is not built in and no file exists: every release is
refused. That is the safe state until the owner does the step below.

`wickd verify-release` takes no `--key`. It cannot be pointed at another key,
and `--installed` and `--target` are required: a caller that forgot one fails
instead of getting a default that weakens the check. To check a signature
against a key file of your own (your first signed release, before the key is
built in) use `wickd owner-check-release FILE SIG --key FILE` (SEC-6). It is a
different command, it prints "NOT A TRUST DECISION" before and after, and it
exits 3 even when the signature is good, so a script that tests for success
can never take it for a pass. The installer never calls it.

## Rotation and revocation

The key file can list two keys. To rotate: add the new key's line to
`/etc/wick/release.pub` (keeping the old one), sign the next release with the
new key, and once every router has that release, remove the old line. To
revoke a key (it leaked, or its password did): remove its line. From then on
a release signed with it is refused as "signed with key ..., but this wickd
trusts only ...", whatever its version. Then raise `MIN_VERSION` to the first
release you signed with the good key, so a legitimate older release cannot be
used to go back to a bug. That is the whole story, and its limit is plain: a
router changes its key list only when someone with root on it does (by hand,
or by a signed wickd that carries the new pinned key). Nothing is pushed
to routers that were never told.

## The owner's one step

Who does it, where the keys are kept and the first signature by the real `minisign`
are questions OQ-4 to OQ-6 in [owner-questions.md](owner-questions.md).

The production key is the owner's. It is not made here and no private key is
in this repository (the tests use a key made from a fixed sentence, which is a
test key and nothing more).

1. Install minisign (`brew install minisign`).
2. Make the key on your own machine, with a password:
   `minisign -G -p release.pub -s ~/.minisign/minisign.key`
3. Back up the private key file somewhere safe and off the router. Losing it
   means a new key and a new wickd put on each router by hand. Anyone who has
   it can sign releases every router will accept.
4. Put the public key in. Either paste its second line into
   `RELEASE_SIGNING_KEY` (`Some("RWQ...")`) and build (a release then only
   trusts that key), or copy `release.pub` to `/etc/wick/release.pub` on a
   router as root (`chown root:root`, `chmod 644`).
5. Sign each release:
   `scripts/sign-release.sh wick-0.2.0.tar.xz 0.2.0 mipsel-unknown-linux-musl`
   (set `WICK_RELEASE_KEY` if the key is not in minisign's default place). It
   writes `wick-0.2.0.tar.xz.minisig`. Ship both files.
6. Try it once: `wickd owner-check-release wick-0.2.0.tar.xz
   wick-0.2.0.tar.xz.minisig --key release.pub --installed 0.1.0 --target
   mipsel-unknown-linux-musl` (exit 3 and "NOT A TRUST DECISION" by design; read
   the line between). After step 4, `wickd verify-release` is the real check.

## Where the installer calls it

The package installer (not built in this lane) must call the check **before
it touches anything on the router**, and install only when it passes:

```text
wickd verify-release PACKAGE PACKAGE.minisig \
      --installed <the installed version> --target <this board's target>
```

in code, `wick_router::release::verify_open(package, signature,
&trusted_keys()?, &Expect { installed, allow_older, target })`, which returns
the answer and the one open file that was checked. Rules for the caller:

- Verify the file that will be installed, after it is in its final private
  staging folder, and install that same file (not a second download).
- **Install what was verified (SEC-5).** The check reads one open handle.
  Copy from the handle `verify_open` returns, or, if the installer goes back
  to the path, hash what it is about to install with `release::digest_of` and
  refuse unless it equals `Verified::digest` (the command prints the same
  digest as `blake2b-512 ...`). A file swapped in the staging folder after
  the check then fails this comparison instead of being installed.
- `--installed` and `--target` are required, not defaulted. Read the
  installed version from the machine.
- Pass `--allow-older` only when the owner asked for it in that request, and
  record in the journal that it was used (the check says so in its answer).
  It never lifts the floor.
- `wickd verify-release` has no `--key`; never use `owner-check-release`. On
  any `Err`, stop and show the sentence.

**What calls it today.** Nothing yet. There is no `wickd self-update` command
(an earlier version of this page said there was). The Software page's "Update
wickd itself" plan (`jobs/software`) is refused while no key is built in, and
when its fetch and swap are built it will call `verify_open` as its step 3
([manual/software.md](manual/software.md), "wickd updating itself"). Until
then the only callers are the `verify-release` command and the tests.

Not built here: the fetch, the staging folder, `wickd.previous`, the swap and
the keep window.

## OpenWrt 25.12 (apk)

An apk has its own signature, checked by apk against `/etc/apk/keys`; OpenWrt 25.12 ships the
OpenWrt project's keys, which sign OpenWrt's own feeds, not wick. A wick `.apk` is unsigned until
the owner makes an apk key (`apk adbsign`), and is installed with `apk add --allow-untrusted`.
That is apk's check and says nothing to wickd. The minisign signature above is separate: it
covers the file wick releases, is checked by `wickd verify-release` with the key built into
wickd, and is not an apk key. Both can be on one release. How the packages are made and
installed: [install.md](install.md), "apk".

## What this does not do

- It does not stop a stolen private key (revocation needs a new wickd by hand).
- It does not hide that a release exists; it proves who made it and that it is
  whole and not older.
- The anti-rollback check compares against the installed version the caller
  gives. A caller that passes a low `--installed` defeats it, so the installer
  reads the version from the machine, not from the release.
