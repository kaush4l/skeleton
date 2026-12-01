# Round 5: wifi builder, second round

Lane: the wireless network job (`jobs/wireless_network/`). Branch `dev/b5-wifi`, cut from
`dev/firmware` `9bf85c2`, with `dev/firmware` `3270f8a` merged. Nothing ran on the board: every
test uses the board's recordings or text in the programs' own shape.

| id | state | the test's name | commit | what changed |
|---|---|---|---|---|
| NET-29 | fixed | `only_a_wpa3_only_join_code_says_transition_disable` | `99eac69` | A WPA3-only join code says `R:1` (the WPA3 specification's Wi-Fi URI: `R:` is the transition disable bitmap in hex, 1 WPA3-Personal, 2 SAE-PK, 4 WPA3-Enterprise, 8 Enhanced Open). That is the bit hostapd is already told (`transition_disable=0x01`). WPA2 + WPA3, WPA2 and open say nothing: `R:1` on a transition network would make a phone refuse its WPA2, and open is not Enhanced Open, so there is no `R:8`. The test checks each security's code text, the guest network's included |
| K-55 | fixed | `the_pictures_come_from_the_settings_and_the_answers_they_are_handed` (job), `a_pictures_questions_are_answered_from_what_the_pages_look_just_read` (server) | `7324e87` | `pictures::draw` takes the settings text, the active way and an asker; it reads no file and names no machine. `lifecycle::draw_picture` (in `said.rs`) takes the job's settings and way under the lock, lets the lock go, then answers from `Said` on a page's terms. After the page's look the machine is asked 0 more times for the map (it was 5 before; seen failing). Both `KNOWN` rows for `pictures.rs` are deleted |
| RUN-14 | fixed | `one_page_ranks_the_channels_once` | `c768a11` | Four parts of the page each ranked the channels again: the Settings card, the map's table, Best channel and the numbers. The ranking now lives in `Seen` (`RankedOnce`), made once a look and kept with the settings it was made for. **Rankings for one page: 4 before, 1 after**; with the map picture, 5 a view before and 2 after. (A release timing outside the gate, not committed: about 0.9 ms a ranking; the page part went from 3.9 ms to 0.96 ms) |
| NET-15 + F-14 | fixed (choice at start) | `a_channel_chosen_at_start_is_hostapds_survey_without_radar_channels`, `a_channel_chosen_at_start_needs_the_radios_survey_and_its_rules`, `a_file_with_acs_is_read_as_chosen_at_start_and_the_page_shows_the_radios_choice`, `a_channel_chosen_at_start_is_refused_with_the_way_that_can` | `c82743b` | Channel "Chosen at start" (`auto`) writes `channel=acs_survey` and `acs_exclude_dfs=1`. hostapd works out the block itself (`[HT40+]`, no seg0 centre lines). The plan is refused without `iw phy`, with a survey that counts no busy time, and on NetworkManager's hotspot. The page shows the radio's choice, and the planner, map, numbers and schedule check compare that channel. A file with `acs_survey` or `0` is adopted as auto. A move by itself on a timetable still waits for O19 |
| K-54 | fixed | `no_two_names_on_the_map_are_drawn_on_top_of_each_other` | `c2f4179` | Names are placed loudest first, kept inside the chart, and moved down a line while they meet a louder name. Hotel-Guest and Hotel-Staff were 3 px apart; "(hidden)" spilled into the dBm labels |
| W-4 (lifecycle's need 1) | fixed | `a_schedules_check_reads_…` (two new asserts) | `7af85fb` | The better channel is `Problem::news`. A radio that cannot be read stays a failure |
| b5-docs need 1 | fixed | (wording) | `7af85fb` | "no survey in the last 30 s" now says "no survey the router still knows of" in three places (the map's summary too) |
| W-3's rest | not done (wording only, `c82bd6c`) | none | `c82bd6c` | The card no longer says a survey is gone after 30 s. The survey's age cannot reach the job with one field (see Needs) |
| F-15, F-16 | not done | | | Left for the next round: the brief puts them last, after a green gate |

## NET-15: what the plan says, and what only the board can show

- **What happens.** At each start hostapd surveys every channel of the band that the country
  allows and that has no radar, `acs_num_scans` times (5 unless set), and starts on the one with
  the least interference. Until then the Wi-Fi is off: some seconds, not yet measured. "On the air
  now" says "no access point is running", with a line saying the radio is choosing.
- **The DFS wait.** Auto leaves radar channels out on purpose, so no start waits on a radar
  check: 60 s, or 600 s on ETSI's 120 to 128. No radar heard later moves the network either. A
  radar channel is still picked by number. The plan then says the wait, and the Wi-Fi stays off
  for that long.
- **Only the board can show** (steps for the owner, never run by a builder):
  1. Check that the board's hostapd has ACS: `strings $(command -v hostapd) | grep -i acs_survey`.
  2. On the Wireless network page, choose Channel "Chosen at start", then Apply.
  3. Time how long the Wi-Fi is gone before it is back.
  4. Check that "On the air now" says "chosen by the radio at start" with a channel outside 52
     to 144, and that `iw dev wlan0 info` agrees.
  5. Press Keep or Undo.
  6. If hostapd does not start, read `journalctl -u hostapd` for "ACS".

## Decisions to propose

- **P-1.** The channel chosen at start never includes radar channels (`acs_exclude_dfs=1`). A
  start must not keep the Wi-Fi off for a radar check the owner did not choose.
- **P-2.** A job's picture asks through `Said` on a page's terms (`lifecycle::draw_picture`).
  No job reads its own settings file to draw.

## Glossary rows added

**chosen at start** (the channel); **transition disable** (join code).

## Lines changed in others' files (rule 3, a changed signature)

- `server/src/pictures.rs`, in `monitors_and_jobs`: the call becomes
  `crate::lifecycle::draw_picture(&wick.life, &job, wick.now(), wick.machine.as_ref())`.
- `server/src/lifecycle.rs`: `draw_picture` is added to the `pub use said::{…}` line.
- `packages/router/src/registry.rs`: `picture`'s signature changes (the wifi lane's own
  function), and `picture_job` is added.
- `server/src/structure.rs`: the two `KNOWN` rows for `pictures.rs` are deleted.

## Needs from others

1. **W-3, the survey's age (core and lifecycle).** It needs more than one field.
   - The problem: `Said::ask` knows when a stand-in survey was read, but `concept::Ask` returns
     only `Arc<Answer>`, so the age never reaches the job.
   - The design: `Ask` returns `(Arc<Answer>, Duration)` (when it was read). `Answers` in
     `core/src/job.rs` keeps an age map beside its answers, with `age(&Look)`. Every way's look
     helper passes the age through. The Wi-Fi job then adds one row: "Heard N min ago (the kernel
     forgot it; wickd keeps the last survey survey_kept_minutes)" when the age is over 30 s.
   - A smaller alternative: the lifecycle already keeps `Looked.when`, the oldest answer, so the
     server could say "read N min ago" under any job's facts.
2. **flow lane, `packages/router/src/dropin/`.** DD-WRT's `wlX_channel=0` now maps to
   `channel=auto` (NET-15) instead of "wick has no automatic channel".
3. **steady lane.** With the job's news (W-4), the banner change in b4-lifecycle's need 2
   (`pages.rs`, "news from a schedule") now has a sender.

## What networking and stability should check again

- **Networking:** NET-29's code text against a phone, NET-15's hostapd lines (`acs_survey`,
  `acs_exclude_dfs`, `[HT40+]`, no seg0), and K-54's map.
- **Stability:** the Wi-Fi page's p50 against round 4 (RUN-14's own check).

## Seen for the architect

- `mod.rs` went over the 2,055 lines `KNOWN` allows it, because of NET-15. The Best channel card
  moved whole into `best_channel.rs` (`05d023f`), so the file now stands at 2,000. The row keeps
  2,055; no limit was changed. The next natural cut is the settings card with its three parts.
- `channel_map::from_look` still parses the settings text again for the picture. With K-55 the
  picture could take the job's `Settings` itself, if `registry::picture` carried a typed value.

## The gate

`scripts/check.sh` on `05d023f` (this branch with `dev/firmware` `3270f8a` merged) exited 0.
fmt, clippy `-D warnings`, no local paths, no merge leftovers. Tests: core 142, router 1,515
(1 ignored), concepts and course 19, router's other suites 2 + 1, wickd 489, wickd's others 2:
2,170 in all. The concept index was made again (`docs/engineering/concepts.md`). Supply chain
NOT CHECKED: cargo-deny and cargo-audit are not installed.

Board binary (aarch64-unknown-linux-musl, release, the gate's remap flags): **8,496,872 bytes
before** (`3270f8a`, built from `git archive` in the scratch folder) and **8,509,552 after**
(+12,680). The budget is 12,000,000; the binary is under the 10,000,000 note.
