# Board wave 6: pin (the small security lane, third round)

Lane `pin`. Branch `dev/b6-pin`, from `dev/firmware` `01cdc93` (ARCH-4 merged). Port 8283 (not
used: every change is in a plan, its checks or a probe's look, driven by the tests). Scratch
folder `scratchpad/board/small/` (`k108-failing.txt`, `arch27-failing.txt`: the failing runs).

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| K-108 | fixed | `gatekeeper::nftables::tests::a_downloaded_list_is_fetched_only_from_an_address_on_the_internet_pinned_there` | `57d6d01` | each list's site is looked up; refused when an answer is near the router; curl pinned with `--resolve <site>:443:<address>` |
| ARCH-27 | fixed (not run against a real server) | `health_checks::native::tests::an_https_check_reads_at_most_its_cap_and_times_the_first_byte` | `2709a72` | `--max-filesize` from "Most of a page an HTTPS check reads"; the time is to the first byte; a page over the cap (exit 63) is judged by its status |

## K-108

Seen before the mend: the first proposal after naming `cn https://example.org/zones/cn.zone`
already held

```text
curl --disable --proto =https --tlsv1.2 --fail --silent --show-error --create-dirs --max-filesize 1048576 --max-time 15 --output /var/lib/wick-gatekeeper/cn.download https://example.org/zones/cn.zone
```

After, nothing is fetched before the look, and the Apply after it runs

```text
curl --disable --proto =https --tlsv1.2 --fail --silent --show-error --resolve example.org:443:192.0.2.10 --create-dirs --max-filesize 1048576 --max-time 15 --output /var/lib/wick-gatekeeper/cn.download https://example.org/zones/cn.zone
```

- The same check as hosting and the blocklist (`programs::fetch_pin::Near`, A200): the
  router's own addresses and every network on its interfaces (`seen.interfaces`, which the
  gatekeeper already reads), not on the internet. No public address: the gatekeeper does not
  know it. Owner's lists and the known ones (Spamhaus DROP) alike.
- A site near the router is refused at "Downloaded address lists" (a known list: a general
  problem); a site with no answer is said on the page and not downloaded; a site not in small
  letters is refused (`ListUrl` takes `Example.ORG`; the pin names the site as written).
- While a list waits for its look, the plan holds only the downloads that can go (maybe none),
  never the rules without the list: before, "a list is missing" always meant a download-only
  plan, and that holds.
- `jobs/gatekeeper/mod.rs` stood at its known length (1,763); the new `Seen::list_sites` fits
  because three two-line doc comments there are now one line each. No limit moved.
- The gatekeeper chapter says it, with what the router cannot know (its public address behind
  a modem). The field's help says a list named now is downloaded at the next Apply.

## ARCH-27

Seen before: the command held no cap and timed `%{time_total}`. After:

```text
curl --disable --silent --show-error --globoff --output /dev/null --user-agent wick-router-health-check --write-out %{http_code} %{time_starttransfer}%{stderr}\nwick-status %{http_code} %{time_starttransfer} %{exitcode}\n --proto =https --max-filesize 65536 --max-time 4 --resolve example.com:443:93.184.215.14 https://example.com:443/health
```

- **Most of a page an HTTPS check reads** (`https_page_most_kib`): KiB, default 64, range 1 to
  4096. It goes into the armed list (`Armed::https_page_kib`, serde default for a list written
  before), so the health tick reads it; `server/src/health.rs:95` passes it (one call line).
- **How a page over the cap reaches the way**: curl ends with exit 63, and a failed program's
  answer is its error lines (`linux.rs`, three lines). The write-out prints its second copy on
  curl's error output (`%{stderr}`), after the word `wick-status`, with `%{exitcode}`.
  `native::capped` reads the last `wick-status`, and only for exit 63 gives back "status time",
  judged as a passing answer is (A166). Any other failure (a timeout, a certificate) stays one.
  The `\n` in the write-out is curl's own two characters: no control character on the command
  line (the test checks it).
- What the curl on the base decides (curl(1)): it does not start a page that says it is larger;
  from 8.4.0 it stops one that grows past the cap; an older curl stops only a page that states
  its length. `%{stderr}` needs 7.63 and `%{exitcode}` 7.75; an older curl prints them as
  written, and a capped page then reads as a failed check, never as a pass.
- Not checked: "on the lab's stand-in a large page and a small one from the same server report
  the same time": the stand-in's HTTPS answer is one fixed line, with no page size to vary.
  `sample` reads the first-byte time by construction (the command asks for nothing else).

## Decisions to propose

- **P-1. A200 covers the gatekeeper's lists**: its "Not yet under this check" sentence goes
  (K-108). Every fetch root makes to a name the owner typed, or to a known list's site, is
  looked up, checked and pinned.
- **P-2. An HTTPS check reads at most "Most of a page an HTTPS check reads" and is timed to the
  first byte; a page over the cap is judged by its status** (amends A166: its "not built: a
  bound on how much of the page it takes" goes).
- **P-3. A probe whose program may fail with the answer still known prints its answer again on
  its error output, after a word of its own**, rather than the machine seam keeping the output
  of a failed program. One place, the probe that needs it.

## Needs from others

- **Lead (`docs/architecture.md`)**: A200's sentence "Not yet under this check: the
  gatekeeper's downloaded address lists (A88), which still fetch by name." goes, and A88 gains
  "looked up and pinned (A200)"; A166's amendment loses "not built: a bound on how much of the
  page it takes". The board's rows for K-108 and ARCH-27.
- **Schedules / the owner**: a timetable line approved for a list refresh (`fetch_lists`)
  before this must be approved again: the download's command gained `--resolve` and its pin.

## Glossary rows added

None (**pin** was added in b5-small).

## What security should check again

- K-108: `127.0.0.1.nip.io` as a list's site (refused at the field), a site answering into the
  uplink's network, and that the curl line holds `--resolve`.
- ARCH-27: that `capped` passes only exit 63 with a three-digit status after the last
  `wick-status`, so nothing a server sends can turn a failure into a pass (the server's bytes go
  to `/dev/null`; only curl's own words reach the error output).

## The gate

`scripts/check.sh` exit 0 at `0aa27cd` (the last code commit `2709a72`, then `dev/firmware`
`274b9f8` merged): fmt, clippy `-D warnings`, **2,276 tests passed**, 0 failed, the soak (8
clients, about 1,000 answers a second, 0 broken), the structure test with no NEW or GREW, 0
strings naming a home folder. Supply chain: NOT CHECKED (cargo-deny and cargo-audit are not
installed).

Board binary (aarch64-unknown-linux-musl, the gate's flags): **8,710,488 bytes before**
(`01cdc93`), **8,715,040** at `2709a72` (this lane: +4,552), **8,727,464** after merging the
look lane's part 2. Budget 12,000,000, under the 10,000,000 aim.
