# ARCH: where the code should be deeper (architect, round 4, 2026-12-01)

**Verdict.** The two big seams are real and well kept: the machine (two adapters, five methods)
and job against way (`Concept`, fourteen calls in front of about a thousand lines). The friction
is somewhere else: in ideas that crossed a seam because a rule said where a *name* must live but
no module owned the *idea*. "The inside networks" lives in a program file and ten jobs; "the
monitor" lives in a job's folder and is put in order by the server; "a change in flight" is a
pure state machine, an applier and two hundred lines of glue that must agree; "the board in a
test" is copied into 33 files. None of these is a bug today. Each is where the next four feature
areas (more networks, Tailscale, relays, observability) will put their weight, so the first four
tickets should land before those lanes start. Nothing here asks for a new crate or a macro.

**Second pass (the same day, code at `c16fc7f`).** The owner's bar asked for "no spaghetti" as
something measured, so the code was measured: every function, every file, each crate's `use`
graph, and one look of every job at the recorded board. The jobs hold up: 29 of 29 are laid
out in the lifecycle's order, one function of 1,795 does two steps, no job names a job. The
server does not: 26 of its 35 modules are one circle through `main.rs` (ARCH-13). And what
the machine said is kept once per job, 614 KB where 133 KB is different (ARCH-17), which is
the root the two open Highs about memory share. Seven tickets were added, ARCH-13 to ARCH-19.
**Code structure scores 7.0 of 10**; the shortest list to 9.5 is in
[the second record](../../judging/swarm-architect-2.md), section 3.6.

**Third pass (the same day; code at `c847705`, then `d13cf98`).** Seven tickets came with the
hosting designs ([the third record](../../judging/swarm-architect-3.md), 8.1), ARCH-20 to
ARCH-26: four wait with hosting (ARCH-20, 21, 25, 26), and three were faults in that day's code
(ARCH-22, 23, 24), two of them mended since (A196, A191). Two more came with the round-5
decisions: ARCH-27 for the health lane (an HTTPS check has no bound on what it reads) and
ARCH-28 for the importers (a move of the home network that the pool's fixed addresses stop).

The words used: **module** (anything with an interface and an implementation), **interface**
(everything a caller must know: types, invariants, ordering, errors), **depth** (much behaviour
behind a small interface), **seam** (where behaviour can change without editing in place),
**adapter** (a concrete thing at a seam), **leverage** (what callers gain), **locality** (what
maintainers gain). The **deletion test**: delete the module in your head; if complexity vanishes
it was a pass-through, if it comes back in N callers it earns its keep.

## What was covered

| What | Number |
|---|---|
| Commits walked (`git log -300 --stat`, of 348) | 300 |
| Rust in the tree at `2ee50c7` | 203 files, 106,921 lines (jobs 59,469; server 18,604; programs 9,443; core 5,775) |
| Rust files changed in 10 or more of those commits | 15 (`server/src/main.rs` 21, `pages.rs` 19, `handler_tests.rs` 14, `core/src/job.rs` 13, `wireless_network/hostapd.rs` 13, `simulated.rs` 12, `lifecycle.rs`, `programs/mod.rs`, `programs/dnsmasq.rs`, `gatekeeper/nftables.rs`, `backup/mod.rs` 11 each, `html.rs`, `boot.rs`, `concept.rs`, `address_pool/mod.rs` 10 each) |
| Files read whole | 6 |
| Files read in part (header, outline, the parts cited) | 41 |
| Board recordings looked into | 7 |
| Documents read first | `GLOSSARY.md`, `architecture.md` (A1 to A153, the Open table), `writing-a-job.md`, `lifecycle.md`, `plan.md`, `parity.md` (the index, eight job entries, 1.28, 1.29, 3.2, 4), `research-quality.md` (the findings list), the round-3 queued list |
| Built or run | nothing: reading only (see "Could not test") |
| **Second pass:** Rust measured at `c16fc7f` | 203 files, 108,488 lines, 80,007 outside tests (jobs 44,639; server 14,655; shared router modules 9,077; programs 7,171; core 4,465) |
| Functions measured | 5,841 with a body, 3,511 outside tests |
| `use` graphs built | 3 crates: 99 modules, 332 uses between them |
| Looks run, in the architect's scratch folder | 29 jobs on the simulated machine's recorded board: 384 questions, 239 different, 614,410 bytes of answers |
| Documents read for the second pass | the board after round 4; the issue files NET, SEC, BB, RUN, DOC, UI, UX; the space study; `swarm-web.md`; `docs/standard.md` section 5 |
| Built or run for the second pass | in the scratch folder only: a std-only measuring script, and a small look harness built offline there. Nothing in the repo, no server |

## Tickets

| id | severity | kind | title |
|---|---|---|---|
| ARCH-1 | Medium | debt | The inside networks are one idea spread over ten jobs and one program file |
| ARCH-2 | Medium | debt | The monitor is eight files in three crates, put in order by the server's tick |
| ARCH-3 | Medium | debt | A change in flight is three modules the lifecycle keeps in step by hand |
| ARCH-4 | Medium | debt | The board in a test has no module: one helper copied 33 times, 46 hand-made boards, one central list |
| ARCH-5 | Medium | debt | The tunnel job's two ways are two jobs: its `Seen` names both in comments |
| ARCH-6 | Medium | debt | Four ways to fill another job's form, each with its own types |
| ARCH-13 | Medium | debt | 26 of the server's 35 modules are one circle, through `main.rs` |
| ARCH-17 | Medium | debt | What the machine said is kept once per job: the same answer is asked and kept up to twenty times |
| ARCH-20 | Medium | debt | The server knows one package, so a second has no place to plug in |
| ARCH-21 | Medium | debt | The helper's unit check knows one shape, and it lives far from who writes the unit |
| ARCH-22 | Medium | bug | A program that will not die holds one of the helper's places for ever |
| ARCH-23 | Medium | gap | A session is not tied to the address it came from, and browsers do not keep cookies apart by door |
| ARCH-27 | Medium | gap | An HTTPS check reads the whole page on every round, and the time it reports is the page's |
| ARCH-28 | Medium | gap | An import that moves the home network to other addresses cannot be finished while the pool holds a fixed address |
| ARCH-7 | Low | debt | "Read, or not known and why" has four spellings |
| ARCH-8 | Low | debt | The view tree carries words where the renderer needs types |
| ARCH-9 | Low | debt | Every part of wickd with its own memory adds a lock to `Wick` and lines to `main.rs` |
| ARCH-10 | Low | debt | `html.rs` is five modules in one file, two of them deep and hidden |
| ARCH-11 | Low | debt | A line kept as written costs three hand-written impls, 49 times |
| ARCH-12 | Low | debt | The timetable's approvals live inside the lifecycle |
| ARCH-14 | Low | debt | Two small circles: one line in the router package, and core's types |
| ARCH-15 | Low | debt | Eleven functions over 100 lines, four files over 1,500, nine functions nested deeper than six levels |
| ARCH-16 | Low | debt | A job's parameters are drawn, taken and checked by hand in 25 jobs; a way's are done by the concept |
| ARCH-18 | Low | debt | Small departures from the lifecycle's order and names: 11 ways, 12 pages, 9 checks, two command builders |
| ARCH-19 | Low | debt | Eight bounds on what wickd keeps are constants, and the password check's cost has no name |
| ARCH-24 | Low | gap | `RestrictNamespaces=yes` may do nothing on the board, by systemd's own manual |
| ARCH-25 | Low | gap | A way can say which programs it needs, not what hardware |
| ARCH-26 | Low | gap | wick can say how to install what a way needs, and cannot install it |

**First: ARCH-1.** It is the smallest change to production code with the most callers (ten
files name the main bridge), it only moves readers that already have tests, and the owner's
first-named feature ("a sub network") cannot start cleanly without it. ARCH-4 belongs in the
same quiet window, because both sweep the job files and every later ticket is checked through
the board in a test. ARCH-2 goes before the observability lane and ARCH-3 before anything new
runs a command by itself.

**Of the second pass, ARCH-17 first:** two lanes are fixing its known halves now (RQ-H4 and
RQ-H3 are in Doing), and its shape is what makes them one fix. Then ARCH-13 together with
ARCH-9, in the steady lane's second round. ARCH-16 and ARCH-18 belong to the window in which
ARCH-1 and ARCH-4 sweep the jobs.

Known before, not filed again: `known: RQ-M3` (the keeper and `in_flight` can disagree; ARCH-3
is the deepening that closes it, with three more places found); `known: RQ-M5` (control flow by
matching English; ARCH-8 is the same family in other places); `known: RQ-H2` (callers must look
before they lock; the web lane has it); `known: O26` (three jobs read the registry); `known:
W-1` (a job cannot hand its page a picture; A151 answered it in part, ARCH-8 says what is left);
`known: RQ-L7` (the simulated machine keeps every command it ran). From the second pass:
`known: RQ-H4`, `known: RQ-H3`, `known: RQ-M1` (ARCH-17 is the one shape that closes the three,
with the numbers by question); `known: RS-06` (876 lines are over 140 characters outside tests
now, the longest 1,853 at `server/src/dropin.rs:199`); `known: RS-09` (`page` and `draw_page`:
ARCH-18 adds the ways' order and the checks' names); `known:` black-box (2) (the password hash
on every agent call: ARCH-19 gives the cost a name).

---

### ARCH-1 · Medium · The inside networks are one idea spread over ten jobs and one program file
- **Kind:** debt
- **Where:** `packages/router/src/programs/dnsmasq.rs:440-560` (`OtherNetwork`,
  `see_other_networks`, `restart_networks`, `networks_words`); `programs/nmcli.rs:30-31` and
  `:123-153` (`HOME_PROFILE`, `HOME_BRIDGE`, `network_profiles`); `programs/hostapd.rs:71`
  (`GUEST_BRIDGE`); `jobs/name_lookup/forced.rs:135` (`inside_bridges`);
  `jobs/address_sharing/wick_table.rs:128`; `jobs/address_pool/mod.rs:178-226` (`OtherPool`,
  `Seen::networks`); `jobs/home_network/mod.rs:346-360` (`NetworkSeen`);
  `jobs/gatekeeper/rules.rs:107` (`NamedZone::adopted`).
- **Seen:** `HOME_BRIDGE` or `HOME_PROFILE` is named in 10 files, 8 of them jobs (address pool,
  home network x3, IPv6, time server, tunnel, usage). `GUEST_BRIDGE` in 3. Five jobs call
  `see_other_networks` or `network_profiles` to find "the others". Four structs describe "a
  network as it runs" (`dnsmasq::OtherNetwork`, `home_network::NetworkSeen`,
  `address_pool::OtherPool`, a zone's members). Address sharing's adoption keeps only the main
  one by its spelled name: `filter(|(_, dev)| dev == "br-wick")` (`wick_table.rs:128`). The
  finding code sits in `programs/dnsmasq.rs`, which imports `ip`, `iw`, `nmcli` and `systemctl`
  to do it: that file has about 80 public items for three ideas (dnsmasq's lease and hosts
  files; the names of the files jobs share; which networks exist and what restarts with each).
- **Expected:** A33: what one job leaves for another "is named once". The home network job
  already makes any number of networks (`networks`, up to 32; A72), so every other job should
  find them the same way, the main one included.
- **To see it:**
  1. `grep -rln 'HOME_BRIDGE\|HOME_PROFILE' packages/router/src` (10 files).
  2. `grep -rn 'see_other_networks\|network_profiles(' packages/router/src` (callers in 5 jobs).
  3. Read `jobs/address_sharing/wick_table.rs:128` and `jobs/name_lookup/forced.rs:133-143`: two
     different answers to "which bridges are inside".
- **Smallest fix:** one shared module beside `address_plan.rs` that owns "the inside networks as
  read from the machine" (its looks, one struct, its words, and the list of what restarts with a
  bridge). Jobs ask it. `programs/dnsmasq.rs` keeps dnsmasq's own files.
- **Checks when fixed:** a test that reads every job's production code and fails on `"br-wick"`
  or `HOME_BRIDGE` outside that module (the shape of
  `no_job_imports_another_job_in_its_production_code`, `registry.rs:203`); one synthetic board
  with three networks on which every per-network page lists three.
- **Files:** new `packages/router/src/networks.rs`; `programs/dnsmasq.rs`, `programs/nmcli.rs`,
  `programs/hostapd.rs` (what moves out); the ways of address pool, address sharing, home
  network, IPv6, name lookup, time server, tunnel, usage, access rules, blocklist (callers).
- **Deletion test:** delete `HOME_BRIDGE`: ten callers must each learn how to find the main
  bridge, so the constant stands in for a module that is not there. Delete `OtherNetwork` from
  `dnsmasq.rs`: dnsmasq's own job (lease files, hosts files) is untouched, and the finding code
  comes back in five jobs. It earns its keep, in the wrong file.
- **Gain:** locality: "which networks are inside, how each runs, what restarts with it" is read
  in one place. Leverage: a pool row, a Wi-Fi name, a finder pair and an offer to the tailnet
  each start from one call. Tests: one three-network board serves every job, where today the
  guest network is added by a helper inside `dnsmasq.rs` (`with_guest_network`, `:691`).
- **Strength:** Strong
- **Touches decisions:** A33 (one more name "named once"; not amended), A125 (the shared
  folder's restart list moves with it). The record proposes it as P-2.

### ARCH-2 · Medium · The monitor is eight files in three crates, put in order by the server's tick
- **Kind:** debt
- **Where:** `core/src/history.rs`; `packages/router/src/jobs/health_checks/mod.rs:680-992`
  (`Monitor`, 16 public methods); `jobs/health_checks/drops.rs` (64 public items);
  `packages/router/src/monitoring.rs:41-46`; `server/src/health.rs:80-129` (`round`);
  `server/src/monitor.rs`; `server/src/pictures.rs`; `server/src/auto_check.rs`.
- **Seen:** `health::round` must call, in this order: `due`, the probe, `record`, `state`, the
  write, `sleep_for`; then `sample_due`, `look_first`, `record_numbers`, `sample_sleep`; then
  `take_news`, `auto_check_due` (`health.rs:88-128`). The `Monitor` is pure and cannot be driven
  wrongly only because it has one caller. It lives in a job's folder, so `monitoring.rs` exists
  to hand it to the server without a job id (its own header says so) and does it by importing
  two jobs (`crate::jobs::diagnostics`, `crate::jobs::health_checks`) and re-exporting nine
  names.
- **Expected:** A148 and A152 (what the monitor watches is data). A module's interface is its
  test surface: "one round at time t with these answers" should be one call.
- **To see it:**
  1. `grep -n '    pub fn' packages/router/src/jobs/health_checks/mod.rs | sed -n '/due/,/state/p'`.
  2. Read `server/src/health.rs:80-129` beside that list: the order is knowledge the server holds.
  3. `sed -n 41,46p packages/router/src/monitoring.rs`.
- **Smallest fix:** move the monitor, its drop rules and the auto check's list into one module
  outside `jobs/` whose interface is "arm it, give it a round, read it". The health checks job
  keeps its settings, form and page, and arms it.
- **Checks when fixed:** `server/src/health.rs` holds no call order; a test drives a day of
  rounds through one call with plain numbers; the server names no `jobs::` path for monitoring.
- **Files:** new `packages/router/src/monitor/` (from `health_checks/mod.rs`, `drops.rs`,
  `monitoring.rs`); `server/src/health.rs`, `monitor.rs`, `auto_check.rs`.
- **Deletion test:** delete `monitoring.rs`: only re-exports go (a pass-through). Delete the
  `Monitor`'s sixteen methods: their order comes back in every caller. Today that is one caller;
  the numbers door, the heartbeat, limits and news told (the record, area 4) would each be one
  more.
- **Gain:** locality: how a drop is noticed, kept and shown is one module, not eight files.
  Leverage: a new door reads the monitor's memory and nothing else. Tests: the rules, the
  histories and the order are tested together, with no server.
- **Strength:** Strong
- **Touches decisions:** A152 (kept), A139 (a shared module stops importing jobs). The record
  proposes it as P-15.

### ARCH-3 · Medium · A change in flight is three modules the lifecycle keeps in step by hand
- **Kind:** debt (`known: RQ-M3`; new below)
- **Where:** `core/src/keep.rs` (`Keeper`: seven events, four orders);
  `packages/router/src/applier.rs` (`apply`, `undo`, `recover`, `Pending`);
  `server/src/lifecycle.rs:912-1099` (`run`, `keep`, `finish_keep`, `keep_failed`, `undo`, `tick`,
  `undo_now`); `server/src/boot.rs:352-373`; `server/src/schedule.rs:368-383`.
- **Seen:** the keeper's state and `Lifecycle::in_flight` are two records of one fact, and
  `undo_now` has a branch for when they disagree (`lifecycle.rs:1081-1084`). New since RQ-M3:
  (1) five places run a command outside any plan, not two: `health.rs:103`, `schedule.rs:321`,
  `boot.rs:225`, `new_end.rs:148`, `listen.rs:79`; (2) "propose, apply, keep at once, say what
  happened" is written twice, for wickd at boot and for the clock (`boot.rs:352-373`,
  `schedule.rs:368-383`), each with its own sentences.
- **Expected:** architecture step 6: "the machine and the settings never disagree"; standard
  E-05. One module should make that promise, not a convention between three.
- **To see it:**
  1. Read `lifecycle.rs:983-1010` (`keep`): `in_flight.take()` happens before `finish_keep` can fail.
  2. `grep -n 'machine()\.run\|machine\.run(' server/src/*.rs` (the five places).
  3. Read `boot.rs:352-373` beside `schedule.rs:368-383`.
- **Smallest fix:** one module holds the keeper's state, the applied record and the pending file
  together, with four verbs (start, keep, undo, tick) and one "apply and keep at once" for the
  actors that are not a person. Everyone else gets a machine that can only look, plus a short
  named list of the files wickd itself keeps.
- **Checks when fixed:** the keep and undo tests (`lifecycle.rs:1489-1760`) run against the
  module with no `Lifecycle`; a test fails when `Machine::run` is called outside it and the
  named list.
- **Files:** `core/src/keep.rs`, `packages/router/src/applier.rs`, `server/src/lifecycle.rs`,
  `boot.rs`, `schedule.rs`.
- **Deletion test:** delete `Keeper`: its table of events and orders moves into `Lifecycle` and
  nothing else changes; it is a pure helper, and its bugs can only be in how it is called. Delete
  the two hundred lines of glue: three drivers (pages and MCP, the clock, boot) would each write
  them again. The glue is the module.
- **Gain:** locality: the invariant has one home. Leverage: boot and the clock stop spelling the
  protocol. Tests: crash, panic, late Keep and failed save are tested where they are decided.
- **Strength:** Strong
- **Touches decisions:** A8, A18 (kept). The record's P-17 (news told) would add a sixth place
  that runs a command by itself unless this lands first.
- **Measured since (`c16fc7f`):** six functions of the server call two or more of look,
  propose, apply, keep and undo: `schedule::run` all but undo (`schedule.rs:340`),
  `boot::put_back` three (`boot.rs:352`), `pages::act` three (`pages.rs:1047`),
  `boot::put_back_watched` (`boot.rs:331`), `mcp::propose` (`mcp.rs:536`), `mcp::keep_or_undo`
  (`mcp.rs:684`). `lifecycle.rs` has 49 public functions. The five places that run a command
  themselves are unchanged.

### ARCH-4 · Medium · The board in a test has no module: one helper copied 33 times, 46 hand-made boards, one central list
- **Kind:** debt
- **Where:** `packages/router/src/simulated.rs:37-147` (`RECORDED`: 57 recordings found by exact
  argument list), `:73` (the adapter names `crate::jobs::uplink::PROFILE_FIELDS`), `:366-381`
  (`looked_at`, for tests); every way's test module.
- **Seen:** `fn adopted()` (probe, adopt, look) is written 33 times; the first line of that
  triple appears 76 times; 46 closures in 20 files overlay answers and fall through to
  `Simulated::new().look(way, look)`. A new reader needs a line in `simulated.rs`, which is why
  that file changed in 12 of the last 300 commits (`git log -300 --format= --name-only`) and is on the "add lines only" list. The
  header says what it does not pretend: a command changes no later answer, so a plan cannot be
  applied and looked at again except for files.
- **Expected:** `writing-a-job.md` section 13 shows the helper to copy. The machine seam has two
  adapters; the second one is the whole test surface of 29 jobs and should be as easy to shape
  as a job is to write.
- **To see it:**
  1. `grep -rn 'fn adopted' packages/router/src | wc -l` (33).
  2. `grep -rln 'Simulated::new().look(way, look)' packages/router/src server/src | wc -l` (20).
  3. `sed -n 70,76p packages/router/src/simulated.rs` (an adapter importing a job).
- **Smallest fix:** a small test module, "a board": start from the recorded one, add answers and
  files by name, and get back a concept that has probed, adopted and looked. Each recording is
  declared beside its reader in `programs/`.
- **Checks when fixed:** `fn adopted` is gone from the ways; a new reader adds its recording in
  its own file; `simulated.rs` names no job.
- **Files:** `packages/router/src/simulated.rs`, `programs/*.rs` (one line each), the test
  modules of every way.
- **Deletion test:** delete one way's `adopted()`: five lines come back. They came back 33
  times.
- **Measured since (`c16fc7f`):** 501 lines of test code sit in a block of 8 lines or more that
  is written twice, in 44 runs across 33 files; the longest is 23 lines
  (`jobs/guest_network/nftables.rs:230-260`). Outside tests it is 478 lines.
- **Gain:** locality: a board for a test is said in one line. Leverage: the next areas need
  boards that do not exist (three networks, Tailscale waiting for a login, a key five days from
  its end, a second radio). Tests: no production change at all.
- **Strength:** Strong
- **Touches decisions:** A10 (two adapters; kept), A36 (how recordings are cleaned; kept).

### ARCH-5 · Medium · The tunnel job's two ways are two jobs: its `Seen` names both in comments
- **Kind:** debt
- **Where:** `packages/router/src/jobs/tunnel/mod.rs:100-135`: `kind` ("WireGuard" or
  "Tailscale"), `name` ("(Tailscale)"), `public_key` ("(WireGuard)"), `PeerNow::addresses` ("Its
  addresses (Tailscale), or the ranges it may use (WireGuard)"); `jobs/tunnel/tailscale.rs:266`
  (`stop` runs nothing).
- **Seen:** the job's facts are a union told apart by comments. After the documented handover
  to WireGuard, Tailscale keeps running and the job's way is `wireguard-nm`, so no page shows
  Tailscale's own state any more (it is only looked at beside, to plan a handover back), on a
  board whose owner comes in through it. A way has no page of its own
  (`Way` has `fields`, `take`, `check`, `plan`, `looks`, `see`), so what only Tailscale knows
  (straight or through a relay, the key's end, routes approved) has to squeeze through the
  job's strings (`carries`, `notes`).
- **Expected:** A14: "the job's types never name a way". A32: at most one way claims a job. The
  two are not alternatives: a home router commonly runs both.
- **To see it:**
  1. `sed -n 100,135p packages/router/src/jobs/tunnel/mod.rs`.
  2. Run `cargo test -p wick-router handing_the_tunnel_from_tailscale_to_wireguard`: it passes
     because Tailscale is untouched; afterwards the job's page is WireGuard's alone.
- **Smallest fix:** make the mesh VPN a job of its own with Tailscale as its first way; the
  tunnel keeps WireGuard. The record proposes it as P-8, with the rule for a kept `tunnel.json`
  that names the old way.
- **Checks when fixed:** `tunnel::Seen` has no field that is empty for one way by design; on the
  recorded board both pages show their own state.
- **Files:** `jobs/tunnel/{mod.rs,tailscale.rs,way_in_tests.rs}`, a new job folder,
  `registry.rs`, the three layouts, `jobs/backup/mod.rs` (`READS`).
- **Deletion test:** delete the Tailscale way from the tunnel job: the tunnel job gets simpler
  (no union, one handover pair less) and nothing is lost that a job of its own does not hold
  better.
- **Gain:** locality: everything about the way in on one page and in one folder. Leverage: the
  seven things users expect of Tailscale get a job's page and metrics. Tests: `way_in_tests.rs`
  guards a job, not a handover.
- **Strength:** Strong
- **Touches decisions:** A67 and A122 (amended: the tunnel's handover pair goes), A14 (restored).

### ARCH-6 · Medium · Four ways to fill another job's form, each with its own types
- **Kind:** debt
- **Where:** `core/src/action.rs:52` (`Action::Suggest`) with `server/src/pages.rs:662`
  (`suggested`); `packages/router/src/dropin/mod.rs` (`Setting`, `JobImport`, `Import`, `Fit`)
  with `server/src/dropin.rs:172`; `jobs/backup/restored.rs` (the waiting room and its
  `Difference`); `jobs/home_network/mod.rs:940-979` (`leaving_card`: three jobs' plans as a
  hand-written checklist with `Option<bool>` states).
- **Seen:** A50 (a restore is a set of proposals), A58 (suggestions), A96 (factory reset) and
  A146 (the import) are one idea: "fill other jobs' forms from outside, one plan per job,
  nothing applied unseen". It has four implementations; each decides in its own way what
  already matches and what is left.
- **Expected:** the same idea, said once, so the next guided change (add a network, share home
  with the tailnet, become an access point) is data.
- **To see it:** read the four places above; each has a "skip what already has the value".
- **Smallest fix:** name it once: settings for several jobs' forms, in an order, each with a
  done-test read from the machine. The import, the restore and the checklist become three
  makers of it. The record proposes the rule as P-7 ("a recipe is a set of proposals").
- **Checks when fixed:** "add a network" is one data value and one test that every key it names
  exists on the loaded jobs (as `layout::mistakes` checks a layout).
- **Files:** `packages/router/src/dropin/mod.rs` (the general half moves), `jobs/backup/restored.rs`,
  `jobs/home_network/mod.rs`, `server/src/dropin.rs`, `server/src/pages.rs`.
- **Deletion test:** delete `dropin::JobImport`: the same thing comes back as the restore's fill
  of a fresh job and as the checklist's rows. It earns its keep, in three spellings.
- **Gain:** locality: one place says how a job's form is filled from outside. Leverage: a
  recipe is a few lines of data. Tests: one check of keys against the loaded jobs.
- **Strength:** Worth exploring
- **Touches decisions:** A50, A58, A96, A146 (kept; generalised by P-7).

### ARCH-7 · Low · "Read, or not known and why" has four spellings
- **Kind:** debt
- **Where:** `core/src/job.rs:630-636` (`Answers::text` is `None` for not asked, no such file and
  failed alike); `jobs/home_network/mod.rs:409,413` (`Option<bool>` whose `None` means "could not
  be read", by its comment); `programs/dnsmasq.rs:475` (`Result<Vec<_>, String>`);
  `core/src/metric.rs` (`Reading::Unknown(String)`); every `Seen::notes`.
- **Seen:** in `jobs/`: `answers.text(` 133 times, `answers.get(` 96, `Some(Answer::Failed(why))`
  70, `notes.push` 115. Each `see` writes the same three-way match and its own sentence.
- **Expected:** A83 (no conclusion from an unread source) and BD-05 were found by judges, twice;
  a rule the type does not hold comes back.
- **To see it:** `grep -rn 'Some(Answer::Failed(why))' packages/router/src/jobs | wc -l`.
- **Smallest fix:** one type for a fact that may be unread, made where an answer is parsed; a
  page, a check and a metric each turn it into their own "not known".
- **Checks when fixed:** a test through `Concept` that fails each of a job's looks in turn and
  asserts that no page states the fact and every metric built on it reads `Unknown`.
- **Files:** `core/src/job.rs`; then job by job.
- **Deletion test:** delete `Answers::text`: 133 callers write the match again and must choose
  what failure means, which is the point.
- **Gain:** locality: the rule lives in a type. Tests: the check above is one loop over all jobs.
- **Strength:** Worth exploring
- **Touches decisions:** A83 (kept).

### ARCH-8 · Low · The view tree carries words where the renderer needs types
- **Kind:** debt (`known: RQ-M5`, the same family elsewhere; `known: W-1`)
- **Where:** `core/src/screen.rs:616` names a diff's columns "old value" and "new value";
  `server/src/html.rs:308-309` matches those two strings to tint them; `html.rs:345-405`
  (`column_all`, `timestamp`, `keep_together`, `numeric_column`, `numeric`) guesses from each
  cell's text whether a column is numbers or moments, though the job held a `Reading`;
  `server/src/monitor.rs:51` and `:207-255` find where a picture goes by searching the drawn
  HTML for `<span id="section-picture-`; `core/src/action.rs` `Admin { act: String }` becomes
  `/admin/<act>` (`html.rs:108`).
- **Seen:** `core/src/node.rs:1-9` says the tree "is the whole contract with renderers". These
  four are contracts kept in words on both sides.
- **Expected:** a column says what it holds; a page holds a picture by name.
- **To see it:** change "old value" at `screen.rs:616`: the plan page loses its tint and no test
  notices, because `html.rs:2075` spells the words again for its own test.
- **Smallest fix:** let a column say number, moment, before or after; let the tree name a
  picture; renderers that cannot draw one skip it, as they skip an anchor.
- **Checks when fixed:** the renderer has no string match on a column's name and no search of
  its own output; the Wi-Fi channel map (`jobs/wireless_network/channel_map.rs`, drawn and on no
  page) is on its page.
- **Files:** `core/src/node.rs`, `core/src/screen.rs`, `server/src/html.rs`, `server/src/text.rs`,
  `server/src/monitor.rs`.
- **Deletion test:** delete `numeric_column`: every table loses its alignment. It earns its
  keep, and it would be three lines if cells were typed.
- **Gain:** locality: what a cell is lives with the cell. Leverage: a job hands its page a
  picture without a new arm in `monitor::with_pictures`.
- **Strength:** Worth exploring
- **Touches decisions:** A151 (would amend it: the friction is real, a picture exists that no
  page can hold), A130 (one pen for ids; kept).

### ARCH-9 · Low · Every part of wickd with its own memory adds a lock to `Wick` and lines to `main.rs`
- **Kind:** debt
- **Where:** `server/src/main.rs:108-150` (`Wick`: 19 fields, 7 behind their own `Mutex`),
  `:630-650` (built by hand), `:664-666` (three ticks started), `:707-724` (nine `.configure`);
  `server/src/pages.rs:689-718` (`wickds_own_card`); `server/src/monitor.rs:83-96`
  (`after_waiting` puts cards at place 2 of the Status page).
- **Seen:** `main.rs` changed in 21 of the last 300 commits, more than any other file. The
  monitor, the graphs, the schedules runner and the wrong-password count each added a field, a
  line where `Wick` is built, and a route or a tick.
- **Expected:** `writing-a-job.md`: a job needs no server change. The parts of the server
  itself have no such shape.
- **To see it:** `git log -300 --format= --name-only | grep -c '^server/src/main.rs$'` (21).
- **Smallest fix:** one shape for "a part of wickd with its own memory": its state, its routes,
  its tick and its cards, listed once.
- **Checks when fixed:** a new part (the numbers door) touches its own file and one list.
- **Files:** `server/src/main.rs`, `pages.rs`, `monitor.rs`, `graphs.rs`, `health.rs`.
- **Deletion test:** delete `Wick`: every handler would take seven arguments. It earns its
  keep; what is missing is a seam inside it.
- **Gain:** locality for each part; fewer merges that meet in `main.rs`.
- **Strength:** Worth exploring
- **Touches decisions:** A39 (`WickdCard` stays as it is).
- **Measured since (`c16fc7f`):** `Wick` has 22 fields, 8 behind their own lock; 11 lines in 9
  server files name 7 jobs' own modules; the server's modules are one circle of 26 through
  `main.rs` (ARCH-13). The state view (the second record, ST-4) needs this same seam: a part of
  wickd that lists its own tables. So this ticket and ARCH-13 are one builder's work.

### ARCH-10 · Low · `html.rs` is five modules in one file, two of them deep and hidden
- **Kind:** debt
- **Where:** `server/src/html.rs` (2,085 lines): escaping and addresses (`:56-127`), the tree
  drawn as HTML (`:129-657`), the guide's Markdown (`:659-931`), the frame and the menus
  (`:933-1287`), the stylesheet built from the tokens (`:1289-1552`).
- **Seen:** three swarm lanes changed it (ui, look, ux twice) on top of the round fixes: 10 of
  the last 300 commits; the integration notes record a conflict in its header.
- **Expected:** A11: a reader who reads only the header can tell what the file does.
- **To see it:** `grep -c '^pub fn \|^fn ' server/src/html.rs` (59 top-level functions).
- **Smallest fix:** split by the five ideas. No interface changes.
- **Checks when fixed:** each file's header says one thing; the tests move with their functions.
- **Files:** `server/src/html.rs` and its callers' `use` lines.
- **Deletion test:** `markdown(text)` (270 lines behind one call) and `stylesheet()` (260 lines
  behind one call) are deep modules already; the file around them is not a module, so removing
  the file's border loses nothing.
- **Gain:** locality; fewer conflicts between the lanes that draw and the lanes that style.
- **Strength:** Worth exploring (cheap)
- **Touches decisions:** none
- **Measured since (`c16fc7f`):** 1,558 lines outside its tests, the fourth largest file;
  `field` is 128 lines (`:440`); it is in the server's circle through `look` and `steady`
  (`:53`, `:972`; ARCH-13).

### ARCH-11 · Low · A line kept as written costs three hand-written impls, 49 times
- **Kind:** debt
- **Where:** 49 `impl TryFrom<String> for`, 49 `impl From<_> for String` and 38 `Display` in
  `packages/router/src`; for one example `jobs/home_network/mod.rs:191-213` (`Network`) and
  `:279-302` (`Vlan`).
- **Seen:** A89 (lines kept as written) is right and saves binary size; each type pays about
  twenty lines for it by hand.
- **Expected:** `writing-a-job.md` section 3: no macros of your own. So one trait, not a macro.
- **To see it:** `grep -rn 'impl TryFrom<String> for' packages/router/src | wc -l`.
- **Smallest fix:** one trait for "a line" (read it, write it) and one serde helper that any
  such type names.
- **Checks when fixed:** a new line type writes its parser and its `line()` and nothing else.
- **Files:** `packages/router/src/net.rs` or a new small file; then type by type.
- **Deletion test:** delete one type's three impls: they come back unchanged, 49 times.
- **Gain:** about a thousand lines less to read; one place to move from `String` errors to typed
  ones (RS-04), which is why this fits Wave D's third group.
- **Strength:** Speculative
- **Touches decisions:** A89 (kept).

### ARCH-12 · Low · The timetable's approvals live inside the lifecycle
- **Kind:** debt
- **Where:** `server/src/lifecycle.rs:503-535` (`keep_approvals_in`, `approval`, `approvals`,
  `tell_owner`, `schedule_note`, `clear_schedule_note`), `:1036` (`store_approvals`), and
  `AfterKeep::StoreTimetableApprovals` matched at `:673`, `:919` and `:1029`; the `approvals`
  fields of `Planned` and `InFlight`.
- **Seen:** A39 made "what wickd does after Keep" a fact on the declaration, and the server
  matches no job id. The state itself (one job's approvals and its note for the owner) is still
  seven methods and two fields of the one object every request goes through.
- **Expected:** standing approvals as their own module, because two more are coming: O19 (taking
  a dead uplink out) is described as "a standing approval bound to the plan's shape", and the
  places news may be told (the record, P-17) are armed the same way.
- **To see it:** `grep -n 'approval' server/src/lifecycle.rs | wc -l`.
- **Smallest fix:** move the approvals and their note beside the schedules runner, behind what
  the lifecycle already asks through `AfterKeep`.
- **Checks when fixed:** `lifecycle.rs` does not contain the word "timetable".
- **Files:** `server/src/lifecycle.rs`, `server/src/schedule.rs`, `server/src/pages.rs`.
- **Deletion test:** delete the seven methods from `Lifecycle`: they come back once, in
  `schedule.rs`, where they belong.
- **Gain:** a smaller lifecycle; one home for the next standing approval.
- **Strength:** Speculative
- **Touches decisions:** A39, A49 (kept).

### ARCH-13 · Medium · 26 of the server's 35 modules are one circle, through `main.rs`
- **Kind:** debt
- **Where:** `server/src/main.rs:115` (`Wick`), named from 14 other modules and the root used
  by a fifteenth (`places.rs:77`); and the uses that point the wrong way: `config.rs:365`
  (names `graphs::RELOAD`), `lifecycle.rs:779` (asks `boot::guard_on_machine`), `lifecycle.rs:78`
  with `schedule.rs:49`, `html.rs:53` with `look.rs:41`, `html.rs:972` (`steady::asset_url`) with
  `steady.rs:498`, `pages.rs:77`, `:211` and `:733` (names account, monitor and backups, which
  name `pages` back at `account.rs:70`, `monitor.rs:70`, `backups.rs:156`), `pages.rs:1431` with
  `places.rs:75`.
- **Seen:** the server's `use` graph with tests left out: 35 modules, 130 uses, one group of 26
  that go round, 114 uses inside it. The root uses 22 modules and 15 use it back. With
  `main.rs` left out, two circles remain: ten modules (boot, config, graphs, guard, html,
  lifecycle, look, pictures, schedule, steady) and seven (account, backups, dropin, mcp,
  monitor, pages, places). The same measure finds 6 of 14 in core and 3 of 50 in the router
  package (ARCH-14), and none through any job.
- **Expected:** `docs/lifecycle.md` and `places.rs` give the server an order: the guard, the
  lifecycle, then the doors. A157 calls `steady.rs` "its outermost layer", yet `html.rs:972`
  calls into it. A reader should be able to read a module knowing only what is below it.
- **To see it:**
  1. `grep -lE 'crate::Wick\b|use crate::\{[^}]*\bWick\b' server/src/*.rs | grep -vc 'main.rs\|_tests.rs'` (14).
  2. `sed -n 365p server/src/config.rs`; `sed -n 779p server/src/lifecycle.rs`; `sed -n 972p server/src/html.rs`.
  3. The architect's measuring script (the second record, section 9) prints both graphs.
- **Smallest fix:** `Wick` and what is built with it move out of `main.rs` into a module of
  their own, so `main.rs` only starts things. Then about ten uses are turned round: the list
  of parameters is put together above both `config` and `graphs`; `asset_url` sits below the
  code that draws; the guard's fact is handed to the lifecycle, not fetched by it; the
  `/lifecycle` route sits beside `PLACES`. `pages.rs` is two things, the helpers every door
  uses and the job pages; apart, the second circle ends.
- **Checks when fixed:** the structure test's server row is empty (the second record, CR-1);
  `main.rs` holds no type another module names.
- **Files:** `server/src/main.rs`, a new file for `Wick`, `config.rs`, `lifecycle.rs`,
  `html.rs`, `steady.rs`, `pages.rs`, `places.rs`.
- **Deletion test:** take `main.rs` out of the graph: 26 falls to 10 and 7. So the root is the
  largest strand of the knot, not all of it; take the ten wrong-way uses out as well and
  nothing is left to go round.
- **Gain:** locality: a lane that adds a part of wickd stops meeting every other lane in
  `main.rs` (ARCH-9). Leverage: the layers can be tested for the server as A139 tests them for
  the jobs. It is also the seam the state view needs: a part that lists its own tables.
- **Strength:** Strong
- **Touches decisions:** A157, A39 (kept). The second record proposes the rule as P-29.

### ARCH-14 · Low · Two small circles: one line in the router package, and core's types
- **Kind:** debt
- **Where:** `packages/router/src/programs/ss.rs:34` (`use crate::firewall::SSH_PORT`), against
  `firewall.rs:29` and `:108` and `address_plan.rs:31`, which name `programs` the right way
  round; `core/src/parameter.rs:19` (`job::Changes`), `core/src/plan.rs:35` (`job::WayAbout`),
  `core/src/reach.rs:48` (`job::{Look, ProbeKind, WayAbout}`), against `core/src/job.rs:40-44`,
  which names all three and two more.
- **Seen:** the router package's `use` graph (50 modules, 161 uses) has one circle of three:
  `address_plan`, `firewall`, `programs`, closed by one line. core's (14 modules, 41 uses) has
  one of six: `field`, `job`, `node`, `parameter`, `plan`, `reach`, with 13 uses inside.
- **Expected:** A33: `programs/` is where names are kept that others read; a program's file
  that reads a constant from a shared module turns that round. In core, `job.rs` holds the two
  traits and is the top; the small types it shares belong below it.
- **To see it:** `sed -n 34p packages/router/src/programs/ss.rs`; `grep -n 'use crate::job' core/src/*.rs`.
- **Smallest fix:** `SSH_PORT` moves to where `ss.rs` can name it without `firewall`
  (`programs/sshd.rs` or `net.rs`). In core, `Changes`, `Look`, `ProbeKind` and the
  declaration types move out of `job.rs` into a leaf file; `job.rs` keeps the traits.
- **Checks when fixed:** the structure test's router and core rows are empty.
- **Files:** `packages/router/src/programs/ss.rs`, `firewall.rs`; `core/src/job.rs`, one new
  file in `core/src/`, `core/src/lib.rs`.
- **Deletion test:** delete the one `use` in `ss.rs`: the circle is gone and one constant
  needs a home. In core nothing is deleted; it is a move.
- **Gain:** the layers hold with no exception in two of the three crates, and the file every
  job's author reads first gets shorter.
- **Strength:** Worth exploring (cheap)
- **Touches decisions:** A33 (kept).

### ARCH-15 · Low · Eleven functions over 100 lines, four files over 1,500, nine functions nested deeper than six levels
- **Kind:** debt
- **Where:** functions: `fields` 205 (`jobs/gatekeeper/mod.rs:622`), `account_page` 159
  (`jobs/admin_access/mod.rs:591`), `fields` 136 (`jobs/wireless_network/mod.rs:557`), `field`
  128 (`server/src/html.rs:440`), `forward` 121 (`jobs/gatekeeper/nftables.rs:1172`),
  `serve_forever` 120 (`server/src/main.rs:611`), `draw_page` 112 (`jobs/hosting/mod.rs:413`),
  `see` 111 (`jobs/load_balancing/route_metric.rs:192`), `check_lists` 110
  (`jobs/gatekeeper/rules.rs:579`), `draw_page` 109 (`jobs/name_lookup/mod.rs:658`), `page` 105
  (`jobs/load_balancing/mod.rs:492`). Files, outside their tests:
  `jobs/wireless_network/mod.rs` 1,728, `jobs/gatekeeper/mod.rs` 1,717, `server/src/pages.rs`
  1,581, `server/src/html.rs` 1,558 (ARCH-10). Nesting: `with_pictures` 8
  (`server/src/monitor.rs:206`), `read_file` 8 (`jobs/tunnel/wireguard_nm.rs:460`); at 7: `gate`
  (`server/src/guard.rs:963`), `log_card` (`jobs/gatekeeper/mod.rs:1310`), `tick`
  (`server/src/schedule.rs:289`), `temperatures_card` (`jobs/board/mod.rs:450`), `kept_card`
  (`jobs/backup/mod.rs:1063`), `see` (`jobs/time_server/chrony.rs:81`), `sections`
  (`core/src/node.rs:298`).
- **Seen:** of 3,511 functions outside tests the middle one is 7 lines and 1 in 20 is over 44;
  these eleven are over 100. `account_page` is also the one function of 1,795 in the jobs that
  does two steps: it builds the form's fields and draws them. 15 files are over 1,000 lines
  outside their tests.
- **Expected:** the owner's bar ("no spaghetti code"); A11 (a reader of the header can tell
  what the file does). The limits 100, 1,500 and 6 are the second record's proposal (R8),
  chosen so that this list is short.
- **To see it:**
  1. `awk 'NR>=622{print} NR>622 && /^    }$/{exit}' packages/router/src/jobs/gatekeeper/mod.rs | wc -l` (205).
  2. `awk '/^#\[cfg\(test\)\]/{exit} {n++} END{print n}' packages/router/src/jobs/wireless_network/mod.rs`
     (1,726; the measuring script, which also leaves out single test items, says 1,728).
  3. `sed -n 206,256p server/src/monitor.rs`, and count the indents.
- **Smallest fix:** split by step first, then by section: a long `fields` becomes one function
  a section of its form, a long `page` one function a card, `account_page` one function that
  builds and one that draws. No interface changes.
- **Checks when fixed:** each fix deletes its row from the structure test's list of known
  exceptions (the second record, CR-1 and CR-6).
- **Files:** the 24 places above.
- **Deletion test:** these are not modules; there is nothing to delete. The gatekeeper's
  `fields` is the form of the largest job and reads from top to bottom: long, not tangled.
  That is why this is Low.
- **Gain:** locality: one section of a form or a page can be read, and changed by a lane, on
  its own.
- **Strength:** Worth exploring (cheap, piece by piece)
- **Touches decisions:** none. The second record proposes the limits inside P-29.

### ARCH-16 · Low · A job's parameters are drawn, taken and checked by hand in 25 jobs; a way's are done by the concept
- **Kind:** debt
- **Where:** `core/src/job.rs:164-175` (`Way::PARAMETERS`, `Way::tuning`: "The concept does the
  rest"); every job with parameters, for example `jobs/devices/mod.rs:200-202` (`check_file`
  returns `s.tuning.check(ABOUT.parameters)`), `jobs/door_forwarding/mod.rs:246` and `:273`,
  `jobs/load_balancing/mod.rs:346` and `:373`.
- **Seen:** `tuning.fields(` is written in 25 job files, `tuning.apply(` in 25, `fn check_file`
  27 times. A30 gave a way numbers of its own and made the concept draw, take and check them.
  A job's own, which were the model, are still three lines of every job.
- **Expected:** A30: "the concept draws them under 'Advanced details' after the job's, takes
  and checks them, refuses a hand-edited file with one out of range". The same for the job's.
- **To see it:** `grep -rl 'tuning\.fields(' packages/router/src/jobs | wc -l` (25);
  `grep -rn 'fn check_file' packages/router/src/jobs | wc -l` (27).
- **Smallest fix:** a job says where its settings keep the values, as `Way::tuning` does, and
  the concept draws, takes and checks them.
- **Checks when fixed:** the three lines are gone from the jobs; every job's parameter tests
  pass unchanged.
- **Files:** `core/src/job.rs`, `packages/router/src/concept.rs`, 25 jobs' `mod.rs`.
- **Deletion test:** delete one job's three lines: its numbers vanish from the form, are not
  taken, and a hand-edited file with one out of range loads. They came back 25 times.
- **Gain:** about 75 lines less; a job cannot forget to check its file; and the two memory
  scenarios (the second record, 2.2) get one place where a profile reaches a job's caps.
- **Strength:** Worth exploring
- **Touches decisions:** A15, A30 (the same for a job as for a way). The second record proposes
  it as P-30.

### ARCH-17 · Medium · What the machine said is kept once per job: the same answer is asked and kept up to twenty times
- **Kind:** debt (`known: RQ-H4`, `known: RQ-H3`, `known: RQ-M1`; new below)
- **Where:** `server/src/lifecycle.rs:220` (`Cached`), `:255` (`looked`, a map from a job's id),
  `:579` (`look`), `:598` (`order_look`), `:830` (`forget_looks`); `packages/router/src/concept.rs`
  (`look`).
- **Seen:** new since the three known findings: what is kept is keyed by the job, not by the
  question. On the recorded board one look of each of the 29 jobs asks 384 questions (174
  programs, 210 files); only 239 are different. 38 questions are asked by two or more jobs:
  `ip -j addr` by 20, `ip -j -4 route show table all` by 17, `nft -j list ruleset` by 15,
  `iw dev` by 13. Kept: 614,410 bytes, of which 133,098 are different. Two of the kept answers
  are random bytes read for a new key (`od … /dev/urandom`, the tunnel job).
- **Expected:** A20 ("looks reused"). RQ-H4's fix asks for a bound, RQ-H3's for one shared
  parsed ruleset, RQ-M1's for one parse a look. One shape gives all three.
- **To see it:**
  1. `sed -n 216,224p server/src/lifecycle.rs`; `grep -n 'looked' server/src/lifecycle.rs`.
  2. `grep -rln 'ip::addresses()' packages/router/src/jobs | wc -l` (22 way files ask for the
     addresses); the same for `nft::ruleset()` (21).
  3. The architect's look harness (the second record, section 9) prints every question with
     the jobs that ask it.
- **Smallest fix:** keep what the machine said once per question, with when it was read and
  who asks, in one module that counts its bytes under a named cap. A job's look becomes "these
  questions, as fresh as I need them". The parsed form hangs off the answer, so it is made
  once.
- **Checks when fixed:** on the recorded board, with every job looked at, under 140 KB is kept
  and a full refresh runs each different program once; a test fails when the kept bytes pass
  the cap.
- **Files:** `server/src/lifecycle.rs`, `server/src/look.rs`, `packages/router/src/concept.rs`.
- **Deletion test:** delete `looked`: every page looks afresh, which is correct and slow. So it
  is a cache and earns its keep; what is wrong is its key.
- **Gain:** leverage: the state view's machine tables, the small scenario's first cap and the
  two open Highs of code structure are one change (the second record, 1.4, 2.3, 3.6).
  Locality: "how old may an answer be" has one home.
- **Strength:** Strong
- **Touches decisions:** A20 (kept: "reused" gains a key), A150 (the glance already reads by
  question). The second record proposes it as P-24.

### ARCH-18 · Low · Small departures from the lifecycle's order and names: 11 ways, 12 pages, 9 checks, two command builders
- **Kind:** debt (`known: RS-09` for `page` and `draw_page`; the rest new)
- **Where:** `impl Way` out of core's order in `jobs/address_pool/dnsmasq.rs`,
  `address_pool/nm_shared.rs`, `address_sharing/nm_shared.rs`, `address_sharing/wick_table.rs`,
  `admin_access/wickd.rs`, `tunnel/tailscale.rs`, `uplink/cable.rs`, `uplink/pppoe.rs`,
  `uplink/wifi_client.rs`, `usage/nft_counters.rs`, `wireless_network/hostapd.rs`; a `fn check`
  that builds a command at `jobs/address_pool/dnsmasq.rs:187` and `programs/rsyslog.rs:69`;
  blocks written twice: `jobs/traffic_shaping/htb_fq_codel.rs:57-75` and `cake.rs:121-139`,
  `jobs/name_lookup/upstream.rs:73-90` and `resolved_dot.rs:115-132`,
  `jobs/home_network/routed.rs:68-82` and `nm_bridge.rs:85-99`, `jobs/uplink/mod.rs:366-385` and
  `jobs/load_balancing/mod.rs:367-386`.
- **Seen:** core's `Way` lists its functions in the lifecycle's order (`about`, `looks`, `see`,
  `tuning`, `in_use`, `runs_here`, `adopt`, `fields`, `take`, `make`, `check`, `plan`, `stop`,
  `start`); 30 of 41 ways follow it and 11 do not, mostly with `stop` and `start`. `Job::page`
  hands to `page` in 17 jobs and to `draw_page` in 12. `Job::check` is done in place in 13
  jobs and hands to `check` in 7, `check_settings` in 7, `check_ssh` in 1, `check_requests` in
  1. Every `impl Job` (29 of 29) is in the trait's order, and every job's file has its parts in
  the same order. 478 lines outside tests sit in a block of 8 lines or more that is written
  twice (0.6 %), in 69 runs; the longest is 17 lines.
- **Expected:** `docs/writing-a-job.md` (a job is written from the newest one); `places.rs`
  names each stage's function for every job and way, so the names are what a reader follows
  from the Lifecycle page into the code.
- **To see it:** `grep -rl 'fn draw_page' packages/router/src/jobs | wc -l` (12);
  `grep -rl 'fn check_settings\|fn check_ssh\|fn check_requests' packages/router/src/jobs | wc -l`
  (11 files; in 9 of them it is what `Job::check` hands to); read `impl Way` in
  `jobs/address_pool/dnsmasq.rs` beside `core/src/job.rs`.
- **Smallest fix:** move the methods; rename `draw_page` to `page` and the three check names to
  `check`; give the two command builders the command's name; move each pair of blocks to the
  layer below both.
- **Checks when fixed:** the structure test's rows for order and names are empty; no test
  changes.
- **Files:** the 11 way files, 12 `mod.rs`, `programs/rsyslog.rs`, the four pairs.
- **Deletion test:** not a module; nothing to delete. It is the cheapest ticket here, and the
  one a new reader meets first.
- **Gain:** a reader who knows one job's file knows where to look in all 29.
- **Strength:** Worth exploring (cheap)
- **Touches decisions:** none.

### ARCH-19 · Low · Eight bounds on what wickd keeps are constants, and the password check's cost has no name
- **Kind:** debt
- **Where:** `server/src/guard.rs:129` (`REMEMBERED_SOURCES` 1,024), `server/src/graphs.rs:63`
  (`READINGS_KEPT` 60) and `:72` (`MOST_GRAPHS` 8), `server/src/auto_check.rs:37` (`REPORTS_KEPT`
  5), `server/src/steady.rs:187` (`PLACES_REMEMBERED` 64), `server/src/lifecycle.rs:85`
  (`LONGEST_SETTINGS` 256 KiB), `packages/router/src/jobs/health_checks/drops.rs:226`
  (`EVENTS_KEPT` 100), `packages/router/src/programs/wickd.rs:152` (`HISTORY_MOST_LINES` 25,000);
  `server/src/secrets.rs:132` and `:140` (`Argon2::default()`: 19 MiB, two passes).
- **Seen:** 148 named parameters bound nearly everything else. These eight are constants:
  named, but not shown under "Advanced details", not changeable, and in no list a page could
  read. The password check's cost has no name at all, and one check holds 19 MiB (the space
  study: 8.3 MB to 30.7 MB after one login). `known:` black-box (2) for the same cost on every
  agent call (`guard.rs:694`).
- **Expected:** A15: "No magic numbers: every tunable is a named parameter with plain help,
  unit, default and range". The space study gives two of the eight a small and a roomy value
  (readings 60 and 600, reports 5 and 50) and the password check a small one (7 MiB), so those
  three must be parameters before a profile can set them.
- **To see it:** `grep -rn 'const REMEMBERED_SOURCES\|const READINGS_KEPT\|const MOST_GRAPHS\|const REPORTS_KEPT\|const EVENTS_KEPT\|const PLACES_REMEMBERED\|const HISTORY_MOST_LINES\|const LONGEST_SETTINGS:' core/src packages/router/src server/src`
  (8 lines); `grep -n 'Argon2::default' server/src/secrets.rs` (2).
- **Smallest fix:** the three a profile sets become parameters (the password check's as two,
  memory and passes; that one waits for the owner and the security department). The other six
  stay constants and are named as the cap of the table each bounds, so the state view shows
  them.
- **Checks when fixed:** the state view shows no table without a cap; a hash made at one cost
  checks at another.
- **Files:** `server/src/graphs.rs`, `auto_check.rs`, `config.rs`, `secrets.rs`.
- **Deletion test:** not a module. Delete `READINGS_KEPT` as a constant and it comes back as a
  parameter with help, a unit and a range: nine lines for something the owner can then see.
- **Gain:** leverage: the two memory scenarios can set every bound (the second record, 2.3),
  and the state view can show every table's cap (1.2).
- **Strength:** Worth exploring
- **Touches decisions:** A15 (extended to what is kept), A27 (kept). The second record proposes
  P-27 and P-31.

### ARCH-20 · Medium · The server knows one package, so a second has no place to plug in
- **Kind:** debt
- **Where:** `server/src/`: `registry::` is written 59 times in 14 files, tests included [m: grep]; `lifecycle.rs:407` builds its jobs from `wick_router::registry::built()`
- **Seen:** the glossary says a package is a group of jobs one server hosts and the router is the first; the server names the router's registry directly for its jobs, one job, a way, the ids, the areas, the planned list, the job commands and who shows people
- **Expected:** architecture, "Parts": later packages plug into the same server without touching core
- **To see it:** `grep -rn "registry::" server/src | wc -l`
- **Smallest fix:** one module, `server/src/packages.rs`, that joins every package's list behind the same eight names; the server names it and no package
- **Checks when fixed:** a test package with one job, built only in tests, shows on `/concepts`, in a layout and in the helper's known ways without a line of the server naming it
- **Touches decisions:** the third record's P-33 (a second package); it waits for the owner's H5.

### ARCH-21 · Medium · The helper's unit check knows one shape, and it lives far from who writes the unit
- **Kind:** debt
- **Where:** `server/src/helper_content.rs` `UNIT_KEYS`, `unit_problem`
- **Seen:** every file under `/etc/systemd/system/` is judged as a schedule's timer; the eight allowed keys are the schedules way's, typed a second time in the server
- **Expected:** A126: a file wick writes is checked line for line by the reader of the module that writes it. A room needs five more shapes (a room, its link, the slice, a mount, a one-key drop-in)
- **To see it:** read `unit_problem`: the word "schedule" is in its refusals
- **Smallest fix:** a table of unit shapes, each a path pattern and a checker owned by the module that writes it (`programs/systemd_timers`, `wick_addons::room`, `wick_addons::store`); the helper picks by path and refuses a path no shape claims
- **Checks when fixed:** the schedules' unit tests pass unchanged; a unit at a path no shape claims is refused; each shape's writer output passes its own checker for every case its job's tests make
- **Touches decisions:** A44, A94 and A126 (kept); the third record's P-35.

### ARCH-22 · Medium · A program that will not die holds one of the helper's places for ever
- **Kind:** bug
- **Where:** `packages/router/src/linux.rs` `wait_within` (the `kill` and then `wait` at its end)
- **Seen:** past its time limit a program is sent the stop signal and then waited for with no limit. A program stuck on a dead drive cannot take the signal until its read returns. The helper serves 8 requests at once by default, so eight such questions stop every look and every plan that needs root
- **Expected:** README, `command_time_limit_seconds`: "A program still running after this is stopped", and the lifecycle goes on
- **To see it:** in a test, a child that cannot be stopped for a minute: by the code the call returns only after the minute; not run
- **Smallest fix:** after the stop signal wait a short named time, then give the child to a reaper and return "ran too long"; count the children not yet gone and refuse new programs of the same way while the count is at a named limit
- **Checks when fixed:** that test returns within the limit plus two seconds; the helper answers a ninth request while eight children hang
- **Since:** mended in round 5 by the machine builder (`b749dd8`; A196): the kill signal, at most 2 s, then a reaper thread, and no new program while 8 are not gone. One part is left: the count is of all programs together, where this ticket asked for the asking way's own, so eight programs stuck on one drive would refuse every other program too. It has to be by way before any job asks a drive (the third record's SR-2).
- **Touches decisions:** A196; the third record's P-39.

### ARCH-23 · Medium · A session is not tied to the address it came from, and browsers do not keep cookies apart by door
- **Kind:** gap
- **Where:** `server/src/guard.rs` `Session.source` (kept; read only at `:961`)
- **Seen:** a session cookie is good from any address that may connect. A browser sends a cookie to every door of the same name [p: RFC 6265, section 8.5]. Today nothing else answers on the router's name, so nothing is open
- **Expected:** the brief's rule: a hosted service can never reach the admin pages. A service given a door on the router's own name would be handed the owner's cookie by the owner's own browser
- **To see it:** log in from one address; send the cookie from another address that may connect. By the code it is taken (`source` is compared nowhere); not run
- **Smallest fix:** a session is good only from the address it was made from (a login from another address is a new session); and door forwarding refuses a mesh door until this is so
- **Checks when fixed:** a cookie replayed from a second address gets the login page and one journal line; the owner's own session is unharmed
- **Since:** mended in round 5 by the door builder (`f4d7cee`; A191): a login holds only from where it was made. Door forwarding has no mesh door yet, so that half waits with it (the third record's RC-4).
- **Touches decisions:** A191; A21 (kept); the third record's P-42.

### ARCH-24 · Low · `RestrictNamespaces=yes` may do nothing on the board, by systemd's own manual
- **Kind:** gap
- **Where:** `server/systemd/wickd.service`, `server/systemd/wick-helper.service`
- **Seen:** the manual lists twelve architectures on which the setting is enforced and says it enforces nothing on others; arm and arm64 are not in the list [p: systemd.exec(5), read 2026-12-01]
- **Expected:** the units' own comments count on it
- **To see it:** on the board, a short walled service with the setting that tries to make a new network namespace
- **Smallest fix:** find out first. If it is not enforced: deny the two kernel calls by name in the filter, and say in the unit what is and is not held
- **Checks when fixed:** the board's record says which; the room's wall lines (2.3) do not count on the setting either way
- **Touches decisions:** A63 (the units' hardening, and the test that reads them); nothing changes until the board says which.

### ARCH-25 · Low · A way can say which programs it needs, not what hardware
- **Kind:** gap
- **Where:** `core/src/declare.rs` `Need`, `Thing`
- **Seen:** "needs 4 GB left" or "needs a store" has no place in a declaration, so it would be written as a check in each job, and no page could list what fits
- **Expected:** A16: a way declares, as data, what it needs
- **Smallest fix:** `Fit` on the way's declaration and one judge in the shared layer (2.6)
- **Checks when fixed:** every way of the add-on package has a `Fit`; the catalogue page, the job's check and `look` give the same answer on three recorded boards
- **Touches decisions:** A16 (extended); the third record's P-32.

### ARCH-26 · Low · wick can say how to install what a way needs, and cannot install it
- **Kind:** gap
- **Where:** `packages/router/src/jobs/software/mod.rs` `missing_card`; `server/src/helper_content.rs` `command_problem`
- **Seen:** the Software page prints the install command for the owner to type
- **Expected:** the owner's "direct integration and support": an add-on is turned on from its page
- **Smallest fix:** one request of the software job, "install what this way needs": the package is taken from a declared need, never typed; signed as upgrades are (A53); run as a background unit; the plan says it is not undone by Keep
- **Checks when fixed:** a package that no way declares is refused by the job and again by the helper; the install's words carry the three signature settings
- **Touches decisions:** A53 (kept: signed, as upgrades are); the third record's 2.6.

### ARCH-27 · Medium · An HTTPS check reads the whole page on every round, and the time it reports is the page's
- **Kind:** gap
- **Where:** `packages/router/src/jobs/health_checks/native.rs` `HTTPS_ARGS`, `HTTPS_WRITE_OUT`, `https_look`
- **Seen:** the check runs `curl ... --output /dev/null --write-out '%{http_code} %{time_total}' --max-time <s>`: nothing bounds the bytes it takes, and the time is to the end of the page. The plain web check (`probe.rs`) reads the status line only. A check pointed at a large page, or at a server that sends without end, moves bytes for the whole of "Wait for an answer" on every round, as root's curl. And a page that grew, or a slower line, reads as a slower server, which the monitor then tells as a slowdown
- **Expected:** A20 and A52: a test costs little and has one deadline. A166 judges a status, which is known when the head has come. docs/standard.md, section L (bounded inputs, resource limits)
- **To see it:** the test `a_web_check_over_https_asks_curl_at_the_named_address_and_reads_status_and_time` holds the command: no word in it bounds the size
- **Smallest fix:** `--max-filesize <bytes>` from a named parameter, and the time read as `%{time_starttransfer}` (the first byte of the answer). curl does not start a page that says it is larger (exit 63), and from curl 8.4.0 it stops one that grows past the cap; before 8.4.0 a page of no stated length is not stopped, so the base's curl decides how much the cap holds. Its write-out is printed whether or not the transfer succeeded, and `%{exitcode}` (7.75.0 on) says which [p: curl.se/docs/manpage.html, read 2026-12-01]. A page over the cap is judged by its status, not told as a failed check; how the status reaches the way when curl ends with 63 is the builder's to find, because a failed program's answer is its error line today
- **Checks when fixed:** the command carries the cap; a recorded answer of status 200 with exit 63 passes; on the lab's stand-in a large page and a small one from the same server report the same time; the test of switches the check must never carry still passes
- **Lane:** health (its file). The rule is A166's, as amended in round 5: "not built: a bound on how much of the page it takes"
- **Touches decisions:** A166 (the amendment's last sentence goes when this is built); A20, A52 (kept).

### ARCH-28 · Medium · An import that moves the home network to other addresses cannot be finished while the pool holds a fixed address
- **Kind:** gap
- **Where:** `packages/router/src/jobs/home_network/mod.rs` (a fixed address the pool gives must stay inside a home network), `packages/router/src/jobs/address_pool/mod.rs` `check_fixed` (a fixed address must be inside a home network), `packages/router/src/dropin/mod.rs` `After`
- **Seen:** the flow builder's record (`docs/judging/b5-flow.md`, "Seen"). On the simulated board, which holds one fixed address (10.77.0.150), an import whose home network is 192.168.50.1/24 stops: the Home network plan is refused ("The address pool gives fixed addresses outside ...: change or remove them on the address pool page first"); the pool's part waits for the Home network plan (A198); and the pool refuses a fixed address outside today's network, so the new ones cannot go in first. Each check is right by itself. Nothing hangs and nothing is lost: both are refusals with a sentence. The person has to remove today's fixed addresses by hand, keep the Home network plan and bring the file again, and the import does not say so
- **Expected:** A146: a router's settings come across as plans the owner reviews. A router fresh from install holds no fixed address, so there the import goes through. The laptop's showcase, where the drop-in is tried first, always stops; so does any router that has been in use
- **To see it:** `--machine simulated`, Settings from DD-WRT, a file whose home network is not this router's
- **Smallest fix:** the import's order learns "before" as well as "after". The pool's part becomes two steps around the Home network plan: first a plan that removes the fixed addresses the new network would strand, saying that they come back in the last step; then the Home network plan; then the pool's range and the file's fixed addresses. No check changes. It is the first recipe of three steps over two jobs (the first record's P-7, ARCH-6): the answers are kept, and each step is proposed when its turn comes
- **Checks when fixed:** on the simulated board the three plans can each be kept in turn and the pool ends with the file's fixed addresses; with no fixed address the first step is not offered
- **Lane:** flow (the importers), on ARCH-6's shape
- **Touches decisions:** A198 (its last sentence goes when this is built); A23 and A146 (kept).

---

## Could not test

- ARCH-7's check (fail each look in turn, through `Concept`) is described, not run. It could be
  written today and may find pages that still state a fact from an unread source.
- ARCH-9 and ARCH-10 name conflicts from the integration notes; how many merges met in those
  files was not counted.
- Nothing was built or run for the first twelve tickets. Every count in them is a `grep` or
  `git log` on `2ee50c7`, repeatable from the steps in each ticket.
- Second pass: the limits of ARCH-15 (100 lines, 1,500 lines, 6 levels) were not run as a
  test; a script found today's numbers. The script matches braces and words and is not a
  parser: a macro's body or a re-export through `pub use` can hide a use, so ARCH-13's and
  ARCH-14's circles could be larger than counted, not smaller.
- ARCH-17's numbers are from the simulated machine's recorded board. The real board's
  answers differ in size (RQ-H3 measured a 415 KB ruleset), not in who asks what.
- ARCH-16: no test was found that says a job with parameters must check its file; only
  `registry.rs` and `concept.rs` were searched for one.
- ARCH-18's "11 ways out of order" compares method order with core's trait; whether each
  move is free of a borrow or a doc-comment reason was not tried.

## The standards pass (Wave D): is its order right?

Mostly: tests and lints first and readability last are right, and ARCH-4 belongs with the first
group and ARCH-11 with the third, since each rewrites the same code. Move "memory and speed" up
to second, because the ruleset copies and unbounded answers (RQ-H3, RQ-H4, RQ-M1) are settled
by where shared facts live (ARCH-1, ARCH-7), and they stand between today and the flash-ready
checklist's 20 MB line. Split the documentation gate: `cargo doc` with broken links as errors
early, `missing_docs` after the architecture lane, or the pass documents about 80 public items
of `programs/dnsmasq.rs` and the monitor's sixteen calls just before they go.
