# Bringing settings from OpenWrt (first part)

Features 12.9, F-61. This chapter says what the OpenWrt importer reads today, where each fact
comes from, and what is left. It is the same idea as DD-WRT's importer (`docs/dropin/dd-wrt.md`,
section 10): the old router's settings are written into the blanks of wick's own job forms,
each job makes its own plan, and you read every plan before anything runs.

**Not yet on a page.** The reader is built and tested in the router package
(`packages/router/src/dropin/openwrt.rs`, `uci.rs`). The page that takes the text
(`/import/openwrt`) and the agent's tool belong to the web server and are not built yet; until
they are, nothing on the router reads OpenWrt's text.

## What you give it

The text `uci export` prints on the OpenWrt router (run it over SSH and copy the output), or the
text of the files in `/etc/config` one after another. A section after a `package` line belongs to
that file; text without `package` lines is placed by each section's kind (`interface` is
network's, `wifi-iface` wireless's). A line the reader does not take (a quoted value running over
two lines, two statements joined by `;`) is skipped with a note naming its line.

## What comes across

| OpenWrt option | wick job › field | How it is read |
|---|---|---|
| `system.@system[0].hostname` | system › hostname | lower-cased; left out unless a host name [O1] |
| `system.@system[0].zonename` | system › time_zone | a place name like `Europe/Berlin` (spaces, as LuCI writes them, become `_`); `timezone` (the clock rule made from it) is not needed [O1] |
| `network.lan.proto`, `ipaddr` (a list, `192.168.1.1/24`), `netmask` (older files) | home-network › address | the first IPv4 address with its size; a second address is left out; a home network that is not `static` is left out [O1, O2] |
| `dhcp` section with `interface 'lan'`: `start`, `limit`, `leasetime`, `ignore` | address-pool › first, last, lease_seconds | `start` counts from the network's address and `limit` is how many (defaults 100, 150, 12h) [O3]. OpenWrt itself moves a range that leaves the network's hosts or holds the router's address [O4]; such a range is left out here, never moved. A lease time is a number with `s`, `m`, `h`, `d` or `w` (seconds without a letter); `infinite` is left out. `ignore '1'` (DHCP off) is left out: wick's pool has no off switch. The pool **comes after** the Home network plan |
| `host` sections: `mac`, `ip`, `name` | address-pool › fixed | one MAC and one IPv4 address; a name that is no host name is dropped with a note; several MACs or a DUID are left out [O3] |
| `wifi-iface` with `mode 'ap'` (or none written), on `network 'lan'`, not `disabled`, on a radio not `disabled` | wireless-network | of these, the one on a 5 GHz radio, else the first; the others are left out, one line each [O5] |
| `…ssid`, `…hidden`, `…isolate` | name, hidden, isolation | [O5] |
| `…encryption` (`method+cipher`), `…key` | security, password (secret) | `psk2` → WPA2; `psk`, `psk-mixed` → WPA2 with a note; `sae`, `psk3` → WPA3; `sae-mixed`, `psk3-mixed` → WPA2/WPA3; open, OWE and WEP are left out; Enterprise is left out (its server settings are not read yet) [O6] |
| `wifi-device`: `band` (`2g`, `5g`, `6g`) or `hwmode` (older), `channel`, `htmode`, `country` | band, channel, width, country | `auto` → `auto`, the Wireless network page's "chosen at start", which never takes a radar channel; the width is the number in `htmode` (`HE80` → 80); 20, 40 and 80 come across. The country is two letters and is proposed **on its own**, as the Wireless network page asks [O5] |
| `network.wan.proto` `dhcp`, `static` (`ipaddr`, `netmask`, `gateway`), `pppoe` (`username`, `password`) | uplink › way, addressing, address, gateway, pppoe_user, pppoe_password (secret) | other kinds are left out [O2, O7] |
| `redirect` sections | door-forwarding › doors | only a door from the `wan` zone with target DNAT; `proto` `tcp`, `udp` or both (the default); `src_dport` (a number or a range), `dest_ip`, `dest_port`; `src_ip` comes across as the door's senders. A door limited by something wick's doors do not have (times, `src_mac`, `src_dip`, `src_port`, an ipset, a rate) is left out rather than opened wider; IPv6 doors are left out; a range door whose `dest_port` is another range (8000-8010 to 9000-9010) is left out, since wick's range doors keep the same numbers inside; a door with `enabled '0'` is not needed. The doors **come after** the Home network plan, as the pool does [O8] |

Every other option is listed by name, never by its value: radio facts (`path`, `macaddr`,
`type`) as the old router's hardware, the rest as names with no rule. The admin login is never
read (OpenWrt keeps it outside these files anyway).

## What is left (not built)

- The page and the agent's tool (the web server's part).
- A guest network, a second radio's network, VLANs and switch settings, IPv6 (`wan6`, `odhcpd`),
  name lookup (`dnsmasq` options, `wan`'s `dns`), DDNS, WireGuard and other tunnels, firewall
  zones and rules, SQM, schedules, the backup archive (`sysupgrade -b`, a `.tar.gz`) as a file.

## Sources (read for the facts only, nothing copied)

O1 OpenWrt's `package/base-files/files/bin/config_generate` (the first `system` and `lan`
sections) · O2 netifd's `proto.c` (`ipaddr` a list, `netmask`, `gateway`) · O3 OpenWrt's
`package/network/services/dnsmasq/files/dnsmasq.init` (`start`, `limit`, `leasetime` and their
defaults; `host`'s `mac`, `ip`, `name`) · O4 `package/base-files/files/bin/ipcalc.sh` (how a
range is moved inside the network) · O5 the wifi-scripts' option schemas
`wireless.wifi-device.json` and `wireless.wifi-iface.json` · O6 the wifi-scripts' `iface.uc` (the
encryption words) · O7 `package/network/services/ppp/files/ppp.sh` (`username`, `password`) · O8
firewall4's `fw4.uc` (`parse_redirect`: the options, `proto` default `tcpudp`, target `dnat`) ·
uci's `file.c` (the quoting rules). All read on GitHub's copies of OpenWrt's trees
(`openwrt/openwrt`, `openwrt/netifd`, `openwrt/firewall4`, `openwrt/uci`) on 2026-12-01;
openwrt.org's own pages refused automated reading behind a bot check that day.
