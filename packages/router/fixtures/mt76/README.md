# mt76 fixtures (synthesized)

**Nothing here was recorded on a router.** These are the outputs a Xiaomi Redmi AX6S (MT7622B
with its 2.4 GHz radio, MT7915E for 5 GHz, mt76 driver, OpenWrt 25.12 with `wpad`) should print,
written from the mt76 driver's behaviour, `iw`'s output format, the kernel's regulatory database
and the AX6S page (`docs/boards/xiaomi-redmi-ax6s.md`, `docs/comparison/openwrt-ax6s.md`). Each
file is marked synthesized (first line, for the text files hostapd's tools print; here) until a
real recording replaces it. Replace them with `iw phy`, `iw dev`, `iw reg get`, `iw dev <if>
survey dump`, `hostapd_cli -v` and the build probe of the unit, cleaned with
`scripts/sanitize-fixtures.py` (ticket AX6S-6).

What was assumed, and where the real unit may differ:

| Assumption | If wrong |
|---|---|
| phy0 is the SoC's 2.4 GHz radio: HT only, no HE (the ticket says so; Xiaomi's 574 Mbit/s on 2.4 GHz suggests HE there) | the radio gets HE lines from `iw phy`, nothing else changes |
| phy1 is the MT7915E on 5 GHz: 2x2, VHT160, HE160, 16 access points, radar detect widths up to 160 MHz | the width and radar checks read what the file says |
| interface names are OpenWrt's `phy0-ap0`, `phy1-ap0`; the addresses are stand-ins (`02:00:00:00:00:NN`) | none |
| the kernel is not self-managed: `iw reg get` has only a `global` block | a per-radio block changes `see_country` |
| before the country is set the world rules (`00`) apply: every 5 GHz channel is "no IR" | the country-first plan is still right, it just changes nothing |
| mt76's survey gives noise only for the channel in use (the other channels have times but no noise): AX6S-6, OpenWrt patch 470 | the planner reads the extra values |

| File | What it stands for |
|---|---|
| `iw-phy.txt` | `iw phy` under `country US` (channels, flags, `DFS state` and `DFS CAC time` lines, the combination line with `radar detect widths`) |
| `iw-phy-world.txt` | the same before the country is set (`country 00`): every 5 GHz channel `no IR` |
| `iw-reg-us.txt`, `iw-reg-world.txt` | `iw reg get` after and before `iw reg set US` |
| `iw-dev.txt` | `iw dev`: `phy1-ap0` on 5 GHz channel 36, 160 MHz, `phy0-ap0` on 2.4 GHz channel 6 |
| `iw-phy1-ap0-survey-dump.txt`, `iw-phy0-ap0-survey-dump.txt` | `iw dev <if> survey dump` with noise only on the channel in use |
| `hostapd-cli-v.txt`, `hostapd-v.txt` | the version lines of an OpenWrt snapshot hostapd |
| `hostapd-build-basic.txt`, `hostapd-build-full.txt` | the build probe of `wpad-basic-mbedtls` and of `wpad-mbedtls` |

The files are read only by tests in `packages/router/src/jobs/wireless_network/mt76_tests.rs`;
the simulated machine does not serve them.
