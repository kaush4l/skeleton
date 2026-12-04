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
| `tls` | HTTPS for every listener (`tls.rs`: rustls with graviola, arm64 and x86-64 only). Without it wickd serves plain HTTP on the home network, says so on the login page, and its cookies are `SameSite=Strict` without `Secure`; from outside, the router is reached through Tailscale, which encrypts. `"tls": "on"` in wickd.json is refused at start by a build without it | (none) |
| `full` | all of the above | |

The default build (`cargo build`) is `base` plus `tls`, for the current
aarch64 board. The router image for small boards is
`--no-default-features --features base`.

```sh
cargo build --release -p wickd                                 # base + tls (the current board)
cargo build --release -p wickd --no-default-features --features base   # the small router image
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
| `--features full` (every add-on) | 8,946,984 | 3,418,668 |
| base (`--no-default-features --features base`) | 8,331,800 | 3,204,144 |
| base saves | 615,184 (6.9 %) | 214,524 |

The add-ons are mostly code the base shares, so leaving them out saves
less than their pages suggest: the Learn manual's own text (the glossary,
the course, the guide pages), the state view, the MCP tools, the DD-WRT
reader and the skins' stylesheets.

### What the base is made of (aarch64, from the symbol table)

An unstripped base build, `nm --size-sort` summed by crate (named symbols
only: 5.05 MB of the 8.4 MB; the rest is unwind tables and unnamed
read-only data such as strings).

| Part | Bytes | Notes |
|---|---:|---|
| `.text` (all code) | 4,603,688 | |
| `.rodata` (constants, strings, tables) | 1,920,042 | about 600 KB of it is the jobs' guide chapters (`docs/manual/*.md`, shown on each job's page) |
| unwind tables (`.eh_frame`, its header, `.gcc_except_table`) | 1,600,328 | there because `panic = "unwind"` (L-06) |
| `.data.rel.ro` | 242,888 | |
| wick-router (the jobs) | 1,573,972 | of it `concept` 795,240: `Concept<J>` is generic, so its code is copied once per job |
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

### Cuts that would reach about 3 MB (proposed, not made)

Ordered by bytes saved per unit of risk. The target routers (Xiaomi 4A
Gigabit, MT7621, or 4A 100M / 3C / 4C, MT7628; 16 MB flash, 8 to 9 MB
free after OpenWrt) keep the binary in an xz squashfs, so flash holds
the xz size (about 3.2 MB now); but the running program is the
uncompressed size in the page cache, and MIPS32 code is usually larger
than aarch64's.

1. **TLS as an add-on** (about 1.0 MB: graviola, rustls, rustls-graviola,
   rcgen, tokio-rustls). The base serves plain HTTP on the LAN; remote
   access goes through Tailscale, which encrypts. graviola does not build
   for MIPS at all (below), so a MIPS image needs this or another provider.
2. **Panic = abort with a supervisor** (about 1.5 MB of unwind tables,
   plus the 79 KB backtrace printer). L-06 forbids it today
   (`lifecycle.rs` refuses to compile): a panic in apply, keep or undo is
   caught and the change undone. With procd respawning wickd, the
   pending-apply record, which already covers a real crash, would undo it
   on the next start instead. An owner decision.
3. **Guide chapters out of the base** (about 600 KB). The jobs' chapters
   become Learn's (the job page keeps its form and a link), or are read
   from a compressed file on flash.
4. **`Concept<J>` behind `dyn Job`** (an estimated 400 to 500 KB of the
   795 KB). One copy of the lifecycle's code for every job instead of one
   per job.
5. **A smaller HTTP server behind the same seam** (actix-web, actix-http,
   actix-server, encoding_rs and the handlers' generic glue: an estimated
   400 to 600 KB). The add-on seam already gives each UI one
   route-registration function; a small HTTP/1.1 server on tokio that
   takes the same list would replace actix.

1 + 2 + 3 bring the base to about 5.3 MB; with 4 and 5 about 4.3 MB on
aarch64. Reaching 3 MB uncompressed also needs std built for size
(`-Zbuild-std` with `optimize_for_size`, nightly), or the jobs' code
itself shrinking.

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

Checked on this Mac (nothing installed):

- `rustup target list --installed`: aarch64-apple-darwin,
  aarch64-apple-ios(-sim), aarch64-unknown-linux-musl, wasm32 targets. **No
  MIPS target is installed.**
- `rustc --print target-list` knows `mipsel-unknown-linux-musl`,
  `mips-unknown-linux-musl` and `mipsel-unknown-linux-uclibc`; all are
  **tier 3**: no prebuilt standard library, so `rustup target add` cannot
  give one. A nightly toolchain and its `rust-src` component are already
  installed here; building would still need `cargo +nightly build
  -Zbuild-std=std,panic_unwind --target mipsel-unknown-linux-musl`, which
  fetches the standard library's own crates (a download), plus a linker
  for the target (rust-lld can link it; a musl C library for mipsel is
  needed for `+crt-static`, from an OpenWrt SDK or musl-cross).
  `cargo check --target` was therefore not run.
- MIPS32 has no 64-bit atomics. actix and rustls do not use `AtomicU64`
  (grep of their sources in the local cargo registry); tokio has its own
  fallback for targets without them. Our own code was not checked on the
  target.
- **graviola does not build for MIPS.** Its `low` module has assembly
  for x86_64 and aarch64 only; the generic fallback covers SHA-2, GHASH,
  Poly1305 and constant-time helpers, not AES or the bignum/curve
  routines, so the crate does not compile elsewhere. A MIPS image needs
  TLS left out (cut 1) or another rustls provider: `ring` 0.17 builds for
  mipsel (it has a portable fallback, but needs a C cross compiler, which
  A12 avoids today), or a pure-Rust RustCrypto provider (no C, slower).
- `x25519-dalek`, `argon2`, `blake2`, `miniz_oxide`, `serde`, `qrcode`
  are portable Rust and have no architecture gate.
