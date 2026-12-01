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
meters only in the router's memory, never in a file, and keeps no history.
Turn per-device counting on only if the household agrees.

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

## The ways

Two ways do this job. On the board, the first one is in use.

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

### Connection counters (ip -s link)

Trade-off: free and always there, and changes nothing; counts per connection
only, never per device.

- Needs: `ip` (`apt install iproute2`).
- Reads: `ip -j -s link` and the routes.
- Writes nothing. "Count each device" is refused with this way.

## What this page shows

- **Each connection, since it came up**: received and sent, the uplink
  marked, bridge ports shown with their bridge.
- **Each device** (when counting): its hardware address, its addresses,
  what it received and sent, busiest first.
- **Not yet**: history by day and month, a period that starts on a chosen
  day, flow counting and live rates.

## Settings

### Way

There is no way choice on the form. Switching ways needs a handover plan
(stop one program, start the other), which is not written yet, so the way is
the one wickd found running when it first started; a hand edit of `"way"` in
the settings file does not switch either (see the Wireless network chapter,
"The ways"). On a machine with nftables that is the per-device way, with counting off. Expert note: implementation.

### Count each device

On: the router keeps one counter per device address, in its memory only.
Off removes the counting table and forgets every count. Expert: nftables
dynamic sets with per-element counters.

### Counted networks

The home networks whose devices are counted, by connection name, separated
by spaces: `br-wick`. Not the uplink: its traffic belongs to the home
devices behind it. Expert: the `iifname`/`oifname` of the counting rules.

### Most device addresses counted

How many addresses each of the four sets holds. A device with several
addresses takes several places. Unit: addresses. Default 1024, from 16 to
65536.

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

(and the same for `got4`, `sent6`, `got6`). The chain's policy is accept: it
never turns traffic away. It runs at `filter + 10`, just after the
firewall's own chains (the gatekeeper, the guest wall, access rules, all at
`filter`): a packet one of them dropped is gone, so it is never counted as
used. It is still rated high impact, like every load of
a firewall table. Undo removes the table (or loads the old file). Turning
counting off removes the table and its file; every count is forgotten.

With the connection-counters way, nothing runs.

## Safety notes

- Per-device usage is personal data (K-01, K-02): kept only in the kernel's
  memory, never written to disk by wick, no history. An agent reading this
  page through MCP sees it too; asking the owner's consent first is not
  built yet (D-10).
- The counting chain only counts; it cannot cut anyone off.
- A device with a new private hardware address counts as new (K-04).

## Sources

- nftables wiki, Counters and Sets: https://wiki.nftables.org/
- nft(8), sets and the `update` statement, Ubuntu 24.04:
  https://manpages.ubuntu.com/manpages/noble/man8/nft.8.html
- nlbwmon, the OpenWrt flow-counting model: https://github.com/jow-/nlbwmon
