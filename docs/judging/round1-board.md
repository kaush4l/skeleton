# Round 1: the foundation on the real board

2026-12-01 ~02:00 UTC. The release binary (`aarch64-unknown-linux-musl`, 2,343,072 bytes)
ran on the router board (Ubuntu 24.04 arm64, NetworkManager 1.46.0, iproute2 6.1,
hostapd 2.10) as the normal user `arduino`, in a throwaway settings folder
(`~/wick-test/etc`), with `--machine linux`, observe mode, listening on 127.0.0.1:8088
only. Access was through an MCP token made for this test (`wickd token`); no admin
password was set, so the server correctly refused every login. Each built job was read
with the MCP `look` tool. The server was stopped afterwards.

## What worked

| Check | Result |
|---|---|
| Start, observe mode, loopback only | serves; says "no admin password is set, so nobody can log in" |
| Memory | 2,268 KB resident after start |
| `wireless-network` | Network name, channel 153 (5765 MHz), 80 MHz, 1 device, radio `wlp3s0`: all match the board. hostapd's control socket is root-only, so it fell back to `iw` and **said so on the page**. The hostapd file is root-only too: reported as "could not read", password shown as "not known to wickd". |
| `devices` | The one phone, 10.77.0.203, Wi-Fi on `wlp3s0`, signal -37 dBm "strong", MAC flagged **private** (randomised). Lease file root-only: reported, not hidden. |
| `road-map` | Default route via 192.168.8.1 on the USB Wi-Fi (metric 100), the home network on `br-wick`, docker bridges marked "link down", Tailscale's table 52 explained in plain words. |
| Token shown once, only its hash stored, settings file mode 600 | yes |

## Bugs found (to fix)

| ID | Job | What happened | Cause | Fix |
|---|---|---|---|---|
| BD-01 | address-pool | Every field "unknown"; `nmcli … -f …ipv4.shared-dhcp-range…` exits 2: "invalid field 'ipv4.shared-dhcp-range'" | NetworkManager 1.46 has no `ipv4.shared-dhcp-range` / `ipv4.shared-dhcp-lease-time` (the brief that said it does was wrong). In 1.46, shared mode's range and lease are fixed by NetworkManager. | The `nm-shared` way reads only fields 1.46 has, reports the fixed range NetworkManager uses, and its `Way::check` says it cannot change the range or lease ("use the dnsmasq way"). Probe the NetworkManager version (or the field list) instead of assuming. Add a standalone-dnsmasq way for custom ranges. |
| BD-02 | road-map | Every IPv6 route listed twice | On iproute2 6.1, `ip -j route show table all` already returns both families (36 rows, 14 IPv6); the way also runs `ip -j -6 route show table all` | Ask `ip -j -4 route show table all` and `ip -j -6 route show table all`; add a test that no route appears twice. Re-record the fixture with `-4`. |
| BD-03 | MCP | With the version header but no `_meta`, the error says "Unsupported protocol version" while listing that same version as supported; header and body rules are hard to discover | error path picks the wrong message | Say exactly which of header / `_meta` / `Mcp-Method` / `Mcp-Name` is missing; document a working `curl` example in the README. |
| BD-04 | server | Journal and undo record default to `/var/lib/wick`, which a normal user cannot write; observe mode starts anyway without saying apply would fail | default path | Say at start when the journal folder is not writable, and refuse apply mode in that case. |
