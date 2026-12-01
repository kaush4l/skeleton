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
