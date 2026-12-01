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

Not recorded (they need root on the board): the nftables ruleset and the DHCP lease
file. Files for those, when present, are marked **synthetic** in their first lines.

`board/` holds one file per command; the file name says which command made it
(`ip-route-all.json` = `ip -j route show table all`).

## Synthetic files

Some files were written by hand, because reading the real ones needs root on the
board (and two of them hold private values), or a network refresh that was not
recorded, or because the real one adds nothing. Each says **synthetic** in its
first line.

| File | Stands in for |
|---|---|
| `hostapd-wlp3s0.conf` | `/etc/hostapd/wlp3s0.conf`: the board's working template, with the password `example-passphrase` |
| `dnsmasq-br-wick.leases` | `/var/lib/NetworkManager/dnsmasq-br-wick.leases`: one lease for the phone seen in `ip-neigh.json`, two for documentation MAC addresses (RFC 7042) |
| `nmcli-wick-lan.txt` | the `wick-lan` profile's address and pool settings, as `nmcli -t -f ... connection show wick-lan` prints them |
| `apt-list-upgradable.txt` | `apt list --upgradable` (software): needs package lists from `apt-get update` (a network fetch, as root); Ubuntu 24.04 arm64 names and versions |
| `apt-20auto-upgrades.txt` | `/etc/apt/apt.conf.d/20auto-upgrades` (software), as Ubuntu installs it with automatic security updates on |
| `apt-ubuntu.sources` | `/etc/apt/sources.list.d/ubuntu.sources` (software), Ubuntu 24.04's arm64 package servers and their key |
| `systemctl-is-active-unattended-upgrades.txt` | `systemctl is-active unattended-upgrades.service` (software) |
| `systemctl-is-active-inactive.txt` | `systemctl is-active` for a unit that is not running (software's background upgrade and list check); the real one also exits 3 |
| `stat-apt-lists.txt` | `stat --format=%Y /var/lib/apt/lists` (software): when the package lists last changed |
| `journalctl-json.txt` | `journalctl -o json --no-pager -n 200` (system): eight system-log entries in systemd 255's JSON form (reading the system journal needs root or the `adm` group); one carries a forged second line and a terminal escape, one a message that is not UTF-8 (a byte array), one no message |
| `timedatectl-list-timezones.txt` | `timedatectl list-timezones` (system): a short excerpt (the real list has about 600 names) |
| `date-weekday-time.txt` | `date "+%u %H:%M"` (schedules): the local weekday and time at the recording, Tuesday 00:35 UTC |
| `timedatectl-ntp-synchronized.txt` | `timedatectl show -p NTPSynchronized --value` (schedules), from the recorded `NTPSynchronized=yes` in `timedatectl.txt` |
| `ping-uplink-router.txt` | `ping -n -c 1 -W 4 192.168.8.1` (health checks): one reply from the uplink's next router, in iputils' form (a ping from the board was not recorded) |
| `systemctl-list-timers.txt` | `systemctl list-units --all --type=timer --plain --no-legend` (schedules): a stock Ubuntu 24.04 timer list, parser test only (not answered by the simulated board, which keeps no unit state) |

`timedatectl.txt` is `timedatectl show` (recorded); `proc-*.txt` are `/proc/uptime`,
`/proc/loadavg` and `/proc/meminfo` (recorded); `services.txt` is
`systemctl is-active hostapd@wlp3s0 NetworkManager tailscaled` (recorded; health checks ask
one unit at a time, so the simulated board answers each from its line); `ss-tulpn.txt` is
`ss -tulpnH` (recorded as wickd's unprivileged user, so most lines name no program).

## Synthetic answers in the simulated machine

Two answers come from `simulated.rs` itself, not from a file here:

| Command | Answer |
|---|---|
| `date -u +%Y-%m-%dT%H:%M:%SZ` | `2026-12-01T00:35:58Z`, the board's clock in `timedatectl.txt` when the recordings were made (synthetic) |
| `ls -1 -- <folder>` | the names of the files the simulated machine keeps in that folder (written by plans or tests), or `ls`'s "No such file or directory" failure when there are none |
