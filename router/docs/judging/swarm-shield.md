# Swarm: shield (network-wide ad block, known security rules)

Member: shield (worktree `wick-router-s5`, branch `dev/swarm-shield`, from `af11ea6`; `dev/firmware`
merged in at `aa847bf` when the lead asked). The owner's words: "The network-wide ad block,
[known] security rules as well." The lead read "no security rules" as "known security rules":
curated, well-known rule sets. Nothing in the code says otherwise: the gatekeeper already had
"shields" and a banIP-style download pipeline, the blocklist a small catalogue, and both read as
"well-known rules the owner turns on", so that is what was built. Nothing ran on the board; all
of it was made from the recordings, synthetic fixtures in their documented shapes, and the
running server (`--machine simulated --dev`, port 8305, settings in my scratch folder).

## 1. What was built

| Part | Where | What |
|---|---|---|
| Catalogue of name lists | `jobs/blocklist/catalogue.rs` (`List`, `Kind`, `CATALOGUE`) | Eight lists as data: keeper, address, host, download file, format, what a name blocks, usual size (names and KiB, checked 2026-12-01) and licence. Kinds: ads and trackers, phishing and malware, scams, adult, gambling, encrypted DNS servers. None is on by default. |
| Fetch declared word for word | `dnsmasq_hosts.rs` `fetch!` | One macro line per list writes its whole `curl` allowance (fixed options, caps, its own file, its own HTTPS address), so no other address can be fetched. A test proposes every list and checks its command is admitted. |
| Download checks | existing, kept | HTTPS only, size and time caps, a staging file nothing reads, strict line reading (refused lines counted), last good copy kept, the allow list and the router's needs never written. |
| Every home network, guests included | existing (shared dnsmasq folder), now said on the Shield card | NetworkManager gives every shared network's dnsmasq the same folder. |
| Exempt devices | `Settings::exempt`, `exempt_server`; `dnsmasq_hosts.rs` `EXEMPT_TABLE`, `exempt_text`, `exempt_steps`, `exempt_problems` | `table inet wick_blocklist` (A22): an exempt device's (MAC) questions **to the router itself** (`fib daddr type local`, UDP/TCP 53, IPv4) are `dnat`ed to the owner's server. Disjoint from forced DNS (`type != local`). High impact; checked with `nft -c -f`. Not reloaded at boot yet (see Needs): until the next Apply the device gets the lists, the safe side, and the page says so. |
| Forced DNS and the DoH limit | Shield card | Reads whether name lookup's table runs from the running rules (never its settings, A23), links to it, and says plainly what no rule can catch (DoH on 443; the DoH list and Firefox's canary help). |
| Counting what was turned away | `programs/dnsmasq_log.rs`; `Settings::count_turned_away`, `top_names`; `QUERY_LINES` | dnsmasq keeps no tally, so counting needs `log-queries` (the wildcard drop-in carries it; turning it on restarts the home network). **Off by default, with a privacy note** on the field, the step's notice and the Shield. The reader counts only the blocklist's own answers (`<hosts file> name is ...`, `config name is NXDOMAIN` under a wildcard name), skips every `query ... from <device>` line, and keeps names only when the owner asked for the top ten. |
| List ages | `programs/stat.rs` (`modified`, `parse_modified`, `seconds_since_1970`, `age_words`) | `stat --format=%Y <download>` and `date -u`; not known when either cannot be read. |
| Memory (research RQ-H4) | `MOST_LIST_TEXT` (2048 KiB), `check_text_held`, `forget_unchosen`, `read_list`, `already_plain`, `within`, `needed_names` | See section 5. |
| The Shield card | `blocklist/mod.rs` `shield_card` (anchor `shield`) | On / off / chosen but not in use yet / not known (from the machine, never the settings alone); what is on, by kind; last fetched; what it costs (bytes, downloads, the site learns the router's address, wildcard restarts, counting's privacy); top names; forced DNS; the gatekeeper's presets and known lists read from its running rules. Its numbers are the metrics grid. |
| Metrics | `blocklist::metrics`, `gatekeeper::metrics`, `name_lookup::metrics` (`Job::metrics`) | Blocklist: `names_blocked`, `lists_in_use`, `turned_away_today`, `blocklist_bytes`, `allowed_names`, `exempt_devices`, `list_age_<id>`. Gatekeeper: `addresses_turned_away`, `presets_on`, `set_size_<list>`, `list_age_<list>`, `preset_drops_<id>` (nft counters). Name lookup: `forced_dns`, `encrypted_upstream`, `dnssec`, `networks_answered`, `servers_asked`, `local_names`. Everything unread is `Unknown` with the reason. No new job, so `registry::AREAS` is unchanged. |
| Known-bad address lists | `jobs/gatekeeper/known.rs` (`KnownList`, `KNOWN`, `KnownChoice`) | Spamhaus DROP and DROPv6, one switch each. A chosen list becomes a feed under its own name (the same pipeline), is turned away both ways (and from the router's own `output`), its name is reserved, and a fetch sooner than its keeper allows is refused. `read_download` now also takes `;` comments. |
| Hardening presets | `jobs/gatekeeper/presets.rs` (`Preset`, `PresetRule`, `PRESETS`, `matches`, `closes_from_the_uplink`, `turned_away`) | Six presets as data in the gatekeeper's own table. Every rule has a `counter` and a `preset <id>:` comment. Out rules: `forward`, after replies, shields and the owner's rules, before door forwarding and the zones; `reject with icmpx admin-prohibited`. In rules: `input` after the admin doors and shields and before any door, and `forward` before door forwarding; dropped. `check_doors` refuses a door a preset drops; `router_takes` (the lock-out model) knows it. |
| Gatekeeper page | `presets_card` (anchor `presets`), `rules::lists_card` (anchor `known-lists`) | Each preset: on/off, why, what might break, risk badge, references, packets turned away. Known lists with size, age, terms. The always-on bogon/BCP 38 shields are named as shields, not switches. |
| Name lookup | `Seen::rules_read`, `metrics`, a link from the forced-DNS card to the Shield | |
| Docs | `docs/manual/{blocklist,gatekeeper,name-lookup}.md` | Catalogue with licences and sources, lists left out and why, presets with references, the chain order, metrics tables, every option's default (the explained-concepts bar). `CHANGED_BY_OTHERS_NOW` is now empty; `docs/engineering/concepts.md` regenerated by the test. |

## 2. The catalogue (checked 2026-12-01)

Name lists (Blocklist), fetched only on the owner's plan, never bundled:

| List | Blocks | Keeper | Format | Usual size | Licence (source) |
|---|---|---|---|---|---|
| StevenBlack unified hosts | ads, some malware | Steven Black | hosts | 80,616 names, 2,403 KiB | MIT; merged sources keep their own terms, some non-commercial (repo README) |
| OISD small | ads | Stephan van Ruth | wildcard | 63,734, 1,220 KiB | GPL-3.0 (list header links LICENSE) |
| Hagezi Light | ads, trackers | HaGeZi | wildcard | 80,907, ~1,600 KiB | GPL-3.0 (repo LICENSE) |
| Phishing Army | phishing | phishing.army | plain, exact | 146,966, 3,123 KiB | free for people and organisations, no added restriction ("Usage & licensing"); upstream terms may differ for commercial use |
| Hagezi Fake | scams, fake shops | HaGeZi | wildcard | 10,717, 184 KiB | GPL-3.0 |
| OISD NSFW small | adult | Stephan van Ruth | wildcard | 17,343, 243 KiB | GPL-3.0 |
| Hagezi Gambling mini | gambling | HaGeZi | wildcard | 54,164, 931 KiB | GPL-3.0 |
| Hagezi DoH | encrypted DNS servers | HaGeZi | wildcard | 3,609, ~70 KiB | GPL-3.0 |

Address lists (Gatekeeper): Spamhaus DROP (1,756 networks, 46 KiB) and DROPv6 (90, 3 KiB):
free for everyone with credit, keep the copyright line, at most once a day and never twice
within an hour (Spamhaus's DROP page and FAQ).

Left out, with why (in the manuals too): abuse.ch URLhaus, ThreatFox and Feodo (downloads now
need a personal Auth-Key; Feodo was empty that day); Hagezi NRD lists (2.4 to 2.9 million names
each: **no newly-registered-domain source fits the board**, so the brief's "if a reputable source
permits" is answered no for now); Hagezi TIF (170,887 in "mini"); Hagezi NSFW full (103,788);
adblock-syntax lists (EasyList, AdGuard); FireHOL level 1 (holds 10.0.0.0/8, which the
lock-out protection refuses); DShield (not one network per line; non-commercial); Emerging
Threats compromised IPs (no licence stated for the list).

## 3. The presets

| Preset | Rules | Risk | References |
|---|---|---|---|
| Windows file sharing stays at home | out: TCP 139, 445; UDP 137, 138 | low | CISA TA17-132A; Microsoft Learn "Secure SMB traffic in Windows Server"; RFC 1001/1002 |
| No telnet logins to the internet | out: TCP 23, 2323 | low | RFC 854; US-CERT TA16-288A (Mirai); CIS Controls v8 4.8 |
| Devices do not send mail straight out | out: TCP 25 (an owner's rule can let one device through) | medium | RFC 6409, RFC 8314; M3AAWG port 25 for residential space |
| Nobody on the internet answers "who is there?" | in: UDP 1900, 5350, 5351, 5353, 5355; TCP 2869 | low | US-CERT TA14-017A; CERT/CC VU#339275 (CallStranger); RFC 6886, 6887, 6762, 4795 |
| Devices ask only the router for names | out: TCP/UDP 53, 853; IPv4 lets a question first asked of the router pass (`ct original ip daddr != <router>`) | high | RFC 7858, RFC 9250; CIS Controls v8 9.2 |
| No IPv6 tunnels around the gate | out: IP protocol 41 (IPv4), UDP 3544 | medium | RFC 7123, RFC 4380, RFC 3056 |

"Refuse traffic from bogon/reserved ranges on the uplink" was already a standing shield (RFC
6890, RFC 6092 REC-3, BCP 38), always on; offering it as a switch could only weaken the router,
so the page lists it as "always on, not a preset". Inbound SSDP/UPnP from the uplink was already
refused by the uplink's default; the preset drops it first and silently, before any opened door.
Every preset is high impact (the gatekeeper's table changes) and waits for Keep.

## 4. Tests (all from fixtures or synthetic text; none on the board)

- Blocklist: `every_catalogue_lists_download_is_declared_word_for_word`, `counting_reads_todays_lines_and_shows_the_top_names_only_when_asked`, `turning_counting_on_writes_the_diary_switch_and_restarts_the_home_network_with_a_privacy_notice`, `an_exempt_device_skips_the_blocklist_through_this_jobs_own_table`, `with_no_device_listed_the_table_is_removed_and_without_the_rules_nothing_is_planned`, `the_shields_beside_the_blocklist_are_read_from_the_running_rules_only`, `turning_a_list_off_removes_its_download_so_it_is_not_read_again`, `the_chosen_lists_text_must_fit_what_wickd_may_hold`, `the_fast_name_check_never_takes_what_domain_name_would_write_otherwise`, `an_exempt_device_needs_a_server_that_can_answer`, `top_names_need_counting_on`, `with_counting_off_the_count_is_not_known_and_says_why_never_zero`, `a_chosen_lists_age_comes_from_its_file_and_the_clock`, `the_shield_says_on_only_when_names_are_blocked_and_never_guesses`, catalogue tests; one ignored measurement (`memory_with_lists_of_their_usual_size`).
- Readers: `programs::dnsmasq_log` (only the blocklist's answers count, no device kept, label boundaries), `programs::stat` (Unix time, one number, ages).
- Gatekeeper: `every_preset_rule_sits_after_the_admin_doors_and_replies_and_before_doors_and_zones` (positions in `input` and `forward`, 12 rules, every one counted, the base chains, hooks, priorities and policies unchanged), `with_every_preset_on_the_lock_out_check_still_keeps_the_owner_in` (the phone on br-wick and SSH over Tailscale stay in; the admin-door rule unchanged; taking the tunnel out is still refused), `a_door_a_preset_drops_is_a_problem_and_the_lock_out_model_knows_it`, `an_owners_rule_comes_before_the_presets_so_one_device_can_still_send_mail`, `a_known_list_is_fetched_by_its_own_plan_then_turned_away_both_ways_and_counted`, `a_known_list_is_never_fetched_again_within_the_hour_its_keeper_asks`, `an_owners_list_cannot_take_a_known_lists_name`, `what_each_preset_turned_away_comes_from_its_counters_and_is_not_known_without_root`, `the_page_shows_each_preset_with_why_what_breaks_and_its_risk`; presets and known-list unit tests (no preset names an admin door or the tunnel's door; hand-edited ids refused; Spamhaus lines read).
- Name lookup: `the_metrics_say_forced_dns_is_not_known_without_the_rules_and_never_off_by_guess`.

## 5. Memory (research RQ-H4)

Measured with `memory_with_lists_of_their_usual_size` (release build, macOS, synthetic names of
the lists' usual sizes, held as the server holds them: the look's answers kept, a copy for a page,
the page drawn, a plan made). RSS growth over the process before the look:

| Lists | List text | Before the fixes | After |
|---|---|---|---|
| none (the default) | 0 | +2.7 MB | +2.7 MB (the job's whole look on the board's recordings) |
| OISD small | 1.6 MB | +12.1 MB | +8.1 to +9.7 MB |
| StevenBlack | 2.9 MB | +19.8 MB | +14.0 MB |
| StevenBlack + Hagezi Light | 4.9 MB | +24.2 MB | +20.6 MB |

The running server (debug build, simulated, settings with three small lists chosen and nothing
downloaded) sat at 22.7 to 26.0 MB RSS; a debug build is not the board's number. The fixes: names
are kept as slices of the download (no string per name, no list per line, a non-allocating check
that `DomainName` backs), the router's needs are checked as text once, the hosts file is built
once per plan, a turned-off list's download is removed, and **Most list text held** (2048 KiB)
refuses choices over it before anything is downloaded (StevenBlack and Phishing Army need it
raised, knowingly). **This does not meet the 20 MB budget for big lists**: the text still sits in
the look's answers and the plan. The fix is S-1.

## 6. Decisions to propose

- **S-1. Lists by reference.** A look returns a download's count, size and hash (a bounded
  helper verb), never its text; the plan step is "build the blocklist from these files" run by
  the helper (a `wickd` verb streaming the downloads line by line through `read_list`'s rules,
  the allow list and the router's needs, writing the hosts file and drop-in), so no list text is
  ever in wickd's memory, a look answer or the undo record. `read_list`, `within` and
  `already_plain` are ready to run on a line iterator.
- **S-2. Boot reloads the exemption table.** `AtRestart::FirewallTable` for the blocklist
  (one file load; no request repeats).
- **S-3. Presets stay in the gatekeeper's table, not a new job.** One table per job (A22) and
  the lock-out check live there; so no new area.
- **S-4. Counting stays opt-in** (dnsmasq has no other counter); a dnsmasq built with metrics
  over its control socket would let it be on by default without a diary.

## 7. Needs from others

- **server (`boot.rs`, `requests_are_never_kept_so_boot_cannot_repeat_them`):** S-2 needs the
  blocklist allowed in what boot puts back (a table reload repeats no request).
- **core + helper:** S-1.
- **`programs/dnsmasq_conf.rs` owner:** add `("log-queries", Kind::Switch)` to `KNOWN` so the
  checker covers the counting drop-in.
- **ux:** at 390 px the blocklist page is wider than the screen (the dev banner is cut too, so it
  is page-wide): the same `main` grid track the wifi member measured (`minmax(0, 1fr)`).
- **board checks:** dnsmasq 2.90's `log-queries` line shapes and its journal identifier under
  NetworkManager (`-t dnsmasq`); nftables 1.0.9 takes `ct original ip daddr != { ... }`,
  `meta l4proto 41` and `dnat ip to` in an `inet` table; eight names per hosts line (as before).

## 8. Shared files, glossary, layouts

Additions only: `programs/mod.rs` (+2 modules), fixtures README (+1 row,
`journalctl-dnsmasq-today.txt`, synthetic), `GLOSSARY.md` (+6 rows: known address list, hardening
preset, the Shield, exempt device, counting, catalogue), `layouts/sidebar.json` (+4 items: Adblock ›
Shield, Adblock › Devices that skip it, Firewall › Hardening presets, Firewall › Known bad
address lists), `layouts/simple.json` (+2 items). As the lead asked: `CHANGED_BY_OTHERS_NOW`
emptied in `tests/every_concept_is_explained.rs`, and `docs/engineering/concepts.md` regenerated.

## 9. Gates and size

`scripts/check.sh` passed on `fb9a423` (after the merge of `dev/firmware`): rustc 1.100.0, fmt,
clippy `-D warnings`, tests (core 108, router 1,262 with one ignored measurement, the
explained-concepts test 5, server 249). The supply-chain step said "NOT CHECKED" (cargo-deny and
cargo-audit are not installed). The two `/tmp` tests the coordinator named did not fail.

Board binary (aarch64-unknown-linux-musl): 6,949,808 bytes at `af11ea6`; about 7,156,352 on
`dev/firmware` when merged (the wifi member's figure for the same code); **7,269,864 after**
(about +113 KB of mine), budget 8,000,000. No recording was added to the simulated machine.
