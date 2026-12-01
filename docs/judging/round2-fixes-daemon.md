# Round 2 fixes: the daemon (wickd, the machine seam, the gates)

Fixer: `daemon`. Worktree `wick-router-f2`, branch `dev/fix-2`, started from `7d10f4e`.
Everything ran on macOS arm64 with the simulated machine, on 127.0.0.1:8232, settings
under the scratch folder; every server started was stopped. Nothing ran on the board.

## 1. Findings

| ID | Result | Where | Tests |
|---|---|---|---|
| WB2-04 (High) privilege separation | **Fixed** (not tried on the board). The sudo prefix is gone (a `wickd.json` that sets `privilege` is refused with a sentence). `wickd helper` is the only root part: Unix socket `/run/wick/helper.sock` 0660 group `wick`, one JSON line each way; it finds the way in its own compiled-in list, re-checks the look or command against the declaration, refuses unit/dnsmasq/sysctl content that would make root run something, runs argv only, journals every change and refusal in its own keyed journal. wickd runs as `wick` with `Powers::Helper`. Both units hardened. | `server/src/helper.rs:94` (`answer`), `:157` (`content_problem`); `packages/router/src/linux.rs:64` (`Powers`, wire types); `server/systemd/wick-helper.service`, `wickd.service`; `server/src/config.rs` (`helper`, `privilege` refused) | helper: `a_way_the_helper_does_not_know_is_refused_whatever_it_asks`, `a_program_no_way_declared_is_refused_and_journaled`, `a_file_no_way_declared_is_neither_written_nor_read`, `a_declared_change_runs_and_is_journaled_without_its_secret`, `a_unit_file_may_only_leave_a_note_file`, `a_dnsmasq_or_sysctl_file_cannot_make_root_run_something`, `the_helper_answers_a_request_through_its_socket`, `the_helpers_unit_lets_root_write_exactly_the_declared_folders`; config: `the_old_privilege_prefix_is_refused_with_a_sentence`; cli: `the_helper_takes_its_socket_group_and_state` |
| WB2-05 (High under C-11) TLS | **Fixed** (not tried on the board's processor). rustls (default features off) + rustls-graviola: builds for `aarch64-unknown-linux-musl` with rustc and rust-lld only. `ring` was tried and fails (`cc-rs: failed to find tool "aarch64-linux-musl-gcc"`). `tls`: `auto` (on beyond loopback), `on`, `off`; owner certificate (PEM) or a self-signed P-256 one made once in `<state>/tls`; fingerprint printed and journaled; TLS 1.3/1.2; processor features checked at start. | `server/src/tls.rs:77` (`served`); `server/src/main.rs` (bind, announce); `Cargo.toml` (why each crate) | tls: `tls_is_on_by_default_whenever_wickd_listens_beyond_loopback`, `wickd_makes_its_certificate_once_and_keeps_its_key_owner_only`, `a_certificate_without_its_key_is_refused`, `the_fingerprint_is_sha256_in_capital_hex_pairs`. Tried: HTTPS login, plain HTTP no answer, TLS 1.1 refused, openssl fingerprint equal to the printed one |
| BB2-01 HTTP-only, cookies | **Fixed**: over TLS `__Host-wick_session` and `__Secure-wick_login`, both `Secure`; only prefixed names are read; Origin must be `https://`; HSTS one year. | `server/src/guard.rs:1057` (`cookie_name`), `harden_for`, `admit` | guard: `over_tls_cookies_are_secure_and_prefixed_and_origins_https`; tried: login sets `__Host-wick_session`, `http://` Origin → 403 |
| WB2-02 (High), application half | **Fixed** (the nftables half is the firewall fixer's). Connections from outside loopback, the network of each home listen address, and (when listening on Tailscale) 100.64.0.0/10 and fd7a:115c:a1e0::/48 are closed as they open, plain or TLS. On TLS listeners the handshake happens before the check. | `server/src/guard.rs:399` (`Peers::allows`), `Slots::take`, `on_connect`; `server/src/listen.rs:84` (`peers`) | guard: `only_loopback_the_home_networks_and_tailscale_may_connect`; listen: `the_home_bridge_lets_its_own_network_connect_and_nothing_else` |
| WB2-06 undo world-readable | **Fixed**: a copy goes back owner-only when the file was owner-only (`Machine::is_private`, real mode on Linux), when the new content holds a secret, or when a removed file's mode cannot be told. | `packages/router/src/applier.rs:368` (`keep_private`); `machine.rs:87`; `linux.rs:335` | applier: `undoing_a_removal_puts_the_file_back_owner_only_when_its_mode_is_unknown`; linux: `it_tells_an_owner_only_file_from_one_everyone_may_read` |
| WB2-07 look holds the lock | **Partly fixed.** A look no longer runs commands under the lifecycle lock: `order_look` hands out a copy of the job, the copy looks with nothing locked, `take_look` replays the recorded answers (no command runs). One look per job at a time. Used by MCP look/propose, the API, and every job page (a middleware after the guard). Journal lines from the guard, MCP and account go through a journal handle, never the lifecycle lock; MCP reads the keep window from its parameter. Left: `pages.rs` async handlers still lock the lifecycle on the async thread (now short, except while an apply or undo runs); diagnostics still runs its tool on every look (jobs). | `server/src/lifecycle.rs:468`, `:484`; `server/src/main.rs:158` (`look_first`), `:193` (middleware); `packages/router/src/journal.rs:234` (`note(&self)`) | lifecycle: `a_look_made_outside_the_lock_is_used_by_the_next_page_without_running_anything`; journal: `two_handles_write_to_one_journal_and_one_chain`; handler: `a_logged_in_owner_gets_job_pages_and_the_api` |
| WB2-08 bodies never timed out | **Fixed**: the guard reads each body whole within `body_timeout_seconds` (new, 5 s) and `request_limit_kib` before any handler: 408 or 413. Tried: `POST /login` with `Content-Length: 60000`, one byte a second → `408` after 5.0 s. Not added: a global cap of unfinished connections (per-address slots remain). | `server/src/guard.rs:1002` (`whole_body_in_time`); `config.rs` (`BODY_TIMEOUT`) | handler: `a_body_larger_than_the_limit_is_refused_before_any_handler` |
| WB2-09 plans not bound to the token | **Fixed**: `Actor::Agent(scope, TokenName)`; an agent applies only plans its own token proposed, keeps or undoes only changes its own token applied. | `server/src/lifecycle.rs:154` (`same_token_as`), `apply`, `keep`, `undo`; `mcp.rs` | lifecycle: `a_plan_belongs_to_the_token_that_proposed_it`, `the_owner_may_undo_anything_and_an_agent_only_its_own` |
| WB2-10 history rolled away, unkeyed | **Fixed** (anchoring off the box stays open, O7). The chain is BLAKE2b-256 in keyed mode with `journal.key` (0600, made once; unkeyed history kept as `journal.before-key.log*`). A put-aside file younger than `journal_keep_days` (new, 30) is never removed: while full, lines with no plan are counted and dropped (one line says so), change lines are always written. The helper keeps its own journal with a key only root reads. Not done: one wrong-password summary per minute (that line is written in `pages.rs`). | `server/src/secrets.rs:79`, `:107`; `packages/router/src/journal.rs:234`, `:401`; `server/src/main.rs` (`open_journal`) | journal: `a_flood_of_lines_that_change_nothing_cannot_push_out_what_changed`, existing chain tests; secrets: `the_keyed_chain_needs_the_key`, `the_journal_key_is_made_once_and_kept_owner_only` |
| WB2-14 approvals bind shapes | **Fixed**: a file write is kept as `write <path> (content <BLAKE2b-256, 128 bits>)`; other content does not run, the owner is told. Old approvals (no hash) wait for the owner. | `server/src/schedule.rs:119` (`content_hash`), `shape_of` | schedule: `a_plan_that_uses_the_approved_commands_and_contents_fits`, `a_plan_that_writes_other_content_into_an_approved_file_does_not_run`, `an_approval_kept_before_contents_were_bound_runs_nothing_that_writes_a_file` |
| WB2-16 supply chain, simulator in board binary | **Partly fixed.** The simulated machine and `--dev` are left out of the musl build unless `--features simulated` (`strings` finds no `example-passphrase`). `deny.toml` (advisories, yanked, licences, no C/OpenSSL crates, crates.io only); `scripts/check.sh` runs `cargo deny`/`cargo audit` when installed and prints "NOT CHECKED" when not. Not done: `SECURITY.md`, signed updates. Neither tool is installed here, so no advisory check ran. | `server/src/main.rs:367` (`simulated_machine`); `server/Cargo.toml` `[features]`; `deny.toml`; `scripts/check.sh` | the check script's fixture step; `cargo build ... musl` + `strings` (0 hits) |
| WB2-18 unjournaled pauses, one budget | **Fixed**: a pause started by a missing or malformed token is journaled once; one budget per token name. | `server/src/guard.rs:498` (`tell`), `agent`, `check_token` (`per_token: HashMap`) | guard: `a_pause_started_by_tokens_not_shaped_like_one_is_journaled`, `each_token_has_its_own_budget` |
| BB2-02 a shared address pauses the agent | **Partly fixed**: while an address pauses for wrong tokens, a token starting with a known token's id is still checked (the other 224 bits cannot be guessed; checks stay one at a time and within the address's budget). Passwords keep the per-address pause on purpose (letting the right one through would let guessing go on); a logged-in session is never paused. | `server/src/guard.rs:656` (`names_a_known_token`) | guard: `a_known_token_still_works_from_an_address_paused_by_wrong_ones`, `wrong_tokens_from_one_address_pause_it_before_any_hash` |
| BB2-03 `localhost` in the Host list | **Fixed**: `Host: localhost:<port>` is accepted only from a loopback peer. | `server/src/guard.rs:561` | guard: `localhost_is_a_name_only_this_machine_may_use` |
| CD-02 folders hard-coded | **Fixed** (the finding's smaller fix). `machine::SETTINGS_FOLDER` and `STATE_FOLDER` name the folders; the backup job and wickd's defaults use them; on the real machine a moved settings or state folder is refused at start with why; the simulated machine allows any (the restore tests run under a non-default folder). Way declarations still spell the literal (static patterns cannot be built from constants); a test ties every file the jobs keep for wickd to the two constants. | `packages/router/src/machine.rs:34`; `jobs/backup/mod.rs:109`; `server/src/main.rs:544` (`folders_problem`) | main: `on_the_router_the_settings_and_state_folders_cannot_move`, `every_file_the_jobs_keep_for_wickd_is_in_its_two_folders`; lifecycle: `a_kept_restore_loads_the_restored_settings_into_their_jobs` |
| CD-11 nothing enforces safety | **Fixed**: `[workspace.lints]` forbids `unsafe_code` and denies `clippy::unwrap_used` and `expect_used` in all three crates; a handler test proves every changing form is refused without its CSRF token; the helper tests prove root refuses what no way declares (with the existing applier, Linux and simulated refusals). | `Cargo.toml` `[workspace.lints]`; `server/src/handler_tests.rs` | handler: `every_form_that_changes_something_is_refused_without_its_csrf_token`; helper tests above |
| CD-12 no handler tests | **Partly fixed**: `handler_tests.rs` calls the real app (`main.rs` `app`) through actix-web's test service: login redirect and hardening headers, foreign Host, CSRF on 11 forms, job pages and API, MCP scope and the owner's forms, body limit. Not done: `places.rs`'s name-only `has_function` and a parameter-plumbing test (not my files). | `server/src/main.rs:485` (`app`); `server/src/handler_tests.rs` | 5 handler tests |
| DP-01 (High) no gates | **Fixed**: `scripts/check.sh` (fmt, clippy, test --locked, musl build --locked with a size budget and the fixture check, deny/audit); `.github/workflows/check.yml` runs it with the supply chain required (not run here); `rust-toolchain.toml` pins 1.100.0, `rust-version` in every manifest. | `scripts/check.sh`, `.github/workflows/check.yml`, `rust-toolchain.toml`, `Cargo.toml` | script run by hand, step by step (below) |

Counts: fixed 14, partly fixed 4 (WB2-07, WB2-16, BB2-02, CD-12), not fixed 0.

New crates (all pure Rust, named with why in `Cargo.toml`): `rustls` 0.23.46 (default
features off: no aws-lc-rs, no ring), `rustls-graviola` 0.4.0 and `graviola` 0.4.5 (the
cryptography: Rust and Rust inline assembly, by rustls's author; needs AES/PMULL/SHA-2),
`rcgen` 0.14.10 (no crypto feature; writes the self-signed certificate graviola signs).
`pem` 4.0.0 and `actix-tls` 3.6.1 were already in the build (rcgen's, actix-web's).
`cargo tree -e normal` for wickd on the board target: 134 crates (was 120). `ring` and
`cc` appear in `Cargo.lock` as unused optional dependencies; `cargo tree -i ring
--target all` prints nothing.

## 2. Decisions to record

1. **Privilege separation (closes O2 and O15).** wickd, which faces the network, runs as
   the user `wick` with no capabilities; a small root helper (`wickd helper`, same
   binary, its own unit) runs each declared program and changes each declared file for
   it over a Unix socket only root and group `wick` may open. The helper trusts no
   declaration it is sent: it looks the way up in its compiled-in list and re-checks;
   it refuses systemd units, dnsmasq and sysctl content that would make root run
   something; it journals every change in its own root-only, keyed journal. The
   `privilege` prefix (sudo) is removed. Residual, said plainly: a compromised wickd can
   still ask for any change a way declares (Wi-Fi, firewall files), but cannot run a
   program of its choosing as root. Why: WB2-04, round-1 WB-08. Code:
   `server/src/helper.rs`, `packages/router/src/linux.rs` (`Powers`).
2. **TLS beyond loopback (replaces A25, closes O8).** Proposed text: "Every listener
   that is not loopback speaks HTTPS only (`tls: auto`), Tailscale's included: the
   Tailscale path is encrypted already, but TLS also makes the session cookie
   `__Host-`/`Secure` and keeps one rule for every non-loopback address. The certificate
   is the owner's (e.g. `tailscale cert`) or a self-signed one wickd makes once, shown by
   its fingerprint. `tls: off` is the owner's explicit choice. The cryptography is
   rustls with rustls-graviola (pure Rust and Rust assembly), because ring and aws-lc-rs
   need a C cross compiler; it needs AES/PMULL/SHA-2, checked at start." Why: C-11,
   WB2-05, BB2-01. Code: `server/src/tls.rs`.
3. **Dependencies (amends A13 and A27).** The server adds rustls, rustls-graviola,
   graviola and rcgen (pem and actix-tls were already in the build); actix-web's
   `rustls-0_23` feature is on. A27's list of cryptography crates gains graviola (TLS,
   ECDSA P-256 for the certificate, SHA-256 for the fingerprint). Measured: wickd 134
   crates on the board target; board binary 6,120,760 bytes.
4. **Looks run outside the lifecycle lock (amends A20).** A look runs on a copy of the
   job with nothing locked, and its answers are replayed into the job; one look per job
   at a time. Why: WB2-07. Code: `Lifecycle::order_look`/`take_look`, `Wick::look_first`.
5. **A plan belongs to the token that proposed it (amends A17).** Why: WB2-09, E-03.
6. **The journal is keyed and a flood cannot erase it (amends O7).** BLAKE2b-256 keyed
   mode with `journal.key` in the state folder; a put-aside file is removed only once
   `journal_keep_days` old; while full, only lines that record a change are written.
   Open: anchoring the head off the box. Why: WB2-10.
7. **Who may connect (amends A7).** Besides where wickd listens, the peer must be
   loopback, inside the network of a home address wickd listens on, or (when it listens
   on Tailscale) in Tailscale's ranges. Why: WB2-02.
8. **Bodies have a deadline (amends A20).** `body_timeout_seconds`, 5 s. Why: WB2-08.
9. **The router's folders are fixed (CD-02).** On the real machine the settings folder
   is `/etc/wick` and the state folder `/var/lib/wick` (`machine::SETTINGS_FOLDER`,
   `STATE_FOLDER`); other folders are refused at start. The simulated machine takes any.
10. **No simulator on the board (amends A10).** The simulated machine and `--dev` are
    left out of the board's musl build unless `--features simulated`. Why: WB2-16.
11. **One gate script, a pinned compiler, a supply-chain policy (process).**
    `scripts/check.sh`, CI, `rust-toolchain.toml` (1.100.0), `deny.toml`,
    `[workspace.lints]` (no unsafe, no unwrap/expect). Why: DP-01, M-02, M-04, CD-11.
12. **A schedule approval binds file content (amends the schedules design).** Why:
    WB2-14.

## 3. Glossary rows

| Plain word | Expert term | Meaning |
|---|---|---|
| root helper | privileged helper, privilege separation | `wickd helper`: the only part that runs as root; it runs only what the ways declared, for wickd, over a Unix socket |
| who may connect | source address allow-list | loopback, the home networks wickd listens on, Tailscale's ranges; anything else is closed as it connects |
| journal key | keyed hash chain (BLAKE2b keyed mode, a MAC) | the secret that makes the journal's hashes; without it a forged line cannot be given a hash that fits |
| self-signed certificate | self-signed X.509 certificate | the certificate wickd makes for itself; the browser warns once, and the owner compares its fingerprint |
| fingerprint | SHA-256 certificate fingerprint | the certificate's SHA-256, as `AB:CD:...`, to tell the router's certificate from another |
| HTTPS only | HSTS (`Strict-Transport-Security`) | tells the browser to use HTTPS for this router for a year |
| body deadline | request body timeout (slowloris defence) | a request's body must arrive whole within `body_timeout_seconds` |
| content hash | content binding | what a schedule approval keeps for each file: a hash of exactly what it will write |
| gates | CI quality gates | `scripts/check.sh`: format, lints, tests, board build and size, supply chain |

## 4. Needs from others

- **ui (`server/src/pages.rs`)**: (a) WB2-07: the async handlers still lock the
  lifecycle on the web server's thread (`show`, `overview`, `plan_page`, `act`'s impact
  check, `old_item`, `lifecycle`, `prefs`, the login notes). Move the reads into
  `blocking(...)`, and write journal lines with `wick.note(...)` (it never takes the
  lifecycle lock). (b) `job_page` and `propose` may call `shared.look_first(&id)` at the
  start of their blocking closures; then `look_before_job_pages` in `main.rs` can go.
  (c) WB2-10: write repeated wrong passwords as one line per minute per address
  (`pages.rs:458`). (d) Optional: show the TLS fingerprint on Admin access (wickd
  journals it at start; `Wick` could carry it).
- **firewall (`server/systemd/wick-apply-kept.service`, `boot.rs`)**: `wickd apply-kept`
  must run as `User=wick`/`Group=wick` with `After=wick-helper.service` and
  `Requires=wick-helper.service`, with the same sandbox as `wickd.service`. As root it
  would save kept settings as root-owned 0600 files that wickd (user `wick`) cannot read
  at its next start. Also the nftables half of WB2-02.
- **jobs**: WB2-07's last part: diagnostics runs its saved tool on every look; run it
  only on an explicit owner action. CD-02: the jobs' other folder constants
  (`BACKUPS_FOLDER`, `ARMED`, `TIMETABLE`...) could be written from
  `machine::STATE_FOLDER` where they are not patterns (my test ties them today).
- **housekeeping / docs**: record the decisions above in `docs/architecture.md` (O2, O8,
  O15 closed; A25 replaced; A7, A10, A13, A17, A20, A27, O7 amended) and the glossary
  rows; point `docs/writing-a-job.md` §16 at `scripts/check.sh`; add `SECURITY.md`
  (WB2-16); add `helper.rs` and `tls.rs` to `server/src/places.rs` if the lifecycle page
  should list them; README's "What is verified" block still holds the round-1 numbers.
- **integrator**: `rust-toolchain.toml` pins 1.100.0. On this Mac the toolchain named
  `1.100.0` has no `aarch64-unknown-linux-musl` target (the `stable` toolchain, the same
  rustc 1.100.0 0ef1bc386, has it); installing it is one
  `rustup target add aarch64-unknown-linux-musl --toolchain 1.100.0`, which I did not
  run (no installs). I ran the musl gate as `cargo +stable build ...`.

## 5. Gates, size, memory

All on the last commit of `dev/fix-2`:

- `cargo fmt --all --check`: clean.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean (with the new
  workspace lints).
- `cargo test --workspace`: 927 passed (core 71, router package 714, wickd 142), 0
  failed.
- `cargo +stable build --release -p wickd --target aarch64-unknown-linux-musl`: built.
  Size: **4,572,368 bytes before**; 4,579,144 after the root helper and with the
  simulator left out; **6,120,760 bytes after TLS** (+1,548,392; the last commit). `strings` finds no
  `example-passphrase`.
- `cargo deny` / `cargo audit`: not installed here, so **not run**; the script says so.
- Idle memory (release build, macOS, simulated machine, `ps` RSS): with `--dev` and a
  fresh settings folder (the first start adopts all 27 jobs), 9.2 MB after start and
  12.2 MB after 81 job pages in three layouts (the README's round-1 figures, measured
  the same way, were 8.9 and 11.9 MB). With a login and settings already saved (plain, then TLS):
  6.2 MB (6.7 MB with TLS) at start, 31.6 MB (32.1 MB) after logging in and drawing 27 pages: the login's
  Argon2id hash takes 19 MiB, which macOS's allocator keeps. Not measured on the board
  (musl returns such large blocks to the system).
