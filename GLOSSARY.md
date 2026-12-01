# Glossary

The words this project uses, so code, pages and the manual say the same thing.
Plain word first; the expert term after it, so experts can find their way and
learners can look it up.

## How the program works

| Word | Meaning |
|---|---|
| **concept** | One job a router does, such as handing out addresses or forwarding a door. One file per concept in `packages/router/src/concepts/`. Every concept has the same lifecycle. |
| **lifecycle** | look -> choose -> check -> plan -> apply -> keep (or undo). The same for every concept. |
| **seen** | What the machine is doing right now, read fresh on every look. Never stored. |
| **settings** | What the owner wants for one concept. Stored in `<settings folder>/<concept-id>.toml`. |
| **adopt** | Turn what is seen into settings, used the first time a concept has no settings file, so nothing changes until the owner changes it. |
| **problem** | A plain-language reason settings cannot be applied ("the pool's first address is outside the home network"). |
| **plan** | The ordered steps that would make the machine match the settings. Shown before anything runs. |
| **step** | One sentence of what will happen, the exact commands that do it, and the commands that undo it. |
| **command** | A program and its list of arguments (argv), or "write this file". Never a shell line. |
| **apply** | Run a plan's steps in order through the machine. |
| **keep** | The owner confirms an applied plan within 90 seconds. Without it, the plan is undone. |
| **undo** | Run the undo commands of every applied step, newest first, and put back files that were overwritten. |
| **journal** | The append-only record of every apply, keep and undo. |
| **mode** | `observe` (look and plan only; the default) or `apply` (plans may run). |
| **machine** | The seam between concepts and the real computer. Two adapters: `linux` (runs commands) and `simulated` (answers from fixtures, records commands). |
| **fixture** | A real command output recorded from the router board (with private values replaced), used by tests and the simulated machine. |
| **package** | A group of concepts one server hosts. The router is the first package. |
| **page** | A concept's view: a `Node` tree the server turns into HTML. |
| **layout** | A data file that arranges pages into a menu (tabs like DD-WRT, a side menu like OpenWrt, or a simple one-screen view). Changes no behaviour. |
| **theme** | Colour and size tokens; the renderer reads them and nothing else for style. |
| **health check** | A repeated test (ping, TCP connect, HTTP status, DNS lookup) with an up/down rule. |
| **MCP** | Model Context Protocol: the endpoint where an AI agent uses the same lifecycle through five tools (look, propose, apply, keep, undo). |

## Networking concepts

| Plain word | Expert term | One line |
|---|---|---|
| **wireless network** | Wi-Fi access point (hostapd, SSID, WPA2/WPA3) | The radio network phones and laptops join. |
| **home network** | LAN, Linux bridge | The private network behind the router; every home device is on it. |
| **uplink** | WAN | The connection from the router to the internet (a cable, or another Wi-Fi). |
| **address pool** | DHCP server, leases | Hands each device a free address when it joins, for a while. |
| **fixed address** | static lease / DHCP reservation | A device always gets the same address. |
| **name lookup** | DNS forwarder/cache (dnsmasq) | Turns names like example.com into addresses, and remembers answers. |
| **blocklist** | DNS sinkhole ad blocking | Names on a list get "no such place", so ads and trackers don't load. |
| **road map** | routing table, routes | For each destination, which way out a packet goes. |
| **road rules** | policy routing (`ip rule`, tables, fwmark) | Pick a different road map by who is sending or what kind of traffic it is. |
| **gatekeeper** | firewall (zones, nftables) | Decides which traffic may come in, go out, or pass through. |
| **zone** | firewall zone | A group of networks treated alike (home, uplink, tunnel). |
| **address sharing** | NAT, masquerade | Many home devices share the uplink's one address. |
| **door forwarding** | port forwarding, DNAT, DMZ | A knock on one of the router's doors from outside is passed to one home device. |
| **tunnel** | VPN (WireGuard) | A private, encrypted road between two places over the internet. |
| **traffic shaping** | QoS, SQM, CAKE/fq_codel | Keeps the line from clogging so calls and games stay smooth while big downloads run. |
| **load balancing** | multi-WAN, failover (mwan3) | Spread traffic over several uplinks, and stop using one that fails. |
| **hosting** | local services, reverse proxy, dynamic DNS | Give a service at home a name and a way to reach it. |
| **devices** | clients: DHCP leases, neighbour table, Wi-Fi stations | Who is connected, how, and how well. |
| **usage** | bandwidth accounting | How much each device or link sent and received. |
| **schedule** | cron, access-restriction times | Do something at set times (Wi-Fi off at night, a device off the internet at bedtime). |
| **diagnostics** | ping, traceroute, DNS lookup | Tools to find out where a connection breaks. |
| **system** | hostname, time/NTP, logs, backup, reboot, admin | The router's own housekeeping. |
