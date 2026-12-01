# NET: networking department, round 4 (commit 2ee50c7, debug build)

**Verdict.** The new work is mostly right for the protocols. The hostapd file has the right centre channels, HT40± side and radar lines. The gatekeeper puts its drops before or after "replies" correctly, and the known-bad sets are proper interval sets for both families. The home network, address pool, door forwarding, guest, IPv6 and health-check forms refuse nearly every edge input I tried, and they say why. The weak spots are where a feature reaches past its own job. Ad block's per-device exemption breaks name lookup when the server is at home, and does nothing over IPv6. The monitor cannot see a lossy link, and it counts a captive portal's redirect as "up". The name server will take the router itself as its own upstream. A WireGuard port can collide with Tailscale's port. The channel planner can name an off-grid 2.4 GHz channel as the best. The largest gap is that the Wi-Fi job knows only the US rules.

| Covered | Count |
|---|---|
| Server runs (simulated, observe, `--dev`, 127.0.0.1:8331), stopped by PID | 1 |
| Plans proposed through the forms (29 jobs' fields listed; edge inputs on 14 jobs) | 72 |
| Plans read in full (hostapd file, gatekeeper ruleset, blocklist exemption table, name lookup, WireGuard, uplink) | 14 |
| DD-WRT imports with made-up nvram text (no real router's values) | 2 |
| Scratch harness runs against the crate (`CARGO_TARGET_DIR` in my scratch): planner, `read_list`, monitor drop rules | 6 |
| Source files read (wireless_network 5, iw.rs, blocklist 3, gatekeeper 5, nft.rs, firewall.rs, health_checks 3, history.rs, probe.rs, dropin 3, dnsmasq.rs, raspberry-pi.md) | 27 |
| Board recordings read (`iw phy`, survey dump, scan dump, raw board-rec survey) | 4 |

| id | severity | kind | title |
|---|---|---|---|
| NET-1 | High | bug | A blocklist exemption to a name server at home breaks name lookup for the exempt devices |
| NET-14 | High | gap | Wi-Fi knows only the US channel rules; any other country is refused |
| NET-2 | Medium | bug | Blocklist exemptions are IPv4 only, but the router announces itself as the IPv6 name server |
| NET-3 | Medium | bug | The monitor cannot see packet loss: a lossy, slow link reports neither a slowdown nor an outage |
| NET-4 | Medium | bug | An HTTP health check counts a captive portal's redirect (3xx) as up |
| NET-5 | Medium | bug | Name lookup accepts the router's own home address as its upstream server |
| NET-6 | Medium | bug | The WireGuard way accepts a listen port that is already in use (Tailscale's 41641, DNS 53) |
| NET-7 | Medium | bug | The channel planner can rank an off-grid 2.4 GHz channel (3, 4, 8, 9) first and call it the best |
| NET-8 | Medium | gap | WPA2+WPA3 (the default) is not checked against the radio's SAE support (Pi's brcmfmac) |
| NET-15 | Medium | gap | No automatic channel: neither hostapd's ACS nor a planned move on a schedule |
| NET-16 | Medium | gap | One access point radio only: a dual-band router loses its 2.4 GHz network |
| NET-17 | Medium | gap | No latency-under-load or jitter measurement to go with the shaper |
| NET-9 | Low | bug | Reading a hosts-format list blocks `localhost.localdomain` |
| NET-10 | Low | bug | `all.send_redirects=0` does not stop existing interfaces from sending redirects until a reboot |
| NET-11 | Low | bug | The SYN flood limit is one global bucket, so one sender can block every new TCP knock |
| NET-12 | Low | bug | The DD-WRT importer does not keep the DHCP range inside the LAN, and the refusal names the wrong network |
| NET-13 | Low | bug | The importer renames the Wi-Fi but drops its password when the security word is unknown |

---

### NET-1 · High · A blocklist exemption to a name server at home breaks name lookup for the exempt devices
- **Kind:** bug
- **Where:** blocklist, `packages/router/src/jobs/blocklist/dnsmasq_hosts.rs` `exempt_text` (the `dnat ip to <server>` rule); `mod.rs` around line 531 (`usable_server`)
- **Seen:** the form takes `exempt=02:00:00:00:00:0d`, `exempt_server=10.77.0.5`, which is a host on the home network 10.77.0.0/24 (a Pi-hole, say), and plans `iifname "br-wick" ether saddr 02:00:00:00:00:0d meta nfproto ipv4 udp dport 53 fib daddr type local dnat ip to 10.77.0.5`, with no SNAT/masquerade. The device asks 10.77.0.1. The router rewrites the destination and sends the query back out on the same bridge. 10.77.0.5 answers the device directly, from 10.77.0.5, and the device drops that answer because it asked 10.77.0.1.
- **Expected:** DNAT to a host on the same network as the client needs the source rewritten too (hairpin NAT; RFC 4787 REQ-9 and RFC 5382 REQ-8 describe hairpinning, which needs the router's own source address on the inside). Otherwise the reply skips the router. The swarm-shield record's own words: "answered from outside".
- **To see it:** 1. Run wickd simulated. 2. On Blocklist, set "Devices that skip the blocklist" to `02:00:00:00:00:0d` and "Name server for those devices" to `10.77.0.5`. 3. Check. The plan loads the table with no `masquerade`/`snat` rule and no warning.
- **Smallest fix:** refuse an exempt server inside any home network (the check already knows the bridges and their networks). Or add `masquerade` for exactly that flow in a postrouting chain of the same table.
- **Checks when fixed:** a test where `exempt_server` is inside 10.77.0.0/24 is refused, or the table holds the matching SNAT rule.

### NET-2 · Medium · Blocklist exemptions are IPv4 only, but the router announces itself as the IPv6 name server
- **Kind:** bug
- **Where:** blocklist `exempt_text` (`meta nfproto ipv4` on both rules); ipv6 `jobs/ipv6/nm_dnsmasq.rs:268` (`dhcp-option=tag:br-wick,option6:dns-server,[<ULA>::1]`)
- **Seen:** the exemption table matches IPv4 only. With IPv6 on, the router names its ULA as the name server in RAs (RDNSS) and in DHCPv6. A dual-stack phone or laptop asks over IPv6 as readily as over IPv4. So an "exempt" device still gets 0.0.0.0/:: or NXDOMAIN for blocked names on some lookups, and the result changes from one lookup to the next.
- **Expected:** an exemption covers every way the device reaches the router's resolver: RFC 8106 (RDNSS) and RFC 8415 §21.7 (DNS servers option) put the router's IPv6 address in front of the device. A second rule, `meta nfproto ipv6 ... dnat ip6 to <v6 server>`, needs an IPv6 server. Otherwise the page should say that IPv6 lookups stay filtered.
- **To see it:** 1. Read `exempt_text` and the plan from NET-1: only `meta nfproto ipv4` rules. 2. On IPv6, turn it on and read the planned `option6:dns-server` line.
- **Smallest fix:** take an optional IPv6 exempt server and add the matching `ip6` rule. Until then, say on the field and in the notice that the exemption is IPv4 only.
- **Checks when fixed:** a test with IPv6 on finds either an `ip6` dnat rule or the stated limit in the plan's notice.

### NET-3 · Medium · The monitor cannot see packet loss: a lossy, slow link reports neither a slowdown nor an outage
- **Kind:** bug
- **Where:** health_checks `drops.rs` `most_of` / `recent_and_usual`; `mod.rs` `judge_slowdown`; the day step is a miss when *any* test in it missed (`Step::value`)
- **Seen:** a scratch harness ran on the crate with the default rules (window 5 steps, learn 30). After 40 good minutes (p99 20 ms), 10 minutes where 1 test in 4 is lost and the rest take 400 ms gives `recent_and_usual = None`: no slowdown is judged. The same delay with no loss gives `Some((400, 20))`, `is_slow = true`. With 6 tests per 60 s step, 25 % loss makes about 82 % of steps a miss, so `most_of` gives up. An outage needs 3 misses in a row, which happens only now and then, so the timeline flaps. Loss itself is never a number or a drop kind (`Kind` is Outage, Slowdown, SignalDrop, RateDrop).
- **Expected:** loss is a first-class network metric (RFC 7680, one-way loss; RFC 2681 for round trips). A monitor judges "slow or lossy" together. mwan3track, the model this job names, counts lost answers against a reliability threshold. A link with steady 10 to 30 % loss is the commonest "the internet is bad" complaint.
- **To see it:** 1. Build any test that pushes 30 values into a `History` and then 5 steps with 3 `None`. 2. Call `drops::recent_and_usual(&h, 5, 30)`. It returns `None`. (My harness: `scratchpad/board/net/harness/src/bin/loss.rs`.)
- **Smallest fix:** keep the share of missed tests per step as a number of its own, judge a "loss" drop when the recent share is over a named parameter (5 %, say), and judge the slowdown from the tests that did answer.
- **Checks when fixed:** a test with 25 % loss and 400 ms answers opens a loss (or slowdown) event.

### NET-4 · Medium · An HTTP health check counts a captive portal's redirect (3xx) as up
- **Kind:** bug
- **Where:** `jobs/health_checks/native.rs:200`: `passed = (100..400).contains(&code)`
- **Seen:** any 1xx, 2xx or 3xx status passes. Behind a captive portal (the board's own uplink is hotel Wi-Fi, `Hotel-Guest`), the portal answers every plain-HTTP request with a 302 to its sign-in page, so the "internet" check stays green while nothing beyond the portal works. The uplink job's own check is stricter (`programs/curl.rs`: only 204 means "works").
- **Expected:** RFC 8952 §2 and the generate_204 convention the uplink job already uses: an unexpected redirect means interception. RFC 9110 §15.4: 3xx means "go elsewhere", not success.
- **To see it:** 1. Read `native.rs:200`. 2. Point a check at a server answering `HTTP/1.1 302 Found`. It reports `status 302` and passes.
- **Smallest fix:** pass on 2xx only, or let the check line name the expected code (`... expect 204`).
- **Checks when fixed:** a probe answer of `302 10` gives `passed: false`.

### NET-5 · Medium · Name lookup accepts the router's own home address as its upstream server
- **Kind:** bug
- **Where:** name_lookup, the servers check (the way `upstream`)
- **Seen:** `servers=10.77.0.1` (the router's own home address) plans `no-resolv` + `server=10.77.0.1` into `/etc/NetworkManager/dnsmasq-shared.d/wick-name-lookup.conf` and restarts the home network. `127.0.0.53` is refused ("not one server's address"), but the router's own address is not.
- **Expected:** a forwarder must not name itself. dnsmasq either ignores such a server (it logs "ignoring nameserver ... - local interface"), which leaves no upstream with `no-resolv`, or forwards in a loop. Either way every internet name fails for the whole home. dnsmasq(8) `--server`, `--no-resolv`.
- **To see it:** 1. Name lookup → Name servers to ask: `10.77.0.1`. 2. Check. The plan is ready, with `server=10.77.0.1`.
- **Smallest fix:** refuse any server address the router holds on any interface (home, guest, other networks, tunnel), as `usable_server` already does for the blocklist.
- **Checks when fixed:** a test refusing `10.77.0.1` and `10.78.0.1` as upstreams.

### NET-6 · Medium · The WireGuard way accepts a listen port that is already in use (Tailscale's 41641, DNS 53)
- **Kind:** bug
- **Where:** tunnel, `wireguard-nm` way (`wg_port`)
- **Seen:** `way=wireguard-nm wg_on=on wg_address=10.99.0.1/24 wg_port=41641` plans `[wireguard] listen-port=41641` and `nmcli connection up wick-wg0`, while step 1 of the same plan says "Tailscale keeps running as it is". `wg_port=53` is accepted too. Door forwarding refuses the same collision ("udp 41641 is a door the router itself answers on (tailscaled)").
- **Expected:** a UDP port bound by another socket cannot be bound again (bind(2), EADDRINUSE). tailscaled listens on 41641 by default (tailscale.com, "What firewall ports"), and dnsmasq/resolved hold 53. The tunnel would not come up, and the gatekeeper would open the shared port for both.
- **To see it:** 1. Tunnel → Way WireGuard, on, address 10.99.0.1/24, port 41641. 2. Check. The plan is ready.
- **Smallest fix:** reuse door forwarding's "router answers on" list (from `ss -tulpn`) in the tunnel's check.
- **Checks when fixed:** proposing 41641 or 53 is refused with the program's name.

### NET-7 · Medium · The channel planner can rank an off-grid 2.4 GHz channel (3, 4, 8, 9) first and call it the best
- **Kind:** bug
- **Where:** `jobs/wireless_network/channel_plan.rs` `Air::blocks` (all of 1 to 11 are scored) and `score`
- **Seen:** a scratch harness ran `channel_plan::rank` with the board's `iw phy` (2.4 GHz only). Networks at -75 dBm sit on 1, 6 and 11 (two on 11). Busy time is 70 % on 1 and 6 and 30 % on 3 and 4, as an off-centre listen reads. The result: `ch 3 pts 47, ch 4 47, ch 8 51, ch 9 51, ch 1 53, ch 6 53`, and the advice from channel 11 is "the best ... channel 3 at 20 MHz (2.4 GHz), is only 7 points better". Busy time measured on an off-grid channel undercounts its neighbours' energy, so it looks quieter than it is. Choosing channel 3 by hand gets no warning either (`two_four_wide_warning` covers width only).
- **Expected:** the file's own words (`channel_plan.rs:52`): "only 1, 6 and 11" do not overlap a 22 MHz DSSS signal (IEEE 802.11-2020 clause 15 and 17 spectral masks). Partial overlap is worse than sharing, because the networks cannot defer to each other (CCA).
- **To see it:** run `scratchpad/board/net/harness-2g4-offgrid.rs` (the harness's `main.rs`) against the crate.
- **Smallest fix:** on 2.4 GHz, score only 1, 6 and 11 as candidates (and the HT40 pairs on them), and show a warning when the setting is another channel.
- **Checks when fixed:** the harness scene ranks 1, 6 or 11 first, and a plan for channel 3 carries a notice.

### NET-8 · Medium · WPA2+WPA3 (the default) is not checked against the radio's SAE support (Pi's brcmfmac)
- **Kind:** gap
- **Where:** `jobs/wireless_network/hostapd.rs` `security_lines` and `check_radio_more`; `programs/iw.rs` reads no SAE feature; `docs/boards/raspberry-pi.md:110` says the hostapd way gives "WPA2 and WPA3 together"
- **Seen:** nothing in `src/` reads iw phy's "Device supports SAE with AUTHENTICATE command" (present at `fixtures/board/iw-phy.txt:880` for the board's mac80211 radio) or the SAE offload extended feature. The default `security` is `wpa2-wpa3` (`wpa_key_mgmt=WPA-PSK SAE`, `sae_require_mfp=1`).
- **Expected:** hostapd runs SAE itself only when the driver hands it authentication frames (the nl80211 SAE feature, softMAC). A FullMAC driver such as brcmfmac (every Pi's radio) needs the firmware's SAE offload for AP mode (nl80211 `SAE_OFFLOAD_AP`). Without either, SAE is refused or WPA3 devices fail to join. Sources: Linux `include/uapi/linux/nl80211.h` (`NL80211_FEATURE_SAE`, `NL80211_EXT_FEATURE_SAE_OFFLOAD_AP`); hostapd's nl80211 driver.
- **To see it:** 1. `grep -rn 'AUTHENTICATE\|SAE_OFFLOAD' packages/router/src` finds nothing. 2. Compare with `fixtures/board/iw-phy.txt:880`.
- **Smallest fix:** read the two capabilities in `parse_radios`, refuse WPA3 and offer WPA2 when neither is listed, and change the Pi page's claim to "unverified".
- **Checks when fixed:** a test with an `iw phy` that lacks both lines refuses `wpa2-wpa3` with a reason.

### NET-9 · Low · Reading a hosts-format list blocks `localhost.localdomain`
- **Kind:** bug
- **Where:** `jobs/blocklist/mod.rs` `read_list` (the address on a hosts line is ignored)
- **Seen:** fed StevenBlack's usual header lines (`127.0.0.1 localhost.localdomain`, `::1 localhost`, `fe80::1%lo0 localhost`, `0.0.0.0 0.0.0.0` …), `read_list` keeps `localhost.localdomain` as a blocked name, so dnsmasq would answer it 0.0.0.0 and :: (harness output: `count 3 ... localhost.localdomain`).
- **Expected:** a hosts list's header maps loopback names to loopback addresses (hosts(5)). It is not part of the list. Software that resolves `localhost.localdomain` should get 127.0.0.1 (RFC 6761 §6.3 sets the localhost convention).
- **To see it:** run `harness/src/bin/bl.rs` from my scratch.
- **Smallest fix:** skip names from lines whose address is a loopback address other than the list's sink (or skip a fixed set of hosts-header names).
- **Checks when fixed:** a test that feeds the StevenBlack header gets 0 names.

### NET-10 · Low · `all.send_redirects=0` does not stop existing interfaces from sending redirects until a reboot
- **Kind:** bug
- **Where:** `jobs/gatekeeper/hardening.rs` `SETTINGS` / `step`
- **Seen:** the step runs `sysctl -w net.ipv4.conf.all.send_redirects=0` (and `default`) and says it is done. br-wick and the uplink already exist with their own `send_redirects=1`.
- **Expected:** Linux `Documentation/networking/ip-sysctl.rst`, send_redirects: "enabled if at least one of conf/{all,interface}/send_redirects is set to TRUE". So `all=0` alone changes nothing on live interfaces. (`accept_redirects` and `accept_source_route` need both to be true, so `all=0` does work for them. `log_martians` is an OR, and `all=1` works.) Until the next boot, the drop-in only reaches interfaces made later.
- **To see it:** read the settings list against the kernel rule; the step writes no per-interface value.
- **Smallest fix:** also set `net.ipv4.conf.<each existing interface>.send_redirects=0` (with undo), or say "after the next restart".
- **Checks when fixed:** the step lists a write for each live interface.

### NET-11 · Low · The SYN flood limit is one global bucket, so one sender can block every new TCP knock
- **Kind:** bug
- **Where:** `jobs/gatekeeper/nftables.rs` `uplink_input`: `iifname <uplink> tcp flags & (fin|syn|rst|ack) == syn limit rate over 25/second burst 50 packets drop`
- **Seen:** the bucket is shared by every source. One host sending 26 SYN/s to any port (closed ones included) makes the router drop every other new TCP connection from the uplink, including those to doors the owner opened. `tcp_syncookies=1` is also set, which already handles real floods.
- **Expected:** RFC 4987 §3 names SYN cookies as the defence, and a rate limit should be per source so it cannot be turned against everyone (nft(8): a meter or a dynamic set keyed on `ip saddr`/`ip6 saddr`).
- **To see it:** the gatekeeper plan with Gatekeeper on, input chain, rule "slow down a flood of new connections".
- **Smallest fix:** `meter syn4 { ip saddr limit rate over 25/second burst 50 packets } drop` (and ip6), or drop the rule and rely on SYN cookies.
- **Checks when fixed:** the planned rule names a per-source key.

### NET-12 · Low · The DD-WRT importer does not keep the DHCP range inside the LAN, and the refusal names the wrong network
- **Kind:** bug
- **Where:** `packages/router/src/dropin/dd_wrt.rs` `pool_range`
- **Seen:** made-up nvram `lan_ipaddr=192.168.50.1`, `lan_netmask=255.255.255.0`, `dhcp_start=200`, `dhcp_num=100` became "First 192.168.50.200, Last 192.168.51.43". The plan's problem reads "The pool must be inside the home network 10.77.0.1/24": that is today's network, not the imported one, so the owner is told the wrong thing.
- **Expected:** DD-WRT's start plus count describes addresses in its LAN. The importer should cap the range at the LAN's last host (or leave it out, with why) and check it against the imported LAN.
- **To see it:** `/import/dd-wrt`, paste the six lines above, read the Address pool row.
- **Smallest fix:** in `pool_range`, compute the last host from `lan_ipaddr/lan_netmask`, and `leave` when start + count runs past it.
- **Checks when fixed:** a test where start 200 and count 100 on a /24 gives "left out" with the reason.

### NET-13 · Low · The importer renames the Wi-Fi but drops its password when the security word is unknown
- **Kind:** bug
- **Where:** `dropin/dd_wrt.rs` `security` (the `understand(... "a password kept from another security setting")` branch)
- **Seen:** `ath0_ssid=AthNet`, `ath0_security_mode=psk2-sha256`, `ath0_wpa_psk=…` makes a plan that changes the network name to AthNet, leaves the security out, and marks the pass phrase "not used with this one". The access point then sends DD-WRT's name with wick's current password, and none of the owner's devices can join.
- **Expected:** a name and its key move together, or not at all. When the security cannot be brought across, carry the pass phrase anyway (the result is still WPA2-PSK), or leave the name out too and say why.
- **To see it:** `/import/dd-wrt` with the three lines above.
- **Smallest fix:** when `choice` is `None` and `wpa_psk` is a valid pass phrase, map to `wpa2` with a "left out: the exact mode" note.
- **Checks when fixed:** a test where an unknown mode with a pass phrase keeps the name and the password together.

### NET-14 · High · Wi-Fi knows only the US channel rules; any other country is refused
- **Kind:** gap
- **Where:** `jobs/wireless_network/mod.rs:93` `COUNTRIES = ["US"]`; `CHANNELS_2_4 = 1..=11`; `CHANNELS_5` and `RADAR_CHANNELS` are the US lists; the importer drops `regdomain`
- **Seen:** any `country` other than US gets "The channel rules for country "BO" are not written yet" (the job's own test), so the Wi-Fi job cannot plan at all outside the US. Channels 12 and 13 are refused everywhere, and so are the ETSI 10-minute waits on 5600 to 5650 MHz.
- **Expected:** a flash-ready firmware sets `country_code` from the owner's country, and the allowed channels, powers, radar waits and radar channels come from the regulatory database the radio already reports (`iw reg get`, `iw phy`'s per-channel flags; ETSI EN 301 893 §4.2.6 for 600 s CAC on weather radar channels). The planner already reads the radio's per-channel rules. Only the fixed US lists and the one-country check stand in the way.
- **To see it:** Wireless network with `"country": "DE"` in `wireless-network.json`: every plan is refused.
- **Smallest fix:** let the channel and radar checks follow `iw phy`'s list (which reflects the set country), and allow any ISO 3166 code that `iw reg` knows. Take the radar wait from iw's "DFS CAC time" when it is printed.
- **Checks when fixed:** a test with a DE `iw phy` fixture accepts 13 at 20 MHz and a 600 s radar notice on 124.

### NET-15 · Medium · No automatic channel: neither hostapd's ACS nor a planned move on a schedule
- **Kind:** gap
- **Where:** wireless_network (`channel_check` only stops with a note); the importer says "wick has no automatic channel" for `channel=0`
- **Expected:** DD-WRT and OpenWrt offer "auto" (hostapd `channel=acs_survey` / `channel=0`, hostapd.conf). A planner that already scores channels could also propose the move on a schedule, inside the keep window. Owners moving from DD-WRT with `wlX_channel=0` lose that.
- **Smallest fix:** offer "auto" as a channel choice that writes `channel=acs_survey` (with the radio's survey ability checked), or let the scheduled check propose the planner's move.

### NET-16 · Medium · One access point radio only: a dual-band router loses its 2.4 GHz network
- **Kind:** gap
- **Where:** `dropin/dd_wrt.rs` `wireless_network` ("a second radio's network is not built yet"); the wireless job takes a single `interface`
- **Expected:** a dual-band router runs both radios at once (one hostapd per phy, or `hostapd` with two config files), and every DD-WRT dual-band owner has two. Older 2.4-only devices (printers, plugs) are lost after a switch.
- **Smallest fix:** let the job hold one settings block per radio (a way-level list), with the planner per radio.

### NET-17 · Medium · No latency-under-load or jitter measurement to go with the shaper
- **Kind:** gap
- **Where:** health_checks (single `ping -c 1` every 10 s); traffic_shaping (cake) has no feedback
- **Expected:** bufferbloat is judged as delay under load (RFC 8290 discussion; the usual "RPM"/latency-under-load tests). Jitter (RFC 3550 §6.4.1 interarrival jitter) is what calls feel. The monitor already keeps p50/p99; a test that measures delay while the uplink is busy would show whether CAKE's rates are right.
- **Smallest fix:** record ping delay with the uplink's traffic rate beside it, and show p99 delay when busy against when idle.

---

## Already known (not filed again)

- known: swarm-shield S-2 / INTEGRATION-LIST "blocklist exemptions not reloaded at boot". Still true in `dnsmasq_hosts.rs`'s header ("boot does not load it yet"). New: even when loaded, the exemption is broken for a home server (NET-1) and does not cover IPv6 (NET-2).
- known: NW3-01 (shared mode refuses doors). Seen again on every door, DMZ and WireGuard-to-home plan.
- known: NW3-09 (forced DNS IPv4 on br-wick only). The same IPv4-only pattern as NET-2, in another job.
- known: round3-networking row 59 (UPnP IGD / NAT-PMP / PCP not planned). It would have been on my gap list.
- known: swarm-board "Not done" (no job reads `board` facts yet) and swarm-dropin "Needs from others" (check the Pi radio in AP mode). NET-8 is the specific consequence for security.
- known: swarm-learn finding 3 (40 MHz on 2.4 GHz planned without a word). **Now fixed**: the plan's notice and the planner's `recommendable` say so.

## Could not test

- What dnsmasq answers for HTTPS/SVCB (type 65) and other non-A/AAAA queries for a name blocked by the hosts file. This needs a running dnsmasq; if it forwards them, browsers that use HTTPS records leak the blocked name upstream.
- dnsmasq reading `hostsdir` lines of 8 names (the file's own "to verify on the board").
- A DHCP OFFER on the uplink after its network changes. The gatekeeper's "cannot come from the internet" drop sits before the DHCP accept, with the old uplink network as the only exception. NetworkManager's DHCP client uses a packet socket while it has no address, which netfilter does not see, so I did not file it.
- Spamhaus DROP and DROPv6 URLs live (no downloads by rule).
- Every Raspberry Pi claim in AP mode (no Pi recording).

## Seen, for other departments

- The Wi-Fi plan's diff shows non-secret lines of the old file as hidden (`- ieee80211ac=(hidden)`, `- vht_oper_chwidth=(hidden)`, `- he_oper_centr_freq_seg0_idx=(hidden)`) when moving to 2.4 GHz. The reader cannot see which wide-channel lines go. (UI/DOC.)
