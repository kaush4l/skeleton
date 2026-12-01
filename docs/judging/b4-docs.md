# Round 5, documents builder, second round (`dev/b4-docs`)

Branch `dev/b4-docs`, from `dev/firmware` `d1a4686`; `dev/firmware` merged in twice (`5b75f6d`
for K-53 and K-67, then `88cfc0a`). Port 8262, simulated machine only, settings in the
scratch folder (`scratchpad/board/docs2/`). The server was started once
(`wickd --machine simulated --dev`) and stopped by its PID.

Each new test was first run on the documents as they were and failed there ("seen failing").
Every number below names the command, or the file and line, it came from.

## Tickets

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| DOC-22 | fixed (by hand steps; a switch wished for) | `the_pi_pages_way_back_undoes_everything_that_loads_the_guard_at_boot` (seen failing on the old step 6) | `966f6ea` | Pi page step 6: the way back undoes all three loaders of the first guard: the unit's link (`systemctl disable`), NetworkManager's drop-in (`rm`, then `daemon-reload`), and the guard's two files (moved aside, because `wick-apply-kept.service` loads `first-guard.nft` itself when the gatekeeper has no kept rules); then `nft delete table`. Why `mask` fails here, how to check after a reboot, how to turn the guard on again, "not tried on a Pi". Steps 2 and 3 now restart wickd; step 2 warns that the next boot loads the guard even when install held it |
| DOC-23 | fixed | `every_marked_lab_step_quotes_what_the_lab_says` (seen failing on lesson 14 as it was: both old quotes) | `2e9d76b` | Lesson 14 steps 2 and 3 say what the lab shows now (modules "present", made up; a two-step CAKE plan); new step 5 keeps the lesson's idea with a refusal the lab really gives (a priority rule on the HTB way); "What wick cannot do" and the traffic-shaping chapter's "Reads" paragraph mended |
| DOC-24 | fixed in my files; parity.md for others | `no_current_page_calls_wickd_install_unbuilt` (seen failing: 3 lines) | `3311947`, Pi page in `966f6ea` | The Guide's moving-from-DD-WRT page, the Pi page, the drop-in plan and the software chapter say install is built, not yet run on Linux or the board; the software chapter names `sudo ./wickd install --apply` as wickd's upgrade |
| DOC-25 | fixed in my files and `mcp.rs:278`; architecture.md for the lead | `the_engineers_mcp_table_lists_every_tool_with_its_scope` (seen failing: no `check` row) | `85b515e` | concepts.md's MCP table has 7 rows (adds `check`, read; `import_dd_wrt`, plan) and says a `read` token may run the auto check; the admin access chapter names each tool under its scope; `/// All six tools.` became seven |
| DOC-26 | fixed | `the_engineers_server_table_names_every_module_route_and_command` (seen failing: 34 gaps), `every_constant_the_engineering_manual_names_is_in_the_code` (fails when `LONGEST_VALUE` is written back) | `809a206` | working.md: the steady layer is the outermost door, the guard the next; three more kinds of task; every command. ownership.md: `checks`, `chain_checked`, `machine`, `steady` in the tree; three lock rows; the "no `Rc`, no `RefCell`" line names `steady.rs`'s one-thread `Connection`; the memory table's ruleset line says it was measured before RQ-H3. concepts.md: 13 server rows, 4 commands, 16 routes. New working.md section 11 on install. `LONGEST_VALUE` was already gone from these pages when the branch started |
| DOC-30 | fixed | read again | `af54b5b` | "On (as the first start sets it)" |
| DOC-31 | fixed | `scratchpad/board/docs2/long.py` over lessons 1, 6, 9: none over 30 words (lesson 1's one hit is two sentences my splitter joins at ".)") | `3f942a6` | The DHCP options and lesson 9's three plans are lists; two sentences split |
| DOC-32 | fixed but one; hosting comment for others | read again; `/c/software` read on the lab | `16b94fc` | flashing.md: sections 5 (`-T`) and 9 (`-F`); lesson 16 quotes the Software card as it reads now; the tunnel's Reads name `ss` and the running firewall rules; the README's folder map has the first guard's unit, its files and the drop-in |
| K-39 | fixed (lessons 4, 14, 15) | `every_marked_lab_step_quotes_what_the_lab_says` | `2e9d76b` | A lab step ends with `<!-- lab: job \| key=value -->`; the test builds the job on the showcase board, posts the typing, and looks for each quote in the job's page, form and answer. 19 steps marked; the count may only grow |
| K-53 | fixed in part | - | `91ecaf9` | GLOSSARY: **answer not taken**, **waiting before wickd turns to a request** (added lines). Folding **drop** with **lost lately** changes an existing row: Needs from others. The ten rows of swarm-architect-2 6 come with their stories |
| K-67 | fixed in part | - | `d69cb29`, `809a206` | working.md section 11 walks through install; lesson 16 names `sudo ./wickd install --apply`; the gatekeeper chapter says a first guard turned on later loads over kept rules until the next boot. The units' comments: Needs from others |

## Where the numbers came from

- **Seven MCP tools, their scopes:** `scope_needed`, `server/src/mcp.rs:260-266`; the order,
  `mcp.rs` test at `:895`. The test reads `scope_needed`, so the number is never typed in a test.
- **Wick's four fields left out:** `server/src/main.rs:133-169` (`checks`, `machine`, `steady`,
  `chain_checked`).
- **Middleware order:** `server/src/main.rs`, `fn app`: `.wrap(look_before_job_pages)`,
  `.wrap(guard::gate)`, `.wrap(steady::steady)`; actix runs the last `wrap` first.
- **Tasks:** `grep -n spawn server/src/*.rs`: `main.rs:767-769` (three), `steady.rs:597`
  (sampler per worker), `steady.rs:659` (send watcher per connection), `health.rs:73` (auto check).
- **13 server rows:** `ls server/src/*.rs server/src/lifecycle/*.rs` without `*_tests.rs`, against
  the table; the test prints the list. **4 commands:** the `  wickd <word>` lines of `cli::HELP`.
  **16 routes:** every `.route("…")` and `const PATH` outside `#[cfg(test)]` in `server/src/`.
- **19 marked lab steps:** `grep -c "<!-- lab:" docs/learn/*.md` (8 + 6 + 5).
- **Lesson 14's quotes:** posted on the lab at `127.0.0.1:8262` (`scratchpad/board/docs2/post.py`),
  then kept by the test.
- **The first guard's loaders:** `server/systemd/wick-first-guard.service` (`WantedBy=`),
  `server/systemd/NetworkManager.service.d/wick-first-guard.conf` (`Wants=`),
  `server/src/boot.rs` `put_back_guard` (`run(life, &way, &load(first_guard_file))` when there is
  no kept table), `install.rs:345-361` (the drop-in goes in with the guard).

## What K-39's test covers, and what it cannot

It would have caught DOC-23 (seen: it fails on lesson 14 as it was) and DOC-3 (the old lesson 4
quoted "Quietest channel this radio may use at 80 MHz: 100", and lesson 15 "(it is used with the
next Apply)": neither is on the page now). It builds the job as `wickd --machine simulated` does
(`Simulated::showcase`, probe, adopt, look), so a fixture or a job's words changing breaks it.

It cannot see: the server's own words around a job (labels such as "you will notice", step
numbers, banners, the "What changes" table), other pages a step opens, what the lifecycle adds
(the gatekeeper's waiting banner, first-start adoption order), or a step that is not marked. 19
of about 123 steps are marked. Marking the rest is the next round's work; the count may only grow.

## Decisions to propose

- **P-1.** A lab step the course quotes is marked `<!-- lab: … -->` and kept by the test; a
  lesson's new step comes with its mark.
- **P-2.** A recovery command on a page is checked against the files it undoes (as the Pi
  test reads `server/systemd/` and `boot.rs`), not only read.

## Glossary rows added

**answer not taken** (write timeout, slow reader); **waiting before wickd turns to a request**
(event-loop lag).

## Needs from others

1. **Security lane (`server/src/install.rs`, `server/src/boot.rs`). A held first guard does
   not stay held across a reboot.** Install holds the guard on a machine with no `br-wick` but
   enables `wick-apply-kept.service`. Once `wickd password` has written `wickd.json`, every
   boot runs it, and `put_back_guard` loads `/usr/lib/wick/first-guard.nft` through the helper
   when the gatekeeper has no kept table. So a fresh Pi is locked out at its first reboot,
   unless the reader's way in from step 1 works. Read from the code, not run (no Linux here).
   The wish: `wickd install --first-guard-off` (or `--apply --without-first-guard`) that
   - disables `wick-first-guard.service`,
   - removes `/etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf`,
   - runs `systemctl daemon-reload`,
   - leaves a root-owned mark (say `/usr/lib/wick/first-guard.off`) that `put_back_guard` reads
     before it loads the first guard, and says so in the journal,
   - deletes `table inet wick_gatekeeper` last.
   The same mark would let install's hold survive a reboot. When it exists, the Pi page's step
   6 becomes that one command, and the test `the_pi_pages_way_back_…` is changed with it.
2. **Security lane (`packages/router/src/jobs/hosting/nm_dnsmasq_curl.rs:18-22`, DOC-32).** In
   the header, replace "holding the address (and, for deSEC, the user and token)" with
   "holding the address and, for every provider but DuckDNS, `user = "<user>:<token>"`", and
   the shown command's `--fail` with `--ipv4 --fail-with-body` (as `CURL` at `:69-82`; the
   IPv6 one uses `--ipv6`).
3. **Lead (`docs/architecture.md`, DOC-25).** `:313` "through five tools" → "through seven
   tools"; in the table, after `look`, add `` | `check` | run the auto check once; read-only
   tests, one ping and one name lookup; changes nothing | `` and after `propose` add
   `` | `import_dd_wrt` | DD-WRT's `nvram show` text made into one plan per job; nothing runs | ``;
   `:335-336` → "(`read`, the default: look and check; `plan`: also propose and import_dd_wrt;
   `apply`: all seven)".
4. **Owner of `docs/parity.md` (`:1583`, DOC-24).** The last cell → "built: `wickd install`
   (F-55, A170), not yet run on Linux or the board; the `.deb` and an image recipe proposed
   (dropin/dd-wrt.md 2)". Then remove `docs/parity.md` from `INSTALL_PROPOSED_BY_OTHERS_NOW`.
5. **Server owner (`server/src/cli.rs:136`, help text).** "is read (look only)" → "is read
   (look and run the auto check)": `scope_needed` gives `read` both.
6. **Lead (`GLOSSARY.md`, K-53).** Fold **lost lately** into **drop**: in the drop row,
   "a **slowdown** (most of the last few minutes' p99s well above usual)" → "a **slowdown**
   (most of the last few minutes' p99s well above usual, or more tests lost than "Lossy when
   tests lost": see **lost lately**)".
7. **Install owner (`server/systemd/*`, K-67).** The units' comments list the hand install
   commands. Replace each list with "Installed by `wickd install` (server/src/install.rs)",
   in the same release as another unit change, so installed boards upgrade once.
8. **`docs/judging/b3-install.md:173`** gives the old way back. It is a record, left as it
   was; the Pi page is the current way back.

## Seen for other lanes or the architect

- `admin-access.md` "May see who is at home" and `wickd token --people`: `cli.rs` now reads
  `--people`; whether the token form has the field was not checked this round (K-1).
- The section heading "3. One request through the guard" in working.md now starts with the
  steady layer; the name is still fair, but "through the doors" would fit better.

## Links

`scratchpad/board/docs/links.py`: 157 files, 353 relative links, 0 broken.

## The gate

`scripts/check.sh` exit 0 on `9534164` (the record's first commit, after the
`88cfc0a` merge). Formatting, `clippy -D warnings`, 2,032 tests passed, 0 failed, 1 ignored.
The board binary is 8,307,288 bytes (budget 12,000,000, aim 10,000,000). The "before" binary was not
built: disk is short and this lane changes no code but comments and embedded pages. Supply
chain not checked (cargo-deny and cargo-audit are not installed).
