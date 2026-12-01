# Wave 1: wifi builder

Lane: the wireless network job, its channel planner, `iw` and `hostapd`. Branch `dev/b1-wifi`
(from `dev/firmware` `044ec8c`, with `9989354` merged in). Nothing ran on the board: every test
is against the board's recordings or made-up text in iw's own shape, and the page was read on
the simulated server (port 8355, settings under `scratchpad/board/wifi/`).

| id | state | the test's name | commit | what changed |
|---|---|---|---|---|
| NET-14 + F-10 | fixed | `a_radio_set_to_germany_offers_channel_13_and_waits_ten_minutes_on_weather_radar` (also `the_us_board_refuses_channel_12_saying_whose_rules_say_so`, `the_country_changes_on_its_own_and_is_written_for_hostapd`, `the_country_each_radio_follows_comes_from_iw_reg_get`, `a_radar_channels_wait_is_read_where_iw_prints_it`) | `36a9c40` | Channels, power, radar and the radar wait come from the radio's list for the country `iw reg get` names; the owner chooses the country (a checked type, Advanced details), hostapd gets `country_code`; a refusal names the country. No regulatory table in wick |
| NET-7 | fixed | `on_2_4_ghz_only_the_three_channels_that_do_not_overlap_are_ranked`, `a_plan_for_channel_3_says_it_overlaps_1_and_6` | `6f5dbd2` | Only 1, 6 and 11 (and their 40 MHz pairs) are ranked on 2.4 GHz; another channel gets a page warning and "Check this" in the plan |
| NET-8 | fixed | `wpa3_is_refused_on_a_radio_that_lists_no_way_to_run_sae`, `where_iw_does_not_say_whether_the_radio_runs_sae_the_page_says_not_known`, `whether_hostapd_can_run_wpa3_is_read_from_iw_phy` | `928e937` | SAE read from `iw phy` (AUTHENTICATE line, `SAE_OFFLOAD_AP`); neither while extended features are listed: WPA3 refused, WPA2 offered; no list: "not known", nothing refused |
| K-5 | fixed | `the_planner_and_the_jobs_check_use_the_one_width_rule` | `cda61f8` | `HT_40_MHZ`, `VHT_160_MHZ` and `wide_enough`'s match removed; both ask `BandAbilities::widths_mhz`. Debt: no behaviour differed, so nothing could be seen failing first |
| K-6 | fixed | `the_page_shows_what_the_radio_can_do_and_a_radio_that_cannot_serve_is_refused` | `3de36bd` | "The radio" shows access point able, how many, antennas (from `board::radios`, same `iw phy`/`iw dev`); a radio with no AP mode is refused |
| UI-13 | fixed | `on_this_page_names_each_part_of_the_wireless_page_once` | `99e8193` | The Settings card is three parts with their own headings: The network, Each person's own login, The radio |
| W-1 | fixed | `the_pictures_come_from_the_settings_file_and_the_radio_now` | `b5681ee` | The channel map is drawn after `picture-wifi-channel-map` (A151) |
| F-12 | fixed | `the_join_code_says_the_name_and_password_with_the_marks_escaped`, `the_guest_code_is_drawn_only_while_the_guest_network_is_on` | `b5681ee` | A join code (and the guest network's) drawn after its mark in the owner's HTML only; never in the tree, so never in a plan, journal, API or MCP answer (checked: the MCP `look` answer holds neither the password nor an `<svg>`) |

The documents builder's needs for this lane (b1-docs "Needs from others") are done in `b107fc7`:
first start 149 under Channel, the impact paragraph, one transmit-power command (also the field's
expert note), `wireless-network` out of `FIRST_START_BY_OTHERS_NOW` and `NUMBERS_BY_OTHERS_NOW`,
lesson 04 re-quoted.

How NET-14 was seen failing: the job's own test asserted every non-US country was refused
(`an_unknown_country_is_refused_rather_than_guessed`, now
`any_country_is_taken_and_its_rules_come_from_the_radio_not_a_list`); the new test cannot compile
against the old code (it needs `iw::regulatory`), so it was not run there.

## Decisions to propose

- **P-1. A country's radio rules are never written in wick.** The radio's list (`iw phy`, per
  channel: disabled, no IR, radar, power, `DFS CAC time`) for the country `iw reg get` names is
  the source; the band plan (2.4 GHz 1 to 13, 5 GHz 36 to 165) is what the form offers. Without
  the list only what every country allows is taken (1 to 11, no radar).
- **P-2. A country change is a change of its own.** The new country's channels are known only
  once the radio follows it; a new country with a new channel is refused.
- **P-3. A secret picture goes through A151, never through the tree.** The join code is drawn
  after a mark in the owner's HTML; `registry::picture` names the job for a mark, so the server
  reaches into no job module (CD3-11 holds).

## Glossary rows added

country (the Wi-Fi's), radar wait, self-managed radio, the usual three (2.4 GHz), WPA3 on this
radio, join code, channel map: `GLOSSARY.md`, "Words added by the wifi builder".

## Needs from others

- **board lane, `docs/boards/raspberry-pi.md:110`**: "the hostapd way (channel width, WPA2 and
  WPA3 together, a guest network on the same radio)" claims more than is known. Replace "WPA2
  and WPA3 together" with "WPA2 and WPA3 together where the radio's firmware runs WPA3
  (`SAE_OFFLOAD_AP`; not known for the Pi's brcmfmac: wick reads it from `iw phy` and says so)".
- **dropin lane, `packages/router/src/dropin/`**: `wlan0_regdomain` is refused with "no
  \"country\" setting"; the job has one now (`country`, two letters). Map it there (DD-WRT's
  value is a country name; the two letters need its table or the owner's answer).
- **core / architect, `core/src/screen.rs` `on_this_page`**: several anchors before one heading
  make the same name repeat. Uplink's row today: "The road to the internet now" three times,
  "The port" three times. Listing a heading once in `on_this_page` would fix every page.
- **server, `server/src/monitor.rs` `with_pictures`**: the pictures are drawn while the
  monitor's lock is held; the channel map now asks the machine (`iw`) there. Drawing outside
  the lock (collect names, release, draw) would keep the health tick from waiting on `iw`.

## Seen for the architect

- **NET-15 (automatic channel)** needs: a way to run the check on a timetable that may move
  (O19's standing approval), and the radio's ACS ability; the planner's `rank_seen` already gives
  the move. The ETSI 10-minute wait now reaches the ranking table but not the scoring: an
  automatic mover should cost a 600 s wait more than a 60 s one (a parameter per second of wait).
- **NET-16 (second radio)** needs: `Settings` per radio (today one `interface`), the country
  per radio only for self-managed radios (others share the kernel's), and `board::Radio` per
  phy, which K-6 already reads.
- The page's "The air around" picture draws two loud names on top of each other (Hotel-Guest
  and Hotel-Staff on 36 to 40); labels need placing apart.
- `channel_map::from_look` and `pictures::channel_map_from` read the settings file themselves;
  a `Concept` method "settings and latest answers of a job, outside the lifecycle" would serve
  every future picture.

## The gate

`scripts/check.sh` on `b107fc7` (this branch with `dev/firmware` `9989354` merged): **exit 0**.
rustc 1.100.0, no local paths, fmt, clippy `-D warnings`; tests core 116, router 1,393 (1
ignored) + 11 (concepts and course), wickd 299: all passed. Supply chain NOT CHECKED (cargo-deny
and cargo-audit are not installed). This record's commit changes no code.

Board binary (aarch64-unknown-linux-musl, release): **7,850,352 bytes before** (`9989354`,
built from `git archive` in the scratch folder), **7,904,080 after** (+53,728: the country and
SAE readers, the join code and map pictures, the chapter). Budget 12,000,000; under the
10,000,000 note.

One line in `server/src/monitor.rs` (a match arm that hands marks other than `check-` to
`wick_router::registry::picture`); `registry.rs` gained that function (added lines only).
