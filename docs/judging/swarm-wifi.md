# Swarm: wifi (frequency scan, channel planner)

Member: wifi (worktree `wick-router-s4`, branch `dev/swarm-wifi`, from `af11ea6`). The owner's
words: "Tools like scanning the frequencies to avoid overlapping and adjust for speed and
stability." Nothing ran on the board. Everything below was made from the board's recordings and
read on the running server (`--machine simulated --dev`, port 8304).

## 1. What was built

| Part | Where | What |
|---|---|---|
| Passive channel load | `programs/iw.rs` `READ_CHANNEL_LOAD`, `channel_load`, `ChannelLoad`, `parse_channel_load`, `busy_per_mille` | `iw dev <radio> survey dump`: noise, plus active, busy, receive and transmit time per channel. Others' busy share is (busy minus own transmit) / active. A count where busy is longer than active is refused (the board's USB radio does this). Read on every look; it disturbs nobody. |
| Each neighbour's block | `programs/iw.rs` `Neighbour::block`, `Bonded`, `span_mhz`, `finish_block`, `channel_frequency` | From `scan dump`'s HT operation (secondary channel above or below) and VHT operation (width code with centre segments 1 and 2). 160 MHz is read both the new way (width 1, second centre 8 channels away) and the old way (width 2). 80+80 counts as the 80 MHz block that holds the main channel. A VHT element on 2.4 GHz is ignored. |
| The planner | `jobs/wireless_network/channel_plan.rs` | Scores every block the radio, the US rules and the job's own checks allow, on both bands, at 20, 40, 80 and 160 MHz (160 is for comparison only: wick writes up to 80). Ranks them per goal; recommends Stay or Move. |
| The page | `mod.rs` `planner_card`, `ranking_table`, `move_form`, `survey_card` | The "Best channel" card holds: the goal, the recommendation badge and reason, this network's place, the ranked table (place, channel, width, centre, same channel, overlapping, busy, noise, radar, points, what to expect), a 160 MHz comparison (one row per block) and the data sources. "The air around" now lists each network heard with its block. |
| Apply | `move_form` | A form inside the card that sends `band`, `channel` and `width` through the normal propose path: a hostapd file write plus restart, high impact, Keep or undo. The notice names the new block and says the old one comes back without Keep. Nothing moves on its own. |
| Schedule notice | `channel_check` (one-time, never stored), `check_for_better_channel`, `check_alone`, `channel_check_step`; both ways | If a better channel exists, the check refuses with "A better channel exists …; Nothing was changed". A schedule shows that refusal to the owner on every page. If none exists, it plans one low-impact step: `iw dev <radio> survey dump` again. Mixed with other changes, it is refused. Example line: `channel-watch daily 06:00 wireless-network channel_check=on`. |
| Map | `channel_map.rs` `Map::of`, `svg`, `table`, `escape`, `from_look` | Server-side SVG: the frequency axis with channel ticks, each neighbour drawn as a trapezoid over its block at its signal, our block shaded, the planner's best block dashed, and a busy strip. It has `role="img"`, `<title>` and `<desc>`, uses presentation attributes only (no `style`, CSP holds) and escapes every name heard over the air. The table holds the same data and is on the job page. **The picture itself is not on a page yet** (see 4). |
| Metrics | `mod.rs` `metrics` (`Job::metrics`) | `channel` (State), `channel_width`, `frequency` (Megahertz), `devices_joined` (Count), `busy_share` (PerMille, in-use channel), `noise_floor`, `best_signal` (Dbm; strongest station from `iw station dump`), `networks_on_our_channel` (Count), `better_channel` (State, good or not). Anything unread is `Unknown` with a reason, never zero. An empty scan dump is also Unknown (the kernel forgets results after 30 s). |
| 2.4 GHz at 40 MHz (learn member's finding) | `channel_plan.rs` `TWO_FOUR_WIDE`, `Candidate::recommendable`, `two_four_wide_warning`; `mod.rs` settings card and `notice` | Never recommended while the last survey heard anyone on 2.4 GHz, or when there was no survey. Such rows rank last and say why. Settings that ask for it get a "slows the neighbours" warning naming the 20 MHz channel to use instead, and the plan's notice says "Check this". It is a warning, not a refusal. |
| Fixtures | `fixtures/board/iw-wlp3s0-survey-dump.txt` (real, 99 channels, 149 in use); `iw-a9000-survey-dump.txt` (real; interface name cleaned with `scripts/sanitize-fixtures.py --private`); README rows; `simulated.rs` +1 line | |
| Docs | `docs/manual/wireless-network.md` (kids' intro, how busy each channel is, the scoring model, every new field heading, the move, the check, safety, sources); `GLOSSARY.md` +5 rows; `layouts/simple.json` +1 item ("Best Wi-Fi channel" → `channels`) | |

**On the board's recordings, the setup the board runs (149, 80 MHz) stays the recommendation for
speed and for balanced (the default).** Stability would move to 157 at 20 MHz, 11 points better:
no co-channel neighbour, 6 dB more range, 0 % busy against 2.6 %.

## 2. The scoring model

Points are counted against a block (lower is better), in hundredths inside and whole numbers on
the page. Every weight is a `Parameter` (`channel_plan::PARAMETERS`, the job's `About.parameters`,
stored in `settings.planner`, shown under Advanced details). A file that sets "count from" above
"count fully" is refused.

| Term | Default | Source / reason |
|---|---|---|
| Loudness: 0 % at -90 dBm, 100 % at -60 dBm, linear between | `planner_faint_dbm`, `planner_loud_dbm` | IEEE 802.11-2020 17.3.10.6 CCA: defers to a decodable OFDM PPDU at -82 dBm and to any energy at -62 dBm. The ramp spans that window. |
| Same main channel | 10 × loudness | They take turns (CSMA/CA, DCF). |
| Overlapping (shares any 20 MHz part; 2.4 GHz with a 1 MHz skirt each side) | 15 × loudness | Partial overlap is not decoded, so it is heard as noise at the ED threshold, 20 dB above preamble detect: worse than sharing. 2.4 GHz: 5 MHz raster against a 22 MHz DSSS mask (clause 15), so channels within 4 overlap and 1/6/11 do not. |
| Busy | 40 × busiest part's share | `survey dump` busy minus own transmit, over active. |
| Noise | 2 per dB above -95 dBm | Lower SNR means a lower MCS. |
| Range | 1 per dB below the band's strongest allowed power (`iw phy` per channel), plus 3.01 dB per doubling of width | Regulatory power per channel (board: 24 dBm on 36–144, 30 on 149–165). The same power over twice the bandwidth gives 10·log10(2) dB less PSD. |
| 2.4 GHz | 20 | Three non-overlapping channels, legacy rates, Bluetooth and microwave ovens share the ISM band. |
| Radar | speed 5, stability 30, balanced 17.5 | CAC ≥ 60 s at each start; on detection, a move within 10 s and 30 min of non-occupancy (FCC 47 CFR 15.407(h), KDB 905462 D02; ETSI EN 301 893). |
| Width (speed only; balanced half) | −15 per doubling | 20→40→80 roughly doubles the data subcarriers each time (52, 108, 234). |
| Hysteresis | move only if ≥ 10 better | Every device reassociates after a move. |

Goals: speed = shared terms + speed radar − width bonus. Stability = shared terms + stability
radar. Balanced = the mean of the two. Ties go to fewer neighbours, then no radar, then the block
in use, then the lower channel.

What a block may be: the job's `check_channel` and `check_radio` must pass on the primary. Every
part must be listed and not disabled; a radar part needs the width in `radar_widths_mhz`; a
non-radar part must not be no-IR. 40 MHz needs HT bit 1, 80 needs VHT, 160 needs VHT "Supported
Channel Width Set" (`VHT_160_MHZ`). US 160 MHz blocks are 36–64 and 100–128 (Annex E, centres 50
and 114). A channel with no survey data adds no busy or noise points, its row says "unknown", and
the reasons never claim a gain from missing data.

Caveats said on the page and in the manual: busy time off-channel is a scan-dwell sample (tens of
ms, from the last scan); on our own channel, our devices count too; neighbours are only known for
about 30 s after a survey (cfg80211 `IEEE80211_SCAN_RESULT_EXPIRE`). Section numbers above are
cited as best known from IEEE 802.11-2020; verify before quoting them as exact.

## 3. Tests (all against fixtures; none ran on the board)

- `iw`: `the_board_counted_how_busy_each_of_99_channels_was` (real dump);
  `a_count_that_does_not_add_up_is_not_used` (real USB dump);
  `a_heard_networks_block_comes_from_its_ht_and_vht_operation` (HT40 above/below, VHT80,
  VHT160 new and old signalling, 80+80, VHT on 2.4);
  `channel_numbers_become_frequencies_on_each_band`; updated
  `a_survey_lists_each_network_heard_with_hidden_names_left_out`.
- `channel_plan` (13): `the_boards_own_air_keeps_channel_149_at_80_mhz_for_speed_and_for_a_balance`,
  `the_board_would_move_to_a_narrow_quiet_channel_for_stability`,
  `a_move_must_win_by_the_points_the_owner_set`,
  `two_point_four_ghz_channels_overlap_within_four_of_each_other`,
  `five_ghz_blocks_overlap_when_they_share_a_20_mhz_part`,
  `speed_takes_a_clean_radar_channel_and_stability_a_narrow_one_without_radar`,
  `a_busy_channel_loses_to_a_quiet_one`,
  `the_planner_offers_only_what_the_radio_and_the_rules_allow` (board phy0, the USB phy1 without
  radar widths, a radio without the VHT 160 bit),
  `the_block_in_use_is_scored_and_placed_even_when_160_mhz_would_score_better`,
  `a_network_counts_more_the_louder_it_is`, `every_weight_is_a_named_parameter_with_a_sane_default`,
  `forty_mhz_on_2_4_ghz_is_never_suggested_while_networks_are_heard_there`,
  `settings_that_ask_for_40_mhz_on_2_4_ghz_get_a_warning_with_the_channel_to_use_instead`.
- `channel_map` (6): the drawing (5 bars on 5 GHz, title/desc, ticks, no `style=`/script), the
  table matches the bars, the best block is marked on a move, a hostile SSID is escaped, an empty
  sky, `from_look` from a simulated look.
- `mod.rs`: `the_job_measures_its_channel_its_air_and_its_devices`,
  `what_could_not_be_read_is_unknown_never_zero`,
  `the_planners_weights_are_checked_together_and_on_load`.
- `hostapd.rs`: `the_page_ranks_the_channels_and_keeps_the_boards_own`,
  `the_recommended_move_is_a_normal_plan_with_keep_and_undo` (the page's form → file
  `channel=157`, `vht_oper_chwidth=0`, high impact, undo restart, notice),
  `a_schedules_check_reads_and_changes_nothing_and_stops_with_a_note_when_a_better_channel_exists`
  (low impact, never stored, refused when mixed),
  `forty_mhz_on_2_4_ghz_is_warned_about_on_the_page_and_in_the_plan`,
  `the_survey_shows_each_network_heard_and_the_block_it_uses` (replaces the "quietest channel"
  test; `quietest_channel`, `channel_use` and `channels_in_block` were removed in favour of
  `channel_plan::Block::parts`); `the_radios_numbers_are_the_hostapd_ways_own_not_the_jobs` now
  says the job's own numbers are the planner's weights.

## 4. Decisions to propose

- **W-1. A job can hand its page a picture.** The map is drawn (`channel_map::svg`), but it cannot
  reach a page. `Node` has no picture kind, and a server route that names the job is forbidden by
  `boot::tests::the_server_keeps_no_list_of_job_ids_of_its_own` (CD3-11: the list only shrinks).
  I wrote that route (`/wireless-network/channel-map`, about 70 lines, with a handler test) and
  removed it for that reason. A copy is in my scratch folder (`swarm-wifi/server-channel-map-route.rs.txt`).
  Proposal: either `Node::Picture { svg, title }`, where only SVG built by a core type that
  escapes all text may enter, or `Job::pictures(settings, seen) -> Vec<(name, svg)>` with one
  generic owner-only route `/c/<job>/picture/<name>`. `channel_map::from_look` / `Map::of` + `svg` are ready for either.
- **W-2. 160 MHz for the hostapd way.** The board's radio and the rules allow 36–64 and 100–128
  (both radar). The planner scores them and, for speed on clean air, they beat 149/80. Writing
  them needs `vht_oper_chwidth=2`, centre 50/114, `he_oper_chwidth=2`, `check_channel` widths, and
  `from_file` reading them back. Not done, to keep the board's working setup untouched.
- **W-3. Keep the last scan answer a few minutes.** cfg80211 drops scan results after 30 s, so
  neighbours vanish from the planner soon after a survey. The lifecycle could keep the last
  non-empty `scan dump` answer per job (with its age) for a parameterised time.
- **W-4. A schedule note that is news, not a failure.** The check's note reaches the owner as
  "schedule X did not run: its job finds problems now: A better channel exists …". It works, but
  "did not run" reads like a fault. A `Shape`/runner outcome "told the owner" would read better.

## 5. Needs from others

- **ui / ux (`server/src/html.rs` stylesheet): phone overflow.** At 375 px the Wireless network page
  is 790 px wide. The ranking table's min-content is 736 px (11 columns). `.table-wrap` has
  `overflow-x: auto`, but `main`'s grid track sizes to its content, so the wrapper never gets
  narrow enough to scroll. Measured in the browser via CSSOM: `main { grid-template-columns:
  minmax(0, 1fr) }` alone brings the page to 375 px, with the table scrolling inside a 309 px
  wrapper. Any wide table on any page has the same problem; this page is the first that is wide
  enough to show it.
- **ui / core:** W-1 (a picture on a page).
- **lead (integration):** the ui merge (485d5d6) draws `Job::metrics`. Mine is implemented (9
  metrics, above). I added no job id, so `registry::AREAS` is unchanged.
- **learn:** their finding (40 MHz on 2.4 GHz) is handled as described in section 1.

## 6. Gates and size

`scripts/check.sh` passed on `01379d5`: rustc 1.100.0, fmt, clippy `-D warnings`, and tests
(core 98, router 1,168, server 243: 1,509, up from about 1,480). The supply-chain step was
reported "NOT CHECKED" (cargo-deny and cargo-audit are not installed). The server tests were run
again after the glossary rows were added: 243 passed. The two flaky `/tmp` tests the coordinator
named did not fail.

Board binary (aarch64-unknown-linux-musl): **6,949,808 bytes before** (`af11ea6`), **7,015,800
after** (+65,992), budget 8,000,000. The simulated machine embeds one new recording (the board's
survey dump, 12 KB); the USB one is a test fixture only.

Shared files touched, additions only: `simulated.rs` (+1), `layouts/simple.json` (+1 item),
fixtures README (+2 rows), `GLOSSARY.md` (+5 rows), `docs/parity.md` (+1 line). No server
file is changed (see W-1).

## Follow-up

After merging `dev/firmware` (97529b1), the wireless-network chapter meets `every_concept_is_explained`: every option heading states its default, the beacon interval's unit is written as the code names it, a "What this job measures" table lists the nine metrics, the exemption in `CHANGED_BY_OTHERS_NOW` is gone, and the concepts index was regenerated (+15 rows). `scripts/check.sh` passed (core 108, router 1,222 + 5, server 249; board binary 7,156,352 bytes, budget 8,000,000). W-1 is left for the fix pass, and `server/` is untouched.
