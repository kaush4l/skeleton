# Round 2 docs pass

Editor: the documentation editor, one pass on `dev/firmware` from `8b0eb04` (the integration
record), 2026-12-01. Inputs: `round2-integration.md` section 5 (the stale-docs list),
`round2-docs-process.md` (DP-01 to DP-13), `round2-code.md` CD-09, the five
`round2-fixes-*.md` records, `docs/architecture.md`, `GLOSSARY.md`. Docs only, except where a
doc test needed code (the lifecycle list) and the text-only items CD-09 names (crate
descriptions, one code comment). No server was started, nothing ran on the board, and no
private value is repeated here.

While this pass ran, three commits from another session landed on the same branch
(`5110af8` observe mode may use a test folder on the router, `97ad3b2` the round-2 board run,
`11e1919` packet-mark bits reserved for O17). The README and A47 now say what `5110af8`
changed, and the README's "not done" list cites the board run. `11e1919` adds groundwork only
(no behaviour a page shows); no doc was changed for it.

Counts: **DP: 10 done in this pass or before it, 2 partly done, 1 not done (owner's).
CD-09: 7 of 7. Stale list: every item done** (22 rows below; `tls.rs` has no stage, so the lifecycle prose names it).

## 1. Docs and process findings (`round2-docs-process.md`)

| ID | Status | Where | Notes |
|---|---|---|---|
| DP-01 (High) no gates | **Done before this pass** (daemon fixer, A48); this pass points every doc at the script | `README.md` "The gates" (step 0, the pinned toolchain, the budget), `docs/writing-a-job.md` section 16, `CONTRIBUTING.md` | `cargo deny` and `cargo audit` are still not installed here: the script says "NOT CHECKED" (section 6) |
| DP-02 (Medium) guide lists cut | **Done before this pass** (UI fixer) | `server/src/html.rs` `markdown` | `html::tests::no_list_item_in_any_chapter_is_cut` passes over the rewritten chapters |
| DP-03 (Medium) open-source files | **Partly done.** Licence texts, `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md` added | `LICENSE-MIT`, `LICENSE-APACHE`, `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md` | Not done: tags and a version policy (releases are the owner's call); a code of conduct (not asked for). `SECURITY.md` leaves two TODOs for the owner: a second private contact, and confirming the 7-day reply and 30-day fix targets it proposes. M-07's second half (the UI shows the version and whether it is out of support) is code: see BD-07 in `round2-board.md` |
| DP-04 (Medium) round-1 records stale | **Done** | `docs/judging/round1-blackbox.md`, `round1-board.md`, `round1-code.md`, `round1-security-whitebox.md`: a pointer under each "not committed" line and a "Status on 2026-12-01" block at the end of each Fixes section | The judges' text and tables are unchanged. 73 rows checked, 56 stale rows given their current file:line, function and test; WB-01's deleted test and the A24 change are said; WB-19 is now mostly fixed (A48). Every file:line in the notes was checked against the code after this pass's own line shifts (`helper.rs` moved by 3 lines) |
| DP-05 (Low) parity contradicts itself | **Done** | `docs/parity.md` part 1 headers and Status lines, the wireless Parameters line, part 2 (196 rows checked against the layouts), 3.1 counts | `access-rules › hours` now points at `› block-device`, `guest-network › isolation` at the page (it draws no anchors) |
| DP-06 (Low) intro, glossary, parity not in app | **Done before this pass** (UI fixer, A62) | `/guide`, `/guide/glossary` | |
| DP-07 (Low) road rules "not built yet" | **Done** | `docs/manual/road-map.md` | A scan of every chapter with lines joined found no other built job called not built. The test DP-07 suggests was not added (not needed for a doc to be true; a candidate for the next code pass) |
| DP-08 (Low) A20 "nothing else in the background" | **Done** | `docs/architecture.md` A20 (corrected, dated, the old words quoted) | Two ticks: the keep tick each second (keep window, timetable, wrong passwords), the health tick (only an armed check that is due; else one small file read every 10 s, `server/src/health.rs` `IDLE_SECONDS`) |
| DP-09 (Low) decision records | **Done** | `docs/architecture.md`: Decided has Code and Date columns (dates from `git log -S` on the file); Open has Owner and Next step; O2, O7, O8, O9, O10, O11, O12, O15 moved to "Closed questions" with their numbers, their remainders kept open as "(rest)" rows | Every owner is the project owner; rows needing someone at the board say "board access" |
| DP-10 (Low) citations by section; Sources | **Partly done.** Sources added to address-pool, backup, devices, road-map, software, wireless-network; section pointers added in gatekeeper, address-sharing, ipv6, admin-access, health-checks, traffic-shaping, door-forwarding, name-lookup, hosting; SAE credited to IEEE 802.11-2020 12.4 (RFC 7664 is Dragonfly) | `docs/manual/*.md` | Not done: section pointers in `docs/research/networking-sources.md` (its Sources lists still link whole documents). Most numbers were checked on rfc-editor.org and the other primary pages; IEEE 802.11-2020 12.4 (paywalled) and RFC 1812 5.2.4.3 were written from memory and not fetched |
| DP-11 (Low) fixtures | **Done before this pass** (jobs fixer, A36) | `scripts/sanitize-fixtures.py`, `programs::private_values` | |
| DP-12 (Low) writing-a-job drift | **Done** | `docs/writing-a-job.md` section 1 (27 built), section 12 (`## Sources` as the eighth section, unit, default and range under every number's heading); the three ranges in `docs/manual/load-balancing.md` and `docs/manual/road-rules.md` | The registry test DP-12 suggests (each parameter heading names its default and range) was not added: a candidate for the next code pass |
| DP-13 (Low) large commits, old branches | **Not done (owner's).** This pass is in small commits; deleting the merged batch branches and moving `main` change branches, which this pass may not do | - | |

## 2. CD-09 (`round2-code.md`): docs that drifted in the 4-batch merge

| Item | Status | Where |
|---|---|---|
| A20 "one keep tick ... nothing else in the background" | **Done** (DP-08) | `docs/architecture.md` A20 |
| `docs/lifecycle.md` names a `Lifecycle::screen` that does not exist; prose untested | **Done.** The worked example names `look_first`, `Lifecycle::order_look`, `take_look`, `screen_with`; a new test checks every `module::function` or `Type::function` the prose names against the module's file or a file that defines the type | `docs/lifecycle.md`; `server/src/places.rs` `every_function_the_lifecycle_prose_names_is_in_the_code` (it failed on `Lifecycle::screen` before the fix, as it should) |
| `writing-a-job.md` "the four built jobs" | **Done** | `docs/writing-a-job.md` section 1 |
| `writing-a-job.md` "your job and way files appear in `/lifecycle`" | **Done**: the page shows the way in use only; the test checks every way's file | `docs/writing-a-job.md` section 16 |
| `registry.rs` "move its line from `PLANNED` to `built`" | **Done** (comment only): `PLANNED` is empty; add the job's `concept()` to `built` | `packages/router/src/registry.rs` header. `PLANNED`'s remaining call sites are code and stay |
| `core/Cargo.toml` "the Concept trait"; `packages/router/Cargo.toml` "one file per router job (concept)" | **Done** (and the server's description gained TLS, the boot runs and the root helper) | the three `Cargo.toml` files |
| README's suggested `ReadWritePaths` misses folders | **Done (no longer applies):** the README suggests no list now; the helper's unit is kept equal to the declarations by `the_helpers_unit_lets_root_write_exactly_the_declared_folders` | `README.md` "Who runs as what" |

## 3. The stale-docs list (`round2-integration.md` section 5)

| Item | Status | Where |
|---|---|---|
| writing-a-job: `About::wickd` (`FromWickd::NOTHING`, `at_restart`) in the declaration step and section 14 | **Done** | sections 1, 4, 13, 14, 15.14 |
| writing-a-job: `Way::PARAMETERS` / `Way::tuning` | **Done** | sections 5, 6 |
| writing-a-job: `in_use` a positive claim | **Done** | sections 2, 8 |
| writing-a-job: files one job leaves for another named in `programs/` (15.5) | **Done** | 15.5, section 2, section 10 rule 10 |
| writing-a-job: 15.9, no Way field | **Done** | 15.9, section 12 |
| writing-a-job: the page starts with its "now" card | **Done** | 9.3 |
| writing-a-job: `.rows(...)` | **Done** | 9.1 |
| writing-a-job: "the <Title> page" in problems | **Done** | end of 9.2 |
| writing-a-job: the job's settings file in `backup::READS` | **Done** | section 14 step 4 |
| writing-a-job: section 16 points at `scripts/check.sh` | **Done** | section 16 (steps 0 to 5, rustc 1.100.0, the 7,000,000-byte budget) |
| writing-a-job (brief): the root helper's allow-lists, place pages | **Done** | 7.4 (compiled-in ways, `ReadWritePaths=`, the mkdir list, content rules), 9.3 and section 14 step 6 (places, `also`) |
| manual `### Way` sections: name-lookup, tunnel, schedules, backup, address-sharing | **Done**, and the same in address-pool, uplink, traffic-shaping, usage, wireless-network | `docs/manual/*.md`; "The ways" says one way does the job (A31) |
| manual backup: download and upload exist | **Done** (and restore as proposals, A50) | `docs/manual/backup.md` |
| manual gatekeeper "At boot": stage arguments and the helper | **Done** (and the fail-closed table, the wait for the guard, `without_wicks_firewall`, the banner) | `docs/manual/gatekeeper.md` |
| `docs/lifecycle.md` prose on boot, privilege and looks | **Done** | "Who runs what on the board", "Before any stage: the guard" (TLS, the peer check, the body deadline), the worked example, "When an agent asks" |
| `places.rs` lists no `helper.rs`, `tls.rs`, `backups.rs` | **Done for `helper.rs` and `backups.rs`** (new rows; each file gained the `SOURCE` constant the list needs); **`tls.rs` has no stage of its own**, so it is named in the prose (`tls::served`), which the new test checks | `server/src/places.rs`, `server/src/helper.rs`, `server/src/backups.rs`, `docs/lifecycle.md` |
| parity section 2 and 3.1: the parts as the layouts hold them; Commands → diagnostics; Realtime Graphs › Connections → not planned; the counts | **Done** (counted again from the files: DD-WRT 61: 40 to a job, 13 of them places, 21 not planned; LuCI 135: 91, 11, 44) | `docs/parity.md` |
| README "What is verified" still round 1 | **Done** (2026-12-01 numbers, section 6 here) | `README.md` |
| README board binary size | **Done** (6,712,240 bytes; the 7,000,000-byte budget) | `README.md` "Run it on the board" |
| `SECURITY.md` missing (WB2-16) | **Done** | `SECURITY.md` |
| Licence texts missing | **Done** | `LICENSE-MIT`, `LICENSE-APACHE` |
| architecture steps 2 to 8 | **Done** (and Parts: `helper.rs`, `tls.rs`, `backups.rs`, four units, the TLS crates) | `docs/architecture.md` |

## 4. The rest of the brief

| Item | Status | Where |
|---|---|---|
| Manual pages describe each job as it is now (firewall default and boot order, IPv6 guard, TLS, root helper, restore as proposals, backup download and upload, access-rule time zones, wildcard blocklists, Wi-Fi hardening) | **Done.** The access-rules, blocklist, wireless-network, software, name-lookup and system chapters were already current with round 2 and were checked against the code | `docs/manual/` |
| README: install and boot with `wick` and the helper; TLS (self-signed at first start, or the owner's); `without_wicks_firewall`; the check script; the pinned toolchain; the budget | **Done** (the toolchain paragraph was wrong: the pin is `RUST_VERSION` in the script, the channel is `stable`) | `README.md` |
| parity: "Expert checklist, round 2" | **Done**: 42 % of DD-WRT's features and 45 % of OpenWrt's by the judge's count, per category; the top 10 gaps with what round 2 changed; linked, not copied | `docs/parity.md` 3.3 |
| Privacy: the private path in `round2-networking.md` | **Done**: replaced with `<local checkout>`, a dated note under the table. `git grep -n -E '/Users/\|/private/tmp/'` over tracked files finds nothing, the new `round2-board.md` included. The path is still in the history of commit `8b0eb04` and before: rewriting history is not done here | `docs/judging/round2-networking.md` |

## 5. Noticed, not done (code, outside a docs pass)

- The Admin access page's HTTPS card (`jobs/admin_access/mod.rs` `https_card`) and its way's
  trade-off line (`jobs/admin_access/wickd.rs`) still say HTTPS is not built. The manual and the
  README say this is out of date. Fix with the TLS fingerprint card (open in the integration
  record).
- The header comment of `jobs/hosting/mod.rs` still calls schedules, door forwarding and tunnel
  "not built".
- `registry::PLANNED` is empty but has call sites (CD-09's code half).
- The tests DP-07 and DP-12 suggest (no chapter calls a built job "not built"; each parameter
  heading names its default and range).
- Commit `411c3c1`'s message lists backup among the chapters given Sources; backup's Sources
  section landed in `672d6b1`, which rewrote that chapter.

## 6. Gates

`scripts/check.sh`, whole, on this pass's last code commit with the README and this record as
written here: **exit 0**.

| Gate | Result |
|---|---|
| 0. compiler | rustc 1.100.0 (wanted 1.100.0) |
| 1. formatting | pass |
| 2. lints | pass |
| 3. tests | pass: core 82, router 841, wickd 190 (1,113; 0 ignored). Since the integration: +1 router test from `11e1919`, +2 wickd tests (`5110af8`'s and this pass's `every_function_the_lifecycle_prose_names_is_in_the_code`) |
| 4. the board binary | pass: 6,734,376 bytes (budget 7,000,000; 6,712,240 at the integration, the growth from `5110af8` and `11e1919`); no fixture inside |
| 5. supply chain | NOT CHECKED: cargo-deny and cargo-audit are not installed here (no installs) |

## 7. Commits

In order, on `dev/firmware` after `8b0eb04` (the three commits of the other session are left
out): `a3c6ab3` privacy, `210c0c2` lifecycle and places, `53728c9` round-1 status notes,
`8a3c5f7` architecture, `8033dfd` writing-a-job, `03322cd` parity, `672d6b1` and `411c3c1`
manual, `8ee6559` crate descriptions and the registry comment, `676eb2e` licence texts,
`034da22` SECURITY, CONTRIBUTING, CHANGELOG, `f187a72` A47, `7d7e6c4` README, then this record.
