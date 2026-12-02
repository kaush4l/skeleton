# Round 6: wifi builder, a small lane

Lane: NET-31 (the wireless network job) and NET-32 (the OpenWrt reader). Branch `dev/b6-wifi`,
cut from `dev/firmware` `5afaa81`, with `dev/firmware` `3c74d92` merged. Nothing ran on the
board.

| id | state | the test's name | commit | what changed |
|---|---|---|---|---|
| NET-31 | fixed | `a_channel_chosen_at_start_on_the_other_band_is_one_plan` (seen failing: "Channel 149 is not a 2.4 GHz channel here") | `63c1c4f` | With "Chosen at start", the kept number is only a fallback. On another band it becomes that band's first channel that every country allows (1 or 36), in `take_changes`, so band 2.4, width 20 and auto make one plan. The plan writes `hw_mode=g` and `channel=acs_survey`, has no `[HT40` pair, and no problem names 149. The manual's Channel section says so |
| NET-32 | fixed | `a_range_door_to_other_inside_numbers_is_left_out_and_one_to_the_same_comes_across` (seen failing: the door came across as 8000-8010) | `f87b337` | A redirect from a range to a different `dest_port` range is left out, because wick's range doors keep the same numbers inside. The reason names `dest_port`. A range to the same numbers still comes across. `docs/dropin/openwrt.md` says so |

## Decisions to propose

- **P-1.** With the channel chosen at start, the kept number always belongs to the band in use.
  It is moved there by itself and is never refused; it is only what the page shows before the
  radio has chosen.

## Needs from others

None.

## Seen for others

- `dropin/openwrt.rs` `door`: a `dest_port` that cannot be read is treated as absent. A range
  door with such a `dest_port` comes across with the outside numbers. OpenWrt itself would
  refuse that rule, so this was left as it is.

## The gate

`scripts/check.sh` on this branch (with `dev/firmware` `3c74d92` merged) exited 0.
- Checks: fmt, clippy `-D warnings`, no local paths, no merge leftovers.
- Tests: core 147, router 1,566 (1 ignored), concepts and course 19, router's others 2 + 1,
  wickd 540 and its others 2: 2,277 in all.
- The soak: 0 broken, p99 43.4 and 45.4 ms.
- Supply chain NOT CHECKED: cargo-deny and cargo-audit are not installed.

Board binary: **8,736,040 bytes after**. The "before" binary was not built: the disk is short,
and this lane has one build folder. These changes add a few dozen lines of code and two
sentences. Budget 12,000,000; under the 10,000,000 note.
