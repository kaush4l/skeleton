# Swarm record: drop-in (DD-WRT, A146)

Member: dropin. Worktree `wick-router-s11`, branch `dev/swarm-dropin`, from `640be66`. Port 8323
(simulated machine, `--dev`, settings in the scratch folder; stopped by PID).

The owner's words: *"This software should allow for a drop in replacement in dd wrt. As we have
all features, we should just required to flash for the hardware specific."* And, during the
work: *"The code should be ready enough to be flash ready. With this being a binary and service.
It should work out of the box on raspberry as well."*

## What I built

| File | What |
|---|---|
| `docs/dropin/dd-wrt.md` | The plan: drop-in and "flash ready" in plain words; the hardware layer; three bases compared with GPL duties; devices against Rust tiers and wick's size; the per-job work list on the recommended base; every not-planned, partial and designed-only parity row classed; the way across and back; the importer's table name by name; downloads to approve. Every fact labelled measured, published or estimated, with its source |
| `packages/router/src/dropin/mod.rs` | What an import is: `Setting` (secret-aware: `shown()` gives "(hidden)", `{:?}` never prints a secret), `JobImport`, `LeftOut`, `Import`, and `JobImport::fit` (checks values against a job's form as the router shows it now) |
| `packages/router/src/dropin/nvram.rs` | Reads DD-WRT's settings: `nvram show` text (size line skipped, continuation lines kept, a name read twice with two values not trusted) and the `nvrambak.bin` backup file (written from public descriptions; bounded: 1 MiB, 16,384 pairs) |
| `packages/router/src/dropin/dd_wrt.rs` | The mapping, one function per job in the order to apply plans (`ORDER`): 47 names plus about 23 per radio and about 10 per guest network fill 54 fields of 13 jobs; about 60 more names read and left out (or understood) with a reason each; the rest listed by name only (hardware facts, no rule) |
| `server/src/dropin.rs` | `GET`/`POST /import/dd-wrt` (owner-only, CSRF, multipart with a binary file), `import` (looks outside the lock, fits, proposes each job as if typed on its page), the result page, and `for_agent` for MCP |

Additive edits in files I do not own:

- `packages/router/src/lib.rs`: `pub mod dropin;` and one doc line.
- `server/src/main.rs`: `mod dropin;` and `.configure(dropin::routes)`.
- `server/src/mcp.rs`: the tool `import_dd_wrt` (scope `plan`, closed schema, text only), its
  args type and dispatch arm; the module doc says six tools; two tests that list tool names gained
  the new name (`there_are_exactly_six_tools_with_closed_schemas`, and the plan scope's list).
- `server/src/backups.rs`: `boundary_of` and `part_name` made `pub(crate)` (reused, not copied);
  one line on the Backup card: "Bring your settings across from DD-WRT".
- `server/src/places.rs` and `docs/lifecycle.md`: one Choose-stage row naming
  `dropin::upload`, `dropin::import`, `dropin::for_agent`.
- `server/src/handler_tests.rs`: one test (below).
- `docs/parity.md`: a new section 3.4 (nothing above it changed). `GLOSSARY.md`: a new section of
  six words.

**No job module was edited.** No public settings constructor was needed: the importer writes
`key = value` pairs for each job's form fields, the same contract the job's page uses, and the job
reads them into its own settings type (`Job::take`) and checks them. The importer imports no job
(A33); it uses `crate::net`, `crate::firewall::Label` and `crate::programs::rsyslog::LogServer`,
which are shared modules.

## The binary backup format: what the knowledge rests on

Four public descriptions that agree on the layout (`DD-WRT`, a two-byte count, then per pair a
one-byte name length, the name, a two-byte value length, the value, numbers low byte first): a
forum post with a decoder (no licence stated), a format note in a GPL-3.0 repository (its prose
read, its code not), an MIT-licensed converter and a gist; links in `docs/dropin/dd-wrt.md`
10.1 (B1 to B4). The research helper also opened DD-WRT's own `backup.c` to look for format
variants; I did not use it as a source, and the reader was written from the descriptions. No
DD-WRT code and no GPL code was copied anywhere. DD-WRT's `mtd.c` and `upgrade.c` are cited
only for behaviour (the TRX check), not copied.

## Tests

- `packages/router/src/dropin/nvram.rs` (8): text form, size line, continuation lines, names
  twice, refusals; a backup file built byte by byte in the test (two-byte lengths, counts that
  differ, padding, damage, non-text values); `{:?}` hides values.
- `packages/router/src/dropin/mod.rs` (2): a secret is hidden; `fit` takes, skips and refuses with
  why.
- `packages/router/src/dropin/dd_wrt.rs` (12): a synthetic mac80211 router (made-up values,
  written in the test): Basic Setup, fixed addresses, the 5 GHz radio and its guest network with
  passwords hidden, doors (one limited to some senders left out, one switched off), the admin
  password never imported, hardware names, uplink kinds (fixed, PPPoE, PPTP), a Broadcom router,
  open and WEP networks, a name read twice, a daily restart vs other days, channel and mask
  arithmetic; and **`every_setting_the_importer_writes_is_a_field_on_its_jobs_form`**: every key
  the importer writes is a field on its job's form as `registry::built()` makes it on the
  simulated board (way-own fields after a look).
- `server/src/dropin.rs` (2): multipart with a binary file; the page shows secrets hidden and
  every left-out setting with why.
- `server/src/handler_tests.rs`
  `dd_wrt_settings_come_across_only_as_plans_with_the_password_hidden_on_every_page`: through
  the real app: refused without CSRF and without a login; with both, a page with two plans; the
  Wi-Fi password on no page and no plan page; the admin hash never shown; nothing saved.

Seen in a browser (headless, port 8323, the synthetic file): 10 plans in order, the jobs' own
checks speaking (the name lookup refuses `home.example`, the address pool explains NetworkManager
1.46's fixed range, doors need fixed addresses first); no secret in the HTML. At 390 px the page
first ran off the right edge (a one-line list of names in a `<pre>`, a long badge); fixed (names
as wrapping text, "high impact" / "low impact" badges) and checked again. Screenshots:
`scratchpad/swarm-dropin/result-phone.png`, `result.png`.

## Gates

`scripts/check.sh` passed on the last code commit (fmt, clippy `-D warnings`, 104 + 1,160 + 246
tests, the board build). Supply chain step: tools not installed, said so by the script.

**Board binary:** before **6,949,472** bytes (`640be66`, built from a clean copy in the scratch
folder), after **7,053,568** bytes (+104,096, +1.5 %), budget 8,000,000. Most of the growth is the
importer's reasons (plain sentences per left-out setting) and the result page.

## Decisions to propose (for architecture.md; I did not edit it)

- **A146a** The drop-in base is OpenWrt's (kernel, device support, image formats, sysupgrade,
  recovery) with wick owning the networking (the programs it already speaks; `firewall4`,
  `odhcpd` and netifd's LAN/WAN config left out of the image). netifd/UCI ways may come later.
- **A146b** A service-manager seam in `programs/` (systemd or procd), so ways stop calling
  `systemctl` directly.
- **A146c** First targets: x86_64 generic, then the Netgear R7800 (ARMv7, ath10k, button TFTP
  recovery both ways), then the DL-WRX36 (aarch64, ath11k). MIPS routers (Archer C7, MT7621) stay
  outside the gates while Rust's MIPS targets are tier 3.
- **A146d** `wickd install` is the one-step install every route calls (the `.deb`'s postinst and an
  image's first boot); a `.deb` after signed releases; per-device images after that.
- **A146e** Settings from DD-WRT come across only as plans, one per job, in a fixed order; lists
  are replaced, not merged; secrets hidden on every page and to agents; the admin password never
  read; a value that could mean two things is left out with why.

## Glossary rows (added)

drop-in, flashing, hardware layer, nvram, settings from DD-WRT, left out.

## Needs from others

- **board** (s12): `docs/boards/raspberry-pi.md` is the place for Pi facts; the plan only says the
  Pi is aarch64, runs Raspberry Pi OS with NetworkManager and systemd (so today's ways), and has
  OpenWrt targets `bcm2711`/`bcm2712`. Please check the Pi's radio in AP mode (brcmfmac limits).
- **web** (A147): a full `nvram show` or `nvrambak.bin` can exceed the default 64 KiB request
  limit; the form says so. A per-route limit for `/import/dd-wrt` would be kinder.
- **engineer** (manual): a chapter "Moving from DD-WRT" pointing at `docs/dropin/dd-wrt.md` 7 and 10.
- **learn**: a kids' page on what flashing is (the cartridge picture in the plan's opening).
- **lead**: the five decisions above; whether OpenVPN (client only) becomes a way (the plan
  classes it "needed for owners who use it, the owner's decision").

## Honest limits

- Nothing was flashed, downloaded or installed; every device row is from public sources, and the
  per-job work list (6.5) is an estimate from the ways' declarations, not a port.
- The text form cannot always tell where a multi-line value ends; the backup file is the surer
  input. DD-WRT's wireless security words for WPA3 (`psk3`, `sae`) and the 80 MHz width value are
  inferred, not published.
- Applying one plan forgets the others (lifecycle rule), so a full import is "apply one, keep it,
  bring the file again"; matching settings are skipped each time.
