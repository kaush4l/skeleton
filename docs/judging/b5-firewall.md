# Wave 5: firewall builder, second round

Lane: firewall. Worktree `wick-router-s7`, branch `dev/b5-firewall`, from `dev/firmware` `a31cf96`;
`dev/firmware` `454ab73` (steady's part 2a) merged in before the gate. Files: `firewall.rs`;
`jobs/gatekeeper/`, `jobs/address_sharing/`, `jobs/road_map/`, `jobs/usage/`; their chapters;
one line in `jobs/hosting/` (rule 3); the lesson `docs/learn/09-sharing-one-address.md` (a quoted
line changed, quoted again); added lines in `GLOSSARY.md`; the concept index made again.

Every test below was seen failing first, against the code as it was (K-50's and NET-30's page
test with the field added and nothing reading it). Then each passed, with every other test.
Nothing ran on the board, and the simulated server was not started: every change is a plan's
text or a page, and the tests drive each job as the server does.

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| NET-24 | fixed | `gatekeeper::nftables::tests::a_network_behind_a_home_device_that_a_road_names_may_go_out_and_no_other_source_may`; `address_sharing::wick_table::tests::a_network_behind_a_home_device_that_a_road_names_is_shared_and_no_other_source_is`, `…::a_shared_connection_without_an_ipv4_network_has_nobody_to_share_for`; `road_map::iproute2::tests::a_road_behind_a_home_device_says_what_else_must_change_for_the_internet` | `2962b00` | the owner's roads through a home connection name the networks behind a home device; the gatekeeper lets them out, wick's sharing table shares them, the road's step says what else must change |
| NET-27 | fixed | `gatekeeper::nftables::tests::the_syn_flood_limit_counts_each_sender_on_its_own` (IPv6 key) | `7e79971` | the IPv6 SYN meter is keyed on the /64 |
| K-50 | fixed | `gatekeeper::nftables::tests::a_set_written_after_a_chain_is_not_read_as_the_chains_own` | `7e79971` | `chains_in` ends a chain at a `set` or `map` block |
| K-78 | fixed | `firewall::tests::the_words_for_a_door_you_opened_are_written_only_here` | `6758024` | `firewall::OPENED_DOOR`; the gatekeeper writes it, hosting reads it |
| NET-30 | fixed | `usage::nft_counters::tests::a_silent_ipv6_address_is_forgotten_so_the_sets_never_fill_with_old_ones`, `…::a_full_set_is_said_on_the_page` | `d98e02f` | IPv6 counting sets get `flags dynamic, timeout; timeout 24h;` (a parameter); a full set shows a badge |

### NET-24: the rule chosen, and why

**A network behind a home device is inside only because the owner said so on the Road map.**
`firewall::networks_behind` reads it from the machine (A23: never the road map's settings): a
route with `proto static` (what the road map writes, and what its adoption takes as the owner's),
in the main table, unicast, out through one of the connections asked about, and no wider than a
/8 (IPv6 /16; wider is a road to the internet, as the road map counts it). A route the kernel,
DHCP or a VPN made never counts, nor one in another table, nor one through the uplink.

- **Gatekeeper.** Those networks behind a home connection join the home's own networks in the
  BCP 38 forward rule, in the uplink's "never from the internet" IPv6 list, and in the inside
  networks the road marks leave alone. **A source no road names is still dropped**: the test's
  machine also holds a DHCP-made road (`192.168.60.0/24`), `0.0.0.0/1`, a road in table 100 and
  one through the uplink, and the rule is exactly
  `ip saddr != { 10.77.0.0/24, 192.168.50.0/24 } drop`. The ticket's other fix, "the fib check
  alone", was not taken: it accepts any source a route through home exists for, whoever made
  the route. A86 is untouched: nothing new is accepted from the uplink.
- **Address sharing, wick's table.** The masquerade names its sources: each shared connection's
  own IPv4 network and the networks behind it, never any source from the connection (before, a
  spoofed source was shared whenever the gatekeeper was off). A shared connection with no IPv4
  network is a problem with what to do.
- **Address sharing, NetworkManager's shared mode** (the board's way) cannot change: its own
  table masquerades `ip saddr 10.77.0.0/24` only and rejects every other source from br-wick
  (`nm-shared-br-wick` `filter_forward`, in the recorded ruleset). The road's step says so.
- **Road map.** A road in the main table, not to the internet, through a connection no road to
  the internet leaves by (its own, or the one whose network holds its next router), gets a
  notice: plan Gatekeeper and Address sharing again; NetworkManager's shared mode turns the
  network away; the far device must route it back. An IPv6 road's notice names the gatekeeper
  only (IPv6 is not shared).

### Plan lines that changed, before and after

No recording in `packages/router/fixtures/` changed. Plans' text, on the recorded board:

| where | before | after |
|---|---|---|
| gatekeeper `forward` | `iifname "br-wick" oifname "wlx020000000a90" ip saddr != 10.77.0.0/24 drop comment "home devices may send to the internet only from a home address (BCP 38, RFC 6092 REC-5)"` | `… ip saddr != 10.77.0.0/24 drop comment "home devices send out only from a home address or a network a road names behind one (BCP 38, RFC 6092 REC-5)"`; with a road: `ip saddr != { 10.77.0.0/24, 192.168.50.0/24 }` |
| gatekeeper `forward`, IPv6 (when the home has a public prefix) | `… ip6 saddr != <prefix> drop comment "home devices may send IPv6 to the internet only from the home's own prefix (RFC 6092 REC-5)"` | `… comment "home devices send IPv6 out only from the home's prefix or a network a road names behind one (RFC 6092 REC-5)"`, the road's IPv6 network in the set |
| gatekeeper `input` (NET-27) | `… update @syn_senders_v6 { ip6 saddr limit rate over 25/second burst 50 packets } drop` | `… update @syn_senders_v6 { ip6 saddr and ffff:ffff:ffff:ffff:: limit rate over 25/second burst 50 packets } drop` |
| `wick_nat` `srcnat` | `meta nfproto ipv4 iifname "br-wick" oifname "wlx020000000a90" masquerade` | `meta nfproto ipv4 iifname "br-wick" oifname "wlx020000000a90" ip saddr 10.77.0.0/24 masquerade` |
| `wick_usage` sets `sent6`, `got6` (NET-30) | `type ipv6_addr; size 1024; flags dynamic;` | `type ipv6_addr; size 1024; flags dynamic, timeout; timeout 24h;` |
| road map step | no notice | for `192.168.50.0/24 via 10.77.0.20`: "192.168.50.0/24 is a network behind a device on br-wick. …" |

A running gatekeeper shows drift until it is applied again: two rule comments changed.

### Sources followed

- NET-24: BCP 38 (RFC 2827) and RFC 3704 section 2 (ingress filtering accepts what the router
  routes through that interface: here, only what the owner routed); RFC 1812 (static routes).
- NET-27: RFC 4291 section 2.5.1 (64-bit interface identifiers), RFC 7421 (the /64 boundary),
  RFC 8981 (temporary addresses rotate inside the /64), RFC 6177 (a site gets a /48 or /56);
  nft(8) binary operations as a set statement's key (`and`), the nftables wiki's "Meters". The
  brief names RFC 6092: I found no rate-limit key in it and did not cite it for this.
- NET-30: nft(8), "Sets": `flags timeout`, `timeout`, `size`; "Set statement": `update`
  refreshes an element's timeout. A full dynamic set: `update` cannot add the element, the
  rest of that rule is skipped, the packet goes on (the chain is `policy accept`). The owner
  sees a "full" badge on Usage naming the set ("addresses that sent (IPv4)" and so on) and
  the size, and the advice to raise "Most device addresses counted".

`nft` is not on this Mac, so `nft -c -f` did not run here; the plan runs it on the board before
any load.

## Moved names (rule 3)

- `packages/router/src/jobs/hosting/nm_dnsmasq_curl.rs:137` (shield lane's folder):
  `const ROUTER_DOOR: &str = "a door you opened";` became
  `const ROUTER_DOOR: &str = crate::firewall::OPENED_DOOR;`. Nothing else there.
- `docs/learn/09-sharing-one-address.md`: the quoted Rust line of the masquerade and the
  expected plan line, quoted again (BUILDER-RULES: a changed quoted line is quoted again).

## Decisions to propose

- **P-1.** A network behind a home device is inside only by an owner's road: `proto static`,
  main table, out through a home connection, no wider than a /8 (IPv6 /16). Jobs that need
  "which sources are inside" ask `firewall::networks_behind`; the fib check alone is never the
  BCP 38 rule.
- **P-2.** A masquerade names its sources (each shared network's own and the networks behind
  it), never every source from a connection. NetworkManager's shared mode already does.
- **P-3.** A per-sender limit on IPv6 counts a /64 as one sender.
- **P-4.** A dynamic set of addresses that come and go has a `timeout`; one that can still fill
  says so on its page.

## Glossary rows added

- **network behind a home device**.

## Needs from others

- **machine lane, `packages/router/src/simulated.rs`.** For the laptop showcase to show NET-24
  whole, the lab must remember a road it ran: after `ip route replace <to> via <gw> … proto
  static`, `ip -j -4 route show table all` answers with
  `{"dst":"<to>","gateway":"<gw>","dev":"<the connection holding gw>","protocol":"static","flags":[]}`
  first. The tests here put the road in the answer themselves.
- **the lead.** A decision row for P-1 and P-2 beside A86 (A86 itself unchanged).

## Seen for other lanes or the architect

- Three jobs now keep the raw routes in their `Seen` (gatekeeper, address sharing, road map).
  `networks.rs` could answer "the inside networks, with those behind them" once, as it answers
  the bridges; the networks lane's P-1 (a network is a row) would hold it.
- Only the home zone's connections get networks behind them in the gatekeeper; a road behind a
  guest or owner's zone connection is still dropped as spoofed. Deliberate (guests are kept
  apart), but no notice says so.
- The usage page's "full" badge compares a set's elements with the setting's size; after the
  owner changes the size and before the table loads again, the two differ.
- `gatekeeper/mod.rs` sits at its `KNOWN` 1,763 lines: the new `routes` field cost two lines,
  paid by two comments now on one line each. ARCH-15 still waits.

## What networking and security should check again

The gatekeeper's forward rule with and without a road; that a DHCP-made or uplink road adds
nothing; `wick_nat`'s source set; that NetworkManager's shared mode still turns a routed network
away and the road's notice says so; the /64 key; the IPv6 sets' timeout and the "full" badge.

## Only the board can show

1. A device at 10.77.0.20 routing 192.168.50.0/24 behind it, its default road to 10.77.0.1.
2. Home network out of shared mode; Address sharing: "nftables: wick's own table", share
   br-wick, apply.
3. Road map: `192.168.50.0/24 via 10.77.0.20`, apply; read the step's notice.
4. Gatekeeper and Address sharing: plan again; the forward rule and the masquerade name
   192.168.50.0/24; apply (`nft -c` passing also proves NET-27's `ip6 saddr and
   ffff:ffff:ffff:ffff::` key and NET-30's `timeout 24h` on the board's nft 1.0.9).
5. From 192.168.50.x: `curl -sI https://example.org` answers.
6. From a home device, send from a source no road names (an extra address 192.168.60.5/32 on
   its interface): nothing leaves; the drop log or the rule's counter shows it.
7. Usage, count devices on: `nft list set inet wick_usage sent6` shows `expires` on each element.

## The gate

`scripts/check.sh` on the last code commit, after merging `dev/firmware` `454ab73`: exit 0;
every step passed (compiler, no local paths, no merge leftovers, formatting, lints, tests, the
board binary); step 5, supply chain, NOT CHECKED: cargo-deny and cargo-audit are not installed
here. Tests: 2,132 passed, 1 ignored (router 1,486, concept index 17, server 482, core and the
rest); 8 new. No `KNOWN` row moved and no limit changed.

Board binary (aarch64-unknown-linux-musl): **8,422,480 bytes before** (`a31cf96`, where the lane
started), **8,472,128 after** (+49,648, of which most is steady's part 2a merged in; this lane's
own code is a function, a parameter, a notice and three tests' worth of strings). Budget
12,000,000, under the 10,000,000 note.
