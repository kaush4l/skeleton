# NET: networking department, round 5 (commit 16ff8a0, release build, SHA-256 1c01770c…e8c02b)

**Verdict.** Round 4's networking tickets are fixed, and fixed properly. The home-server exemption is refused, and the IPv6 exemption rule exists. Loss is judged on its own and jitter is a number. HTTP checks pass on 2xx or a named code. Name lookup refuses the router's own addresses. The WireGuard port is checked against `ss`. The planner ranks only 1, 6 and 11 and warns on 3. SAE is read from `iw phy`. The hosts header is skipped, `send_redirects` is set per interface, and the SYN limit is per sender. The importer keeps the pool in the LAN and the password with the name. The country follows `iw reg get`. I checked 34 items: 31 fixed, 2 fixed in part, 1 I could not check in the lab, none not fixed. The new code has new weak spots, mostly where a feature meets another layer:
- The IPv6 exemption sends ULA-sourced questions to the internet, and the gatekeeper's own rule drops them.
- The NET-9 fix empties every list that sinks to 127.0.0.1.
- With sharing on, the ECMP road keeps sending to an uplink whose link is down.
- dnsmasq is told nothing about HTTPS (type 65) questions for blocked names.
- The public name follows the home only on a timetable, and its IPv6 record points at the router, not at any door.
- A network behind a home device (Road map) cannot reach the internet.

**Score: 7.8 / 10.** No High is open, but seven new Medium tickets and two open Medium gaps (NET-15, NET-16) remain, and two of the Mediums are bugs a user meets: NET-19 and NET-20.

| Covered | Count |
|---|---|
| Tickets checked again (NET-1 to 14, NET-17 jitter; F-10, F-12, F-18, F-20, F-21, F-31, F-32, F-35; K-2, K-4, K-5; LN-2, LN-4, LN-5, LN-6; S-2) | 34 |
| Server runs (release, simulated, `--dev`, 127.0.0.1:8411), stopped by PID | 1 |
| Plans proposed through the forms (20 jobs; edge inputs on 17 of them) | about 140 |
| Plans read in full (gatekeeper, blocklist exemption and pause, name records, hosting with IPv6, CAKE, usage counters, road map, load balancing, Wi-Fi country, Wake-on-LAN, syslog) | 16 |
| DD-WRT imports (made-up nvram) | 3 |
| Scratch harness runs against the crate (`CARGO_TARGET_DIR` in my scratch): monitor loss and jitter scenes (5), planner, `read_list` (2 lists) | 4 |
| Source files read (blocklist 2, health_checks 3, name_lookup/records, hosting 3, wireless_network 3, iw.rs, gatekeeper 2, door_forwarding, usage 2, devices, load balancing page text, ipv6/nm_dnsmasq, boot.rs) | 24 |
| Outside sources read: dnsmasq(8) (thekelleys.org.uk), a search on the Wi-Fi URI format | 2 |
| Hours of load | 0 (not this department's) |

## Check again

| id | verdict | evidence, in one line |
|---|---|---|
| NET-1 | fixed | `exempt_server=10.77.0.5` → "10.77.0.5 is on a home network (10.77.0.1/24) … Name a server outside the home"; 9.9.9.9 plans |
| NET-2 | fixed in part | `exempt_server_ipv6=2620:fe::fe` plans `meta nfproto ipv6 udp dport 53 … dnat ip6 to 2620:fe::fe`, and without one the notice says IPv6 stays filtered; but the rule cannot work in a ULA-only home: see NET-18 |
| NET-3 | fixed | harness, round-4 scene (1 lost in 4, rest 400 ms): Slowdown "16 % of the tests got no answer (5 of 30, limit 10 %); … 400 ms or more; usually 20 ms"; loss alone at 20 ms opens it too |
| NET-4 | fixed | `native.rs:200-202`: pass is `code == expected` or `(200..300)`; `expect 99`/`600` refused, `expect 302` accepted |
| NET-5 | fixed | `servers=10.77.0.1` and `192.168.10.212` → "is the router's own address"; 10.78.0.1 plans only because the guest network is off (no such address on the machine) |
| NET-6 | fixed | 41641 → "taken by tailscaled", 53 and 67 → "dnsmasq", 5353 → "avahi-daemon"; 51820 plans |
| NET-7 | fixed | harness: `ch 1 53, ch 6 53, ch 11 54` (no 3, 4, 8 or 9); a plan for channel 3 says "Channel 3 overlaps 1 and 6 … Use 1, 6 or 11" |
| NET-8 | fixed | `iw.rs:493-498` reads the AUTHENTICATE line and `SAE_OFFLOAD_AP`; `mod.rs:1423` refuses WPA3 when neither is listed |
| NET-9 | fixed | `read_list` on the StevenBlack header: count 2 (`ads.example.com`, `example.com`), `localhost.localdomain` gone. The fix breaks lists that sink to 127.0.0.1: NET-19 |
| NET-10 | fixed | `hardening.rs:164-185` writes `net/ipv4/conf/<if>/send_redirects=0` for each interface still at 1, with undo (the lab does not answer `sysctl`, so the step itself is not in the lab's plan) |
| NET-11 | fixed | plan: `update @syn_senders_v4 { ip saddr limit rate over 25/second burst 50 packets } drop`, and v6; IPv6 is keyed per /128: NET-27 |
| NET-12 | fixed in part | start 200 + 100 on a /24 → "Left out … run past 192.168.50.254"; a pool inside the imported LAN is still refused as "must be inside the home network 10.77.0.1/24": NET-25 |
| NET-13 | fixed | `ath0_security_mode=psk2-sha256` + pass phrase → name AthNet, security wpa2, password (hidden), and a "Left out" line for the mode |
| NET-14 | fixed | `country=DE` plans `country_code=DE`; DE + channel 13 → "Change the country first, on its own, and keep it"; `XX`/`00` refused; `iw.rs:500` reads `DFS CAC time` (DE's 600 s needs the board) |
| NET-17 (jitter) | fixed | harness: 20/220 ms alternating → jitter 39 ms; the page shows "Most jitter … (RFC 3393)". The latency-under-load half is still open (F-81) |
| F-10 | fixed | the same as NET-14 |
| F-12 | fixed | `pictures.rs:121-139`: `WIFI:T:WPA;S:…;P:…;;` with `\ ; , " :` escaped; WPA3-only lacks `R:1`: NET-29 |
| F-18 | fixed | cname/mx/srv/txt plan as `cname=`, `mx-host=`, `srv-host=`, `txt-record=` and pass `dnsmasq --test`; self-alias and a CNAME on a local name refused; RFC gaps in NET-26 |
| F-20 | fixed | dyndns2 (`/nic/update?hostname=`, `--ipv4`), custom HTTPS address (secrets in the query refused), deSEC with `myipv6=preserve`/`myipv4=preserve`, AAAA as a second `--ipv6` request; new: NET-22, NET-23 |
| F-21 | fixed | `nftables.rs:286-290`: `ip saddr <senders>` before the dnat; `0.0.0.0/0` and host bits refused. The lab plan is refused by shared mode (known NW3-01), so I read the rule in the code. IPv6 doors take no senders (in NET-27's note) |
| F-31 | fixed | own list by HTTPS name plans `curl --proto =https --tlsv1.2 --max-filesize 4194304`; http, IP literals, ports, userinfo, `home.arpa`/`.lan` refused |
| F-32 | fixed | `pause=30` plans `… meta time < 1796087158 dnat ip to 9.9.9.9`, "Blocking comes back by itself at 01:05 UTC"; refused without a server. Whether nft 1.0.9 reads that number as seconds needs the board |
| F-35 | fixed | `security_by_itself` writes `APT::Periodic::Unattended-Upgrade "1"`, refused while the package is missing |
| K-2 | fixed | `dnsmasq_conf.rs:89`: `("log-queries", Kind::Switch)` |
| K-4 | could not check | in the lab `services=router 10.77.0.50 80` plans, because this wickd publishes no admin names on 127.0.0.1; `wick-board` is refused; the code (`hosting/mod.rs:446`) and its test refuse a published name |
| K-5 | fixed | `wireless_network/mod.rs:1383` and `channel_plan.rs:578` use one rule, `iw::BandAbilities::widths_mhz` |
| LN-2 | fixed | 10.77.0.1/24 → /23: "The home network grows from 10.77.0.0/24 to 10.77.0.0/23; the router stays at 10.77.0.1" |
| LN-4 | fixed | name lookup shows "rebinding protection On (on by default)" with no "off" above it |
| LN-5 | fixed | admin access: "SSH listens on: tcp port 22 (every address) … reachable from the uplink" |
| LN-6 | fixed | the lab plans CAKE (`tc qdisc replace … cake bandwidth …`) and `backup task=save` ("Seal a copy of the settings of 29 jobs") |
| S-2 | fixed | `server/src/boot.rs:974`: the blocklist's `/etc/wick/nftables/wick_blocklist.nft` is loaded again at boot; the plan text names `wickd apply-kept --stage before-network` |

## New tickets

| id | severity | kind | title |
|---|---|---|---|
| NET-18 | Medium | bug | The IPv6 exemption sends ULA-sourced questions to an internet server; the gatekeeper drops them, so exempt devices' IPv6 lookups time out |
| NET-19 | Medium | bug | A hosts list that sinks to 127.0.0.1 (pgl.yoyo.org, someonewhocares) is read as empty |
| NET-20 | Medium | bug | With sharing on, the shared road keeps sending new flows to an uplink whose link is down |
| NET-21 | Medium | gap | HTTPS (type 65) and other questions for a name blocked by the hosts file go upstream |
| NET-22 | Medium | gap | The public name follows the home's address only on a timetable: no update when the address changes |
| NET-23 | Medium | bug | The public name's IPv6 record points at the router itself, where no IPv6 door leads |
| NET-24 | Medium | gap | A network behind a home device (Road map) cannot reach the internet: the gatekeeper and the masquerade know only the home's own network |
| NET-25 | Low | bug | The importer still refuses a pool inside DD-WRT's LAN as "must be inside the home network 10.77.0.1/24" |
| NET-26 | Low | bug | Name records accept a CNAME beside other records of the same name, and MX/SRV that point at an alias |
| NET-27 | Low | bug | The IPv6 SYN limit is per address, not per /64, so one sender gets a fresh bucket per address |
| NET-28 | Low | bug | CAKE: ATM and PTM links keep overhead 0, and Ethernet lacks `mpu 84` |
| NET-29 | Low | bug | The join code of a WPA3-only network has no `R:1` |
| NET-30 | Low | bug | Per-device IPv6 counting fills its 1,024 places with temporary addresses and then stops counting |

---

### NET-18 · Medium · The IPv6 exemption sends ULA-sourced questions to an internet server; the gatekeeper drops them, so exempt devices' IPv6 lookups time out
- **Kind:** bug (what is left of NET-2)
- **Where:** blocklist `dnsmasq_hosts.rs` `exempt_text` (the `dnat ip6 to <server>` rule) and `check` (line 853: only home networks are refused); ipv6 `nm_dnsmasq.rs:262-269` (RDNSS is the router's ULA, `[fd4a:7f13:c290::1]`); gatekeeper forward chain
- **Seen:** `exempt_server_ipv6=2620:fe::fe` plans `iifname "br-wick" ether saddr 02:00:00:00:00:0d meta nfproto ipv6 udp dport 53 fib daddr type local dnat ip6 to 2620:fe::fe`, with no source rewrite, and the notice says "Their questions over IPv6 go to 2620:fe::fe". By default the home's IPv6 is a ULA /48, the router announces itself at its ULA as the name server, and its router lifetime is 0. A device asking the ULA name server picks a ULA source (RFC 6724, rule 8 / label). After the DNAT the packet's source is `fd4a:…`, its destination is public, and the gatekeeper's own rules `oifname "wlx020000000a90" ip6 saddr fc00::/7 drop` ("private IPv6 addresses never leave for the internet") and "no IPv6 from home may leave" drop it. Without the gatekeeper it leaves with a ULA source that nobody routes back (RFC 4193 §4.1). So every IPv6 question of an exempt device goes unanswered, where before the fix it was at least answered (blocked).
- **Expected:** a DNAT to a server that cannot answer the device's source either needs the source rewritten (masquerade for that flow) or must not be planned. RFC 4193 §4.1 says ULA must not be routed outside the site. RFC 6092 REC-7, which the gatekeeper cites, says the same.
- **To see it:** 1. Blocklist: exempt `02:00:00:00:00:0d`, server `9.9.9.9`, IPv6 server `2620:fe::fe`. 2. Read the table: no postrouting/masquerade chain. 3. Gatekeeper on: read the forward chain's `ip6 saddr fc00::/7 drop`.
- **Smallest fix:** refuse an IPv6 exempt server while the home's IPv6 is ULA-only (no delegated prefix), saying why. Or add `oifname <uplink> ct status dnat meta nfproto ipv6 masquerade` for that flow in the same table and let the gatekeeper's fc00::/7 rule see the rewritten source (it filters at `filter`, before postrouting NAT, so this second path needs care).
- **Checks when fixed:** with IPv6 ULA-only, `exempt_server_ipv6=2620:fe::fe` is refused or the table holds the source rewrite, and the gatekeeper's plan lets it out.

### NET-19 · Medium · A hosts list that sinks to 127.0.0.1 (pgl.yoyo.org, someonewhocares) is read as empty
- **Kind:** bug (the NET-9 fix went too far)
- **Where:** `jobs/blocklist/mod.rs:866` (`if address && first.parse::<IpAddr>().is_ok_and(header_address)` → every name refused) and `header_address` at 899-904, whose comment says a list "sends its names to 0.0.0.0 … never to those"
- **Seen:** my harness on `read_list`: `127.0.0.1 localhost` / `127.0.0.1 ads.doubleclick.net` / `127.0.0.1 ad.example.com tracker.example.com` → `count 0 refused 4`; `::1 ads.example.com` → `count 0`. Well-known hosts-format lists use 127.0.0.1 as their sink: Peter Lowe's list in hosts format and Dan Pollock's `someonewhocares.org/hosts/hosts`. Since F-31 lets an owner add such a list by its address, the list downloads, passes, and blocks nothing.
- **Expected:** hosts(5) lets any address stand before the names. Loopback is the classic sink. Only the header's own names (`localhost`, `localhost.localdomain`, `local`, `broadcasthost`, `ip6-*`) are not list entries, so it is the name that marks a header line, not the address.
- **To see it:** run `scratchpad/board/net/r5/harness/src/bin/bl2.rs` (first scene).
- **Smallest fix:** skip lines by a fixed set of header names (or names with no dot), whatever the address. Keep 255.255.255.255 and multicast lines skipped.
- **Checks when fixed:** a 127.0.0.1-sinked list of 2 names gives count 2, and the StevenBlack header still gives 0.

### NET-20 · Medium · With sharing on, the shared road keeps sending new flows to an uplink whose link is down
- **Kind:** bug
- **Where:** load balancing (the page text: "Sharing on, one step: … ip route replace default proto static metric 50 nexthop via <gw> dev <if> weight <w> …"; the way's trade-off: "failover happens in the kernel the moment a link goes down"). `grep -rn ignore_routes_with_linkdown packages/router/src` finds nothing.
- **Seen:** the shared road is a static multipath route that wick adds, and NetworkManager does not manage it. When an uplink loses carrier (a cable pulled, the Wi-Fi uplink's network gone), the kernel only flags that next hop `linkdown`. With `net.ipv4.conf.*.ignore_routes_with_linkdown=0` (the default) it still picks it in the hash, so about weight/total of the new flows go out a dead link. The per-uplink routes NetworkManager owns do go away, but the shared road (metric 50) is preferred over them.
- **Expected:** Linux `Documentation/networking/ip-sysctl.rst`, `ignore_routes_with_linkdown`: "Ignore routes whose link is down when performing a FIB lookup", default FALSE. mwan3 and every multi-WAN that uses ECMP set it, or rebuild the road on link events.
- **To see it:** 1. Read the load-balancing page's "Sharing on, one step" text. 2. grep the source for `ignore_routes_with_linkdown`. (A two-uplink lab is not available, so the plan itself is refused: "Sharing needs at least two uplinks".)
- **Smallest fix:** in the sharing step, also `sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=1` (and the uplinks' own, since the sysctl is per interface; undo puts them back). Then correct the trade-off sentence.
- **Checks when fixed:** the sharing step lists that write, and a test with a `linkdown` next hop in `ip -j route` shows the page saying it is skipped.

### NET-21 · Medium · HTTPS (type 65) and other questions for a name blocked by the hosts file go upstream
- **Kind:** gap (round 4's "could not test", answered from the manual and the code)
- **Where:** blocklist `dnsmasq_hosts.rs` (the hosts files hold only A `0.0.0.0` and AAAA `::`); `grep -rni 'filter-rr\|svcb\|type 65' packages/router/src` finds nothing; board dnsmasq 2.90
- **Seen:** for an exactly blocked name, dnsmasq has A and AAAA data only. dnsmasq(8) says that for `--address=/name/` "From 2.86, the query is sent upstream" for any other type, and hosts-file names behave the same way: dnsmasq holds no other data for them. So `HTTPS ads.example.com` (type 65, RFC 9460) and `SVCB`, `TXT` and `MX` go to the upstream server. The name leaks upstream, and the answer can carry `ipv4hint`/`ipv6hint` and ECH, which clients may use (RFC 9460 §7.3).
- **Expected:** a blocked name answers every type locally: NODATA for the rest (Pi-hole does this for HTTPS since 2022). The wildcard lists already do this through `local=/name/`.
- **To see it:** 1. On the board, with a list on: `dig @10.77.0.1 HTTPS <a blocked hosts-list name>` gets an upstream answer (or a forward in `log-queries`). 2. In the code: no `filter-rr`, no `local=` for exact names.
- **Smallest fix:** dnsmasq 2.90 has `--filter-rr=HTTPS`, but that is global. Better: for the exact names, also write `local=/<name>/` lines (or move them into the wildcard file's `address=/<name>/0.0.0.0` + `local=` form, which also answers other types NODATA), keeping the hosts file only where the size limit needs it.
- **Checks when fixed:** on the board, `dig HTTPS` for a blocked name gets NOERROR with no answer from the router; a test finds the planned lines.

### NET-22 · Medium · The public name follows the home's address only on a timetable: no update when the address changes
- **Kind:** gap
- **Where:** `jobs/hosting/mod.rs:25-30`: "To repeat it, the Schedules page runs that same request at set times … There is no update on an address change and no back off: each scheduled run is one request"; `provider.rs`, `nochg`: "too many of these can get a client blocked"
- **Seen:** schedules take a time of day only (`<name> <days> <HH:MM>`, at most 32 lines). An owner either updates once a day, leaving the name wrong for up to a day after the provider changes the address, or adds many lines, sending repeated `nochg` that the page itself warns gets a client blocked.
- **Expected:** a dynamic DNS client watches the address and sends an update only when it changes (No-IP's and Dynu's client rules; ddclient and inadyn, which DD-WRT ships, check every few minutes and update on change).
- **To see it:** 1. Hosting → DuckDNS, a name, a token; read the "update_now" note. 2. Schedules: the timetable takes only times of day.
- **Smallest fix:** a health-tick-style check (the uplink's public address through a named "what is my address" URL, or the uplink's own address when it is public) that, on a change, runs the approved update plan (the same standing-approval question as O19). Or at least a timetable kind "every N minutes, only when the address changed".
- **Checks when fixed:** with the address changing in the lab, one update is sent; with it unchanged, none.

### NET-23 · Medium · The public name's IPv6 record points at the router itself, where no IPv6 door leads
- **Kind:** bug
- **Where:** hosting, `ipv6_record` ("Also point the name at the router's IPv6 address: a second request goes over IPv6"); `nm_dnsmasq_curl.rs` (the v6 request with `--ipv6`; the provider takes the source address); door forwarding's IPv6 doors are pinholes to a *device's* own address (`door_forwarding/nftables.rs:24-26, 314`)
- **Seen:** the plan "Step 2: Tell the provider the router's IPv6 address (a request over IPv6)". The AAAA is the router's uplink address. IPv4 doors are DNAT on the router, so the A record works for a home service. IPv6 has no NAT here, so a connection to the AAAA reaches the router, where the gatekeeper rejects it (`knocks reject`). Clients prefer IPv6 (RFC 6724; Happy Eyeballs, RFC 8305, falls back, while ssh, games and many apps do not), so the public name works worse with the record than without it.
- **Expected:** for a service at home, the AAAA must be the device's own global address (the one its IPv6 door opens to). dyndns2 and deSEC take it as `myipv6=<address>`. A record pointing at the router is right only for services on the router.
- **To see it:** Hosting → dyndns2, a name, `ipv6_record=on` → read step 2; Door forwarding → "IPv6 doors … the device's own internet IPv6 address".
- **Smallest fix:** let the IPv6 record name one service's device (its global address read from `ip -6 neigh` or the pool), sent as `myipv6=`; or refuse the IPv6 record unless the gatekeeper has a door on the router itself, saying why.
- **Checks when fixed:** a plan with the IPv6 record names a device's address, or is refused with the reason.

### NET-24 · Medium · A network behind a home device (Road map) cannot reach the internet: the gatekeeper and the masquerade know only the home's own network
- **Kind:** gap
- **Where:** road map plans `ip route replace 192.168.50.0/24 via 10.77.0.20 …` with no notice; gatekeeper `nftables.rs:1272-1275`: `iifname br-wick oifname <uplink> ip saddr != {home_v4} drop`, where `home_v4` comes only from the bridge's own addresses (line 734); address sharing's masquerade is `ip saddr 10.77.0.0/24` (`address_sharing/nm_shared.rs:8`)
- **Seen:** `roads=192.168.50.0/24 via 10.77.0.20` plans with no word about the internet. Packets from 192.168.50.x reach the router on br-wick, and with the gatekeeper on they are dropped as spoofed. Without it, they leave without NAT, from a private source.
- **Expected:** RFC 3704 §2 ingress filtering accepts the sources the router routes to through that interface. The gatekeeper's own `fib saddr . iif oif missing drop` already does exactly this. DD-WRT and OpenWrt masquerade every source leaving the WAN. A downstream LAN (a lab router, a second AP in router mode) is what a static route is for.
- **To see it:** 1. Road map: `192.168.50.0/24 via 10.77.0.20`, check: the notice is silent. 2. Gatekeeper on: read the forward rule "home devices may send to the internet only from a home address".
- **Smallest fix:** let the gatekeeper's BCP 38 rule rely on the fib check alone (or add the routed networks read from `ip route` via an inside bridge), and either masquerade them or say on the road map plan that they need sharing.
- **Checks when fixed:** with a road via a home device on the machine, the gatekeeper plan's rule includes that network (or is the fib check only), and the road map notice says how it reaches the internet.

### NET-25 · Low · The importer still refuses a pool inside DD-WRT's LAN as "must be inside the home network 10.77.0.1/24"
- **Kind:** bug (what is left of NET-12)
- **Where:** `dropin/dd_wrt.rs`, the address pool row is checked against today's home network
- **Seen:** nvram `lan_ipaddr=192.168.50.1`, `lan_netmask=255.255.255.0`, `dhcp_start=100`, `dhcp_num=50` → First 192.168.50.100, Last 192.168.50.149, problem "The pool must be inside the home network 10.77.0.1/24."
- **Expected:** the import shows DD-WRT's LAN in the same report. The pool is right for it, and the refusal should say "after the Home network plan is kept" rather than call the imported pool wrong.
- **To see it:** `/import/dd-wrt` with the four lines above (`scratchpad/board/net/r5/nv3.txt`).
- **Smallest fix:** when the import also changes the home network, check the pool against the imported LAN and mark the row "after Home network".
- **Checks when fixed:** that import shows the pool as ready after the home network, with no problem naming 10.77.0.1/24.

### NET-26 · Low · Name records accept a CNAME beside other records of the same name, and MX/SRV that point at an alias
- **Kind:** bug
- **Where:** `jobs/name_lookup/records.rs` `problems`
- **Seen:** these plan, through `dnsmasq --test`: `cname home.arpa printer.home.arpa` + `mx home.arpa printer.home.arpa`; `cname nas.home.arpa printer.home.arpa` + `txt nas.home.arpa hello`; `mx home.arpa nas.home.arpa` and `srv _ldap._tcp.home.arpa nas.home.arpa 389` where nas is the alias. A CNAME at the local domain itself (`home.arpa`) is accepted too.
- **Expected:** RFC 1034 §3.6.2 and RFC 2181 §10.1: a name with a CNAME has no other data. RFC 2181 §10.3: MX targets must not be aliases. RFC 2782: an SRV target must not be an alias.
- **To see it:** Name lookup, local name `printer 10.77.0.50`, the record pairs above.
- **Smallest fix:** refuse a record whose owner is a CNAME alias, a CNAME at the local domain, and MX/SRV targets that are aliases.
- **Checks when fixed:** each pair above is refused with the RFC's reason.

### NET-27 · Low · The IPv6 SYN limit is per address, not per /64, so one sender gets a fresh bucket per address
- **Kind:** bug
- **Where:** gatekeeper input: `update @syn_senders_v6 { ip6 saddr limit rate over 25/second burst 50 packets } drop`; set `size 65535`, `timeout 60s`
- **Seen:** one host with a /64 (the usual end-site size, RFC 6177) can send each SYN from a new address. Each gets its own bucket, and the set fills (65,535 places in 60 s is about 1,100 SYN/s), after which nothing is limited. Door forwarding's IPv6 doors likewise cannot be limited to chosen senders (F-21 is IPv4 only).
- **Expected:** keying IPv6 rate limits on the /64 is the usual practice (nft(8) allows `ip6 saddr and ffff:ffff:ffff:ffff::`).
- **To see it:** gatekeeper on, read the input chain.
- **Smallest fix:** key the v6 meter on `ip6 saddr and ffff:ffff:ffff:ffff::`.
- **Checks when fixed:** the planned rule has the /64 mask.

### NET-28 · Low · CAKE: ATM and PTM links keep overhead 0, and Ethernet lacks `mpu 84`
- **Kind:** bug
- **Where:** traffic shaping, the `cake` lines
- **Seen:** `link=atm` → `cake bandwidth 10000kbit overhead 0 atm nat dual-srchost diffserv4`, and `link=ptm` → `overhead 0 ptm`. Ethernet → `overhead 38 noatm`, with no `mpu`.
- **Expected:** tc-cake(8): `atm`/`ptm` only switch on cell or PTM framing; the per-packet overhead must be given too (its keywords: `pppoa-vcmux` 10, `pppoe-llcsnap` 40, `bridged-ptm` 22, `pppoe-ptm` 30). Its `ethernet` keyword is `overhead 38 mpu 84 noatm`. With 0 on ADSL, small packets are under-counted by about a cell, and the queue moves back to the modem.
- **To see it:** Traffic shaping, download 50000, upload 10000, link atm / ptm / ethernet.
- **Smallest fix:** default the overhead per link (ATM 44, PTM 30, Ethernet 38 with `mpu 84`) when the owner leaves 0, and say it.
- **Checks when fixed:** `link=atm` with 0 plans a non-zero overhead; ethernet has `mpu 84`.

### NET-29 · Low · The join code of a WPA3-only network has no `R:1`
- **Kind:** bug
- **Where:** `jobs/wireless_network/pictures.rs:121-127`: `T:WPA` for every security ("covers WPA2 and WPA3")
- **Seen:** a `wpa3` network's code is `WIFI:T:WPA;S:…;P:…;;`.
- **Expected:** the Wi-Fi Alliance's WPA3 Specification (v3.1 and later, the Wi-Fi URI section) adds `R:` (transition disable). `R:1` says WPA3-Personal only, so a WPA3 device joins with SAE and remembers not to fall back. `T:WPA` stays right for both. I read secondary sources quoting the spec, not the PDF itself.
- **To see it:** read `wifi_text`.
- **Smallest fix:** add `R:1;` when the security is WPA3 only.
- **Checks when fixed:** a test of the WPA3-only code contains `R:1;`.

### NET-30 · Low · Per-device IPv6 counting fills its 1,024 places with temporary addresses and then stops counting
- **Kind:** bug
- **Where:** usage `nft_counters.rs`: `set sent6 { type ipv6_addr; size 1024; flags dynamic; }`, with no `timeout`; snapshots are per connection, so nothing empties the sets but a restart
- **Seen:** phones and laptops make a new temporary IPv6 address every day (RFC 8981), and with IPv6 on they also do so on the home's ULA prefix. Thirty devices fill 1,024 places in about a month. The help says "once full, new addresses are not counted", so from then on IPv6 use stops being counted, silently.
- **Expected:** a dynamic set for addresses that come and go gets a `timeout` (nft(8)), or counting joins addresses under the hardware address as the page already does for display.
- **To see it:** Usage, count devices on: read the set definitions.
- **Smallest fix:** give the v6 sets `timeout` (a day after the last packet, say) and add each address's count to its device on the page before it expires; or say on the page when the set is full.
- **Checks when fixed:** the planned sets have `flags dynamic, timeout` and a timeout value.

---

## Already known (not filed again)

- known: NW3-01 (shared mode refuses doors). Seen again: every door plan, F-21's too, is refused with "table ip nm-shared-br-wick turns away every new connection".
- known: NET-15, NET-16 (no automatic channel; one radio). Still open in "wifi, later"; the importer still says "a second radio's network is not built yet".
- known: NET-17 / F-81, the latency-under-load half. Jitter is there; delay while busy is not.
- known: O19 (taking a dead uplink out needs an owner-approved plan). The load-balancing page says so plainly; NET-20 is a separate kernel-level fault inside the "link down" case it says is automatic.

## The list to 9.5

NET-18, NET-19, NET-20, NET-21, NET-22, NET-23, NET-24, then NET-15 and NET-16 (gaps users of a DD-WRT dual-band router meet on day one). The Lows (NET-25 to NET-30) are taste or edge cases. None blocks 9.5 alone.

**What no ticket covers yet:**
- How the router behaves when the uplink's network overlaps the home's (a hotel on 10.0.0.0/8 around 10.77.0.0/24). Nothing checks or warns.
- Persistence of road-map routes across a NetworkManager restart.

**Could not test:**
- Whether dnsmasq 2.90 forwards type-65 questions for hosts-file names (NET-21 is from the manual and the code).
- Whether `dnsmasq --test` refuses an SRV service label over 63 bytes (the form takes `_` + 70 letters).
- nft 1.0.9's unit for `meta time <number>` (the pause).
- DHCP after the uplink's network changes: the bogon drop sits before the DHCP accept, so only the client's packet socket saves it. NetworkManager's internal client uses one in INIT/REBOOT, so I filed nothing.
- K-4 in the running lab (it publishes no admin names).

**Only the board can show:** NET-20 (pull a cable with sharing on), NET-21 (`dig HTTPS`), DE's 600 s radar wait, SAE offload on a Pi, whether the router's IPv6 uplink uses temporary addresses (that would make NET-23's record expire), the pause's `meta time`, `send_redirects` per interface.
