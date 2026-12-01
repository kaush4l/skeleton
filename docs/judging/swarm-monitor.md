# Swarm: monitor (history, p99, drops, auto check; A148)

Member: monitor. Worktree `wick-router-s9`, branch `dev/swarm-monitor`, from `640be66`, moved forward
(fast-forward, nothing rewritten) to `dev/firmware` `485d5d6` when the coordinator asked the sampler
to read `Concept` metrics, which arrived there with the ui member's merge; `dev/firmware` `f2b7c4f`
merged in before the last gate (`fa90835`: GLOSSARY both sections, MCP seven tools, the ux member's
stylesheets taken whole and the monitor's classes added to `style.css` and `base.css`).

The owner: "Include auto check script which can get triggered by the inbuild monitor. The p99, or the
drop in speed or service should be visible in the UI as well." (A148; O19 stays open: nothing acts.)

## What was built

| Part | Where | What |
|---|---|---|
| Percentiles and histories | `packages/router/src/jobs/health_checks/mod.rs` (`Monitor`, `Times`, `Number`) | Per check with answer times: every answer for the last hour ("Full detail kept for", 60 min) and one p99 a step for the last day ("Day history covers" 24 h, "Day history step" 60 s), each a `core::history::History` made at its size. `Summary::of` / `History::summary` / `percentile` only. The state file carries `hour`, `day` (`Summary`) and `slow`; old files read with defaults. |
| Drop rules | `packages/router/src/jobs/health_checks/drops.rs` | Pure rules with plain-value tests. Outage: from the first failed test of the run to the first passed one. Slowdown: most of the last "A drop lasts at least" (5 min) per-step p99s are "Slow when answers take" (300 %) of the usual and longer by "Slow only if longer by" (50 ms). Speed drop: a watched number below usual by "Signal drop" (10 dB) or to "Link rate drop" (50 %). Usual = p50 before the window; nothing judged before "Learn what is usual for" (30 min). Bounded drops list (100). 14 Parameters, all in the armed list (`Armed.monitor`, a `Tuning`), each with a guide heading. |
| Watched numbers (sampler) | `drops::WATCHED`, `Monitor::record_numbers`, `server/src/health.rs` `sample` | Built on `Concept::metrics` as the coordinator asked: every "Read the watched numbers every" (60 s), even with nothing armed, `Wick::look_first(job)` then the concept's metrics (lifecycle not held while the machine answers). Watching another number is one row. Today: uplink `uplink_signal`, `uplink_rate`. |
| Link rate number | `programs/iw.rs` `parse_link_rates`; `jobs/uplink/mod.rs` | `uplink_rate` (BitsPerSecond) from the `iw dev <if> link` the uplink already reads: the radios' agreed rate, never traffic. |
| Auto check list | `packages/router/src/monitoring.rs` (shared module) | Fixed, read-only: road out + another router in front (the diagnostics doctor's `road`), the uplink's router (one ping, diagnostics' declaration), names, the internet (doctor), uplink signal and rate (uplink metrics vs "Weak signal below" and the usual), addresses handed out (address-pool metrics; a full pool is a problem), the Wi-Fi (doctor), wickd itself (RSS vs "wickd's memory is high above", run time, results freshness; from outside, `wickd.service`). `Report`: lines, journal line, JSON, exit code. Also the server's one interface to the monitor (CD3-11: no new server→job reach, no job id in the server). |
| Auto check in wickd | `server/src/auto_check.rs` | One run at a time; newest 5 kept; one journal line through `Wick::note`. Started by the monitor when a drop starts (at most once per "Auto check at most once per", 15 min), the owner's button (`POST /admin/auto-check`, owner + CSRF, 303 to the card), the MCP tool `check` (read scope; `readOnlyHint`, `openWorldHint`), and `wickd check`. |
| `wickd check` | `server/src/main.rs` `check_once`, `server/src/cli.rs` | `wickd check [--settings] [--machine] [--helper]`, always observe; no lifecycle starts (nothing undone or adopted); jobs read with `monitoring::numbers_now`. Prints one line per check; exit 0 fine, 1 a problem, 2 could not run (usage mistakes too). Writes no journal line (wickd stays its one writer). |
| Pictures | `server/src/pictures.rs` | **`history_svg(history: &History, from: u64, until: u64, title: &str, show: &dyn Fn(u64) -> Reading) -> String`**: any History as a small SVG (reading line, dashed p50, dotted p99, misses on the floor) in a `<figure>` with p50/p95/p99/max/missed written beside it, plain words first. `timeline_svg`: one lane per kind, a bar per drop with a `<title>`; lane names and time marks in HTML beside it; `aria-hidden`, the list beside it is what screen readers read. Theme classes only, no script, no inline style. |
| Pages | `server/src/monitor.rs`; additive lines in `pages.rs`, `style.css`, `base.css` | Status page, under "Waiting for you": "How the network has been" (timeline, the drops in words, each check's hour in words, the watched numbers now and usual, bytes at fullest) and "The auto check" (newest report as a table, older summaries, the button). Health checks page: "How it has been" (p50, p95, p99, slowest, missed; last day per step) and each check's two pictures plus the watched numbers'. Pictures go after their anchors (`picture-*`) once `draw` has let go of the lifecycle (`with_pictures` in `render`); cards are made from the monitor's own lock before the lifecycle's (RQ-H2). |
| `--dev` bad stretch | `server/src/health.rs` `pretend_bad_stretch` | `#[cfg(any(feature = "simulated", not(target_env = "musl")))]`, `--dev` only: two hours through the real rules (outage 40 min ago, slowdown 25, signal and rate drop 15), every name saying "simulated". The board binary holds none of it (`strings` finds no `simulated-router`). |
| Docs | `docs/manual/health-checks.md`, `GLOSSARY.md`, `docs/parity.md`, `README.md` | Guide: the monitor, drops, the auto check, memory sums, 14 parameter sections. Glossary: 9 rows (a section at the end). Parity: one line under health-checks. README: read scope names `check`. |

## Memory and cost (measured)

- A reading is 24 bytes. At the defaults, one check at its fullest: (361 + 1440) × 24 + 7 × 8 = **43,280 B**;
  the two watched numbers 2 × 1440 × 24 = **69,120 B**; the drops list 100 × 272 = **27,200 B**.
  16 checks: **788,800 B**. Shown live on the Status page (139.6 kB with one check). Settings whose
  fullest size passes "History memory at most" (2048 KiB: 46 checks at defaults) are refused (test).
- The sampler's cost: one look of the uplink job a minute, the same look its page makes: on the
  board's Wi-Fi uplink 12 programs (ip ×3, iw ×2, nmcli ×7) and one file; on the simulated machine
  the whole uplink page draws in 30 ms. Not measured on the board. A dedicated 2-program reader
  (`ip route`, `iw link`) was my first version; replaced as asked, so new jobs' numbers come free.
- Idle RSS (macOS release, simulated, `--dev`, fresh settings, 90 pages): **640be66** 12.5 → 17.1 MB;
  **dev/firmware 485d5d6** 12.6 → 16.9 MB; this branch on it 13.0 → 17.1 MB (walk 29 s both); after
  merging **f2b7c4f** (ux, look, shield, dropin) 13.6 → 17.7 MB. Budget 20 MB. Not measured on the board.
- Board binary (aarch64 musl, release): 640be66 **6,949,504**; 485d5d6 **7,059,864**; this branch on it
  **7,176,536** (+116,672); after merging f2b7c4f **7,631,184**, **+121,920** over the lead's 7,509,264
  for f2b7c4f. Budget 8,000,000. What costs what (not measured part by part): the drop rules and the
  monitor (job), the auto check list (`monitoring.rs`), the two pictures, the two Status cards, `wickd
  check`, the MCP tool, and about 12 KB of guide text compiled into the job (`ABOUT.guide`). What could
  be cut first: the guide's monitor sections (they are also in `docs/manual`), the day pictures on the
  Health checks page (the numbers stay), the older-reports lines. The `--dev` stretch is not in it.

## Tests (added or changed; all pass)

router: `slow_needs_both_the_share_and_the_margin`, `a_signal_drop_is_counted_in_decibels_and_a_rate_drop_in_a_share`,
`most_of_the_last_minutes_ignores_one_odd_reading_but_needs_half_of_them`, `nothing_is_unusual_before_the_monitor_has_learnt`,
`a_step_is_its_p99_or_a_miss`, `a_drop_starts_once_ends_once_and_says_so`, `the_drops_list_is_bounded_and_forgets_ended_drops_first`,
`a_drops_words_cannot_forge_a_journal_line`, `readings_read_in_plain_words_first`, `the_default_histories_cost_well_under_the_budget`,
`a_numbers_unit_comes_back_the_way_it_was_read`, `the_rules_keep_only_the_monitors_own_values`,
`an_outage_runs_from_the_first_failed_test_to_the_first_passed_one`, `a_slowdown_is_a_p99_well_above_its_usual_value_for_most_of_the_window`,
`one_slow_answer_or_a_fast_home_network_is_no_slowdown`, `a_service_check_keeps_no_answer_times`,
`a_speed_drop_is_the_signal_or_link_rate_well_below_usual_never_traffic`, `a_cable_uplink_has_no_signal_to_keep_and_ends_a_drop`,
`the_auto_check_starts_at_most_once_per_gap`, `the_monitors_numbers_travel_in_the_armed_list_and_a_bad_one_is_refused`,
`settings_whose_histories_would_outgrow_their_budget_are_refused`, monitoring's `the_list_is_fixed_and_runs_on_the_recorded_board`,
`the_auto_check_changes_nothing` (the simulated board ran nothing), `a_weak_or_dropped_signal_is_something_to_look_at`,
`a_full_pool_is_a_problem_and_an_unknown_one_says_why`, `wickds_memory_above_its_line_is_something_to_look_at`,
`a_report_reads_as_lines_a_journal_line_and_an_exit_code`; iw link rates (in the existing link test); uplink `uplink_rate` on the board.
server: `one_run_at_a_time_and_only_the_newest_reports_are_kept`, `a_history_is_drawn_with_its_p50_p95_and_p99_written_beside_it`,
`a_miss_in_the_middle_breaks_the_line_and_names_are_escaped`, `a_timeline_has_a_named_lane_per_kind_and_a_bar_per_drop`,
`the_cards_go_under_waiting_for_you`, `check_takes_the_settings_machine_and_helper_and_only_looks`; changed: six MCP tools,
a read token sees `look` and `check`, `/admin/auto-check` refused without its CSRF token and nothing ran.

By hand (simulated, `--dev --mode apply`, port 8321, settings in the scratchpad): three checks armed through a
plan; both pages drawn (screenshots desktop and 390 px in `scratchpad/swarm-monitor/`); journal lines for every
drop start and end and every auto check; the button (303), a wrong CSRF (403); MCP `check` (dev); `wickd check`
exit 0 on the simulated machine and 2 on a usage mistake. Servers stopped by PID; none left running.

## Decisions to propose

1. **A20 amended**: "with nothing armed it reads one small file every 10 s, and once a minute the
   watched numbers (one look of the uplink job)". Always-on by the brief.
2. **A148's code**: `packages/router/src/jobs/health_checks/drops.rs`, `packages/router/src/monitoring.rs`,
   `server/src/{health,auto_check,monitor,pictures}.rs`.
3. **Pictures after anchors**: a view tree has no picture node; a page leaves `Node::anchor("picture-…")`
   and the server draws its own SVG there after the page (outside the lifecycle). Only server code makes
   that SVG, from numbers and escaped words. Any member may add a picture name in `monitor::with_pictures`.
4. **Watched numbers are data** (`drops::WATCHED`): drop rules read jobs' metrics by key, one per kind per job.
5. **`wickd check` never writes the journal**: the running wickd is its one writer.
6. **The day history keeps each step's p99** (with 6 tests a minute, the slowest); a step with a miss is a miss.

## Needs from others

- **web (s10)**: draw wickd's own answer times with `crate::pictures::history_svg(&history, from, until,
  "wickd's answer times", &wick_core::metric::Reading::Milliseconds)` (`from`/`until` in seconds since 1970).
  To put it on a page drawn from a view tree, leave `Node::anchor("picture-<name>")` and add `<name>` to
  `monitor::with_pictures`.
- **UX builder (s6)**: restyle freely the monitor's block in `style.css` (and its one line in
  `base.css`): `figure.history`, `svg.history .frame-line/.reading/.p50/.p99/.missed`, `div.timeline`,
  `ul.lanes`, `p.axis`, `svg.timeline .lane/.outage/.slowdown/.signal-drop/.rate-drop`. The pictures do
  not use `svg.graph` (its `main:has(...)` rule lays the live graphs' cards in columns). A drop row
  (badge + long sentence) wraps the sentence under its badge. Found before the merge, not mine: at
  375–390 px the Status page was 554–565 px wide at `640be66` too, with the monitor's cards hidden.
- **lead**: A20 and A148 rows above; `boot.rs`'s pinned reach list is unchanged (the server reaches the
  monitor through `wick_router::monitoring`).
- **wifi (s4)**: I added `parse_link_rates` after `parse_link` in `programs/iw.rs` (no overlap with your
  hunks at 51, 521, 551, 682).

## Gates

`scripts/check.sh` on `fa90835` (dev/firmware f2b7c4f merged in): **exit 0**. fmt and clippy `-D warnings`
clean; tests core 115, router 1313 (1 ignored) + 5, wickd 279, all passed; board binary 7,631,184 bytes
(budget 8,000,000), no fixture strings, no `simulated-router`. Supply chain not checked (cargo-deny and
cargo-audit are not installed; the script says so).

## Follow-up (2026-12-01, after the merge a180e92)

The lead saw on the Health checks page that the uplink's signal and link rate read their good end
("1 in 100 is -63 dBm or more · highest"). For a number where higher is better, the bad moments are
the low readings. Fixed in `0e769cd`, on `dev/swarm-monitor` after `dev/firmware` `ec0a52b` (fast-forward):

- `core::history`: `Better { Lower, Higher }`; `Summary` gains `p5`, `p1` and `lowest` (serde default,
  so results files written before still read); `Summary::tail(better)` gives the bad end (p95, p99,
  highest, or p5, p1, lowest). Core test `the_low_tail_is_where_a_higher_is_better_number_goes_wrong`.
- `drops::WATCHED` rows carry `better` (signal and rate: `Higher`); each kept `Number` takes it.
- `pictures::history_svg(history, from, until, title, better, show)` (one argument added) draws p50 and the
  bad-tail line (class `tail`, was `p99`; `style.css` and `base.css` follow) and writes "1 in 20 is X or
  less · 1 in 100 is Y or less · lowest Z (p50, p5, p1, min)" for `Higher`. Answer times pass `Lower`
  and read as before. Test `a_higher_is_better_history_shows_its_low_tail` (words and the line's place).
- The drop rules read only medians (`most_of`, `recent_and_usual`), so they are unchanged.
- Seen live (simulated, `--dev`, headless shell): "Signal from the network (simulated), the last day:
  usually -63 dBm · 1 in 20 is -80 dBm or less · 1 in 100 is -80 dBm or less · lowest -80 dBm · 0
  missed of 120 (p50, p5, p1, min)"; the dotted line sits at the dip.
- Gate: `scripts/check.sh` exit 0 on `0e769cd` (core 116, router 1314 + 5, wickd 280). Board binary
  **7,633,456** bytes against **7,631,184** at `ec0a52b`: **+2,272**.
