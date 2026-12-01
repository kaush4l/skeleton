# Board wave 1: shield builder (ad block and the root helper)

Builder: shield, worktree `wick-router-s5`, branch `dev/b1-shield`, from `dev/firmware` `044ec8c`.
Everything was made from the code, the recordings in `packages/router/fixtures/board/` and
made-up list text; no list was downloaded and nothing ran on the board. Each test below was
written first and seen failing (NET-1 and UI-1 by putting the old code back and running them;
the others fail on the ticket's own evidence: the old value, the old default, the old check).

## Tickets

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| NET-1 | fixed | `an_exempt_name_server_at_home_is_refused` | `30e17be` | an exempt device's server on any home network (IPv4 or IPv6) is refused at its field; the way reads every inside bridge's networks |
| UI-1 | fixed | `with_the_defaults_every_offered_list_alone_is_fetched_and_then_used` | `aed17b5` | Most list text held 2,048 → **4,096 KiB**; Most blocked names 85,000 → **150,000**; the names go in two files (IPv4, IPv6) so each fits 4 MiB; the problem is at its field |
| SEC-2 | fixed | `a_list_full_of_names_the_router_needs_is_read_quickly_and_keeps_only_a_few` | `aed17b5`, `ca28651` | the kept names are a set, and only 20 are kept for the page with a count; the two limits agree (both 4,096 KiB) |
| S-1 | not done | | | larger than my files: it needs a new wickd verb (`server/src/cli.rs`, `main.rs`); design below |
| SEC-1 | fixed in part | `blocking_or_allowing_a_name_is_high_impact_and_a_refresh_stays_low` | `23c89cd` | "Names to block" and "Names to allow" are advanced (an agent's change waits); turning a list off is still low (needs a core field kind, below) |
| NET-2 | fixed | `an_exemption_covers_ipv6_with_an_ipv6_server_and_says_so_without_one` | `30e17be` | new field "IPv6 name server for those devices" adds `dnat ip6` rules; without it the notice and page say IPv6 still gets the lists |
| UI-10 | fixed in part | `the_shield_says_on_only_when_names_are_blocked_and_never_guesses` | `db718de` | after the fetch the Shield says "fetched, not in use yet" and what to press next; the Keep page's sentence is the server's (below) |
| S-2 | fixed | `the_blocklists_exemptions_are_loaded_again_at_boot` | `cfd0d63` | the blocklist declares `AtRestart::FirewallTable`, so boot loads its table file before the network |
| SEC-5 | fixed | `a_dnsmasq_file_cannot_name_the_helpers_journal_or_wickds_settings` | `a6bd56d` | dnsmasq file options must name a path inside `/etc/wick/dnsmasq`, `/etc/wick-dnsmasq` or `/var/lib/wick-dnsmasq`, part by part, no `.` or `..` |
| SEC-6 | fixed | `every_hostapd_file_the_wireless_way_writes_passes_the_helpers_check` (and the old test, now with the five options) | `8753670` | the hostapd check is an allow-list of the 58 options `hostapd_file` writes |
| NET-9 | fixed | `a_hosts_lists_own_header_blocks_nothing` | `34c4cce` | names on a line with a loopback, broadcast or group address are refused and counted |
| K-2 | fixed | `the_blocklists_counting_drop_in_is_one_dnsmasq_takes` | `110ac29` | `log-queries` is a known switch |
| F-32 | built | `a_pause_ends_by_itself_at_its_time_and_block_again_now_ends_it_sooner`, `a_pause_needs_a_server_to_send_the_questions_to` | `918707e` | "Pause blocking" 5/30/60 minutes or "Block again now"; rules with `meta time < <end>` send every device's questions to the owner's server and stop matching by themselves |
| F-31 | not done | | | waits for S-1 (a list by its address is unbounded text in wickd until lists are held by reference) |

**Lesson 15, after merging `dev/firmware` (`9989354`).** The lesson's `read_list` quote held
(the header check of NET-9 is a second line, so the quoted line stays as it was); its second
quote and sentence now name the two hosts files; step 2's quoted step sentence is the new one
(UI-10), step 3 says "Names to block" is under Advanced details (SEC-1), and "about 85,000
names" became 150,000. **Step 2, tried on the simulated program exactly as written**
(port 8351, StevenBlack on, "Check and show the plan"): it works: one low-impact step, the
sentence and "You will notice" as the lesson quotes them, the `curl` with `--proto =https`,
`--max-filesize 4194304` and `--max-time 15`, and no problem. The blocklist left
`NUMBERS_BY_OTHERS_NOW` and `FIRST_START_BY_OTHERS_NOW` in `every_concept_is_explained.rs`;
the chapter passed key by key with no change.

**For DOC-3** (lesson 15's step): the defaults are now **Most list text held 4,096 KiB** (the
same as Largest list download and wickd's `answer_limit_kib`) and **Most blocked names
150,000**. Every list the page offers can be chosen on its own with no limit raised, StevenBlack
and Phishing Army included; two big lists together still need both raised. Lesson 15 says
"About 85,000 names fit by default"; it should say about 150,000, and drop any step that raises
a limit for one list.

**SEC-2's time.** One look at 200,000 hostile names takes about 1 s in a debug build alone (0.7 s
of it reading the list) and a few seconds beside the whole test suite, so the test's bound is
10 s; the square took minutes there. The ticket asked for under a second in debug: that holds
run alone, not under load.

## S-1: lists by reference (design, not built)

What holds list text in wickd today: each download is a look answer (`Answer::Text`, kept in
`Lifecycle.looked` and copied for pages), `read_list`'s `Fetched.names`, and the plan's two hosts
files and wildcard drop-in (`Command::WriteFile` content, kept in the plan and in the undo
record). The fix moves all of it into a short-lived process:

1. **A wickd verb, `wickd blocklist-build`** (server crate, run through the root helper as a
   declared program step: `Allow::Program { program: "wickd", args: &["blocklist-build", "…"] }`).
   It reads each chosen download line by line with `read_list`'s rules (made to take a line
   iterator; `already_plain`, `within` and `header_address` already work on one name), drops
   the allow list and the router's needs (passed as a small file wickd writes, like a drop-in),
   sorts and dedupes in its own memory (a few MB for 150,000 names, freed when it exits), and
   writes the two hosts files and the wildcard drop-in by temp file and rename. It keeps the
   previous files as `.previous`, so its undo is the same verb with `--restore`.
2. **A bounded look, `wickd blocklist-summary`**: for each download and each written file, its
   byte count, name count, refused lines and a 64-bit hash, one line each (well under a KiB).
   The way's `see` reads that instead of the files; `facts.live` already compares by size and
   fingerprint, so the plan stays the same shape ("use the downloads" writes when the hashes
   differ or the owner asks).
3. The way stops looking at the downloads and the hosts files as text; `Most list text held`
   then guards nothing in wickd and can go (or become the build's own cap).
4. Files: the way (mine), `helper_content.rs` (the command check, mine), a new
   `server/src/blocklist_build.rs` and its registration in `cli.rs`/`main.rs` (not mine), the
   applier's undo for a program that writes files (`--restore` as the step's undo; no core
   change). `core/src/reach.rs` needs nothing new.

## Decisions to propose

- **P-1. A field that is drawn with the basic ones but counts as advanced** ("the owner's word"):
  a `Level::Guarded` (or `Field::owners_word()`) in core, which `Concept::advanced_changes`
  counts and the form draws in place. The list toggles (turning off the phishing list),
  "Names to block" and "Names to allow" would use it, and the last two could move back out of
  Advanced details. That finishes SEC-1.
- **P-2. The blocklist writes two hosts files** (`blocklist` for `0.0.0.0`, `blocklist-ipv6`
  for `::`), so every offered list fits wickd's one-file limit; S-1 would remove the limit
  from the question.
- **P-3. A pause is a rule with an end** (`meta time <`), not a timer: nothing to run or keep,
  and a restart cannot leave blocking off.
- **P-4. An exempt device's server must be outside the home**, rather than hairpin NAT (which
  would hide every exempt device behind the router at that server).

## Glossary rows added

None: "exempt device" and "the Shield" already have rows; the pause and the IPv6 server are a
field and a request, not new words.

## Needs from others

- **core (`core/src/field.rs`) and `packages/router/src/concept.rs`** (SEC-1, P-1): add
  `Level::Guarded`; in `Concept::advanced_changes`, count `f.level != Level::Basic`; in
  `server/src/html.rs` `form`, draw `Guarded` fields with the basic ones. Then I mark the eight
  list toggles guarded and move `block` and `allow` back to basic.
- **server (`server/src/lifecycle.rs` `finish_keep`, line ~1035)** (UI-10): after a kept plan,
  add the job's "next step" when its fresh look says one waits. Smallest shape: a
  `Job::next_step(&Settings, &Seen) -> Option<String>` in core (empty by default) that the
  blocklist answers with "The lists are fetched: Check and show the plan once more, then Apply,
  to start blocking."; `finish_keep` appends it with a link to the job's page.
- **server (`cli.rs`, `main.rs`)** (S-1): register `wickd blocklist-build` and `wickd
  blocklist-summary` (design above); I write the verb's file and the way's side.
- **docs lane (DOC-3)**: lesson 15, the defaults above.
- **board checks**: nft 1.0.9 takes `meta time < <seconds since 1970>` in a `type nat` chain of
  an `inet` table, and `dnat ip6 to` there; how nft lists that rule back as JSON (the table's
  drift check compares rule bodies, and a pause rule must not read as drift); dnsmasq 2.90
  reads two files of 150,000 names, eight to a line, in its hosts folder.

## Seen for other lanes or the architect

- The look cache holds every download as text (RQ-H4); S-1 is the blocklist's part. Until it
  lands, choosing StevenBlack or Phishing Army with the new defaults spends most of the 20 MB
  budget (measured +14 MB for StevenBlack in swarm-shield section 5). The defaults follow the
  ticket (every offered list usable alone); the memory is S-1's to win back.
- `nft::Element` has no `expires`: with it, the Shield could say the minutes left from the
  running rules rather than the file.
- `programs/nft.rs` `drift` compares rule bodies by text; any expression it does not know
  (`meta time`) may show as drift on the board. Worth a fixture from the board.

## The gate

`scripts/check.sh` exited 0 on `918707e` (the last code commit before merging) and again on
the lesson commit after merging `dev/firmware` twice (`38dd69b`, then `9989354` with the firewall
lane): rustc 1.100.0, fmt, clippy `-D warnings`, tests: core 116, router 1,384 (one ignored
measurement), the explained-concepts tests 11, server 302: **1,813**. The supply-chain step says
"NOT CHECKED" (cargo-deny and cargo-audit are not installed). The concept index was made again
(`WICK_WRITE_DOCS=1`) for the changed defaults, the new field and the pause.

Board binary (aarch64-unknown-linux-musl): **7,821,304 bytes before** (`044ec8c`), **7,843,712
after** (+22,408, my commits alone); 7,872,920 after merging `dev/firmware` `9989354`. Budget
12,000,000, under the 10,000,000 note.

The simulated server on 127.0.0.1:8351 (settings in my scratch folder) drew the Blocklist page
with "Pause blocking" (its four choices) and "IPv6 name server for those devices"; stopped by PID.

## Second pass

After `8ce75cb` (merged by the lead), on the same branch: S-1, which the first pass left as a
design, and F-31, which waited for it. `server/src/cli.rs` was mine for this; `server/src/main.rs`
took one added match arm.

| id | state | the test's name | commit | what changed, in one line |
|---|---|---|---|---|
| S-1 | fixed | `no_list_text_is_in_a_look_or_a_plan`; in `build.rs`: `the_build_writes_both_files_from_the_recipe_and_its_undo_puts_back_what_was_there`, `a_download_changed_after_the_plan_or_a_bad_name_in_the_recipe_is_refused`, `the_summary_stays_small_whatever_the_lists_hold` | `7dab399`, `5865d68` | wickd never reads a list: a look runs `wickd blocklist-summary` (a few hundred bytes), a plan writes a small recipe and runs `wickd blocklist-build exact|wildcard` in a process of its own; `restore-*` is the undo |
| F-31 | built | `a_list_of_your_own_is_fetched_by_its_address_then_used_and_forgotten`, `only_an_https_address_of_a_name_on_the_internet_is_a_list_of_your_own`, `an_own_lists_id_names_one_download_and_nothing_else` | `526be58`, `d53f79d` | "Lists of your own (by address)" (advanced, up to 4): fetched by HTTPS into `own-<fingerprint>.download`, blocked exactly, its site kept reachable |

**How S-1 works.** `packages/router/src/jobs/blocklist/build.rs` holds both commands. The
summary prints, per download, `download <id> <bytes> <names> <refused> <fingerprint>`; per
written file the recipe fingerprint in its first line and its names; and the kept names (20
and a count). The way plans from that: a file whose first line names the recipe this plan
would write is left alone, so "nothing to do" needs no text. The recipe
(`/var/lib/wick-blocklist/recipe.json`) carries each chosen download's fingerprint; the build
refuses a download that changed since the plan was shown, so what runs is what the owner saw.
The paths the build reads and writes are fixed in the program, never taken from the recipe; the
names come through `DomainName`. On the board both run through the root helper as
`/usr/local/bin/wickd …` (the same path as `wickd wake`), each in its own process that exits. The
server names no job module for them: `registry::JOB_COMMANDS` lists the two commands, `cli.rs`
takes any name listed there, `main.rs` runs it. One exception stays: while counting is on, the
look reads the wildcard drop-in (its names tell the blocklist's answers in the diary apart);
counting is off unless the owner turns it on.

**Memory before and after**, measured the same way as the first record
(`memory_with_lists_of_their_usual_size`, release build, synthetic lists of the usual sizes:
the look's answers kept, a page copy, the page drawn and a plan made; RSS growth):

| Lists | List text | Before S-1 (`b91150b`) | After S-1 |
|---|---|---|---|
| none | 0 | +2.1 MB | +1.6 MB |
| one: OISD small | 1.6 MB | +7.5 MB | +1.6 MB |
| one: StevenBlack | 2.9 MB | +14.9 MB | +1.6 MB |
| two: StevenBlack and Hagezi Light | 4.9 MB | +21.5 MB | +1.5 MB |

What wickd holds no longer depends on the lists. The build's own process holds them for the
seconds it runs (a few MB for 150,000 names) and gives it all back when it exits.

**F-31's limits.** An address must be `https://`, a name on the internet in small letters (no bare
address, port or user, no name inside the home: `home.arpa`, `.local`, `.lan`, `.internal`,
`ts.net`), at most 300 characters, a plain path. The download's file name is `own-` and the
address's fingerprint, so the address never becomes a path; the summary and the build take only
ids of that exact shape. The field is advanced: an agent's change waits for the owner, because
the router would fetch from a site of its choosing. A name that resolves to a home address
(DNS rebinding) is not caught by this check; curl's `--proto =https` and no redirects keep it to
one HTTPS request (Seen, below).

**Lesson 15.** Its code quote now names `build.rs` (where the files are written), and step 3 says
the build writes the lines.

### Decisions to propose (second pass)

- **P-5. A job may give wickd small commands** (`registry::JOB_COMMANDS`): run as a look or a plan
  step in a process of their own, for work whose input must not sit in wickd (lists today).
  The server stays free of job names.
- **P-6. Built files carry their recipe's fingerprint** in their first line, so a look can tell
  "in place" without reading them.

### Glossary rows added (second pass)

"list of your own" and "blocklist build".

### Needs from others (second pass)

- **board checks**: the root helper runs `/usr/local/bin/wickd blocklist-summary` and
  `blocklist-build` (both declared); the helper unit's `ReadWritePaths` must cover
  `/var/lib/wick-blocklist/previous` (inside a folder it already writes).
- The rest of SEC-1 (a field counted as advanced in place) and UI-10 (`finish_keep`) stay filed for
  the lanes that hold core and the lifecycle, as the lead said.

### Seen (second pass)

- An own list's site could resolve to a home address. A check after resolution would need curl's
  `--resolve` with an address the router looked up, or a resolver rule; not done.
- `server/src/boot.rs`'s check that no server file reaches into a job module skips everything
  after a file's first `#[cfg(test)]`, and `main.rs` has one near its top, so `main.rs` is
  never checked. I kept to the rule anyway (the registry table); the test could split on
  `mod tests` instead.

### The gate (second pass)

`scripts/check.sh` exited 0 on `e35ac73` (after merging `dev/firmware` `c6490d8`): fmt, clippy `-D
warnings`, tests: core 116, router 1,415 (one ignored measurement), the explained-concepts tests 11,
server 334: **1,876**. Supply chain "NOT CHECKED" (cargo-deny and cargo-audit not installed).
The concept index was made again for the new field and parameter.

Board binary: **8,029,792 bytes** on `dev/firmware` `c6490d8`, **8,066,568** with this pass
(+36,776), budget 12,000,000.

The simulated server on 127.0.0.1:8351 (settings in my scratch folder) planned StevenBlack and
a list of your own: the fetch into `own-<fingerprint>.download` from its address, high impact
because the field is advanced; stopped by PID.
