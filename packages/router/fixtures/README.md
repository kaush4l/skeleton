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

Five files were written by hand, because reading the real ones needs root on the
board (and two of them hold private values). Each says **synthetic** in its first line.

| File | Stands in for |
|---|---|
| `hostapd-wlp3s0.conf` | `/etc/hostapd/wlp3s0.conf`: the board's working template, with the password `example-passphrase` |
| `dnsmasq-br-wick.leases` | `/var/lib/NetworkManager/dnsmasq-br-wick.leases`: one lease for the phone seen in `ip-neigh.json`, two for documentation MAC addresses (RFC 7042) |
| `nmcli-wick-lan.txt` | the `wick-lan` profile's address and pool settings, as `nmcli -t -f ... connection show wick-lan` prints them |
| `nft-ruleset.json` | `nft -j list ruleset` (needs root): NetworkManager 1.46's shared-mode table for `br-wick` (`table ip nm-shared-br-wick`, as `src/core/nm-firewall-utils.c` writes it: masquerade for 10.77.0.0/24, and a forward chain that rejects traffic into or out of the bridge that is not its own), and iptables-nft tables from Docker (its bridges `docker0`, `br-a64306831755`, `br-aee2f3cc9290`) and Tailscale (`ts-input`, `ts-forward`, `ts-postrouting`), in the nftables JSON schema (`libnftables-json(5)`). JSON has no comments, so the first line's `metainfo` `release_name` says **SYNTHETIC** (nftables 1.0.9 calls itself "Old Doc Yak #3"); nft prints the whole answer on one line, the line breaks are ours |
| `ss-tuanp.txt` | `ss -H -t -u -a -n -p` as root (process names need root): the listeners of the recorded `ss-tulpn.txt`, plus wickd on 10.77.0.1:8088 and 100.64.0.10:8088, the owner's phone (10.77.0.203) on the admin page, an SSH session over Tailscale from 100.71.1.33, and one connection of the router's own |

`ip-link-stats.json` (`ip -j -s link`) and `timedatectl.txt` (`timedatectl show`) are recorded, not synthetic.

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
