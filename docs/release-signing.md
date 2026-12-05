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

Nothing is installed or written by the check. It answers yes, with what it
verified, or no, with a sentence.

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
key id (8 bytes), public key (32 bytes). The tests build signatures by this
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
2. Otherwise the file `/etc/wick/release.pub`. It must be owned by root and
   writable by no one else; any other is not trusted (whoever could write it
   could make wickd trust their own releases).
3. Otherwise there is no key, and every release is refused as unsigned.

Today (2026-12-04) the key is not built in and no file exists: every release is
refused. That is the safe state until the owner does the step below.

`wickd verify-release ... --key FILE` trusts that file instead. It is for the
owner's own checks. The package installer must never pass it.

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
6. Try it once: `wickd verify-release wick-0.2.0.tar.xz wick-0.2.0.tar.xz.minisig
   --installed 0.1.0 --target mipsel-unknown-linux-musl --key release.pub`.

## Where the installer calls it

The package installer (not built in this lane) must call the check **before
it touches anything on the router**, and install only when it passes:

```text
wickd verify-release PACKAGE PACKAGE.minisig \
      --installed <the installed version> --target <this board's target>
```

in code, `wick_router::release::verify_file(package, signature, &pinned_key()?,
&Expect { installed, allow_older, target })`. Rules for the caller:

- Verify the file that will be installed, after it is in its final private
  staging folder, and install that same file (not a second download).
- Pass `--installed` always (the default is the running wickd's own version,
  which is right for wickd updating itself but not for a package with its own
  version). Pass `--target` always.
- Pass `--allow-older` only when the owner asked for it in that request, and
  record in the journal that it was used (the check says so in its answer).
- Never pass `--key`. On any `Err`, stop and show the sentence.
- `wickd self-update` ([manual/software.md](manual/software.md), "wickd
  updating itself") calls it as its step 3.

Not built here: the fetch, the staging folder, `wickd.previous`, the swap and
the keep window.

## What this does not do

- It does not stop a stolen private key (revocation needs a new wickd by hand).
- It does not hide that a release exists; it proves who made it and that it is
  whole and not older.
- The anti-rollback check compares against the installed version the caller
  gives. A caller that passes a low `--installed` defeats it, so the installer
  reads the version from the machine, not from the release.
