# Learn networking with wick-router

This is a course about networks for anyone aged about 10 to 14 (and for grown-ups
who want to start at the beginning). The textbook is this project: a router whose
code is written to be read. The lab is the same router running on a computer as a
**pretend router**, so you can look at everything and try changes without touching
any real network.

Every lesson starts with a story, then gives the real words, a picture, things to
try in the lab, a few lines of the real code, a short quiz, and notes for grown-ups
with the standards behind every fact.

## How to use this course

- Read the lessons in order: each one uses words from the ones before.
- Every new word comes in plain language first, with the expert term in brackets
  after it, like this: the house number (**IP address**). Both are in the
  glossary, [`GLOSSARY.md`](../../GLOSSARY.md), and in the lab under **Guide**.
- Try every "Try it in the lab" step. Looking is half the learning.
- Answer the quiz before you look at the answers at the bottom.
- The "Look at the code" parts show a few lines of Rust, the language wick-router is
  written in. You do not need to know Rust: each line is explained in plain words.
  You will see that the code says the same thing as the story.

## The lab: a pretend router on your computer

wick-router can run in two ways. On the real router board it drives the real
network. On a laptop, with `--machine simulated`, it answers every question from
**recordings** made on the real board (the board's own outputs, with private values
replaced by harmless stand-ins). Nothing it does leaves your computer.

You need Rust installed (a grown-up can help: <https://rustup.rs>). Then, in the
project's folder, type:

```sh
cargo run -p wickd -- --machine simulated --dev --listen 127.0.0.1:8199
```

- `--machine simulated` means "pretend": answers come from recordings. **Always type
  it.** Without it, wickd tries to drive the computer it runs on.
- `--dev` switches the login off. It only works together with `--machine simulated`.
- `--listen 127.0.0.1:8199` means "answer only on this computer, at door 8199".

The first time, building takes a few minutes. When it says
`wickd: serving http://127.0.0.1:8199/`, open <http://127.0.0.1:8199/> in a web
browser. You see the **status page**. To stop the lab, press `Ctrl` and `C` in the
window where it runs.

The lab starts in **observe mode**: it looks and makes plans, but it never applies
them. Every page says "observe mode: nothing on the machine is changed" at the top.
So you can press **Check and show the plan** on any page as often as you like: you
see exactly what the router *would* do, step by step, and nothing happens. When a
plan page ends with "apply is off", that is the lab keeping its promise.

The lab keeps its own notes in a folder called `wickd-simulated` in your computer's
temporary folder. Delete that folder to start afresh.

### What the pretend router is

The recordings come from one real board: a small Linux computer that runs Ubuntu.
In the lab it:

- sends its own Wi-Fi called **Wick** on channel 149 (5 GHz), with one phone
  (`pixel-9`) joined;
- has a home network `10.77.0.0/24`, with the router at `10.77.0.1`;
- gets its internet by joining a hotel's Wi-Fi called **Hotel-Guest**, where it has
  the address `192.168.10.212` and the hotel's router is `192.168.8.1`;
- has a private tunnel (Tailscale) to the owner's other computer, `studio`.

You will meet each of these in the lessons.

### How the lessons stay true

A lab step ends with a hidden mark, `<!-- lab: job | setting=value -->`. A test
builds that job on the pretend router, types what the mark says, and looks for each
"quoted" phrase of the step in the job's page and plan. A step that tries two things
has two marks. A step about the server's own pages (the status page, the layouts,
the live graph, "How a change happens", MCP) has no mark: a job's page cannot show
them. When the pretend router changes, the test names each step it no longer bears
out.

## The lessons

| # | Lesson | What it teaches |
|---|---|---|
| 1 | [What a network is](01-what-is-a-network.md) | Devices, links, a router, the home network and the uplink; the internet as a network of networks; how the lab is laid out (jobs, pages, layouts, the guide). |
| 2 | [Bits, bytes and packets](02-bits-bytes-packets.md) | Bits and bytes, hexadecimal, packets and frames, headers, the largest packet (MTU), and a real packet you can count: the wake-up packet. |
| 3 | [Cables and radio waves](03-cables-and-radio-waves.md) | Ethernet cables, ports, switches and bridges, spanning tree, VLAN labels, and the router's own road out: a cable, a login on the cable (PPPoE), a phone over USB, or someone else's Wi-Fi. |
| 4 | [Wi-Fi](04-wi-fi.md) | Frequencies and channels, why channels overlap, 2.4 GHz against 5 GHz, width against speed against stability, radar channels, signal and noise in dBm, transmit power, the survey, WPA2 and WPA3, guest Wi-Fi, roaming and Enterprise logins. |
| 5 | [Addresses](05-addresses.md) | Hardware (MAC) addresses, IPv4 addresses, private ranges, subnets and masks, network and broadcast addresses, why two networks must never overlap, more than one home network. |
| 6 | [Getting an address: DHCP](06-dhcp.md) | How a device asks for an address (DISCOVER, OFFER, REQUEST, ACK), leases, the pool's range, fixed addresses, and DHCP options. |
| 7 | [Names and DNS](07-names-and-dns.md) | Turning names into addresses, the cache, local names (`home.arpa`), rebinding protection, DNSSEC, DNS over TLS and over HTTPS, forced DNS, and names for services at home (hosting, dynamic DNS). |
| 8 | [The router's job: roads](08-the-routers-job.md) | Routing tables (the road map), longest-prefix match, the default route, costs (metrics), more than one map, road rules (policy routing) and marks. |
| 9 | [Sharing one address](09-sharing-one-address.md) | NAT and ports (doors), the caretaker's notebook (connection tracking), port forwarding, the DMZ, hairpin, double NAT and carrier-grade NAT, the packet-size fix. |
| 10 | [The firewall](10-the-firewall.md) | Zones, in and through (input and forward), stateful filtering, default deny, the admin doors, the first guard, the guest wall, access rules with time windows, address lists. |
| 11 | [IPv6](11-ipv6.md) | Why IPv6, 128-bit addresses, prefixes and /64, local prefixes (ULA), router announcements and SLAAC, DHCPv6, prefix delegation, and IPv6 doors (pinholes). |
| 12 | [Tunnels and VPNs](12-tunnels-and-vpns.md) | WireGuard and its keys, allowed addresses, split and full tunnels, Tailscale and exit nodes, the kill switch, reaching home from outside. |
| 13 | [More than one uplink](13-several-uplinks.md) | Failover by cost, sharing per conversation (ECMP), why never packet by packet, health checks that take a dead uplink out, roads back, sign-in pages. |
| 14 | [Speed and fairness](14-speed-and-fairness.md) | Bandwidth and latency, bufferbloat, queues and fair queueing (CoDel, fq_codel, CAKE), shaping both ways, line overhead, priority labels (DSCP), device limits. |
| 15 | [Blocking ads and bad sites](15-blocking-ads.md) | The DNS sinkhole, blocklists, wildcard lists, the allow list, what blocking by name can and cannot stop, and blocking whole addresses instead. |
| 16 | [Keeping the router itself safe](16-keeping-the-router-safe.md) | The admin password and how it is stored, where the pages answer, HTTPS and certificates, SSH, tokens for AI helpers, the root helper, updates, backups and resets. |
| 17 | [Watching the network](17-watching-the-network.md) | Who is connected, how much each device used, health checks, the network doctor (ping, trace, look up), logs, the clock and time servers. |
| 18 | [How wick changes things safely](18-changing-things-safely.md) | The six stages: look, choose, check, plan, apply, keep or undo; impact, the keep window, the journal, ways and handovers, schedules, and AI agents. |

One more page, to read any time: [What flashing is](flashing.md), about putting new software on a
router.

## Which lesson explains which page

Every page of the lab (every **job**) is explained somewhere in the course. Its own
chapter of the manual, in [`docs/manual/`](../manual/00-how-to-read.md), goes deeper.

| Page in the lab | Lessons |
|---|---|
| Uplink | 3, 13 |
| Home network | 3, 5 |
| Wireless network | 4 |
| Guest network | 4, 10 |
| Next-generation addresses | 11 |
| Tunnel | 12 |
| Address pool | 6 |
| Name lookup | 7 |
| Blocklist | 15 |
| Hosting | 7, 12 |
| Road map | 8 |
| Road rules | 8 |
| Load balancing | 13 |
| Traffic shaping | 14 |
| Gatekeeper | 10 |
| Door forwarding | 9, 11 |
| Address sharing | 9 |
| Access rules | 10, 15 |
| Devices | 2, 5, 17 |
| Usage | 17 |
| Diagnostics | 17 |
| Health checks | 13, 17 |
| System | 16, 17 |
| Time server | 17 |
| Software and updates | 16 |
| Backup | 16 |
| Schedules | 18 |
| Admin access | 16 |
| This board | 1, 3 |
| How a change happens (`/lifecycle`) | 18 |

## For grown-ups

- Facts in the lessons are checked against the code in this repository and the
  manual chapters, and each lesson's "For grown-ups" part names the standard (RFC or
  IEEE document) and section behind them. Where wick-router cannot do something, the
  lesson says so.
- The deeper reference is the manual: one chapter per job in `docs/manual/`, each
  with "How it really works", every setting, the exact commands Apply runs, and its
  sources. The research notes behind the manual are in `docs/research/`.
- Every "Try it in the lab" step was run on the simulated machine on 2026-12-01; the
  numbers quoted come from the board's recordings in `packages/router/fixtures/board/`.
