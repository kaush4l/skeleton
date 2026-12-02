# Round 5: bits builder

Lane `bits`: five leftovers in job folders no lane held (road map, load balancing, traffic
shaping, drop-in, the secret fields). Branch `dev/b5-bits`, cut from `dev/firmware` `66a000e`,
with `dev/firmware` `d13cf98` merged. Nothing ran on the board: every test uses the board's
recordings or text in the programs' own shape.

| id | state | the test's name | commit | what changed |
|---|---|---|---|---|
| road map, `Seen::has` (b5-machine's need) | fixed | `a_road_typed_without_out_once_applied_plans_nothing_again` | `33110b5` | A road is compared as the owner typed it: `out` only when the owner gave one. A road typed without `out`, kept and in the kernel, plans nothing at the next look; removing it plans its removal; a road typed with another `out` is still a change. Seen failing first ("the kept road is planned again") |
| K-88 | fixed | `the_page_takes_the_kernels_word_for_a_link_that_is_down` | `87a7b94`, `edef9ba` | `programs::ip::Nexthop` gains `flags` (`#[serde(default)]`) and `link_down()`. The load balancing page names a shared uplink "link down" when the kernel flags that next hop `linkdown`, not when NetworkManager says "unavailable"/"disconnected". Seen failing first (kernel flags it, NetworkManager still "connected": the page said nothing). `UplinkNow::link_down` had no other reader and is gone; the field lives in `Seen` (`links_down`), not in `Hop`, so the wanted road still compares equal to the one read |
| K-89 | fixed | `an_overhead_left_at_0_is_the_line_types_usual_as_with_cake` | `9dd8a17` | The HTB way's size table uses the CAKE way's numbers (`cake_overhead`, `smallest_packet`, shared from `cake.rs`, where lesson 14 quotes them): 0 is Ethernet 38, ATM 48, PTM 30; `mpu` 84 on Ethernet, 0 otherwise; the owner's number stands. Seen failing first |
| DD-WRT `wlX_channel=0` (b5-wifi's need 2) | fixed | `a_channel_dd_wrt_chose_at_start_comes_across_as_chosen_at_start`, `a_channel_openwrt_chose_itself_comes_across_as_chosen_at_start` | `5278a09` | `0` comes across as `auto` ("chosen at start"). OpenWrt's `channel 'auto'` had the same stale "wick has no automatic channel" and is mended the same way (same folder). A 6 GHz radio's channel stays left out with its band. Both seen failing first |
| K-37, the jobs' side | not real | `a_secret_left_empty_keeps_the_one_it_has_and_shows_no_change` (server), `an_empty_guest_password_keeps_the_saved_one_and_is_no_change`, `an_empty_login_password_keeps_the_saved_one` | `e84d0d3` | Could not be made to fail: core already keeps every `Secret` field sent empty (`Field::check` drops it, `changed_fields` never shows a secret, the server's secret rows compare settings, which are unchanged). Tried: home password, RADIUS secret, uplink Wi-Fi password and hosting token through the lifecycle (applied and kept first, then sent empty beside another change: no row, the secret still in the settings, not on the plan's page); guest and PPPoE passwords in their ways' tests. No field line changed; the tests stay as pins. See P-1 |

## The plan lines that changed (K-89, on purpose)

HTB, an upload of 9000 kbit on the board's Ethernet-framed uplink, overhead left at 0:

- before: `tc qdisc replace dev wlx020000000a90 root handle 77: stab overhead 0 linklayer ethernet htb default 1`
- after: `tc qdisc replace dev wlx020000000a90 root handle 77: stab overhead 38 mpu 84 linklayer ethernet htb default 1`

ATM with 0: `stab overhead 0 linklayer atm` became `stab overhead 48 mpu 0 linklayer atm`; PTM
with 0: `stab overhead 0 linklayer ethernet` became `stab overhead 30 mpu 0 linklayer ethernet`.
The allowance (`ROOT_LIMITER`) gains `mpu ?`. No CAKE line changed.

## Sources (read for facts, in my own words)

- tc-stab(8), "OPTIONS" (man7.org): `overhead` is added to each packet's size and may be
  negative; `mpu` is the smallest size counted (for `linklayer ethernet` the table is built only
  with an `mpu` above 0; the overhead applies either way); `linklayer` is `ethernet`, `atm` or
  `adsl` (ATM). The numbers are tc-cake(8)'s keywords, as NET-28 chose them (b4-roads).
- ip-route(8), SYNOPSIS: a next hop's NHFLAGS (`onlink`, `pervasive`). iproute2's
  `ip/iproute.c`: `print_rta_multipath` prints each next hop as its own object and calls
  `print_rt_flags` on it, which writes a `flags` list (`dead`, `onlink`, `pervasive`, `offload`,
  `trap`, `notify`, `linkdown`, `unresolved`, …). The board's own recording has route-level
  `"flags":["linkdown"]` (`fixtures/board/ip4-route-all.json`).
- DD-WRT's `src/router/services/networking/wifi/mac80211.c` on the `mirror/dd-wrt` copy,
  2026-12-01 (D3 in `docs/dropin/dd-wrt.md`): `setupHostAP_generic_ath9k` reads
  `<prefix>_channel` with 0 when unset; at 0 DD-WRT picks a channel itself as the radio starts
  (`mac80211autochannel`, falling back to 2437 or 5500 MHz). Nothing copied. DD-WRT's wiki
  refused automated reading. The Broadcom family (`wl0_channel`) was not read in a source this
  round; its 0 is taken the same way, as the importer already did.

## Decisions to propose

- **P-1.** A `Secret` field always keeps what it has when sent empty (core does this already);
  `Field::empty_keeps()` is for the other kinds, the router name today. Either core sets
  `empty_keeps` for every `Secret` in `Field::new`, so the flag tells the truth everywhere, or
  its comment says it is for non-secret fields. One line in `core/src/field.rs`, not this lane's.

## Glossary rows added

None.

## Needs from others

- **steady (`server/src/lifecycle.rs`, `setting_changes`)**: a plan with problems has empty
  settings, so `secrets_changed` shows a kept secret as "(hidden) → (none)" (seen with the
  hosting token beside a refused change). Skip the secret rows when the proposal is not ready,
  or compare against the kept settings: `if !planned.proposal.is_ready() { return changed; }`
  before `changed.extend(secrets_changed(..))`.
- **lessons**: none; no quoted line changed (`cake_overhead` and `ETHERNET_OVERHEAD` stay in
  `cake.rs`).

## What networking and use should check again

- **Networking:** the HTB size table on an Ethernet-framed device counts from the packet with
  its 14-byte header already in, so 38 there can count up to 14 bytes more than the line does
  (it errs toward keeping the queue in the router; CAKE strips the header itself). If exactness
  is wanted, HTB's Ethernet number would be 24 on an Ethernet-framed device and 38 on `ppp0`.
  DD-WRT's own automatic channel may take a radar channel; wick's "chosen at start" never does.
- **Use:** the load balancing page's "link down" row now follows the kernel; the import page
  shows "chosen at start" for a DD-WRT or OpenWrt radio that picked its own channel.
- **Only the board can show:** a pulled cable flags the shared road's next hop `linkdown` and
  the page says so before NetworkManager catches up (NET-20's check, with K-88); a road typed
  without `out` staying quiet across Checks; the HTB queue taking `stab ... mpu 84`.

## Seen for other lanes or the architect

- The structure test's `KNOWN` rows: none deleted. `route_metric.rs` `see` grew to 113 with
  K-88's line (KNOWN allows 111), so the shared road's reading moved out whole into
  `read_shared_road` (`edef9ba`); `see` is 107 now. Its row could fall to 107 (structure's owner).

## The gate

`scripts/check.sh` exit 0 at `edef9ba`, the last code commit, after merging `dev/firmware`
`d13cf98`: fmt, clippy `-D warnings`, 2,232 tests passed, 0 failed, the structure test among them
(the first run failed on `see`'s length, mended as above); cargo-deny and cargo-audit not
installed, so not checked. The concept index was made again (`WICK_WRITE_DOCS=1`): no change.
Board binary (aarch64 musl, release, the gate's own flags): **8,549,416 bytes before**
(`66a000e`, built from an export in the scratch folder), **8,581,200 after** (+31,784; the after
includes the merged look and health rounds, so this lane's own share is smaller). Budget
12,000,000, aim 10,000,000.
