# Access rules

Every device at home has a hardware address, a name it was born with, a bit
like a car's number plate. The router can look at the number plate of
everything that wants to drive out onto the street (the internet), and say
"not you, not now".

An access rule is one such sentence: "the tablet with number plate
02:00:00:00:00:0e may not go out from 21:00 to 07:00, Sunday to Thursday".
Or "the console may never go out". During its window, everything the device
sends out through the router is turned back at the gate, even a video that
was already playing. The device can still talk to the router and to the
other devices at home, so the printer still prints and the family's photo
frame still works.

A rule is not a lock the device cannot pick. If the device puts on a new
number plate (phones can make up a "private address" for each Wi-Fi), the
router does not recognise it. If it uses mobile data, it never passes the
router at all. The page says so.

## How it really works

- The rules live in one nftables table, `table inet wick_access`, in a
  chain on the `forward` hook (traffic passing through the router). Its
  policy is accept: it only ever turns traffic away.
- Each rule matches the source MAC address (`ether saddr`), so it covers
  IPv4 and IPv6 alike (A-05) and every packet the device sends, not only
  new connections: conversations it had open stop too.
- **Time windows** use nftables time matching: `meta day` (0 is Sunday) and
  `meta hour` (a range of times of day), added to nftables and Linux in
  2019; nft(8) of the board's nftables 1.0.9 documents both. The two are
  not judged on the same clock. The kernel compares the time of day in UTC
  (nft turns the times written in the file from the router's zone into UTC
  when the file loads), but the day on its own clock, which is UTC unless
  the battery clock keeps local time (`LocalRTC=yes`; Linux
  `net/netfilter/nft_meta.c` judges the weekday with the zone systemd gives
  the kernel, and systemd gives one only then). So wick works out, for each
  window, the days it falls on in the kernel's clock: it asks `date +%z`
  how far the router's clock is from UTC, cuts the window wherever a day
  ends on either clock, and writes each piece with the kernel's days and
  the router's times. In New York (UTC-05:00), "mon-fri 21:00-07:00" is
  written on Tuesday to Saturday, because Monday 21:00 there is Tuesday
  02:00 in UTC; in India (UTC+05:30), a window past midnight is cut at
  05:30 too, where UTC's day ends. On a router whose clock is UTC (the
  board's), nothing moves and times mean exactly what they say all year. In
  a zone with daylight saving, the windows are an hour off after a change
  until the rules are applied again (the plan says so). When the offset
  cannot be read, time windows are refused; "always" rules still work.
- A window that crosses midnight (21:00 to 07:00) is written in pieces: on
  a UTC router, 21:00:00 to 23:59:59 on the chosen days, and 00:00:00 to
  06:59:59 on the day after each of them. The end of a window is not part
  of it.
- The board has no battery clock: until it has set its clock from the
  network, it may think it is 1970. Time windows wait for a set clock.
- Packets to the router itself (input) and between devices on the same home
  network (bridged) never pass the forward hook, so a rule can never cut
  anyone off this page.

## The ways

One way does this job.

### nftables: wick's own table

Trade-off: the kernel enforces the rules by itself, even while wickd is
stopped, for IPv4 and IPv6 alike; a device that changes its hardware
address escapes its rule, and times follow the router's clock and time zone.

- Needs: `nft` (`apt install nftables`).
- Reads: `nft -j list ruleset` (needs root), its own file and
  `/etc/nftables.conf`, `timedatectl show` (the time zone; whether the clock
  is set; whether the battery clock keeps local time), `date +%z` (how far
  the router's clock is from UTC, asked only when the zone is not UTC),
  `ip -j neigh` (which devices are online now), and `ss` (who is
  talking to an admin door, so the plan can name your own device).
- Writes: `/etc/wick/nftables/wick_access.check` and
  `/etc/wick/nftables/wick_access.nft`.
- Cannot: block websites for one device (below), block by port or service
  yet, or block by words inside pages (not planned: HTTPS hides them).
- **Websites for one device** are not built. What is possible: dnsmasq
  (2.87 or later, the board has 2.90 when built with it) can put the
  addresses a listed site answers with into an nftables set (`nftset=`), in
  this job's table, and a rule drops that device's traffic to them. What it
  cannot do: a device using its own encrypted DNS never asks the router, so
  nothing is learned; big hosting and CDN addresses carry many sites, so
  others are caught too; and a site's addresses are known only once someone
  looks it up. The design is architecture O18. The Blocklist blocks a site
  for every device today.

## What this page shows

- **Devices off the internet**: each rule, its device, its window, and
  whether the device is online now (and at which address).
- The router's clock: its time zone, and whether it is set.
- **The rules' table**: loaded or not, changed by hand or not, loaded at
  boot or not.
- **What a rule cannot stop**: a new hardware address, mobile data, a
  device's own encrypted DNS, keywords inside pages.

## Settings

### Devices off the internet

One rule per line: a short name, the device's hardware (MAC) address, then
`always`, or the days and a time span:

```
bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00
console 02:00:00:00:00:0f always
lunch 02:00:00:00:00:0e sat,sun 12:00-13:00
```

Days: `daily`, `weekdays`, `weekends`, or day names (`sun`, `mon`, `tue`,
`wed`, `thu`, `fri`, `sat`) and ranges separated by commas (`mon-fri`,
`fri-mon`): the same words the schedules page reads; a day named twice is
refused. Times: `HH:MM`, 00:00 to 23:59; a span that ends earlier than it
starts runs past midnight. Refused: a group or all-zero MAC address, a
window that starts and ends at the same time (write `always`), two rules
with one name. The device's hardware address is on the Devices page.
Expert: `ether saddr` with `meta day` and `meta hour`, then
`reject with icmpx admin-prohibited`.

### Most rules

How many rules the list may hold. Unit: rules. Default 64, from 1 to 1024.

## Exactly what Apply does on the board

1. Write `/etc/wick/nftables/wick_access.check` and run
   `nft -c -f /etc/wick/nftables/wick_access.check` (low impact).
2. Write `/etc/wick/nftables/wick_access.nft` and run
   `nft -f /etc/wick/nftables/wick_access.nft` (high impact): one
   transaction that replaces only `table inet wick_access`. For the bedtime
   rule above:

```
chain forward {
	type filter hook forward priority filter; policy accept;
	ether saddr 02:00:00:00:00:0e meta day { "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday" } meta hour "21:00:00"-"23:59:59" reject with icmpx admin-prohibited comment "access rule bedtime: off the internet"
	ether saddr 02:00:00:00:00:0e meta day { "Monday", "Tuesday", "Wednesday", "Thursday", "Friday" } meta hour "00:00:00"-"06:59:59" reject with icmpx admin-prohibited comment "access rule bedtime: off the internet"
}
```

Undo loads the old file again, or removes the table if there was none. With
no rules, the table and its file are removed; undo loads it back.

What you notice: a device in a rule loses the internet at once during its
window. The plan says which time zone the times follow (and, outside UTC,
the offset used and that the days are the kernel's), and when a rule names
the device you are using right now.

## Safety notes

- A rule can cut a device off, so every plan is high impact and waits for
  Keep (an agent's plan waits for you).
- A rule never blocks the router itself, so it cannot shut you out of this
  page, even from the device it names (E-07).
- Time windows wait until the clock is set from the network (L-08, N-08).
- Bypasses are listed on the page (K-04): a changed hardware address, another
  network, the device's own DNS.

## Sources

- nft(8), meta expressions `day` and `hour`, Ubuntu 24.04 (nftables 1.0.9):
  https://manpages.ubuntu.com/manpages/noble/man8/nft.8.html
- nftables bug reports on `meta hour` and time zones (why the board's UTC
  clock is the exact case): https://bugzilla.netfilter.org/show_bug.cgi?id=1737
- Linux v6.8, `net/netfilter/nft_meta.c`: `nft_meta_weekday()` subtracts
  `sys_tz.tz_minuteswest`, `nft_meta_hour()` uses UTC:
  https://elixir.bootlin.com/linux/v6.8/source/net/netfilter/nft_meta.c
- OpenWrt firewall4, Time Restrictions on traffic rules:
  https://openwrt.org/docs/guide-user/firewall/firewall_configuration
