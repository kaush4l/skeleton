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

**What the supply-chain tools say about it (2026-12-04).** `deny.toml`
checks the mipsel graph (and x86-64 and arm64 musl) so the provider is
covered. `cargo deny check` and `cargo audit` find no advisory against
`rustls-rustcrypto 0.1.0-pre.0` or its RustCrypto crates, and their
licences are on the allow-list. They do report one notice: its dependency
`paste` is unmaintained (RUSTSEC-2024-0436, no fix exists). `paste` is a
build-time macro, so none of its code is in the binary, and only the MIPS
build reaches it. It is ignored by id in `deny.toml` and
`.cargo/audit.toml`, with that reason; remove the entry when the provider
drops `paste`. The pre-release status itself is not something the tools
can see: the README's "not for production" warning still stands.

**Toolchain.** `mipsel-unknown-linux-musl` is tier 3 (no prebuilt std), so
cargo builds the standard library itself (`-Zbuild-std`), and
`RUSTC_BOOTSTRAP=1` lets the gate's own compiler take that flag. The
`rust-src` component must be installed (`rustup component add rust-src`).

**What compiles.** `cargo check` of the base for mipsel passes: every
dependency (actix, tokio, rustls, rustls-rustcrypto, serde, the jobs)
builds for MIPS32. Our own code needed two changes: `steady.rs`'s
counters use a locked `u64` where the processor has no 64-bit atomics
(`target_has_atomic = "64"`), and the gzip trailer's length is taken
modulo 2^32 without a shift that overflows a 32-bit `usize`.

**What links (2026-12-04).** `scripts/zig-mipsel-cc.sh` is the linker. It
runs `zig cc -target mipsel-linux-musleabi -mcpu=mips32r2`. zig brings its
own musl C library, start-up files and unwinder for MIPS, so nothing else
is installed. The target name matters: in zig 0.17 `musleabi` is the
soft-float one (no floating-point hardware), which is what rust's mipsel
target assumes (`mips32r2` with `+soft-float`, o32 calling rules). The
build also passes `-C link-self-contained=no`, so rustc does not look for
its own start-up files (it has none for this target) and leaves them to zig.

To reproduce, with zig on the path:

```sh
RUSTC_BOOTSTRAP=1 cargo build -Zbuild-std=std,panic_unwind \
  --target mipsel-unknown-linux-musl --release --locked -p wickd \
  --no-default-features --features base \
  --config 'target.mipsel-unknown-linux-musl.linker = "scripts/zig-mipsel-cc.sh"' \
  --config "target.mipsel-unknown-linux-musl.rustflags = ['-C', 'target-feature=+crt-static', '-C', 'link-self-contained=no']"
```

Result: `target/mipsel-unknown-linux-musl/release/wickd`, **11,141,772 bytes** (with the gate's path remap; 11,147,404 without)
(under the 12,000,000 budget; a cold build takes about 2.5 minutes, a
repeat about a minute). `file` says: ELF 32-bit LSB executable, MIPS,
MIPS32 rel2 version 1 (SYSV), statically linked, stripped. The ELF's
floating-point ABI is soft float. Step 4b of `scripts/check.sh` builds it
the same way (with the home-folder path remap) whenever `zig` is installed,
checks it is a static MIPS32 little-endian program, and fails above the
budget. Without zig it prints "NOT CHECKED: zig not installed" and passes.

**Still untested.** The binary has not been run: there is no `qemu-mipsel`
on this machine (none was installed) and no MT7621 or MT7628 router was
attached. Running it on a real router (start, the pages, TLS, the speed of
the pure-Rust cryptography on a 580 MHz core) is a step for the owner.

**Size, before linking (an earlier measurement).** The whole program as one object
(`cargo rustc ... -- --emit=obj`, release profile: opt-level z, fat LTO,
one codegen unit): 23.0 MB of ELF with relocations and one section per
function; its sections hold 8.20 MB of code, 1.00 MB of read-only data,
0.52 MB of `.gcc_except_table`, 0.48 MB of `.eh_frame` and 0.14 MB of
data. Linking with `--gc-sections` drops what nothing calls and stripping
drops the symbols, so the linked binary is much smaller (11.1 MB, above). The unlinked code is about 1.8 times the aarch64 base's
linked code: partly unlinked dead code, partly MIPS32 being less dense,
partly the RustCrypto provider (RSA, Ed25519 and P-384 included).
