# Batch 5 (parity): firewall builder

Builder: firewall (netfilter/nftables and Linux policy routing). Worktree `wick-router-p4`, branch
`dev/parity-4`, from `a647d4d`. Every change is in code and tests on the simulated machine;
nothing ran on the board. Owned: `jobs/{gatekeeper,address_sharing,road_rules,load_balancing,
access_rules,blocklist}/`, `firewall.rs` (mark constants unchanged), `programs/nft.rs`, their
manual pages.

## 1. Checklist rows

Marks as in `docs/judging/round2-networking.md` Part B.2. "Before" is the judge's mark (or the
round-2 re-count in `docs/parity.md` 3.3 where it moved).

| # | Feature | Before → after | Where | Tests |
|---|---|---|---|---|
| 33 | Forward rules by host, port, protocol | missing → **built** | `gatekeeper/rules.rs` (`ForwardRule`, `Endpoint`, `Traffic`, `check_lists`), `gatekeeper/nftables.rs` (`forward_rule`, `end_words`, `pairs`); field "Rules for traffic passing through" | `gatekeeper::nftables::tests::owners_rules_come_after_the_shields_before_the_zones_and_never_let_the_uplink_in`, `gatekeeper::rules::tests::every_kind_of_line_reads_back_as_written`, `badly_written_lines_say_what_is_wrong` |
| 35 | Logging of drops | missing → **built** | `limit rate N/minute log prefix "wick-drop <tag>: "` before the uplink's last word (input), at the end of forward, before each owner's drop/reject; `programs/nft.rs` (`READ_DROP_LOG`, `drop_log`, `drops`, `Dropped`); "Turned away lately" card (`gatekeeper/mod.rs` `log_card`); parameters `logged_drops_per_minute`, `log_lines_read`; synthetic fixture `journalctl-kernel-drops.txt` | `nft::tests::logged_drops_are_read_from_the_kernels_journal_lines_and_others_skipped`, `gatekeeper::nftables::tests::logging_writes_a_rate_limited_line_before_the_uplinks_last_word_and_the_page_shows_the_journal`, `an_unreadable_journal_or_ruleset_is_said_as_not_known` |
| 36 | IP sets, country blocking | designed only → **built** | address lists (typed) and downloaded lists from an `https://` address the owner names (`ListUrl`, `Feed`, `read_download`: one address or network per line, one bad line refuses the list); interval sets `list_<name>_v4/_v6` (`auto-merge`); "Lists to turn away" dropped both ways through the uplink before replies; a list holding the router's own networks or an admin visitor is refused; download = its own low-impact plan (`curl --disable --proto =https --tlsv1.2 --fail ... --max-filesize --max-time --output /var/lib/wick-gatekeeper/<name>.download`), used only by the next plan; parameters `most_list_addresses`, `largest_list_download_kib`, `list_download_seconds` | `gatekeeper::nftables::tests::address_lists_are_interval_sets_turned_away_both_ways_before_replies`, `a_downloaded_list_is_fetched_by_a_plan_of_its_own_then_checked_line_by_line_before_use`, `gatekeeper::rules::tests::a_list_address_is_https_with_a_host_name_and_a_plain_path`, `a_download_is_read_strictly_and_one_bad_line_refuses_it` |
| 38 | Anti-spoofing (BCP 38) | partial (re-count: built for home and guest) → **built** for every inside zone: the owner's zones get the `fib saddr . iif oif missing drop` check too | `gatekeeper/nftables.rs` `prerouting` | `a_zone_of_the_owners_behaves_like_guests_and_never_reaches_the_admin_doors` |
| 44 | 1:1 NAT and SNAT | designed only → **built** (wick-table way) | `address_sharing/mod.rs` (`Rewrite`, `OneToOne`, `check_rewrites`, `rewrites_card`), `address_sharing/wick_table.rs` (`dstnat` chain, `snat ip to` before the masquerade); the plan and page say every door of a one-to-one device is open; NetworkManager's way refuses them | `address_sharing::wick_table::tests::rewriting_rules_and_one_to_one_come_before_the_masquerade_and_say_every_door_is_open`, `address_sharing::tests::rewriting_lines_read_back_as_written_and_bad_ones_say_why`, `a_one_to_one_address_must_be_a_home_device_and_its_outside_address_not_a_home_one` |
| 55 | VPN client with policy routing and kill switch | partial → **built** on wick's side: the tunnel job's WireGuard peer with an endpoint is the client; a gatekeeper road (`tv 10.77.0.50 any - road 1 only wg0`) marks it; a road rule `10010 mark road 1 use 100 else block` routes it; two kill switches (routing: `unreachable`; firewall: `meta mark & 0x07000000 == 0x01000000 oifname != "wg0" drop`, before replies). Recipe in `docs/manual/road-rules.md` | `a_road_mark_is_set_before_routing_in_wicks_bits_only_and_never_for_home`, `road_rules::iproute2_rules::tests::a_road_rule_by_mark_is_one_kernel_rule_with_wicks_mask` |
| 77 | Routing by port or protocol (fwmark) | designed only → **built** (O17) | chain `marks`, `type filter hook prerouting priority mangle; policy accept`, in `wick_gatekeeper`: `meta mark set meta mark & 0xf8ffffff \| RoadMark::value()`, only from inside connections, never for the router's own networks (`ip daddr != {inside}`); road rules `mark road N` → `fwmark RoadMark::with_mask()`; the road rules page names the mark and the roads the gatekeeper marks now (from the running `marks` chain's reasons) | `every_base_chain_has_the_hook_priority_and_policy_the_design_says`, `road_rules::tests::a_road_mark_reads_as_mark_road_and_goes_to_the_kernel_with_wicks_mask` |
| 78 | Multi-WAN failover | partial → **partial** (everything up to O19): traffic by kind on one uplink = a gatekeeper road plus `mark road N use <uplink table>` (the page names each uplink's table); the page says the plan that takes a dead uplink out is ready. Not done: taking it out without the owner (O19, the owner's decision); IPv6 route costs (left out to keep binary bytes, see 4) | `load_balancing/mod.rs` `uplink_table`, `page` | `load_balancing::tests::unread_device_lists_routes_and_health_results_are_not_known_never_none` |
| 108 | Per-device internet hours | partial (re-count: built) → **built**: the file records the offset its windows were written for (`# windows for offset +0100`); after a daylight-saving change the page says "an hour off" and the plan to put them right is ready. The kernel has no local-time clock (`nft_meta_hour` is UTC), so moving them stays the owner's Apply | `access_rules/nftables.rs` `written_for`, `offset_word`; `access_rules/mod.rs` page | `access_rules::nftables::tests::after_daylight_saving_the_page_says_the_windows_are_an_hour_off` |
| 109 | Per-device website blocking | designed only → **built** (O18) | "Sites kept from one device": two `flags timeout` sets per line in `wick_access` (`site_<name>_v4/_v6`, timeout parameter `site_address_seconds`, a day), `ether saddr <MAC> ip daddr @site_... reject`, and this job's own drop-in `/etc/NetworkManager/dnsmasq-shared.d/wick-access.conf` with `nftset=/<site>/.../4#inet#wick_access#site_<name>_v4,6#inet#wick_access#site_<name>_v6` (dnsmasq 2.90 on the board lists nftset); the table loads before the drop-in is written; writing it restarts the home network (high). Limits on the page and in the guide: encrypted DNS on the device, shared CDN addresses, only after a lookup (and after a reload, which empties the sets) | `access_rules::nftables::tests::sites_for_one_device_are_sets_dnsmasq_fills_and_a_reject_for_that_device_only`, `access_rules::tests::a_sites_line_reads_back_and_bad_ones_say_why` |

Gatekeeper rules other builders asked for:

| What | Where | Tests |
|---|---|---|
| IPv6 pinhole accept: `ct mark & 0x08000000 == 0x08000000 accept` in `forward`, after `ct status dnat accept`, after the unique-local and impossible-source drops (`firewall::PINHOLE_MARK`) | `gatekeeper/nftables.rs` `forward` | `ipv6_doors_door_forwarding_opened_pass_by_their_connection_mark` |
| Zones for VLAN and extra networks: "Other zones", by interface name, each named by the owner and behaving like home (router services but never the admin doors, uplink, tunnel) or guests (DHCP, DNS, ICMP; uplink only); in no other zone; no bridge port, loopback or `wg*`; forward rules and roads name them | `gatekeeper/rules.rs` `NamedZone`, `gatekeeper/mod.rs` `zone_of`, `zone_members`, `admin_allowed`, `check_zones` | `a_zone_of_the_owners_behaves_like_guests_and_never_reaches_the_admin_doors` |

Chain hooks and priorities are proved by `every_base_chain_has_the_hook_priority_and_policy_the_design_says`
(input/forward at filter 0 policy drop; prerouting at filter 0 and marks at mangle -150, both
policy accept, which only ever drop or mark). The lock-out check still keeps the owner in: forward
rules, roads and lists never touch input's admin rule; an owner's home-like zone never reaches the
admin doors (`router_takes` asks `admin_allowed`, which now names the home list itself); a list to
turn away that holds the address of someone talking to an admin door is refused.

## 2. Findings

| ID | Status | Where | Tests |
|---|---|---|---|
| BD-05 (address sharing concluded "nobody shares" from an unread ruleset) | **Fixed**, and the same pattern removed from every job I own: address sharing ("not known", NetworkManager's way refuses to plan, wick-table names unread routes); gatekeeper (unread rules: "whether its rules are loaded is not known", live rules "not known"; unread routes, connections, or NetworkManager's list with a WireGuard tunnel listed: nothing planned); road rules (unread rule list refuses every plan: it could add a rule twice; "has no roads" only when routes were read; unread marks "not known"); load balancing (unread device list, routes, health results); access rules (unread clock refuses windows instead of writing UTC; unread neighbours, sockets, rules "not known"); blocklist (unread own files "not known", never "off", and nothing planned; unread download "not known", never "not fetched") | the six jobs | `address_sharing::nm_shared::tests::with_the_rules_unreadable_the_page_says_not_known_and_nothing_is_planned`, `address_sharing::tests::rules_that_could_not_be_read_give_not_known_never_nobody_shares`, `gatekeeper::nftables::tests::an_unreadable_journal_or_ruleset_is_said_as_not_known`, `with_the_routes_unreadable_nothing_is_planned`, `road_rules::iproute2_rules::tests::with_the_rule_lists_unreadable_the_page_says_not_known_and_nothing_is_planned`, `load_balancing::tests::unread_device_lists_routes_and_health_results_are_not_known_never_none`, `access_rules::tests::an_unread_clock_refuses_time_windows_and_unread_lists_say_not_known`, `blocklist::dnsmasq_hosts::tests::an_unreadable_blocklist_file_is_not_known_never_off_and_nothing_is_planned` |
| NW-11 (road rules read `rp_filter` from `conf/all` only) | Not fixed (time and bytes); still open in `road_rules/iproute2_rules.rs` | | |
| NW-10 / O19 | Left to the owner, as decided; everything before it is built (row 78) | | |

## 3. Decisions to record (proposed), glossary rows, needs from others

### Decisions

| Title | Decision | Why |
|---|---|---|
| No conclusion from an unread source (BD-05) | A page never states a fact drawn from a source it could not read: it says "not known" and why; a plan that would be built from it is refused. A missing file (`NoSuchFile`) is a fact; a failed read is not. | BD-05; one wrong "nobody shares" sentence |
| Road marks (closes O17) | The gatekeeper's `marks` chain (`prerouting`, priority `mangle`, policy accept) sets only `ROAD_MARK_MASK` bits with `meta mark set meta mark & 0xf8ffffff \| <road>`, only on traffic from inside connections, never for the router's own networks; road rules match `mark road N` as `fwmark RoadMark::with_mask()`. A road may carry one kill switch ("only <connection>": drop in forward before replies). Stateless: every packet of a flow is matched again, no `ct mark` save/restore. | O17 design; Tailscale's bits stay untouched; a device on another road still reaches home |
| Sites for one device (closes O18) | The access rules job writes its own dnsmasq drop-in (`wick-access.conf`), not name lookup's or the blocklist's: the sites are its settings and no job reads another's (A23, A33). Sets forget after a parameter (a day). | A23/A33; one file per job in `dnsmasq-shared.d` |
| One owner of the way in | A forward rule may never accept from the uplink (or `any`); an accept whose from is not a zone is held to the inside connections. Doors in, IPv4 and IPv6 pinholes, are door forwarding's. | no second, unchecked way in |
| Owner zones | Extra zones are by interface name, named by the owner, behaving like home or guests; a home-like owner zone never reaches the admin doors (only "Home connections" do). | VLANs and extra networks without weakening A40 |
| Downloaded address lists | Only from an `https://` address the owner names (no built-in country source), fetched by a low-impact plan into `/var/lib/wick-gatekeeper/<name>.download`, used only after the next plan has read every line (strict: one bad line refuses the list); `--proto =https` also on redirects; size and time caps are parameters. | D-11; "never make up a country list" |
| Lines kept as written | List settings of the owner's (zones, rules, roads, address lists, downloaded lists, sites, rewriting rules, one-to-one) are stored as the line the owner wrote and read back through the same parser (`try_from = "String"`). | one parser for the form and a hand-edited file; about 30 KB less binary than struct serde |
| Logged drops | `log prefix "wick-drop <tag>: "` behind a `limit rate`, read back from `journalctl -k -o json` (kernel lines, this boot); unreadable journal: "not known". | row 35; the journal rotates, so no disk fill |

### Glossary rows (proposed)

| Plain word | Expert term | Meaning |
|---|---|---|
| **road mark** | firewall mark (`meta mark`, `ip rule fwmark`) in wick's bits `0x07000000` | A road number 1 to 7 the gatekeeper puts on traffic by its kind; a road rule picks its road map. |
| **roads by port or protocol** | fwmark-based policy routing (pbr, mwan3 rules) | The gatekeeper's list that marks traffic for a road, with an optional kill switch. |
| **rules for traffic passing through** | forward (traffic) rules | Small accept, drop or reject rules on top of the zones, by zone, address or list, protocol and door. |
| **other zones** | named firewall zones by interface | Zones the owner adds (VLAN bridges), behaving like home or guests. |
| **address list** | named set (nftables interval set, LuCI IP Sets) | Addresses and networks by name, typed or downloaded. |
| **downloaded address list** | IP feed (banIP model) | An address list fetched from an HTTPS address the owner names, checked line by line. |
| **lists to turn away** | blocklisted sets, dropped both ways | Lists whose addresses the router never talks to through the uplink. |
| **turned away lately** | logged drops (kernel `nf_log` lines) | The newest packets the rules turned away, from the journal. |
| **sites kept from one device** | per-device DNS-based blocking (dnsmasq `nftset`) | Sites whose looked-up addresses one device may not reach. |
| **rewriting rule** | static SNAT | A home network's traffic leaves with an outside address the owner names. |
| **one-to-one address** | 1:1 NAT | An outside address that belongs to one home device, both ways. |
| **not known** | unread source | What a page says instead of a conclusion when it could not read the source (BD-05). |

### Needs from others

| Who / file | What | Why |
|---|---|---|
| uplink builder (door forwarding, IPv6 pinholes) | Set `ct mark set ct mark \| 0x08000000` (`firewall::PINHOLE_MARK`) on an allowed pinhole's first packet in a chain whose priority is below filter (0), e.g. `forward priority mangle` or `prerouting`; the gatekeeper's accept is in `forward` at filter. An accept in your table does not pass the gatekeeper's drop policy; only the mark does. | the agreed pinhole contract |
| lan builder (VLAN bridges, `br-guest`) | New networks are zoned by interface name in the gatekeeper ("Other zones": `iot guest br-iot`, or Home/Guest connections). A link or `Action::suggest("gatekeeper", "zones", "<name> guest <bridge>")` from your page would help the owner. A connection in no zone stays turned away (B-10). | zones by interface name |
| integrator | `server/systemd/wick-helper.service`: `/var/lib/wick-gatekeeper` added to `mkdir -p` and `ReadWritePaths=` (two long lines; merge by adding the path). | downloaded lists |
| integrator | `docs/architecture.md`: close O17 and O18 with the decisions above; record "no conclusion from an unread source"; `GLOSSARY.md`: the rows above. | I may not edit them |
| names builder | Nothing required. If name lookup also writes `nftset=` lines, it uses its own drop-in and its own sets; the access rules' sets are `inet wick_access site_*`. | one file per job |
| owner | O19 (dead upstream out without the owner) stays the owner's decision. | as decided 2026-12-01 |

## 4. Gates, size, memory

Run on macOS (Apple Silicon), 2026-12-01, at the last commit on `dev/parity-4`:

| Gate | Result |
|---|---|
| `scripts/check.sh` 0. compiler | rustc 1.100.0 |
| 1. `cargo fmt --all --check` | pass |
| 2. `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| 3. `cargo test --workspace --locked` | pass: core 82, router package 871 (846 at the start), wickd 190 |
| 4. board binary, `aarch64-unknown-linux-musl` | pass: **6,904,528 bytes** (6,734,376 at `a647d4d`; **+170,152**; budget 7,000,000) |
| 5. supply chain | NOT CHECKED here (cargo-deny and cargo-audit not installed; CI requires them) |

New crates: none.

**Size.** Of the +170 KB, about 118 KB is code (from an unstripped build's symbol table,
compared with `a647d4d`'s: the gatekeeper's `check` 11 KB, `body` 9 KB, its `see` and `page`
8 KB each, the six forms and proposals, the line parsers) and about 50 KB text (the manual
chapters, which are built into the program, and the pages' sentences). Keeping the owner's lines
as text in the settings files instead of struct serde saved about 30 KB. This leaves about 95 KB
of the budget for the other five builders, which is likely not enough: the integrator should
expect to raise `BOARD_BINARY_MOST` with the batch, as a decision (`scripts/check.sh`). Not
done to save bytes: IPv6 route costs in load balancing (row 78), NW-11.

**Memory** (release, macOS, `--machine simulated --dev`, 127.0.0.1:8254, settings in the
scratchpad): 12.1 MB resident after start and one page; 14.2 MB after all 27 job pages (all 200).
Budget 20 MB. The server was stopped by its PID. Shared files changed only by adding:
`simulated.rs` (one recording), `fixtures/README.md` (one row), the three layouts (four entries:
tabs "Firewall: Log Management", "WAN Access: Website Blocking by URL Address (one device)";
sidebar "Firewall › Logged drops (kernel log)", "Policy Routing › Rules by port or protocol
(marks)"), `parity.md` (my jobs' lines and a batch-5 paragraph), `server/systemd/wick-helper.service`
(one path in two lines).

### What only the board can prove

- That nft 1.0.9 takes `meta mark set meta mark & 0xf8ffffff | 0x02000000`, `ct mark &
  0x08000000 == 0x08000000`, interval sets with `auto-merge`, timeout sets, and `log prefix`
  behind `limit rate` (every load runs `nft -c` first, so a refusal stops the plan safely).
- That NetworkManager's dnsmasq keeps `CAP_NET_ADMIN` with `nftset=` lines and fills
  `inet wick_access` sets; that the shared dnsmasq reads `wick-access.conf`.
- That `journalctl -k` is readable by the `wick` user (group `systemd-journal` or `adm`).
- That a road mark set at prerouting/mangle is seen by `ip rule fwmark` with `rp_filter` 2.
