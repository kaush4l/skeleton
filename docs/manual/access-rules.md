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
  `/etc/wick/nftables/wick_access.nft`; with sites, its own dnsmasq drop-in
  `/etc/NetworkManager/dnsmasq-shared.d/wick-access.conf`. Also reads, for
  that: the home profile (`nmcli`), `ip -j addr`, `iw dev`, wick's dnsmasq
  drop-in, and the drop-in itself.
- Needs, for sites: the home network in NetworkManager's shared mode (its
  dnsmasq reads the drop-in), and dnsmasq built with nftset (the board's
  2.90 says `nftset` in `dnsmasq --version`).
- Cannot: block by port or service yet, or block by words inside pages (not
  planned: HTTPS hides them).
- **Sites for one device** (architecture O18). The home network's dnsmasq
  puts the addresses a listed site answers with (for that name and every
  name under it) into two sets in this job's table, one per family, and a
  rule rejects that device's traffic to them. What it cannot do: a device
  using its own encrypted DNS (DNS over HTTPS in a browser, a VPN) never
  asks the router, so nothing is learned; big hosting and CDN addresses
  carry many sites, so others are caught too for that device; a site is
  caught only after it is looked up through the router, so an address the
  device learned earlier, or before the rules were loaded again (which
  empties the sets), works until its next lookup. The Blocklist blocks a
  name for every device.

## What this page shows

- **Devices off the internet**: each rule, its device, its window, and
  whether the device is online now (and at which address).
- The router's clock: its time zone, and whether it is set.
- **Sites kept from one device**, each with its device.
- **The rules' table**: loaded or not, changed by hand or not, loaded at
  boot or not.
- **An hour off**: after a daylight-saving change, the offset the windows
  were written for and the one now (the file records it), with the plan
  that puts them right ready.

Nothing is concluded from what could not be read (round-2 board run,
BD-05): an unread neighbour table says "not known", never "not heard from
lately"; unread rules say the table's state is not known; an unread clock
refuses time windows; an unread socket list makes the plan say it cannot
tell whether a rule names your own device.
- **What a rule cannot stop**: a new hardware address, mobile data, a
  device's own encrypted DNS, keywords inside pages.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `rules_table` | Rules table | nftables table inet wick_access | a state, in words |
| `access_rules` | Rules | per-device access schedules | count |
| `sites_kept` | Sites kept from a device | per-device domain blocks | count |
| `devices_heard` | Devices heard from | neighbour entries (ip neigh) | count |
| `at_an_admin_door` | Devices at an admin door now | established sockets to admin ports | count |
| `clock_for_rules` | The clock the times use | system clock synchronised (NTP) | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: the router's offset from UTC that the time windows were written for, and the offset now (after a daylight-saving change).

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

### Sites kept from one device

One line per device: a short name, its hardware (MAC) address, then 1 to
32 sites: `homework 02:00:00:00:00:0e example.com video.example`. A site
covers every name under it. Names are checked (letters, digits, `-`, at
least two labels; no top-level domain alone). At most 32 lines. Expert:
dnsmasq `nftset=/<site>/.../4#inet#wick_access#site_<name>_v4,6#inet#wick_access#site_<name>_v6`,
then `ether saddr <MAC> ip daddr @site_<name>_v4 reject with icmpx
admin-prohibited` (and IPv6).

### Most rules

How many rules the list may hold. Unit: rules. Default 64, from 1 to 1024.

### How long a site's address is kept

After a lookup, a site's address stays in the device's set this long, then
is forgotten until the next lookup. Unit: seconds. Default 86400 (a day),
from 600 to 604800. Expert: the sets' `flags timeout; timeout <n>s`.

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

With a time window, the file's first line inside the table says the offset
it was written for (`# windows for offset +0100`).

3. With sites, when the drop-in changes: write
   `/etc/NetworkManager/dnsmasq-shared.d/wick-access.conf` and bring up
   again only the network of the devices named (the one each was last seen
   on, from `ip -j neigh`; the home network for a device not seen), then
   restart hostapd for its access points (high impact: every device on that
   network drops for a few seconds). The drop-in names sites and sets, never
   a device, so moving a line to another device or changing a window never
   restarts anything. A new site does: NetworkManager's dnsmasq reads its
   files only when it starts, and NetworkManager starts it only with the
   network; a dnsmasq of wick's own that restarts alone is not built. The
   table is loaded first, so the sets exist before dnsmasq fills them. Undo
   puts the old drop-in back and restarts the same network again. Sites
   need a dnsmasq built with `nftset` (`dnsmasq --version`; the board's
   is); without it the page refuses them, because dnsmasq would refuse the
   line and stop.

Undo loads the old file again, or removes the table if there was none. With
no rules and no sites, the table and its file are removed (and the drop-in,
with a restart); undo loads it back.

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
- dnsmasq(8), 2.90, `--nftset` (the addresses answered for a domain go into
  a set; `4#` and `6#` choose the family): https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
- nft(8), SETS: sets with `flags timeout` and a default `timeout`.
