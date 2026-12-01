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

## Tickets

| id | severity | kind | title |
|---|---|---|---|
| ARCH-1 | Medium | debt | The inside networks are one idea spread over ten jobs and one program file |
| ARCH-2 | Medium | debt | The monitor is eight files in three crates, put in order by the server's tick |
| ARCH-3 | Medium | debt | A change in flight is three modules the lifecycle keeps in step by hand |
| ARCH-4 | Medium | debt | The board in a test has no module: one helper copied 33 times, 46 hand-made boards, one central list |
| ARCH-5 | Medium | debt | The tunnel job's two ways are two jobs: its `Seen` names both in comments |
| ARCH-6 | Medium | debt | Four ways to fill another job's form, each with its own types |
| ARCH-7 | Low | debt | "Read, or not known and why" has four spellings |
| ARCH-8 | Low | debt | The view tree carries words where the renderer needs types |
| ARCH-9 | Low | debt | Every part of wickd with its own memory adds a lock to `Wick` and lines to `main.rs` |
| ARCH-10 | Low | debt | `html.rs` is five modules in one file, two of them deep and hidden |
| ARCH-11 | Low | debt | A line kept as written costs three hand-written impls, 49 times |
| ARCH-12 | Low | debt | The timetable's approvals live inside the lifecycle |

**First: ARCH-1.** It is the smallest change to production code with the most callers (ten
files name the main bridge), it only moves readers that already have tests, and the owner's
first-named feature ("a sub network") cannot start cleanly without it. ARCH-4 belongs in the
same quiet window, because both sweep the job files and every later ticket is checked through
the board in a test. ARCH-2 goes before the observability lane and ARCH-3 before anything new
runs a command by itself.

Known before, not filed again: `known: RQ-M3` (the keeper and `in_flight` can disagree; ARCH-3
is the deepening that closes it, with three more places found); `known: RQ-M5` (control flow by
matching English; ARCH-8 is the same family in other places); `known: RQ-H2` (callers must look
before they lock; the web lane has it); `known: O26` (three jobs read the registry); `known:
W-1` (a job cannot hand its page a picture; A151 answered it in part, ARCH-8 says what is left);
`known: RQ-L7` (the simulated machine keeps every command it ran).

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
  the numbers door, the heartbeat, limits and news out (the record, area 4) would each be one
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
- **Touches decisions:** A8, A18 (kept). The record's P-17 (news out) would add a sixth place
  that runs a command by itself unless this lands first.

### ARCH-4 · Medium · The board in a test has no module: one helper copied 33 times, 46 hand-made boards, one central list
- **Kind:** debt
- **Where:** `packages/router/src/simulated.rs:37-147` (`RECORDED`: 57 recordings found by exact
  argument list), `:73` (the adapter names `crate::jobs::uplink::PROFILE_FIELDS`), `:366-381`
  (`looked_at`, for tests); every way's test module.
- **Seen:** `fn adopted()` (probe, adopt, look) is written 33 times; the three-line triple
  appears 76 times; 46 closures in 20 files overlay answers and fall through to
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
  to WireGuard, Tailscale keeps running and the job's way is `wireguard-nm`, so no page reads
  Tailscale any more, on a board whose owner comes in through it. A way has no page of its own
  (`Way` has `fields`, `take`, `check`, `plan`, `looks`, `see`), so what only Tailscale knows
  (straight or through a relay, the key's end, routes approved) has to squeeze through the
  job's strings (`carries`, `notes`).
- **Expected:** A14: "the job's types never name a way". A32: at most one way claims a job. The
  two are not alternatives: a home router commonly runs both.
- **To see it:**
  1. `sed -n 100,135p packages/router/src/jobs/tunnel/mod.rs`.
  2. Run `cargo test -p wick-router handing_the_tunnel_from_tailscale_to_wireguard`: it passes
     because Tailscale is untouched; afterwards nothing in wick looks at it.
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

---

## Could not test

- ARCH-7's check (fail each look in turn, through `Concept`) is described, not run. It could be
  written today and may find pages that still state a fact from an unread source.
- ARCH-9 and ARCH-10 name conflicts from the integration notes; how many merges met in those
  files was not counted.
- Nothing was built or run for this file. Every count is a `grep` or `git log` on `2ee50c7`,
  repeatable from the steps in each ticket.

## The standards pass (Wave D): is its order right?

Mostly. Tests and lints first is right, and ARCH-4 belongs with it, since both rewrite the same
test code. Two changes: bring "memory and speed" (group 4) forward to second, because the
ruleset copies and unbounded answers (RQ-H3, RQ-H4, RQ-M1) are settled by where shared facts
live (ARCH-1, ARCH-7) and they are what stands between today and the flash-ready checklist's
20 MB line; and split the documentation gate, with `cargo doc`'s broken links as errors early
and `missing_docs` after the architecture lane, or the pass will document about 80 public items
of `programs/dnsmasq.rs` and the monitor's sixteen calls just before they go. Readability last
stays right, and group 3's error types should be done together with ARCH-11, which touches the
same 49 types.
