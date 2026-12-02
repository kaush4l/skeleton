# Fixtures

Real command outputs, recorded from the router board (an arm64 Ubuntu 24.04 board
running NetworkManager 1.46, hostapd 2.10, nftables 1.0.9, iproute2 6.1) on
2026-12-01 at about 00:35 UTC, while it was serving the "Wick" access point on
`wlp3s0` (5 GHz, 80 MHz, bridged into `br-wick`, 10.77.0.1/24) and using a hotel
guest Wi-Fi as its uplink on a USB Wi-Fi adapter.

Tests parse these files, and the simulated machine answers from them, so a laptop
shows the board's real world.

## Private values were replaced

| Real value | Replaced with |
|---|---|
| every MAC address | `02:00:00:00:00:NN` (locally administered, one number per real address, the same everywhere) |
| interface names that contain a MAC (`wlx…`, `enx…`) | `wlx020000000a90` (USB Wi-Fi), `enx020000000e70` (USB Ethernet) |
| the hotel's network name | `Hotel-Guest` |
| the Tailscale network name and addresses | `example.ts.net`, `100.64.0.10`, `fd7a:115c:a1e0::10` |
| NetworkManager connection ids (UUIDs) | `00000000-0000-4000-8000-0000000000NN`, one number per real id, the same everywhere |
| the board's host name | `wick-board` |
| the access point's network name | `Wick` |

**Cleaning a new recording.** Run `scripts/sanitize-fixtures.py` from the repository root,
first without `--write` to see what it would change, then with it:

```
python3 -I scripts/sanitize-fixtures.py packages/router/fixtures/board
python3 -I scripts/sanitize-fixtures.py --write [--host-name wick-board] [--private FILE] packages/router/fixtures/board
```

It replaces MAC addresses, interface names made from them, UUIDs and the Tailscale network
name by shape, the host name with `--host-name`, and any other value listed in `--private FILE`
(one `real<TAB>stand-in` per line; keep that file outside the repository). It lists global
addresses and e-mail addresses for a person to replace. The test `programs::private_values`
(`packages/router/src/programs/mod.rs`) reads every file here and fails on a hardware address,
an interface name, a UUID, a Tailscale network or an address on the internet that is not a
stand-in, or on an e-mail address. Two public services are named there on purpose (GitHub in
`ss-tuanp.txt`, Ubuntu's time server in `journalctl-json.txt`): they say nothing about the
owner.

The host name was replaced with `--host-name wick-board --write` once the test lines that
spelled it were changed (round-2 integration).

**Recorded later, on 2026-12-01 at about 01:30 UTC** (read-only, then cleaned with the script
and a private pairs file kept outside the repository, so each radio keeps the stand-ins the
other recordings give it):

| File | Command |
|---|---|
| `iw-phy.txt` | `iw phy`: every radio's channels with their limits, and its radar widths. phy0 is the access point's radio (it can listen for radar at 20, 40, 80 and 160 MHz); phy1 the uplink's USB radio (it cannot) |
| `iw-dev.txt` | `iw dev`: which radio serves which interface (`wlp3s0` is on phy0), recorded with `iw phy`; the access point on channel 149, as `hostapd-wlp3s0.conf` says |
| `hostapd-v.txt` | `hostapd -v` (2>&1): hostapd 2.10; its copyright line, which names its author's e-mail address, is cut (the private-values test refuses e-mail addresses) |
| `dnsmasq-version.txt` | `dnsmasq --version`: dnsmasq 2.90, built with IPv6, DHCP, DHCPv6, conntrack, ipset, nftset, DNSSEC, TFTP and IDN2 (recorded read-only on 2026-12-01; nothing private in it) |
| `iw-wlp3s0-survey-dump.txt` | `iw dev wlp3s0 survey dump` (recorded read-only at about 10:10 UTC; nothing private in it): how busy each of 99 channels (2.4, 5 and 6 GHz) was when the access point's radio last listened there, with its noise floor; channel 149 (5745 MHz) is `[in use]`; no receive or transmit times |
| `iw-a9000-survey-dump.txt` | `iw dev wlx020000000a90 survey dump`, the uplink's USB radio, recorded with the one above and cleaned with the script (its interface name holds its MAC): 98 channels, no noise, 0 ms everywhere but 6 GHz channel 1, where it reports being busy longer than it listened (a count wick does not use) |

Not recorded (they need root on the board): the nftables ruleset and the DHCP lease
file. Files for those, when present, are marked **synthetic** in their first lines.

`board/` holds one file per command; the file name says which command made it
(`ip-route-all.json` = `ip -j route show table all`).

## Synthetic files

These files were written by hand, because reading the real ones needs root on the
board, the board does not run that way, or they were not recorded. Each says **synthetic** in its
first line, except JSON and one-number files, which cannot hold a comment: this table is their mark.

| File | Stands in for |
|---|---|
| `hostapd-wlp3s0.conf` | `/etc/hostapd/wlp3s0.conf`: the board's working template, with the password `example-passphrase` |
| `dnsmasq-br-wick.leases` | `/var/lib/NetworkManager/dnsmasq-br-wick.leases`: one lease for the phone seen in `ip-neigh.json`, two for documentation MAC addresses (RFC 7042) |
| `nmcli-wick-lan.txt` | the `wick-lan` profile's address and pool settings, as `nmcli -t -f ... connection show wick-lan` prints them |
| `nft-ruleset.json` | `nft -j list ruleset` (needs root): NetworkManager 1.46's shared-mode table for `br-wick` (`table ip nm-shared-br-wick`, as `src/core/nm-firewall-utils.c` writes it: masquerade for 10.77.0.0/24, and a forward chain that rejects traffic into or out of the bridge that is not its own), and iptables-nft tables from Docker (its bridges `docker0`, `br-a64306831755`, `br-aee2f3cc9290`) and Tailscale (`ts-input`, `ts-forward`, `ts-postrouting`), in the nftables JSON schema (`libnftables-json(5)`). JSON has no comments, so the first line's `metainfo` `release_name` says **SYNTHETIC** (nftables 1.0.9 calls itself "Old Doc Yak #3"); nft prints the whole answer on one line, the line breaks are ours |
| `ss-tuanp.txt` | `ss -H -t -u -a -n -p` as root (process names need root): the listeners of the recorded `ss-tulpn.txt`, plus wickd on 10.77.0.1:8088 and 100.64.0.10:8088, the owner's phone (10.77.0.203) on the admin page, an SSH session over Tailscale from 100.71.1.33, and one connection of the router's own |
| `nmcli-connections-files.txt` | the real `nmcli-connections.txt` as `nmcli -t -f NAME,UUID,TYPE,DEVICE,ACTIVE,FILENAME connection show` prints it; the FILENAME column is written by hand |
| `nmcli-device-wlx020000000a90.txt` | `nmcli -t -f GENERAL.STATE,...,DHCP4 device show wlx020000000a90`, written from the real address, route and DNS fixtures |
| `nmcli-guest-a9000.txt` | the uplink profile's plain fields (`nmcli -t -f connection.id,...,ipv4.dns connection show guest-a9000`); no secret |
| `nmcli-guest-a9000-metric.txt` | the uplink profile's route cost (`ipv4.route-metric:-1`, NetworkManager's default) |
| `iw-phy-de.txt` | `iw phy` for a made-up radio set to Germany (wireless-network tests, NET-14): channels 12 and 13 allowed, 144 and 149 to 165 disabled, radar channels with iw's `DFS state` and `DFS CAC time` lines (60 s, and 600 s on 120 to 128). Not a real radio's values, and not taken from the regulatory database |
| `iw-reg-de.txt` | `iw reg get` with the kernel set to `DE: DFS-ETSI` (made up in iw's shape; wick reads only the country line) |
| `nmcli-wick-lan-more.txt` | the home profile with spanning tree and IPv6 fields (`bridge.stp:yes`, `ipv6.method:disabled`) |
| `od-random.txt` | 32 fixed "random" bytes from `od -A n -t x1 -N 32 /dev/urandom`, so tests can check what is made from them; never for a real machine |
| `od-random-64.txt` | 64 fixed "random" bytes from `od -A n -t x1 -N 64 /dev/urandom` (a new tunnel end's key and pre-shared key), so tests can check what is made from them; never for a real machine |
| `curl-generate-204.txt` | the internet check's answer when the internet works (`204 `) |
| `ip-6-rule.json` | `ip -j -6 rule`: the kernel's IPv6 rules and Tailscale's (5210 to 5270), as on the IPv4 side |
| `tailscale-status.json` | `tailscale status --json`, cut to the fields wick reads; its `_synthetic` field says so; the peer 100.71.1.33 is the one in table 52 |
| `tailscale-prefs.json` | `tailscale debug prefs`, cut to the fields wick reads; its `_synthetic` field says so |
| `proc-rp-filter-all.txt` | `/proc/sys/net/ipv4/conf/all/rp_filter`: `2` (loose, systemd's default) |
| `proc-fib-multipath-hash-policy.txt` | `/proc/sys/net/ipv4/fib_multipath_hash_policy`: `0` (the kernel's default) |
| `apt-list-upgradable.txt` | `apt list --upgradable` (software): needs package lists from `apt-get update` (a network fetch, as root); Ubuntu 24.04 arm64 names and versions |
| `apt-20auto-upgrades.txt` | `/etc/apt/apt.conf.d/20auto-upgrades` (software), as Ubuntu installs it with automatic security updates on |
| `apt-ubuntu.sources` | `/etc/apt/sources.list.d/ubuntu.sources` (software), Ubuntu 24.04's arm64 package servers and their key |
| `systemctl-activestate-unattended-upgrades.txt` | `systemctl show -p ActiveState --value unattended-upgrades.service` (software) |
| `systemctl-activestate-inactive.txt` | `systemctl show -p ActiveState --value` for a unit that is not running (software's background upgrade and list check) |
| `stat-apt-lists.txt` | `stat --format=%Y /var/lib/apt/lists` (software): when the package lists last changed |
| `dpkg-query-unattended-upgrades.txt` | `dpkg-query --show --showformat=${db:Status-Abbrev} unattended-upgrades` (software, F-35): **synthetic**, written by hand from dpkg-query(1); the service runs on the board, its package state was not recorded |
| `ddns-answer-good.txt` | a dyndns2 provider's answer to a public-name update (hosting, F-20): **synthetic**, written from the provider's documentation, not recorded (No-IP's "Interpret Response" page); a documentation address |
| `ddns-answers-dyndns2.txt` | the dyndns2 answers hosting reads, one a line (good, nochg, badauth, nohost, abuse, badagent, 911, dnserr): **synthetic**, written from the providers' documentation, not recorded (No-IP's "Interpret Response", Dynu's "IP Update Protocol"); documentation addresses |
| `journalctl-json.txt` | `journalctl -o json --no-pager -n 200` (system): eight system-log entries in systemd 255's JSON form (reading the system journal needs root or the `adm` group); one carries a forged second line and a terminal escape, one a message that is not UTF-8 (a byte array), one no message |
| `journalctl-kernel-drops.txt` | `journalctl -k -o json --no-pager -n 200` (gatekeeper, logged drops): three lines wick's `log prefix "wick-drop ..."` rules would write, in the kernel's nf_log form (Linux 6.8), and one kernel line that is not wick's; the gatekeeper has never run on the board |
| `timedatectl-list-timezones.txt` | `timedatectl list-timezones` (system): a short excerpt (the real list has about 600 names) |
| `date-weekday-time.txt` | `date "+%u %H:%M"` (schedules): the local weekday and time at the recording, Tuesday 00:35 UTC |
| `ping-uplink-router.txt` | `ping -n -c 1 -w 4 -- 192.168.8.1` (health checks): one reply from the uplink's next router, in iputils' form (a ping from the board was not recorded) |
| `hostapd-cli-v.txt` | `hostapd_cli -v`, which wick asks (it prints to standard output and ends well; `hostapd -v` ends with an error code): the version recorded in `hostapd-v.txt`, as hostapd_cli prints it, since both come from one source package |
| `iw-wlp3s0-scan-dump.txt` | `iw dev wlp3s0 scan dump` after a survey (`iw dev wlp3s0 scan ap-force` needs root and makes the access point leave its channel, so it was not run on the board): six networks, among them the hotel's from `nmcli-wifi-list.txt`, one hidden (a name of zero bytes), one on 2.4 GHz and one on a radar channel |
| `systemctl-list-timers.txt` | `systemctl list-units --all --type=timer --plain --no-legend` (schedules): a stock Ubuntu 24.04 timer list, parser test only (the simulated board does not answer with it; of units it remembers only the ones a plan started or stopped) |
| `proc-net-nf-conntrack.txt` | `/proc/net/nf_conntrack` (usage, the connection list; root only): four entries in the kernel's own format (`ct_seq_show`), documentation addresses (RFC 5737, RFC 3849) and the board's home and uplink addresses; accounting (`packets=`, `bytes=`) on the first only |
| `journalctl-dnsmasq-today.txt` | `journalctl -t dnsmasq --since today -o cat --no-pager -n <lines>` (blocklist, counting what it turned away): dnsmasq 2.90's `log-queries` lines for a few questions, two answered from the blocklist's hosts file, three from its wildcard names, one local name and one forwarded (documentation address, RFC 5737); counting is off on the board, so nothing was recorded |

Recorded, not synthetic: `ip-link-stats.json` (`ip -j -s link`), `timedatectl.txt`
(`timedatectl show`), `proc-uptime.txt`, `proc-loadavg.txt` and `proc-meminfo.txt`
(`/proc/uptime`, `/proc/loadavg`, `/proc/meminfo`); `services.txt` is
`systemctl is-active hostapd@wlp3s0 NetworkManager tailscaled` (recorded; health checks ask
`systemctl show -p ActiveState --value` one unit at a time, which prints the same word, so the
simulated board answers each from its line); `ss-tulpn.txt` is
`ss -tulpnH` (recorded as wickd's unprivileged user, so most lines name no program; the
jobs ask `ss -H -t -u -a -n -p`, answered from the synthetic `ss-tuanp.txt`, and the
reader's test reads both).

## Synthetic answers in the simulated machine

Two answers come from `simulated.rs` itself, not from a file here:

Since ARCH-4 the short synthetic files and unit states below sit beside their reader, in that
program's `RECORDED` list (`programs/conntrack.rs`, `proc.rs`, `rsyslog.rs`, `sshd.rs`,
`systemctl.rs`); the clock and the folder listing are still the simulated machine's own.

| Command | Answer |
|---|---|
| `date -u +%Y-%m-%dT%H:%M:%SZ` | `2026-12-01T00:35:58Z`, the board's clock in `timedatectl.txt` when the recordings were made (synthetic) |
| `ls -1 -- <folder>` | the names of the files the simulated machine keeps in that folder (written by plans or tests), or `ls`'s "No such file or directory" failure when there are none |
| `/proc/sys/net/netfilter/nf_conntrack_count` and `_max` | `4` and `262144` (the kernel's default limit on a board with this much memory), matching `proc-net-nf-conntrack.txt` (synthetic) |
| `/proc/sys/net/ipv4/conf/all/ignore_routes_with_linkdown` | `0`, the kernel's default (`Documentation/networking/ip-sysctl.rst`); not recorded on the board (synthetic) |
| `/etc/rsyslog.conf` | two lines: a synthetic note and Ubuntu's `$IncludeConfig /etc/rsyslog.d/*.conf`; rsyslog 8.2312 is installed on the board (recorded 2026-12-01), the file was not recorded |
| `/etc/ssh/sshd_config` | two lines: a synthetic note and Ubuntu's `Include /etc/ssh/sshd_config.d/*.conf`; sshd listens on port 22 in `ss-tuanp.txt`, the file was not recorded (round-4 LN-5) |
| `/etc/passwd` | a synthetic note, `root` and `ubuntu` (the first user of Ubuntu's images), so the lab can plan SSH keys; not the board's accounts |
| `nft -j list ruleset` after a plan | the recorded ruleset with each table a plan loaded (`nft -f`) in place of any recorded one of its name: its chains with type, hook, priority and policy, its sets, each rule with its comment and no statements except the masquerade lines (round-4 UI-4) |
| `systemctl show -p ActiveState --value <unit>` after a plan | `active` once a plan started, restarted or enabled it with `--now`, `inactive` once a plan stopped or disabled it with `--now`; otherwise the recorded answer |
| `modinfo -F filename <module>` (the showcase only) | `/lib/modules/6.8.0-synthetic/kernel/net/sched/<module>.ko.zst` for the queue modules a stock Ubuntu 24.04 kernel ships (`sch_cake`, `sch_htb`, `sch_fq_codel`, `ifb`, `act_mirred`, `cls_matchall`); the kernel version is made up, `modinfo` was not recorded (round-4 LN-6) |
| a file under `/etc/wick` | with `Simulated::with_settings`, the file of that name in wickd's settings folder on the laptop (read only; plans still write to memory) |
| a rule of a table a plan loaded (round-5 UI-21; this widens the `nft -j list ruleset` row above) | its statements too when every word of the line is one the simulated machine reads (`iifname`, `oifname`, `meta <key>`, `ip`/`ip6 saddr`/`daddr`, `tcp`/`udp`/`th dport`/`sport`, `icmp`/`icmpv6 type`, `ct state`, then one verdict); any other line has none, as before |
| `curl … --output <file> <address>` (round-5 UI-21) | the file holds a stand-in list (a first line saying it is synthetic and names nothing was fetched, then `0.0.0.0` with three documentation names, RFC 2606) |
| `gpg … --symmetric --output <file>` and `--decrypt` (round-5 UI-21) | the sealed file is an armoured block saying it is synthetic; the machine keeps the copy and its passphrase in memory, so `--decrypt` with the same passphrase file writes the copy back, another passphrase fails with `Bad session key`, and a copy it did not seal fails |
| `stat --format=%Y <file>` for a file the machine keeps (round-5 UI-21) | the clock above, in seconds since 1970 |
| `/usr/local/bin/wickd blocklist-summary` and `blocklist-build` (round-5 UI-21) | the blocklist's own code (`registry::run_job_command_on`) run on the files the machine keeps; with nothing downloaded the summary is `built exact none`, `built exact6 none`, `built wildcard none`, `kept 0`, as the recorded line was |
| `nmcli connection modify`, `add`, `delete` (round-5 UI-21) | kept; the next `nmcli -t -f <fields> connection show <profile>` gives the recorded answer with the fields a plan set in place, the profile and device lists drop deleted profiles and add new ones, a new bridge is in `ip -j addr` and `ip -j link` with its address (drawn from the recorded `br-wick`), and `nm-shared-<bridge>` follows shared mode: gone when a profile leaves it, made (from the recorded `br-wick` table) for a new shared bridge |
| `ip -j -4` or `-6 route show table all` after `ip [-6] route replace` or `del` (round-5 NET-24, for the firewall lane) | the roads a plan made first (`dst`, `gateway`, `dev`: the one named, or the connection whose recorded network holds the next router; `protocol`, `metric`, `table` when not main), then the recorded roads no plan replaced or removed |
| `iw dev` after `systemctl restart hostapd@<radio>.service` (round-5 UI-21) | each `bss=` block of `/etc/hostapd/<radio>.conf` is an extra access point after the recorded radios, and a port of its `bridge=` in `ip -j addr` and `ip -j link`; stopping the unit takes them away |

## Hand-written answers inside tests

Some questions were never asked on the board, because they leave the router,
need root, or show state the board does not have yet: `ping`, `tracepath`,
`resolvectl query`, `nmcli -t networking connectivity`, `modinfo`, a
blocklist download, `tc` with wick's own queues in place, and wick's own
files (the dnsmasq drop-ins, resolved's drop-in). Their tests answer them
with short texts written in the programs' documented shapes, each marked
**synthetic** in a comment beside it, on top of the recordings above. The
jobs that use `resolvectl status`, `timedatectl show` and `tc -j qdisc show`
read the real recordings `resolvectl.txt`, `timedatectl.txt` and
`tc-qdisc.json`.

## Written from documentation, not recorded (the board page)

No Raspberry Pi was ever recorded for wick. The board module's tests answer as a Pi would,
with texts **written from documentation, not recorded**; each is in the test that uses it,
with its source in a comment, and none is a file here or in the simulated machine:

| Where | Stands in for | Written from |
|---|---|---|
| `src/board/pi_tests.rs` | a Raspberry Pi 4 and a Compute Module 4: `/proc/device-tree/model` and `compatible` (with their zero bytes), `ip -j link` (`lo`, `eth0`, `wlan0`), `/sys/class/net/eth0/{uevent,device/uevent,speed}`, `/sys/class/net/wlan0/uevent`, the LED folder (`ACT`, `PWR`, `mmc0::`) and files, `thermal_zone0` (`cpu-thermal`), a CM4's `config.txt` | raspberrypi/linux rpi-6.12.y (`bcm2711-rpi-4-b.dts`, `bcm2711-rpi-cm4.dts`: model, compatible, `brcm,bcm2711-genet-v5`, the LED label `PWR`; `ACT` as the Pi 5's dts names it), the zone `cpu-thermal` (Linux's `bcm283x.dtsi`), Linux `Documentation/ABI/testing/sysfs-class-net`, `sysfs-class-thermal`, `Documentation/leds/leds-class.rst`, iproute2's JSON; the speed, temperature and which light is lit are made up. `iw phy` answers a failure: none was recorded |
| `src/board/identity.rs` | a Pi 4's device tree root, a PC's `/sys/class/dmi/id/` | the same dts; the DMI shape |
| `src/board/sensors.rs` | a Pi 4's lights and sensor | as `pi_tests.rs` |
| `src/board/radios.rs` | a radio's device file on the SDIO bus (`DRIVER=brcmfmac`, `SDIO_ID=02D0:4345`) | the kernel's SDIO uevent keys (`drivers/mmc/core/sdio_bus.c`) |
| `src/board/config_txt.rs` | `config.txt` antenna lines (`[cm4]`, `dtparam=ant2`) | raspberrypi.com/documentation/computers/compute-module.html, "Antenna (CM4 and CM5)"; config_txt.html, "Model filters" |
| `src/board/ports.rs`, `src/programs/iw.rs` | a bridge's and a Wi-Fi device's `uevent`; a radio's `iw phy` with no antenna lines | the kernel's shapes (synthetic, marked so in the tests) |

The recorded board's own `iw-phy.txt`, `iw-dev.txt` and `ip-link.json` are what the board page
shows on the simulated machine; its sysfs files, LEDs and heat sensors were never recorded, so
the page says they could not be read there (`simulated.rs`, `NOT_RECORDED_FOLDERS`).

