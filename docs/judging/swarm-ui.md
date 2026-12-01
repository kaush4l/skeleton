# Swarm: ui (concepts, options, metrics)

Member: ui. Worktree `wick-router-s3`, branch `dev/swarm-ui`, from `dev/firmware` at `af11ea6`.
Goal (the owner): "The UI showing all the concepts, their options and metrics."

## What was built

| Part | Where | What |
|---|---|---|
| Two node kinds | `core/src/node.rs` | `Node::Metrics { items }` (a job's numbers as a grid) and `Node::Fold { summary, children }` (a `<details>`, no script). `Metric::status()`: good, bad, not known, or plain. |
| Metrics card, options card | `core/src/screen.rs` | `metrics_card` ("Numbers now", anchor `page-metrics`). `options_card` / `options_table` ("Every option", anchor `page-options`, added to `SHARED_ANCHORS`): every field and parameter with key, plain label, what it does, expert term, value now with unit, default, what it may be (range, choices, length), basic or advanced; other ways' parameters too, marked "only when <way> does the job". Secrets: "secret, never shown". `job_screen` now adds the options card after the settings form. |
| Metrics through the concept | `packages/router/src/concept.rs` | `Concept::metrics()` through the `Held` interface, from the latest look (`looked` flag). Before the first look, or with no runnable way, every reading becomes `Unknown` with the reason. `Concept::page()` adds the metrics card after the job's facts, so the job page, place pages, MCP text and API all get it from the same look. `Concept::every_way_parameters()`. |
| Metrics for 24 jobs | `packages/router/src/jobs/*/mod.rs` | `Job::metrics` from each `Seen` (table below). Four `Seen` got a "was it read" flag so an unread source is not mistaken for zero: guest network `ruleset_read`, road map `read_v4`/`read_v6`, devices `neighbours_read`, admin access `listeners_read`. |
| Areas | `packages/router/src/registry.rs` | `registry::AREAS`: internet, home network, Wi-Fi, safety, names, speed, watching, the router itself. In the router package because the server keeps no job ids (CD-01, `boot::tests`). |
| Concepts page | `server/src/concepts.rs` (new) | `GET /concepts`: an intro with links to each area; per area, per job: plain and expert name, the issue it solves, its ways in one sentence (done here by / can move to / cannot run here), its numbers, a fold with the ways table (status, trade-off), a fold with all its options and every way's parameters, links to its page, its chapter (`/guide/<job>`) and its code files. Asks the machine nothing; `?read=all` looks every job first (one at a time, `Wick::look_first`, lifecycle not held). |
| Chapter pages | `server/src/pages.rs` | `GET /guide/<job>`: the job's manual chapter on its own page. |
| Menu | `server/src/html.rs` | "Concepts" in the top bar beside Guide, on every layout (a layout item may only name a job, so a JSON entry could not lead there). Default drawings for the two nodes, plus one CSS line (`dl.metrics` grid, `details.fold`). |
| MCP | `server/src/mcp.rs` | `look` returns `metrics`: `{id, plain, term, reading: {unit, value}, shown}`, words cleaned (D-09). The page text it returns has the "Numbers now" lines too. |
| Glossary | `GLOSSARY.md` (added rows) | concepts page (and area), number (metric), option. |

## Metrics per job

Keys, plain name (expert term), and the value on the simulated board (showcase) after `/concepts?read=all`.
Every key is unique in its job and named twice (test `registry::every_jobs_numbers_are_named_twice_and_keyed_once`).

| Job | Metrics |
|---|---|
| uplink | `uplink_connected` Connected (WAN link state): connected · `internet` The internet answers (connectivity check, HTTP 204): not known, the check is off · `uplink_addresses` Addresses on the uplink: 1 · `uplink_ipv6_addresses`: 0 · `other_uplinks` Other roads out: 0 · `lease_seconds` Address lent for (DHCP lease time): 3600 s · `uplink_signal` Signal from the network (RSSI, Wi-Fi uplink only): -63 dBm |
| home-network | `home_networks`: 1 · `home_networks_up`: 1 · `bridge_ports`: 1 · `bridge_ports_up`: 1 · `cables_plugged_in`: 0 · `home_vlans`: 0 · `home_room` Room for devices (usable hosts): 254 |
| guest-network | `guest_wall` (table inet wick_guest): off (good: asked off) · `guest_room`: no br-guest with an address · `guest_pool`: no · `guest_wifi`: 0 |
| ipv6 | `ipv6_home_addresses`: 0 · `ipv6_announcing` (RA): no · `ipv6_public_addresses`: 0 · `ipv6_road`: none · `ipv6_inbound_guarded`: no |
| tunnel | `tunnel_up`: up · `tunnel_peers`: 1 · `tunnel_addresses`: 2 · `tunnel_carries`: 0 (no handshake time in `Seen`) |
| address-pool | `leases_in_use`: 3 · `pool_size`: 245 · `pool_full` (lease occupancy): 1.2 % · `fixed_addresses`: 1 · `lease_seconds`: 3600 s · `other_pools`: 0 |
| hosting | `services_named`: 0 · `names_taken`: 0 · `doors_open`: 0 · `behind_another_router` (double NAT): yes · `private_roads_in`: 1 |
| road-map | `roads`: 39 · `roads_out` (default routes): 1 · `road_maps` (tables): 3 |
| road-rules | `rules_on_machine`: 13 · `rules_owned`: 0 · `road_maps_with_roads`: 3 · `roads_marked` (fwmark rules): 0 · `source_check` (rp_filter): loose |
| load-balancing | `possible_uplinks`: 3 · `uplinks_connected`: 1 · `uplinks_with_road`: 1 · `road_in_use` (active road): wlx020000000a90 |
| traffic-shaping | `uplink_queue` (root qdisc): noqueue · `shaping`: off · `upload_shaped_to` / `download_shaped_to` (bit/s): not shaped · `device_caps`: 0 · `kernel_parts_missing`: 0 (drops are not in `Seen`: `tc -s` is not read) |
| door-forwarding | `doors_table`: not needed, no doors · `doors_open`: 0 · `ipv6_doors_open`: 0 · `every_other_knock` (DMZ): nobody · `router_doors`: 7 |
| address-sharing | `sharing_tables` (NAT tables): 5 · `uplinks_now`: 1 · `home_networks_now`: 5 · `tcp_remembered_for` (conntrack TCP timeout): not known, not readable on the board |
| access-rules | `rules_table`: not needed, no rules · `access_rules`: 0 · `sites_kept`: 0 · `devices_heard`: 3 · `at_an_admin_door`: 1 · `clock_for_rules` (NTP): set |
| devices | `devices`: 3 · `devices_on_wifi`: 1 · `devices_on_cable`: 2 · `devices_private_address`: 1 · `devices_named`: 2 · `weakest_signal`: -46 dBm · `neighbours_elsewhere`: 2 |
| usage | `uplink_received`: 750.3 MB · `uplink_sent`: 76.3 MB · `devices_counted`: not counting (table not loaded) · `most_by_one_device`: none · `conversations` (conntrack): 4 · `conversation_table_full`: 0.0 % |
| diagnostics | `checks_fine`: 3 · `checks_to_watch`: 0 · `checks_failing`: 0 · `last_tool_run`: no tool run yet |
| health-checks | `checks_armed`: 0 · `checks_up` / `checks_down` / `checks_undecided`: not known before the first results · `slowest_last_answer` (ms): not known · `results_written`: not known |
| system | `uptime`: 75816 s · `busy` (load average 1/5/15): 4.65, 4.36, 4.32 · `tasks`: 775 · `memory_free` (MemAvailable): 10.1 GB · `memory_used`: 36.5 % · `log_problems` (priority err or worse): 1 · `clock_set`: set (disk and temperature are not in `Seen`) |
| time-server | `serving_time`: no · `clock_right`: not known (chrony could not tell) · `networks_served`: 0 |
| software | `fixes_waiting`: 7 · `security_fixes_waiting`: 4 · `security_by_itself`: yes · `sources_unchecked`: 0 |
| backup | `copies_kept`: 0 · `settings_files`: 0 · `settings_unreadable`: 0 · `restores_waiting`: 0 · `copies_sealed`: yes |
| schedules | `timetable_lines`: 0 · `lines_armed`: 0 · `next_start`: nothing armed ("<name> in N min" when armed) · `clock_for_schedules`: set |
| admin-access | `doors_listening`: 25 · `doors_on_uplink_side`: 8 · `remote_shell`: not installed · `pages_over_https`: auto |
| wireless-network, gatekeeper, blocklist, name-lookup | Not mine: the wifi and shield members add theirs. They show up on the concepts page, the job page and MCP the moment `Job::metrics` returns them. |

Not built because `Seen` does not hold them (no new looks were added): uplink rx/tx bytes (Usage has them), gateway reachability, tunnel handshake age, queue drops, disk, temperature.

## Pages

Simulated server on 127.0.0.1:8303 (`--machine simulated --dev`, settings in the scratchpad). A crawl from `/`, `/concepts`, `/concepts?read=all`, `/guide` and `/lifecycle`, following every local link, in each layout (cookie `wick_layout`): tabs 191 pages, sidebar 221, simple 212; **624 fetched, all 200**, each with one `<h1>` and no id twice. `/concepts` is about 220 KB and drew in 6 ms; `?read=all` (28 looks on the simulated machine) in 130 ms. MCP `look` on address-pool returned the six metrics with units. Screenshots: desktop and phone (390 px), no sideways scroll.

## Tests (added)

- core: `a_fold_is_searched_like_a_column_and_metrics_name_themselves`, `a_metric_says_good_bad_or_not_known`, `every_option_is_listed_with_its_unit_default_range_and_help`, `a_job_page_has_its_options_card_and_a_link_to_it`.
- concept: `metrics_come_from_the_latest_look_and_are_unknown_before_it`, `a_job_no_way_can_do_here_measures_nothing_it_could_not_read`, `every_ways_parameters_are_listed_way_by_way`.
- registry: `every_jobs_numbers_are_named_twice_and_keyed_once`, `every_built_job_is_in_exactly_one_area`.
- each of the 24 jobs: `its_numbers_come_from_the_recorded_board` (`simulated::on_the_board`) and one "unread source is not known" test.
- server: `every_registered_job_is_on_the_page_with_all_its_options` (every field key, every About parameter, every way's parameter, every metric), `a_job_no_area_names_is_still_listed`, `numbers_not_read_yet_say_so_and_the_page_offers_to_read_them`, `the_page_is_accessible_in_every_layout` (one h1, unique ids, links to page, chapter and code, no script), `metrics_and_folds_draw_as_plain_html`, `a_metrics_words_reach_an_agent_cleaned`.

## Decisions to propose

1. A job's numbers are drawn by the concept (`Concept::page`), from the same look as its facts: never a look of their own.
2. Before a job's first look, or when no way can run, the concept turns every reading into `Unknown` with the reason (BD-05 at the concept level, not per job).
3. The concepts page asks the machine nothing; `?read=all` reads every job on request.
4. The areas live in the registry (`registry::AREAS`), not the server; a new job must be placed (test), and until then it is listed under "Not sorted yet".
5. Pages that are not a job (Concepts, Guide, Status, How a change happens) live in the top bar, the same on every layout; a layout item still names only a job.

## Needs from others

- **UX builder** (`server/src/html.rs`): style `dl.metrics` (`.metric` with `ok`, `problem`, `warning` = not known, `neutral`; `dt small` is the expert term, `dd` the value), `details.fold` (job page "Every option" and the concepts page's folds), and the "Concepts" link in the top bar. I added one plain CSS line to `RULES`; replace it freely. On the concepts page each job is a card inside its area's card.
- **wifi, shield**: `Job::metrics` for wireless-network, blocklist, gatekeeper, name-lookup. Keys lower case with `_`, both names filled (the registry test checks), `Unknown` with the reason for what could not be read.
- **monitor (s9)**: worth watching for drops and changes: `uplink_connected`, `internet`, `uplink_signal`, `road_in_use` (a change is a failover), `uplinks_with_road`, `tunnel_up`, `home_networks_up`, `bridge_ports_up`, `devices`, `devices_on_wifi`, `weakest_signal`, `pool_full`, `checks_down`, `slowest_last_answer` (ms), `conversation_table_full`, `memory_used`, `uplink_received` / `uplink_sent` (counters: rates between samples).
- **lead** (`core/src/metric.rs`): `Reading::Seconds` reads "75816 s" for an uptime; a duration in days, hours and minutes would read better on the cards.
- **engineer** (manual): `/guide/<job>` now serves each job's chapter on its own page; a concept index can link there.

## Files outside my list, touched only where the new node kinds force it

`server/src/text.rs` (two match arms for the new nodes; one existing arm gained `Node::Metrics`), `server/src/html.rs` (the two arms, one CSS line, the top-bar link), `server/src/main.rs` (`mod concepts;` and its routes, two added lines). Shared files changed by adding only: `registry.rs`, `simulated.rs`, `GLOSSARY.md`.

## Gates

- `scripts/check.sh`: exit 0 on the last commit. fmt and clippy `-D warnings` clean; tests: core 102, router 1190, wickd 249, all passed. Supply chain: not checked (cargo-deny and cargo-audit are not installed; check.sh says so).
- Board binary (aarch64 musl, release): **7,050,320 bytes** after, from about 6.95 MB at `af11ea6` (about +100 KB), budget 8,000,000.
- Memory (release build on the Mac, simulated machine; the board's number will differ): 10.1 MB idle after start; 16.9 MB after opening every job page once; 17.4 MB after `/concepts?read=all` three times (the concepts page adds about 0.5 MB); 18.5 MB after the whole 624-page crawl, steady. Budget 20 MB idle.
