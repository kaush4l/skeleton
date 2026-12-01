# Glossary

The words this project uses, so code, pages and the manual say the same thing.
Plain word first; the expert term after it, so experts can find their way and
learners can look it up.

## How the program works

| Word | Meaning |
|---|---|
| **job** | One issue a router solves for people, such as handing out addresses or forwarding a door. The same thing as a **concept**. One folder per job in `packages/router/src/concepts/`: the job in `mod.rs`, one file per way. Written once: its settings, checks, page and guide. |
| **concept** | A job together with its ways, its current settings and its latest look: the `Concept` the server holds, one per job. In plain talk "concept" and "job" mean the same. Every concept has the same lifecycle. |
| **way** | One alternative implementation of a job: a program that does the work (hostapd, or NetworkManager's hotspot, for the wireless network). A way supplies only what differs: what it needs installed, what it reads and changes, how it looks at the machine, and its plan. The owner's settings say which way is active. |
| **declaration** | What a job or way says about itself, as data at the top of its file (`About`, `WayAbout`): its name, what it reads, what it changes, what it needs, its parameters. Each page shows it ("What this page may read and change on the machine"). |
| **allowance** | One line of a way's declaration: a program with the exact shape of its arguments (`iw dev * station dump`; `*` is one name, `?` one value, a final `…` any further values, none starting with `-`) or a file path (`/etc/hostapd/*.conf`). Anything not allowed is refused by core and again by the machine. |
| **need** | Something a way needs installed (the `hostapd` program), with how to install it. At start the server probes every need; a way with a need missing cannot be active, and the page says what to install instead of breaking. |
| **lifecycle** | look -> choose -> check -> plan -> apply -> keep (or undo). The same for every job and every way. |
| **lifecycle view** | The page `/lifecycle` (and `docs/lifecycle.md`): every stage, what happens, and which function in which file does it, for core, the router package, the server and each job and its active way. It shows where a plan in flight is. |
| **seen** | What the machine is doing right now, read fresh on every look (reused for a couple of seconds at most). Never stored. |
| **settings** | What the owner wants for one job. Stored as JSON in `<settings folder>/<job-id>.json`, as `{"way": "<way id>", "settings": {...}}`, readable by its owner only (it may hold the Wi-Fi password). Saved only when the owner keeps a change. |
| **parameter** | A number that tunes behaviour, named and explained: its key, plain help, unit, default and allowed range (the keep window, signal cut-offs, size limits, timeouts). Logic reads parameters, never magic numbers. Job parameters are shown under "Advanced details" and changed through the lifecycle; server parameters live in `wickd.json`. |
| **adopt** | Turn what is seen into settings, the first time a job has no settings file, so nothing changes until the owner changes it. The way found running is the one adopted. |
| **problem** | A plain-language reason settings cannot be applied ("the pool's first address is outside the home network"). A plan with problems cannot run. |
| **plan** | The ordered steps that would make the machine match the settings. Shown before anything runs. |
| **step** | One sentence of what will happen, the exact commands that do it, the commands that undo it, what the owner will notice, and its impact. |
| **impact** | How much harm a step could do if it were wrong. **Low**: it cannot cut anyone off or open the router up (add a fixed address). **High**: it could (Wi-Fi radio or security, the home network, routes, the firewall). A step is high unless its way says otherwise. A plan is as risky as its riskiest step. |
| **approval** | An agent's (MCP) plan with a high-impact step does not run: it waits for the owner, who approves it on the page, logged in. Only then does it run, and only the owner can keep it. |
| **command** | A program and its list of arguments (argv), or "write this file", or "remove this file". Never a shell line. A secret inside a command is shown as "(hidden)" everywhere, and may only travel in a file, never on a command line. |
| **apply** | Run a plan's steps in order through the machine, keeping a copy of every file first and an undo record on disk. |
| **keep** | The owner confirms an applied plan within the keep window (90 seconds by default). Without it, the plan is undone. |
| **undo** | Put back files that were overwritten, then run each step's undo commands, newest first. Also runs at start for a change a crash left un-kept. |
| **journal** | The append-only record: one line per event (apply, each command, keep, undo, logins and wrong passwords, every agent call), with the time, the plan and what happened. Never holds a secret; a line can never become two. |
| **mode** | `observe` (look and plan only; the default) or `apply` (plans may run). |
| **machine** | The seam between jobs and the real computer. Two adapters: `linux` (runs programs, never through a shell) and `simulated` (answers from fixtures, records commands). Both check every request against the asking way's declaration before doing anything. |
| **fixture** | A real command output recorded from the router board (with private values replaced), used by tests and the simulated machine. A few hand-written ones are marked **synthetic** in their first line. |
| **package** | A group of jobs one server hosts. The router is the first package. |
| **page** | A job's view: a `Node` tree the server turns into HTML (and into text for agents). |
| **guide** | Each job's chapter of the manual (`docs/manual/<job-id>.md`), built into the program and shown on the job's page under "Learn". Each field's "?" links to its heading in the guide. |
| **layout** | A JSON file that arranges pages into a menu (tabs like DD-WRT, a side menu like OpenWrt's LuCI, or a simple one). Changes no behaviour. An old menu item we do not plan keeps its place with the reason. |
| **theme** | Colour and size tokens; the renderer reads them and nothing else for style. |
| **health check** | A repeated test (ping, TCP connect, HTTP status, DNS lookup) of a link or any local service, with an up/down rule ("down after 3 failures in a row, up after 2 successes"). |
| **MCP** | Model Context Protocol: the endpoint where an AI agent uses the same lifecycle through five tools (look, propose, apply, keep, undo), with a bearer token whose scope and autonomy are set in `wickd.json`. |

## Networking concepts

| Plain word | Expert term | One line |
|---|---|---|
| **wireless network** | Wi-Fi access point (hostapd, SSID, WPA2/WPA3) | The radio network phones and laptops join. |
| **guest network** | isolated SSID on its own subnet and zone | Visitors get the internet, but not the family's computers or the router's settings. |
| **home network** | LAN, Linux bridge | The private network behind the router; every home device is on it. |
| **uplink** | WAN | The connection from the router to the internet (a cable, or another Wi-Fi). |
| **address pool** | DHCP server, leases | Hands each device a free address when it joins, for a while. |
| **fixed address** | static lease / DHCP reservation | A device always gets the same address. |
| **next-generation addresses** | IPv6: router advertisements, SLAAC, DHCPv6, prefix delegation, ULA | The newer, longer addresses, handed out to each home network and guarded like the old ones. |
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
| **health checks** | ping/TCP/HTTP/DNS probes with up/down rules | Repeated small tests that say whether a link or a service is up. |
| **hosting** | local services, reverse proxy, dynamic DNS | Give a service at home a name and a way to reach it. |
| **devices** | clients: DHCP leases, neighbour table, Wi-Fi stations | Who is connected, how, and how well. |
| **usage** | bandwidth accounting | How much each device or link sent and received. |
| **schedules** | cron, access-restriction times | Do something at set times (Wi-Fi off at night, a device off the internet at bedtime). |
| **access rules** | per-device internet access (MAC/IP rules) | Which devices may use the internet, and when. |
| **diagnostics** | ping, traceroute, DNS lookup | Tools to find out where a connection breaks. |
| **system** | hostname, time/NTP, status, logs, reboot | The router's own housekeeping: its name, the time, how it is feeling, what happened. |
| **software and updates** | OS package updates, missing programs, wick self-update | Take the fixes safely, install what a chosen way needs, and have a way back. |
| **backup** | save, restore, factory reset | Keep a copy of the settings, put it back, or wipe everything before giving the router away. |
| **admin access** | admin login, listen addresses, HTTPS, SSH, MCP tokens | Only the owner may change the router: a strong password, and a page that answers only at home. |
