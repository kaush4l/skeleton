# Owner questions

One list of what only the owner can decide, with the options and a recommendation for
each. Other pages point here by number (`OQ-n`) instead of keeping a note of their own.
The numbers do not change: a question that is answered is marked **Answered** and stays.

The board's older list ([board/README.md](board/README.md), the `OW-` rows) tracks the
tickets that wait on a question. This page is where the question itself is asked once.
Where a question has an `OW-` or `O` number there, it is named after the title.

Last gathered 2026-12-04 (OQ-17 to OQ-29 added 2026-12-05), from `SECURITY.md`, [memory-caps.md](memory-caps.md),
[mips-tls.md](mips-tls.md), [release-signing.md](release-signing.md), the AX6S board page
([boards/xiaomi-redmi-ax6s.md](boards/xiaomi-redmi-ax6s.md), section 9) and a search of the
git history.

**The target changed on 2026-12-05.** The router is the Xiaomi Redmi AX6S (aarch64, 256 MB,
OpenWrt 25.12.6). So the MIPS questions (OQ-13 to OQ-15) and the 64 MB set B (OQ-7 to OQ-12) are
lower priority: ask them only if a MIPS or 64 MB router is put in service. The questions that
block the first meeting with the router are OQ-19 to OQ-27.

## Security policy (SECURITY.md)

**OQ-1. A second private contact for security reports** (OW-5). Today the only way to
report is a private advisory on the repository, which needs an account on the host.
- (a) Add a security address and say how to encrypt to it (a public key).
- (b) Advisories only, and say so on the page.
- (c) A security address with no key.

Recommendation: (a) when the repository goes public; (b) until then. A report that cannot
be sent is a report we never hear, but an address nobody reads is worse than none.

**OQ-2. The reply and fix times** (OW-5). The page promises an answer within 7 days and a
fix or written mitigation within 30 days for High and Critical (standard M-07). They are
proposals.
- (a) Keep 7 and 30.
- (b) Longer (14 and 60), because there is one maintainer.
- (c) Shorter (3 and 14).

Recommendation: (a). 30 days is the common figure, and standard M-07 already says it. Do
not promise less than one person can keep.

**OQ-3. How long each release gets security fixes** (ETSI EN 303 645 5.3-13, standard
M-07). Needed when the first release is tagged; until then only the newest commit of
`dev/firmware` is supported.
- (a) Only the newest release.
- (b) The newest two releases.
- (c) A fixed time (for example 2 years from the release).

Recommendation: (c), stated as a date printed at the release: the ETSI rule wants a time
people can read, and it is the only choice a person with a router can plan around.

## Release signing

**OQ-4. Who makes and keeps the key that signs releases** (OW-11; standard M-05, M-06;
[release-signing.md](release-signing.md), "The owner's one step"). Until a key is pinned,
every release is refused (the safe state).
- (a) Make the key now, on the owner's own machine, with a password; pin its public half.
- (b) At the first release.

Recommendation: (a). The check is built and tested; only the key is missing, and a first
release should not wait for it. The private key never enters this repository.

**OQ-5. Where the public key lives, and how the private key is backed up.** Two ways to
pin: paste its second line into `RELEASE_SIGNING_KEY` and build (a release then trusts only
that key), or copy `release.pub` to `/etc/wick/release.pub` on each router.
- (a) Built in. Losing the private key means a new wickd put on each router by hand.
- (b) The file on the router: a new key needs a root copy, not a rebuild, but root on the
  router can swap the key.
- (c) Both: the built-in key wins, the file is for the owner's own checks.

Recommendation: (a), with the private key on an offline drive and a second copy in a
different place. Decide the backup before the key is made, not after.

**OQ-6. A first signature by the real `minisign` program.** The format was checked with
OpenSSL following the same description (2026-12-04); `minisign` itself was not installed
here. Will the owner make the first key with `minisign -G` and run
`wickd verify-release` on a file it signed (step 6 of the page)? Options: yes, at OQ-4; or
later, and the first release says it has not been tried. Recommendation: yes, the same
sitting as OQ-4; it is ten minutes.

## Memory on small routers (memory-caps.md)

Background: [memory-caps.md](memory-caps.md). "B" is a 64 MB router, "C" a 256 MB one.

**OQ-7. The password check on a 64 MB router.** Argon2id at 7 MiB (A208) is 7 of the
22.7 MiB worst case on B. At 3 MiB with more passes it is 3 MiB, but below the OWASP
minimum for a login that faces a LAN. Memory on the smallest router against the cost to an
attacker who has the hash file. Keep 7 MiB? Recommendation: keep 7; the memory is bought
back elsewhere (OQ-8 to OQ-11).

**OQ-8. A 64 MB profile, or only `small` and `roomy`.** A208 has two profiles; B needs a
third (`tiny`), or the installer writes B's keys when `MemTotal` is under 100 MB. Without
one, a 64 MB router runs C (38 MiB worst) and a crowd could reach the kernel's
out-of-memory killer. Recommendation: add the installer rule (keys written from
`MemTotal`), not a third named profile: the owner sees one setting less.

**OQ-9. Connections and per-address limits on B.** `connections` 32 serves five devices
loading a page at once; a sixth device's wait is a refused connection, not a slow page, and
`connections_per_address` 4 makes one browser's 6th connection wait. Accept?
Recommendation: accept; a home has few devices and a refused connection says so.

**OQ-10. Held answers, kept answers, plans and tokens on B.** `answers_held_most_mib` 4
(a ninth phone on bad Wi-Fi is cut sooner), `answers_kept_most_kib` 1024 (pages ask the
machine again after the oldest answers go; costs time, not correctness), `most_plans` 4 per
asker and `most_tokens` 2 (a fifth open job page forgets the oldest plan; a third agent
token is refused). Accept all? Recommendation: accept the first and third; for the second,
measure first (the bytes held after visiting every page once), and change nothing if it is
under 1 MiB.

**OQ-11. A refusal where there is none today: `answer_limit_kib` 2048 on B, and
`blocking_threads` 4 on C.** A program's output over 2 MiB is refused, not cut (a busy
router's connection list reaches about 1 MB at 4096 conntrack entries). On C, a page waits
its turn when more than 4 slow reads run together; it halves the reads ceiling (32 to
16 MiB). Accept, or keep 4096 and `blocking_threads` 2 on B? Recommendation: accept both;
both are one setting the owner can move.

**OQ-12. Which block-list size the 64 MB router is for.** dnsmasq's memory is not wickd's:
a list of 500,000 names is 24 MB of dnsmasq, more than all of wickd. `most_blocked_names`
85,000 (small, A208) is about 4 MB; B could take 30,000 (about 1.4 MB).
Recommendation: 30,000 on B, said on the page, with the lists' own names showing how many
were dropped.

## MIPS and TLS (mips-tls.md)

Background: [mips-tls.md](mips-tls.md). **Lower priority since 2026-12-05**: the target is aarch64
(mipsel is secondary), and nothing here blocks it. Note: RUN-4 made the pre-release RustCrypto
provider part of every build, not only MIPS (see OQ-13).

**OQ-13. Keep a pre-release crypto provider on MIPS, or take C?** Pre-release RustCrypto
glue (stays pure Rust, A12 holds, 365 KB larger, not production by its own label) against
`ring` (stable, widely used, smaller, but C: A12 and `deny.toml` bend for one target and the
build needs zig for the C compiler as well as the linker). Recommendation: keep pure Rust
while no MIPS router is in service; revisit when one is, because A12 is a line the owner
drew on purpose.
Since RUN-4 the same pre-release provider is also the runtime fallback on arm64 and x86-64:
wickd uses graviola when the processor has what it needs (x86-64 with AVX2, BMI2 and ADX;
arm64 with AES, PMULL and SHA-2) and `rustls-rustcrypto` otherwise (a PC Engines APU2, a
Raspberry Pi 4). So the pre-release crate is now in every build, about 350 KB larger on
the board's aarch64 base (7,776,784 to 8,127,792 bytes), and a CPU that would have refused
TLS now runs it, slower. If the answer to OQ-13 is C, the fallback becomes `ring` there too.

**OQ-14. If C: `ring` or `aws-lc`?** `ring` is smaller and has a longer history on small
targets; `aws-lc` is not built for MIPS by its authors. Recommendation: `ring`, only if
OQ-13 goes to C.

**OQ-15. Is "not run on a router" enough?** Neither build has run; the handshake's speed on
a 580 MHz MT7628 is unmeasured. Options: ship the MIPS build as "compiles, untested" until
the owner runs it on a board; or hold the MIPS build back. Recommendation: the first, said
on the page, with the first measurement listed as the owner's step.

## History

**OQ-16. A home-folder path in git history** (OW-6). Finding only; nothing was rewritten.
- What is there: the full path of the owner's checkout (`/Users/<account>/Downloads/Dev/
  wick-router`) in one line of `docs/judging/round2-networking.md`. It came in with commit
  `7d10f4e` (2026-12-01, "judging: round-2 panel reports") and went out with `a3c6ab3`
  ("redact a private machine path in the networking report"), 60 commits later. The
  commits in between, and every commit and branch that descends from `7d10f4e` and not
  from `a3c6ab3`, still hold it; `git branch -a --contains 7d10f4e` lists dozens of
  `dev/b*` branches, and `dev/firmware` is 1,109 commits past `7d10f4e`.
- What else matched a search for `/Users/`: six commits that only mention the string
  (`06968f8`, `f971851`, `3e929c8`, `b42f1a0`, `e263231`, `a647d4d`) as part of the
  SEC-17 and DOC-20 records and the gate's check. None names an account. The gate (step
  0b of `scripts/check.sh`) keeps it out of tracked files now.
- Also in every commit, as git keeps it: the author's name and address. That is normal and
  not a path, but it goes public with the first push.

Options: (a) rewrite before the first public push (every branch and worktree is made
again); (b) leave it: a path with an account name, no secret; (c) publish a fresh history
(one squashed first commit) and keep this one private.
Recommendation: (b) or (c). (a) touches 1,100+ commits and every lane's branch to remove
one folder name; (c) is cleaner if the repository is not public yet and the old history
has no value to outsiders. If the repository stays private, nothing needs doing.

## State on OpenWrt and DD-WRT boards

**OQ-17. Where does persistent state live on OpenWrt and DD-WRT?** wickd keeps its journal,
undo record and backups under `/var/lib/wick` (`journal.rs`). On OpenWrt and DD-WRT `/var` is
RAM: the state is lost at every reboot (the journal's hash chain, the undo of the last change,
the backups) and the journal's up to 4 MiB comes out of the router's RAM
([memory-caps.md](memory-caps.md)). Flash is the place that survives, and it wears: OpenWrt
has `/overlay`, DD-WRT has `/jffs`, both small. wickd's paths are fixed in code today.
Options: (a) keep `/var/lib/wick` in RAM and say so on the page: nothing survives a reboot;
(b) put it on flash (`/overlay/wick` or `/jffs/wick`) with a smaller journal (for example 256
KiB x 2) and the backups written only when the owner asks; (c) RAM for the journal, flash for
the undo record and the backups, each written only on change.
Recommendation: (c). The journal is the heavy writer and a lost journal is the smaller loss;
the undo record and backups are small, change rarely, and are what the owner needs after a
power cut. The paths become one setting the installer writes per board.

## The memory budget on the 256 MB router

**OQ-18. With 256 MB of RAM, is the 20 MB idle figure an aim or a blocker, and which cap set?**
The Redmi AX6S has 256 MB, so the 20 MB idle budget that drove the 64 MB study no longer has to
hold. [memory-caps.md](memory-caps.md) puts idle at caps near 14 MiB already and sets out three
sets of the same keys: today's, **C** (128 or 256 MB: 64 connections, 8 plans, 16 MiB of held
answers, 4 blocking threads, a 7 MiB password check; worst case 38.0 MiB against a 48 MiB budget)
and B (64 MB). The ledger test prints 45.2 MiB at today's caps; with plans, connections and reads
the worst case is about 60 MiB today. On OpenWrt `/var` is RAM, so the journal's up to 4 MiB is
router RAM too (OQ-17).
- (a) Idle 20 MB is an aim, reported and not enforced; adopt set C for the AX6S; the budget that
  gates is the worst case (48 MiB small, or a figure the owner names for 256 MB).
- (b) Keep 20 MB idle as a hard gate, as before.
- (c) Set C, and a roomier middle step for 256 MB (held answers 32, connections 128), because
  OpenWrt and the radios leave plenty of room.
Recommendation: (a). Set C is already in A208's small column, it is built from keys that exist,
and 256 MB is four times the room the 20 MB figure was written for. Revisit after the first
measurement on the board (RSS at start under musl, after every page, after a login).

## The Redmi AX6S (board page, section 9)

Background: [boards/xiaomi-redmi-ax6s.md](boards/xiaomi-redmi-ax6s.md) and
[comparison/openwrt-ax6s.md](comparison/openwrt-ax6s.md). The board page's own numbers are Q1 to
Q9; here they are OQ-19 to OQ-27. Nothing was run on the router, and the lane had none.

**OQ-19. May the OpenWrt ImageBuilder for 25.12.6 mediatek/mt7622 be downloaded, and where does
it run?** (board page Q1.) It needs a Linux machine (it does not run on a Mac); the archive is
about 100 to 150 MB (unverified, not looked up). Not downloaded.
- (a) Yes, and run on a Linux machine the owner names.
- (b) Yes, but only after the first flash worked with OpenWrt's own image.
- (c) No: install wick by hand on OpenWrt's own image.
Recommendation: (b). Learn the hardware first, then bake the image. The same Linux machine
also builds the `.apk` (apk-tools), so it is wanted either way.

**OQ-20. What is on the router now?** (Q2.) Xiaomi's firmware, DD-WRT (which version) or OpenWrt
(which version)? The owner said it may be DD-WRT; the OpenWrt page for the model never mentions
it, and until this is answered the DD-WRT bundle is "unconfirmed" and the way in is not chosen.
Read it: log in to the router's page, or boot with the serial log and send the first screen.
Recommendation: answer before the first flash.

**OQ-21. The base image: OpenWrt's own, or Dreyk007's build?** (Q3.) Dreyk007's build has
hardware NAT and 46 Wi-Fi fixes, but a licence shown as "Other", a public default Wi-Fi password
and its own update mechanism.
- (a) OpenWrt's image plus wick; Dreyk007's fixes as ideas (and patches one by one, where the
  licence allows).
- (b) Dreyk007's build as the base.
Recommendation: (a).

**OQ-22. Is the serial cable bought, and does the owner accept opening the case?** (Q4.) Recovery
from a bad flash depends on it.
- (a) Buy a 3.3 V USB serial adapter first.
- (b) Go without.
Recommendation: (a). Do not flash without it.

**OQ-23. Hardware offload and WED: on by default?** (Q5.) OpenWrt 25.12.6's Wi-Fi driver with WED
on has a known problem on this chip (received 5 GHz frames not put back in order, which can cost
speed); Dreyk007 patched it (patch 0345, accepted by the kernel list on 2026-11-28); 25.12.6 does
not carry it.
- (a) On, and carry the patch in our image.
- (b) Offload on, WED off until the fix is in OpenWrt.
- (c) Both off in the first release.
Recommendation: (b) for the first image, (a) once the fix is in a release.

**OQ-24. The boot-flag values.** (Q6.) The lane brief says set `flag_try_sys1_failed` and
`flag_try_sys2_failed` to 8; Dreyk007's boot script sets them to 0 at every boot. Which is right
for the 2022 bootloader?
- (a) Use 8 and check after every reboot.
- (b) The owner reads the OpenWrt wiki page for the model (it blocks automated reading) and gives
  the exact lines.
Recommendation: (b).

**OQ-25. Does wick replace OpenWrt's firewall (fw4) in a later release?** (Q7.) The first release
keeps it.
- (a) Keep fw4 and add wick's table beside it.
- (b) wick replaces it.
Recommendation: (a) for now.

**OQ-26. The Wi-Fi job and two radios: what first?** (Q8.) The job has one radio today (AX6S-2).
- (a) One network name on both bands.
- (b) Two names.
- (c) 5 GHz only to begin with.
Recommendation: (a) once the job can handle two radios; (c) as a stop-gap.

**OQ-27. May wick write the bootloader settings (`u-boot-env`)?** (Q9.) It is the one change that
can brick the router if it goes wrong (the board page's Risk 1 fix), and "keep" cannot undo it.
- (a) By hand, with the board page's checklist.
- (b) A wick plan with a keep step.
Recommendation: (a).

**OQ-28. What should be learned from the stock Xiaomi firmware before it is replaced?** (Board
page section 8; not a numbered question there.) Nothing was downloaded. Eight things to read off
the owner's own router and its backup: the bootloader settings (`boot_fw1`, the six `flag_`
values, `boot_wait`, `uart_en`, `ssh_en`, `ethaddr`, `ethaddr_wan`); the stock partition table and
which firmware slot is in use; the `factory` calibration partition's size, hash and region word;
the stock Wi-Fi settings (country, channels, widths, power, whether 5 GHz runs 160 MHz); how
stock does hardware NAT and offload and its on/off switch; the LED and button map; the stock
version, its defaults (LAN `192.168.31.1`) and first-start steps; and how stock takes an update.
- (a) Read all eight from the backup and the running unit before the first flash (step 5.0).
- (b) Read only the first three (bootloader settings, partitions, `factory`), the ones the brick
  risks need.
Recommendation: (a). It costs one sitting and it is the only time the stock system can be read.

## The gate in CI

**OQ-29. Should CI require the MIPS build and shellcheck?** `.github/workflows/check.yml` sets
only `WICK_REQUIRE_SUPPLY_CHAIN=1`. `WICK_REQUIRE_MIPS=1` would make a missing zig or `rust-src`
fail gate step 4b, and `WICK_REQUIRE_SHELLCHECK=1` would make a missing shellcheck fail the init
script and package tests, instead of both reading "NOT CHECKED". CI is GitHub and is the owner's;
this lane does not touch it.
- (a) Set both in the workflow once zig and shellcheck are installed there.
- (b) Set only `WICK_REQUIRE_SHELLCHECK` (cheap), leave the MIPS build to the owner's machine,
  since mipsel is secondary now.
- (c) Leave CI as it is.
Recommendation: (b). The scripts are the part of this work no one has run, so a skipped lint is
the likelier gap; the MIPS build is no longer on the router's path.
