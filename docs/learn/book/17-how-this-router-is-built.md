# How this router is built

You have now met every part of a home network. This last chapter turns from the network to the router that runs it: what all router software has in common, how this router organises its work into jobs, how a change travels from your click to the machine and back out again if it goes wrong, and the housekeeping that keeps a small computer healthy for years: its name, its clock, its timetable and its diary.

## Core elements and the menus over them

Open the settings of any router software, a provider's box, DD-WRT, OpenWrt's web interface, or a commercial firmware, and the menus look different. Underneath, they all set the same small number of things in the operating system:

- **Interfaces**: the ports and radios, and the bridges that join them into one home network.
- **Addresses**: which IP addresses each interface has.
- **Routes**: the road map that says where each packet goes next.
- **Filter rules**: the firewall's list of what may pass, and the address-sharing (NAT) rules.
- **Name service**: answering name lookups and handing out addresses (DNS and DHCP).
- **Radio**: the Wi-Fi access point's name, channel and security.

A router's menus are a **shell** around these **core elements**. When you learn the elements, every shell becomes readable: DD-WRT's "Basic Setup" and OpenWrt's "Interfaces" page are different words for the same addresses, routes and leases. That is why this book teaches the elements, and why this router can read another router's saved settings and bring them across.

```svg
<svg class="diagram" viewBox="0 0 640 240" role="img" aria-label="Several different router menus sit on top of the same layer of core elements: interfaces, addresses, routes, filter rules, name service and radio">
<rect class="dg-box" x="20" y="20" width="185" height="50" rx="6"/>
<text class="dg-text" x="112" y="50" text-anchor="middle" font-size="13">Provider box menus</text>
<rect class="dg-box" x="228" y="20" width="185" height="50" rx="6"/>
<text class="dg-text" x="320" y="50" text-anchor="middle" font-size="13">Other firmware menus</text>
<rect class="dg-box" x="436" y="20" width="185" height="50" rx="6"/>
<text class="dg-text" x="528" y="50" text-anchor="middle" font-size="13">This router's jobs</text>
<text class="dg-small" x="320" y="95" text-anchor="middle" font-size="12">shells: different words, same settings underneath</text>
<line class="dg-muted" x1="112" y1="70" x2="112" y2="115" stroke-width="1.5"/>
<line class="dg-muted" x1="320" y1="70" x2="320" y2="80" stroke-width="1.5"/>
<line class="dg-muted" x1="528" y1="70" x2="528" y2="115" stroke-width="1.5"/>
<rect class="dg-box" x="20" y="115" width="600" height="60" rx="6"/>
<text class="dg-text" x="320" y="140" text-anchor="middle" font-size="14" font-weight="bold">Core elements</text>
<text class="dg-small" x="320" y="162" text-anchor="middle" font-size="12">interfaces · addresses · routes · filter rules · name service · radio</text>
<rect class="dg-box" x="20" y="190" width="600" height="36" rx="6"/>
<text class="dg-text" x="320" y="213" text-anchor="middle" font-size="13">The operating system and the hardware</text>
</svg>
```

## Jobs and ways

This router divides its work into **jobs**. A job is one issue a router solves for people: handing out addresses, forwarding a door, keeping the clock. Each job has one page, titled with a plain metaphor and the expert word beside it: Address pool (DHCP server), Door forwarding (port forwarding), Time server (NTP). Each job declares, as data, what it may read on the machine, what it may change, and how much harm each change could do; the page shows that declaration, and anything not declared is refused.

A job can often be done by more than one program. Each alternative is a **way**: one job, several ways of doing it. The Wireless network job has a way for one radio program and another way for a different one, and both answer the same form. A way supplies only what differs between programs: what it needs installed, how it reads the machine, and the steps of its plan. The router uses the way it finds already running, so nothing changes until you change it.

::: quiz
? What is a "way" in this router?
+ One alternative implementation of a job
- A route to the internet
- A user's login
= One job, several ways: each way is a different program doing the same job.
? Why does learning core elements help with any router's menus?
- All routers use the same menus
+ Every menu is a shell over the same interfaces, addresses, routes, rules, names and radio
- Core elements replace menus entirely
= Menus differ in words; the things they set are the same.
:::

## Plans, apply, keep or undo

A change to a router is risky in a special way: a wrong setting can cut off the very connection you are using to fix it. So on this router no change happens at once. Every change follows the same road, for a person on a page, a helper agent, or the clock:

1. **Look**: read what the machine is doing now.
2. **Check**: test the new settings for problems ("the pool overlaps the router's own address") before anything runs.
3. **Plan**: show the change as old to new, step by step: the commands, the files, how each step is undone, how risky it is, and what you will notice ("Wi-Fi devices drop for about 5 s").
4. **Apply**: run the plan, keeping a copy of every file first and an undo record on disk.
5. **Keep or undo**: you have the **keep window**, 90 seconds unless you change it (30 to 600), to press **Keep**. If you do not, every step is undone by itself, newest first.

The fifth step is what saves you when a change cuts you off: you cannot press Keep, so the router puts itself back. Settings are saved only on Keep, so the saved settings and the machine never disagree. If the router crashes in the middle, the undo record undoes the change at the next start.

The router can also run in **observe mode**, its default: it looks and makes plans but changes nothing. That lets you read every plan, against the real machine, before you allow the router to act. Switching to **apply mode** is your choice.

```svg
<svg class="diagram" viewBox="0 0 640 170" role="img" aria-label="The change path: look, check, plan, apply, then keep; without keep in time the change is undone by itself">
<defs><marker id="a-life" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" class="dg-fill"/></marker></defs>
<rect class="dg-box" x="10" y="30" width="90" height="40" rx="6"/>
<text class="dg-text" x="55" y="55" text-anchor="middle" font-size="13">Look</text>
<rect class="dg-box" x="135" y="30" width="90" height="40" rx="6"/>
<text class="dg-text" x="180" y="55" text-anchor="middle" font-size="13">Check</text>
<rect class="dg-box" x="260" y="30" width="90" height="40" rx="6"/>
<text class="dg-text" x="305" y="55" text-anchor="middle" font-size="13">Plan</text>
<rect class="dg-box" x="385" y="30" width="90" height="40" rx="6"/>
<text class="dg-text" x="430" y="55" text-anchor="middle" font-size="13">Apply</text>
<rect class="dg-box" x="530" y="10" width="100" height="40" rx="6"/>
<text class="dg-text" x="580" y="35" text-anchor="middle" font-size="13">Keep</text>
<rect class="dg-box" x="530" y="100" width="100" height="40" rx="6"/>
<text class="dg-text" x="580" y="125" text-anchor="middle" font-size="13">Undo</text>
<line class="dg-accent" x1="100" y1="50" x2="133" y2="50" stroke-width="2" marker-end="url(#a-life)"/>
<line class="dg-accent" x1="225" y1="50" x2="258" y2="50" stroke-width="2" marker-end="url(#a-life)"/>
<line class="dg-accent" x1="350" y1="50" x2="383" y2="50" stroke-width="2" marker-end="url(#a-life)"/>
<line class="dg-ok" x1="475" y1="45" x2="528" y2="32" stroke-width="2" marker-end="url(#a-life)"/>
<line class="dg-bad" x1="475" y1="60" x2="528" y2="115" stroke-width="2" marker-end="url(#a-life)"/>
<text class="dg-small" x="480" y="100" text-anchor="end" font-size="12">no Keep in time</text>
<text class="dg-small" x="320" y="160" text-anchor="middle" font-size="12">observe mode stops before Apply: it looks and plans only</text>
</svg>
```

::: quiz
? You apply a change that cuts off your laptop's Wi-Fi. What happens if you do nothing?
+ After the keep window runs out, the change is undone by itself
- The change stays until someone resets the router
- The router reboots into factory settings
= Without Keep, every step is undone, newest first.
? What does observe mode do?
- Records traffic of every device
+ Looks and makes plans, but changes nothing
- Applies changes without asking
= Observe mode is the default; applying needs apply mode.
:::

## Add-ons

The router's base image holds what every home needs: the **Dashboard** of tiles (live numbers at a glance) and the **Control** view (every setting, plan, keep and undo, backups and the account forms). Everything else is an **add-on**, chosen when the router's software is built. This Learn view, the book you are reading, is one add-on; others are a household view, a developer console, older-product looks, and bringing settings across from DD-WRT. A build without an add-on does not just hide it: the code is left out, its addresses answer "nothing here", and nothing links to it. Security is never an add-on: encrypted admin pages (TLS) are in every build.

## The clock and the time server

::: concept time-server

Computers need the right time more than people do. **Certificates** have validity dates, so a router whose clock reads the wrong year rejects every website's certificate, or trusts expired ones. **Logs** and incident timelines are useless if their times are wrong. **Schedules** fire at the wrong hour.

The **Network Time Protocol** (NTP, version 4, RFC 5905) runs over UDP port 123. A client asks a server, notes when it asked and when the answer came, and from the four timestamps involved works out both the offset from the server's clock and the network delay, so it can correct for the trip. Servers are arranged in **strata**: stratum 1 servers read an atomic or satellite clock directly, stratum 2 servers ask stratum 1, and so on. A good client asks several servers and adjusts its clock gradually rather than jumping.

The board this router runs on has no battery clock. Every time it starts, its clock thinks it is 1970 until it reaches a time server. So the router does three careful things: it warns on its System page until the time is synchronised; its own timers (the keep window, login pauses) count with a clock that cannot jump; and when it serves time to the home as a **time server**, it answers "not synchronised" (the leap indicator in RFC 5905) until it knows the time, so devices ignore it instead of taking a wrong time. It never serves its own unsynchronised clock. Devices learn the router's time server address from the address pool (DHCP option 42, RFC 2132). The uplink side is never served.

::: try
Open [/c/time-server](/c/time-server) and read whether the router's clock is synchronised and which home networks it serves time to.
:::

::: quiz
? Which UDP port does NTP use?
+ 123
- 53
- 443
= NTP runs on UDP port 123; 53 is DNS and 443 is HTTPS.
? Why must a router with no battery clock not serve time right after it starts?
- It would use too much power
+ Its clock reads 1970 until synchronised, and devices taking that time would fail every certificate check
- NTP is not allowed on home networks
= It answers "not synchronised" until it really knows the time.
:::

## Schedules: timed changes, approved once

::: concept schedules

Some changes belong to the clock: hide the Wi-Fi from 23:00 to 07:00, or restart the router every Sunday at 04:00. On this router each timed change is one line: a name, the days, a time or a window, which job, and which setting. For example `night-hide daily 23:00-07:00 wireless-network hidden=on/off` sets "hidden" on at 23:00 and back off at 07:00; a window whose end is earlier than its start crosses midnight.

When you check the timetable, the router shows the real plan each line would make, and you approve it once. At the time, the router makes the plan again through the same road as any change, compares it with what you approved, and only if it matches does it apply and keep it (nobody is there to press Keep). If the plan differs, because the machine or the settings changed since, the line does not run and you are told. A schedule can never do something you did not see. Lines run only in apply mode and only while the clock is synchronised. Around daylight-saving changes, a local time between about 01:00 and 02:59 may be skipped or happen twice, so the page marks such lines. The router never takes a raw command line from a timetable: a line can only change a job's settings, through that job's checks.

::: try
Open [/c/schedules](/c/schedules) and read how many timed changes are approved and when the next one runs.
:::

::: quiz
? A timetable line was approved in May. In June someone changed that job's settings, and the line's plan now differs. What happens at its time?
+ It does not run, and the router tells you
- It runs the new plan anyway
- It runs the May plan by force
= A scheduled plan runs only if it matches the one approved.
? Why does the router check that its clock is synchronised before running a line?
- To save power
+ Without a synchronised clock, "23:00" could be any time at all
- Lines are stored in UTC only
= With no battery clock, the time is only right after NTP sync.
:::

## System housekeeping

::: concept system

The System page is about the router itself, not the network it makes:

- **Its name** (the host name) devices may call it by: one DNS label of letters, digits and hyphens, up to 63 characters, not starting or ending with a hyphen (RFC 952 and RFC 1123).
- **The time zone**, from the IANA time zone database (such as Europe/Berlin). The clock always counts in UTC; the zone only says how to show the time and which local hour a schedule means.
- **How busy it is**: time since start, **load average** (the average number of tasks running or waiting over 1, 5 and 15 minutes; near the number of processor cores means fully busy) and memory still available.
- **Two diaries.** The system log has every program's notes with a severity level from 0 (emergency) to 7 (debug), as in RFC 5424. The router's own **journal** has one line for every apply, step, keep, undo, login and scheduled run; each line ends with a hash chained to the line before, so an edited or removed line breaks every hash after it.
- **Restart**, the oldest fix for a computer that behaves oddly, made like any other change: through a plan.

::: try
Look at the Load and Temperature tiles on the [Dashboard](/live), then open [/c/system](/c/system) and read the time zone and whether the clock is synchronised.
:::

::: quiz
? A router with 4 processor cores shows a load average of 3.8. What does that mean?
+ It is nearly fully busy
- It is idle
- It is overloaded four times over
= A load near the number of cores means every core is busy.
? Why does each journal line end with a chained hash?
- To compress the journal
+ So an edited, removed or moved line is detectable
- To encrypt passwords
= Each hash depends on the previous one, so tampering breaks the chain.
:::

## Check yourself

::: quiz
? Which list names the core elements every router's menus set?
+ Interfaces, addresses, routes, filter rules, name service, radio
- Tiles, panels, pages, menus, themes, fonts
- Jobs, ways, plans, keeps, undos, schedules
= Menus and jobs are shells; the elements are what the operating system actually holds.
? Why is a certificate check likely to fail on a router whose clock reads 1970?
- Certificates did not exist in 1970
+ Every current certificate's validity period starts after that date
- NTP blocks HTTPS
= Validity dates are checked against the local clock.
? How long is the keep window unless you change it?
- 10 seconds
+ 90 seconds
- 10 minutes
= 90 seconds by default, adjustable from 30 to 600.
:::
