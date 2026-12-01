# Lesson 14: Speed and fairness

You will learn: the difference between how much a line carries and how long a packet
waits, why a big download makes a video call freeze (bufferbloat), how a router fixes
that by going a little slower on purpose, and how it can be fair between devices and
give some traffic priority.

## The story

Your internet line is like a water pipe into your house. How much water flows through
it each second is its **speed**. A wide pipe fills a bath quickly.

Now imagine a shop counter at the end of that pipe, where every packet has to queue
before it goes through. When your brother starts a huge download, thousands of his
packets rush in and stand in a long line in front of the counter, inside the
internet company's box. Your video call sends one small packet. It has to stand at
the very back of that long line and wait. By the time it gets through, your face on
the screen has frozen and your voice arrives a second late.

The strange fix: the router lets packets through a little **slower** than the line
could carry. Then the line never forms in the internet company's box, where nobody
can be fair. It forms in the router instead, and the router is a fair shopkeeper: it
gives every conversation its own short line, and serves them in turn. The download
still finishes almost as fast, and your call never waits behind it.

## The real words

- **Speed** (expert: **bandwidth**, **throughput**) is how many bits pass each
  second: kbit/s, Mbit/s. 1000 kbit/s is 1 Mbit/s.
- **Delay** (expert: **latency**) is how long one packet takes to get there, in
  milliseconds (ms). A call or a game needs small delay more than big speed.
- A **waiting line** (expert: **queue**, **buffer**) is where packets wait their
  turn to leave.
- **Bufferbloat** is a waiting line that is far too long: delay shoots up whenever
  the line is busy.
- **Traffic shaping** (expert: **QoS**, **SQM**, smart queue management) keeps the
  line from clogging so calls and games stay smooth while big downloads run.
- **Fair queueing** gives each conversation its own short queue and serves them in
  turn. **CoDel** (expert: **active queue management**) drops or marks a packet that
  has waited too long, so senders slow down before the line grows. **fq_codel** is
  both together; **CAKE** does all of it in one piece, and is also fair between home
  devices.
- The **ingress device** (expert: **IFB**, `wick-ifb`) is a pretend connection.
  Linux can only queue what *leaves*, so everything arriving from the uplink is sent
  through this device, where it can be slowed down as it "leaves" towards home.
- **Line overhead** is the extra bytes a line adds to every packet (PPPoE, VLAN tags,
  the cells of ADSL). A shaper that does not count them goes too fast.
- A **device limit** (expert: **per-host policer**) is a speed cap for one device;
  what is over is dropped.
- A **priority rule** (expert: **DSCP marking rule**) puts a label (voice, video,
  bulk) on some traffic.
- **Priority classes** (expert: **CAKE tins**, `diffserv4`) are the queues CAKE sorts
  traffic into by its label: Bulk, Best Effort, Video, Voice.
- **Watched** (expert: **reconciled while running**): a job whose work can vanish
  without a restart. When a PPPoE login makes its uplink `ppp0` anew, the old queues
  vanish with it; wickd puts back what was kept within a minute.

## A picture

```text
 WITHOUT shaping                         WITH shaping (a bit below line speed)

 home -> router -> [ provider's box  ]   home -> router [fair queues] -> provider's box
                   [DDDDDDDDDDDDDDDDV]                  [ D D D ]        [ ]  (empty)
                    long line: the                      [ V     ]
                    call's packet V                     [ G G   ]
                    waits behind every                  served in turn:
                    download packet D                   D, V, G, D, V, G ...
                    -> 500 ms delay                     -> the call waits a few ms
```

## How it really works

- The router shapes the **uplink** only: uploads in the uplink's own queue
  (expert: its root **qdisc**), downloads on `wick-ifb`. A `matchall` filter with a
  `mirred` action redirects everything arriving on the uplink into `wick-ifb`.
- CoDel's numbers: it acts when packets waited longer than a **target** of 5 ms for
  longer than an **interval** of 100 ms. FQ-CoDel gives each flow its own CoDel queue.
- The shaper must sit **below** the real line speed, or the line still forms in the
  provider's box. About nine tenths of what you measured is a common start (the right
  margin was not checked for this page).
- **Overhead.** On an Ethernet line (cable, fibre, a Wi-Fi uplink) wick tells CAKE
  38 bytes per packet (header, preamble, gap and checksum). ADSL carries packets in
  53-byte ATM cells with 48 bytes of payload each; VDSL uses PTM.
- **Two ways** build the queue: **CAKE** (needs the kernel's `sch_cake` module; fair
  between home devices) or **HTB with fq_codel** (works on any kernel; fair between
  connections, cannot count VDSL's PTM overhead exactly, and has no classes for
  priority rules).
- **Device limits and priority rules** live in the job's own firewall table,
  `table inet wick_shaping`. A limit's "burst" is a tenth of a second of its rate.
  Priority labels are `ef` for voice, `af41` for video and `cs1` for bulk. They sort
  **uploads only**: what arrives is queued before the router could label it, and
  CAKE's `wash` clears labels strangers set.

## Try it in the lab

1. Open **Traffic shaping** (<http://127.0.0.1:8199/c/traffic-shaping>). **The line
   now** says: Uplink `wlx020000000a90`, Its queue now `noqueue`, Shaping `off`,
   Uploads "not shaped", Downloads "not shaped". Two ways are listed: **CAKE** (in
   use) and **HTB with fq_codel** (available).
   <!-- lab: traffic-shaping -->
2. Look at **What the kernel has**: `sch_cake`, `ifb`, `act_mirred` and
   `cls_matchall` all say "present". The board's kernel modules were not recorded.
   So the lab answers as a stock Ubuntu 24.04 kernel would, which has all four. That
   answer is made up for the lab: a real router finds out with `modinfo`.
   <!-- lab: traffic-shaping -->
3. Type **Download speed** `90000` and **Upload speed** `18000` (90 and 18 Mbit/s)
   and press **Check and show the plan**. The plan has two steps, both high impact:
   - Step 1: "Shape uploads leaving through wlx020000000a90 to 18000 kbit/s". It runs
     `tc qdisc replace dev wlx020000000a90 root handle 77: cake bandwidth 18000kbit
     overhead 38 mpu 84 noatm nat dual-srchost diffserv4`.
   - Step 2: "Shape downloads arriving on wlx020000000a90 to 90000 kbit/s, through
     wick-ifb". It makes the pretend interface `wick-ifb`, sends what arrives through
     it (`matchall action mirred egress redirect dev wick-ifb`), and puts a second CAKE
     queue there.

   Find `overhead 38` and `nat` in step 1: the 38 bytes each Ethernet packet adds, and
   counting each home device, not the router's one shared address. `mpu 84` says no
   packet on an Ethernet line is ever smaller than 84 bytes, counted that way.
   <!-- lab: traffic-shaping | download_kbit=90000 | upload_kbit=18000 -->
4. Clear the speeds. In **Priority rules** type `bulk 10.77.0.150` and check again.
   Now there is a plan: step 1 checks the new rules for `table inet wick_shaping`
   (low impact), step 2 loads them (high impact). The rule reads
   `ip saddr 10.77.0.150 ip dscp set cs1 comment "bulk: what 10.77.0.150 sends"`:
   what the printer sends is labelled bulk.
   <!-- lab: traffic-shaping | priorities=bulk 10.77.0.150 -->
5. Keep that rule. Under **Advanced details**, choose **Way**: **HTB with fq_codel**,
   and check again. Nothing is planned. The problem says: "This way has one queue, so
   priority rules would change nothing here; they need CAKE's classes". wick refuses
   rather than set up half a shaper. Choose **CAKE** again.
   <!-- lab: traffic-shaping | way=htb-fq-codel | priorities=bulk 10.77.0.150 -->
6. Instead, in **Device speed limits** type `10.77.0.150 20000 5000` and check. The
   rules say `ip daddr 10.77.0.150 limit rate over 2500000 bytes/second burst 250000
   bytes drop`, with the comment "at most 20000 kbit/s to 10.77.0.150". Do the sum:
   20000 kbit/s is 20,000,000 bits a second; divided by 8 bits in a byte, that is
   2,500,000 bytes a second, and the burst is a tenth of that. The upload line says
   625000 bytes/second for 5000 kbit/s.
   <!-- lab: traffic-shaping | limits=10.77.0.150 20000 5000 -->
7. Open **Diagnostics**: under **Not here**, "A speed test: not built." It would send
   tens of megabytes to a stranger's server, even on a metered or hotel line; this
   page asks you for the line's speed instead.
   <!-- lab: diagnostics -->

## Look at the code

How one CAKE queue is written, in
[`packages/router/src/jobs/traffic_shaping/cake.rs`](../../packages/router/src/jobs/traffic_shaping/cake.rs):

```rust
fn build(dev: &str, shape: &Shape, direction: Direction) -> Vec<Command> {
    let bandwidth = format!("{}kbit", shape.kbit);
    let overhead = cake_overhead(shape).to_string();
    let link = match shape.link {
        LinkLayer::Ethernet => "noatm",
        LinkLayer::Atm => "atm",
        LinkLayer::Ptm => "ptm",
    };
```

- `format!("{}kbit", shape.kbit)` turns your number into words `tc` understands:
  `90000` becomes `90000kbit`.
- `match` picks one word by the line type: Ethernet lines say `noatm`, ADSL `atm`,
  VDSL `ptm`. There are only three answers, so nothing else can sneak in.

Further down the same function:

```rust
    match direction {
        Direction::Upload => args.push("dual-srchost"),
        Direction::Download => args.extend(["dual-dsthost", "ingress", "wash"]),
    }
```

- Uploads are made fair by **who sends** (`dual-srchost`: each home device gets its
  share); downloads by **who receives** (`dual-dsthost`).
- `ingress` tells CAKE it is counting what arrived; `wash` wipes the priority labels
  strangers on the internet put on packets, so nobody outside can push to the front.

Every piece is a checked number or a fixed word, and the whole thing is one program
with its words (`tc qdisc replace dev ... cake bandwidth ...`), never a shell line.

## What wick cannot do

- Measure your line: there is no speed test. Measure it yourself and type it in.
- Know the board's own modules: they were not recorded, so the lab's "present" is
  made up (a stock Ubuntu kernel's list). Neither way has run on the board yet.
- Label what arrives: priority rules sort uploads only.
- Limit a device by IPv6: device limits are IPv4 only, because a device's IPv6
  addresses change by themselves. Give the device a fixed address first.
- Keep up with a Wi-Fi uplink exactly: its speed changes from minute to minute, so
  shape below its slow moments.

## Quiz

1. What is the difference between speed (bandwidth) and delay (latency)? Which one
   does a video call care about most?
2. Why does the router shape a little *below* the line's real speed?
3. Why does wick need a pretend connection (`wick-ifb`) to slow down downloads?
4. A device limit of 8000 kbit/s: how many bytes per second is that?
5. Why does CAKE `wash` the labels on packets that arrive from the internet?

## For grown-ups

- Bufferbloat and AQM: RFC 7567 (IETF recommendations regarding active queue
  management); CoDel: RFC 8289, section 4.2 (interval, 100 ms) and section 4.3
  (target, 5 ms); FQ-CoDel: RFC 8290.
- CAKE: Høiland-Jørgensen, Täht and Morton, "Piece of CAKE: A Comprehensive Queue
  Management Solution for Home Gateways", IEEE LANMAN 2018; tc-cake(8) (`overhead`,
  `nat`, `dual-srchost`, `dual-dsthost`, `ingress`, `wash`, `diffserv4`).
- Redirecting ingress to IFB: tc-mirred(8). Policers: nft(8), "LIMIT STATEMENT".
- DSCP: RFC 2474 (the DS field), RFC 3246 (EF, voice), RFC 2597 (AF, video's
  `af41`), RFC 4594 (CS1 for low-priority data).
- Being watched while running: `AtRestart::PlannedAgain { watched: true }` in the
  job's declaration; `server/src/boot.rs`, `put_back_watched`.
- The chapter: `docs/manual/traffic-shaping.md`; research:
  `docs/research/networking-sources.md`, section 12.

## Answers

1. Speed is how much passes each second; delay is how long one packet takes. A video
   call cares most about small delay.
2. So the waiting line forms in the router, which is fair between conversations,
   instead of in the provider's box, which is not.
3. Linux can only queue what leaves an interface. Downloads arrive, so they are
   redirected through `wick-ifb` and slowed as they "leave" it towards home.
4. 8000 kbit/s is 8,000,000 bits a second; divided by 8, that is 1,000,000 bytes a
   second.
5. So nobody on the internet can label their own packets "voice" and push in front of
   everyone else's.
