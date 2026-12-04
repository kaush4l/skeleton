# Add-ons: the base image and what can be left out

The shipped router image is the **base**: the family Dashboard (`/live`) and
the Control view (every setting, plan, keep and undo, backups, the account
forms, the agent API under `/api/`). Every other UI is an **add-on**, one
Cargo feature of `wickd` (`server/Cargo.toml`):

| Feature | What it adds | Routes |
|---|---|---|
| `base` (default) | Dashboard and Control | everything not below |
| `learn` | the Learn view: the manual, the guide pages, each job's guide chapter (wick-router's `guides` feature: without it the chapters are not in the binary and a job's page has no "Learn more" card), the concepts, how a change happens | `/learn`, `/guide`, `/guide/{page}`, `/concepts`, `/lifecycle` |
| `developer` | the Developer console and the state view | `/dev`, `/state/...`, `/api/state/...` |
| `household` | the Home view for the household | `/household` |
| `skins` | the old products' looks over the Tabs and Side menu layouts | `/skins/{name}` |
| `ddwrt-import` | bringing settings across from a DD-WRT file | `/import/dd-wrt` |
| `mcp` | the MCP endpoint for agents (the token and `/api/` stay in base) | `/mcp` |
| `full` | all of the above | |

```sh
cargo build --release -p wickd                                 # the base router image
cargo build --release -p wickd --features full                 # everything
cargo build --release -p wickd --features learn,household      # base plus two
```

Without an add-on its routes are not registered (the address answers the
ordinary "nothing here" page), its pill is not in the nav, links to it are
not drawn ("Learn more", the help column's "Guide", the DD-WRT line on
Backups, the Control view's import line), and the linker drops its code.
`scripts/check.sh` lints, tests and builds both `base` and `full`, so
neither rots. Dead-code lints are judged on the `full` build (main.rs says
why).

## How to write a UI add-on

1. **A feature.** Add it to `[features]` in `server/Cargo.toml` and to
   `full`.
2. **One `AddOn` value** in the add-on's own module, behind the feature:

   ```rust
   #[cfg(feature = "my-addon")]
   pub const ADDON: crate::addons::AddOn = crate::addons::AddOn {
       name: "my-addon",
       view: None, // or Some(View::...) to add a nav pill
       routes: |config| {
           config.route("/my-page", actix_web::web::get().to(my_page));
       },
   };
   ```

3. **List it** in `ADDONS` in `server/src/main.rs`, behind the same
   `#[cfg(feature)]`, and give `addons::has` its name. A new view also
   needs its `View` variant, its path, label and sign in `roles.rs`, and a
   line in `View::built`. The test `the_addon_list_matches_the_features`
   (main.rs) fails until the three agree.
4. **No dead links.** A base page that links to the add-on asks
   `addons::has("my-addon")` (or `View::built`) first.
5. **Tests** that call the add-on's routes go behind
   `#[cfg(feature = "my-addon")]`; `scripts/check.sh` runs them in the
   `full` build.

That is the whole seam: one value, one list entry, one feature.

## Size: base against full

Measured on this branch, aarch64-unknown-linux-musl, the gate's flags
(`scripts/check.sh` step 4: `+crt-static`, rust-lld, the
`--remap-path-prefix` set), rustc 1.100.0. Bytes of the stripped binary.

| Build | Stripped binary | xz -9e (as in a squashfs image) |
|---|---:|---:|
| `--features full` (every add-on) | 8,950,640 | 3,415,140 |
| base (`--no-default-features --features base`) | 7,704,912 | 3,058,032 |
| base saves | 1,245,728 (13.9 %) | 357,108 |

TLS is in every build (the owner: encryption is on by default, whatever
it costs). Of the saving, about 615 KB is the UI add-ons (the Learn
manual's text, the state view, the MCP tools, the DD-WRT reader, the
skins' stylesheets) and about 630 KB the jobs' guide chapters, which go
with `learn`.

### What the base was made of (aarch64, from the symbol table)

Measured on the first add-on commit (base then 8.3 MB, chapters still
in). An unstripped base build, `nm --size-sort` summed by crate (named
symbols only: 5.05 MB of the 8.4 MB; the rest is unwind tables and
unnamed read-only data such as strings).

| Part | Bytes | Notes |
|---|---:|---|
| `.text` (all code) | 4,603,688 | |
| `.rodata` (constants, strings, tables) | 1,920,042 | about 600 KB of it was the jobs' guide chapters, now in `learn` |
| unwind tables (`.eh_frame`, its header, `.gcc_except_table`) | 1,600,328 | there because `panic = "unwind"` (L-06) |
| `.data.rel.ro` | 242,888 | |
| wick-router (the jobs) | 1,573,972 | of it `concept` 795,240 (see cut 4) |
| std, core, alloc, hashbrown | 833,669 | |
| graviola (TLS cryptography) | 640,688 | includes about 200 KB of precomputed curve tables |
| wickd (the server) | 381,359 | |
| tokio | 168,320 | |
| encoding_rs | 152,586 | actix-web's form and body decoding |
| actix-web, actix-http, actix-server, actix-service, actix-router, http | 251,000 | |
| rustls, rustls-graviola, tokio-rustls, pki-types | 249,000 | |
| serde_json | 126,236 | |
| backtrace printing (gimli, addr2line, rustc-demangle, libunwind) | 79,000 | |
| regex-lite, qrcode, miniz_oxide, blake2, argon2 | 74,000 | |

### Cuts toward 3 MB, and what was decided (2026-12-03)

1. **TLS as an add-on: no** (the owner). Encryption stays in every
   build. A later runtime setting for a trusted network may skip it for
   speed; the code always stays in.
2. **`panic = "abort"` with a supervisor: the owner's decision.** About
   1.5 MB of unwind tables plus the 79 KB backtrace printer. L-06 forbids
   it today (`lifecycle.rs` refuses to compile): a panic in apply, keep or
   undo is caught and the change undone; with procd restarting wickd, the
   pending-apply record would undo it on the next start instead.
3. **Guide chapters out of the base: made.** wick-router's `guides`
   feature, on only with `learn`; without it a job's page has no Learn
   card (no link to a chapter that is not there).
4. **`Concept<J>` behind `dyn Job`: looked at, not made.** The 795 KB under
   `wick_router::concept` is mostly each job's own code inlined into the
   generic wrappers that call it: `Holding<J>::propose` (176 KB over 29
   jobs) holds each job's `take` and `check`, `Holding<J>::page` (103 KB)
   each job's page, `load` (69 KB) each job's settings parser, and
   `Kept<J, W>::look` (126 KB over 70 ways) each way's look. That code
   exists once per job however it is called. The glue that really repeats
   per job is a few KB each (about 60 to 150 KB in all), and erasing
   `J::Settings` and `J::Seen` to reach it would rewrite the job model
   (every job and way).
5. **A smaller HTTP server behind the same seam: not now.**

So the base stays near 7.7 MB on aarch64 (3.06 MB xz, which is what the
flash holds) unless the owner takes cut 2 (about 6.1 MB).

## A `router` profile

`[profile.release]` already has every option that shrinks the binary on
stable Rust: `opt-level = "z"` (14.7 % smaller than "s", measured
2026-12-01), `lto = true` (that is "fat"), `codegen-units = 1` and
`strip = true`. The one left, `panic = "abort"`, is refused on purpose
(L-06; `lifecycle.rs` has a `compile_error!` for it): it is cut 2 above,
an owner decision.

Proposed, for when the router image needs its own settings (the dev and
test profiles stay as they are):

```toml
# The router image: the release settings, plus what only the board needs.
[profile.router]
inherits = "release"
# panic = "abort"    # only after cut 2 (a supervisor undoes a crashed apply)
```

and for MIPS, nightly with
`-Zbuild-std=std,panic_unwind -Zbuild-std-features=optimize_for_size`.
Until one of those is chosen, `router` would equal `release`, so it is not
added yet.

## MIPS (MT7621 / MT7628 routers)

Tried on this Mac on 2026-12-03 (the owner approved fetching std's crates
and a pure-Rust TLS provider; nothing else was installed).

**TLS on MIPS.** graviola has assembly for x86-64 and arm64 only (its
generic code covers SHA-2, GHASH and Poly1305, not AES or the curves).
The cryptography under rustls is now chosen per processor in
`server/Cargo.toml`: graviola on x86-64 and arm64,
`rustls-rustcrypto` (RustCrypto's pure-Rust provider, `0.1.0-pre.0`) on
everything else, with `p256` and `sha2` making and signing the
self-signed certificate's key (`server/src/tls/graviola.rs`,
`server/src/tls/rustcrypto.rs`). rustls itself, and so TLS's behaviour,
is the same on both. The provider is a pre-release; it also brings RSA,
Ed25519 and P-384 code.

**Toolchain.** `mipsel-unknown-linux-musl` is tier 3 (no prebuilt std).
The installed nightly has cargo and rust-src but no rustc, so the build
used the gate's own compiler with its unstable flags allowed:

```sh
RUSTC_BOOTSTRAP=1 cargo +1.100.0 build -Zbuild-std=std,panic_unwind \
  --target mipsel-unknown-linux-musl --release --locked \
  --no-default-features --features base -p wickd \
  --config 'target.mipsel-unknown-linux-musl.linker = "rust-lld"' \
  --config "target.mipsel-unknown-linux-musl.rustflags = ['-C', 'target-feature=+crt-static']"
```

**What compiles.** `cargo check` of the base for mipsel passes: every
dependency (actix, tokio, rustls, rustls-rustcrypto, serde, the jobs)
builds for MIPS32. Our own code needed two changes: `steady.rs`'s
counters use a locked `u64` where the processor has no 64-bit atomics
(`target_has_atomic = "64"`), and the gzip trailer's length is taken
modulo 2^32 without a shift that overflows a 32-bit `usize`.

**What blocks linking.** rust-lld links MIPS, but there is no musl C
library for mipsel on this machine. The link stops at:

- `crt1.o`, `crti.o`, `crtn.o` and `libc.a`: musl for mipsel;
- `crtbegin.o`, `crtend.o`: from libgcc for mipsel;
- `libunwind.a`: the unwinder for mipsel (LLVM's libunwind, or libgcc's
  `libgcc_eh.a`).

Any one of an OpenWrt SDK for `ramips` (mipsel_24kc_musl), a
musl-cross-make `mipsel-linux-musl` toolchain or a prebuilt musl sysroot
for mipsel provides them (pointed to with `-C link-arg=-L<dir>`). None is
installed, by instruction.

**Size, before linking.** The whole program as one object
(`cargo rustc ... -- --emit=obj`, release profile: opt-level z, fat LTO,
one codegen unit): 23.0 MB of ELF with relocations and one section per
function; its sections hold 8.20 MB of code, 1.00 MB of read-only data,
0.52 MB of `.gcc_except_table`, 0.48 MB of `.eh_frame` and 0.14 MB of
data. Linking with `--gc-sections` drops what nothing calls and stripping
drops the symbols, so the binary will be smaller; how much is not known
until it links. The unlinked code is about 1.8 times the aarch64 base's
linked code: partly unlinked dead code, partly MIPS32 being less dense,
partly the RustCrypto provider (RSA, Ed25519 and P-384 included).
