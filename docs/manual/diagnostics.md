# Diagnostics

When someone says "the internet is broken", the trouble is almost always in
one of a few places: the Wi-Fi, the router's road out of the house, the phone
book that turns names into numbers, a sign-in page in the way (hotels and
cafés have them), or the far end itself.

This page has a **network doctor**. Every time you open the page, it looks at
each of those places by itself and tells you, in plain words, what it found
and what to do. For a closer look you can choose a tool:

- **Ping** asks a place "are you there?" a few times and counts the answers.
- **Trace** follows the road to a place, one stop (a "hop") at a time, and
  says where the answers stop.
- **Look up** asks the phone book for a name's numbers.

Nothing here changes the router. The tools only ask.

## How it really works

- **Ping** sends ICMP echo requests (RFC 792; ICMPv6, RFC 4443) and waits for
  replies: how many came back, and how long they took.
- **Trace** (`tracepath`) sends UDP probes with a rising time to live (TTL):
  each router on the way that drops one says so, which names the hops. It
  also finds the largest packet that passes the whole road (the path MTU),
  without root.
- **Look up** asks the router's own resolver (`resolvectl query`), as
  programs on the router see it.
- **The doctor** reads: the access points (`iw dev`), the default route and
  the uplink's own address (`ip`), the resolver's servers (`resolvectl
  status`) and one lookup, and NetworkManager's connectivity check
  (`nmcli -t networking connectivity`). That check fetches a known page and
  tells "full" internet apart from a sign-in page ("portal", RFC 8952
  describes the architecture), a network without internet ("limited"), or
  nothing. A private uplink address (RFC 1918, or RFC 6598's shared range)
  means another router shares one internet address in front: the internet
  works, but doors from outside cannot reach home (double NAT).

## The ways

### ping, tracepath, resolvectl and the doctor's looks

Trade-off: uses the tools Ubuntu already has and changes nothing; it tests
from the router, which may see the internet differently from a phone behind
it.

- Needs: `ip` (`apt install iproute2`). A tool that is not installed
  (`ping` from iputils-ping, `tracepath` from iputils-tracepath,
  `resolvectl` from systemd-resolved) shows as a finding the doctor could not
  make, never as a broken page.
- Reads: `iw dev`, `ip -j -4 route show table all`, `ip -j addr`,
  `resolvectl status`, `resolvectl query --legend=no -- connectivity-check.ubuntu.com`,
  `nmcli -t networking connectivity`, and the chosen tool:
  `ping -n -c <pings> -w <seconds> -- <place>`,
  `tracepath -n -m <hops> -- <place>`, or
  `resolvectl query --legend=no -- <place>`.
- Changes: nothing. Its declaration lists no change at all.

## What this page shows

- **Network doctor**: one row each for the Wi-Fi, the road out, another
  router in front (only when there is one), names, and the internet, with
  "fine", "look", "broken" or "unknown", and what it means.
- **Tool**: the command that ran, one sentence ("2 of 3 answered, in about
  21.6 ms"; "3 hops, 1 silent; the last that answered was 203.0.113.9"), and
  the first lines of its output.

Ping and trace use `-n`: they print numbers, not names, so they make no extra
lookups and show nothing a stranger's name server chose.

## What this job measures

Each number below is read by the same look as the page and drawn in its **Numbers now**
card, on the concepts page and in MCP's `look`. One that could not be read says "not known"
and why, never a zero. The table is made from the code by the concept test
(`every_chapter_names_each_number_its_job_reports`); its unit is the one read on the
recorded board.

<!-- numbers: made by numbers_part() in packages/router/tests/every_concept_is_explained.rs; a test checks this part -->
| Key | Plain name | Expert term | Unit |
|---|---|---|---|
| `checks_fine` | Checks that pass | doctor findings: ok | count |
| `checks_to_watch` | Checks to watch | doctor findings: warning | count |
| `checks_failing` | Checks that fail | doctor findings: problem | count |
| `last_tool_run` | Last tool run | ping, tracepath or a name lookup | a state, in words |
<!-- end of the numbers -->

Beside them, the page shows these facts: how many pings were answered and in about how many milliseconds, and how many hops a trace went (and how many were silent).

## Settings

### Tool

What to run besides the doctor: only the doctor, ping, trace, or look up. It
runs each time the page is opened (a look is reused for two seconds at most).
Applying saves the choice; nothing on the machine changes. Saving needs
apply mode; in observe mode the doctor still runs. Default: only the
network doctor (`none`). Expert note: ping, tracepath, or resolvectl query.

### Place to test

A name like `example.com`, or an address like `9.9.9.9` or `2001:db8::1`.
A name uses letters, digits, `-` and dots (RFC 1035, RFC 1123): it can never
start with `-`, so it can never be read as an option, and it is passed after
`--` as well. A group (multicast), broadcast or "any" address is refused: the
tools test one place, never a crowd. Expert note: target host name or address.

### Pings sent

How many pings one run sends, one a second. Unit: pings. Default 3, range 1
to 10.

### Longest a ping run may take

ping stops after this long, answered or not (`-w`). wickd also stops any
program after its own time limit (20 seconds unless changed). Unit: seconds.
Default 5, range 1 to 15.

### Most hops traced

How far down the road a trace goes (`-m`). Silent hops cost time; wickd stops
a trace after its command time limit. Unit: hops. Default 15, range 1 to 30.

## Exactly what Apply does on the board

Nothing runs on the machine: every plan of this job is empty. Apply saves the
tool and the place in `diagnostics.json`; the next time the page is opened,
the tool runs as a look. So an agent's change here is low impact, except a
change to a parameter (an advanced setting), which waits for you like any
other.

## Safety notes

- **Bounded.** At most 10 pings, 15 seconds, 30 hops per run; one worker runs
  looks one at a time, and a look is reused for two seconds, so the page
  cannot be turned into a flood (docs/standard.md L-04).
- **No option can be smuggled in.** The place is checked by a strict grammar,
  never starts with `-`, and is always the last argument after `--`. The
  declaration allows exactly these command shapes (P-02).
- **What leaves the router.** The doctor's one lookup of
  `connectivity-check.ubuntu.com` (the host NetworkManager's own check asks
  on Ubuntu, so the router talks to nobody new), and the chosen tool's
  packets to the place you chose. Nothing else (K-03).
- **Output from the network** (an address that answered) is shown escaped,
  and at most 40 lines.

## Sources

- RFC 792 (ICMP), "Echo or Echo Reply Message"; RFC 4443 (ICMPv6), §4.1
  and §4.2 (echo request and reply); RFC 8952 (captive portals), section 1
  (the architecture) and Appendix A (a known page fetched to spot a sign-in
  page); RFC 1918, section 3 (the private ranges); RFC 6598, section 4
  (shared space for carrier-grade NAT) and section 7 (`100.64.0.0/10`).
- ping(8) (`-n`, `-c`, `-w`) and tracepath(8) (DESCRIPTION: the path MTU
  without root; `-n`, `-m`) from iputils;
  [resolvectl(1) on Ubuntu 24.04](https://manpages.ubuntu.com/manpages/noble/man1/resolvectl.1.html)
  (`query`, `status`, `--legend=`);
  nmcli(1) (`networking connectivity`).
- `docs/research/networking-sources.md`, sections 4 and 14; docs/standard.md
  L-04, D-11, P-01, P-02, K-03.
