# This board

A router is a small computer. Like any computer it is built from parts: a
main chip, a Wi-Fi radio with one or more antennas, sockets for network
cables, a few little lights, and sensors that feel how warm the chip is.
Before a router promises you anything ("two Wi-Fi networks", "a fast cable
port"), it should know which parts it has. This page is its identity card
and its parts list.

Some facts the parts can say about themselves: a Wi-Fi radio knows which
channels it may use and how wide it may send. Some facts no part can say:
whether its antenna is printed on the board or screwed into a socket. For
those, wick keeps a short list of boards it knows, each fact with the
paper it came from. If your board is not on the list, the page shows only
what the board reports, and says so. It never makes a name or a fact up.

## How it really works

**What the machine is called.** A small ARM board describes itself in a
**device tree**, a tree of facts the boot loader hands to Linux. Its root
has a `model` (words, like "Raspberry Pi 4 Model B Rev 1.4") and
`compatible` (short names, most exact first: `raspberrypi,4-model-b`, then
the chip, `brcm,bcm2711`). Linux shows them as files in
`/proc/device-tree/`, with an invisible zero byte after each name. A PC has
a table in its firmware instead (SMBIOS, shown as DMI in
`/sys/class/dmi/id/`): the maker, the product and the main board. wick
matches its list of known boards against the `compatible` names only:
the `model` words change with each revision.

**The radios.** `iw phy` lists every Wi-Fi radio (a **wiphy**, named
`phy0`, `phy1`) with what it may do, as the kernel's nl80211 interface
reports it:

- each **band** (2.4, 5 and 6 GHz) and its channels; a channel marked
  "radar detection" is shared with radar (**DFS**), so an access point must
  listen there first;
- the **channel widths**: 20 MHz always; 40 MHz when its HT abilities have
  the "Supported Channel Width Set" bit; 80 MHz with VHT (802.11ac) on top;
  160 MHz with VHT's 160 MHz bits; and the widths its HE (802.11ax)
  abilities allow an access point (`HE40/HE80/5GHz`, `HE160/5GHz`), which
  are the only ones 6 GHz lists;
- the **antennas**, as two bit masks: `Available Antennas: TX 0x3 RX 0x3`
  means two antennas (one bit each) to send and to hear; `Configured
  Antennas` are the ones in use. Some drivers (brcmfmac, the Raspberry
  Pi's) do not report antennas at all;
- the **interface modes** it can take (`AP` means it can be an access
  point) and its **valid interface combinations**: `#{ AP } <= 16` means
  sixteen access points at once, `total <= 16` sixteen interfaces of any
  kind.

`iw dev` says which interface each radio runs now, and each radio's
device file (`/sys/class/ieee80211/phy0/device/uevent`) names its driver
and its bus: `PCI_ID` for a card on a PCI bus, `SDIO_ID` for a chip on the
SDIO bus (the Raspberry Pi's), a USB `PRODUCT` for a stick.

**The cable ports.** `ip -j link` lists every network device. Only some are
real sockets: a bridge, a tunnel, a Wi-Fi interface and the pipes that
containers use (veth pairs, which `ip` shows stacked on another device) are
not. A real Ethernet port has a `device` link to its hardware
(`/sys/class/net/<port>/device/uevent`, which names its driver) and no
`DEVTYPE` in its own `uevent` file (a bridge says `bridge`, Wi-Fi says
`wlan`). Whether a cable is in comes from the kernel's flags: `LOWER_UP`
means the other end answers, `NO-CARRIER` means nothing is there. The
speed both ends agreed is in `/sys/class/net/<port>/speed`, in Mbit/s.
When those files cannot be read, a port is recognised by its name, as
systemd names network devices: `en` is Ethernet, then `o` or `d` for one
on the board itself, `s` for a slot, `p` for a PCI bus (with `u`, on USB),
`x` for a name made from its hardware address (often a USB adapter). The
page says which way each port was found.

**The lights and the heat sensors.** Linux lists each light in
`/sys/class/leds/`: its `brightness` (`0` is off) and its `trigger`, what
makes it light up, with the active one in brackets (`none [mmc0] timer`:
it blinks when the memory card is read). It lists each heat sensor (a
**thermal zone**) in `/sys/class/thermal/thermal_zone<N>/`: its `type`
(`cpu-thermal`) and its `temp`, in thousandths of a degree Celsius
(`48312` is 48.3 °C). A light whose name holds a colon (`mmc0::`, the
kernel's "device:colour:function" names) is listed by name only: a
declaration's `*` stands for one plain name, so wick never reads a file
through such a name.

**A Compute Module's antenna.** A Raspberry Pi Compute Module 4 or 5 has an
antenna on the module and a u.FL socket for one outside. The boot settings
file `config.txt` chooses one when the board starts: `dtparam=ant1` the one
on the module (the default), `dtparam=ant2` the one outside,
`dtparam=noant` neither. The file can have sections for some boards only
(`[cm4]`, `[pi5]`, `[all]` for every board again); wick follows them, skips
lines meant for another board, and lists lines under a condition it does
not judge (a pin, a screen, a serial number) as "not judged". Raspberry Pi
OS keeps the file at `/boot/firmware/config.txt` since Bookworm; older
systems at `/boot/config.txt`. wick reads the first one it finds.

All of this reading lives in one place, `packages/router/src/board/`,
which is not a job: any job may use the same facts the same way.

## The ways

### The kernel's own files, iw and ip

The only way. It asks in two rounds: first the machine's name, `iw phy`,
`iw dev`, `ip -j link`, the folders of lights and heat sensors (`ls -1`)
and `config.txt`; then, from those answers, each radio's, port's, light's
and sensor's own files, and each port's link modes (`ethtool <port>`). It
needs nothing installed: without `iw` (Ubuntu Server for Raspberry Pi does
not install it) the radios card says why the radios are not known, without
`ethtool` each port's top speed says why it is not known, and the rest of
the page still works. It changes nothing.

What it cannot do: tell whether a cable is on an antenna socket (no radio
can); read Wi-Fi 7 (EHT) widths such as 320 MHz.

## What this page shows

- **This board** (the "now" card): the model and short names (or a PC's
  maker, product and main board), whether wick knows the board, and the
  papers the known board's facts come from. On a machine nothing names, it
  says "not named" and why.
- **Wi-Fi radios**: one row per radio (its interfaces now, whether it can be
  an access point and how many at once, its antennas, its driver and bus),
  then one row per band (channels it may use, how many are shared with
  radar, the widths). For a known board, its own Wi-Fi chip and antenna,
  and for a Compute Module the antenna `config.txt` chooses.
- **Cable ports**: each port, where it sits, whether a cable is in, the
  speed agreed now, its top speed (the fastest link mode ethtool lists for
  it, like `1000baseT/Full`: 1000 Mbit/s), its driver, and whether it was
  found by the kernel's files or by its name. For a known board, also its
  own port's top speed from the board's papers.
- **Little lights (LEDs)**: each light, on or off, and what makes it light
  up.
- **Heat sensors**: each sensor, what it measures and how hot it is, marked
  hot from "Hot from".
- **Not here**: changing the antenna, Wi-Fi 7 widths.

## What this job measures

Each number is read from the same looks as the page. A part that could not
be read is "not known" with the reason, never a zero.

- `board_name`: what this board is, in words (a state, not a number): the
  device tree's `model`, or the PC's maker and product. Read from
  `/proc/device-tree/model` or `/sys/class/dmi/id/`.
- `radios`: how many Wi-Fi radios there are, a count. Read from `iw phy`.
- `radios_able_to_serve`: how many of them can be an access point, a count.
  Read from `iw phy` (`AP` among the supported interface modes).
- `most_access_points`: the most Wi-Fi networks one radio can send at once,
  a count. Read from `iw phy`'s valid interface combinations.
- `antennas`: the antennas the radios' drivers report, added up, a count.
  Read from `iw phy` (`Available Antennas`); not known when no driver
  reports them.
- `ethernet_ports`: how many cable ports there are, a count. Read from `ip
  -j link` and `/sys/class/net/`.
- `ethernet_ports_with_cable`: how many have a cable in whose other end
  answers, a count. Read from `ip -j link` (`LOWER_UP`).
- `fastest_link`: the fastest speed a port agreed now, in bits per second.
  Read from `/sys/class/net/<port>/speed` (Mbit/s).
- `leds`: how many lights the kernel lists, a count. Read from
  `/sys/class/leds/`.
- `temperature_sensors`: how many heat sensors the kernel lists, a count.
  Read from `/sys/class/thermal/`.
- `hottest_temperature`: the hottest sensor now, in degrees Celsius
  (thousandths, as the kernel counts). Read from
  `/sys/class/thermal/thermal_zone<N>/temp`.

## Settings

One parameter, under Advanced details. It changes only this page.

### Hot from

A heat sensor at or above this is marked hot on this page. A Raspberry Pi
starts to slow its processor down between 80 °C and 85 °C, so 80 is the
default. Unit: °C. Default 80, range 40 to 120. Changing it runs nothing on
the router; the new value is only kept.

## Exactly what Apply does on the board

Nothing. The plan of every change on this page is empty: the one setting
only colours the page, and Keep saves it to `/etc/wick/board.json`. No
command is run, so there is nothing to undo and nobody notices anything.
Like every advanced setting, a change to "Hot from" counts as high impact,
so an agent's change waits for the owner.

## Safety notes

- The page only reads. It declares no change at all, so a mistake here
  cannot change the router.
- Every name it shows came from the machine (a model, a driver, a light's
  name): control characters are taken out and the length is capped before
  it reaches a page or an agent.
- It never writes `config.txt`. The firmware reads that file only while
  the board starts, and a wrong antenna choice silences the Wi-Fi until
  someone takes the card out and edits it on another computer.
- A light whose name is not one plain name is never read through that name:
  the same rule as every declaration (`wick_core::reach`).

## Sources

- Devicetree Specification, "Root node" (the `model` and `compatible`
  properties) and "Property values" (`<stringlist>`, zero-terminated).
- Linux, `Documentation/devicetree/bindings/arm/bcm/bcm2835.yaml` (the
  Raspberry Pi boards' `compatible` names), and raspberrypi/linux branch
  rpi-6.12.y, `arch/arm64/boot/dts/broadcom/` (each board's `model` and
  `compatible`).
- Linux, `Documentation/ABI/testing/sysfs-class-net` (`speed`: "the latest
  or current speed value", in Mbit/s), `Documentation/leds/leds-class.rst`
  (the LED class, "devicename:color:function"),
  `Documentation/ABI/testing/sysfs-class-thermal` (`temp`: "Unit:
  millidegree Celsius").
- IEEE 802.11-2020, the HT Capability Information field and the VHT
  Capabilities Information field ("Supported Channel Width Set"); IEEE
  802.11ax-2021, the HE PHY Capabilities Information field ("Channel Width
  Set").
- systemd.net-naming-scheme(7) (the `en` prefix and the `o`, `d`, `s`, `p`,
  `x` parts of a network device's name).
- raspberrypi/linux, `arch/arm/boot/dts/overlays/README`, "Name: <The base
  DTB>" (`ant1`, `ant2`, `noant`); raspberrypi.com/documentation/computers/
  compute-module.html, "Antenna (CM4 and CM5)"; Compute Module 5 datasheet,
  section 2.1 ("Wireless").
- raspberrypi.com/documentation/computers/config_txt.html, "Conditional
  filters" and "Model filters".
- raspberrypi.com/documentation/computers/raspberry-pi.html, "Frequency
  management and thermal control" (throttling between 80 °C and 85 °C).
- Raspberry Pi OS release notes, 2023-10-10 ("/boot mount point moved to
  /boot/firmware").
- What each known board adds is listed with its own papers in
  `packages/router/src/board/profiles.rs` and
  [the Raspberry Pi page](../boards/raspberry-pi.md).
