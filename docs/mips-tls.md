# TLS on MIPS: stable pure-Rust options

> Made on 2026-12-04 by the study lane. Question: [addons.md](addons.md) says the MIPS build uses
> `rustls-rustcrypto 0.1.0-pre.0`, a pre-release. Is there a stable choice? Everything below was
> built here (mipsel-unknown-linux-musl, `-Zbuild-std`, zig 0.17.1 as C compiler and linker, as in
> `scripts/check.sh` step 4b). Nothing was run on MIPS: there is no `qemu-mipsel` or router here.

## Verdict

1. **No stable pure-Rust provider exists for rustls on MIPS.** `rustls-rustcrypto` has one release
   ever (`0.1.0-pre.0`, 2026-11-09; `cargo search` and the crates.io API). Its forks and
   cousins are younger or by single authors (below).
2. **The stable choice is C, and it builds.** `ring 0.17.14` and `aws-lc-rs` both build and link for
   mipsel with zig as the C compiler. The whole base program, TLS swapped to ring, is
   **10,782,424 bytes** against **11,147,404** with RustCrypto today (the gate's remap not applied
   to either): **365 KB smaller**. aws-lc is **11,819,364**, 670 KB larger. All three are static
   MIPS32 little-endian (`file`).
3. **A12 and `deny.toml` forbid it today.** A12 says pure-Rust dependencies only; `deny.toml` bans
   `ring`, `aws-lc-rs`, `aws-lc-sys` and `cc`. zig is already needed to link the MIPS binary, so
   a C compiler is no longer new for MIPS, but the rule is the owner's.
4. **Recommendation: keep RustCrypto on MIPS for now** (pinned exactly, as it is), say plainly that
   it is a pre-release, and put the ring switch to the owner (below). It is not a drop-in: the
   glue file differs, and the code has not run on MIPS either way.

## What was tried

Each in a scratch crate and, for ring and aws-lc, in a full copy of the repo with only
`server/src/tls/` and `server/Cargo.toml` changed (the repo itself is untouched).

| Provider | Version | Builds for mipsel | Full base binary | Stable | Notes |
|---|---|---|---|---|---|
| rustls-rustcrypto (today) | 0.1.0-pre.0 | yes | 11,147,404 B (addons.md) | no, pre-release | one release; RustCrypto's own crates under it are stable |
| rustls + `ring` | ring 0.17.14, rustls 0.23.46 `ring` feature | yes, with zig as CC | **10,782,424 B** | yes (0.17.14 is the newest 0.17) | C only on MIPS, no MIPS assembly: slower than assembly elsewhere, speed not measured |
| rustls + `aws_lc_rs` | aws-lc-rs 1.19, aws-lc-sys 0.47 | yes, with zig as CC | 11,819,364 B | yes | MIPS is not among the targets aws-lc-rs documents (not checked further); it compiled and linked, not run |
| rustls-rustcrypto-azul | 0.1.1 | yes | not built into wickd | version looks stable, but it is a fork of RustCrypto's unreleased master by one author | needs a newer RustCrypto generation than our `p256`/`sha2` pins; no gain over upstream |
| rustls-pure | 0.15.6 | yes | not built into wickd | no (0.x, one author) | TLS 1.3 only, Rust 1.89; our gate is 1.100.0, fine, but a TLS 1.2 browser could not connect |
| oxitls, rustls-pq-rustcrypto | 0.3.0, 0.1.2 | not tried | - | no | young single-author crates |
| graviola | 0.4.5 | no | - | - | assembly for x86-64 and arm64 only (addons.md) |

How ring was built (the working command, for the owner to repeat):

```sh
export CC_mipsel_unknown_linux_musl=<wrapper>      # see below
export AR_mipsel_unknown_linux_musl=<wrapper that runs: zig ar "$@">
RUSTC_BOOTSTRAP=1 cargo build -Zbuild-std=std,panic_unwind --release -p wickd \
  --no-default-features --features base --target mipsel-unknown-linux-musl \
  --config 'target.mipsel-unknown-linux-musl.linker = "scripts/zig-mipsel-cc.sh"' \
  --config "target.mipsel-unknown-linux-musl.rustflags = ['-C','target-feature=+crt-static','-C','link-self-contained=no']"
```

**One thing in the way.** The `cc` crate (ring's and aws-lc's build script) passes
`--target=mipsel-unknown-linux-musl` to the compiler, which zig rejects ("unable to parse target
query"). `scripts/zig-mipsel-cc.sh` as it is cannot be the C compiler for them. A wrapper that drops
every `--target=*` argument and then runs `zig cc -target mipsel-linux-musleabi -mcpu=mips32r2 "$@"`
fixed it. With that, ring built in 7 s and the whole program in 1 min 45 s.

## The exact change, if the owner wants ring on MIPS (not made)

- `server/Cargo.toml`: in the `cfg(not(any(x86_64, aarch64)))` block replace `rustls-rustcrypto`,
  `p256` and `sha2` with `rustls = { workspace = true, features = ["ring"] }` and
  `ring = { version = "=0.17.14", default-features = false, features = ["alloc"] }`.
- `server/src/tls.rs`: the `#[path]` for that block names a new file with the same five items as
  `graviola.rs` and `rustcrypto.rs` (`provider`, `KeyPair::{generate, sign}`, `sha256`,
  `processor_problem`; since RUN-4 `processor_problem` is gone and `tls/crypto.rs` picks graviola or
  RustCrypto at start): about 20 lines over `ring::signature::EcdsaKeyPair`, `ring::digest` and
  `rustls::crypto::ring::default_provider()`. It compiled here; its tests did not run on MIPS.
- `deny.toml`: lift the bans on `ring` and `cc` for the MIPS target only, or for the whole tree
  (cargo-deny reads one graph; whether `targets` can scope a ban was not checked), and A12 gets an exception noted.
- `scripts/zig-mipsel-cc.sh`: drop `--target=*` before calling zig (or add a second wrapper for the C
  compiler).
- `Cargo.lock`: already lists ring 0.17.14 (through `rustls-webpki`); the lock changes little.

## Owner questions

The questions below are OQ-13 to OQ-15 in [owner-questions.md](owner-questions.md), the one list; their text is kept here for the reasoning.

1. **Keep a pre-release provider on MIPS, or take C?** Pre-release RustCrypto glue (stays pure Rust,
   A12 holds, 365 KB larger, not production by its own label) against ring (stable, widely used,
   smaller, but C: A12 and `deny.toml` bend for one target, and the build needs zig for the C
   compiler as well as the linker). Which?
2. **If C: ring or aws-lc?** ring is smaller and has a longer history on small targets; aws-lc is not
   built for MIPS by its authors. The study says ring.
3. **Is "not run on a router" enough?** Neither build has run. The speed of the handshake on a 580 MHz
   MT7628 (RSA or P-256, no assembly either way) is unmeasured; the first real answer comes from the
   board.
