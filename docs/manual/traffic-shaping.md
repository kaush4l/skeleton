# Traffic shaping

Your internet line is like a pipe. When someone at home starts a big
download, the pipe fills up, and the internet provider's box keeps a long
waiting line of packets in front of it. Your video call's packets have to
wait at the back of that line. The picture freezes and voices lag. People
call this "bufferbloat".

The fix sounds odd: the router sends and receives a little **slower** than
the line can carry. Then the waiting line forms in the router instead of the
provider's box, and the router is fair about it: every conversation gets a
small, quick turn. Calls and games stay smooth, and the download still
finishes nearly as fast.

You tell this page the speed of your line (measure it first), and it shapes
to a little below that.

## How it really works

This is smart queue management (SQM) on the uplink. Linux queues packets in
front of every interface in a queue discipline ("qdisc"); the root one
decides what leaves first. Shaping replaces the uplink's root with one that
holds a rate.

- **Uploads** leave through the uplink, so its root qdisc shapes them.
- **Downloads** arrive, and Linux can only queue what leaves. So everything
  arriving on the uplink is redirected (a `matchall` filter with a `mirred`
  action, tc-mirred(8)) into an IFB device, `wick-ifb`, whose root qdisc
  shapes it as it "leaves" towards the home.
- **Active queue management** keeps each queue short: CoDel (RFC 8289)
  drops or marks packets that waited longer than a target (5 ms, RFC 8289
  §4.3) for longer than an interval (100 ms, §4.2); FQ-CoDel (RFC 8290) gives each flow its own
  CoDel queue and serves them in turn. RFC 7567 recommends AQM.
- **CAKE** (Høiland-Jørgensen, Täht and Morton, "Piece of CAKE", IEEE LANMAN
  2018) does all of it in one qdisc: the rate, flow queues, fairness between
  hosts behind address sharing (`nat`), and the line's per-packet overhead.
- **Overhead.** Some lines add bytes to every packet (PPPoE, VLAN tags) or
  carry packets in fixed cells (ADSL's 53-byte ATM cells, 48 bytes of payload
  each; VDSL's PTM). A shaper that does not count them sends small packets
  too fast.

The shaper must sit **below** the real line speed, or the queue still forms
in the provider's box. About nine tenths of what you measured is a common
start (the right margin was not checked for this page).

## The ways

Two ways build the queue. The one adopted is CAKE when the kernel has the
`sch_cake` module, otherwise HTB with fq_codel; both ask `modinfo` first, and
refuse rather than set up half when a module is missing.

One way does the job at a time: the one wickd found running when it
first started (or, when none was running, the first that can run here).
The form offers no way choice. Switching needs a handover plan (stop one
program, start the other), which is not written yet, so it is not
offered; a settings file edited by hand to name the other way is
refused, and the page says why (architecture A31).

### CAKE

Trade-off: the best result with the fewest knobs: fair between home devices,
and it counts each line type's overhead itself; it needs the kernel's
sch_cake module.

- Uploads: `cake bandwidth <up>kbit overhead <bytes> <noatm|atm|ptm> nat dual-srchost`
  as the uplink's root.
- Downloads: `cake bandwidth <down>kbit overhead <bytes> <noatm|atm|ptm> nat dual-dsthost ingress wash`
  on `wick-ifb` (`ingress`: count what arrived; `wash`: clear the priority
  marks strangers set).
- Needs: `tc` (`apt install iproute2`) and `modinfo` (`apt install kmod`);
  kernel modules `sch_cake`, and for downloads `ifb`, `act_mirred`,
  `cls_matchall`.

### HTB with fq_codel

Trade-off: works on any kernel with the long-standing HTB and fq_codel
modules; fair between connections rather than between home devices, and it
cannot count VDSL's PTM overhead exactly.

The model is sqm-scripts' simplest setup: a Hierarchical Token Bucket holds
the rate, one fq_codel sits under it, and a size table (`stab`, tc-stab(8))
adds the overhead. The size table knows Ethernet and ATM; a PTM line is
counted as Ethernet with the overhead you give.

- Needs: `tc` and `modinfo`; kernel modules `sch_htb`, `sch_fq_codel`, and
  for downloads `ifb`, `act_mirred`, `cls_matchall`.

Both ways read the routes (`ip -j -4 route show table all`, for the uplink:
the interface with the default route), every queue (`tc -j qdisc show`),
wick's note of what it applied, and `modinfo -F filename <module>` for each
module. Neither is run on the board yet: its kernel's modules were not
recorded, so on the simulated board this page says "could not tell" and
plans nothing.

## What this page shows

- **The line now**: the uplink (on the board, the USB Wi-Fi adapter
  `wlx020000000a90`), its root queue now (`noqueue` on the board: Wi-Fi
  radios queue inside the Wi-Fi driver), whether shaping is in place, and
  the speeds applied.
- **What the kernel has**: each module, present, missing or "could not
  tell".
- "not in place: Apply puts it back": queues do not survive a restart of the
  router or of the uplink. After a restart of the router, `wickd apply-kept
  --stage after-network` (run once at boot, once the network is up, by
  `wick-apply-kept-network.service`, in apply mode) puts them back from the
  settings you kept; after the uplink restarts on its own, Apply here does.

## Settings

### Download speed

What downloads are shaped to, in kbit/s (1000 kbit/s is 1 Mbit/s). About
nine tenths of the download speed you measured. 0 leaves downloads alone.
Otherwise at least the slowest speed allowed, and at most 10,000,000 kbit/s.
Expert note: ingress shaper rate (through IFB).

### Upload speed

What uploads are shaped to, in kbit/s. About nine tenths of the upload speed
you measured. 0 leaves uploads alone. Expert note: egress shaper rate on the
uplink.

### Line type

Ethernet for cable, fibre and Wi-Fi uplinks (the board's); ATM for ADSL; PTM
for VDSL. Expert note: link-layer adaptation (CAKE `noatm`, `atm`, `ptm`;
HTB's size table `linklayer`).

### Bytes added per packet

What the line adds to every packet on the way: 0 for plain Ethernet or Wi-Fi;
more for PPPoE (8), a VLAN tag (4), or a DSL line (ask your provider, or see
the bufferbloat.net pages). A value too small shapes small packets too late.
Unit: bytes. Default 0, range 0 to 256.

### Slowest speed allowed

The lowest speed this page accepts, so a typo cannot make the internet
unusable. Unit: kbit/s. Default 256, range 64 to 100000.

## Exactly what Apply does on the board

Shaping both ways with CAKE, from nothing (two steps):

```
tc qdisc replace dev wlx020000000a90 root handle 77: cake bandwidth 9000kbit overhead 0 noatm nat dual-srchost
```

undo: `tc qdisc del dev wlx020000000a90 root` (the kernel puts its own queue
back). Then:

```
ip link add name wick-ifb type ifb
ip link set dev wick-ifb up
tc qdisc replace dev wick-ifb root handle 77: cake bandwidth 45000kbit overhead 0 noatm nat dual-dsthost ingress wash
tc qdisc add dev wlx020000000a90 handle ffff: ingress
tc filter add dev wlx020000000a90 parent ffff: protocol all prio 10 matchall action mirred egress redirect dev wick-ifb
write /var/lib/wick-traffic-shaping/applied
```

undo: `tc qdisc del dev wlx020000000a90 ingress` (the redirect goes with it),
then `ip link del dev wick-ifb`. The download queue is set before anything is
redirected to it.

With HTB, each queue is three commands instead of one:

```
tc qdisc replace dev wlx020000000a90 root handle 77: stab overhead 0 linklayer ethernet htb default 1
tc class replace dev wlx020000000a90 parent 77: classid 77:1 htb rate 9000kbit ceil 9000kbit
tc qdisc replace dev wlx020000000a90 parent 77:1 handle 78: fq_codel
```

A new speed replaces the queue with the new numbers; its undo replaces it
with the speeds applied before, read from wick's note
(`/var/lib/wick-traffic-shaping/applied`, which the applier also puts back).
Setting both speeds to 0 removes the redirect, `wick-ifb` and the uplink's
root; undo builds them again. If nothing differs, nothing runs.

### Impact and what you will notice

Every step is **high impact**: a speed far too low, or a redirect that went
wrong, would make the internet unusable for every device. An AI agent's plan
waits for you. Connections pause for a moment while queues change; nobody is
disconnected. The admin page is never affected: only the uplink is shaped.

## Safety notes

- **Only the uplink.** The page shapes the interface with the default route,
  never the home bridge.
- **Nothing half done.** A missing module (or one `modinfo` could not tell
  about) is a problem before anything runs. Someone else's queue on the
  uplink is never replaced.
- **Keep or undo.** After Apply you have the keep window (90 seconds unless
  changed) to press Keep.
- **The uplink changed?** If shaping was set up on another interface than
  today's uplink, the page asks you to switch it off and on again.
- **Wi-Fi uplinks vary.** A Wi-Fi uplink's speed changes from minute to
  minute; shape below its slow moments.

## Sources

- RFC 7567 (AQM recommendations), RFC 8289 (CoDel), RFC 8290 (FQ-CoDel).
- Høiland-Jørgensen, Täht and Morton, "Piece of CAKE: A Comprehensive Queue
  Management Solution for Home Gateways", IEEE LANMAN 2018.
- [tc-cake(8)](https://man7.org/linux/man-pages/man8/tc-cake.8.html),
  [tc-fq_codel(8)](https://man7.org/linux/man-pages/man8/tc-fq_codel.8.html),
  [tc-mirred(8)](https://man7.org/linux/man-pages/man8/tc-mirred.8.html),
  tc-htb(8), tc-stab(8).
- [sqm-scripts](https://github.com/tohojo/sqm-scripts);
  [bufferbloat.net](https://www.bufferbloat.net/projects/codel/wiki/).
- `docs/research/networking-sources.md`, section 12; docs/standard.md O-06,
  M-08.
