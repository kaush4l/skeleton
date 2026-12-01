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

These files were written by hand, because reading the real ones needs root on the
board, the board does not run that way, or they were not recorded. Each says **synthetic** in its
first line, except JSON and one-number files, which cannot hold a comment: this table is their mark.

| File | Stands in for |
|---|---|
| `hostapd-wlp3s0.conf` | `/etc/hostapd/wlp3s0.conf`: the board's working template, with the password `example-passphrase` |
| `dnsmasq-br-wick.leases` | `/var/lib/NetworkManager/dnsmasq-br-wick.leases`: one lease for the phone seen in `ip-neigh.json`, two for documentation MAC addresses (RFC 7042) |
| `nmcli-wick-lan.txt` | the `wick-lan` profile's address and pool settings, as `nmcli -t -f ... connection show wick-lan` prints them |
| `nmcli-connections-files.txt` | the real `nmcli-connections.txt` as `nmcli -t -f NAME,UUID,TYPE,DEVICE,ACTIVE,FILENAME connection show` prints it; the FILENAME column is written by hand |
| `nmcli-device-wlx020000000a90.txt` | `nmcli -t -f GENERAL.STATE,...,DHCP4 device show wlx020000000a90`, written from the real address, route and DNS fixtures |
| `nmcli-guest-a9000.txt` | the uplink profile's plain fields (`nmcli -t -f connection.id,...,ipv4.dns connection show guest-a9000`); no secret |
| `nmcli-guest-a9000-metric.txt` | the uplink profile's route cost (`ipv4.route-metric:-1`, NetworkManager's default) |
| `nmcli-wick-lan-more.txt` | the home profile with spanning tree and IPv6 fields (`bridge.stp:yes`, `ipv6.method:disabled`) |
| `od-random.txt` | 32 fixed "random" bytes from `od -A n -t x1 -N 32 /dev/urandom`, so tests can check what is made from them; never for a real machine |
| `curl-generate-204.txt` | the internet check's answer when the internet works (`204 `) |
| `ip-6-rule.json` | `ip -j -6 rule`: the kernel's IPv6 rules and Tailscale's (5210 to 5270), as on the IPv4 side |
| `tailscale-status.json` | `tailscale status --json`, cut to the fields wick reads; its `_synthetic` field says so; the peer 100.71.1.33 is the one in table 52 |
| `tailscale-prefs.json` | `tailscale debug prefs`, cut to the fields wick reads; its `_synthetic` field says so |
| `proc-rp-filter-all.txt` | `/proc/sys/net/ipv4/conf/all/rp_filter`: `2` (loose, systemd's default) |
| `proc-fib-multipath-hash-policy.txt` | `/proc/sys/net/ipv4/fib_multipath_hash_policy`: `0` (the kernel's default) |
