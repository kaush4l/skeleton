# Batch 5 (parity): wifi

Builder: wifi (worktree `wick-router-p1`, branch `dev/parity-1`, from `a647d4d`). Rows are from
`round2-networking.md` Part B.2; findings from the same report. Nothing ran on the board; every
plan below was made from the board's recordings (`packages/router/fixtures/board/`) on the
simulated machine, and read on the running server (`--machine simulated`, port 8251).

## 1. Checklist rows

| Row | Feature | Before → after | Where | Tests |
|---|---|---|---|---|
| 20 | Several SSIDs per radio (guest SSID) | designed only → **built** (the Wi-Fi part; the bridge and its pool are the lan builder's) | `jobs/wireless_network/mod.rs` `Guest`, `check_guest`, `guest_card`; `hostapd.rs` `guest_lines` (`bss=<radio>-guest`, `bssid=`, `bridge=br-guest`, own name/password/security or open, `ap_isolate=1` by default), `guest_bssid`, `check_guest_parts` (refused until `br-guest` exists in `ip -j addr` **and** `table inet wick_guest` is loaded, and on a radio whose `iw phy` combinations do not allow two APs), `from_file` (a running guest block is adopted); `guest_network/mod.rs` (page names where each of the four parts is made, as machine facts; wall-off refused while a guest Wi-Fi is in the bridge), `guest_network/nftables.rs` (pool fact also from `wick-dnsmasq@<bridge>.service`) | `hostapd::tests::the_guest_network_waits_for_its_bridge_and_its_wall`, `the_guest_network_is_a_second_block_in_its_own_bridge_with_its_own_address`, `an_open_guest_network_has_no_password_lines_and_says_why_it_is_risky`, `a_guest_network_that_could_open_the_home_network_is_refused`, `a_running_guest_network_is_adopted_and_plans_nothing`, `the_guest_address_is_made_inside_the_radios_mask_or_locally_administered`; `guest_network::tests::the_wall_stays_while_a_guest_wifi_is_in_the_bridge`, `the_page_names_where_each_missing_part_is_made`; `nm_hotspot::tests::a_guest_network_roaming_enterprise_power_and_surveys_are_refused_with_reasons` |
| 22 | 802.11r/k/v | missing → **built** (k, v; r as FT-PSK, off by default, says why) | `mod.rs` `neighbour_report`, `transition_help`, `fast_roaming`, `check_roaming` (FT-SAE and FT-EAP refused: they need key lists between APs), `mobility_domain` (from the SSID, so wick APs with one name agree); `hostapd.rs` `rrm_neighbor_report=1`, `bss_transition=1`, `fast_roaming_lines` (`FT-PSK`, `mobility_domain`, `ft_over_ds=0`, `ft_psk_generate_local=1`, `nas_identifier` = radio address) | `hostapd::tests::roaming_help_adds_its_lines_and_fast_handover_is_ft_psk` |
| 23 | Mesh 802.11s, WDS, repeater | missing → **not planned** (repeater: built as the routed uplink, row 4) | `mod.rs` `not_here`: the reason is read from the radio (`iw phy` "Supported interface modes" lists only `managed` and `AP`: no mesh point, no AP/VLAN for 4-address WDS) plus "one radio halves the speed"; `programs/iw.rs` `RadioRules::modes`, `can_mesh`; layout WDS item | `hostapd::tests::wps_and_mesh_are_not_offered_and_the_page_says_why`, `iw::tests::the_access_points_radio_lists_its_abilities_per_band` |
| 26 | Transmit power | missing → **built** | `mod.rs` `most_power_dbm`, `power_choices` (auto, 1 to 30 dBm with mW), `check_radio_more` (a cap above the channel's limit from `iw phy` refused); `hostapd.rs` `power_step` (`iw dev <if> set txpower limit <mBm>` / `auto`, own step after the file, undo = the old choice; re-set only when the radio sends louder than the cap or hostapd was restarted); `programs/iw.rs` `SET_POWER_LIMIT`, `SET_POWER_AUTO` (high), `txpower` and per-channel `(24.0 dBm)` read | `hostapd::tests::a_power_cap_is_its_own_step_and_undo_lifts_it`, `a_kept_cap_is_set_again_only_when_the_radio_sends_louder`; `iw::tests::transmit_power_is_capped_in_whole_dbm_or_left_to_the_radio` |
| 27 | Site survey, channel analysis | missing → **built** | `mod.rs` `survey` (transient, never stored, a change of its own, Wi-Fi on), `channel_use`, `quietest_channel`, `survey_card`; `hostapd.rs` survey step `iw dev <if> scan ap-force` (high, no undo, plain notice), look `iw dev <if> scan dump` (no root); refused on a radio without "Device supports AP scan." (`RadioRules::scans_as_access_point`) | `hostapd::tests::a_survey_is_a_step_of_its_own_with_no_undo`, `the_survey_shows_each_channels_networks_and_the_quietest_channel`; `iw::tests::a_survey_lists_each_network_heard_with_hidden_names_left_out` |
| 28 | WPS | missing → **not planned** | `mod.rs` `not_here` "wps" (PIN checked in two halves, ~11,000 guesses, US-CERT VU#723755; push-button lets in whoever presses first); no `wps_*` line is ever written; layout WPS item | `hostapd::tests::wps_and_mesh_are_not_offered_and_the_page_says_why` |
| 29 | WPA-Enterprise, RADIUS | missing → **built** (RADIUS client to the owner's server) | `mod.rs` `Security::Enterprise`, `Radius`, `RadiusSecret` (16 to 128 printable ASCII, `{:?}` hidden, written-only `Secret` field), `check_enterprise`; `hostapd.rs` `radius_lines` (`ieee8021x=1`, `auth_server_addr/port/shared_secret`), `wpa_key_mgmt=WPA-EAP WPA-EAP-SHA256`, `ieee80211w=1`; every secret hidden in the plan and checked to appear once | `hostapd::tests::enterprise_security_writes_the_radius_client_and_hides_its_secret` |
| 30 | DFS-aware channel choice | partial → **built** (NW-07 finished) | `ieee80211h=1` (with `ieee80211d=1`) on radar channels was already in; now `ht_capab`, `vht_capab` and the HE lines come from `iw phy` (`programs/iw.rs` `BandAbilities`: HT `Capabilities: 0x…`, `VHT Capabilities (0x…)`, `HE Iftypes: AP` beamformer/beamformee); `hostapd.rs` `ht_flags`, `vht_flags`, `radio_lines`; a width the radio cannot use refused (`mod.rs` `check_radio_more`, `HT_40_MHZ`) | `hostapd::tests::the_board_template_comes_back_line_for_line` (with and without `iw phy`: identical on the board's radio), `capability_flags_follow_what_the_radio_reports`, `a_width_the_radio_cannot_use_is_refused`, existing radar tests |

How the capability mapping stays certain (row 30): only the flags of the board's working template
are ever written, each only when its bit is set (HT: bit 0 LDPC, 5 SGI-20, 6 SGI-40, 7 TX-STBC,
8-9 RX-STBC count, 11 7935-byte A-MSDU; VHT: bits 0-1 MPDU length, 4 RX LDPC, 5 SGI-80, 8-10 RX-STBC
count, 23-25 A-MPDU exponent). Sizes are the radio's own value, never more. Flags the template does
not carry (`[DSSS_CCK-40]`, `[VHT160]`, antenna patterns, `[TX-STBC-2BY1]`) are never added, even
when the radio has them: hostapd would accept them, but they are not proven on the board. Without
`iw phy` the template is written as before. On the recorded radio (HT `0x19e3`, VHT `0x33800176`)
the derived lines equal the template, so the board's file plans nothing.

Every hostapd change keeps the board's working setup reachable: with every new setting off (the
adopted default), the file is the board's 39 lines (ch 149, 80 MHz, WPA2 + WPA3, `sae_pwe=2`),
proven by `the_board_template_comes_back_line_for_line` and `no_change_means_nothing_to_run`; every
step is high impact (file write, restart, `iw` power, survey), so it waits for the owner and the keep
window undoes it.

Counts for my rows: built 6 (20, 22, 26, 27, 29, 30), not planned 2 (23, 28). Row 20 is built for
its Wi-Fi part; the guest network as a whole also needs the lan builder's bridge and pool.

## 2. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| NW-07 | **Fixed** (the rest of it: capability flags from `iw phy`, only where the bit mapping is certain; radar listening and channel flags were already in) | row 30 above | row 30 above |

## 3. Decisions to record, glossary, needs from others

Proposed decisions (for `docs/architecture.md`; I did not edit it):

1. **Close O21.** `ht_capab`, `vht_capab` and the HE lines are made from `iw phy`, writing each
   flag of the board's working template only when the radio reports its bit and never a flag
   beyond the template. On the board's radio the result equals the template (tested), so the
   step O21 waited for ("try them on the board") changes nothing there.
2. **The guest Wi-Fi goes on the air only behind its wall.** The wireless job reads two machine
   facts (A23): the guest bridge exists (`ip -j addr`) and `table inet wick_guest` is loaded
   (`nft -j list ruleset`). The guest job refuses to take its wall down while an access point is in
   the guest bridge. Fail closed both ways.
3. **Shared names for the guest network, named once in `programs/`** (CD-03's rule):
   `programs::hostapd::GUEST_BRIDGE` (`br-guest`; `guest_network::DEFAULT_BRIDGE` points at it) and
   `programs::nft::GUEST` (the wall's table, which `guest_network/nftables.rs` now uses).
4. **A transient request field for an action with no undo** (the survey, like system's `reboot`):
   never stored, a change of its own, high impact.
5. **802.11r is FT-PSK with `ft_psk_generate_local` only.** FT-SAE and FT-EAP need key-holder lists
   between access points (`r0kh`/`r1kh`) and are refused with that reason until a second AP exists.
6. **The guest BSSID is named**, never left to hostapd: made from the radio's address inside the
   radio's `address_mask` (sysfs) when it has one, else locally administered (0x02 set, 0x04
   flipped). hostapd checks a BSSID mask only for addresses it makes up (hostapd.conf "Multiple
   BSSID support"), which a radio with an odd address fails.

Glossary rows (proposed for `GLOSSARY.md`):

| Plain word | Expert term | One line |
|---|---|---|
| guest Wi-Fi | second BSS (multiple BSSID), guest SSID | a second network name on the same radio, in the guest bridge |
| survey | site survey, AP scan (`scan ap-force`) | the access point listens to the networks around, only when asked |
| transmit power | tx power, mBm | how loud the radio may send; capped within the channel's legal limit |
| fast handover | 802.11r fast BSS transition (FT-PSK) | moving between access points without the full login |
| RADIUS server | 802.1X authentication server | checks each person's login with Enterprise security |

Needs from others:

- **lan builder (home-network, address-pool):** make `br-guest` with 10.78.0.1/24 and its pool. Use
  `programs::hostapd::GUEST_BRIDGE` for the name (or move it to a programs file you own and point
  both guest constants there). The guest page counts the pool as there when NetworkManager's
  `table ip nm-shared-br-guest` is loaded or `wick-dnsmasq@br-guest.service` is active; if your pool
  shows itself another way, tell me (or add the fact to `guest_network/nftables.rs`). When a
  plan of yours brings `br-guest` up again, restart the access points in it afterwards, as
  `programs::nmcli::bring_up_bridge` does for `br-wick`: hostapd puts the guest interface into
  `br-guest` itself (`bridge=` in its guest block), and a re-made bridge loses it.
- **firewall builder (gatekeeper):** `br-guest` must be a guest connection in the gatekeeper's
  zones when it is on (the guest page already shows "needs gatekeeper" otherwise). I added one
  line to `programs/nft.rs` (`GUEST`, beside `DOORS`), purely additive.
- **Board (owner):** record `/sys/class/ieee80211/phy0/address_mask` and, once, a real
  `iw dev wlp3s0 scan dump` after a survey, to replace the synthetic `iw-wlp3s0-scan-dump.txt`.

Shared files touched, only by adding: `simulated.rs` (one recording), `fixtures/README.md` (one
row), the two layout files (words; new items "Virtual Interfaces", "WPS", "Site Survey" under
Status › Wireless), `parity.md` (wifi and guest rows), `programs/nft.rs` (one constant). The tabs
layout's own wifi rows "RADIUS" (now the enterprise section) and "WDS" (the radio's reason) were
changed, since they are this job's rows. Fixture added: `iw-wlp3s0-scan-dump.txt` (synthetic).
No new crate.

## 4. Gates, size, memory

`scripts/check.sh` (rustc 1.100.0): fmt, clippy `-D warnings`, tests (82 core, 863 router, 190
server), board build: all pass, exit 0. Supply chain: NOT CHECKED (cargo-deny and cargo-audit are
not installed here; no crate was added).

Board binary (`aarch64-unknown-linux-musl`, release, stripped): **6,734,376 bytes before**
(`a647d4d`) → **6,830,656 after**: +96,280 bytes, 169,344 left under the 7,000,000 budget. Where
it went (unstripped symbol diff against `a647d4d`): about +60 KB of code in `wireless_network`
(the page with the guest and survey cards +12 KB, the hostapd way's `see` +11 KB, the file
renderer +6 KB, serde for `Guest`, `Radius` and the new settings +7 KB), +3 KB in `programs::iw`,
and about +30 KB of text, half of it the manual chapter (17.0 KB → 31.0 KB). Already trimmed:
`powf` for the mW labels became a table (−7.5 KB of libm), the channel sort went (−3 KB). This is
a decision for the integration: six builders share about 266 KB of room, and this batch used
96 KB of it for eight rows.

Idle RSS (the release build on the host, simulated machine, port 8251, after loading the wireless
and guest pages): 10.4 MB; 10.8 MB after ten more wireless page loads (each reads `iw dev`, `iw
phy`, `ip -j addr`, the ruleset and the survey dump).
