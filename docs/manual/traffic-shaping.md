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

Two more things, the same with either way, live in the job's own
firewall table, `table inet wick_shaping` (one `forward` chain at
`priority mangle`, policy accept, checked with `nft -c` before it loads):

- **A speed limit for one device** (row 70). A policer per device and
  direction: `ip daddr <device> limit rate over <bytes>/second burst
  <bytes> drop` for downloads, `ip saddr` for uploads (nft(8), LIMIT
  STATEMENT; LuCI's "QoS over Nftables" does the same). What is over the
  rate is dropped and TCP slows down by itself; the burst is a tenth of a
  second of the rate, at least ten full frames. It runs in the forward path,
  after address sharing has put the device's own address back. IPv4 only:
  a device's IPv6 addresses change by themselves (RFC 8981), and wick hands
  out no public IPv6 today. Give the device a fixed address first.
- **Priority rules** (row 71). A rule sets the DSCP field of what a device
  sends, or of what goes out to a door: `ef` for voice (RFC 3246), `af41`
  for video (RFC 2597), `cs1` for bulk (RFC 4594). CAKE's `diffserv4` sorts
  by it into four tins (Bulk, Best Effort, Video, Voice; tc-cake(8)). No
  packet mark is set. Only what leaves for the internet is labelled here;
  what arrives carries the labels its sender chose.

## The ways

Two ways build the queue. Each says it runs the job only when its own
queue is on the uplink. On a first start with no queue of wick's, CAKE is
adopted when the kernel has the `sch_cake` module, otherwise HTB with
fq_codel; both ask `modinfo` first, and refuse rather than set up half when
a module is missing.

The two hand the job to each other: choose the other under **Way**
(Advanced details) and one plan takes the old way's queues off the uplink
and the ingress device, then sets the new way's from nothing; the device
limits and priority labels are this job's own table and stay. High impact,
and without Keep it is all undone (architecture A67).

### CAKE

Trade-off: the best result with the fewest knobs: fair between home devices,
and it counts each line type's overhead itself; it needs the kernel's
sch_cake module.

- Uploads: `cake bandwidth <up>kbit overhead <bytes> mpu <bytes> <noatm|atm|ptm> nat dual-srchost`
  as the uplink's root.
- Downloads: `cake bandwidth <down>kbit overhead <bytes> mpu <bytes> <noatm|atm|ptm> nat dual-dsthost ingress wash`
  on `wick-ifb` (`ingress`: count what arrived; `wash`: clear the priority
  marks strangers set).
- Priority classes, this way's own setting: `diffserv4` (four), nothing
  (CAKE's own default, three: settings kept before this setting existed
  keep it) or `besteffort` (one), added at the end of both commands.
- Needs: `tc` (`apt install iproute2`) and `modinfo` (`apt install kmod`);
  kernel modules `sch_cake`, and for downloads `ifb`, `act_mirred`,
  `cls_matchall`.

### HTB with fq_codel

Trade-off: works on any kernel with the long-standing HTB and fq_codel
modules; fair between connections rather than between home devices, and it
cannot count VDSL's PTM overhead exactly.

The model is sqm-scripts' simplest setup: a Hierarchical Token Bucket holds
the rate, one fq_codel sits under it, and a size table (`stab`, tc-stab(8))
adds the overhead and rounds each packet up to the line's smallest (`mpu`).
The size table knows Ethernet and ATM; a PTM line is counted as Ethernet. An
overhead left at 0 is the line type's usual, the same numbers CAKE counts
(Ethernet 38 with `mpu 84`, ATM 48, PTM 30; see "Bytes added per packet").
The size table counts from the packet as Linux holds it, which on an
Ethernet-framed device already includes its 14-byte header, so on Ethernet
it can count a little more than the line does: the queue stays in the
router.

- Needs: `tc` and `modinfo`; kernel modules `sch_htb`, `sch_fq_codel`, and
  for downloads `ifb`, `act_mirred`, `cls_matchall`.
- Device limits work here too; priority rules are refused (one queue has no
  classes to sort into).

Both ways read the routes (`ip -j -4 route show table all`, for the uplink:
the interface with the default route), every queue (`tc -j qdisc show`),
wick's note of what it applied, and `modinfo -F filename <module>` for each
module. Neither is run on the board yet, and its kernel's modules were not
recorded. The simulated board answers `modinfo` for the six queue modules a
stock Ubuntu 24.04 kernel ships (`simulated.rs`, `SHOWCASE_MODULES`; made
up), so in the lab every module says "present" and the speeds give a plan.
A module that `modinfo` cannot tell about says "could not tell", and then
nothing is planned.

## What this page shows

- **The line now**: the uplink (on the board, the USB Wi-Fi adapter
  `wlx020000000a90`), its root queue now (`noqueue` on the board: Wi-Fi
  radios queue inside the Wi-Fi driver), whether shaping is in place, and
  the speeds applied.
- **Per device and by priority**: whether `wick_shaping` is loaded, and
  each limit and rule.
- **What the kernel has**: each module, present, missing or "could not
  tell".
- "not in place: Apply puts it back": queues do not survive a restart of the
  router or of the uplink. After a restart of the router, `wickd apply-kept
  --stage after-network` (run once at boot, once the network is up, by
  `wick-apply-kept-network.service`, in apply mode) puts them back from the
  settings you kept. While wickd runs it also checks once a minute: when
  the uplink was made again on its own (a PPPoE login makes `ppp0` anew at
  every reconnect, and its queues go with the old one), it plans from the
  settings you kept and, when that plan is not empty, applies and keeps it,
  journaled as "put back while running" (in apply mode, never while a
  change waits for Keep). So a queue changed by hand outside wick is put
  back too: wick keeps the queue as you kept it. Expert note: the job
  declares `AtRestart::PlannedAgain { watched: true }`; `server/src/boot.rs`
  `put_back_watched`. Per-device limits and priority rules are in
  `table inet wick_shaping`, which matches addresses, not the device, so a
  new `ppp0` does not lose them.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `uplink_queue` | Queue on the uplink | root qdisc | a state, in words |
| `shaping` | Shaping | wick's qdisc on the uplink | a state, in words |
| `upload_shaped_to` | Uploads shaped to | egress shaper rate | a state, in words |
| `download_shaped_to` | Downloads shaped to | ingress shaper rate (IFB) | a state, in words |
| `device_caps` | Speed caps for devices | per-device rate limits | count |
| `kernel_parts_missing` | Kernel parts missing | qdisc kernel modules not available | count |
<!-- end of the numbers -->

Beside them, the page shows these facts: the download and upload speeds applied, in kbit/s, and each device's speed limits.

## Settings

### Download speed

What downloads are shaped to, in kbit/s (1000 kbit/s is 1 Mbit/s). About
nine tenths of the download speed you measured. 0 leaves downloads alone;
any other value must be at least the slowest speed allowed. Unit: kbit/s.
Default 0 (downloads left alone), range 0 to 10,000,000. Expert note: ingress
shaper rate (through IFB).

### Upload speed

What uploads are shaped to, in kbit/s. About nine tenths of the upload speed
you measured. 0 leaves uploads alone; any other value must be at least the
slowest speed allowed. Unit: kbit/s. Default 0 (uploads left alone), range 0
to 10,000,000. Expert note: egress shaper rate on the uplink.

### Line type

Ethernet for cable, fibre and Wi-Fi uplinks (the board's); ATM for ADSL; PTM
for VDSL. Default: Ethernet. Expert note: link-layer adaptation (CAKE `noatm`, `atm`, `ptm`;
HTB's size table `linklayer`).

### Bytes added per packet

What the line adds to every packet on the way. 0 means the line type's
usual, as tc-cake(8)'s own keywords say, never 0 (which would count every
packet short): Ethernet 38 (`ethernet`: header, preamble, gap and
checksum), ATM 48 (`conservative`: more than any ADSL encapsulation the page
lists, `ipoa-vcmux` 8 to `pppoe-llcsnap` 40, so an ADSL line nobody
described is never counted short), PTM 30 (`pppoe-ptm`, the larger of the
two VDSL keywords; `bridged-ptm` is 22). On Ethernet CAKE is also told the
smallest packet the line carries, `mpu 84` (as `ethernet` does: a 64-byte
frame with its preamble and gap); ATM and PTM say `mpu 0`, since their
keywords set none, and the word is always written so a queue replaced after
the line type changed keeps no old minimum. Set the overhead when you know
the line's own: a DOCSIS cable modem 18, PPPoA 10, a DSL line (ask your
provider, or see the bufferbloat.net pages); both ways use your number as
it is, and both use the same usual numbers for 0 (HTB's size table writes
them as `stab overhead <bytes> mpu <bytes>`). A value too small shapes small
packets too late. Unit: bytes.
Default 0, range 0 to 256.

### Device speed limits

One device a line: its IPv4 address, its download and its upload limit in
kbit/s, 0 for none (`10.77.0.50 20000 5000`). Each limit must be 0 or at
least "Slowest speed allowed". At most 64 lines.

### Priority rules

One rule a line: `voice`, `video` or `bulk`, then a device's IPv4 address
(`bulk 10.77.0.60`) or a protocol and door (`voice udp 3478-3481`). Needs
the CAKE way. **They sort uploads only**: what arrives is queued on the
ingress device before the router labels it (the labels are set as traffic
passes through, after the download queue), and CAKE's `wash` clears the
labels the provider sent. At most 64 lines.

### Way

Which way builds the queue: CAKE, or HTB with fq_codel. Choosing the other
makes one handover plan (see "The ways"). Always high impact. Default: the
way found running when wickd first started; on a machine where none runs
yet, the first that can run here: `cake` (CAKE), or `htb-fq-codel` when the
kernel has no `sch_cake`. Expert note: a handover plan between two ways of
one job (architecture A67).

### Priority classes

CAKE only (the way's own setting): four (bulk, normal, video, voice), three
(bulk, normal, voice; CAKE's default) or one (no classes). Default: three in a
fresh settings file. The first start chooses four (`diffserv4`) when no CAKE
queue of wick's runs yet, and otherwise adopts the classes the running queue
has.

### Slowest speed allowed

The lowest speed this page accepts, so a typo cannot make the internet
unusable. Unit: kbit/s. Default 256, range 64 to 100000.

## Exactly what Apply does on the board

Shaping both ways with CAKE, from nothing (two steps):

```
tc qdisc replace dev wlx020000000a90 root handle 77: cake bandwidth 9000kbit overhead 38 mpu 84 noatm nat dual-srchost
```

undo: `tc qdisc del dev wlx020000000a90 root` (the kernel puts its own queue
back). Then:

```
ip link add name wick-ifb type ifb
ip link set dev wick-ifb up
tc qdisc replace dev wick-ifb root handle 77: cake bandwidth 45000kbit overhead 38 mpu 84 noatm nat dual-dsthost ingress wash
tc qdisc add dev wlx020000000a90 handle ffff: ingress
tc filter add dev wlx020000000a90 parent ffff: protocol all prio 10 matchall action mirred egress redirect dev wick-ifb
write /var/lib/wick-traffic-shaping/applied
```

undo: `tc qdisc del dev wlx020000000a90 ingress` (the redirect goes with it),
then `ip link del dev wick-ifb`. The download queue is set before anything is
redirected to it.

With HTB, each queue is three commands instead of one:

```
tc qdisc replace dev wlx020000000a90 root handle 77: stab overhead 38 mpu 84 linklayer ethernet htb default 1
tc class replace dev wlx020000000a90 parent 77: classid 77:1 htb rate 9000kbit ceil 9000kbit
tc qdisc replace dev wlx020000000a90 parent 77:1 handle 78: fq_codel
```

A new speed replaces the queue with the new numbers; its undo replaces it
with the speeds applied before, read from wick's note
(`/var/lib/wick-traffic-shaping/applied`, which the applier also puts back).
Setting both speeds to 0 removes the redirect, `wick-ifb` and the uplink's
root; undo builds them again. If nothing differs, nothing runs.

The limits and rules: write `/etc/wick/nftables/wick_shaping.check`, `nft
-c -f` it, then write `wick_shaping.nft` and `nft -f` it (undo: load the old
file, or `nft destroy table inet wick_shaping`). Empty lists remove the
table and its file.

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

- RFC 7567 (AQM recommendations), section 4.1 (deployments should use
  AQM); RFC 8289 (CoDel), section 4.2 (INTERVAL, 100 ms) and section 4.3
  (TARGET, 5 ms); RFC 8290 (FQ-CoDel), section 1.3 (each flow hashed into a
  CoDel queue of its own) and section 4.2 (the queues served in turn).
- Høiland-Jørgensen, Täht and Morton, "Piece of CAKE: A Comprehensive Queue
  Management Solution for Home Gateways", IEEE LANMAN 2018: section III-A
  (bandwidth shaping, with overhead and framing compensation), III-B (flow
  isolation, fairness between hosts, the NAT lookup), III-C (DiffServ
  handling).
- [tc-cake(8)](https://man7.org/linux/man-pages/man8/tc-cake.8.html),
  "SHAPER PARAMETERS" (`bandwidth`), "OVERHEAD COMPENSATION PARAMETERS"
  (`overhead`, `mpu`, `atm`, `ptm`, `noatm`, `raw`; `ethernet` = overhead 38
  mpu 84 noatm, `conservative` = overhead 48 atm, `pppoe-ptm` = overhead 30
  ptm, `bridged-ptm` = 22, `docsis` = 18 mpu 64), "FLOW ISOLATION PARAMETERS"
  (`dual-srchost`, `dual-dsthost`, `nat`), "PRIORITY QUEUE PARAMETERS"
  (`besteffort`, `diffserv3`, `diffserv4` and its four tins), "OTHER
  PARAMETERS" (`ingress`, `wash`);
  [tc-fq_codel(8)](https://man7.org/linux/man-pages/man8/tc-fq_codel.8.html),
  "DESCRIPTION";
  [tc-mirred(8)](https://man7.org/linux/man-pages/man8/tc-mirred.8.html),
  "OPTIONS" (`egress`, `redirect`);
  tc-htb(8), "QDISC" (`default`) and "CLASSES" (`rate`, `ceil`); tc-stab(8),
  "OPTIONS" (`overhead`, `mpu`, `linklayer`: `ethernet` or `atm`); nft(8), "LIMIT
  STATEMENT", "IPV4 HEADER EXPRESSION" and "IPV6 HEADER EXPRESSION"
  (`dscp`), and "PAYLOAD STATEMENT" (`ip dscp set`).
- RFC 2474 (the DS field), sections 3 (the 6-bit DSCP) and 4.2.2.1 (class
  selector codepoints); RFC 3246 (EF), section 2.7 (codepoint 101110); RFC
  2597 (AF), section 6 (AF41 = 100010); RFC 4594 (service classes, CS1
  low-priority data), section 4.10; RFC 8622 (LE), section 6 (codepoint
  000001).
- [sqm-scripts](https://github.com/tohojo/sqm-scripts), `src/simplest.qos`
  (one HTB class with one fq_codel under it, and a size table);
  [bufferbloat.net](https://www.bufferbloat.net/projects/codel/wiki/).
- `docs/research/networking-sources.md`, section 12; docs/standard.md O-06,
  M-08.
