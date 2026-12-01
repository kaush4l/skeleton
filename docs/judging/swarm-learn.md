# Swarm: learn (the networking course for children)

Member: learn (worktree `wick-router-s1`, branch `dev/swarm-learn`, from `af11ea6`). The
owner's words: "Use this project as a manual to teach kids everything about networking. The
documentation lives in a docs folder. Also explain every concept present."

Docs only: no Rust, layout, fixture or manual file changed. `GLOSSARY.md` changed only by adding
one section at its end.

## 1. What was built

`docs/learn/`, a course for ages about 10 to 14, with wick-router as the textbook and the
simulated router as the lab:

| File | Teaches |
|---|---|
| `README.md` | The course map; how to run the lab (`cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199`, from the README) and what observe mode promises; what the pretend router is; every lesson with what it teaches; which lesson explains which page (all 28 jobs and `/lifecycle`). |
| `01-what-is-a-network.md` | Devices, links, protocols, the router, home network and uplink, the internet; the 28 jobs; finding your way in the lab (status page, now cards, layouts, places, old names, sections, On this page, Not here, the guide); how the simulated machine pretends (fixtures, stand-ins, showcase board). |
| `02-bits-bytes-packets.md` | Bits, bytes, hex, packets, headers, frames, MTU (1500, 1492, 1280), bits vs bytes per second; the 102-byte wake-up packet counted in the code. |
| `03-cables-and-radio-waves.md` | Ethernet, ports, switches and bridges, spanning tree, VLAN tags and VLAN ports; the four uplink roads (cable, PPPoE, phone over USB, someone else's Wi-Fi), provider VLAN, MAC clone. |
| `04-wi-fi.md` | Frequencies and channel formulas, why only 1, 6, 11 do not overlap (drawn to scale), 2.4 vs 5 GHz, width vs speed vs stability, 80 MHz blocks, channel 165, radar channels (60 s), dBm and mW, signal words (-60/-70), noise and SNR, transmit power and legal limits, the survey and "quietest channel", WPA2/WPA3/transition/PMF, guest Wi-Fi, 802.11k/v/r, Enterprise/RADIUS. |
| `05-addresses.md` | MAC (U/L and I/G bits), IPv4, subnets, masks, network and broadcast addresses, private ranges, shared space, the address plan and overlap check, other home networks. |
| `06-dhcp.md` | DISCOVER/OFFER/REQUEST/ACK, leases and renewal, the range, fixed addresses, DHCP options, the router as DHCP client, NetworkManager's shared mode and wick's shared folders. |
| `07-names-and-dns.md` | DNS, records, cache, upstream, `home.arpa`, rebinding protection, DNSSEC and the trust anchors, DoT, DoH (not built), forced DNS, hosting, dynamic DNS, reverse proxy (later). |
| `08-the-routers-job.md` | Routing tables, longest-prefix match, default route, costs, tables, policy routing, rule numbers, else block, marks and wick's mark bits, roads back. |
| `09-sharing-one-address.md` | Ports, NAPT/masquerade, conntrack and its timeouts, MSS clamping, DNAT, DMZ, hairpin, double NAT and CGNAT, 1:1 NAT and SNAT. |
| `10-the-firewall.md` | Zones, input/forward, stateful filtering, default deny, admin doors, own and foreign tables, drift, the first and fallback guards, kernel switches, the guest wall, access rules and the day clock, address lists, logging. |
| `11-ipv6.md` | 128-bit addresses, /64, ULA, RA and SLAAC, router lifetime 0, RFC 9096 lifetimes, DHCPv6 modes, prefix delegation, link-local, pinholes and the door mark. |
| `12-tunnels-and-vpns.md` | WireGuard keys (X25519, clamping, base64), AllowedIPs, pre-shared keys, new ends and one-time configs, split/full tunnel, Tailscale, exit nodes, subnet routes, kill switch, parked tunnels, admin tunnels. |
| `13-several-uplinks.md` | Failover by metric, ECMP per flow (never per packet), health checks that take an uplink out, roads back and arrival marks, make before break, the internet check and sign-in pages. |
| `14-speed-and-fairness.md` | Bandwidth vs latency, bufferbloat, CoDel/fq_codel/CAKE, shaping both ways through IFB, line overhead, DSCP priority classes, device limits, "watched". |
| `15-blocking-ads.md` | The DNS sinkhole, hosts and wildcard lists, licences, the allow list, the router's own needs, what name blocking cannot stop, per-device site blocking, address lists. |
| `16-keeping-the-router-safe.md` | The password and Argon2id, the listen rule and who may connect, re-authentication, TLS, self-signed certificates and fingerprints, HSTS, SSH, MCP tokens and approvals, the root helper, secrets, the journal chain, updates, backups, resets, the gates. |
| `17-watching-the-network.md` | Devices (ARP/NDP, stations, leases), usage counters, snapshots, the connection table, live graphs, diagnostics and the network doctor, health checks and hysteresis, the system log and log server, the battery clock, NTP and the time server, "not known". |
| `18-changing-things-safely.md` | The six stages, the keeper's state machine, impact rated by core from the declaration, the keep window, the pending record, handovers, schedules and their approvals, put back at boot, MCP agents. |

Every lesson has: a story; the real words (plain word first, expert term in bold brackets); an
ASCII diagram; "Try it in the lab"; "Look at the code" with a few verbatim lines explained; "What
wick cannot do" where it applies; five quiz questions; "For grown-ups" with RFC / IEEE / CFR /
NIST references by section; the answers at the bottom.

## 2. How it was checked

- **The lab.** Every "Try it in the lab" step was run on `--machine simulated --dev` on
  127.0.0.1:8301 (settings in the scratchpad folder `swarm-learn/`, stopped by PID), in observe
  mode: pages read as text, and every plan or problem quoted in a lesson made by posting the
  job's form ("Check and show the plan") and reading the reply. Lessons tell readers to use port
  8199, as the README does. Examples: channel 36 moves the 80 MHz centre from 155 to 42;
  channel 52 adds the 60 s radar notice; 165 at 80 MHz and 80 MHz on 2.4 GHz are refused; a
  25 dBm cap on channel 36 is refused at 24 dBm; `192.168.9.1/24` overlaps the hotel's
  `192.168.8.0/22`; DNSSEC writes trust anchors 20326 and 38696; the gatekeeper's plan and its
  lock-out refusal; the exit node needs "Allow carrying all internet traffic"; the address
  pool handover's old way / new way steps; the timetable's two `OnCalendar=` timers; MCP
  `tools/list` answers look, propose, apply, keep, undo.
- **Links.** A shell loop over every `](...)` in `docs/learn/*.md`: 60 relative links (to lessons,
  the glossary, the manual and code files), 0 broken.
- **Code.** Every non-empty line of every ` ```rust ` block in the course (266 lines) was checked
  to appear verbatim in a `.rs` file of the repository: 0 missing.
- **Concepts.** Every bold term of `GLOSSARY.md` as it was at `af11ea6` (234 distinct terms) was
  checked to be explained in bold, as a whole word, in at least one lesson: 0 missing (section 3).
  Every job's `About.expert` was split into its concepts (137 search words, from "spanning tree"
  to "RFC 8908") and each found in a lesson: 0 missing. The eleven the first pass missed were
  added then: reverse proxy, per flow, never packet by packet, RPDB, periodic reboot,
  wifischedule, unattended-upgrades, reboot, UDP port 123, subnet routes, DHCP client.
- **The 28 jobs.** The README's page-to-lesson table was checked mechanically: each page's
  title appears in every lesson it names.

## 3. The concept checklist (concept → lesson)

Every bold term of `GLOSSARY.md` at `af11ea6`, and the lessons that explain it (up to three).

| Concept (GLOSSARY.md) | Explained in lesson(s) |
|---|---|
| a link someone else made | 16 |
| access rules | 10, 15 |
| accounting | 4 |
| actor | 18 |
| address list | 10 |
| address plan | 5 |
| address pool | 6, 18 |
| address sharing | 9, 17 |
| admin access | 16 |
| admin doors | 10 |
| admin tunnels | 12 |
| adopt | 18 |
| agent token | 16 |
| allowance | 18 |
| answers | 18 |
| apply | 18 |
| approval | 16 |
| armed | 17 |
| arrival mark | 13 |
| background unit | 16 |
| backup | 16 |
| backup file | 16 |
| battery clock | 17 |
| before the network | 10 |
| blocklist | 15 |
| body deadline | 16 |
| borrowed hardware address | 3 |
| can run here | 18 |
| command | 18 |
| concept | 18 |
| connection table | 9 |
| content hash | 18 |
| cost | 8, 13 |
| day clock | 10 |
| declaration | 18 |
| device limit | 14 |
| devices | 2, 5, 6 |
| DHCP option | 6 |
| diagnostics | 7, 14, 17 |
| DMZ device | 9 |
| does nothing yet | 10 |
| door | 9 |
| door forwarding | 9, 11 |
| door mark | 9, 11 |
| double NAT | 9 |
| downloaded address list | 10 |
| drift | 10 |
| due note | 18 |
| else block | 8 |
| exit node | 12 |
| factory reset | 16 |
| fail-closed table | 10 |
| fallback guard | 10 |
| fast handover | 4 |
| fingerprint | 16 |
| first guard | 10 |
| fixed address | 6, 9 |
| fixture | 1 |
| forced DNS | 7 |
| foreign table | 10 |
| full tunnel | 12 |
| gatekeeper | 10 |
| gatekeeper banner | 10 |
| gates | 16 |
| guest network | 10 |
| guest wall | 10 |
| guest Wi-Fi | 4 |
| guide | 1 |
| hairpin | 9 |
| handover | 18 |
| health check | 17 |
| health checks | 13, 17 |
| health tick | 17 |
| hidden (in a layout) | 1 |
| home interfaces | 16 |
| home network | 1, 3, 5 |
| hosting | 7, 12 |
| HTTPS only | 16 |
| impact | 18 |
| in flight | 18 |
| ingress device | 14 |
| internet check | 13 |
| IPv6 door | 11 |
| isolated zone | 10 |
| job | 18 |
| journal | 18 |
| journal chain | 16 |
| journal key | 16 |
| keep | 18 |
| keep state | 18 |
| keeper | 18 |
| kernel switches | 10 |
| largest packet | 2 |
| layout | 1 |
| layout mistake | 1 |
| left out at boot | 18 |
| lifecycle | 18 |
| lifecycle view | 18 |
| listen rule | 16 |
| lists to turn away | 10, 15 |
| live graph | 17 |
| load balancing | 13 |
| local domain | 7 |
| local prefix | 11 |
| lock-out check | 10 |
| log server | 17 |
| login on the cable | 3 |
| look | 18 |
| machine | 1 |
| make before break | 13 |
| MCP | 16, 18 |
| mode | 18 |
| name lookup | 7 |
| need | 18 |
| network doctor | 17 |
| new end | 12 |
| next-generation addresses | 11 |
| no-pool drop-in | 6 |
| not here | 1, 4, 14 |
| not known | 17 |
| not offered here | 18 |
| notice | 18 |
| now card | 1 |
| old name | 1 |
| old way / new way | 18 |
| On this page | 1 |
| one-time config | 12 |
| one-to-one address | 9 |
| opened backup | 16 |
| other end | 12 |
| other home network | 5 |
| other network | 5 |
| other zones | 10 |
| own table | 10 |
| owner-only folder | 16 |
| pace | 17 |
| package | 1 |
| page | 1, 13, 15 |
| parameter | 3, 7, 18 |
| parked tunnel | 12 |
| part | 1 |
| pending record | 18 |
| phone over USB | 3 |
| place | 1 |
| plan | 18 |
| pre-shared key | 12 |
| priority classes | 14 |
| priority rule | 14 |
| probe | 17 |
| problem | 6, 18 |
| proposal | 18 |
| provider VLAN | 3 |
| public name | 7 |
| public prefix from the uplink | 11 |
| put back at boot | 18 |
| radar channel | 4 |
| RADIUS server | 4 |
| rated change | 18 |
| re-authentication | 16 |
| rebinding protection | 7 |
| request | 18 |
| reset | 16 |
| restored settings | 16 |
| rewriting rule | 9 |
| road back | 8, 13 |
| road map | 5, 8, 11 |
| road mark | 8 |
| road out | 8 |
| road rules | 8, 10 |
| roads by port or protocol | 8 |
| root helper | 16 |
| routed home network | 5 |
| router announcement | 11 |
| rule number | 8 |
| rules for traffic passing through | 10 |
| schedule approval | 18 |
| schedules | 18 |
| sealed backup | 16 |
| second RADIUS server | 4 |
| secret setting | 16 |
| section | 1 |
| seen | 18 |
| self-signed certificate | 16 |
| settings | 2, 18 |
| shared dnsmasq folders | 6 |
| shared folder | 6 |
| shared road | 13 |
| showcase board | 1 |
| sign-in page | 13 |
| sinkhole | 15 |
| sites kept from one device | 15 |
| snapshot | 17 |
| software and updates | 16 |
| stage | 18 |
| stand-in | 1 |
| status page | 18 |
| step | 18 |
| suggested line | 2, 6 |
| survey | 4 |
| system | 17, 18 |
| the helper's limits | 16 |
| theme | 1 |
| time server | 17 |
| time window | 10 |
| timetable | 18 |
| trade-off | 18 |
| traffic shaping | 14 |
| transmit power | 4 |
| trust anchor | 7 |
| tuning | 18 |
| tunnel | 12 |
| tunnel's own road map | 8 |
| turn it down | 16 |
| turned away lately | 10 |
| undo | 18 |
| uplink | 1, 2, 3 |
| usage | 2, 9, 17 |
| VLAN port | 3 |
| waits for, never needs | 10 |
| wake-up packet | 2 |
| watched | 14 |
| way | 18 |
| way beside | 18 |
| way facts | 18 |
| way note | 18 |
| way parameter | 18 |
| way settings | 18 |
| what changes | 4, 18 |
| who may connect | 16 |
| wick's mark bits | 8 |
| wickd's part | 18 |
| wildcard list | 15 |
| wireless network | 1, 4 |
| zone | 10 |

The 28 jobs, by page (also in `docs/learn/README.md`): Uplink 3, 13; Home network 3, 5; Wireless
network 4; Guest network 4, 10; Next-generation addresses 11; Tunnel 12; Address pool 6; Name
lookup 7; Blocklist 15; Hosting 7, 12; Road map 8; Road rules 8; Load balancing 13; Traffic
shaping 14; Gatekeeper 10; Door forwarding 9, 11; Address sharing 9; Access rules 10, 15; Devices
2, 5, 17; Usage 17; Diagnostics 17; Health checks 13, 17; System 16, 17; Time server 17; Software
and updates 16; Backup 16; Schedules 18; Admin access 16; How a change happens 18.

## 4. Glossary rows added

One new section at the end of `GLOSSARY.md`, "Words added by the networking course", 65 rows,
each with plain word, expert term, meaning and the lesson that explains it: device, link,
network, router, protocol, internet, bit, byte, hex, packet, header, frame, port (on the box),
switch, bridge, spanning tree, VLAN, frequency, channel, channel overlap, channel width, network
name, name call, signal strength, dBm, noise, signal-to-noise ratio, Wi-Fi lock, hardware
address, IP address, subnet, mask, network address, broadcast address, private address, lease,
DHCP client, cache, DNSSEC, DNS over TLS, DNS over HTTPS, longest-prefix match, default route,
packet-size fix, carrier-grade NAT, in and through, default deny, conversation state, link-local
address, router lifetime 0, split tunnel, allowed addresses, kill switch, failover,
conversation, speed, delay, waiting line, bufferbloat, fair queueing, line overhead, allow list,
scrambled copy, interface counters, keep window. No existing row was changed; no cell holds a
`|` (the program's Markdown reader splits on it).

## 5. Decisions to propose

- **P-L1.** The course is reference material, not a job: keep it in `docs/learn/`, not built into
  the binary (it would add about 240 KB). The Guide page could link to it in the repository.
- **P-L2.** A test could keep the course true: every `rust` block line found in the source, every
  relative link resolving, every glossary term explained in some lesson (the three checks of
  section 2, as one `#[test]` reading `docs/learn/`).

## 6. Needs from others

1. **`docs/manual/road-rules.md` line 20** (manual owner): "Tailscale has five on the board (5210
   to 5270)". The recordings (`ip-rule.json`, `ip-6-rule.json`) have four numbers, 5210, 5230,
   5250 and 5270, in each family; and the IPv6 list has no kernel rule 32767 (so "three of its
   own" holds for IPv4 only).
2. **Home network notice** (`jobs/home_network`): changing only the prefix length
   (`10.77.0.1/24` to `10.77.0.1/23`) gives "The router moves from 10.77.0.1 to 10.77.0.1 ... If
   you reach this page at 10.77.0.1, you are cut off". The address does not move; the sentence
   should say only the network grows.
3. **Wi-Fi** (wifi member): 40 MHz on 2.4 GHz is planned without a word; it covers two of the
   three clean channels (1, 6, 11). A notice would teach the trade-off where it is made. Also:
   noise and channel busy time (`iw dev <radio> survey dump`, recorded raw on 2026-12-01) are not
   read yet; lesson 4 says so and quotes the board's -111 dBm.
4. **Name lookup now card** (names owner): "Refuses names that point inside: off (wick has written
   no settings yet)" sits above "On (on by default)". Both are right, but a reader sees a
   contradiction; "on with the first plan" would help.
5. **Admin access in the lab** (engineer / fixtures): "SSH's server is not installed" while `ss`
   shows sshd on port 22, because `/etc/ssh/sshd_config` was never recorded and the simulated
   machine answers "no such file". It should say "not known", or the file needs a stand-in
   recording.
6. **Lab fixtures** (whoever owns `simulated.rs` and the fixtures): `modinfo` was not recorded, so
   traffic shaping's queues cannot be planned in the lab ("could not tell"), and no job settings
   files exist in the simulated `/etc/wick`, so a backup cannot be tried. Synthetic answers
   marked as such would let lessons 14 and 16 show those plans.
7. **Plan diffs** (ui / core): in a file that holds a secret, every setting the new file no
   longer has shows as `name=(hidden)` (`core/src/screen.rs`, rule 3), so moving the Wi-Fi to
   2.4 GHz shows `- ieee80211ac=(hidden)`. Safe by design; lesson 4 explains it, but the page could
   say why in one line.

## 7. Gates

`scripts/check.sh` passed (exit 0) with the course and the glossary section in place: rustc
1.100.0, formatting, clippy `-D warnings`, 1,479 tests passed (0 failed), the board build.
Supply chain: not checked here (cargo-deny and cargo-audit are not installed; the script says
so). No Rust changed.

Board binary (`aarch64-unknown-linux-musl`, release): **6,949,808 bytes before** (built at
`af11ea6` with the old `GLOSSARY.md`), **6,958,576 bytes after** (+8,768: the glossary is built
into the guide with `include_str!`), budget 8,000,000. The course itself is not in the binary.
