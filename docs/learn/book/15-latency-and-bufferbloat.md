# Latency, jitter, loss and bufferbloat

A connection can be fast and still feel slow. A video call freezes while someone downloads a game; a web page hesitates although the speed test said 500 Mbit/s. The missing word is **latency**: how long one small packet takes to get there. This chapter separates latency from speed, explains jitter and loss, shows how oversized queues (bufferbloat) ruin latency under load, and explains the algorithms that fix it.

## Latency and round-trip time

**Latency** is delay: the time from a packet leaving one end to arriving at the other. Most tools measure the **round-trip time** (RTT): there and back, because that is what a person feels when they click and wait for an answer.

Delay has four parts:

- **Propagation**: the signal's travel time. Light in fibre covers about 200 km per millisecond, so London to New York (about 5,600 km) costs at least 28 ms one way, 56 ms round trip, before any equipment is counted.
- **Serialisation**: putting the bits on the wire. A 1,500-byte packet is 12,000 bits; at 10 Mbit/s that takes 1.2 ms, at 1 Gbit/s 0.012 ms.
- **Processing**: each router reading headers and choosing a path, usually microseconds.
- **Queueing**: waiting behind other packets. This is the only part that can grow from nothing to seconds, and it is the subject of this chapter.

Rough guides for how latency feels: under 20 ms round trip is excellent for games; up to about 150 ms one way is acceptable for a voice call (ITU-T G.114 suggests 150 ms as the comfortable limit); past a few hundred milliseconds, conversation breaks into "no, you go ahead".

::: quiz
? Why can latency from London to New York never be below about 56 ms round trip over fibre?
+ Light in fibre travels about 200 km per millisecond, and the distance is about 5,600 km each way
- Undersea cables are limited to 56 Mbit/s
- Every router adds 10 ms
= Propagation delay is set by distance and the speed of light in glass.
? Which part of delay can grow from nothing to whole seconds on a home line?
- Propagation
- Processing
+ Queueing
= Queues can hold huge numbers of packets; the others are fixed by physics or are tiny.
:::

## Jitter and packet loss

**Jitter** is how much latency changes from packet to packet. A call where every packet takes 40 ms is fine; one where packets take 20, 90, 30, 140 ms is not, because the receiving app must hold a **jitter buffer** long enough for the slowest packet, adding delay to all of them. Real-time apps care about jitter as much as about the average.

**Packet loss** is the share of packets that never arrive: dropped by a full queue, corrupted on a noisy radio link, or discarded by a busy device. Different traffic reacts differently:

- **TCP** (used by web pages and downloads) notices the gap and resends. It also treats loss as a sign of congestion and slows down: classic Reno halves its sending window, CUBIC (the common default today) cuts it to 70 percent and grows it back. A little loss is how TCP finds the available speed; a lot of loss makes it crawl.
- **UDP** real-time traffic (calls, games) usually does not resend, because a late packet is useless. Loss becomes a glitch or a missed frame.

Instead of dropping, a router can mark a packet with **ECN** (Explicit Congestion Notification, RFC 3168) when both ends support it: the sender slows down as if a packet had been lost, but nothing has to be sent again.

::: quiz
? Why does high jitter add delay even when the average latency is low?
+ The receiver must buffer long enough for the slowest packets
- Jitter makes packets larger
- Jitter forces TCP to resend everything
= A jitter buffer sized for the worst case delays every packet.
? How does TCP usually react to a lost packet?
- It ignores it
+ It resends it and reduces its sending rate
- It switches to UDP
= Loss is TCP's congestion signal; Reno halves the window, CUBIC reduces it to 70 percent.
:::

## Queues and bufferbloat

Every link where a fast side meets a slow side has a **queue** (a buffer). Your home network runs at 1 Gbit/s; your uplink might send at 10 Mbit/s. When a laptop uploads a photo album as fast as it can, packets arrive at the slow link faster than it can send them, and they wait in line.

A short queue is good: it absorbs brief bursts. A long queue is the problem. Equipment makers long added large buffers because memory was cheap and dropped packets looked bad in tests. TCP keeps sending until it sees loss, so it fills whatever buffer exists. The result is **bufferbloat**: the queue stays full, and every packet, including your call's tiny voice packets, waits behind it.

### Worked example: one megabyte at ten megabits

Suppose the provider's modem has a 1 MB upload buffer and the line sends at 10 Mbit/s.

1. 1 MB is 1,000,000 bytes = 8,000,000 bits.
2. Draining 8,000,000 bits at 10,000,000 bits per second takes 0.8 s.
3. So once an upload fills the buffer, every packet behind it waits **800 ms**, on top of the normal latency.

A game that showed 20 ms ping now shows 820 ms. The upload itself barely gets faster; the buffer only adds waiting.

```svg
<svg class="diagram" viewBox="0 0 640 220" role="img" aria-label="A fast home network feeds a slow uplink; packets pile up in a long queue, and a small voice packet waits 800 milliseconds behind a 1 megabyte backlog">
<defs><marker id="a-q" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="10" y="70" width="110" height="60" rx="6"/>
<text class="dg-text" x="65" y="96" text-anchor="middle" font-size="13">Home</text>
<text class="dg-small" x="65" y="116" text-anchor="middle" font-size="12">1 Gbit/s</text>
<line class="dg-accent" x1="120" y1="100" x2="148" y2="100" stroke-width="3" marker-end="url(#a-q)"/>
<rect class="dg-bad" x="150" y="80" width="330" height="40" rx="4" fill="none" stroke-width="2"/>
<rect class="dg-fill" x="158" y="88" width="20" height="24"/>
<rect class="dg-fill" x="184" y="88" width="20" height="24"/>
<rect class="dg-fill" x="210" y="88" width="20" height="24"/>
<rect class="dg-fill" x="236" y="88" width="20" height="24"/>
<rect class="dg-fill" x="262" y="88" width="20" height="24"/>
<rect class="dg-fill" x="288" y="88" width="20" height="24"/>
<rect class="dg-fill" x="314" y="88" width="20" height="24"/>
<rect class="dg-fill" x="340" y="88" width="20" height="24"/>
<rect class="dg-fill" x="366" y="88" width="20" height="24"/>
<rect class="dg-fill" x="392" y="88" width="20" height="24"/>
<rect class="dg-fill" x="418" y="88" width="20" height="24"/>
<rect class="dg-fill" x="444" y="88" width="20" height="24"/>
<circle class="dg-ok" cx="168" cy="150" r="8" fill="none" stroke-width="2"/>
<text class="dg-small" x="182" y="155" font-size="12">voice packet joins at the back</text>
<line class="dg-accent" x1="480" y1="100" x2="518" y2="100" stroke-width="1.5" marker-end="url(#a-q)"/>
<rect class="dg-box" x="520" y="70" width="110" height="60" rx="6"/>
<text class="dg-text" x="575" y="96" text-anchor="middle" font-size="13">Uplink</text>
<text class="dg-small" x="575" y="116" text-anchor="middle" font-size="12">10 Mbit/s</text>
<text class="dg-text" x="315" y="60" text-anchor="middle" font-size="13">1 MB queued = 8 Mbit / 10 Mbit/s = 800 ms wait</text>
<text class="dg-small" x="315" y="195" text-anchor="middle" font-size="12">the queue sits in whichever box is the slowest point</text>
</svg>
```

The same happens on the download side, in the provider's equipment in front of your line. You cannot change that buffer, but you can move the queue, as the next sections show.

::: quiz
? A 512 KB buffer (512,000 bytes) is full in front of a 20 Mbit/s uplink. How long does a new packet wait?
+ About 205 ms
- About 25 ms
- About 2 s
= 512,000 x 8 = 4,096,000 bits; divided by 20,000,000 bits/s is 0.205 s.
? Why does a big upload fill the buffer instead of just using the line?
- The buffer is always full by design
+ TCP keeps raising its rate until it sees loss, and a big buffer delays that signal
- UDP traffic pushes it full
= TCP fills whatever queue exists before it learns to slow down.
:::

## Active queue management: CoDel, FQ-CoDel and CAKE

::: concept traffic-shaping

The fix has two parts: keep the queue in a place you control, and keep that queue short and fair.

### Shaping a little below line rate

The router sends a little slower than the line really can, for example 90 percent of a measured speed. Then the slowest point, where the queue forms, is the router itself, not the provider's box. On downloads the router does the same thing to arriving traffic (**ingress shaping**): it holds incoming packets to slightly below the line's download speed, so TCP senders on the internet see the router's signals and slow down before the provider's buffer fills. Ingress shaping is less exact, because packets already crossed the line before the router can delay them, so it usually needs a slightly larger margin.

### CoDel: judge a queue by its waiting time

**CoDel** (Controlled Delay, RFC 8289) measures how long each packet sat in the queue (its **sojourn time**). Short bursts are fine. But if the minimum waiting time has stayed above a **target** of 5 ms for a whole **interval** of 100 ms, the queue is standing, not bursting, and CoDel drops (or ECN-marks) a packet. If the delay persists, it drops again sooner, with the gaps shrinking in proportion to one over the square root of the number of drops, until senders back off. It needs no knowledge of the line speed.

### FQ-CoDel: a queue per conversation

**FQ-CoDel** (RFC 8290) sorts packets by **flow** (the combination of addresses, ports and protocol) into separate queues, 1,024 by default, each run by CoDel, and serves them in turn. A flow that sends little, like a voice call or a game, finds its queue nearly empty and goes almost straight through, while a bulk download waits in its own line.

### CAKE: all of it in one

**CAKE** (Common Applications Kept Enhanced) combines a shaper, flow queueing, an AQM descended from CoDel, fairness between devices (so one computer with 50 connections does not get 50 times the share), awareness of address sharing (NAT) so it can tell devices apart, and compensation for line overhead: some lines add bytes to every packet (PPPoE, VLAN tags), and ADSL carries data in 53-byte ATM cells with 48 bytes of payload each. A shaper that ignores this sends small packets too fast and the queue creeps back to the modem.

On this router the Traffic shaping page (SQM, smart queue management) asks for your line's measured speeds and shapes uploads on the uplink and downloads through an intermediate stage that lets arriving traffic be queued as if it were leaving. As with every change, it makes a plan; apply it, test, and keep it only if things got better.

```svg
<svg class="diagram" viewBox="0 0 640 200" role="img" aria-label="With fair queueing, a voice flow and a download flow each get their own short queue and are served in turn">
<text class="dg-text" x="20" y="30" font-size="13">Download flow</text>
<rect class="dg-box" x="150" y="15" width="260" height="26" rx="4"/>
<rect class="dg-fill" x="156" y="20" width="18" height="16"/>
<rect class="dg-fill" x="178" y="20" width="18" height="16"/>
<rect class="dg-fill" x="200" y="20" width="18" height="16"/>
<rect class="dg-fill" x="222" y="20" width="18" height="16"/>
<text class="dg-text" x="20" y="85" font-size="13">Voice flow</text>
<rect class="dg-box" x="150" y="70" width="260" height="26" rx="4"/>
<rect class="dg-fill" x="156" y="75" width="18" height="16"/>
<text class="dg-text" x="20" y="140" font-size="13">Game flow</text>
<rect class="dg-box" x="150" y="125" width="260" height="26" rx="4"/>
<rect class="dg-fill" x="156" y="130" width="18" height="16"/>
<line class="dg-line" x1="410" y1="28" x2="480" y2="83" stroke-width="1.5"/>
<line class="dg-line" x1="410" y1="83" x2="480" y2="83" stroke-width="1.5"/>
<line class="dg-line" x1="410" y1="138" x2="480" y2="83" stroke-width="1.5"/>
<circle class="dg-box" cx="510" cy="83" r="28"/>
<text class="dg-text" x="510" y="88" text-anchor="middle" font-size="12">in turn</text>
<line class="dg-ok" x1="538" y1="83" x2="620" y2="83" stroke-width="2"/>
<text class="dg-small" x="320" y="185" text-anchor="middle" font-size="12">each queue kept short by CoDel: target 5 ms, interval 100 ms</text>
</svg>
```

::: try
Open [/c/traffic-shaping](/c/traffic-shaping) and read whether shaping is on and which speeds it holds for upload and download. Compare them with a speed test you ran yourself.
:::

::: quiz
? What are CoDel's default target and interval?
+ 5 ms target, 100 ms interval
- 100 ms target, 5 ms interval
- 1 ms target, 1 s interval
= RFC 8289: act when the minimum queue delay stays above 5 ms for 100 ms.
? Why must the shaper be set slightly below the real line speed?
- To save electricity
+ So the queue forms in the router, where it is managed, instead of in the provider's box
- Because speed tests always overstate speed by half
= If the router sends faster than the line, the queue builds up in the modem's large buffer.
? What does CAKE add beyond FQ-CoDel?
- Encryption of every flow
+ A built-in shaper, fairness between devices and line-overhead compensation
- A larger buffer
= CAKE packages shaping, per-host fairness, NAT awareness and overhead accounting with flow queueing.
:::

## Testing under load

A latency test on an idle line tells you little. The test that matters is **latency under load**: measure ping while the line is full in one direction, then the other.

1. Measure idle ping to a stable far host for 30 seconds.
2. Start a large upload (or a speed test's upload phase) and keep pinging. Note how far ping rises.
3. Repeat with a large download.

Without shaping, a rise of hundreds of milliseconds is common. With good shaping, the rise should be a few milliseconds to a few tens. Many public speed tests now report this directly as "loaded latency" or "responsiveness". If shaping makes latency good but speed drops more than about 10 to 15 percent, raise the shaped rate a little and test again; if latency under load is still high, lower it.

::: try
On your own computer, run `ping -c 30 example.org` with nothing else running, then again during a large download. Compare the average and the largest times. Meanwhile, watch the Ping and Speed now tiles on the [Dashboard](/live).
:::

## Check yourself

::: quiz
? A line sends at 50 Mbit/s up and a 2 MB buffer in front of it is full. What is the added delay?
- 40 ms
+ 320 ms
- 2.5 s
= 2,000,000 bytes x 8 = 16,000,000 bits; divided by 50,000,000 bits/s = 0.32 s.
? Which measurement best reveals bufferbloat?
- Download speed on an idle line
+ Ping while the line is fully loaded
- The number of devices online
= Bufferbloat only appears when a queue fills under load.
? What does FQ-CoDel do with a voice call that shares the line with a big download?
+ Gives it its own queue, so it rarely waits behind download packets
- Drops it to protect the download
- Sends it through the same queue first-come, first-served
= Flow queueing separates conversations and serves them in turn.
:::
