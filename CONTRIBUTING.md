# Contributing to wick-router

Thank you for wanting to help. wick-router is router software written so that a person
can read the code like a book. A child of ten should be able to tell what a file does
from its first lines, and an expert should be able to check every claim it makes. This
page says where to start and what every change must meet.

Found a security problem? Do not open a public issue: read [SECURITY.md](SECURITY.md).

## Where to start, in this order

1. **[GLOSSARY.md](GLOSSARY.md).** The words the code and the pages use, plain first, the
   expert term beside each. A **job** is one issue the router solves for people (hand out
   addresses, keep strangers out); a **way** is one program that does a job, and how to
   drive it; a **plan** is the list of steps a change will run, shown before anything
   runs. Read the glossary first: every other page uses its words.
2. **[docs/writing-a-job.md](docs/writing-a-job.md).** The standard every job and way
   follows: the declaration (what a way may read and change, each change rated low or
   high impact), looking, the form and checks, the plan's safety rules, the manual
   chapter, the tests, and registering the job. Section 15 answers the questions the
   first writers hit.
3. **[docs/engineering/](docs/engineering/README.md).** The engineer's manual: how the whole
   program runs, from `main` to a kept change, an agent's change and a crash, with the function
   and file of every step ([working.md](docs/engineering/working.md)); who owns each value,
   which lock guards it and how the memory budget is spent
   ([ownership.md](docs/engineering/ownership.md)); and an index of every concept, job, way,
   option and parameter ([concepts.md](docs/engineering/concepts.md)).
4. **Run the gates:** `scripts/check.sh`. It runs every gate, in order, the same as CI:
   the pinned compiler (rustc 1.100.0), formatting, lints, tests, the board's binary and
   its size budget, and the supply-chain checks when `cargo-deny` and `cargo-audit` are
   installed. Exit code 0 means every gate that ran passed; run it before you say a
   change is done.

Then, to see the program: `cargo run -p wickd -- --machine simulated --dev --listen
127.0.0.1:8199` and open `http://127.0.0.1:8199/`. The simulated machine answers from
outputs recorded on the real router board, so nothing on your laptop changes. The page
"How a change happens" (`/lifecycle`, and [docs/lifecycle.md](docs/lifecycle.md)) shows
every stage of a change and the code that does it. [docs/architecture.md](docs/architecture.md)
says what is decided (with why) and what is still open.

## The readability bar

The owner's words: "even a 10 year old reading the code should be able to make out what
the file is doing" (architecture A11). In practice:

- **Every file opens with what it does**, in plain words, then the expert terms, what it
  reads, and what it changes on the machine.
- **Plain names, with the expert term beside them.** `address_pool`, with "DHCP" in its
  header; `door_forwarding`, with "port forwarding (DNAT)".
- **Short sentences. Define a word before you use it.** This holds for code comments, the
  manual and commit messages alike.
- **No magic numbers** (A15). A number someone might want to change is a named
  parameter, with plain help, a unit, a default and a range, shown under "Advanced
  details" on the page.
- **Say what is not done.** A part that is not built says so on its page ("Not here"),
  with why. Never let a page or a doc claim more than the code does.

## Tests are sentences

A test's name says what holds, so the list of tests reads as the rules of the program:
`a_kept_restore_changes_no_kept_settings`,
`in_apply_mode_a_high_impact_plan_waits_until_wicks_gatekeeper_runs`,
`only_a_text_file_in_a_multipart_form_is_taken`. When a test fails, its name tells you
which promise broke.

- Parsers are tested against **fixtures**: real outputs recorded on the board, cleaned of
  private values by `scripts/sanitize-fixtures.py` (run it with `python3 -I`; report
  first, `--write` to change). The test `programs::private_values` fails on a real MAC
  address, connection id, public address or e-mail address in a fixture.
- Some docs are tested too: `docs/lifecycle.md` must match the code (its tables and the
  functions its prose names), every form field needs a `### <label>` heading in its
  job's manual chapter, and every layout link must land on an anchor its page draws.
  `packages/router/tests/every_concept_is_explained.rs` keeps the concept index
  (`docs/engineering/concepts.md`) equal to the code, checks that every job, way and option
  (every way's, not only the one in use) is explained in its chapter with its default (and a
  number with its unit and range, and what the first start sets when it differs), that every
  chapter says what its job measures, and that every function the engineer's manual names is
  real. It also keeps a few counts and names in the other docs true: every "all N jobs" is the
  registry's count, the glossary's MCP row names every tool and scope in `server/src/mcp.rs`,
  every Rust block in the course is in the file it names, the Raspberry Pi page's safe order
  matches the first guard, and the road rules chapter counts Tailscale's rules as recorded. When you add a job, a way or an option,
  run it with `WICK_WRITE_DOCS=1` and commit the index's diff with your change.
- A commit that deletes a test named in a judging report's Fixes table updates that
  table.

## One table per job

Each job that writes firewall rules owns **one nftables table**, `table inet
wick_<job>` (architecture A22). Its plan writes the whole table to one file, checks it
with `nft -c -f`, then loads it with `nft -f`, which replaces only that table in one
step. A job never edits another job's table, and tables wick does not own
(NetworkManager's, Docker's, Tailscale's) are read and shown, never changed.

The same idea holds for settings: each job keeps its settings in its own file,
`/etc/wick/<job-id>.json`, and **a job never reads another job's settings** (A23). Jobs
meet on the machine: one looks at what another left there, named once in
`packages/router/src/programs/` (A33).

## The dependency rule

The owner asked for "0 dependencies apart from serde" (architecture A12, A13, A27).
Today:

- **core** (`wick-core`) depends on serde alone, and does no input or output;
- **the router package** (`wick-router`) adds serde_json, x25519-dalek, qrcode (a new
  tunnel end's QR code) and libc (open flags only, no function called);
- **the server** (`wickd`) adds actix-web, argon2, blake2 and subtle, libc (the same open
  flags), and for TLS rustls, rustls-graviola, graviola, rcgen, pem and actix-tls.

Each one's reason is the comment beside it in its `Cargo.toml`.

A new crate needs a real reason, written as a comment beside it in `Cargo.toml`, an
exact pin (`=x.y.z`), and a row in architecture's Decided table. It must be **pure
Rust**: one `cargo build --target aarch64-unknown-linux-musl` makes the board's static
binary, and the board has no C toolchain (`deny.toml` refuses C and OpenSSL crates).
**No cryptography written by hand**, and randomness only from the operating system
(A27). Watch the board binary's budget: the gate refuses a binary over 12,000,000 bytes and says so above 10,000,000 (`scripts/check.sh`, A153),
so growth beyond it is a decision, written down with its size.

## Safety while you work

- **Never run anything against a real router** unless it is yours and you mean to. Use
  the simulated machine. wickd starts in **observe mode**: it looks and plans, and
  changes nothing until `"mode": "apply"` is written in its settings.
- Commands are argument lists, never shell lines (A9); a secret travels only in a file,
  never on a command line; every command and file a way touches is in its declaration.
- Keep private values (your network names, addresses, host names) out of commits,
  fixtures and docs.

## Commits

- **Small, one idea each**, with a message that says what changed and **why**.
- Run `cargo fmt --all` and `scripts/check.sh` before you commit.
- Docs change with the code they describe, in the same commit when you can.
- A decision goes into the Decided table of `docs/architecture.md`, with its date, the
  code that holds it and where it came from; a new word goes into `GLOSSARY.md`.
- Add a line under "Unreleased" in [CHANGELOG.md](CHANGELOG.md) for anything a user of the
  router would notice.

## Licence of contributions

wick-router is licensed under either of the MIT licence ([LICENSE-MIT](LICENSE-MIT)) or
the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), at your option.
Unless you say otherwise, any contribution you submit for inclusion is licensed the same
way, with no additional terms.
