# Throughput, counters and incidents

"The internet is slow" and "the internet is down" are the two sentences every router owner hears. To answer them you need numbers you can trust and a calm method for finding the broken part. This chapter explains what speed numbers really mean, how a router counts traffic, how it decides that something is up or down without flickering, and how to walk from the cable to the far server when something breaks.

## Bandwidth, throughput and goodput

Three words get mixed up constantly:

- **Bandwidth** (or **line rate**) is the capacity of a link: how many bits per second it can carry at most. A gigabit Ethernet port has a bandwidth of 1 Gbit/s; your plan might say 300 Mbit/s.
- **Throughput** is how many bits per second actually pass, right now, including all the headers.
- **Goodput** is the useful part: the bytes of the file you wanted, without headers, resends and protocol chatter.

Goodput is always below throughput, which is always at or below bandwidth. A worked example on Ethernet: a full-size frame carries a 1,500-byte packet. Inside it, the IPv4 header takes 20 bytes and the TCP header 20, leaving 1,460 bytes of data. On the wire the frame also costs a 14-byte Ethernet header, a 4-byte check (FCS), an 8-byte preamble and a 12-byte idle gap: 1,538 byte-times in all. So at best 1,460 / 1,538 = 94.9 percent of the line is your data. On a 1 Gbit/s port the best possible TCP goodput is about 949 Mbit/s, before Wi-Fi, the provider or the far server take their share. TCP options such as timestamps take another 12 bytes from each packet, so a typical download test shows a little less still.

### Bits and bytes

Network speeds are in **bits** per second (lower-case b: Mbit/s, Mbps). File sizes and download windows are in **bytes** (upper-case B: MB/s). One byte is eight bits. A 100 Mbit/s line downloads at most 12.5 MB/s. Prefixes are decimal here: 1 Mbit/s is 1,000,000 bits per second, not 1,048,576.

::: quiz
? A download program shows 25 MB/s. What is that in Mbit/s?
- 25 Mbit/s
+ 200 Mbit/s
- 3.1 Mbit/s
= Multiply bytes by eight: 25 x 8 = 200.
? Why can a gigabit Ethernet link never show 1,000 Mbit/s of TCP goodput?
+ Headers, the check, preamble and gap use about 5 percent of every full-size frame
- Gigabit links really run at 900 Mbit/s
- TCP sends every packet twice
= 1,460 useful bytes out of 1,538 byte-times is 94.9 percent.
:::

## Counters, rates and who used what

::: concept usage

Every network interface keeps **counters**: running totals of bytes and packets received and sent since the system started. They are 64-bit numbers, which at 10 Gbit/s would take more than 400 years to wrap around. A counter is not a speed. A **rate** is the difference between two readings divided by the time between them:

rate = (bytes now - bytes before) x 8 / seconds between

For example, a counter that reads 1,000,000,000 bytes and, ten seconds later, 1,125,000,000 bytes shows a rate of 125,000,000 x 8 / 10 = 100 Mbit/s. The Speed now tile on the Dashboard is made this way.

On the uplink, received bytes are what the home downloaded and sent bytes what it uploaded. To know **which device** used how much, the router needs one counter per device. This router's Usage page (byte counters) can keep a small table in its firewall with one counter per home address: each forwarded packet adds to its device's count. A device with several addresses (one IPv4 address and some temporary IPv6 ones) is added up under its hardware address.

Limits worth knowing:

- Devices at home talking to each other (a phone casting to a TV) are not forwarded by the router, so they are not counted.
- Counters start again from zero when the router restarts.
- A phone that makes up a new hardware address for privacy looks like a new device.
- Who used how much, and when, is personal. This router keeps per-device counts only in memory, never in a file, and the feature is off until you turn it on. The household should agree first.

The router can also write down the uplink's totals once a day to show monthly use per connection, never per device.

::: try
Open [/c/usage](/c/usage) and read how many bytes the uplink has received and sent since the router started. Wait a minute, reload, and work out the average rate yourself.
:::

::: quiz
? A counter goes from 2,000,000,000 to 2,060,000,000 bytes in 60 seconds. What is the average rate?
+ 8 Mbit/s
- 1 Mbit/s
- 60 Mbit/s
= 60,000,000 bytes x 8 / 60 s = 8,000,000 bits per second.
? Why do two devices at home streaming to each other not show in per-device usage?
- They use UDP
+ Their traffic does not pass through the router's forwarding path
- Counting is off at night
= Traffic switched directly inside the home network is never forwarded, so it is not counted.
:::

## Health checks and hysteresis

::: concept health-checks

How does a router know the internet works? It tries something and checks the answer, over and over. Typical **probes**:

- **Ping**: an ICMP echo request (RFC 792; ICMPv6, RFC 4443) to a far address.
- **TCP connect**: open a connection to a port and close it. This proves the port is open, not that the program behind it is healthy.
- **Web**: request a page and read only the status line. A 2xx answer passes; a redirect (3xx) does not, because a hotel's sign-in page answers every request with a redirect.
- **Name**: ask a name server for an address record (RFC 1035) and expect a clean answer.
- **Service**: ask the router whether one of its own programs is running.

One missed answer means little: a single packet can be lost. If every miss flipped the state to "down", the status would flicker, and anything that reacts to it, such as load balancing between two uplinks, would flap back and forth. So the verdict uses **hysteresis**: it changes only after a run of the same result. This router calls a check down after 3 failures in a row and up again after 2 successes in a row, unless you change those numbers. Load balancing (multi-WAN) reads the same verdicts to stop using an uplink that is down.

```svg
<svg class="diagram" viewBox="0 0 640 210" role="img" aria-label="Timeline of probe results: a single failure does not change the state; three failures in a row turn it down; two successes in a row turn it up again">
<text class="dg-text" x="20" y="40" font-size="13">probe</text>
<circle class="dg-ok" cx="110" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-bad" cx="150" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-ok" cx="190" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-bad" cx="230" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-bad" cx="270" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-bad" cx="310" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-bad" cx="350" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-ok" cx="390" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-bad" cx="430" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-ok" cx="470" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-ok" cx="510" cy="35" r="9" fill="none" stroke-width="2"/>
<circle class="dg-ok" cx="550" cy="35" r="9" fill="none" stroke-width="2"/>
<text class="dg-text" x="20" y="110" font-size="13">verdict</text>
<polyline class="dg-line" points="90,90 330,90 330,130 530,130 530,90 600,90" fill="none" stroke-width="2.5"/>
<text class="dg-small" x="200" y="82" text-anchor="middle" font-size="12">up (one miss ignored)</text>
<text class="dg-small" x="430" y="150" text-anchor="middle" font-size="12">down after 3 misses in a row</text>
<text class="dg-small" x="565" y="82" text-anchor="middle" font-size="12">up after 2</text>
<line class="dg-muted" x1="330" y1="50" x2="330" y2="170" stroke-width="1" stroke-dasharray="4 3"/>
<line class="dg-muted" x1="530" y1="50" x2="530" y2="170" stroke-width="1" stroke-dasharray="4 3"/>
<text class="dg-small" x="320" y="195" text-anchor="middle" font-size="12">time runs left to right; green = answered, red = missed</text>
</svg>
```

Notice that the single success at the eighth probe did not bring the check back up: one good answer in the middle of an outage is not recovery.

::: try
Look at the Health checks tile on the [Dashboard](/live), then open [/c/health-checks](/c/health-checks) and read, for one check, its state, since when, and its last few results.
:::

::: quiz
? With "down after 3, up after 2", a check that is up sees: miss, miss, success, miss. What is its state?
+ Still up
- Down
- Unknown
= The misses never reached three in a row.
? Why is a redirect (3xx) not counted as success for a web check?
- Redirects are always errors
+ A sign-in page in a hotel or café answers every request with one, so it does not prove internet access
- Redirects are too slow
= A captive portal redirects everything; only a direct success shows the real site answered.
? What is the main purpose of hysteresis in health checks?
- To make checks faster
+ To stop the verdict from flickering on single lost packets
- To save bandwidth
= Requiring runs of the same result keeps the status, and anything acting on it, stable.
:::

## Diagnosing: ping, trace and lookup

::: concept diagnostics

Three questions find most problems.

### Are you there? (ping)

**Ping** sends ICMP echo requests and times the echo replies. It reports how many came back (loss) and how long they took (round-trip time). A host that does not answer is not proof of an outage: many servers and firewalls ignore pings on purpose.

### Which road? (trace)

Every IP packet carries a **time to live** (TTL; the hop limit in IPv6), a number that each router lowers by one. When it reaches zero, the router discards the packet and sends back an ICMP **Time Exceeded** message (type 11). **Traceroute** uses this on purpose: it sends probes with TTL 1, then 2, then 3, and each router along the way reveals itself by answering. The list of answers is the path, one **hop** at a time, with the time to each. Stars (no answer) at one hop are normal; answers that stop for good show roughly where the road ends. **Tracepath** does the same with UDP probes and no special privileges, and also discovers the **path MTU**: the largest packet that passes the whole road without being split, which matters on tunnels and PPPoE lines where it is below 1,500 bytes.

### What number is that name? (lookup)

A **DNS lookup** asks a resolver for a name's addresses. If ping to an address works but the name does not resolve, the problem is name lookup, not the internet.

The Diagnostics page on this router has all three tools, and a "network doctor" that, every time you open the page, checks the radio, the default route, the uplink's address, the name servers and a connectivity test that tells a real internet connection from a sign-in page. It also spots **double NAT**: if the uplink's own address is private (RFC 1918) or from the shared carrier range 100.64.0.0/10 (RFC 6598), another router sits in front. Nothing on this page changes the router; the tools only ask.

::: try
On your own computer, run `traceroute example.org` (on Windows, `tracert example.org`) and count the hops. Then open [/c/diagnostics](/c/diagnostics) and read the network doctor's findings.
:::

::: quiz
? What makes a router on the path answer a traceroute probe?
+ The probe's TTL reaches zero there, so the router sends back ICMP Time Exceeded
- Traceroute logs into each router
- Each router forwards a copy to the sender
= Traceroute raises the TTL one step at a time to make each hop reveal itself.
? Ping to 9.9.9.9 works, but no website opens by name. Where is the problem most likely?
- The Wi-Fi radio
+ Name lookup (DNS)
- The cable to the provider
= Reaching an address proves routing works; failing names point at the resolver.
:::

## A troubleshooting ladder and an incident timeline

When something breaks, climb from the bottom. Each rung depends on the one below it, so the first rung that fails is where to look.

```svg
<svg class="diagram" viewBox="0 0 640 250" role="img" aria-label="Troubleshooting ladder from bottom to top: link, address, route, name, service, each with a question">
<rect class="dg-box" x="140" y="200" width="360" height="36" rx="5"/>
<text class="dg-text" x="160" y="223" font-size="13" font-weight="bold">1 Link</text>
<text class="dg-small" x="260" y="223" font-size="12">cable light, Wi-Fi joined, signal?</text>
<rect class="dg-box" x="140" y="155" width="360" height="36" rx="5"/>
<text class="dg-text" x="160" y="178" font-size="13" font-weight="bold">2 Address</text>
<text class="dg-small" x="260" y="178" font-size="12">got an address and a gateway?</text>
<rect class="dg-box" x="140" y="110" width="360" height="36" rx="5"/>
<text class="dg-text" x="160" y="133" font-size="13" font-weight="bold">3 Route</text>
<text class="dg-small" x="260" y="133" font-size="12">ping gateway, then a far address?</text>
<rect class="dg-box" x="140" y="65" width="360" height="36" rx="5"/>
<text class="dg-text" x="160" y="88" font-size="13" font-weight="bold">4 Name</text>
<text class="dg-small" x="260" y="88" font-size="12">does a lookup return addresses?</text>
<rect class="dg-box" x="140" y="20" width="360" height="36" rx="5"/>
<text class="dg-text" x="160" y="43" font-size="13" font-weight="bold">5 Service</text>
<text class="dg-small" x="260" y="43" font-size="12">does the far site itself answer?</text>
<line class="dg-accent" x1="110" y1="230" x2="110" y2="30" stroke-width="2"/>
<text class="dg-small" x="100" y="130" text-anchor="end" font-size="12">climb</text>
</svg>
```

1. **Link.** Is the cable's light on, or is the device joined to Wi-Fi with a usable signal?
2. **Address.** Does the device have an address from the address pool (DHCP), a gateway and a name server? An address starting 169.254 means it got none.
3. **Route.** Ping the gateway (the router). Then ping a far address by number. If the first works and the second does not, the trouble is on the uplink or beyond.
4. **Name.** Look up a name. If numbers work and names do not, it is DNS.
5. **Service.** If everything below works, the far site itself may be down. Try another site.

### Writing an incident timeline

When an outage ends, write down what happened while it is fresh. A good **incident timeline** has one line per event, each with a time (in one stated time zone), what was seen and how you know: "19:02 video call froze (person)", "19:03 Health checks tile shows uplink ping down (dashboard)", "19:04 gateway ping fine, 1.1.1.1 fails (ladder rung 3)", "19:21 provider status page reports outage", "19:48 ping returns; check up at 19:49 after 2 successes". Then add the cause if known, what fixed it, and one thing to do differently. Note that a hysteresis-based check reports "down" a few probes after the real start and "up" a little after the real end; the timeline should say so. This router's journal, with its timed record of every change, is a good source for the "what changed just before?" question that every incident review asks.

## Check yourself

::: quiz
? Plan speed is 500 Mbit/s. A download shows 58 MB/s. Is that reasonable?
+ Yes: 58 MB/s is 464 Mbit/s, about 93 percent of the line, close to the overhead limit
- No: it should show 500 MB/s
- No: it is only 12 percent of the line
= 58 x 8 = 464 Mbit/s; headers alone take about 5 percent.
? A laptop's address is 169.254.12.7. Which ladder rung failed?
- Link
+ Address
- Name
= A 169.254 address is self-assigned (link-local) because no address pool answered.
? Why does an incident timeline note that a health check turned down "a few probes late"?
+ Hysteresis waits for several failures in a row, so the real start was earlier
- Health checks keep wrong clocks
- The journal writes lines in batches
= The verdict changes after a run of results, so it lags the actual event.
:::
