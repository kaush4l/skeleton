# Round 2: everything on the real board, read-only

2026-12-01 ~07:50 UTC. The release binary built from `dev/firmware` after the round-2 fixes
(`5110af8`, `aarch64-unknown-linux-musl`, 6,712,240 bytes) ran on the router board (Ubuntu
24.04 arm64, kernel 6.8, NetworkManager 1.46.0, nft 1.0.9, hostapd 2.10) as the normal user,
in a throwaway settings folder, with `--machine linux`, observe mode, listening on
127.0.0.1:8088 only. No root helper was started, no admin password was set, and the only
access was a `read` MCP token made for this run (look only), deleted afterwards. Every job was
read once with the MCP `look` tool, then the server was stopped. Nothing was applied.

To make this run possible, `5110af8` lets observe mode use a test settings folder on the real
machine (CD-02 had fixed the folders for every mode); apply mode and the boot put-back still
refuse a moved folder.

## What worked

| Check | Result |
|---|---|
| Start as a normal user, observe mode, loopback only | serves; says plainly that the journal folder, the published admin names and the journal key cannot be written without root, and that observe mode works |
| All 27 jobs answer `look` | yes, 27 of 27, no error answers; 113 ms to 835 ms each (software and system are the slowest: they read package lists and the journal) |
| Memory | 5.5 MB resident when listening, 6.6 MB after all 27 looks (budget 20 MB) |
| `wireless-network` | channel 149 (5745 MHz), 80 MHz, WPA2 + WPA3, 0 devices joined at that moment: matches the board. hostapd's control socket and file are root-only: it fell back to `iw` and said so |
| `uplink` | the USB Wi-Fi adapter, next router 192.168.8.1; notes the private uplink address (double address sharing) |
| `tunnel` | Tailscale running; says which home devices the other ends may reach is the gatekeeper's call |
| `gatekeeper` | "off: wick guards nothing of its own", lists the doors the uplink can knock on now, the boot order, and the kernel switches that differ from the hardened values |
| `door-forwarding` | refuses with "double NAT": the uplink's address is private, so forwarded doors would not be reachable from the internet |
| Read failures | every root-only source (nft ruleset, NetworkManager lease file, hostapd file and socket) is reported on the page as "could not read", with the command and its error |

## Bugs found (to fix)

| ID | Job | What happened | Cause | Fix |
|---|---|---|---|---|
| BD-05 | address-sharing | Says "nobody shares: home devices cannot reach the internet" while the same page says the firewall rules could not be read. NetworkManager's shared mode is sharing the uplink on this board, and home devices do reach the internet. | The "nobody shares" sentence is drawn from an empty rule list, without asking whether the list was read. | When the ruleset could not be read, say "not known (the rules need root to read)" instead of a conclusion. Check every job for the same pattern: no conclusion from a source that could not be read. A test with an unreadable ruleset. |
| BD-06 | server | 5.9 s from start to listening on the board (observe mode). | Start-up looks before the listener opens. | Measure what start does on the board; open the listener first or make the start-up looks lazy. Not urgent; matters for boot and for restarts after an update. |
| BD-07 | server | `wickd --version` is unknown ("I do not know --version"). | No version flag. | Add `--version` (crate version and commit), and show the same on the System page and in MCP `serverInfo`. |

## What the board itself shows (not a wick bug)

wick's gatekeeper is off on this board (observe mode only, never applied). With no firewall of
wick's own, the page lists services listening on every address, so devices on the uplink's
network can reach them: tcp 22 (sshd), udp 67 (DHCP), udp 5353 (mDNS), udp 41641
(Tailscale) and a few high UDP ports. The uplink here is a travel router's private network,
so only devices joined to that travel router can knock. Turning the gatekeeper on is an
apply-mode change and waits for the owner. The page also lists kernel switches that accept or
send ICMP redirects (`accept_redirects`, `send_redirects`) where the hardened value is 0.

## Not tried (needs the owner)

Apply mode, the root helper, the boot units (`wick-helper`, `wick-apply-kept`,
`wick-apply-kept-network`, `wickd`), TLS on a home-network listener, and anything that
writes `/etc/wick` or `/var/lib/wick`.
