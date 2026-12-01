# Swarm: board (board facts; Raspberry Pi out of the box)

Member: board. Worktree `wick-router-s12`, branch `dev/swarm-board`, from `aa847bf`, moved forward
(fast-forward, nothing rewritten) to `dev/firmware` `f2b7c4f` before any commit, when the lead
reported the size budget; `dev/firmware` `6f37dab` (the monitor) merged in before the last gate
(`5efd1ea`: GLOSSARY both sections; the monitor's `drops::Unit` taught the new temperature reading).

The owner: "It should work out of the box on raspberry as well. Some board can have fixed items like
the antenna and we should be able to read them accordingly. Even the webUI showing the real time
data."

## What was built

| Part | Where | What |
|---|---|---|
| Board facts (shared module) | `packages/router/src/board/` | Not a job: any job may use it without reading another job's settings (A23) or importing a job (A33). A deep module: `Board` (one value), `READS` (the reach a way declares), `looks(&Board)` and `see(&Answers)` for a way's rounds, `read(&dyn Machine, &WayAbout)` for the same rounds in one call. Every part that cannot be read is `Err(reason)`, never an empty list. |
| Identity | `board/identity.rs` | `/proc/device-tree/model` and `compatible` (NUL-separated), else `/sys/class/dmi/id/{sys_vendor,product_name,board_name}`, else `Identity::Unknown(why)`: never a made-up name. |
| Radios | `board/radios.rs` | Per wiphy: bands (2.4/5/6 GHz), usable and radar channels, widths (HT/VHT from `BandAbilities::widths_mhz`, HE access point widths), antennas available and in use (iw masks), AP able, most APs, most interfaces, interfaces now (`iw dev`), driver and bus (`/sys/class/ieee80211/<phy>/device/uevent`: PCI, SDIO, USB, device tree). |
| Ports | `board/ports.rs` | From `ip -j link` (ether, not loopback, not stacked): a real port by sysfs (`uevent` without `DEVTYPE`, a `device/uevent`), else by systemd's name (`en…`, `eth…`), said so on the page; cable from `LOWER_UP`/`NO-CARRIER`; speed agreed from `speed` (an unknown is a reason, never 0); driver. |
| LEDs and heat | `board/sensors.rs` | `ls -1 -- /sys/class/leds` and `/sys/class/thermal`; each plain-named LED's `brightness` and active `trigger`; each `thermal_zone*`'s `type` and `temp` (millidegrees). An LED named with `:` is listed by name only (a declaration's `*` is one plain name). |
| Known boards | `board/profiles.rs` | A const table, matched by `compatible`: Raspberry Pi 5, 4 Model B, 400, CM4, CM5, 3B+, Zero 2 W: Wi-Fi chip, bands, antenna (fixed, or chosen in `config.txt`), cable port (link speed, the 3B+'s 300 Mbit/s over USB 2.0), sources. Unverified facts are said so ("built in; the maker's documents read for wick do not describe it"). A Rust table, not JSON: the compiler checks every field, nothing parses on the router, no extra file to find; a contributor adds one entry, a test checks names are unique and every entry has a source. |
| CM4/CM5 antenna | `board/config_txt.rs` | Reads `/boot/firmware/config.txt`, else `/boot/config.txt`: `dtparam=ant1/ant2/noant` (also in comma lists, `=off` ignored), following `[cm4]`/`[pi4]`/`[board-type=0x14]`/`[pi5]`/`[cm5]`/`[all]`; other models' sections skipped; other conditions listed as "not judged". Never written. |
| iw additions (add only) | `programs/iw.rs` | `parse_radio_hardware` (a second reader, `parse_radios` untouched): `AntennaMasks` (`Available`/`Configured Antennas`), `most_interfaces` (largest `total <=`), `access_point_he_widths` per band; `BandAbilities::widths_mhz` with `HT_CAN_SEND_40_MHZ`, `VHT_CAN_SEND_160_MHZ`. |
| ip addition (add only) | `programs/ip.rs` | `READ_LINKS`, `links()`, `LinkInfo` (`has_carrier`, `is_stacked`), `parse_links` (`# Errors`). The recorded `ip-link.json` had no reader. |
| Temperature reading | `core/src/metric.rs` | `Reading::MilliCelsius(i32)`, "48.3 °C" (no minus on a zero). |
| The job | `packages/router/src/jobs/board/` | Id `board`, "This board", area "The router itself". One way `kernel-files` ("The kernel's own files, iw and ip"): reads `board::READS`, declares no change, needs nothing. Page: the "now" card (identity, known board, its papers), radios (two tables: radios, bands), ports, LEDs, heat sensors (hot badge from "Hot from"), a "Not here" card (writing the antenna choice, an unknown board's top speed, Wi-Fi 7 widths). One parameter "Hot from" (°C, 80, 40 to 120; display only; its plan is empty). Eleven metrics: `board_name`, `radios`, `radios_able_to_serve`, `most_access_points`, `antennas`, `ethernet_ports`, `ethernet_ports_with_cable`, `fastest_link`, `leds`, `temperature_sensors`, `hottest_temperature`. |
| Simulated | `simulated.rs` (add only) | `NOT_RECORDED_FOLDERS`: listing the LED or thermal folder says "no recording", not "no such folder". The page shows the recorded board: two radios (phy0: AP on `wlp3s0`, one antenna, 16 APs, 2.4/5/6 GHz to 160 MHz; phy1: USB, two antennas), two ports found by name (`end0` on the board, `enx…` named after its MAC), no cable; name, LEDs, sensors "not known" with the reason. |
| Registration (add only) | `registry.rs`, `jobs/mod.rs`, `jobs/backup/mod.rs` (`/etc/wick/board.json`), `layouts/{tabs,sidebar,simple}.json`, `docs/engineering/concepts.md` (written by `WICK_WRITE_DOCS=1`) | Tabs: a part of Status › Router ("Router model and temperatures"); sidebar: a part of Status › Overview ("System (Model)"); simple: "This board (its parts)". |
| Docs | `docs/manual/board.md`, `docs/boards/raspberry-pi.md`, `GLOSSARY.md`, `docs/parity.md`, `packages/router/fixtures/README.md`, `CHANGELOG.md` | The chapter in the standard order; the Pi page (section below); 10 glossary rows; parity job 29; the README lists every Pi answer as written from documentation, not recorded. |

## Raspberry Pi: the verdict (`docs/boards/raspberry-pi.md`)

- **Works with today's ways on Raspberry Pi OS Lite 64-bit** (Trixie, current since 2025-10-01;
  Bookworm, oldstable): NetworkManager, nftables, dnsmasq-base, iw, iproute2, curl, ppp, gpg are in
  both images (their `.info` package lists). Every job has a way that can run except the time server
  (its one way needs chrony); hostapd's Wi-Fi way, DNS over TLS (systemd-resolved) and the Tailscale
  tunnel need an install. Wi-Fi runs through NetworkManager's
  hotspot way. Owner's line for the rest: `sudo apt install hostapd chrony systemd-resolved` (each
  optional). Bookworm's NetworkManager 1.42 cannot set the pool's range (1.52 can, Trixie has 1.52.1).
- **Ubuntu Server for Pi** (24.04.5, 26.04.1): no NetworkManager, dnsmasq, hostapd, iw or ppp;
  `sudo apt install network-manager dnsmasq-base hostapd iw ppp` and netplan's renderer set to
  NetworkManager, at the console (not tried).
- **TLS**: graviola needs AES, PMULL, SHA-2 and NEON: only the Pi 5 and CM5 (BCM2712) have them; Pi
  4, 400, CM4, 3B+ and Zero 2 W do not, and wickd refuses TLS there.
- **Access point**: CYW43455 single stream, 20/40/80 MHz; 7 to 10 clients on the standard firmware
  (a Raspberry Pi engineer), 19 on the "minimal" firmware (which drops 802.11k/v/r and DFS); no
  antenna masks from brcmfmac; Zero 2 W 2.4 GHz only.
- **32-bit**: needs `armv7-unknown-linux-musleabihf`, not installed here (and not installed for this
  work); wickd's TLS would refuse there too.

## Tests (added; all pass)

54 in `wick-router` (board module 41, of which 4 run a written-from-documentation Pi 4 and CM4 end
to end; the job 8; iw 4; ip 1), core's reading text, and the monitor's unit round trip
(`a_numbers_unit_comes_back_the_way_it_was_read` now with two temperatures). Names read as rules:
`the_recorded_board_is_not_named_because_nothing_names_it`,
`a_way_that_did_not_declare_the_reads_learns_nothing`,
`every_question_the_board_asks_is_one_it_declares`,
`a_name_wick_reads_by_name_is_one_a_declaration_allows` (checked against `reach::check_look`),
`a_light_with_a_colon_in_its_name_is_never_read_through_it`,
`an_unreadable_sensor_is_a_reason_never_a_zero`,
`a_line_for_another_board_is_skipped_and_an_unjudged_condition_is_listed`,
`a_compute_module_shows_the_antenna_its_config_txt_chooses`,
`without_iw_a_pi_says_its_radios_are_not_known_rather_than_none`,
`a_number_it_could_not_read_is_not_known_never_zero`,
`the_boards_radios_say_how_many_antennas_they_have_and_use`,
`each_band_lists_the_widths_an_access_point_may_use`. No `unwrap`/`expect`; setups fail loudly
(`match` or `unwrap_or_else(|why| panic!)`), never `unwrap_or_default`; no `/tmp` paths.

## Decisions to propose

1. **Board facts are one shared module, `packages/router/src/board/`** (like `net.rs`,
   `address_plan.rs`): any job reads the board through `board::READS` / `looks` / `see`, never through
   the board job. Known boards are a const Rust table matched by device tree `compatible`, each
   fact with its source; a fact not found in a source is said to be unknown, never filled in.
2. **A temperature is `Reading::MilliCelsius`**, the kernel's own unit; the monitor keeps it as
   millikelvin (never negative).
3. **wick reads a Compute Module's antenna choice and never writes `config.txt`** (the firmware reads
   it only at start; a wrong choice silences the Wi-Fi until the card is edited elsewhere).
4. **TLS on chips without the ARMv8 crypto instructions** (Pi 4, 400, CM4, 3B+, Zero 2 W): now,
   listen on loopback and the Tailscale address only with `"tls": "off"`, and say so on the admin
   access page when wickd finds the processor lacks them; next, a separate `tls-ring` board build
   (graviola stays the default), decided by measurement (size against the budget, handshake time
   and idle memory on a Pi 4, the C toolchain's cost in CI); not `rustls-rustcrypto` while its
   README says "DO NOT USE THIS IN PRODUCTION". No crate added.
5. **The tabs layout's board part** sits in DD-WRT's Status › Router; DD-WRT's exact words for model
   and temperature on that page were not verified (the label is plain words).

## Not done

- No Raspberry Pi was recorded: every Pi answer is written from documentation, and the facts the
  Pi page marks unverified stay so (a Pi 4/5/400 antenna's kind, the CM4's PHY, the Pi 400's chip,
  80 MHz and DFS in AP mode on today's firmware, the install lines run on a Pi).
- No other job reads `board` yet: the Wi-Fi page could show AP limits and antennas from it, and
  plans could refuse what the board cannot do (see "Needs from others").
- A port's top speed on a board not in the table (ethtool is not read); Wi-Fi 7 (EHT) widths.
- The TLS proposal (decision 4) is not built: no admin-access note, no `tls-ring` build.
- No 32-bit build (`armv7-unknown-linux-musleabihf` is not installed, and was not installed).

## Glossary rows

this board, board facts, known board, device tree, short names, antenna mask, antenna choice, heat
sensor, little light, temperature (a reading): `GLOSSARY.md`, "Words added by the board member".

## Needs from others

- **wireless-network (wifi member)**: `iw::BandAbilities::widths_mhz` and `iw::HT_CAN_SEND_40_MHZ` /
  `VHT_CAN_SEND_160_MHZ` now state the HT/VHT width rule once; `jobs/wireless_network/mod.rs`
  (`HT_40_MHZ`) and `channel_plan.rs` (`VHT_160_MHZ`, `wide_enough`) could use them, so the rule has
  one home. The Wi-Fi page could show "AP able / most APs / antennas" from `board`'s radios.
- **admin-access / web**: when `tls::processor_problem` finds the instructions missing, the admin
  access page could say "this processor (a Raspberry Pi 4 or earlier) cannot serve HTTPS: listen on
  loopback and Tailscale only" (decision 4).
- **docs (engineer)**: `docs/writing-a-job.md` still says 28 jobs (sections 1, 13, 14); the
  registry now counts 29. `registry::AREAS`' "The router itself" sentence could name "the board and
  its parts" (left unchanged to keep that line).
- **ux**: the radios table has five columns; at 390 px it wraps into tall rows (readable, not
  pretty). A card-per-radio layout would suit phones; existing components only were used.
- **dropin**: `docs/dropin/dd-wrt.md` names this page; it now exists at `docs/boards/raspberry-pi.md`.
- **Anyone with a Pi**: one recording of `iw phy`, `ip -j link`, `ls /sys/class/leds` and the sysfs
  files named in `board::READS` would replace the written-from-documentation answers (section 10 of
  the Pi page lists what would settle each unverified fact).

## Gates

`scripts/check.sh` on `5efd1ea` (this branch with `dev/firmware` `6f37dab` merged in): **exit 0**. fmt
and clippy `-D warnings` clean; tests core 116, router 1368 (1 ignored) + 5, wickd 280, all passed;
board binary built and under budget, no fixture strings in it. Supply chain not checked (cargo-deny
and cargo-audit are not installed; the script says so). `every_concept_is_explained` passed before
and after `WICK_WRITE_DOCS=1` (the index diff is in `2f7ebbe`).

Board binary (`aarch64-unknown-linux-musl`, release):

| Commit | Bytes | Note |
|---|---|---|
| `d6cd84d` | 7,154,432 | the brief's figure |
| `f2b7c4f` (dev/firmware before this work) | 7,509,264 | measured here |
| `6f37dab` (dev/firmware with the monitor, before this branch's merge) | 7,633,424 | measured here, built from `git archive 6f37dab` in the scratch folder |
| `5efd1ea` (this branch, `6f37dab` merged) | 7,730,384 | **+96,960 bytes** (94.7 KiB) for the board module, the job, its chapter (embedded) and the known-boards table; 269,616 bytes left |

## Screenshots

`/c/board` on the simulated machine (`--dev`, port 8324, the default Tabs layout), read back to check
them: `board-1280.png` and `board-390.png` in the scratch folder
`/private/tmp/claude-501/-Users-kaush-Downloads-Dev-dry/79b47f11-c5db-4950-92e2-1e570bd5b73e/scratchpad/swarm-board/`.
