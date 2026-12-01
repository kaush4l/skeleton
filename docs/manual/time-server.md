# Time server

Every device needs the right time: to check that a web site is the real
one, to run its own timers, to put the date on a photo. Most devices ask a
time server somewhere on the internet. The router can be the home's time
server instead: devices ask it, nobody's question leaves the house, and a
camera or a switch that may not reach the internet still gets the time.

The router itself gets the time from the internet, as it does today. Its
board has no battery clock, so after every start it knows the time only
once the internet has told it. Until then it answers devices that it does
not know the time yet, and they keep their own: it never hands out a
wrong time.

## How it really works

- **NTP** (Network Time Protocol version 4, RFC 5905) runs over UDP port
  123. A client asks, the server answers with its time and how sure it is.
  RFC 5905 section 9 describes the server's part.
- **chrony** (`chronyd`) is an NTP client and server in one. It sets the
  router's clock from the internet's time servers and, with an `allow`
  line, answers clients on that subnet. It replaces systemd-timesyncd,
  which can only ask (an SNTP client): installing chrony removes it, and
  chrony then sets the router's clock.
- **Not synchronised, not served.** chrony answers clients with a "not
  synchronised" mark (the leap indicator, RFC 5905 section 7.3) until it
  has the time, and clients ignore such answers. wick never adds chrony's
  `local` directive, which would serve the board's own clock: without a
  battery that clock reads 1970 after a start, and a home that took it
  would fail every certificate check.
- **Telling devices.** A device learns the time server's address from
  DHCP option 42 (RFC 2132 section 8.3) or from its own settings. The
  Address pool hands out option 42 with the router's address on each
  network this page serves, while chrony runs: it reads that from the
  machine (this page's `wick-serve.conf` and `chrony.service`), never from
  this page's settings, and its page says when its next plan will start or
  stop telling devices. The gatekeeper's home zones already reach every
  door of the router but the admin ones, so UDP 123 needs no rule there;
  guests and isolated zones are not served, and the uplink never.
- **Who may ask.** One `allow` line per subnet of the named home networks,
  worked out from their addresses (`ip -j addr`). The uplink is never one.
  wick's gatekeeper keeps every door, port 123 included, shut to the uplink.

## The ways

### chrony

Trade-off: a full NTP server and client in one, the time servers' own
choice; it replaces systemd-timesyncd, and must be installed first.

- Needs: `chronyd` (`apt install chrony`). The board does not have it
  (recorded 2026-12-01): until it is installed, this page says what to
  install and plans nothing.
- Reads: `ip -j addr`, wick's file `/etc/chrony/conf.d/wick-serve.conf`,
  and `chronyc -n -c tracking` (its last field is the leap status).
- Changes: that file, and `systemctl restart chrony.service`.

## What this page shows

- **Time for the home**: off, serving, or "not synchronised"; each subnet
  that may ask; the router's address to give devices (option 42); where
  the facts came from and what could not be read.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `serving_time` | Serves the time | NTP server (chrony allow) | a state, in words |
| `clock_right` | Its own clock | chrony synchronised | not known on the recorded board: chrony could not tell |
| `networks_served` | Home networks that may ask | subnets in chrony's allow lines | count |
<!-- end of the numbers -->

Beside them, the page shows these as facts: each subnet that may ask, and the router's address to give devices (DHCP option 42).

## Settings

### Serve the time to home devices

On: devices on the named networks may ask the router for the time (UDP
port 123) instead of a server on the internet. Default: off.

### Networks that may ask

The home networks whose devices may ask, by connection name, separated by
spaces (`br-wick`). Each must have an address here. Never the uplink.

## Exactly what Apply does on the board

One step, high impact:

1. Write `/etc/chrony/conf.d/wick-serve.conf` (Ubuntu's `chrony.conf`
   reads `confdir /etc/chrony/conf.d`):

```
# Written by wick-router (time server): who may ask this router for the time. wickd rewrites it.
# br-wick
allow 10.77.0.0/24
```

   The network's name sits on a comment line of its own: chronyd takes a
   comment only as a whole line, and the address pool reads the `allow`
   lines back to tell devices to ask the router for the time (DHCP option
   42). Tests check that every line here is one chronyd takes and wick
   reads back.

2. `systemctl restart chrony.service`: chrony reads `allow` at start. The
   router's clock keeps running; a device asking in that moment asks
   again.

Switching it off removes the file and restarts chrony. Undo puts the old
file back and restarts chrony again.

## Safety notes

- **High impact**: the file opens a service (UDP 123) to the subnets it
  names; an agent's change waits for you.
- **Never a wrong time**: chrony serves only a synchronised clock, and wick
  never tells it otherwise.
- **The uplink stays shut**: only home subnets are allowed, and the
  gatekeeper shuts every door on the uplink.

## Sources

- RFC 5905, Network Time Protocol Version 4, sections 7.3 (leap indicator)
  and 9 (peer and server processes):
  https://www.rfc-editor.org/rfc/rfc5905.html
- RFC 2132 section 8.3, the NTP servers DHCP option (42).
- chrony 4.5 manual pages: chrony.conf(5) (`allow`, `confdir`, `local`),
  chronyc(1) (`tracking`, `-c` for CSV): https://chrony-project.org/documentation.html
