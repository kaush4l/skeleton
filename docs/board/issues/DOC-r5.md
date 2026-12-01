# DOC: documents department, round 5 (commit 16ff8a0)

**Verdict.** The documents lane did what round 4 asked:

- 20 of the 23 tickets checked again are fixed by their own steps.
- The counts, sizes and parity figures now say where the true number comes from.
- `concepts.md` shows both the default and the first-start value.
- Every chapter names each number its job reports.
- The two lab steps that failed in round 4 now pass on this build.
- Links are clean: 341 links in 152 files, 0 broken.
- The 13 new decisions (A161 to A173) all name real code and hold.

But the merges after the documents lane outran the pages in three places, and one of them can lock an owner out:

- **The Pi page's way back is wrong** (DOC-22). After you are locked out, it says to disable the guard, and adds that "the next boot does not load the guard". It does. NetworkManager's drop-in, which `wickd install` puts in with the guard, says `Wants=wick-first-guard.service`, and that starts a disabled unit. `install.rs` says so itself.
- **Lesson 14 fails** (DOC-23). Its steps 2 and 3 now fail on the lab, because the lab answers `modinfo` (LN-6). The traffic-shaping chapter repeats the old claim.
- **Six pages say `wickd install` is "proposed" or "not built"** (DOC-24), one of them served in the Guide.
- **The MCP tool list is still five tools** in `concepts.md` and `architecture.md` (DOC-25).
- **The engineer's manual misstates the middleware order** and misses the steady server (DOC-26).

**Score: 7.5 / 10.** Most of round 4 is mended, but two Highs are open: a recovery step that locks the owner out again at the next boot, and a lesson whose steps fail as written.

## What was covered

| Check | Numbers |
|---|---|
| Tickets checked again by their own "To see it" steps | 23: DOC-1 to DOC-8, DOC-10 to DOC-15, DOC-17 to DOC-19, DOC-21, LN-1, K-7 to K-10 |
| Relative links and `#anchors` (round 4's script) | 152 files, 341 links: **0 broken** |
| File paths in backticks against `git ls-files` | 2,295. Misses are files that exist only on the router at run time, or files proposed for later. One real miss: `docs/research/hosting.md` (A164 says it is in work on another branch) |
| Code names in backticks against every identifier in the code | Every current document. 7 names point at code that is gone or renamed (DOC-25 to DOC-27). The rest are kernel, library or DD-WRT names, or keys made with `format!` |
| Manual chapters round 4 did not read in depth | 25 chapters. 10 read line by line; the rest by script and targeted reading. 114 parameters (default, range, unit) against each `Parameter`; every form label against its heading; 734 paths; about 90 claims by hand |
| `docs/engineering/` against the code | 4 files. 778 names by script, about 45 claims by hand, 7 Rust blocks |
| Course lab steps on this build | about 123 steps in 18 lessons, plus `flashing.md`; 48 Rust blocks against their files |
| CHANGELOG, round-4 section | 35 lines, each against the code, the live page or the lane's record |
| Decisions A161 to A173 | 13. Each "Where" opened; each number and name checked (limits, `KNOWN`, `LOSSY_FEWEST_LOST`, `WHAT_IT_PRETENDS`, `Ended`, `security_by_itself`, `--ipv4`/`--ipv6`, `range_words`). A37, A61 and section 8 were also read |
| `docs/plan.md` | read whole against the merges and `structure.rs` |
| README install part and the first-run commands in `b3-install.md` | read against `install.rs` (890 lines) and the five units. `wickd install` was run on this Mac three ways (alone, with `--first-guard-anyway`, and with an unknown word); never with `--apply`. `wickd --version` and `--help` were also run |
| Running program | `--machine simulated --dev` on 127.0.0.1:8413, started once and stopped by its PID. About 175 requests: 23 job pages, the Guide, the MCP `tools/list`, about 75 form posts to check and show a plan (none kept) |

## Check again

| id | verdict | evidence, in one line |
|---|---|---|
| DOC-1 | fixed | `gatekeeper.md:547-550` says pings: "Default: off (a fresh settings file). First start: on". Tunnel to home: "Default: off" (`:578`). Code `mod.rs:1192-1194`; live form shows `answer_pings` checked, `tunnel_to_home` not. A new small contradiction in the IPsec section beside it: DOC-30 |
| DOC-2 | fixed, plus a new ticket | `raspberry-pi.md` limits "out of the box" to Pi 5 and CM5 with both reasons (`:28-38`) and adds section 4a. The drop-in page says Pi 5 and names O30 (`:97-102`). The new section's step 6 is wrong: DOC-22 |
| DOC-3 | fixed | Lesson 15 step 2: the StevenBlack post answers step 1 word for word, "low impact", the notice, `--proto =https`, `--max-filesize 4194304`, `--max-time 15`. Lesson 4 step 2: "Stay on channel 149 at 80 MHz: …" is on the page |
| DOC-4 | fixed in part | The README, glossary, `working.md` and lessons 16 and 18 name seven tools and three scopes, matching `scope_needed` (`mcp.rs:260-266`) and `tools/list`. Left: `concepts.md:187-195`, `architecture.md:313-336` and `mcp.rs:278`. Now DOC-25 |
| DOC-5 | fixed | `00-how-to-read.md:57-62` defines both meanings. `concepts.md` has a "First start (recorded board)" column (`rebinding_protection` off, then on). `FIRST_START_BY_OTHERS_NOW` is empty (`every_concept_is_explained.rs:101`). Address sharing, home network and channel say "first start" |
| DOC-6 | fixed | No "28 jobs", "40 ways" or "247 options" outside history. The coverage line is made from the code: 29 jobs, 41 ways, 313 options. `assert_eq!(count, 29)` |
| DOC-7 | fixed | Stale sizes now carry their commit and point at the gate. The 8,000,000 budget appears only as history (`CHANGELOG.md:139`, A153, `check.sh` comments) |
| DOC-8 | fixed | README `:513-521` gives one parity statement with its row sets. The drop-in and comparison pages name the judge's row set (73 % of 145, 77 % of 109) |
| DOC-10 | fixed | Lesson 9 `:226-227`: RFC 3022 section 2 (2.1, 2.2), RFC 2663 section 3.1.1. Lesson 11 `:32`: "up to four hexadecimal digits" |
| DOC-11 | fixed | Lessons 4 (noise and busy are read), 5 (two, then three problems), 11 and 15 (eight lists) match the pages |
| DOC-12 | fixed | `read_list` and `assert_eq!(count, 29)` match their files. The test `every_rust_block_in_the_course_is_in_its_file` covers the course's 48 blocks |
| DOC-13 | fixed in part | `handover.rs`, `services_problem`, `DNSMASQ_RUNS`, `list_spamhaus_dropv6_v6`, "A1 on" and 11 `parse_ruleset` callers are all right now. Left: `architecture.md:387` (A37) still names `FAIL_CLOSED`, which is in no code. Now in DOC-27 |
| DOC-14 | fixed | `writing-a-job.md:805-808` names `registry::AREAS` and the test `every_built_job_is_in_exactly_one_area` |
| DOC-15 | fixed | The glossary has borrow (`:419`), lifetime (`:423`), owner, move, drop, `Arc`, `Mutex`, monomorphised, scope and autonomy. The engineering README promises terms only |
| DOC-17 | fixed | `usage.md:121` says "every 10 seconds" (the page uses `content="10"`). The Wi-Fi chapter says only reading steps are low impact (`:876-878`). The board's way heading has no id |
| DOC-18 | fixed | The C7 v2 file is marked "not found, see 6.2" (`dd-wrt.md:420`). The MD5 claim sits beside CVE-2025-56565 (`:482`). The `wlan1` command is warned (`raspberry-pi.md:123`). README, drop-in and Pi pages all say five services, as `server/systemd/` has |
| DOC-19 | fixed in part | Words are defined before use, and lesson 9 step 6 names the three plans. Still over 30 words: lesson 6 `:47` (51 words, the one round 4 named at `:45`), `:80` (38); lesson 9 `:91` (38), `:138` (53). Now DOC-31 |
| DOC-21 | fixed | No chapter says "does not report one". `NUMBERS_BY_OTHERS_NOW` is empty. Health checks lists all its keys (`checks_armed` … `most_jitter`, `most_lost_lately`), matching `fn metrics` |
| LN-1 | fixed | `road-rules.md:20`: Tailscale has four rules (5210, 5230, 5250, 5270). "five rules" is gone |
| K-7 | fixed | Same root as DOC-6 (above) |
| K-8 | fixed | The proposed rows are in `GLOSSARY.md` (default, first start, drop-in file, shared mode, flashing, and the rest). No conflict markers are left (`git grep` finds none) |
| K-9 | fixed | `docs/manual/moving-from-dd-wrt.md` exists and is served at `/guide/moving-from-dd-wrt` (200). The Guide links "Learn networking" to `/guide/course` (200). Its line 59 is stale: DOC-24 |
| K-10 | fixed | `docs/learn/flashing.md` exists, linked from the course map (`README.md:95`). One wrong section number in it: DOC-32 |

Totals: 20 fixed (DOC-2 with a new ticket), 3 fixed in part (DOC-4 → DOC-25, DOC-13 → DOC-27, DOC-19 → DOC-31), 0 not fixed, 0 could not check.

Parts left to other lanes in round 4, and where each stands now:

- **Firewall lane:** gatekeeper first-start lines, done. `known_spamhaus_dropv6`, done.
- **Address sharing:** first start, done.
- **Wifi lane:** channel first start, the impact line and the power command, all done.
- **Lead:** `architecture.md` handover, `services_problem` and the 28 jobs, done. `FAIL_CLOSED`, not done (DOC-27).
- **Server owner:**
  - `mcp.rs:2` header, done. `mcp.rs:278` "All six tools", not done (DOC-25).
  - `GUIDE_PAGES` (P-L1, K-9), done.
- **The shield lane's `read_list` re-quote:** done.

## New tickets

| id | severity | kind | title |
|---|---|---|---|
| DOC-22 | High | doc | The Pi page's "if you are locked out" step locks the owner out again at the next boot: NetworkManager's drop-in still wants the guard |
| DOC-23 | High | doc | Lesson 14 steps 2 and 3 fail on this build: the lab now answers `modinfo`, so the modules are "present" and the speeds give a plan |
| DOC-24 | Medium | doc | Six pages still say `wickd install` is proposed or not built, one of them served in the Guide |
| DOC-25 | Medium | doc | DOC-4's rest: `concepts.md`, `architecture.md` section 8 and `mcp.rs` still give five or six MCP tools, and `read` as look only |
| DOC-26 | Medium | doc | The engineer's manual is behind the merges: the guard is not the outermost middleware, `LONGEST_VALUE` is gone, and new modules, routes, tasks and `Wick` fields are missing |
| DOC-27 | Low | doc | `architecture.md` A61 names `last_undo_by_itself` (gone) and says what A169 reversed; A37 still names `FAIL_CLOSED` |
| DOC-28 | Low | doc | `docs/plan.md` is one merge behind and contradicts itself on install, the known exceptions and Wave D |
| DOC-29 | Low | doc | The CHANGELOG's round-4 section miscounts departments and lanes, and lists DOC-4, DOC-13 and K-1 as fully fixed |
| DOC-30 | Low | doc | The gatekeeper chapter's IPsec option says "On (the default)", then "Default: off" |
| DOC-31 | Low | doc | DOC-19's rest: four sentences of 38 to 53 words remain in lessons 6 and 9 |
| DOC-32 | Low | doc | Small slips: `flashing.md`'s section number, lesson 16's "yes", the tunnel way's reads, a stale curl comment, the README folder map's four units |

### DOC-22 · High · The Pi page's "if you are locked out" step locks the owner out again at the next boot: NetworkManager's drop-in still wants the guard
- **Kind:** doc
- **Where:**
  - `docs/boards/raspberry-pi.md:192-194` (section 4a, step 6)
  - The same commands, as "the way back", in `docs/judging/b3-install.md:173`
- **Seen:**
  - **The step.** Step 6 says: "If you are locked out, at the console: `sudo systemctl disable --now wick-first-guard.service`, then `sudo nft delete table inet wick_gatekeeper`. The Pi is then back to no firewall of wick's, and **the next boot does not load the guard**."
  - **The drop-in.** When the guard is enabled, `wickd install --apply` also installs `/etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf` (`install.rs:347-361`). That file says `Wants=wick-first-guard.service` (`server/systemd/NetworkManager.service.d/wick-first-guard.conf`).
  - **What `disable` does.** It removes only the unit's own `[Install]` links (`WantedBy=sysinit.target`). A `Wants=` in another unit still starts it.
  - `install.rs:345-346` says so itself: "Its `Wants=` starts the first guard whenever NetworkManager starts, enabled or not". The install record says the same (`b3-install.md:47-49`).
  - So at the next boot NetworkManager pulls the guard in, it loads, and SSH from `eth0` or `wlan0` stops again.
  - **No restart.** Small, same section: step 2 sets the password and step 3 edits `listen` and `tls` in `wickd.json`. Neither says `sudo systemctl restart wickd.service`. The README (`:213-214`) and install's last words (`install.rs:516`) say wickd reads the password only after a restart.
- **Expected:**
  - A recovery step that leaves the owner able to get in after a reboot.
  - The page's own claim ("the next boot does not load the guard") true.
  - The owner's bar: "work out of the box on raspberry".
- **To see it:**
  1. Read `raspberry-pi.md:192-194`.
  2. Read `install.rs:345-361`, then the drop-in file.
  3. Read systemd.unit(5) on `Wants=`: disabling a unit does not stop another unit's `Wants=` from starting it. Only `mask` does.
- **Smallest fix:**
  - Step 6: `sudo systemctl mask --now wick-first-guard.service` (or remove the drop-in, then `systemctl daemon-reload`), then the `nft delete`. Say how to undo it (`unmask`).
  - Mend the same line in `b3-install.md`.
  - Add "then `sudo systemctl restart wickd.service`" after steps 2 and 3.
- **Checks when fixed:** a test that each recovery command on a page undoes every `Wants=` that names the guard (the shipped units and the drop-in). Or a re-read against `install.rs`'s drop-in step.

### DOC-23 · High · Lesson 14 steps 2 and 3 fail on this build: the lab now answers `modinfo`, so the modules are "present" and the speeds give a plan
- **Kind:** doc
- **Where:**
  - `docs/learn/14-speed-and-fairness.md:101-107` (steps 2 and 3) and `:163-165` ("What wick cannot do")
  - `docs/manual/traffic-shaping.md:118-121`
- **Seen:**
  - **Step 2** says `sch_cake`, `ifb`, `act_mirred` and `cls_matchall` "all say 'could not tell'". The live `/c/traffic-shaping` says "sch_cake present ifb present act_mirred present cls_matchall present".
  - **Step 3** says download `90000` and upload `18000` give "Nothing is planned. Four problems, the first: 'Could not tell whether the kernel has the sch_cake module …'". The post now gives a plan: "Step 1: Shape uploads … to 18000 kbit/s", "Step 2: Shape downloads … through wick-ifb".
  - The cause is the lab's new `modinfo` answer (`simulated.rs:220`, LN-6), merged after the course was last checked.
  - `traffic-shaping.md:118-121` says the simulated board "says 'could not tell' and plans nothing"; lesson 14 `:163-165` says the same.
- **Expected:** "Every exercise works on the simulated machine exactly as written" (`docs/learn/README.md`). Same class as DOC-3.
- **To see it:**
  1. Open `/c/traffic-shaping` and read "What the kernel has".
  2. Type 90000 and 18000, then press Check and show the plan.
- **Smallest fix:**
  - Rewrite steps 2 and 3 around the plan the lab now shows (two steps, the CAKE and IFB commands, their impact). Keep "wick refuses rather than set up half a shaper" as text, not as a step.
  - Correct the chapter's "Reads" paragraph and the "What wick cannot do" line.
- **Checks when fixed:** a lab re-run; K-39 (a test that posts each lesson's form) would have caught it.

### DOC-24 · Medium · Six pages still say `wickd install` is proposed or not built, one of them served in the Guide
- **Kind:** doc
- **Where and seen:**
  - **The Guide.** `docs/manual/moving-from-dd-wrt.md:59`, under "What is not built": "An image to flash onto a DD-WRT router, and `wickd install`: proposed only". The program serves it at `/guide/moving-from-dd-wrt`, and the same words are on that page.
  - **The Pi page.** `docs/boards/raspberry-pi.md:157-159`: "A one-command installer is proposed … not built". The same page's section 4a, step 2 (`:173`), tells the reader to run it.
  - **Parity.** `docs/parity.md:1583`: "not built: compared, `wickd install` proposed".
  - **The drop-in page.** `docs/dropin/dd-wrt.md:75` says "What is missing for one-step install is everything README lists as about a dozen commands". Its own line 86 says "**Built: (a)**".
  - **The plan.** `docs/plan.md:96` still lists install in Wave C, as waiting for the drop-in proposal. Its own tracker (`:141`) and checklist say built.
  - **The software chapter.** `docs/manual/software.md:324-325` says wickd "is updated by hand today: stop it, replace the binary, start it". `wickd --help` says: "Run it again with a newer wickd to upgrade".
- **Expected:** One state, everywhere: built (F-55, A170), not yet run on Linux or the board. CHANGELOG, README, `wickd --help` and `install.rs` all say built.
- **To see it:** run `git grep -n -i 'install' -- docs ':!docs/judging' | grep -i 'proposed\|not built'`, and open `/guide/moving-from-dd-wrt`.
- **Smallest fix:**
  - Change the six lines to "built, not yet run on Linux or the board".
  - In the software chapter, name `sudo ./wickd install --apply` as the upgrade.
- **Checks when fixed:** the grep finds only the image and `.deb` as "proposed".

### DOC-25 · Medium · DOC-4's rest: `concepts.md`, `architecture.md` section 8 and `mcp.rs` still give five or six MCP tools, and `read` as look only
- **Kind:** doc
- **Where:**
  - `docs/engineering/concepts.md:187-195`, "The MCP tools" table: five rows. The same page's `:175` says "seven tools".
  - `docs/architecture.md:313` ("through five tools") and its table, and `:335-336` ("`read`, the default: look; `plan`: also propose; `apply`: all five").
  - `server/src/mcp.rs:278` (`/// All six tools.`)
- **Seen:**
  - `tools/list` on the program answers `['look', 'check', 'propose', 'import_dd_wrt', 'apply', 'keep', 'undo']`.
  - `scope_needed` (`mcp.rs:260-266`) gives `read` both `look` and `check`, and `plan` also `import_dd_wrt`.
  - The glossary's MCP row and the README are right. These three places, an expert's first stops, are not.
- **Expected:** One list everywhere, as DOC-4 asked. An owner making a `read` token learns it may also run the auto check (SEC-8).
- **To see it:** read the three places, then run the README's `tools/list` command.
- **Smallest fix:**
  - Add the `check` and `import_dd_wrt` rows to both tables, with their scopes.
  - Change "five" and "six" to "seven".
- **Checks when fixed:** extend `the_glossary_lists_every_mcp_tool_and_scope` to `concepts.md` and `architecture.md`.

### DOC-26 · Medium · The engineer's manual is behind the merges: the guard is not the outermost middleware, `LONGEST_VALUE` is gone, and new modules, routes, tasks and `Wick` fields are missing
- **Kind:** doc
- **Where and seen:**
  - **Middleware order.** `docs/engineering/working.md:156` says "`guard::gate` is the outermost middleware". `server/src/main.rs:908-910` wraps `steady::steady` last, so the steady server runs outside the guard. The steady server's work (answer timeouts, the send watcher, the worker sampler) appears in neither `working.md` nor `ownership.md`.
  - **Tasks.** `working.md:103` and `:522` say three tasks are spawned. The code also spawns:
    - a lateness sampler per worker (`steady.rs:590`);
    - a send watcher per connection (`steady.rs:652`);
    - the auto check, from the health tick (`health.rs:73`).
  - **A gone name.** `concepts.md:94` and `ownership.md:436` name `LONGEST_VALUE`, "16 KiB". It is gone since BB-M2. A171 and `core/src/field.rs:42` now have `LONGEST_LIST_LINE` = 4096, and each field states its own bound.
  - **The `Wick` tree.** `ownership.md:60-89` (the tree and the lock table) leaves out four fields of `Wick` (`main.rs:133-169`):
    - `checks` (`Mutex<auto_check::Reports>`)
    - `chain_checked` (`Mutex<pages::ChainChecked>`)
    - `steady` (`Arc<Steady>`, which has its own lock)
    - `machine`
  - **Ruleset copies.** `ownership.md:401` says every job "keeps its own parsed copy" of the ruleset. Since RQ-H3, `Ruleset` shares its parts behind an `Arc` (`b1-firewall.md:17`).
  - **The server table.** `concepts.md:159-200` has no row for `install.rs`, `auto_check.rs`, `monitor.rs`, `dropin.rs`, `concepts.rs`, `structure.rs`, `look.rs` or `pictures.rs`.
    - The command-line row (`:164`) leaves out `install`, `check`, `blocklist-summary` and `blocklist-build`.
    - The routes (`:197`) leave out `/concepts`, `/import/dd-wrt`, `/tunnel/new-end`, `/api/wickd`, `/skins/{name}`, `/admin/auto-check` and `/admin/sign-out-everywhere`.
    - `working.md:38-41` and `:169` have the same gaps.
- **Expected:** "This folder says how it works now" (`docs/engineering/README.md:53`). An expert who checks every line is told the guard sees every request first; it does not.
- **To see it:** read `working.md:154-158` beside `main.rs:900-915`; run `git grep LONGEST_VALUE -- '*.rs'` (nothing found).
- **Smallest fix:**
  - Correct the middleware order and add a paragraph on the steady server.
  - Name the new tasks and the four `Wick` fields.
  - Replace `LONGEST_VALUE` with A171's rule.
  - Add the eight modules, four commands and seven routes.
  - Date or redo the memory table's "own parsed copy" line.
- **Checks when fixed:** extend the name test (it checks `owner::function` only) to bare constants. A test that each `server/src/*.rs` module has a row in the server table.

### DOC-27 · Low · `architecture.md` A61 names `last_undo_by_itself` (gone) and says what A169 reversed; A37 still names `FAIL_CLOSED`
- **Kind:** doc
- **Where:** `docs/architecture.md:411` (A61), `:387` (A37), `:519` (A169)
- **Seen:**
  - **A61** says "The undo notice comes from the journal: the newest `undo, because …` line" and names `pages.rs` `last_undo_by_itself`. That function is gone. The notice now comes from `life.last_undo()` and `cause.by_itself()` (`pages.rs:328`, `lifecycle/endings.rs:113`).
  - A169 says how a plan ended is "a value kept in memory, never a journal sentence read back … the pages stop reading its sentences". A61 is not marked as amended.
  - **A37** names `jobs/gatekeeper/nftables.rs` `FAIL_CLOSED`. No code has that name (the rest of DOC-13).
- **Expected:** A decision that a later one reversed says "amended by A169". Every name exists.
- **To see it:** run `git grep -n 'last_undo_by_itself\|FAIL_CLOSED' -- '*.rs'` (nothing found).
- **Smallest fix:**
  - Mark A61 "amended by A169" and point it at `endings.rs` `Ended`.
  - Name in A37 what now does the fail-closed load.
- **Checks when fixed:** the name test extended to `architecture.md` (DOC-13 asked for it).

### DOC-28 · Low · `docs/plan.md` is one merge behind and contradicts itself on install, the known exceptions and Wave D
- **Kind:** doc
- **Where and seen:**
  - **One merge behind.** `docs/plan.md:9` says "after the links merge (`2aed58c`)". `:66` says "In work now: ux (round 3)". The ux lane merged at `16ff8a0`. `:67-68` says "Round 5 starts when joins is in"; round 5 runs on this build without joins.
  - **Install.** `:96` (Wave C) has install waiting "for the dropin proposal". `:141` and the checklist say built (DOC-24).
  - **The known exceptions.** `:142` says "71 known exceptions". `server/src/structure.rs` `KNOWN` has 67 rows at this commit (it only shrinks, A163).
  - **Wave D and memory.** Wave D item 4 (`:108`) and the checklist row "Idle memory under 20 MB" still list RQ-H3, RQ-H4 and H1 as to do. All three were merged (b1-firewall, b1-lifecycle, b1-door).
- **Expected:** "Updated by the lead at every merge" (`:7`).
- **To see it:** read `plan.md` beside `git log --merges 2ee50c7..16ff8a0`.
- **Smallest fix:** refresh the header and "In work now", move install out of Wave C, write "the count is in `structure.rs`", and drop the three fixed ids from Wave D.
- **Checks when fixed:** read again.

### DOC-29 · Low · The CHANGELOG's round-4 section miscounts departments and lanes, and lists DOC-4, DOC-13 and K-1 as fully fixed
- **Kind:** doc
- **Where:** `CHANGELOG.md:15-108` ("The board, round 4")
- **Seen:**
  - **Counts.** It says "six test departments, fifteen lanes". The board (`docs/board/README.md:814`) says "125, by eight departments". UNDER-TEST-3 counts sixteen lanes, including `b1-ux`, which the section does not name (known, see below).
  - **Fixed in part.** "The documents: … (DOC-1 to DOC-8, DOC-10 to DOC-15 …)" counts DOC-4 and DOC-13 as fixed; both are fixed in part (DOC-25, DOC-27).
  - **K-1.** "Devices and usage are shown to an agent only with the owner's word (K-1)". The owner has no way to give that word in this build:
    - the token form on `/c/admin-access` has no `people` field (the handler reads one, `account.rs:167`);
    - `wickd token` always passes `false` (`main.rs:302-303`, "until `cli.rs` reads `wickd token --people`").
- **Expected:** "Every change a user of the router would notice is written here" (`:3`), and no more than the code does.
- **To see it:** read the section beside the board's round-4 row and `main.rs:302`.
- **Smallest fix:**
  - Correct the counts and add the look's third round.
  - Write "(DOC-4 and DOC-13 in part)".
  - Write "K-1, in part: no token can be given it yet", or wait for the joins lane.
- **Checks when fixed:** read again after the joins merge.

### DOC-30 · Low · The gatekeeper chapter's IPsec option says "On (the default)", then "Default: off"
- **Kind:** doc
- **Where:** `docs/manual/gatekeeper.md:554` and `:562-564`
- **Seen:**
  - `:554` begins "On (the default): a home device …". Eight lines later the section says "Default: off (a fresh settings file). First start: on."
  - The code: `Settings` derives `Default`, so the value is `false`. `serde(default = "ipsec_by_default")` gives `true` only when a settings file lacks the key (`gatekeeper/mod.rs:304-305`, `:372-374`).
  - The first start sets it on (`:1193`).
- **Expected:** one meaning of "default" (`00-how-to-read.md`, DOC-5).
- **To see it:** read `:552-564`.
- **Smallest fix:** "On (as the first start sets it): …".
- **Checks when fixed:** read again.

### DOC-31 · Low · DOC-19's rest: four sentences of 38 to 53 words remain in lessons 6 and 9
- **Kind:** doc
- **Where:** `docs/learn/06-dhcp.md:47-50` (51 words, the DHCP option list), `:80-83` (38); `docs/learn/09-sharing-one-address.md:91` (38), `:138-142` (53, lesson 9 step 6 as rewritten)
- **Seen:** a sentence-length script over lessons 1, 6 and 9, with lists, quotes and the "For grown-ups" lines left out. Lesson 1 is clean.
- **Expected:** "Short sentences" (`CONTRIBUTING.md`); the audience is ten years old.
- **To see it:** read the lines.
- **Smallest fix:**
  - Make the option list a bulleted list.
  - Split step 6 after "shared mode".
- **Checks when fixed:** the script finds none over 30 words outside lists and sources.

### DOC-32 · Low · Small slips: `flashing.md`'s section number, lesson 16's "yes", the tunnel way's reads, a stale curl comment, the README folder map's four units
- **Kind:** doc
- **Where and seen:**
  - **Section number.** `docs/learn/flashing.md:72-73` says `sysupgrade -T` is in "the drop-in plan, section 9". It is in section 5 (`dropin/dd-wrt.md:161`); section 9 covers only `-F`.
  - **Lesson 16.** `docs/learn/16-keeping-the-router-safe.md:146` quotes "Security fixes by themselves ... yes". The Software card says "on".
  - **The tunnel's reads.** `docs/manual/tunnel.md:90-92`: the WireGuard way's "Reads:" list leaves out `ss`, which `wireguard_nm.rs` reads since NET-6. The chapter names `ss` only later, at `:205`.
  - **A stale comment.** `packages/router/src/jobs/hosting/nm_dnsmasq_curl.rs:18-22`: the header shows curl with `--fail` and no `--ipv4`, and says the curl file holds the user "for deSEC" only. The code (`:69-82`) and `hosting.md:250-257` are right.
  - **The folder map.** The README's `:467-470` lists four units under `server/systemd/`. `wick-first-guard.service` is missing, and the README's own `:106` says five.
- **Expected:** each line matches its page or code.
- **To see it:** read the lines; open `/c/software`.
- **Smallest fix:** correct each line.
- **Checks when fixed:** read again.

## Already known (not filed again)

- **known: K-1** (joins lane, not in this build). New:
  - `docs/manual/admin-access.md:308-311` and `docs/manual/usage.md:254-257` tell the owner to make a token "the form says … may see who is at home (`people` on)". The live token form has no such field, and `wickd token` passes `false`.
  - So the chapters describe a control that does not exist yet. The CHANGELOG line is DOC-29.
- **known: K-39 / P-L2** (no test keeps the course's lab steps true). DOC-23 is the second time a merge broke a lesson silently (DOC-3 was the first). Every other lab step passed this round, about 123 tried.
- **known: UNDER-TEST-3** "CHANGELOG … does not yet name the look's third round". Still true: nothing from `b1-ux` (UX-1 to UX-25, UI-7, UI-8, UI-15, UI-20) is under round 4's Added or Changed.
- **known: O30** (TLS on a Pi 4). Every page now states it the same way.
- **known: OW-6** (a private path in old history). Not repeated.

## The list to 9.5

Fix DOC-22, DOC-23, DOC-24, DOC-25 and DOC-26, and land K-39 (a test that posts each lesson's form and looks for the quoted sentence). With those done, only Lows of taste are left: DOC-27 to DOC-32.

**What no ticket covers yet, and keeps the area under 9.5:**

- No test checks a recovery or install command on a page against the units it acts on. DOC-22 is the kind of mistake that only a reading catches.
- The name test checks `owner::function` only. Bare constants (`LONGEST_VALUE`) and `architecture.md` are not checked.
- No test checks that each `server/src/` module and route has a row in the engineer's server table.
- Prose numbers outside the generated parts (the plan's 71) still depend on the lead's hand.

**Could not test:**

- `wickd install --apply`, `look()` and `RealHands` on Linux: forbidden here, and there is no Linux.
- The README's and `b3-install.md`'s board commands: `sudo`, `scp`, `systemctl`, `nft -c`, `useradd`, and `curl -sI http://127.0.0.1:8088/` on the board.
- `cargo build` and `scripts/check.sh` (no builds).
- The Pi steps (no Pi).
- Lesson 1 step 4 (it saves a layout preference).

**Only the board can show:**

- Whether NetworkManager's `Wants=` really brings the guard back after `disable`, on the board's systemd (DOC-22). The systemd manual and `install.rs`'s own comment both say it does.
- Whether a first `wickd install --apply` on a machine with no `br-wick` keeps SSH, as the README promises.
- Whether the traffic-shaping plan the lab now shows (DOC-23) matches the board kernel's real modules.
