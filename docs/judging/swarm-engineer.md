# Swarm, engineer: the engineer's manual and the concept index

Member: engineer (worktree `wick-router-s2`, branch `dev/swarm-engineer`, from `dev/firmware`
at `af11ea6`). The owner's words for this part: "Complete documentation, a manual … Because
this is Rust, the concepts of ownership help in memory management. So the engineer would need
to understand the lifecycle and the working in complete … Also explain every concept present."

## 1. What was built

| File | What it is |
|---|---|
| `docs/engineering/README.md` | who the manual is for, the reading order, how it relates to `docs/manual/`, `docs/learn/`, `docs/lifecycle.md`, `docs/architecture.md`, `GLOSSARY.md`; a map of the parts (Mermaid) |
| `docs/engineering/working.md` | the whole working: who runs what on the board; start from `main` (`prepare`, listen early, `start_prepared`, `Lifecycle::begin`, TLS, the guard, the runtime); one request through the guard; one owner's change through look, choose, check, plan, apply, keep or undo; a handover; one agent's change through MCP (scope, autonomy, waiting for the owner); crash and panic recovery; the journal; the three background tasks; the boot runs. Every step names its function and file; four sequence diagrams |
| `docs/engineering/ownership.md` | the Rust ideas (ownership, moves, borrowing, `Clone`/`Copy`, `Drop`, `Send`/`Sync`, trait objects, `'static`) with code from this repository; the tree of owners from `serve_forever` down; a table of every important value (settings, `Seen`, `Answers`, `Plan`, `Proposal`, the pending record, the journal, the keeper, a request's data) with its owner, when it is made and freed, and who may change it; one change followed by its owners; where borrowing avoids copies and every clone with its reason and cost; every lock with what it guards, how long it is held and whether a command runs under it; lifetimes in the core traits; the memory budget measured (section 3 below); what a contributor must not do |
| `docs/engineering/concepts.md` | the concept index: the design in eight words; every core type; the router package's and the server's parts; the MCP tools; the routes; metrics; pages as data and the theme; then two parts **made from the code**: every shared parameter (34) and every job with its ways and every option (28 jobs, 40 ways, 247 options) |
| `packages/router/tests/every_concept_is_explained.rs` | the documentation completeness test (section 2) |
| `docs/manual/*.md` (24 chapters) | every option states its default (52 were missing), every number its unit and range (3 ranges were missing), a `## What this job measures` section in each, and 66 source entries now name the section each claim leans on, each checked against the document (fetched RFC text, man pages, project pages); the entries left as they were are listed in section 5 |
| `docs/manual/00-how-to-read.md` | the chapter layout with "What this job measures" and every option's default; the word metric |
| `docs/writing-a-job.md` | new section 9.4, metrics (`Job::metrics`, `Metric`, `Reading`, never a zero for not known); the chapter order and the default rule; drift fixed: two layout tests it named were merged into `the_built_in_layouts_have_no_mistakes`; the address pool's `ABOUT` example lists its four parameters; a pointer to the engineer's manual |
| `docs/lifecycle.md` | drift fixed: the agent's autonomy is `wickd.json`'s `mcp_autonomy` (`low` by default, or `none`), not a token's; the third doc test and `WICK_WRITE_DOCS`; a pointer to the engineer's manual |
| `CONTRIBUTING.md` | the engineer's manual in the reading order; the concept index test; drift fixed: the dependencies each crate really adds (qrcode and libc in the router package; libc, pem and actix-tls in the server) |
| `GLOSSARY.md` | rows added (add-only): **metric**, **reading**, **concept index** |

## 2. The test: `every_concept_is_explained`

`packages/router/tests/every_concept_is_explained.rs`, five tests, run by `cargo test --workspace`:

| Test | Fails when |
|---|---|
| `the_concepts_index_matches_the_code` | the two made parts of `docs/engineering/concepts.md` differ from what the code makes: the jobs part from `registry::built` (each way loaded in turn through its settings file, so every way's own options and parameters are listed, not only the way in use; the job's own fields from a copy on which no way can run), the shared parameters part from every `Parameter { ... }` declared outside the jobs and outside tests. It prints what to paste; `WICK_WRITE_DOCS=1 cargo test -p wick-router --test every_concept_is_explained` writes it |
| `every_job_way_and_option_is_explained` | a built job has no chapter; a way has no heading in it; an option (the job's and every way's) has no `### <label>` heading, or under it less than one sentence, or no stated default (word "default" plus the value: a number, `on`/`off`, a choice's value or label, a non-empty text), or, for a number, its unit or either end of its range |
| `every_chapter_says_what_its_job_measures` | a chapter has no `## What this job measures` section |
| `the_exceptions_name_real_jobs` | the exception list names a job that does not exist |
| `every_function_the_engineering_manual_names_is_in_the_code` | a `Type::function`, `module::function` or `Type::field` in `docs/engineering/*.md` (inline code, outside code blocks) is not a `fn` or field of that type or module; at least 60 must be found. Owners from other crates (`web`, `Arc`, `Mutex`, ...) are listed and skipped |

The four chapters other members change this round (`wireless-network`, `blocklist`,
`gatekeeper`, `name-lookup`) are in `CHANGED_BY_OTHERS_NOW`, a list that can only shrink
(section 6).

**Coverage (2026-12-01):** 28 of 28 jobs, 40 of 40 ways, 247 of 247 options (84 numbers; 33
owned by a way) and 34 of 34 shared parameters have a row in the index with the code's own
help text. In the 24 chapters this member keeps: every way has a heading, every option a
heading with a sentence and its default, every number its unit and range, every chapter its
metrics section. The engineering pages name 217 distinct functions and fields of this
repository (390 mentions); every one is real.

## 3. Memory, measured

Mac (macOS 27.2, arm64), release build of this branch (`opt-level = "z"`, stripped),
`--machine simulated --dev`, observe mode, one worker, 127.0.0.1:8302, settings in this
member's scratch folder. RSS by `ps -o rss=`; live heap by `heap`; footprint (dirty memory)
by `vmmap -summary`; the most over a run by `/usr/bin/time -l`.

| Moment | RSS | Live heap | Footprint |
|---|---|---|---|
| first start, every job adopted in the background, idle | 13.1 MB | | |
| start with settings, idle | 7.3 MB | 0.54 MB | 3.2 MB |
| after every page once (overview, lifecycle, guide, graphs, API, three layouts, 28 job pages, their guides and API) | 16.3 MB | 6.25 MB | 11.3 MB |
| after 10 more rounds of every job page | 18.6 MB | 6.25 MB (unchanged) | 13.5 MB |
| after an MCP look of every job | 18.8 MB | 6.25 MB | 13.7 MB |
| after 31 MCP proposals | 18.9 MB | 6.42 MB | 13.8 MB |
| most over the run | 19.4 MB | | 14.5 MB |

No growth per request (the live heap is the same to 16 bytes after ten rounds). RSS on this
Mac counts about 10 MB of code pages and the allocator's retained free pages; the board's
Linux numbers will differ (round 2: 10.5 MB after start, 13.9 MB after every page).

The biggest holders of the 6.25 MB live heap, from a symbolised build run with
`MallocStackLogging=1` and `malloc_history -allBySize`:

| Holder | Live | Share |
|---|---|---|
| nftables rulesets parsed into `serde_json::Value` (`programs::nft::parse_ruleset`, `Rule::expr: Vec<Value>`), one copy in the `Seen` of every job whose look reads the ruleset (10 job files call it) | 3.8 MB | 59 % |
| the look cache (`Lifecycle::looked`) | 0.87 MB | 14 % |
| other JSON (settings files, `ip -j`) | 0.67 MB | 10 % |
| actix and tokio | 0.16 MB | 3 % |

A 15.9 KB ruleset becomes about 0.75 MB per parse: one 640-byte `BTreeMap<String, Value>` node
per JSON object.

Not in these numbers (the runs used `--dev`, which has no login and no token): every password
check and every MCP or API request with a bearer token runs one Argon2id verify (19 MiB for a
moment, one at a time behind `Guard::hashing`), so an agent's request costs a 19 MiB peak each
time. It is bounded (one hash at a time, `mcp_calls_per_minute`), but it is the largest
short-lived cost wickd has; a short-lived cache of verified tokens would remove it, at a cost
the security owner should weigh (not proposed here).

## 4. Decisions to propose (not written into `docs/architecture.md`)

- **P-E1. Keep only typed fields of the ruleset.** `programs/nft.rs` keeps each rule's
  statements as `serde_json::Value`; parse them into the few typed fields jobs compare (or
  keep the rule's text), and drop the tree. Expected: about 3.8 MB less live heap after every
  page, more on a board with many rules. Owner of the file: whoever owns `programs/nft.rs` (a
  shared program reader).
- **P-E2. Share cached answers.** `Lifecycle::look` returns `cached.answers.clone()` on every
  page view; `Cached::answers: Arc<Answers>` makes it a counter increment.
- **P-E3. Build one concept, not 28.** `Lifecycle::order_look` calls `registry::built()` and
  keeps one; a `registry::build(id)` would avoid 27 throw-away concepts per look.
- **P-E4. `Concept::metrics`.** `Job::metrics` exists, but `Concept` has no method that hands
  a job's metrics to the server, so the pages, MCP and the concept index cannot read them. Add
  it with the first job that reports a metric, and let `jobs_part()` in the test list each
  job's metric keys and units.
- **P-E5. A documentation gate for every chapter.** When the four chapters in
  `CHANGED_BY_OTHERS_NOW` meet the bar, empty the list; from then on every chapter is held to
  it.

## 5. Sources left without a section

The chapter agents checked every section they added against the document. Left unchanged,
because the source has no sections to name, is paywalled, or the entry already names its item:
uplink, IEEE 802.1Q (paywalled); uplink and tunnel, CVE-2024-3661 (one record); tunnel,
ISO/IEC 18004 (paywalled); system, the IANA Time Zone Database page; traffic shaping,
bufferbloat.net's CoDel page; devices, the AMD Magic Packet paper; access rules, netfilter bug
1737; door forwarding, CVE-2020-12695. The mwan3track and watchcat links point at `master`;
the entries now name the function and options each claim relies on.

## 6. Needs from others

- **wifi** (`wireless-network.md`), **shield** (`blocklist.md`, `gatekeeper.md`), and whoever
  owns `name-lookup.md`: bring your chapters to the bar the test checks (every way heading,
  every option's heading with its default, each number's unit and range, a
  `## What this job measures` section), then remove your job from `CHANGED_BY_OTHERS_NOW` in
  `packages/router/tests/every_concept_is_explained.rs`. Run
  `cargo test -p wick-router --test every_concept_is_explained every_job_way` with your job
  taken out of the list to see your gaps. After adding options, ways or parameters, run
  `WICK_WRITE_DOCS=1 cargo test -p wick-router --test every_concept_is_explained` and commit
  the index's diff.
- **ui** (metrics): add `Concept::metrics` (P-E4); list each job's metrics in its chapter's
  "What this job measures" section (key, what it counts, unit, where it is read from).
- **learn**: link `docs/learn/` from `docs/engineering/README.md` once it is merged (the README
  names it and says it is not in this branch yet).
- **lead**: `CHANGELOG.md` line for the manual's new sections (not this member's file); a
  merge of `GLOSSARY.md` (three rows added after **tuning**).

## 7. Gates and size

`scripts/check.sh`, last run on the final commit: exit 0. The compiler (rustc 1.100.0),
formatting, lints (`-D warnings`), 1,484 tests passed (the five new ones included), the board
binary under its budget. Supply chain: NOT CHECKED (cargo-deny and cargo-audit are not
installed on this Mac; the script says so; no dependency changed).

Board binary (`aarch64-unknown-linux-musl`, release): **6,949,808 bytes before** (`af11ea6`),
**6,974,448 bytes after** (+24,640 bytes, +0.35 %), budget 8,000,000. The growth is the manual
chapters' new text (`include_str!`), `00-how-to-read.md` and `GLOSSARY.md` (both built in for
the Guide); the engineering pages and the test are not in the binary.

While the gates ran, no test failed; the two tests the lead named as known to clash across
worktrees (`it_tells_an_owner_only_file_from_one_everyone_may_read`,
`the_helper_reads_and_writes_only_through_links_root_made`) passed.
