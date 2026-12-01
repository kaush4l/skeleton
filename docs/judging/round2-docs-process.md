# Round 2: Documentation and Process (judge `docs-process`)

## Verdict

**Documentation: strong.** The manual is real and good. There are 27 job chapters and one intro chapter. Every chapter opens with a story a child can follow, then gives the expert version with the standards named. The chapters follow one fixed order. Each job page in the app embeds its chapter (`include_str!`). The served text matches the Markdown at 99 to 100 percent. Every field's `?` lands on its own heading. The README's 28-row parameter table matches the code exactly. 57 of 60 job parameters in the manual match their code defaults and ranges. 14 of 15 research citations I checked say what the docs claim. The DD-WRT and LuCI navigation lists match their pinned sources. It is not exemplary for four reasons. The in-app renderer cuts 574 multi-line list items in two, in every chapter. The intro, the glossary and the parity list are not in the app. `parity.md` contradicts itself on what is built. Citations name the RFC but almost never the section.

**Process: acceptable.** The commit messages are among the best I have judged: each says why. The round-1 reports were committed before their fixes. The documented lifecycle is generated from the code, and a test proves it. Observe mode is the default. Crash-safe undo works as documented. Still, nothing runs the gates for you. There is no CI, no script, no advisory check and no pinned toolchain (round-1 WB-19 is still not fixed). The repo has no LICENSE text, SECURITY.md, CONTRIBUTING or CHANGELOG. The round-1 fix records have gone stale: most line numbers have drifted, they still say "not committed", and one security claim is no longer true. Commits are very large, which makes review by commit hard.

## Build and environment

| Item | Value |
|---|---|
| Repo, branch, commit | `wick-router`, `dev/firmware`, `7738fa9401ab758c5532351d4664366c83bfdcd9` (HEAD checked) |
| Binary | prebuilt `judge-r2/bin/wickd`, SHA-256 `a29091a77b8ba67f6afe247872e56966fb8e0b7de3c28f7bcc320edbb0fe7bcd` (checked with `shasum -a 256`) |
| Judge role | Documentation and Process (`docs-process`), independent; round-1 reports read only for the re-check |
| Date (UTC) | 2026-12-01, about 04:40 to 05:30 |
| Server | `wickd --machine simulated --dev --settings <scratch>/settings --listen 127.0.0.1:8212`; state under the scratch settings folder; stopped at the end (`curl` → no answer, `pgrep` → none) |
| Commands run | `cargo test --workspace --offline` (71 + 710 + 108 = 889 pass), `cargo clippy --workspace --all-targets -- -D warnings` (clean), `cargo fmt --all -- --check` (clean), `cargo tree -e normal` (8 / 18 / 120 crates), `curl` against 8212 (job pages, `/lifecycle`, `/old/tabs/N`, MCP `tools/list`, `propose`, `apply`), Python 3 (`-I`) scripts in scratch for text comparison |
| Web pages read | rfc-editor.org (RFC 9915, 10076, 9846, 9818 metadata; RFC 6092, 4787, 5382, 9096 text), modelcontextprotocol.io (2026-07-28 changelog), raw.githubusercontent.com (DD-WRT `menu.c` at `4590aab`, LuCI `ui.js` at `aa4865e`), docs.kernel.org (conntrack sysctls), oisd.nl |
| Repo writes | Only this report. Note: one `curl -o overview.html` ran with the repo as working folder and left an untracked `overview.html` in the repo root for a few minutes. I moved it to my scratch folder. `git status --short` was empty afterwards. |

## Findings, ranked

Severity follows `docs/standard.md` 1.1 where a criterion applies. The standard rates most documentation issues Low. Where a finding breaks one of the owner's explicit documentation requirements across the whole product, I rate it Medium and say why.

### DP-01 (High): No automated quality gates, no advisory check, no pinned toolchain

- **What happened.** Nothing runs fmt, clippy, tests, the musl build or a size check for you. There is no CI config, no script, no `Makefile`, `justfile` or `xtask`. There is no RustSec advisory check. There is no `rust-toolchain.toml` and no `rust-version`. The documented build does not use `--locked`.
- **Evidence.** The repo root lists only `.cargo .gitignore Cargo.lock Cargo.toml GLOSSARY.md README.md core docs packages rustfmt.toml server` (no `.github`, `rust-toolchain*`, `deny.toml`). `cargo audit` and `cargo deny` give "no such command". The gate commands exist only as a checklist in `docs/writing-a-job.md` §16. `README.md:87` builds without `--locked`. Round-1 `docs/judging/round1-security-whitebox.md` WB-19 says "Not fixed: CI, `cargo deny`, toolchain pin, signing". All of that is still true.
- **Why it matters.** The project's own standard rates M-02 (an advisory gate on every build) as High and M-04 (pinned toolchain, `--locked`, reproducible build) as Medium. "889 pass, clippy clean" is true today (I re-ran it), but nothing keeps it true. Every number in the README is a manual measurement.
- **Smallest fix.** Add `rust-toolchain.toml`. Add one `scripts/check.sh` that runs `cargo fmt --check`, `clippy -D warnings`, `test --locked`, the musl `build --release --locked`, and prints the binary size. Add a CI workflow that runs it plus `cargo deny check advisories`. Point README and writing-a-job §16 at the script.

### DP-02 (Medium): The guide in the GUI cuts every multi-line list item in two

- **What happened.** In the app's guide renderer, an indented continuation line ends the list and becomes a separate paragraph. So a bullet shows only its first line, and the rest of the sentence floats below it outside the list. Numbered steps each open a new `<ol>`, so a four-step sequence shows as "1. 1. 1. 1.".
- **Evidence.** `server/src/html.rs:270-276`: a non-item, non-empty line closes the list and joins a paragraph. `html.rs:288-294`: each item is one `<li>` from one line. Served `/c/wireless-network`: `<li><strong>Security.</strong> WPA2 uses a pre-shared key with CCMP encryption. WPA3 uses</li></ul><p>SAE, the "dragonfly" handshake …`. Served `/c/gatekeeper` "Exactly what Apply does": two separate `<ol><li>` blocks, each numbered 1. `/c/schedules`: four `<ol>`s for the four Apply steps. A scan of `docs/manual/*.md` finds **574** list items with continuation lines, in all 28 files. The only renderer test (`html.rs:695`) uses one-line items.
- **Why it matters.** The owner asked for the guide to be baked into the GUI. All of the text arrives, but the structure the reader relies on does not. This hits the ordered Apply steps hardest: there, the order is the point.
- **Smallest fix.** In `markdown()`, append an indented line that follows an item to that item. Keep one `<ol>` across numbered items (or emit `start=`). Add a test with a two-line bullet and a two-line numbered item.

### DP-03 (Medium): Open-source readiness files are missing

- **What happened.** The licence is declared but not shipped. There is no vulnerability-reporting policy, no contribution guide, no code of conduct, no changelog, no version policy and no tags.
- **Evidence.** `Cargo.toml:8` `license = "MIT OR Apache-2.0"` and `README.md:285-287` declare the licence, but no `LICENSE-MIT` or `LICENSE-APACHE` file exists. `git ls-files` shows no SECURITY, CONTRIBUTING, CODE_OF_CONDUCT or CHANGELOG. `git tag` is empty, and the version is `0.1.0` (`Cargo.toml:6`). `docs/standard.md:931-935` (M-07, Medium) asks for a published reporting path and support period.
- **Why it matters.** Without the licence texts, the dual licence is not usable as written. Without SECURITY.md, a finder has no safe channel. M-07 fails by the project's own standard.
- **Smallest fix.** Add the two licence texts, a short SECURITY.md (contact, supported versions, fix target for CVSS 7.0 or higher) and a CHANGELOG. Tag releases.

### DP-04 (Medium): Round-1 fix records are stale, and one security claim no longer holds

- **What happened.** All four "Fixes" sections still say "Fixed on `dev/firmware` (not committed)", but they were committed in `8c3cfef`. Most of their `file:line` pointers have drifted. One named test was deleted later, and the behaviour it pinned was changed on purpose.
- **Evidence.**
  - Of 20 cited `file:line` references I opened, 4 still point at the cited code: `files.rs:44`, `applier.rs:157`, `text.rs:28`, `field.rs:121`. Drifted examples: `listen.rs:96` is now a blank line; `guard.rs:479` is now `fn agent`; `lifecycle.rs:512` is the middle of an expression.
  - 84 of the 85 test names in the Fixes tables exist and pass (from the `cargo test` log).
  - The missing one is WB-01's `a_fixed_address_restarts_the_bridge_so_it_is_high_impact`, removed in `4040e99` (batch 3). Since A24, `once_the_folders_are_on_a_new_fixed_address_is_one_low_impact_write` (`address_pool/nm_shared.rs`) makes a new fixed address low impact. WB-01's record still says "Every nm-shared plan is now high". Batch 3 never updated the record.
  - All round-1 fixes landed in one commit: 71 files, +6,660 / −2,347.
- **Why it matters.** The judging loop only works if later readers can trace each fix. Today the tests trace (84 of 85). The lines and the WB-01 text mislead. The change itself is defensible: impact still comes from the declaration, and reserved-name checks still hold. But a security record that asserts something false is a process defect.
- **Smallest fix.** Replace line numbers with function names. Mark the records "committed in `8c3cfef`". Add a dated note under WB-01 / BB-14-1 for the A24 change. Rule: a commit that deletes a test named in a Fixes table updates that table.

### DP-05 (Low): `parity.md` contradicts itself on status, parameters and counts

- **What happened.** In each job's section, the bold header line still carries its pre-build status. The index above and each job's own Status bullet say "built".
- **Evidence.**
  - **Header lines.** 16 of 27 headers say "in progress" or "planned": `docs/parity.md:113`, `:183`, `:251`, `:293`, `:315`, `:336`, `:427`, `:472`, `:495`, `:517`, `:539`, `:584`, `:606`, `:651`, `:673`, `:694`. The index (`:79-107`) and the Status bullets (for example `:131`, `:311`) say built. Commit `7738fa9` says these lines were updated.
  - **Wireless parameters.** The wireless "Parameters" line names `sae_pwe` and a path `concepts/wireless_network.rs`. Neither exists: the job has three parameters (`wireless_network/mod.rs:44`), and the folder is `jobs/`.
  - **LuCI counts.** §3.1 counts 138 LuCI items with 94 mapped. `sidebar.json` has 136 items: 92 mapped, 44 not planned. `architecture.md:182` also says 136.
  - **Missing sections.** Some rows name sections no page draws. `access-rules › hours` (`:787`, `:1080`) and `guest-network › isolation` (`:855`) have no anchor on their pages. The layouts send those menu items to another job's primary section instead.
- **Why it matters.** The parity list is one of the owner's named deliverables. A reader skimming the per-job headers gets the wrong picture.
- **Smallest fix.** Regenerate the header status from the Status bullet (or delete it). Fix the wireless parameter line. Recount §3.1 from the layout files. Either draw `hours` and `isolation` anchors, or point those rows at the sections the layouts use.

### DP-06 (Low): The intro chapter, the glossary and the parity list are not in the app

- **What happened.** Only job chapters are embedded. "How to read this manual" and `GLOSSARY.md` are never shown in the app. There is no guide index page. A not-planned menu page ends with "The full list, with sources, is in docs/parity.md": a repository path the owner cannot open from the router.
- **Evidence.** `grep -rn '00-how-to-read\|GLOSSARY' --include='*.rs'` finds only comments. The routes are in `server/src/pages.rs:48-63` (no `/guide` or `/glossary`). `GET /old/tabs/9` shows the parity.md path.
- **Why it matters.** The intro explains the words ("job", "way", "impact") that every page uses. "Guide baked into the GUI" should include it.
- **Smallest fix.** Embed `00-how-to-read.md` and `GLOSSARY.md` with `include_str!`. Serve them at `/guide` and link them from the header. Optionally render the parity tables too.

### DP-07 (Low): A built job is still called "not built yet" in the manual

- **What happened.** The road map chapter says road rules are not built yet. Road rules is built.
- **Evidence.** `docs/manual/road-map.md:14-15` says the road rules are "(not built yet)". `registry.rs:20` `built()` includes road rules; `/c/road-rules` answers. Commit `7738fa9` claims no chapter says a built job is "not built yet". A one-line grep misses it because the phrase spans a line break.
- **Smallest fix.** Delete the parenthesis. Add a test that no chapter says another built job is "not built" (join lines first).

### DP-08 (Low): `architecture.md` A20 says nothing else runs in the background

- **Evidence.** `docs/architecture.md:287` (A20) says "one keep tick a second and nothing else in the background". `server/src/main.rs:288-289` spawns `tick_forever` (keep and timetable) and `health::health_forever`. The page's own §7 (`:221`) describes the health tick.
- **Smallest fix.** Say "a keep and timetable tick once a second, and the health tick only when a check is armed".

### DP-09 (Low): Decision records lack dates, code links and owners

- **Evidence.** In `docs/architecture.md:264-296`, every decision has a reason. 18 of 29 carry a date. A6–A10, A17, A18 and A21–A25 have none (for example A9 "safety", A10 "testability"). About 5 link a code file (A19 `places.rs`, A29 `boot.rs`, A27 `secrets::random_bytes`). The Open table (`:298-319`) has a "Leaning" column but no owner, no date and no tracker link. Resolved items stay in it: O7, O9 and O10 say "Built", O11 is struck through, O12 says "Closed".
- **Smallest fix.** Add date and "code" columns to Decided. Add owner and next-step columns to Open. Move closed rows to Decided.

### DP-10 (Low): Citations rarely name the section, and six chapters have no Sources

- **Evidence.**
  - `docs/research/networking-sources.md` cites 136 distinct RFCs by number, title, status and date (very good). Section-level pointers are rare. Requirement IDs appear in places (RFC 7084 L-2, RFC 4787 REQ-9), but the "Sources" lists give whole-document links.
  - `address-pool.md`, `backup.md`, `devices.md`, `road-map.md`, `software.md` and `wireless-network.md` have no `## Sources`. Of these, `address-pool`, `devices`, `road-map` and `wireless-network` have no links at all.
  - SAE is attributed to RFC 7664 (`wireless-network.md:25`). That RFC describes Dragonfly; SAE itself is defined in IEEE 802.11. The research file says so.
- **Smallest fix.** Add `§` pointers for numbers quoted from inside a document (timers, limits). Give the six chapters a Sources section.

### DP-11 (Low): Fixture sanitisation is manual, and a few real values remain

- **Evidence.**
  - `packages/router/fixtures/README.md` documents the replacements in a table. No script or test repeats or checks them.
  - The board's real host name is not in the table. It appears in `fixtures/board/hostname.txt:1` and in `fixtures/board/tailscale-status.json` (2 times). It also appears in `docs/manual/system.md:164` and in 6 source files: 17 occurrences in total. It is low-sensitivity (it names the board model), so I do not repeat it here.
  - The NetworkManager connection UUIDs in `nmcli-connections.txt` and `nmcli-connections-files.txt` (12 each) are real and unlisted.
  - A tracked `.cargo/config.toml.backup-drive:4` holds a machine-local path from another project, which `.gitignore:1-2` also mentions.
  - No MAC outside `02:00:00:00:00:NN` and no global IPv4 address is in any fixture: my scan found one MAC-shaped value, a DHCP client-id in the synthetic lease file.
- **Smallest fix.** Add host names and UUIDs to the replacement table. Add a test that scans fixtures for non-`02:00:00:00:00:NN` MACs, global addresses and a deny-list of real names. Delete the backup config file.

### DP-12 (Low): `writing-a-job.md` has drifted from the chapters it governs

- **Evidence.**
  - §12 lists seven chapter sections. 21 of 27 chapters add an eighth, `## Sources`.
  - §1 says "Read it with the four built jobs"; all 27 are built.
  - §12 asks each parameter heading for its unit, default and range. Three omit the range: `load-balancing.md` "Cost of the shared road" (code range 1 to 30000), and `road-rules.md` "First rule number wick may use" and "Last rule number wick may use" (code minimum 1).
- **Smallest fix.** Add `## Sources` to §12. Update §1. Add the three ranges. A registry test could check that "Default", "range" and the numbers appear under each parameter heading.

### DP-13 (Low): Commits are too large to review one by one; old branches linger

- **Evidence.** `git log --shortstat`: `f896a38` foundation +16,920 / −12,044 (105 files); `9009361` batch 1 +8,286; `4040e99` batch 3 +7,733; `8c3cfef` round-1 fixes +6,660 (71 files). Branches `dev/batch-1` to `dev/batch-4` still exist, and `main` is 28 commits behind (`git rev-list --count main..dev/firmware`).
- **Smallest fix.** One commit per finding or per job. Delete merged batch branches. Fast-forward `main` at each judged commit.

## Manual page scores

Scale: 5 = a child can follow the story, an expert can check every claim, sources given. 1 = missing or wrong. Every chapter has the seven sections that writing-a-job §12 asks for (checked with `grep '^## '`). I read every chapter's story section, read ten chapters' expert sections in full, and checked parameter values against the code for all 27.

| Chapter | Score | Why (one line) |
|---|---|---|
| 00-how-to-read | 4 | Clear map of the chapter order and every key word; not shown in the app (DP-06). |
| access-rules | 5 | Number-plate story; exact `meta day`/`meta hour` and UTC behaviour; says plainly what a rule cannot stop. |
| address-pool | 4 | Loan-of-a-number story; expert DHCP part is short; no Sources, no links. |
| address-sharing | 5 | Caretaker story; RFC 4787/5382 timer values and kernel defaults checked correct. |
| admin-access | 5 | Key-and-door story; every helper's power explained; sources given. |
| backup | 4 | Diary-with-a-lock story; thorough; no Sources section. |
| blocklist | 5 | Clear story; licence per list; nine source links. |
| devices | 4 | Guest-book story; ARP/ND explained; short, no Sources, no links. |
| diagnostics | 4 | Good "where it breaks" story; one source link. |
| door-forwarding | 5 | Front-door story; double NAT explained before use; RFCs and links. |
| gatekeeper | 5 | Strongest expert part (conntrack, hooks, RFC 4890, RFC 4861 hop limit); rendering bug hurts its Apply steps (DP-02). |
| guest-network | 5 | Honest about the two missing parts and why; eight RFCs. |
| health-checks | 5 | Plain knock story; the up/down rule stated with its numbers. |
| home-network | 5 | Street story; /24 = 254 houses correct; bridge explained. |
| hosting | 5 | Name for a service; compares a door with a tunnel; sources. |
| ipv6 | 5 | Clear story; RFC 9096 2700/5400 s checked correct; honest about PD. |
| load-balancing | 4 | Shortest story (107 words); expert part on ECMP hashing is very good. |
| name-lookup | 5 | Phone-book story; rebinding explained before the switch; nine RFCs. |
| road-map | 3 | Good post-office story, but says road rules are "not built yet" (DP-07); no Sources, no links. |
| road-rules | 4 | Clear order-of-rules story; kill switch explained; one RFC. |
| schedules | 4 | Timetable story with a worked line; numbered Apply steps render as 1,1,1,1 (DP-02). |
| software | 4 | Shop-and-seal story; honest that updates cannot be undone; no Sources section. |
| system | 5 | Explains the missing battery clock and why it matters (fixture shows RTC at 1970). |
| traffic-shaping | 5 | Pipe story; CoDel 5 ms / 100 ms and CAKE paper; admits the margin was not checked. |
| tunnel | 5 | Pipe-and-keys story; X25519 and AllowedIPs exact; TunnelVision CVE named. |
| uplink | 5 | Road story; captive portal and 204 check explained; seven RFCs. |
| usage | 4 | Water-meter story; strong privacy note; short. |
| wireless-network | 4 | Lighthouse story; parameters match code (2007, 15–65535, 1–255); no Sources, no links. |

Average 4.6. Terms are defined before use in every story section I read. Examples: "zone" in gatekeeper, "lease" in address-pool, "double NAT" in door-forwarding.

## Docs truth table

| # | Claim | Where | Result | Evidence |
|---|---|---|---|---|
| 1 | 27 jobs | README.md:14 | true | `registry.rs:20` `built()` has 27 `concept()` calls |
| 2 | `--dev` only with the simulated machine | README.md:36-37 | true | `cli.rs:15-16`; server log "Only with the simulated machine" |
| 3 | Board binary 4,572,368 bytes, static, stripped | README.md:82 | true | `target/aarch64-unknown-linux-musl/release/wickd` 4572368 bytes; `file`: statically linked, stripped (not rebuilt by me) |
| 4 | Tuning table: 28 keys, defaults and ranges | README.md:186-215 | true | Script: 28/28 match `config.rs`, `keep.rs`, `machine.rs`, `journal.rs` |
| 5 | 889 tests: 71 / 710 / 108 | README.md:259 | true | `cargo test` log |
| 6 | clippy clean, fmt applied | README.md:266 | true | both re-run, clean |
| 7 | Crates 8 / 18 / 120 | README.md:268-269, architecture A13 | true | `cargo tree -e normal --prefix none \| sort -u` |
| 8 | Scopes: read = look; plan = look, propose; apply = all five | README.md:72-73 | true | `mcp.rs:241-243`, tests `:692-693` |
| 9 | Password at least 15 characters | README.md:95 | true | `secrets.rs:104` |
| 10 | wickd refuses a `wickd.json` others can read | README.md:97 | true | `config.rs:454` (`mode & 0o077`) |
| 11 | An unknown key in `wickd.json` is an error | README.md:145 | true | `config.rs:336`, `:380` `deny_unknown_fields` |
| 12 | Journal lines end ` #<64 hex>` (BLAKE2b-256) | README.md:217-219 | true | `journal.rs:30`, `:88` |
| 13 | Listen rule: loopback, private on home interfaces, 100.64/10 on `tailscale0`, never the uplink, no wildcards or names | README.md:101-106, architecture.md:119-125 | true | `listen.rs:8-24`, `:65`; test `listen.rs:106` |
| 14 | Agent token is 256 random bits | GLOSSARY.md:59 | true | `secrets.rs:39` `TOKEN_BYTES = 32` |
| 15 | `…` (U+2026) as the last word means "any further values" | GLOSSARY.md:17 | true | `reach.rs:232` |
| 16 | wick's road rules use 10000 to 19999 | GLOSSARY.md:135 | true | road-rules parameter defaults 10000 / 19999 |
| 17 | Tabs layout 61 items in DD-WRT order; side menu 136 items in LuCI order | architecture.md:179-182 | true | `tabs.json`, `sidebar.json` top-level labels and counts |
| 18 | MCP header mismatch → 400 / -32020; unknown version → -32022 | architecture.md:248 | true | `mcp.rs:153`, `:212`; live: missing `Mcp-Method` → HTTP 400, code -32020 |
| 19 | Observe mode is the default and refuses apply | architecture.md:135 | true | `config.rs:294-295`; live MCP `apply` → "Apply is switched off: wickd runs in observe mode…" |
| 20 | "One keep tick a second and nothing else in the background" | architecture.md:287 (A20) | stale | `main.rs:288-289` spawns `tick_forever` and `health_forever` (DP-08) |
| 21 | Only `/login`, `/style.css`, `/keep.js` are public | lifecycle.md:46-47 | true | `guard.rs:437` |
| 22 | A foreign Host gets 421 | lifecycle.md:44-45 | true | `guard.rs:212`; tests `:938-942` |
| 23 | `Lifecycle::start` calls `applier::recover` first | lifecycle.md:174 | true | `lifecycle.rs:216` |
| 24 | Channel 36 → `vht_oper_centr_freq_seg0_idx=42`; password shown `(hidden)` | lifecycle.md:149-151 | true | live MCP `propose` on 8212 |
| 25 | `LOOK_ROUNDS` = 3 | writing-a-job.md §8 | true | `core/src/job.rs:47` |
| 26 | `RECORD_ANSWERS` = 4 | writing-a-job.md §15.4 | true | `applier.rs:157` |
| 27 | Settings capped at 256 KiB | writing-a-job.md §15.2 | true | `lifecycle.rs:71` |
| 28 | Programs looked up only in `/usr/sbin`, `/usr/bin`, `/sbin`, `/bin` | writing-a-job.md §7.2 | true | `linux.rs:55` |
| 29 | Four jobs can never be scheduled | writing-a-job.md §15.3 | true | `schedules/mod.rs:97-102` |
| 30 | The named registry, layout and places tests exist | writing-a-job.md §13 | true | `registry.rs:82,96,111,122`; `layout.rs:205`; `places.rs:328,346` (all pass) |
| 31 | Chapters have seven sections in this order | writing-a-job.md §12 | stale | 21 of 27 chapters add `## Sources` (DP-12) |
| 32 | "the four built jobs" | writing-a-job.md §1 | stale | 27 built |
| 33 | Road rules "not built yet" | manual/road-map.md:14-15 | false | road-rules is built (DP-07) |
| 34 | Wireless parameter units, defaults, ranges | manual/wireless-network.md:167-184 | true | `wireless_network/mod.rs:50-82` |
| 35 | Job parameter defaults and ranges across the manual | docs/manual/*.md | true for 57 of 60 | 3 omit the range (DP-12); none contradict the code |
| 36 | TCP ≥ 2 h 4 min, UDP ≥ 2 min (5 recommended); Linux 5 days / 120 s / 30 s; read, never set | manual/address-sharing.md:27-33 | true | RFC 5382 REQ-5, RFC 4787 REQ-5, docs.kernel.org; `address_sharing/mod.rs:53-63` |
| 37 | The hostapd file template is 39 lines | manual/wireless-network.md:199 | true | fixture has 40 lines: 1 synthetic comment + 39 |
| 38 | Per-job status in the parity headers | parity.md:113…694 | stale | 16 of 27 say "in progress"/"planned" (DP-05) |
| 39 | Wireless parameters include `sae_pwe`, from `concepts/wireless_network.rs` | parity.md:127 | stale | 3 parameters, folder is `jobs/` |
| 40 | LuCI: 138 items, 94 mapped | parity.md §3.1 | false | `sidebar.json`: 136 items, 92 mapped, 44 not planned |
| 41 | DD-WRT: 61 items, 39 mapped, 22 not planned; 125 layout links | parity.md §3.1 | true | `tabs.json` 61 / 39 / 22; 39 + 86 sections = 125 |
| 42 | Each chapter is built into the program under "Learn"; `?` jumps to the setting | manual/00-how-to-read.md:3-6 | true | `include_str!` in each `ABOUT`; served `id="guide-…"` and `href="#guide-…"` (13 on the wireless page) |

Totals: 34 true (one of them 57/60), 5 stale, 2 false, out of 42 rows. Every false or stale claim is about status or counts. None is about safety behaviour.

## Research citations table

| # | Citation | Where | Primary? | Supports the claim? | Evidence |
|---|---|---|---|---|---|
| 1 | RFC 9915, DHCPv6, Jan 2026, Internet Standard, obsoletes 8415 | networking-sources.md:76-77 | yes | yes | rfc-editor.org JSON: title, date, status, obsoletes RFC 8415 |
| 2 | RFC 10076, Nov 2026, updates 6724 (known-local ULA) | networking-sources.md:82, :125 | yes | yes | JSON: Proposed Standard, Nov 2026, updates RFC 6724 |
| 3 | RFC 9846, TLS 1.3, Jul 2026, obsoletes 8446 | networking-sources.md:83 | yes | yes | JSON: obsoletes list includes RFC 8446 |
| 4 | RFC 9818 (Jul 2025) updates RFC 7084 | networking-sources.md:82 | yes | yes | JSON: Informational, Jul 2025, updates RFC 7084 |
| 5 | RFC 9096: preferred ≤ 2700 s, valid ≤ 5400 s; updates 7084 | manual/ipv6.md:36-39 | yes | yes | RFC text: ND_PREFERRED_LIMIT 2700, ND_VALID_LIMIT 5400 |
| 6 | RFC 6092 REC-21 to REC-24 (IPsec passthrough) | manual/address-sharing.md:41-42 | yes | yes | AH, ESP, ESP-related ICMPv6, IKE UDP 500 (HIP is REC-26, not cited) |
| 7 | RFC 4787 REQ-5: UDP mapping ≥ 2 min, 5 recommended | manual/address-sharing.md:29-30 | yes | yes | RFC text REQ-5 |
| 8 | RFC 4787 REQ-9: hairpinning | GLOSSARY.md:103 | yes | yes | RFC text REQ-9 |
| 9 | RFC 5382 REQ-5: established idle ≥ 2 h 4 min | manual/address-sharing.md:27-28 | yes | yes | RFC text REQ-5 |
| 10 | Linux conntrack defaults (5 days, 120 s, 30 s) | manual/address-sharing.md:30-33 | yes | yes | docs.kernel.org nf_conntrack-sysctl |
| 11 | MCP 2026-07-28: no `initialize`, version in `_meta`, `server/discover`, `Mcp-Method`/`Mcp-Name`, -32020 / -32022 | networking-sources.md:79-81; architecture.md:244-249 | yes | yes | modelcontextprotocol.io changelog, major items 1-3, minor items 4 and 12 |
| 12 | DD-WRT `menu.c` at `4590aab`: eight tabs in order; Setup sub-tabs | parity.md:841-853, :1264 | yes (pinned source) | yes | Tabs Setup … Status in array order; Setup: index, IPV6, DDNS, WanMAC, Routing, Vlan, Networking, eop-tunnel |
| 13 | LuCI `ui.js` at `aa4865e`: missing order = 1000, then natural name order | parity.md:950-952, :1352 | yes (pinned source) | yes | menu sort: default 1000, tie broken with `L.naturalCompare` |
| 14 | OISD dropped hosts and plain-domains formats on 2024-01-01 | networking-sources.md:84 | yes (vendor page) | yes, with a nuance | oisd.nl: HOSTS and DOMAINS discontinued from 2024-01-01; the page still names "Domains (wildcards)" |
| 15 | iw source: "do not screenscrape this tool" (iw.c v6.7) | networking-sources.md:71 | yes | unverified | git.kernel.org returned 403 to my fetch |

The research files use primary sources almost throughout: RFC Editor metadata, kernel docs, source trees at pinned commits, and vendor documentation. "(unverified)" marks are used honestly. Weakness: section pointers are rare (DP-10).

## Guide in the GUI

Server: simulated, `--dev`, 127.0.0.1:8212. I fetched eight job pages and compared the text under "Learn: the guide for this page" with the Markdown, using 8-word sequences.

| Page | HTTP | Page bytes | Manual 8-grams found on the page |
|---|---|---|---|
| `/c/wireless-network` | 200 | 31,408 | 2044 / 2044 (100%) |
| `/c/gatekeeper` | 200 | 39,508 | 2382 / 2398 (99.3%; the gap is the split Apply list, DP-02) |
| `/c/traffic-shaping` | 200 | 24,350 | 1576 / 1576 (100%) |
| `/c/door-forwarding` | 200 | 21,730 | 1513 / 1529 (99.0%; same cause) |
| `/c/devices` | 200 | 15,523 | 888 / 888 (100%) |
| `/c/software` | 200 | 43,806 | 1843 / 1843 (100%) |
| `/c/backup` | 200 | 34,777 | 2481 / 2481 (100%) |
| `/c/name-lookup` | 200 | 29,557 | 2124 / 2124 (100%) |

- **What it does, why, risks.** Each page carries several parts of the guide:
  - "How this job is done": the ways and their trade-offs.
  - The facts read from the machine.
  - The settings form, each field with a `?` linking to `#guide-<label>` (13 links on the wireless page, each to an existing `id`).
  - "What this page may read and change on the machine", each change with its impact.
  - "What was read just now".
  - The full chapter, including "Safety notes".
- **Old menus.** `/old/tabs/9` and `/old/tabs/10` (SuperChannel, WiMAX) answer 200 with "not planned" and the reason. Anchors I checked land on the right card, or on a "Not here" or "Not yet" card that says why: `devices#section-wake`, `door-forwarding#section-auto`, `uplink#section-mac-clone`, `usage#section-history`, `access-rules#section-sites`. `health-checks#section-recovery` lands on a card that says recovery is "not built yet".
- **`/lifecycle`** answers 200 and lists the six stages with functions and files. `places.rs` tests keep it equal to `docs/lifecycle.md`.
- **Gaps.** List structure is broken (DP-02). The intro, the glossary and the parity list are not served (DP-06).

## Navigation and parity lists

`docs/parity.md` §2.1 gives DD-WRT's 61 sub-tabs in `menu.c` order, with page, build flag and `job › section`. §2.2 gives LuCI 24.10's menu in LuCI's sort order, with package, plus a table of 25.12 changes. §3 gives counts and gaps, and §1 a per-job catalogue with each job's status and ways. The layouts implement both lists, and the code tests every link. Status is honest overall: 24 built and 3 partly built, and each partly built part says so on its page. The per-job header lines contradict that (DP-05).

Spot-check of ten rows against the layouts and the served pages:

| Parity row | Layout | Page | Result |
|---|---|---|---|
| DD-WRT 1 Setup › Basic Setup → uplink › kind | `tabs.json` uplink / kind | `uplink#section-kind` on "How this job is done" | match |
| DD-WRT 10 SuperChannel → not planned | not_planned with reason | `/old/tabs/9` states the reason | match |
| DD-WRT 32 Port Forwarding → door-forwarding › forwards | door-forwarding / forwards | anchor on "Can the internet knock here?" | match |
| DD-WRT 37 DMZ → door-forwarding › dmz | door-forwarding / dmz | anchor present | match |
| DD-WRT 41 Keep Alive → schedules › reboot | schedules / reboot | anchor on "Restart on a timetable" | match |
| DD-WRT 43 Commands → not planned | not_planned (no shell) | `/old` page | match |
| DD-WRT 44 WOL → devices › wake (Not here) | devices / wake | "Not here" card | match |
| LuCI Services › Watchcat → health-checks › recovery | health-checks / recovery | card says recovery is not built | match (honest) |
| LuCI System › Scheduled Tasks → schedules › timetable | schedules / timetable | anchor present | match |
| LuCI Network › DHCP and DNS → address-pool › fixed (+ name-lookup) | address-pool / fixed | anchor on "The pool now" | match (primary target only) |
| Cross-map 44 Allowed hours → access-rules › hours | WAN Access → access-rules / block-device | no `section-hours` anchor | partial (DP-05) |
| §3.1 LuCI 138 / 94 | `sidebar.json` 136 / 92 | — | count drift (DP-05) |

## Git history

- 29 commits on `dev/firmware`, one author, each ending with the attribution line.
- **Messages say why.** Examples:
  - `1292ede`: "Choosing a diagnostics tool failed in observe mode, because keeping any proposal was refused…".
  - `a2b33cd`: "60 of those anchors were drawn nowhere".
  - `79be95f` names what was replaced and why.
  - Prefixes are consistent: research, standard, parity, foundation, judging, fix, batch N, integration, docs.
- **Merge commits.** Three: `c18159f` batch 3, `d8aeb78` batch 2, `be82a2e` batch 4. Batch 1 (`9009361`) is linear.
- **Judging reports before fixes.** Yes. `5375ee2` (21:21) and `b54c8d3` (21:30) are titled "(before fixes)". The fixes followed in `8c3cfef` (22:13). That same commit added each report's Fixes section.
- **Scope.** Very large commits (DP-13). Small, well-scoped ones exist too: `f0bb660` (+5), `1292ede` (+25).
- `main` stays at the skeleton import (`aef4eed`). Four batch branches remain.

## Change flow

| Stage or rule | Docs | Code | Result |
|---|---|---|---|
| look → choose → check → plan → apply → keep / undo | `lifecycle.md:53-134` (generated part) | `server/src/places.rs` `PLACES`; tests `every_function_named_is_in_its_file`, `the_lifecycle_doc_matches_the_code` pass | doc = code, enforced |
| Record written before each command | `lifecycle.md:169-172`, architecture A18 | `applier.rs:232` ff. (journal first, then `run_step` with the pending record) | match |
| Recover at start, unusable record moved aside, apply blocked | `lifecycle.md:174-183` | `lifecycle.rs:216-230`; `applier.rs:195-196`; tests `an_unreadable_record_is_moved_aside_and_never_overwritten`, `a_panic_during_apply_is_undone_from_the_record` pass | match |
| Observe mode is the default | README:5, architecture A6 | `config.rs:294-295`; live MCP apply refused, journaled ("called apply … refused") | match |
| Agent's high-impact plan waits for the owner | `lifecycle.md:193-196` | live `propose` of a channel change: "high impact: could cut someone off"; apply blocked by observe first | consistent (approval path not exercised: observe mode) |

## Decision records

- **Decided A1–A29** (`architecture.md:264-296`). Every row has a reason and a source: an owner quote, a standard ID or a round-1 finding ID. 18 rows are dated. About 5 name the code file. A11 to A29 are detailed and current. A20 has one stale sentence (DP-08).
- **Open O1–O18** (`:298-319`). Each has a reasoned leaning, and O17 and O18 have written designs. None has an owner, date or tracker. Five rows are partly or wholly closed but stay in the table (DP-09).
- **Traceability.** Decisions link back to round-1 IDs (A7 → WB-07, A14 → CD-01, A17 → WB-01, BB-14-1, A19 → CD-02). "Deviations from the first draft" (`:321-331`) is a good practice.

## Gates and release

| Gate | Status | Evidence |
|---|---|---|
| One command or script for fmt / clippy / test / size | no script; a checklist only | writing-a-job.md §16 (five commands; no size step) |
| CI | none | no `.github/`, no other CI file |
| fmt | clean | `cargo fmt --all -- --check` |
| clippy `-D warnings` | clean | re-run at the judged commit |
| tests | 889 pass | 71 + 710 + 108 |
| Advisory check (standard M-02, High) | none | no `deny.toml`; `cargo audit` and `cargo deny` not available |
| `Cargo.lock` committed | yes | `git ls-files` |
| Exact dependency pins with reasons | yes | `Cargo.toml:14-55`, each crate with why |
| Toolchain pinned (M-04) | no | no `rust-toolchain.toml`, no `rust-version` |
| `--locked` in documented builds | no | README.md:87, `.cargo/config.toml:7` |
| Musl build documented | yes | README.md:81-89; `.cargo/config.toml` (rust-lld, `crt-static`) |
| Reproducibility (bit-identical) | not documented, not tested | no statement in README or architecture |
| Release size measured | yes, by hand | README.md:82; artefact on disk 4,572,368 bytes |

## Open-source readiness

| Item | Status |
|---|---|
| LICENSE texts | missing (declared MIT OR Apache-2.0 in `Cargo.toml:8`, `README.md:287`) |
| SECURITY.md / vulnerability reporting | missing (standard M-07) |
| CONTRIBUTING | missing; `docs/writing-a-job.md` is an excellent contributor guide for jobs |
| Code of conduct | missing |
| CHANGELOG, version policy, tags | missing; version 0.1.0, no tags |
| Fixture sanitisation | documented (`packages/router/fixtures/README.md`, replacement table plus a full list of synthetic files); not scripted or tested; host name and NM UUIDs not covered (DP-11) |
| Private-value scan of fixtures | no stray MAC, no global IPv4, no e-mail, Tailscale names replaced; board host name present (file and lines in DP-11, value not repeated) |
| Stray machine-local file | `.cargo/config.toml.backup-drive` tracked |

## Round-1 re-check

Round 1 had no docs/process judge. As my brief asks, I checked claimed fixes from the four round-1 Fixes sections. Tests: 84 of 85 named tests exist and pass. Below are 16 fixes checked in detail.

| Round-1 ID | Claimed | My result | Evidence |
|---|---|---|---|
| BD-02 (board) | Fixed | Fixed (line ref drifted) | `the_ipv4_recording_holds_no_ipv6_route` at `ip.rs:336` passes; cited `ip.rs:27` now `READ_RULES_V4` |
| BD-03 (board) | Fixed | Fixed | `mcp.rs:652`, `:669` pass; live: missing `Mcp-Method` → 400, -32020, names the header; README `tools/list` curl works |
| BD-04 (board) | Fixed | Fixed | `main.rs:420` test passes; `files.rs:44` `writable_folder` accurate |
| CD-02 (code) | Fixed | Fixed | `places.rs:328`, `:346` pass; `lifecycle.md` markers at `:53`, `:134` |
| CD-07 (code) | Fixed | Fixed | `applier.rs:157` accurate; test `applier.rs:540` passes |
| CD-08 (code) | Fixed | Fixed (line ref drifted) | `lifecycle.rs:1080` passes; cited `:512` drifted |
| WB-01 (white-box) | Fixed | Partly fixed (record stale) | 7 of 8 named tests pass; `a_fixed_address_restarts_the_bridge_so_it_is_high_impact` removed in `4040e99`; a new fixed address is now low impact by design (A24); "every nm-shared plan is now high" no longer true (DP-04) |
| WB-03 (white-box) | Fixed | Fixed (line ref drifted) | `guard.rs:1130` passes; cited `guard.rs:479` is now `fn agent` |
| WB-07 (white-box) | Fixed | Fixed (line ref drifted) | `listen.rs:106` passes; cited `listen.rs:96` blank |
| WB-12 (white-box) | Fixed | Fixed | `applier.rs:552` passes |
| WB-13 (white-box) | Fixed | Fixed | `lifecycle.rs:1117` passes |
| WB-19 (white-box) | Not fixed | Not fixed | no CI, no `cargo deny`, no toolchain pin (DP-01) |
| WB-20 (white-box) | Fixed | Fixed | `text.rs:28` accurate; `a_quote_in_a_value_cannot_forge_another_cell` passes |
| WB-22 (white-box) | Fixed | Fixed (line ref drifted) | `config.rs:560` passes; cited `config.rs:269` drifted |
| BB-12-2 (black-box) | Fixed | Fixed | `field.rs:121` accurate; `field.rs:220` passes |
| BB-17-2 (black-box) | Fixed | Fixed (line ref drifted) | `lifecycle.rs:1071` passes |
| BB-18-1 (black-box) | Partly | Partly fixed (as claimed) | live `GET /c/nope` → 404 |

## Could not test, and why

- **Reproducible build.** The rules forbid building into the repo's `target/`, and a second clean build was out of scope. Not tested.
- **The README's runtime measurements.** Idle memory (8.9 / 11.9 MB) and "87 requests, every page 200" were not re-measured. I fetched 8 job pages, `/lifecycle` and the overview.
- **Owner approval and keep over the page.** These need apply mode and a login. I stayed in `--dev` observe mode, so I saw only the observe refusal.
- **iw.c citation.** git.kernel.org refused my fetch (403).
- **Advisory scan.** `cargo audit` and `cargo deny` are not installed, and installs are not allowed.
- **Board-only claims** (A24 drop-in on NetworkManager 1.46, the boot unit). No board access, by the rules.

## What is genuinely good

- Every chapter has a real child-level story and a real expert section. The stories are good teaching: a caretaker for NAT, number plates for MAC rules, a lighthouse for Wi-Fi.
- The guide is in the binary (`include_str!`), and the served text matches the Markdown at 99 to 100 percent.
- `docs/lifecycle.md` is generated from the same list as the `/lifecycle` page, and two tests fail if either drifts from the code.
- The README's 28 server parameters, the crate counts, the test counts and the binary size all matched what I measured.
- The research is primary-sourced. Everything I could check was correct, including RFCs dated 2025–2026 (9915, 9818, 9846, 10076) and the 2026-07-28 MCP revision.
- The DD-WRT and LuCI navigation lists are taken from pinned source commits, in their real order, and every layout link is tested to land on an anchor.
- Commit messages explain why. Judging reports were committed before the fixes.
- `docs/writing-a-job.md` §15 answers 14 questions a first job writer actually hit. Contributor guides rarely do this.
