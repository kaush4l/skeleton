# Usage

Every connection of the router has a meter, like the water meter of a
house. Each byte that comes in or goes out makes it tick up. The uplink's
meter says how much the whole home downloaded and uploaded since the router
started. Reading the meters costs nothing.

"But who used it all?" To know that, the router needs one meter per device.
It can keep a small list in its firewall: one line per device address, and a
meter on each line. Every packet that passes the router adds to its
device's meter.

The meters only see what passes through the router. When two devices at
home talk to each other (a phone casting to the TV), they talk directly,
and no meter ticks. The meters start again from zero when the router
restarts. And a phone that makes up a new hardware address looks like a new
device.

Who used how much, and when, is personal. So wick keeps the per-device
meters only in the router's memory, never in a file. Turn per-device
counting on only if the household agrees.

The router can also write the connections' meters down once a day, like
reading the water meter on the first of each month: then this page adds up
how much each connection carried in each month (per connection, never per
device). And it can show the conversations passing through it right now:
which device talks to which address. That list is personal too, so it is
off until you turn it on.

## How it really works

- **Interface counters.** The kernel counts bytes and packets for every
  interface, 64-bit (`stats64` in `ip -j -s link`, the same numbers as
  `/proc/net/dev`). On the uplink, received (rx) is downloaded and sent
  (tx) uploaded.
- **Per-device counters.** wick's table `table inet wick_usage` holds four
  dynamic sets: home-side addresses that sent and that received, IPv4 and
  IPv6. A chain on the `forward` hook runs, for each packet from a counted
  network, `update @sent4 { ip saddr counter }`: the address goes into the
  set if it is not there yet, and the packet is added to that element's own
  counter. `nft -j list ruleset` lists every element with its counter.
- **Joining addresses.** A device may have one IPv4 address and several
  IPv6 ones (temporary privacy addresses). The neighbour table (`ip -j
  neigh`) says which hardware address answered for each, so their counts are
  added under one device.
- **Limits.** Bridged traffic between home devices is not forwarded, so not
  counted. A set holds at most "Most device addresses counted" elements;
  when full, new addresses are not counted. Loading the table again, or a
  restart, starts every counter from zero.
- **History by month** (row 91; DD-WRT's "Traffic by Month", OpenWrt's
  vnstat). A snapshot is `wickd usage-snapshot <months>`: it reads
  `/proc/net/dev` (proc(5)) and adds one line per connection,
  `<seconds since 1970> <interface> <bytes received> <bytes sent>`, to
  `/var/lib/wick/usage/history` (owner-only), forgetting lines older than
  "Months of history kept" (30-day months) and keeping at most 25,000.
  It refuses while the clock reads before 2026: the board has no battery
  clock and reads 1970 until it has synced (docs/standard.md L-08). The
  page adds up each month (UTC) from the differences between snapshots of
  the same connection; when a counter went down, the router or the
  connection restarted, and what it shows is counted from zero. Traffic
  between the last snapshot and a restart is lost, so a snapshot every
  night loses at most a day. A plan that runs a program with the same
  words each night fits a timetable line's approval every time (A49).
- **The connection table** (row 92; DD-WRT's "IP Connections", LuCI's
  "Realtime Graphs, Connections"). Netfilter's connection tracking keeps
  one entry per conversation so replies find their way back through
  address sharing. `/proc/sys/net/netfilter/nf_conntrack_count` and
  `nf_conntrack_max` say how full the table is (anyone may read them);
  when it is full, new conversations are dropped. `/proc/net/nf_conntrack`
  lists the entries (root only, read through the root helper), one line
  each: family, protocol, seconds left, TCP state, then the original
  direction's `src= dst= sport= dport=` (and `bytes=` when
  `nf_conntrack_acct` is on), then the reply's. The page keeps the original
  direction: who started it, and to where. The `conntrack` tool is not on
  the board, and is not needed.

## The ways

Two ways do this job. On the board, the first one is in use.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
**Way** (under Advanced details) moves the job between them in one plan
(architecture A67, A102): to the connection counters, the counting table is
removed (undo loads it again from its file); to the per-device counters,
Count each device must be on, and the table is loaded.

### Per-device counters (nftables)

Trade-off: counts each device as well as each connection, with nothing new
to install; the counts live only in memory, start again at every load or
restart, and are personal data.

- Needs: `nft` (`apt install nftables`).
- Reads: `ip -j -s link`, the routes (which connection is the uplink),
  `nft -j list ruleset` (needs root), its own file, `/etc/nftables.conf`,
  and `ip -j neigh`.
- Writes: `/etc/wick/nftables/wick_usage.check` and
  `/etc/wick/nftables/wick_usage.nft`.
- Both ways also read the connection table (`/proc/sys/net/netfilter/
  nf_conntrack_count` and `_max`, and `/proc/net/nf_conntrack` when the list
  is on) and the history, and run `wickd usage-snapshot <months>` when a
  snapshot is asked for (low impact).

### Connection counters (ip -s link)

Trade-off: free and always there, and changes nothing; counts per connection
only, never per device.

- Needs: `ip` (`apt install iproute2`).
- Reads: `ip -j -s link` and the routes.
- Writes nothing but the history, through `wickd usage-snapshot`. "Count
  each device" is refused with this way.

## What this page shows

- **Each connection, since it came up**: received and sent, the uplink
  marked, bridge ports shown with their bridge, and a link to **live
  speed** (row 96): wickd's own page `/graphs` draws each connection's
  speed received and sent over the last minutes as a picture (SVG),
  busiest first, and reloads itself every 10 seconds (`<meta
  http-equiv="refresh">`, no script). Each reload reads `ip -j -s link`
  once; speed is the difference in bytes x 8 / the seconds between two
  readings. wickd keeps the last 60 readings in memory only while someone
  watches, and nothing is written down.
- **Each device** (when counting): its hardware address, its addresses,
  what it received and sent, busiest first.
- **Traffic by month**: per connection, newest month first, the uplink
  marked; when the last snapshot was taken; a button that writes the
  nightly timetable line into the Schedules page's form
  (`usage-day daily 23:55 usage snapshot=on`), for you to check and apply.
- **Conversations through the router now**: how full the connection table
  is, and the list when "Show the connection list" is on: protocol, from
  (address and door), to, TCP state, bytes when the kernel counts them.
- Not built: a period that starts on a chosen day (months are calendar
  months, UTC), and per-flow counting by application (the nlbwmon model).

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `uplink_received` | Received through the uplink | WAN rx bytes (since the link came up) | bytes |
| `uplink_sent` | Sent through the uplink | WAN tx bytes (since the link came up) | bytes |
| `devices_counted` | Devices counted | hosts in the per-device counter table | a state, in words |
| `most_by_one_device` | Most used by one device | largest per-host byte count (in and out) | a state, in words |
| `conversations` | Conversations now | conntrack entries | count |
| `conversation_table_full` | How full the conversation table is | conntrack entries over nf_conntrack_max | a share, in tenths of a percent |
<!-- end of the numbers -->

Beside them, the page shows these facts: each connection's bytes received and sent since it came up, each device's bytes when counting is on, and how full the connection table is.

## Settings

### Way

Which way counts: the per-device counters (nftables) or the connection
counters (`ip -s link`). Choosing the other makes one handover plan (see
"The ways"); moving to the per-device counters needs Count each device on.
Default: the way found running when wickd first started; on a machine where
none runs yet, the first that can run here, `nft-counters` (Per-device
counters (nftables)). Expert note: a handover plan between two ways of one
job (architecture A67).

### Count each device

On: the router keeps one counter per device address, in its memory only.
Off removes the counting table and forgets every count. Default: off.
Expert: nftables
dynamic sets with per-element counters.

### Counted networks

The home networks whose devices are counted, by connection name, separated
by spaces: `br-wick`. Not the uplink: its traffic belongs to the home
devices behind it. Expert: the `iifname`/`oifname` of the counting rules.

### Show the connection list

On: the page lists every conversation passing the router now, which device
talks to which address and door. Personal, so off by default; nothing is
stored, and showing it runs nothing. It is an advanced setting, so changing
it is high impact: an agent may propose it, but it waits for your approval
(round-3 judging WB3-08), and only then does an agent's look see the list.

### Add the counters to the history now

A request, never stored: Apply adds every connection's counters to the
monthly history once. A timetable line asks for it each night. Default: off.

### Most device addresses counted

How many addresses each of the four sets holds. A device with several
addresses takes several places. When a set is full, a new address there is
not counted: the set's `update` cannot add it, the packet goes on as before
(the chain only counts), and the page shows a "full" badge naming the set
(networking NET-30). Unit: addresses. Default 1024, from 16 to 65536.

### Forget a silent IPv6 address after

Phones and laptops make a new private IPv6 address every day (RFC 8981),
so the two IPv6 sets forget an address that has sent and received nothing
for this long, with its count: `flags dynamic, timeout; timeout 24h;`
(nft(8), "Sets": `timeout` flag and value; each packet's `update` starts the
time again). Without it, thirty devices would fill 1024 places in about a
month and IPv6 would stop being counted. The IPv4 sets keep their addresses.
Unit: hours. Default 24, from 1 to 720.

### Months of history kept

How many months the history keeps; each snapshot forgets older lines (a
month is 30 days here). Unit: months. Default 13, from 1 to 120.

### Most connections listed

The connection list shows at most this many conversations. Unit:
connections. Default 200, from 10 to 5000.

## Exactly what Apply does on the board

Turning counting on:

1. Write `/etc/wick/nftables/wick_usage.check` and run
   `nft -c -f /etc/wick/nftables/wick_usage.check` (low impact).
2. Write `/etc/wick/nftables/wick_usage.nft` and run
   `nft -f /etc/wick/nftables/wick_usage.nft`:

```
set sent4 {
	type ipv4_addr; size 1024; flags dynamic;
}
chain count {
	type filter hook forward priority filter + 10; policy accept;
	iifname "br-wick" update @sent4 { ip saddr counter } comment "count what each home device sends"
}
```

(and the same for `got4`; `sent6` and `got6` add `flags dynamic, timeout;
timeout 24h;`). The chain's policy is accept: it
never turns traffic away. It runs at `filter + 10`, just after the
firewall's own chains (the gatekeeper, the guest wall, access rules, all at
`filter`): a packet one of them dropped is gone, so it is never counted as
used. It is still rated high impact, like every load of
a firewall table. Undo removes the table (or loads the old file). Turning
counting off removes the table and its file; every count is forgotten.

With the connection-counters way, nothing runs.

A snapshot, with either way, is one low-impact step with no undo:

```
/usr/local/bin/wickd usage-snapshot 13
```

It runs as root through the helper, which checks it against the way's
declaration. Showing or hiding the connection list runs nothing.

## Safety notes

- Per-device usage is personal data (K-01, K-02): kept only in the kernel's
  memory, never written to disk by wick, no per-device history. An agent
  sees this page (through MCP or the API) only with a token you let see who
  is at home when you made it (`people_tokens` in `wickd.json`); any other
  token is refused, and every such read is written in the journal (D-10).
- The monthly history is per connection, never per device, and owner-only
  on disk. The connection list is off until you turn it on, and never
  written down.
- The counting chain only counts; it cannot cut anyone off.
- A device with a new private hardware address counts as new (K-04).

## Sources

- nftables wiki, Counters and Sets: https://wiki.nftables.org/
- nft(8), sets and the `update` statement, Ubuntu 24.04:
  https://manpages.ubuntu.com/manpages/noble/man8/nft.8.html
- nlbwmon, the OpenWrt flow-counting model, `README.md`, "Description"
  (counts from conntrack entries, by address, hardware address and port
  numbers, one database per monthly interval): https://github.com/jow-/nlbwmon
- proc(5), `/proc/net/dev`: https://man7.org/linux/man-pages/man5/proc_pid_net.5.html
- The kernel's connection tracking: Documentation/networking/nf_conntrack-sysctl.rst
  (`nf_conntrack_count`, `nf_conntrack_max`, `nf_conntrack_acct`) and
  `net/netfilter/nf_conntrack_standalone.c` (`ct_seq_show`, the line format)
