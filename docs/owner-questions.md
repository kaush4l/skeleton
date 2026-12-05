# Owner questions

One list of what only the owner can decide, with the options and a recommendation for
each. Other pages point here by number (`OQ-n`) instead of keeping a note of their own.
The numbers do not change: a question that is answered is marked **Answered** and stays.

The board's older list ([board/README.md](board/README.md), the `OW-` rows) tracks the
tickets that wait on a question. This page is where the question itself is asked once.
Where a question has an `OW-` or `O` number there, it is named after the title.

Last gathered 2026-12-04 (OQ-17 added 2026-12-05), from `SECURITY.md`, [memory-caps.md](memory-caps.md),
[mips-tls.md](mips-tls.md), [release-signing.md](release-signing.md) and a search of the
git history.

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

Background: [mips-tls.md](mips-tls.md).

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
