# Security

wick-router runs on a router: the box that stands between a home and the internet. A bug
in it can let a stranger in, so we want to hear about one before anyone else does. This
page says how to tell us, what counts, and what we promise in return.

## How to report a vulnerability

**Do not open a public issue, pull request or discussion.** A public report tells
attackers about the hole before the people running wick-router can close it.

Report it privately instead: **open a private security advisory on the repository** (on
GitHub: the repository's "Security" tab, then "Report a vulnerability"). Only the
maintainers can read it.

<!-- TODO(owner): add a second private contact (a security address or a key) for people
who cannot use private advisories, and say how to encrypt to it. -->

Please include:

- what an attacker can do, and from where (the uplink, the home network, Tailscale, an
  MCP agent with a token of some scope, a local user on the router);
- the commit (`git rev-parse HEAD`) or the version, and the machine (the board, or the
  simulated machine on a laptop);
- the smallest steps that show it, and what you expected instead;
- whether you have told anyone else.

Please test only on a router you own, or with the simulated machine
(`cargo run -p wickd -- --machine simulated --dev`). Never test against someone else's
network.

## What happens next

The two times below are proposed; the owner has not confirmed them yet.
<!-- TODO(owner): confirm or change the 7-day reply and the 30-day fix target. -->

- We say we have the report within 7 days.
- We rate it with the severity levels of the project's written standard
  (`docs/standard.md`, section 1.1: Critical, High, Medium, Low) and, where it helps,
  a CVSS score, and tell you the rating and why.
- **Target time to fix** (standard M-07): a fix or a written mitigation within 30 days
  for a High or Critical finding (CVSS 7.0 or higher), and in the next change that
  touches the same code for the rest.
- The fix lands with a test that fails without it (the tests are named as sentences, so
  the test says what now holds), and a line in [CHANGELOG.md](CHANGELOG.md).
- We credit you by the name you choose, or not at all if you prefer.

## Supported versions

wick-router is young: version 0.1.0, with no tagged release yet.

| Version | Security fixes |
|---|---|
| the newest commit of the development branch (`dev/firmware`) | yes |
| any older commit | no: update to the newest |

When releases begin, this table will say how long each release gets security fixes
(standard M-07, ETSI EN 303 645 5.3-13). <!-- TODO(owner): set the support period
when the first release is tagged. -->

## What is in scope

Anything in this repository that can weaken the router or the home behind it, for
example:

- **wickd**, the program that faces the network: the guard (Host and Origin checks,
  logins, tokens, CSRF, sessions, the connection limits), TLS, the pages, the JSON API
  and the MCP endpoint;
- **the root helper** (`wickd helper`): any way to make it run a program, or write a
  file, that no way's declaration allows, or to make root run something through a
  file's content;
- **the change pipeline**: a plan that runs a command its way did not declare, a
  secret on a command line or in the journal, observe mode applying anything, the keep
  window or the crash-safe undo failing to put things back, an agent getting past the
  owner's approval or acting with another token's plan;
- **the jobs' rules**: a firewall table that fails open, a settings value that becomes a
  second command or a file outside its folder, a restore that changes kept settings
  unseen;
- **the boot units** in `server/systemd/` and their sandboxes;
- **the build and supply chain**: `scripts/check.sh`, `deny.toml`, the pinned
  dependencies, and private values left in `packages/router/fixtures/`.

Out of scope:

- bugs in the programs wick drives (the Linux kernel, NetworkManager, hostapd, dnsmasq,
  nftables, WireGuard, Tailscale, apt): report those to their own projects, and tell us
  if the way wick uses them makes things worse;
- attacks that need root on the router already;
- the simulated machine and `--dev`, which turns the login off: they exist for laptops
  and tests and are left out of the board's build (architecture A10). A way to switch
  `--dev` on in a board build **is** in scope;
- what the project already lists as not done (the Open table in
  [docs/architecture.md](docs/architecture.md), and "What is verified, and what is not"
  in the [README](README.md)), unless you show it is worse than written.

## The bar

The written standard in [docs/standard.md](docs/standard.md) is the bar every change is
judged against, by independent judges whose reports are kept in `docs/judging/`. A
report that shows a requirement of that standard is broken is in scope, even when no
attack is shown yet.
