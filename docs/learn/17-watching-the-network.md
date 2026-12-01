# Lesson 17: Watching the network

You will learn: how the router knows who is connected and how well, how it counts
what each connection used, how it keeps testing whether things work, how its network
doctor finds where a connection breaks, what the router's diary and clock are, and
why a router without a battery clock has to be careful about time.

## The story

A good caretaker of a building does not only open doors. She keeps a **guest book**
of who is in the building. She reads the **water meters**, so she knows how much
each flat used. Every few minutes she checks that the lift and the lights still
work, and she does not panic when one check goes wrong: only when it fails three
times in a row. When someone says "the water is off!", she walks through a list:
is it the tap, the pipe in the flat, the pipe in the street, or the water company?
She writes everything that happens in a **diary**. And she keeps the building's
clock right, because the timers on the heating need it.

The router does all of this, on pages you can read. This lesson is about watching:
nothing in it changes how the network works.

## The real words

- **Devices** (expert: **clients**: neighbour table, Wi-Fi stations, DHCP leases):
  who is connected, how, and how well. The router merges three lists it already
  has: who answered from which hardware address lately (the **neighbour table**:
  **ARP** for IPv4, **neighbour discovery** for IPv6), who is joined to the Wi-Fi
  (the **station list**, with each signal in dBm), and who was lent an address (the
  **leases**).
- **Usage** (expert: **bandwidth accounting**): how much each device or link sent
  and received. Every connection has a meter (expert: **interface counters**), in
  bytes received (**rx**) and sent (**tx**).
- A **snapshot** (expert: **counter sample**): the connections' byte counters written
  down once, so a month's traffic can be added up later.
- The **live graph** (expert: **realtime bandwidth graph**) is wickd's page that
  draws each connection's speed and reloads itself. Its **pace** (expert: **refresh
  interval**, `graphs_reload_seconds`) is how often it reads again, or paused.
- **Diagnostics**: tools to find out where a connection breaks: **ping** (are you
  there?, ICMP echo), **trace** (which stops, "hops", lie on the road, `tracepath`)
  and **look up** (what number does this name have?).
- The **network doctor** (expert: **connectivity checks**) is the diagnostics page's
  own list of checks, each explained in plain words.
- A **health check** is a repeated test (ping, TCP connect, HTTP status, DNS lookup,
  or "is this program running?") with an up/down rule. A **probe** is a small test
  the machine does itself, without starting a program: a TCP connect, an HTTP
  status, a DNS question.
- **Armed** means put on the machine by a plan for a background tick to follow. The
  **health tick** is wickd's background task that sleeps until an armed check is
  due, asks its probes, counts them with the up/down rule, and writes the results
  file `/var/lib/wick/health/state.json`.
- **System**: the router's own housekeeping: its name, the time, how it is feeling,
  what happened (its **log**, the diary).
- A **log server** (expert: **remote syslog target**) is another computer that keeps
  a copy of every log line.
- The **battery clock** (expert: **RTC**, real-time clock): the board has none. Its
  clock reads 1970 at every start and is right only after it asked a time server on
  the internet (**NTP**).
- The **time server** (expert: **NTP server**, chrony; NTP runs on UDP port 123): the
  router answers home devices' time questions, and nobody's question leaves the
  house.
- **Not known** (expert: **unread source**): what a page says instead of a
  conclusion when it could not read where the facts come from.

## A picture

```text
  the network doctor walks the road from the phone to the far end:

  phone --(1) Wi-Fi--> router --(2) road out--> hotel's router --(3)--> internet
                         |                           |
                   is the access point on?    is the router's own address
                                              private? (another router in front)
                         |
                   (4) names: does the phone book answer?
                   (5) the internet: a known page, or a sign-in page in the way?

  health check:  + + - + - - -  ->  down (3 failures in a row)
                 - - + +        ->  up   (2 successes in a row)
```

## How it really works

- **Signal words.** A Wi-Fi signal is a negative number in dBm; closer to zero is
  stronger. At or above -60 dBm is called **strong**, below -70 dBm **weak**, and in
  between **ok** (parameters `strong_signal_dbm` and `weak_signal_dbm`).
- **Private hardware addresses.** A hardware address whose first byte has its
  second-lowest bit set was made up by the device; phones do this for privacy, so a
  phone may look like a new device after it forgets the network.
- **Counters** live in the kernel, start at zero when the router starts, and see
  only what passes through the router: two devices at home talking to each other are
  not counted. Per-device counters are personal, so wick keeps them only in memory,
  and only if you turn them on.
- **History by month**: a snapshot (`wickd usage-snapshot <months>`) adds one line
  per connection to `/var/lib/wick/usage/history`. It refuses while the clock reads
  before 2026, because the board's clock is wrong until it has synced.
- **The connection table** (expert: **conntrack**) keeps one line per conversation
  passing the router, so replies find their way back (lesson 9). When it is full,
  new conversations are refused.
- **Up and down.** One missed answer changes nothing. A check is down after 3 failed
  tests in a row and up again after 2 passed tests in a row; tests run every 10 s and
  wait 4 s. A new check is "unknown" until enough results came in.
- **Time.** The clock always counts in UTC; the time zone only says how to show it.
  wickd's own timers (the keep window, login pauses) use a clock that never jumps, so
  a wrong wall clock cannot stretch or cut them. The time server never hands out a
  time it does not know: until it has synced, it marks its answers "not
  synchronised" and devices ignore them.
- **A copy of the log** goes to the log server over UDP or TCP port 514, not
  encrypted: send it to a computer at home, or over a tunnel.

## Try it in the lab

1. Open **Devices** (<http://127.0.0.1:8199/c/devices>): "Devices (1 connected now, 2
   more with an address still lent)". `pixel-9`, `10.77.0.203`, "Wi-Fi (wlp3s0)",
   "strong -46 dBm", hardware address `02:00:00:00:00:0d` marked **private**. The
   `printer` at `10.77.0.150` is "not seen now (address still lent)". "2 neighbours on
   other networks (the uplink, containers) are not listed here."
   <!-- lab: devices -->
2. Under **Advanced details**, change **Strong signal from** to `-40` and check the
   plan: "nothing to run", and "Nothing on the machine needs to change. Applying only
   saves these settings." It is only how the page names signals.
   <!-- lab: devices | strong_signal_dbm=-40 -->
3. Open **Usage** (<http://127.0.0.1:8199/c/usage>). **Each connection, since it came
   up**: the uplink `wlx020000000a90` received 750.4 MB and sent 76.4 MB. Below:
   "Conversations through the router now 4 of at most 262144". **Each device**: "Not
   counted."
   <!-- lab: usage -->
4. Turn on **Count each device** and check: the plan loads `table inet wick_usage`
   with the rule `iifname "br-wick" update @sent4 { ip saddr counter } comment "count
   what each home device sends"`. Instead, turn on **Add the counters to the history
   now**: "Add every
   connection's counters to the history (keeping 13 months)", low impact, which runs
   `/usr/local/bin/wickd usage-snapshot 13`.
   <!-- lab: usage | count_devices=on -->
   <!-- lab: usage | snapshot=on -->
5. Open the **live graph** at <http://127.0.0.1:8199/graphs>: "This page reloads
   itself every 10 s" and keeps "the last 60 readings in its memory, only while you
   watch". Choose a pace (3 s, 5 s, 10 s, 20 s) or **Pause**. In the lab every line
   says "now 0 kbit/s": the counters are recordings, so they never move.
6. Open **Diagnostics**. The **Network doctor** says: The Wi-Fi "fine" (the access
   point `wlp3s0` sends "Wick"); The road out "fine" (through `192.168.8.1`); Another
   router in front "unknown" (the uplink's own address `192.168.10.212` is private:
   double NAT); Names "fine" (`connectivity-check.ubuntu.com` was found); The
   internet "unknown" ("NetworkManager cannot tell: its connectivity check is off or
   has not run yet"). Choosing a **Tool** (ping, trace, look up) and a **Place to
   test** is a setting: in observe mode the plan says "nothing to run", and the tool
   runs only once its setting is saved.
   <!-- lab: diagnostics -->
   <!-- lab: diagnostics | tool=ping | target=192.168.8.1 -->
7. On **Health checks**, type `dns-home dns 10.77.0.1 example.com` and check the plan:
   "Arm 1 health check(s) for wickd's health tick", with the line written out in full
   as `dns-home dns 10.77.0.1:53 example.com` (port 53 added).
   <!-- lab: health-checks | checks=dns-home dns 10.77.0.1 example.com -->
8. Open **System**. **How the router is doing**: switched on for 21 h 3 min; load
   4.65, 4.36, 4.32; memory 9.4 GiB free of 14.9 GiB. **The clock**: time now
   `Tue 2026-12-01 00:35:58 UTC`, NTP on, synchronised yes, and the battery clock
   `Thu 1970-01-01 21:03:51 UTC` with the badge "no battery clock". In the **System
   log** find the line from `sshd`, "Invalid user admin from 192.0.2.44": someone tried a password.
   <!-- lab: system -->
9. Still on System, type `10.77.0.150` in **Send the system log to** and check: "Send a
   copy of the system log to udp 10.77.0.150:514", high impact, one `omfwd` line,
   checked with `rsyslogd -N1` before it is used.
   <!-- lab: system | log_server=10.77.0.150 -->
10. Open **Time server**: "Time for the home off". Turn on **Serve the time to home
    devices** and check: "Serve
    the time to the home networks (chrony allow)", writing `allow 10.77.0.0/24`.
    <!-- lab: time-server -->
    <!-- lab: time-server | serve=on -->
11. Find a **not known** answer: on **Address sharing**, "How long a shared
    conversation is remembered" says "unknown (the connection tracker is not loaded,
    or could not be read)". The page does not guess.
    <!-- lab: address-sharing -->

## Look at the code

How a signal gets its word, in
[`packages/router/src/jobs/devices/mod.rs`](../../packages/router/src/jobs/devices/mod.rs):

```rust
pub fn signal_word(dbm: i32, s: &Settings) -> (&'static str, Status) {
    let dbm = i64::from(dbm);
    if dbm >= s.tuning.get(&STRONG_SIGNAL) {
        ("strong", Status::Ok)
    } else if dbm < s.tuning.get(&WEAK_SIGNAL) {
        ("weak", Status::Warning)
    } else {
        ("ok", Status::Neutral)
    }
}
```

The phone's -46 dBm is at or above -60, so it is "strong", shown in the "ok" colour.
The cut-offs are parameters you can change, never numbers hidden in the code.

How a health check decides up or down, in
[`core/src/health.rs`](../../core/src/health.rs):

```rust
    pub fn record(&mut self, passed: bool, rule: &UpDownRule) -> Option<Verdict> {
        if passed {
            self.successes_in_a_row = self.successes_in_a_row.saturating_add(1);
            self.failures_in_a_row = 0;
        } else {
            self.failures_in_a_row = self.failures_in_a_row.saturating_add(1);
            self.successes_in_a_row = 0;
        }
```

- Each test result adds one to its own count and sets the other count back to zero:
  that is what "in a row" means.
- `saturating_add(1)` adds one but never overflows: a count that is already as big as
  it can be just stays there.

A few lines further, the verdict changes only when a count reaches its rule (2
successes for up, 3 failures for down); otherwise the old verdict stays. The tests
under it are written with plain numbers: `three_failures_in_a_row_mean_down`,
`two_failures_then_a_success_is_not_down`.

## What wick cannot do

- Run a speed test: it would send tens of megabytes to a stranger's server.
- Bind TCP, web and name checks to one uplink, or test HTTPS (only ping checks take
  `via`).
- List the programs running on the router: planned for later.
- Count traffic between two devices at home, or recognise a phone that made up a new
  hardware address.
- Keep the right time after a restart without the internet: the board has no battery
  clock, so schedules and certificate checks wait until the clock is synced.

## Quiz

1. Which three lists does the Devices page merge?
2. A device shows -72 dBm. Strong, ok or weak, with the default cut-offs?
3. A health check gets `+ - - + - -`. Is it down yet? Why or why not?
4. Why does the router refuse to take a snapshot while its clock says 1970?
5. The network doctor says "Another router in front". What can you not do then?

## For grown-ups

- ARP: RFC 826. Neighbour discovery: RFC 4861, section 7. DHCP host name option:
  RFC 2132, section 3.14. Locally administered MAC addresses: IEEE 802 rule, RFC 7042,
  section 2.1.
- Ping: ICMP echo, RFC 792; ICMPv6, RFC 4443. Trace and path MTU: tracepath(8).
  HTTP status lines: RFC 9110. DNS questions: RFC 1035.
- Up/down hysteresis: `core/src/health.rs`; BFD, RFC 5880, is the formal version;
  OpenWrt's mwan3track uses `up` and `down` counts.
- Syslog: RFC 5424; over UDP RFC 5426, over TCP RFC 6587; rsyslog `omfwd`.
- NTP: RFC 5905 (section 7.3 for the leap indicator, "not synchronised"); DHCP option
  42: RFC 2132, section 8.3. Time zones: the IANA time zone database.
- Conntrack: `/proc/sys/net/netfilter/nf_conntrack_count` and `nf_conntrack_max`.
- The chapters: `docs/manual/devices.md`, `usage.md`, `diagnostics.md`,
  `health-checks.md`, `system.md`, `time-server.md`; research:
  `docs/research/networking-sources.md`, sections 14, 16 and 17.

## Answers

1. The neighbour table (who answered from which hardware address), the Wi-Fi station
   list (who is joined, with signal), and the lease file (who was lent which
   address).
2. Weak: it is below -70 dBm.
3. No. It never had 3 failures in a row: the `+` in the middle set the failure count
   back to zero, and it ends with only 2 in a row.
4. Because the board has no battery clock: until it has synced its time, the date is
   wrong, and months would be added up under the wrong dates.
5. Forward a door from the internet to a device at home: knocks from outside stop at
   the other router (double NAT). Use a tunnel instead.
