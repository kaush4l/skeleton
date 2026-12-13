//! The structure test: "no spaghetti" as numbers the gate holds (F-85; the
//! second architect's record, section 3; proposed as P-29).
//!
//! The owner's bar: "no spaghetti code and it follows code principles of
//! instructions to relate the concept with the lifecycle". The rule, in one
//! sentence: a job's code is laid out in the order of the lifecycle
//! (declare, look, choose, check, plan, show), one function does one step,
//! and each layer calls only the layer below it; only the machine touches
//! the computer and only the applier runs a plan.
//!
//! This file reads every Rust file of core, the router package and wickd,
//! with the standard library only: it blanks comments and the insides of
//! strings, then counts lines, braces and words. It is not a parser, so a
//! macro's body or a `pub use` can hide a use from it; what it counts, it
//! counts the same way every time. It holds nine numbers to [`LIMITS`].
//! What is over a limit today is a row of [`KNOWN`], with the ticket that
//! will remove it. The gate fails in four ways:
//!
//! 1. something new is over a limit;
//! 2. a known row's number grew;
//! 3. a known row is no longer over its limit and is still listed. A fix
//!    deletes its row, so the list can only shrink;
//! 4. a known row's number is above the code's number. A row says the number
//!    as it is, so the next growth cannot hide in the slack: a fall lowers
//!    the row in the same change.
//!
//! Each failure names the file and line, says the rule in one sentence and
//! says what to do. `WICK_PRINT_STRUCTURE=1 cargo test -p wickd structure`
//! prints every number that is over its limit, as rows to compare with
//! [`KNOWN`].
//!
//! Why here: wickd is the one crate that sees all three, and `places.rs`,
//! whose tests already read the three crates' sources from
//! `CARGO_MANIFEST_DIR/..`, makes its job-by-step table with this reader.
//! The whole file is test code (`#[cfg(test)] mod structure;` in `main.rs`),
//! so it is not in the binary and it does not measure itself in the gate;
//! a test of its own holds it to the same limits.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::path::Path;

// ---------------------------------------------------------------- the limits

/// 1. The most lines a function may have.
pub const LONGEST_FUNCTION: usize = 100;
/// 2. The most lines a file may have outside its tests.
pub const LONGEST_FILE: usize = 1500;
/// 3. The deepest nesting inside a function, in levels of four spaces.
pub const DEEPEST_NESTING: usize = 6;
/// 4. How many modules of one crate may use each other in a circle.
pub const MODULES_IN_A_CIRCLE: usize = 0;
/// 5. How many lifecycle steps one function in a job may hold.
pub const STEPS_IN_A_FUNCTION: usize = 1;
/// 6. The most lines, in all the code outside tests, that sit in a block of
///    [`BLOCK_LINES`] lines or more written twice; and the longest such block.
pub const LINES_WRITTEN_TWICE: usize = 500;
pub const LONGEST_COPY: usize = 20;
/// The shortest block that counts as written twice.
pub const BLOCK_LINES: usize = 8;
/// 7. How many methods of a way's `impl Way` must move to follow the trait's order.
pub const WAY_METHODS_OUT_OF_ORDER: usize = 0;
/// 8. How many lines of a file may name a layer above its own.
pub const LINES_ACROSS_A_LAYER: usize = 0;
/// 9. How many lines of a server or router-package file may hand a command
///    to the machine or start a program themselves, outside the files listed
///    for it with why; and how many of the lifecycle's verbs one server
///    function outside it may call.
pub const COMMANDS_RUN_OUTSIDE_THE_APPLIER: usize = 0;
pub const LIFECYCLE_VERBS_IN_ONE_FUNCTION: usize = 1;

/// What each number is about. The order is the order of [`LIMITS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    FunctionLength,
    FileLength,
    Nesting,
    Circle,
    TwoSteps,
    WrittenTwice,
    LongCopy,
    WayOrder,
    LayerCrossing,
    RunsACommand,
    DrivesTheLifecycle,
}

/// One limit: the number, the rule's sentence, and what to do when over it.
pub struct Limit {
    pub rule: Rule,
    pub most: usize,
    pub unit: &'static str,
    pub says: &'static str,
    pub to_do: &'static str,
}

const COPY_TO_DO: &str = "move the block to the layer below both copies and call it from each.";

/// The nine numbers (6 and 9 have two parts each), each with its rule.
pub const LIMITS: &[Limit] = &[
    Limit {
        rule: Rule::FunctionLength,
        most: LONGEST_FUNCTION,
        unit: "lines",
        says: "a function does one step, short enough to read at once.",
        to_do: "split it by step first, then by section of the form or card of the page, each part named for what it does.",
    },
    Limit {
        rule: Rule::FileLength,
        most: LONGEST_FILE,
        unit: "lines outside its tests",
        says: "a file holds one idea a reader can keep in mind.",
        to_do: "move a whole part (a card, a section of the form, a family of helpers) into a file of its own beside it.",
    },
    Limit {
        rule: Rule::Nesting,
        most: DEEPEST_NESTING,
        unit: "levels",
        says: "code nested this deep hides where it goes.",
        to_do: "return early, or give the inner part a function of its own.",
    },
    Limit {
        rule: Rule::Circle,
        most: MODULES_IN_A_CIRCLE,
        unit: "modules in a circle",
        says: "each layer names only the layers below it, so the modules of a crate never use each other in a circle.",
        to_do: "move what both sides use below both, or hand it in as an argument; the uses inside the circle are listed.",
    },
    Limit {
        rule: Rule::TwoSteps,
        most: STEPS_IN_A_FUNCTION,
        unit: "steps",
        says: "one function, one step of the lifecycle: look, choose, check, plan or show.",
        to_do: "split it where the step changes (one function builds the fields, another draws them).",
    },
    Limit {
        rule: Rule::WrittenTwice,
        most: LINES_WRITTEN_TWICE,
        unit: "lines in blocks written twice",
        says: "nothing is written twice: a fix made in one copy is missed in the other.",
        to_do: COPY_TO_DO,
    },
    Limit {
        rule: Rule::LongCopy,
        most: LONGEST_COPY,
        unit: "lines",
        says: "no long block is written twice: a fix made in one copy is missed in the other.",
        to_do: COPY_TO_DO,
    },
    Limit {
        rule: Rule::WayOrder,
        most: WAY_METHODS_OUT_OF_ORDER,
        unit: "methods to move",
        says: "a way's file follows core's trait Way, which is the lifecycle's order, so every way reads alike.",
        to_do: "move the methods into the trait's order (read from `trait Way` in core/src/job.rs).",
    },
    Limit {
        rule: Rule::LayerCrossing,
        most: LINES_ACROSS_A_LAYER,
        unit: "lines",
        says: "each layer names only the layers below it, and only the machine touches the computer.",
        to_do: "ask for what is needed as an argument (a look's answer, the time from the machine), or move the code to its layer.",
    },
    Limit {
        rule: Rule::RunsACommand,
        most: COMMANDS_RUN_OUTSIDE_THE_APPLIER,
        unit: "lines",
        says: "only the applier hands commands to the machine and only the machine starts a program (and the few files listed with why: the root helper, the installer, the password prompt), so every change is a plan.",
        to_do: "make it a step of a plan the lifecycle runs, or a look, and the machine starts the program.",
    },
    Limit {
        rule: Rule::DrivesTheLifecycle,
        most: LIFECYCLE_VERBS_IN_ONE_FUNCTION,
        unit: "of look, propose, apply, keep, undo",
        says: "the lifecycle is driven from inside server/src/lifecycle.rs, not stepped through from outside.",
        to_do: "call one function of the lifecycle that does them together.",
    },
];

impl Rule {
    pub fn limit(self) -> &'static Limit {
        &LIMITS[self as usize]
    }
}

// ---------------------------------------------------------------- what is known

/// One exception the gate knows about: today's number, and the ticket that
/// will remove it. The key is the rule, the file and the name.
pub struct Known {
    pub rule: Rule,
    pub file: &'static str,
    pub name: &'static str,
    pub number: usize,
    pub ticket: &'static str,
}

const fn known(rule: Rule, file: &'static str, name: &'static str, number: usize, ticket: &'static str) -> Known {
    Known { rule, file, name, number, ticket }
}

use Rule::*;

/// Where the jobs live.
pub const JOBS: &str = "packages/router/src/jobs/";
/// A layer crossing's name: what the line does.
const JOB_IO: &str = "a job does input or output";
const JOB_CLOCK: &str = "a job reads a clock";
const JOB_MACHINE: &str = "a job names the machine or the applier";
const JOB_REGISTRY: &str = "a job names the registry";
const JOB_JOB: &str = "a job names another job";
const CORE_IO: &str = "core does input or output";
const CORE_CLOCK: &str = "core reads a clock";
const PROGRAM_IO: &str = "a program's file does input or output";
const PROGRAM_JOB: &str = "a program's file names a job";
const PROGRAM_ABOVE: &str = "a program's file names a module above programs";
const SHARED_JOB: &str = "a shared module names a job";
const SERVER_JOB: &str = "the server names a job's own module";
const RUNS: &str = "runs a command itself";
const CIRCLE: &str = "modules in a circle";
const TWICE: &str = "lines in blocks written twice";

/// Every exception, measured at `dev/b2-structure` (`2150066`, then with
/// `dev/firmware` at `eb716bf` merged in); a row must equal the code's number
/// (the gate's fourth failure), so each fall lowers it. A row
/// goes when its ticket is done; a new row needs a ticket and a reason.
#[rustfmt::skip]
pub const KNOWN: &[Known] = &[
    // 1. Functions over 100 lines.
    known(FunctionLength, "packages/router/src/jobs/gatekeeper/mod.rs", "fields", 205, "ARCH-15"),
    known(FunctionLength, "packages/router/src/jobs/admin_access/mod.rs", "account_page", 128, "ARCH-15"),
    known(FunctionLength, "packages/router/src/jobs/wireless_network/mod.rs", "fields", 147, "ARCH-15"),
    known(FunctionLength, "packages/router/src/jobs/blocklist/mod.rs", "fields", 127, "ARCH-15"),
    known(FunctionLength, "server/src/html.rs", "field", 121, "ARCH-15"),
    known(FunctionLength, "packages/router/src/jobs/gatekeeper/nftables.rs", "forward", 112, "ARCH-15"),
    known(FunctionLength, "server/src/main.rs", "serve_forever", 120, "ARCH-15"),
    known(FunctionLength, "packages/router/src/jobs/load_balancing/route_metric.rs", "see", 107, "ARCH-15"),
    known(FunctionLength, "packages/router/src/jobs/gatekeeper/rules.rs", "check_lists", 110, "ARCH-15"),
    known(FunctionLength, "packages/router/src/jobs/load_balancing/mod.rs", "page", 102, "ARCH-15"),
    // 2. Files over 1,500 lines outside their tests.
    known(FileLength, "packages/router/src/jobs/wireless_network/mod.rs", "the file", 1905, "ARCH-15"),
    known(FileLength, "server/src/pages.rs", "the file", 1854, "ARCH-15"),
    known(FileLength, "packages/router/src/jobs/gatekeeper/mod.rs", "the file", 1763, "ARCH-15"),
    // 3. Functions nested deeper than 6 levels.
    known(Nesting, "packages/router/src/jobs/tunnel/wireguard_nm.rs", "read_file", 8, "ARCH-15"),
    known(Nesting, "packages/router/src/jobs/gatekeeper/mod.rs", "log_card", 7, "ARCH-15"),
    known(Nesting, "server/src/schedule.rs", "tick", 7, "ARCH-15"),
    known(Nesting, "packages/router/src/jobs/board/mod.rs", "temperatures_card", 7, "ARCH-15"),
    known(Nesting, "packages/router/src/jobs/backup/mod.rs", "kept_card", 7, "ARCH-15"),
    known(Nesting, "packages/router/src/jobs/time_server/chrony.rs", "see", 7, "ARCH-15"),
    known(Nesting, "core/src/node.rs", "sections", 7, "ARCH-15"),
    // 4. Modules in a circle, per crate.
    known(Circle, "server/src", CIRCLE, 5, "ARCH-13"),
    // 5. A function in a job that does two steps.
    known(TwoSteps, "packages/router/src/jobs/admin_access/mod.rs", "account_page", 2, "ARCH-15"),
    // 7. Ways whose methods are out of the trait's order.
    known(WayOrder, "packages/router/src/jobs/address_pool/dnsmasq.rs", "impl Way", 2, "ARCH-18"),
    known(WayOrder, "packages/router/src/jobs/address_pool/nm_shared.rs", "impl Way", 1, "ARCH-18"),
    known(WayOrder, "packages/router/src/jobs/address_sharing/nm_shared.rs", "impl Way", 1, "ARCH-18"),
    known(WayOrder, "packages/router/src/jobs/address_sharing/wick_table.rs", "impl Way", 1, "ARCH-18"),
    known(WayOrder, "packages/router/src/jobs/admin_access/wickd.rs", "impl Way", 1, "ARCH-18"),
    known(WayOrder, "packages/router/src/jobs/tunnel/tailscale.rs", "impl Way", 1, "ARCH-18"),
    known(WayOrder, "packages/router/src/jobs/usage/nft_counters.rs", "impl Way", 1, "ARCH-18"),
    known(WayOrder, "packages/router/src/jobs/wireless_network/hostapd.rs", "impl Way", 1, "ARCH-18"),
    // 8. Lines that name a layer above their own.
    known(LayerCrossing, "packages/router/src/jobs/health_checks/mod.rs", JOB_CLOCK, 1, "none yet: counted by F-85, for the architect"),
    known(LayerCrossing, "packages/router/src/jobs/backup/mod.rs", JOB_MACHINE, 1, "pinned: one constant, the settings folder"),
    known(LayerCrossing, "packages/router/src/jobs/backup/mod.rs", JOB_REGISTRY, 3, "pinned: O26"),
    known(LayerCrossing, "packages/router/src/jobs/schedules/mod.rs", JOB_REGISTRY, 2, "pinned: O26"),
    known(LayerCrossing, "packages/router/src/jobs/software/mod.rs", JOB_REGISTRY, 1, "pinned: O26"),
    known(LayerCrossing, "packages/router/src/programs/wickd.rs", PROGRAM_IO, 3, "allowed: A91"),
    known(LayerCrossing, "packages/router/src/programs/wickd.rs", PROGRAM_ABOVE, 1, "allowed: A91"),
    known(LayerCrossing, "packages/router/src/monitoring.rs", SHARED_JOB, 5, "ARCH-2"),
    known(LayerCrossing, "server/src/account.rs", SERVER_JOB, 2, "ARCH-9"),
    known(LayerCrossing, "server/src/backups.rs", SERVER_JOB, 1, "ARCH-9"),
    known(LayerCrossing, "server/src/graphs.rs", SERVER_JOB, 1, "ARCH-9"),
    known(LayerCrossing, "server/src/health.rs", SERVER_JOB, 1, "ARCH-9"),
    known(LayerCrossing, "server/src/listen.rs", SERVER_JOB, 2, "ARCH-9"),
    known(LayerCrossing, "server/src/new_end.rs", SERVER_JOB, 1, "ARCH-9"),
    known(LayerCrossing, "server/src/pages.rs", SERVER_JOB, 1, "ARCH-9"),
    known(LayerCrossing, "server/src/schedule.rs", SERVER_JOB, 1, "ARCH-9"),
    // 9. The lifecycle driven from outside it.
    known(RunsACommand, "server/src/boot.rs", RUNS, 1, "ARCH-3"),
    known(DrivesTheLifecycle, "server/src/pages.rs", "act", 3, "ARCH-3"),
    known(DrivesTheLifecycle, "server/src/mcp.rs", "propose", 2, "ARCH-3"),
    known(DrivesTheLifecycle, "server/src/mcp.rs", "keep_or_undo", 2, "ARCH-3"),
];

// ---------------------------------------------------------------- judging

/// One number over its limit, where it was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub file: String,
    /// 1-based; 0 for a finding about a whole crate.
    pub line: usize,
    pub name: String,
    pub number: usize,
    /// More to say in the message (the uses inside a circle, say).
    pub detail: String,
}

impl Known {
    fn matches(&self, finding: &Finding) -> bool {
        self.rule == finding.rule && self.file == finding.file && self.name == finding.name
    }
}

fn place(finding: &Finding) -> String {
    match finding.line {
        0 => finding.file.clone(),
        line => format!("{}:{line}", finding.file),
    }
}

fn over(finding: &Finding) -> String {
    let limit = finding.rule.limit();
    let detail = if finding.detail.is_empty() { String::new() } else { format!("\n    {}", finding.detail) };
    format!("{}: {}: {} {} (the most is {}).{detail}", place(finding), finding.name, finding.number, limit.unit, limit.most)
}

fn rule_and_remedy(rule: Rule) -> String {
    let limit = rule.limit();
    format!("\n    The rule: {}\n    What to do: {}", limit.says, limit.to_do)
}

/// The four ways to fail, each a message a builder can act on.
pub fn judge(found: &[Finding], known: &[Known]) -> Vec<String> {
    let mut failures = Vec::new();
    for finding in found {
        match known.iter().find(|row| row.matches(finding)) {
            None => failures.push(format!("NEW  {}{}", over(finding), rule_and_remedy(finding.rule))),
            Some(row) if finding.number > row.number => failures.push(format!(
                "GREW {}\n    KNOWN allows {} for now ({}); it may only fall.{}",
                over(finding),
                row.number,
                row.ticket,
                rule_and_remedy(finding.rule)
            )),
            Some(row) if finding.number < row.number => failures.push(format!(
                "STALE {}\n    KNOWN still allows {} ({}); the code is at {}. A row must say the number as it is, so it cannot grow back:\n    lower its number to {} in server/src/structure.rs.",
                over(finding),
                row.number,
                row.ticket,
                finding.number,
                finding.number
            )),
            Some(_) => {}
        }
    }
    for row in known.iter().filter(|row| !found.iter().any(|f| row.matches(f))) {
        failures.push(format!(
            "DONE {}: {} ({:?}, {}) is no longer over its limit of {}.\n    Delete its row from KNOWN in server/src/structure.rs, so it cannot grow back.",
            row.file,
            row.name,
            row.rule,
            row.ticket,
            row.rule.limit().most
        ));
    }
    failures
}

// ---------------------------------------------------------------- reading

/// One Rust file: its text, the same text with comments and string insides
/// blanked (so braces and words found in it are code), and which lines are
/// test code.
pub struct Source {
    pub path: String,
    pub text: String,
    pub code: String,
    newlines: Vec<usize>,
    test_ranges: Vec<(usize, usize)>,
    pub whole_test: bool,
}

impl Source {
    pub fn new(path: &str, text: String, whole_test: bool) -> Source {
        let code = blank(&text);
        let newlines = code.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i).collect();
        let mut source = Source { path: path.to_string(), text, code, newlines, test_ranges: Vec::new(), whole_test };
        source.test_ranges = test_ranges(&source);
        source
    }

    /// The 0-based line of a byte of `code`.
    pub fn line_of(&self, offset: usize) -> usize {
        self.newlines.partition_point(|&n| n < offset)
    }

    pub fn is_test(&self, line: usize) -> bool {
        self.whole_test || self.test_ranges.iter().any(|&(from, to)| from <= line && line <= to)
    }

    pub fn raw_lines(&self) -> Vec<&str> {
        self.text.split('\n').collect()
    }

    pub fn code_lines(&self) -> Vec<&str> {
        self.code.split('\n').collect()
    }

    /// Lines outside tests (the text split at each newline, as `wc -l` + 1).
    pub fn production_lines(&self) -> usize {
        (0..self.raw_lines().len()).filter(|&line| !self.is_test(line)).count()
    }
}

/// A part of the text to blank: `[from, keep_to)` stays, `[keep_to,
/// blank_to)` turns to spaces (newlines kept), `[blank_to, end)` stays.
struct Span {
    keep_to: usize,
    blank_to: usize,
    end: usize,
}

/// The text with every comment and the inside of every string and character
/// literal turned to spaces, keeping each newline where it was.
pub fn blank(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        let Some(span) = comment(&chars, at).or_else(|| string(&chars, at)).or_else(|| char_literal(&chars, at)) else {
            out.push(chars[at]);
            at += 1;
            continue;
        };
        out.extend(&chars[at..span.keep_to]);
        out.extend(chars[span.keep_to..span.blank_to].iter().map(|&c| if c == '\n' { '\n' } else { ' ' }));
        out.extend(&chars[span.blank_to..span.end]);
        at = span.end;
    }
    out
}

fn comment(chars: &[char], at: usize) -> Option<Span> {
    match (chars.get(at), chars.get(at + 1)) {
        (Some('/'), Some('/')) => {
            let end = (at..chars.len()).find(|&i| chars[i] == '\n').unwrap_or(chars.len());
            Some(Span { keep_to: at, blank_to: end, end })
        }
        (Some('/'), Some('*')) => {
            let (mut depth, mut i) = (1, at + 2);
            while i < chars.len() && depth > 0 {
                match (chars[i], chars.get(i + 1)) {
                    ('/', Some('*')) => (depth, i) = (depth + 1, i + 2),
                    ('*', Some('/')) => (depth, i) = (depth - 1, i + 2),
                    _ => i += 1,
                }
            }
            Some(Span { keep_to: at, blank_to: i, end: i })
        }
        _ => None,
    }
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// A string: `"…"`, `b"…"`, `r#"…"#`, `br"…"`. The prefix and quotes stay.
fn string(chars: &[char], at: usize) -> Option<Span> {
    let after_ident = at > 0 && is_ident(chars[at - 1]);
    let mut i = at;
    while i < chars.len() && i < at + 2 && (chars[i] == 'b' || chars[i] == 'r') && !after_ident {
        i += 1;
    }
    let raw = chars[at..i].contains(&'r');
    let hashes = chars[i..].iter().take_while(|&&c| c == '#').count();
    if chars.get(i + hashes) != Some(&'"') || (hashes > 0 && !raw) {
        return None;
    }
    let open = i + hashes + 1;
    let close = if raw { raw_string_end(chars, open, hashes) } else { string_end(chars, open) };
    let end = (close + 1 + if raw { hashes } else { 0 }).min(chars.len());
    Some(Span { keep_to: open, blank_to: close.min(chars.len()), end })
}

fn raw_string_end(chars: &[char], from: usize, hashes: usize) -> usize {
    (from..chars.len())
        .find(|&i| chars[i] == '"' && chars[i + 1..].iter().take(hashes).filter(|&&c| c == '#').count() == hashes)
        .unwrap_or(chars.len())
}

fn string_end(chars: &[char], from: usize) -> usize {
    let mut i = from;
    while i < chars.len() && chars[i] != '"' {
        i += if chars[i] == '\\' { 2 } else { 1 };
    }
    i
}

/// A character literal: `'a'`, `'\n'`, `'\u{1F600}'`; never a lifetime.
fn char_literal(chars: &[char], at: usize) -> Option<Span> {
    if chars[at] != '\'' {
        return None;
    }
    let close = match chars.get(at + 1) {
        Some('\\') => (at + 3..chars.len().min(at + 12)).find(|&i| chars[i] == '\'')?,
        Some(c) if *c != '\'' && chars.get(at + 2) == Some(&'\'') => at + 2,
        _ => return None,
    };
    Some(Span { keep_to: at + 1, blank_to: close, end: close + 1 })
}

/// Lines of every item behind `#[cfg(test)]`: a module, a function, an
/// impl, or one statement (`use`, `const`, `mod x;`).
fn test_ranges(source: &Source) -> Vec<(usize, usize)> {
    let code = &source.code;
    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(found) = code[from..].find("#[cfg(") {
        let at = from + found;
        from = at + 6;
        let inside = &code[from..];
        let inside = inside.strip_prefix("all(").or_else(|| inside.strip_prefix("any(")).unwrap_or(inside);
        let Some(close) = code[at..].find(']') else { break };
        if !starts_with_word(inside, "test") {
            continue;
        }
        let item = skip_attributes(code, at + close + 1);
        ranges.push((source.line_of(at), source.line_of(item_end(code, item))));
    }
    ranges
}

fn skip_attributes(code: &str, mut at: usize) -> usize {
    loop {
        let rest = code[at..].trim_start();
        at = code.len() - rest.len();
        if !rest.starts_with("#[") {
            return at;
        }
        match rest.find(']') {
            Some(close) => at += close + 1,
            None => return at,
        }
    }
}

/// Where the item starting at `at` ends: its matching `}`, or its `;`.
fn item_end(code: &str, at: usize) -> usize {
    let brace = code[at..].find('{').map(|i| at + i);
    let semi = code[at..].find(';').map(|i| at + i);
    match (brace, semi) {
        (Some(b), Some(s)) if s < b => s,
        (Some(b), _) => match_brace(code.as_bytes(), b),
        (None, Some(s)) => s,
        (None, None) => at,
    }
}

fn match_brace(code: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    for (i, &b) in code.iter().enumerate().skip(open) {
        match b {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    code.len().saturating_sub(1)
}

fn starts_with_word(text: &str, word: &str) -> bool {
    text.starts_with(word) && !text[word.len()..].starts_with(is_ident)
}

/// Every place `word` stands in `text` as a word of its own, at or after `from`.
fn find_word(text: &str, word: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(found) = text.get(at..)?.find(word) {
        let start = at + found;
        let before_ok = !text[..start].ends_with(is_ident);
        let after_ok = !word.ends_with(is_ident) || !text[start + word.len()..].starts_with(is_ident);
        if before_ok && after_ok {
            return Some(start);
        }
        at = start + word.len();
    }
    None
}

fn has_word(text: &str, word: &str) -> bool {
    find_word(text, word, 0).is_some()
}

/// The text with each run of white space made one space, and none left
/// beside `.`, `(` or `:`, so `answers\n    .get (` reads `answers.get(`.
pub fn compact(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out = String::with_capacity(text.len());
    for (i, word) in words.iter().enumerate() {
        let glued = |c: char| ".(:".contains(c);
        if i > 0 && !out.ends_with(glued) && !word.starts_with(glued) {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// The repository root, from wickd's folder.
pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// The three crates: a short name and the folder of their sources.
pub const CRATES: [(&str, &str); 3] = [("core", "core/src/"), ("router", "packages/router/src/"), ("server", "server/src/")];

/// Every Rust file of the three crates, by path from the root. A file is
/// test code as a whole when its name ends in `tests.rs` or its parent
/// declares it behind `#[cfg(test)]`.
pub fn every_source() -> Vec<Source> {
    let mut files = Vec::new();
    for (_, folder) in CRATES {
        walk(&Path::new(ROOT).join(folder), &mut files);
    }
    files.sort();
    let mut sources: Vec<Source> = files.into_iter().map(|(path, text)| Source::new(&path, text, path.ends_with("tests.rs"))).collect();
    let test_only: BTreeSet<String> = sources.iter().flat_map(test_only_children).collect();
    for source in &mut sources {
        source.whole_test |= test_only.contains(&source.path);
    }
    sources
}

fn walk(folder: &Path, found: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            walk(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let name = path.strip_prefix(ROOT).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            found.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// The files a source declares as `#[cfg(test)] mod name;`.
fn test_only_children(source: &Source) -> Vec<String> {
    let folder = match source.path.rsplit_once('/') {
        Some((folder, file)) if ["mod.rs", "lib.rs", "main.rs"].contains(&file) => folder.to_string(),
        Some((folder, file)) => format!("{folder}/{}", file.trim_end_matches(".rs")),
        None => return Vec::new(),
    };
    let lines = source.code_lines();
    let mut children = Vec::new();
    for &(from, to) in &source.test_ranges {
        let item = lines[from..=to.min(lines.len() - 1)].join(" ");
        let words: Vec<&str> = item.split(|c: char| c.is_whitespace() || c == ';').filter(|w| !w.is_empty()).collect();
        if let [.., "mod", name] = words.as_slice() {
            children.push(format!("{folder}/{name}.rs"));
        }
    }
    children
}

// ---------------------------------------------------------------- functions

/// One function with a body.
pub struct Function {
    pub name: String,
    /// 0-based lines of `fn` and of the closing brace.
    pub start: usize,
    pub end: usize,
    pub indent: usize,
    pub depth: usize,
    /// The body, blanked, braces included.
    pub body: String,
    pub test: bool,
}

impl Function {
    pub fn lines(&self) -> usize {
        self.end - self.start + 1
    }
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Every function with a body in a file (trait methods without one are not).
pub fn functions(source: &Source) -> Vec<Function> {
    let code = &source.code;
    let raw = source.raw_lines();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = find_word(code, "fn", from) {
        from = at + 2;
        let rest = &code[from..];
        let name: String = rest.trim_start().chars().take_while(|&c| is_ident(c)).collect();
        if name.is_empty() || !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(open) = body_start(code.as_bytes(), from) else { continue };
        let close = match_brace(code.as_bytes(), open);
        let (start, end) = (source.line_of(at), source.line_of(close));
        let indent = indent_of(raw[start]);
        let inside = raw.get(start + 1..end).unwrap_or(&[]);
        let depth = inside.iter().filter(|l| !l.trim().is_empty()).map(|l| indent_of(l).saturating_sub(indent) / 4).max();
        let body = code[open..=close].to_string();
        found.push(Function { name, start, end, indent, depth: depth.unwrap_or(0), body, test: source.is_test(start) });
    }
    found
}

/// The `{` that opens a function's body after its name, or `None` when a
/// `;` comes first (a declaration without a body).
fn body_start(code: &[u8], from: usize) -> Option<usize> {
    let mut depth = 0i32;
    for i in from..code.len() {
        match code[i] {
            b'(' | b'<' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b'>' if code[i - 1] != b'-' => depth -= 1,
            b';' if depth <= 0 => return None,
            b'{' if depth <= 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// The finding for one function over a limit.
fn function_finding(rule: Rule, source: &Source, function: &Function, number: usize) -> Finding {
    Finding { rule, file: source.path.clone(), line: function.start + 1, name: function.name.clone(), number, detail: String::new() }
}

// ---------------------------------------------------------------- 1 to 3: sizes

/// Numbers 1 and 3: long functions and deep ones, outside tests.
pub fn sizes(source: &Source) -> Vec<Finding> {
    let mut found = Vec::new();
    for function in functions(source).iter().filter(|f| !f.test) {
        if function.lines() > LONGEST_FUNCTION {
            found.push(function_finding(FunctionLength, source, function, function.lines()));
        }
        if function.depth > DEEPEST_NESTING {
            found.push(function_finding(Nesting, source, function, function.depth));
        }
    }
    let lines = source.production_lines();
    if lines > LONGEST_FILE {
        found.push(Finding {
            rule: FileLength,
            file: source.path.clone(),
            line: 1,
            name: "the file".into(),
            number: lines,
            detail: String::new(),
        });
    }
    found
}

// ---------------------------------------------------------------- 4: circles

/// The module a file belongs to, in its crate: the file or folder under
/// `src/`, a job's whole folder as one, and `lib.rs` or `main.rs` as `(root)`.
pub fn module_of(path: &str) -> Option<(&'static str, String)> {
    let (name, folder) = CRATES.iter().find(|(_, folder)| path.starts_with(folder))?;
    let rest = path[folder.len()..].trim_end_matches(".rs");
    let pieces: Vec<&str> = rest.split('/').collect();
    let module = match pieces.as_slice() {
        ["jobs", job, _, ..] => format!("jobs/{job}"),
        ["lib" | "main"] => "(root)".to_string(),
        [first, ..] => first.to_string(),
        [] => return None,
    };
    Some((name, module))
}

/// A crate's modules and who uses whom (outside tests), with where each use
/// was first seen.
#[derive(Default)]
pub struct Graph {
    pub uses: BTreeMap<String, BTreeSet<String>>,
    pub seen_at: BTreeMap<(String, String), String>,
}

impl Graph {
    fn add(&mut self, here: &str, there: &str, place: String) {
        if here != there {
            self.uses.entry(here.to_string()).or_default().insert(there.to_string());
            self.seen_at.entry((here.to_string(), there.to_string())).or_insert(place);
        }
    }
}

/// The path after `prefix::` at `at`: `a::b::C` as `[a, b, C]`, or one
/// piece per name inside `prefix::{a, b::{…}}`.
fn paths_after(code: &str, at: usize) -> Vec<Vec<String>> {
    let rest = &code[at..];
    if rest.starts_with('{') {
        let close = match_brace(code.as_bytes(), at);
        return group_heads(&code[at + 1..close]).into_iter().map(|head| vec![head]).collect();
    }
    let mut path = Vec::new();
    let mut rest = rest;
    loop {
        let word: String = rest.chars().take_while(|&c| is_ident(c)).collect();
        if word.is_empty() {
            break;
        }
        rest = &rest[word.len()..];
        path.push(word);
        match rest.strip_prefix("::") {
            Some(more) => rest = more,
            None => break,
        }
    }
    if path.is_empty() {
        Vec::new()
    } else {
        vec![path]
    }
}

/// The first name of each top-level piece of a use group.
fn group_heads(inside: &str) -> Vec<String> {
    let (mut depth, mut piece, mut heads) = (0, String::new(), Vec::new());
    for c in inside.chars().chain(std::iter::once(',')) {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                heads.push(piece.trim().chars().take_while(|&c| is_ident(c)).collect::<String>());
                piece.clear();
                continue;
            }
            _ => {}
        }
        piece.push(c);
    }
    heads.into_iter().filter(|h| !h.is_empty()).collect()
}

/// Which module a path names: a job's folder, a module of the crate, or
/// the root (`crate::Wick`).
fn target(path: &[String], modules: &BTreeSet<String>) -> String {
    if let [first, second, ..] = path {
        let job = format!("{first}/{second}");
        if first == "jobs" && modules.contains(&job) {
            return job;
        }
    }
    path.first().filter(|first| modules.contains(*first)).cloned().unwrap_or_else(|| "(root)".to_string())
}

/// The prefixes that name a module of the same crate from this file:
/// `crate::` always; `super::` from a file just under `src/`; and from the
/// root, each module's own name.
fn prefixes(source: &Source, here: &str, modules: &BTreeSet<String>) -> Vec<String> {
    let (_, folder) = CRATES.iter().find(|(_, f)| source.path.starts_with(f)).copied().unwrap_or(("", ""));
    let top_level = !source.path[folder.len()..].contains('/');
    let mut found = vec!["crate::".to_string()];
    if top_level && here != "(root)" {
        found.push("super::".to_string());
    }
    if here == "(root)" {
        found.extend(modules.iter().filter(|m| !m.contains('/') && *m != "(root)").map(|m| format!("{m}::")));
    }
    found
}

/// The use graph of one crate.
pub fn graph(sources: &[Source], crate_name: &str) -> Graph {
    let mine: Vec<(&Source, String)> =
        sources.iter().filter_map(|s| module_of(&s.path).filter(|(c, _)| *c == crate_name).map(|(_, m)| (s, m))).collect();
    let modules: BTreeSet<String> = mine.iter().map(|(_, m)| m.clone()).collect();
    let mut graph = Graph::default();
    for (source, here) in &mine {
        graph.uses.entry(here.clone()).or_default();
        for prefix in prefixes(source, here, &modules) {
            let mut from = 0;
            while let Some(at) = find_word(&source.code, &prefix, from) {
                from = at + prefix.len();
                let line = source.line_of(at);
                if source.is_test(line) || (prefix != "crate::" && prefix != "super::" && source.code[..at].ends_with("::")) {
                    continue;
                }
                let paths = if prefix == "crate::" || prefix == "super::" {
                    paths_after(&source.code, from)
                } else {
                    vec![vec![prefix.trim_end_matches("::").to_string()]]
                };
                for path in paths {
                    graph.add(here, &target(&path, &modules), format!("{}:{}", source.path, line + 1));
                }
            }
        }
    }
    graph
}

/// The groups of modules that use each other in a circle (Tarjan's
/// strongly connected components with more than one module).
pub fn circles(graph: &Graph) -> Vec<Vec<String>> {
    let mut walk = Tarjan { graph, index: BTreeMap::new(), low: BTreeMap::new(), stack: Vec::new(), next: 0, groups: Vec::new() };
    for module in graph.uses.keys() {
        if !walk.index.contains_key(module) {
            walk.visit(module);
        }
    }
    walk.groups.into_iter().filter(|g| g.len() > 1).collect()
}

struct Tarjan<'a> {
    graph: &'a Graph,
    index: BTreeMap<String, usize>,
    low: BTreeMap<String, usize>,
    stack: Vec<String>,
    next: usize,
    groups: Vec<Vec<String>>,
}

impl Tarjan<'_> {
    fn visit(&mut self, module: &str) {
        self.index.insert(module.to_string(), self.next);
        self.low.insert(module.to_string(), self.next);
        self.next += 1;
        self.stack.push(module.to_string());
        let graph = self.graph;
        for other in graph.uses.get(module).into_iter().flatten() {
            let reach = match self.index.get(other) {
                None => {
                    self.visit(other);
                    self.low[other]
                }
                Some(&index) if self.stack.contains(other) => index,
                Some(_) => continue,
            };
            let low = self.low[module].min(reach);
            self.low.insert(module.to_string(), low);
        }
        if self.low[module] == self.index[module] {
            let at = self.stack.iter().rposition(|m| m == module).unwrap_or(0);
            let mut group = self.stack.split_off(at);
            group.sort();
            self.groups.push(group);
        }
    }
}

/// Number 4: one finding per crate whose modules go round in a circle.
pub fn circle_findings(sources: &[Source]) -> Vec<Finding> {
    let mut found = Vec::new();
    for (name, folder) in CRATES {
        let graph = graph(sources, name);
        let groups = circles(&graph);
        let count: usize = groups.iter().map(Vec::len).sum();
        if count > MODULES_IN_A_CIRCLE {
            let detail = groups.iter().map(|g| circle_detail(&graph, g)).collect::<Vec<_>>().join("\n    ");
            found.push(Finding {
                rule: Circle,
                file: folder.trim_end_matches('/').into(),
                line: 0,
                name: CIRCLE.into(),
                number: count,
                detail,
            });
        }
    }
    found
}

fn circle_detail(graph: &Graph, group: &[String]) -> String {
    let inside: Vec<String> = graph
        .seen_at
        .iter()
        .filter(|((a, b), _)| group.contains(a) && group.contains(b))
        .map(|((a, b), at)| format!("{a} -> {b} ({at})"))
        .collect();
    format!("{} modules: {}; the uses inside: {}", group.len(), group.join(", "), inside.join("; "))
}

// ---------------------------------------------------------------- 5: two steps

/// The words that show a step: a function holding two steps' words does
/// two steps' work.
pub const STEP_WORDS: [(&str, &[&str]); 5] = [
    ("look", &["Look::", "answers.get(", "answers.text(", "answers.has(", "Answer::"]),
    ("choose", &["Field::new", "changes.get(", "changes.lines("]),
    ("check", &["Problem::about", "Problem::general"]),
    ("plan", &["Command::", "Step::new", "Plan::new", "Plan::empty"]),
    ("show", &["Node::"]),
];

/// Reading the form may say a problem (writing-a-job.md, "take"): these
/// functions' check words are part of choosing.
fn takes_the_form(name: &str) -> bool {
    ["take", "start", "start_steps", "take_over"].contains(&name) || ["take_", "parse_", "read_"].iter().any(|p| name.starts_with(p))
}

/// The steps whose words a function's own lines hold.
pub fn steps_of(function: &Function) -> Vec<&'static str> {
    let body = compact(&function.body);
    STEP_WORDS
        .iter()
        .filter(|(step, words)| words.iter().any(|w| has_word(&body, w)) && !(*step == "check" && takes_the_form(&function.name)))
        .map(|(step, _)| *step)
        .collect()
}

/// Number 5: functions in a job that do more than one step.
pub fn two_steps(source: &Source) -> Vec<Finding> {
    if !source.path.starts_with(JOBS) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for function in functions(source).iter().filter(|f| !f.test) {
        let steps = steps_of(function);
        if steps.len() > STEPS_IN_A_FUNCTION {
            let mut finding = function_finding(TwoSteps, source, function, steps.len());
            finding.detail = format!("it holds the words of: {}", steps.join(", "));
            found.push(finding);
        }
    }
    found
}

// ---------------------------------------------------------------- 6: written twice

/// The lines that count, for one file: (0-based line, the line with its
/// spaces made one). Short lines and lines of only brackets do not count.
fn comparable_lines(source: &Source) -> Vec<(usize, String)> {
    let raw = source.raw_lines();
    let mut rows = Vec::new();
    for (line, code) in source.code_lines().iter().enumerate() {
        let bare: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        if source.is_test(line) || bare.len() < 4 || bare.chars().all(|c| "])}{;,.".contains(c)) {
            continue;
        }
        rows.push((line, raw[line].split_whitespace().collect::<Vec<_>>().join(" ")));
    }
    rows
}

fn hash_of(rows: &[(usize, String)]) -> u64 {
    let mut hasher = DefaultHasher::new();
    rows.iter().for_each(|(_, text)| text.hash(&mut hasher));
    hasher.finish()
}

/// For each file, the lines that sit in a block of [`BLOCK_LINES`] lines
/// written twice or more, outside tests.
pub fn copied_lines(sources: &[Source]) -> Vec<BTreeSet<usize>> {
    let rows: Vec<Vec<(usize, String)>> = sources.iter().map(comparable_lines).collect();
    let mut seen: HashMap<u64, Vec<(usize, usize)>> = HashMap::new();
    for (file, lines) in rows.iter().enumerate() {
        for start in 0..lines.len().saturating_sub(BLOCK_LINES - 1) {
            seen.entry(hash_of(&lines[start..start + BLOCK_LINES])).or_default().push((file, start));
        }
    }
    let mut marked = vec![BTreeSet::new(); sources.len()];
    for places in seen.values().filter(|p| p.len() > 1) {
        for &(file, start) in places {
            marked[file].extend(rows[file][start..start + BLOCK_LINES].iter().map(|(line, _)| *line));
        }
    }
    marked
}

/// Marked lines in runs: a gap of more than three lines starts a new run.
/// Each run is (first line, last line, lines in it), 0-based.
pub fn runs(marked: &BTreeSet<usize>) -> Vec<(usize, usize, usize)> {
    let mut found: Vec<(usize, usize, usize)> = Vec::new();
    for &line in marked {
        match found.last_mut() {
            Some((_, last, count)) if line - *last <= 3 => {
                *last = line;
                *count += 1;
            }
            _ => found.push((line, line, 1)),
        }
    }
    found
}

/// Number 6: all the lines in blocks written twice, and each long block.
pub fn written_twice(sources: &[Source]) -> Vec<Finding> {
    let marked = copied_lines(sources);
    let total: usize = marked.iter().map(BTreeSet::len).sum();
    let mut found = Vec::new();
    if total > LINES_WRITTEN_TWICE {
        found.push(Finding {
            rule: WrittenTwice,
            file: "(all code)".into(),
            line: 0,
            name: TWICE.into(),
            number: total,
            detail: String::new(),
        });
    }
    for (source, lines) in sources.iter().zip(&marked) {
        for (first, last, count) in runs(lines).into_iter().filter(|r| r.2 > LONGEST_COPY) {
            let detail = format!("lines {} to {}", first + 1, last + 1);
            found.push(Finding {
                rule: LongCopy,
                file: source.path.clone(),
                line: first + 1,
                name: "a block written twice".into(),
                number: count,
                detail,
            });
        }
    }
    found
}

// ---------------------------------------------------------------- 7: a way's order

/// The order of core's `trait Way`, read from the trait itself.
pub fn way_trait_order(core_job: &Source) -> Vec<String> {
    let Some(at) = core_job.code.find("pub trait Way<") else { return Vec::new() };
    let Some(open) = core_job.code[at..].find('{').map(|i| at + i) else { return Vec::new() };
    let close = match_brace(core_job.code.as_bytes(), open);
    let (first, last) = (core_job.line_of(open), core_job.line_of(close));
    let lines = core_job.code_lines();
    lines[first..last]
        .iter()
        .filter(|line| indent_of(line) == 4)
        .filter_map(|line| line.trim_start().strip_prefix("fn "))
        .map(|rest| rest.chars().take_while(|&c| is_ident(c)).collect())
        .collect()
}

/// The methods of each `impl Job for`/`impl Way<…> for` block in a file
/// (`kind` is `Job` or `Way<`), in the order they are written.
pub fn impl_methods(source: &Source, kind: &str) -> Vec<Vec<Function>> {
    let mut blocks = Vec::new();
    let mut from = 0;
    while let Some(at) = find_word(&source.code, &format!("impl {kind}"), from) {
        from = at + 1;
        let Some(open) = source.code[at..].find('{').map(|i| at + i) else { break };
        let close = match_brace(source.code.as_bytes(), open);
        let (first, last) = (source.line_of(open), source.line_of(close));
        blocks.push(functions(source).into_iter().filter(|f| f.indent == 4 && first < f.start && f.start <= last).collect());
    }
    blocks
}

/// The methods that must move for `written` to follow `order`: all but the
/// longest run already in the trait's order (a longest increasing
/// subsequence), so one method written too early counts once.
pub fn out_of_order(written: &[&str], order: &[String]) -> Vec<String> {
    let places: Vec<usize> = written.iter().map(|w| order.iter().position(|o| o == w).unwrap_or(usize::MAX)).collect();
    // longest[i]: the longest in-order run ending at i; before[i]: the one before it.
    let mut longest = vec![1; places.len()];
    let mut before: Vec<Option<usize>> = vec![None; places.len()];
    for i in 0..places.len() {
        for j in 0..i {
            if places[j] < places[i] && longest[j] + 1 > longest[i] {
                longest[i] = longest[j] + 1;
                before[i] = Some(j);
            }
        }
    }
    let mut kept = BTreeSet::new();
    let mut at = (0..places.len()).max_by_key(|&i| (longest[i], usize::MAX - i));
    while let Some(i) = at {
        kept.insert(i);
        at = before[i];
    }
    written.iter().enumerate().filter(|(i, _)| !kept.contains(i)).map(|(_, w)| w.to_string()).collect()
}

/// The function a method only hands its work to (`draw_page` for a body
/// that is just `draw_page(s, seen)`), or `None` when it does the work itself.
pub fn hands_to(function: &Function) -> Option<String> {
    let inside = function.body.trim().strip_prefix('{')?.strip_suffix('}')?.trim();
    let (callee, _) = inside.split_once('(')?;
    let name = callee.rsplit("::").next()?.trim();
    // `Vec::new()` builds a value; only a call of a function hands work on.
    let a_function = !callee.split("::").any(|part| part.trim().starts_with(char::is_uppercase));
    let plain = inside.ends_with(')') && !inside.contains([';', '{']) && a_function && !name.is_empty() && name.chars().all(is_ident);
    plain.then(|| name.to_string())
}

/// Number 7: ways whose methods stand out of the trait's order.
pub fn way_order(source: &Source, order: &[String]) -> Vec<Finding> {
    let mut found = Vec::new();
    for methods in impl_methods(source, "Way<").iter().filter(|m| !m.is_empty() && !m[0].test) {
        let written: Vec<&str> = methods.iter().map(|f| f.name.as_str()).collect();
        let moved = out_of_order(&written, order);
        if moved.len() > WAY_METHODS_OUT_OF_ORDER {
            let detail = format!("to move: {}; the order written: {}", moved.join(", "), written.join(", "));
            let line = methods[0].start + 1;
            found.push(Finding { rule: WayOrder, file: source.path.clone(), line, name: "impl Way".into(), number: moved.len(), detail });
        }
    }
    found
}

// ---------------------------------------------------------------- 8: layers

/// Input and output, and the clock: what only the machine may touch.
const IO_WORDS: &[&str] = &[
    "std::fs",
    "std::process",
    "std::net::TcpStream",
    "std::net::UdpSocket",
    "std::net::TcpListener",
    "std::env::var",
    "File::open",
    "read_to_string",
    "TcpStream::connect",
    "UdpSocket::bind",
];
const CLOCK_WORDS: &[&str] = &["SystemTime::now", "Instant::now"];
const MACHINE_WORDS: &[&str] = &["crate::machine", "crate::linux", "crate::simulated", "crate::applier"];

/// The modules a program's file may name: other programs, and the checked
/// value types below them.
const BELOW_PROGRAMS: &[&str] = &["programs", "net", "clock"];

fn any_word(line: &str, words: &[&str]) -> bool {
    words.iter().any(|w| has_word(line, w))
}

/// The names after each `prefix` in a line: `crate::jobs::uplink` gives `uplink` for `crate::jobs::`.
fn names_after<'a>(line: &'a str, prefix: &str) -> Vec<&'a str> {
    let mut names = Vec::new();
    let mut from = 0;
    while let Some(at) = find_word(line, prefix, from) {
        from = at + prefix.len();
        let rest = &line[from..];
        names.push(&rest[..rest.find(|c: char| !is_ident(c)).unwrap_or(rest.len())]);
    }
    names
}

/// The job a file is in (`uplink` for `…/jobs/uplink/cable.rs`).
fn job_of(path: &str) -> Option<&str> {
    path.strip_prefix(JOBS)?.split('/').next()
}

/// Which crossings a line (made compact) of a file makes.
pub fn crossings_of(path: &str, line: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut note = |yes: bool, says: &'static str| {
        if yes {
            found.push(says);
        }
    };
    if path.starts_with("core/src/") {
        note(any_word(line, IO_WORDS), CORE_IO);
        note(any_word(line, CLOCK_WORDS), CORE_CLOCK);
    }
    if let Some(job) = job_of(path) {
        note(any_word(line, IO_WORDS), JOB_IO);
        note(any_word(line, CLOCK_WORDS), JOB_CLOCK);
        note(any_word(line, MACHINE_WORDS), JOB_MACHINE);
        note(has_word(line, "crate::registry"), JOB_REGISTRY);
        note(names_after(line, "crate::jobs::").iter().any(|other| *other != job), JOB_JOB);
    }
    if path.starts_with("packages/router/src/programs/") {
        note(any_word(line, IO_WORDS), PROGRAM_IO);
        note(has_word(line, "crate::jobs"), PROGRAM_JOB);
        note(names_after(line, "crate::").iter().any(|m| !m.is_empty() && !BELOW_PROGRAMS.contains(m) && *m != "jobs"), PROGRAM_ABOVE);
    }
    let shared = path.strip_prefix("packages/router/src/").is_some_and(|rest| !rest.contains('/') && rest != "registry.rs");
    note(shared && names_after(line, "crate::jobs::").iter().any(|job| line.contains(&format!("crate::jobs::{job}::"))), SHARED_JOB);
    note(path.starts_with("server/src/") && has_word(line, "wick_router::jobs::"), SERVER_JOB);
    found
}

/// Number 8: per file and kind of crossing, how many lines make it.
pub fn layer_crossings(source: &Source) -> Vec<Finding> {
    let mut counted: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    for (line, code) in source.code_lines().iter().enumerate().filter(|(line, _)| !source.is_test(*line)) {
        for says in crossings_of(&source.path, &compact(code)) {
            counted.entry(says).or_insert((line + 1, 0)).1 += 1;
        }
    }
    counted
        .into_iter()
        .map(|(says, (line, number))| Finding {
            rule: LayerCrossing,
            file: source.path.clone(),
            line,
            name: says.into(),
            number,
            detail: String::new(),
        })
        .collect()
}

// ---------------------------------------------------------------- 9: the lifecycle from outside

/// The files whose lines may hand a command to the machine, each with why.
/// A file on this list that no longer hands one fails the test that the
/// list is needed.
pub const MAY_RUN_COMMANDS: &[(&str, &str)] = &[
    ("packages/router/src/applier.rs", "the applier: it runs a plan's steps on the machine, in order, and undoes them"),
    ("server/src/lifecycle.rs", "the lifecycle hands an approved plan to the applier and runs the looks it ordered"),
    ("server/src/helper.rs", "the root helper runs what the applier hands it: it is the machine's other half"),
    ("server/src/helper_files.rs", "the root helper's machine, which writes only inside wick's own folder"),
];
/// The files whose lines may start a program themselves (`std::process`),
/// each with why. Anywhere else a program is a step of a plan or a look,
/// which the machine starts.
pub const MAY_START_PROGRAMS: &[(&str, &str)] = &[
    ("packages/router/src/linux.rs", "the Linux machine: every plan's step and every look that is a program is started here"),
    (
        "server/src/install.rs",
        "`wickd install` runs, as root by hand, the commands that put wick in place before the helper or any plan exists (F-55)",
    ),
    (
        "server/src/secrets.rs",
        "`stty` turns the echo of the owner's own terminal off while a password is typed; it changes nothing on the router, and the crate forbids the unsafe code that would do it without a program",
    ),
];
/// Written in two halves so this file is not itself a line that runs a
/// command, for a text search of the server's files.
const RUN_WORDS: &[&str] = &[concat!("machine", ".run("), concat!("machine()", ".run("), concat!("board", ".run(")];
/// The words that start a program: the standard library's and tokio's
/// `process::Command` by any path, `Command::new(` after a `use`, and a
/// glob of `process`. A `use std::process::{…, Command, …}` group is read
/// to its closing brace by [`starts_a_program`].
const PROGRAM_WORDS: &[&str] = &[concat!("process", "::Command"), concat!("Command", "::new("), concat!("process", "::*")];
/// What a line counted by rule 9 does.
const STARTS: &str = "starts a program itself";

/// The crates whose code rule 9 reads: the server and the router package.
fn rule_nine_reads(path: &str) -> bool {
    path.starts_with("server/src/") || path.starts_with("packages/router/src/")
}

/// True when the 0-based `line` names a way to start a program, reading a
/// `process::{` group on to its closing brace.
pub fn starts_a_program(lines: &[&str], line: usize) -> bool {
    let here = compact(lines[line]);
    if any_word(&here, PROGRAM_WORDS) {
        return true;
    }
    let Some(at) = here.find(concat!("process", "::{")) else { return false };
    let mut group = here[at..].to_string();
    for next in &lines[line + 1..] {
        if group.contains('}') {
            break;
        }
        group.push(' ');
        group.push_str(next);
    }
    has_word(&group[..group.find('}').unwrap_or(group.len())], "Command")
}

/// One finding of rule 9 for a file, unless the file is on its list.
fn lines_finding(source: &Source, lines: &[usize], name: &str, allowed: &[(&str, &str)]) -> Option<Finding> {
    let first = *lines.first()?;
    let over = lines.len() > COMMANDS_RUN_OUTSIDE_THE_APPLIER;
    if !over || allowed.iter().any(|(file, _)| *file == source.path) {
        return None;
    }
    Some(Finding {
        rule: RunsACommand,
        file: source.path.clone(),
        line: first + 1,
        name: name.into(),
        number: lines.len(),
        detail: String::new(),
    })
}

/// The non-test lines of a file that hand a command to the machine, and those
/// that start a program, 0-based.
pub fn command_lines(source: &Source) -> (Vec<usize>, Vec<usize>) {
    let lines = source.code_lines();
    let production: Vec<usize> = (0..lines.len()).filter(|&line| !source.is_test(line)).collect();
    let runs = production.iter().copied().filter(|&line| any_word(&compact(lines[line]), RUN_WORDS)).collect();
    let starts = production.iter().copied().filter(|&line| starts_a_program(&lines, line)).collect();
    (runs, starts)
}

/// The lifecycle's verbs, and the words that call each.
pub const VERBS: [(&str, &[&str]); 5] = [
    ("look", &["look_first(", ".look("]),
    ("propose", &[".propose("]),
    ("apply", &[".apply(", ".approve("]),
    ("keep", &[".keep("]),
    ("undo", &[".undo("]),
];

/// Number 9: lines of the server and the router package that hand a
/// command to the machine or start a program outside the files listed for
/// it, and server functions that call more than one of the lifecycle's verbs.
pub fn driven_from_outside(source: &Source) -> Vec<Finding> {
    if !rule_nine_reads(&source.path) {
        return Vec::new();
    }
    let (runs, starts) = command_lines(source);
    let mut found: Vec<Finding> =
        [lines_finding(source, &runs, RUNS, MAY_RUN_COMMANDS), lines_finding(source, &starts, STARTS, MAY_START_PROGRAMS)]
            .into_iter()
            .flatten()
            .collect();
    if !source.path.starts_with("server/src/") || source.path == "server/src/lifecycle.rs" {
        return found;
    }
    for function in functions(source).iter().filter(|f| !f.test) {
        let body = compact(&function.body);
        let verbs: Vec<&str> = VERBS.iter().filter(|(_, words)| words.iter().any(|w| body.contains(w))).map(|(verb, _)| *verb).collect();
        if verbs.len() > LIFECYCLE_VERBS_IN_ONE_FUNCTION {
            let mut finding = function_finding(DrivesTheLifecycle, source, function, verbs.len());
            finding.detail = format!("it calls: {}", verbs.join(", "));
            found.push(finding);
        }
    }
    found
}

// ---------------------------------------------------------------- all together

/// Every number over its limit, in the order of [`LIMITS`].
pub fn measure(sources: &[Source]) -> Vec<Finding> {
    let order = sources.iter().find(|s| s.path == "core/src/job.rs").map(way_trait_order).unwrap_or_default();
    let mut found = circle_findings(sources);
    found.extend(written_twice(sources));
    for source in sources.iter().filter(|s| !s.whole_test) {
        found.extend(sizes(source));
        found.extend(two_steps(source));
        found.extend(way_order(source, &order));
        found.extend(layer_crossings(source));
        found.extend(driven_from_outside(source));
    }
    found.sort_by(|a, b| (a.rule, &a.file, a.line).cmp(&(b.rule, &b.file, b.line)));
    found
}

/// A finding as a row of [`KNOWN`], to compare or paste.
pub fn as_known_row(finding: &Finding) -> String {
    format!("known({:?}, {:?}, {:?}, {}, \"<ticket>\"),", finding.rule, finding.file, finding.name, finding.number)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate: every number over its limit is a row of KNOWN, no row's
    /// number grew, and every row is still over its limit.
    #[test]
    fn the_code_keeps_its_structure() {
        let sources = every_source();
        assert!(sources.len() > 150, "found only {} files under {ROOT}", sources.len());
        let found = measure(&sources);
        if std::env::var_os("WICK_PRINT_STRUCTURE").is_some() {
            found.iter().for_each(|f| println!("{}  // {}", as_known_row(f), place(f)));
            println!("lines in blocks written twice: {}", copied_lines(&sources).iter().map(BTreeSet::len).sum::<usize>());
        }
        let failures = judge(&found, KNOWN);
        assert!(failures.is_empty(), "\n{} structure rule(s) broken:\n\n{}\n", failures.len(), failures.join("\n\n"));
    }

    #[test]
    fn every_limit_stands_at_its_rule() {
        for (at, limit) in LIMITS.iter().enumerate() {
            assert_eq!(limit.rule as usize, at, "LIMITS is in the order of Rule");
        }
    }

    #[test]
    fn every_known_row_names_its_ticket() {
        for row in KNOWN {
            assert!(!row.ticket.trim().is_empty(), "{} {}: a known exception needs the ticket that removes it", row.file, row.name);
            assert!(row.number > row.rule.limit().most, "{} {}: a known row is over its limit", row.file, row.name);
        }
    }

    /// A made-up file with one function of exactly `lines` lines.
    fn made_up(lines: usize) -> Source {
        let body: String = (0..lines - 2).map(|i| format!("    let x{i} = {i};\n")).collect();
        Source::new("made/up.rs", format!("fn long() {{\n{body}}}\n"), false)
    }

    const ROW_105: &[Known] = &[Known { rule: FunctionLength, file: "made/up.rs", name: "long", number: 105, ticket: "TEST-1" }];

    #[test]
    fn a_new_function_of_101_lines_fails() {
        let failures = judge(&sizes(&made_up(101)), &[]);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(failures[0].starts_with("NEW  made/up.rs:1: long: 101 lines (the most is 100)"), "{}", failures[0]);
        assert!(failures[0].contains("The rule: a function does one step") && failures[0].contains("What to do: split it"));
        assert!(judge(&sizes(&made_up(100)), &[]).is_empty(), "100 lines is within the limit");
    }

    #[test]
    fn a_removed_row_whose_function_is_still_long_fails() {
        assert!(judge(&sizes(&made_up(105)), ROW_105).is_empty(), "with its row, it passes");
        let failures = judge(&sizes(&made_up(105)), &[]);
        assert!(failures.len() == 1 && failures[0].starts_with("NEW  made/up.rs:1: long: 105 lines"), "{failures:?}");
    }

    #[test]
    fn a_known_function_that_grew_fails() {
        let failures = judge(&sizes(&made_up(106)), ROW_105);
        assert!(failures.len() == 1 && failures[0].starts_with("GREW made/up.rs:1: long: 106 lines"), "{failures:?}");
        assert!(failures[0].contains("KNOWN allows 105 for now (TEST-1)"));
    }

    #[test]
    fn a_known_function_that_fell_must_lower_its_row() {
        let failures = judge(&sizes(&made_up(103)), ROW_105);
        assert!(failures.len() == 1 && failures[0].starts_with("STALE made/up.rs:1: long: 103 lines"), "{failures:?}");
        assert!(failures[0].contains("lower its number to 103"));
        assert!(judge(&sizes(&made_up(105)), ROW_105).is_empty(), "a row at the code's number passes");
    }

    #[test]
    fn a_kept_row_whose_function_is_now_short_fails() {
        let failures = judge(&sizes(&made_up(60)), ROW_105);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(failures[0].starts_with("DONE made/up.rs: long (FunctionLength, TEST-1) is no longer over its limit of 100"));
        assert!(failures[0].contains("Delete its row from KNOWN"));
    }

    /// This file reads like the code it judges: short functions (its tests
    /// included), shallow nesting, a file of a readable size.
    #[test]
    fn the_structure_test_keeps_its_own_limits() {
        let path = "server/src/structure.rs";
        let text = std::fs::read_to_string(Path::new(ROOT).join(path)).unwrap_or_default();
        let mine = Source::new(path, text, false);
        let all = functions(&mine);
        assert!(all.len() > 40, "the file was read");
        // Its tests too: every function, not only those outside tests.
        for function in all {
            assert!(function.lines() <= LONGEST_FUNCTION, "{} is {} lines", function.name, function.lines());
            assert!(function.depth <= DEEPEST_NESTING, "{} is nested {} deep", function.name, function.depth);
        }
        assert!(mine.production_lines() <= LONGEST_FILE, "{} lines outside its tests", mine.production_lines());
    }

    #[test]
    fn comments_strings_and_characters_are_blanked_and_lifetimes_kept() {
        let code = blank("let a = \"fn {\"; // fn x() {\nlet b = r#\"}\"#; let c = '{'; let d = '\\''; fn f<'a>(x: &'a str) {}");
        assert!(!code.contains("fn {") && !code.contains("fn x") && !code.contains("'{'"), "{code}");
        assert!(code.contains("fn f<'a>(x: &'a str) {}"), "{code}");
        assert_eq!(code.matches('\n').count(), 1, "newlines stay");
        assert_eq!(blank("/* a /* nested */ comment */x"), format!("{}x", " ".repeat(28)));
    }

    #[test]
    fn test_code_is_left_out() {
        let text = "fn kept() {}\n#[cfg(test)]\nmod tests {\n    fn left_out() {}\n}\n#[cfg(test)]\nmod more;\n";
        let source = Source::new("x/lib.rs", text.to_string(), false);
        let names: Vec<(String, bool)> = functions(&source).into_iter().map(|f| (f.name, f.test)).collect();
        assert_eq!(names, vec![("kept".to_string(), false), ("left_out".to_string(), true)]);
        assert_eq!(source.production_lines(), 2, "the first line and the empty last one");
        assert_eq!(test_only_children(&source), vec!["x/more.rs".to_string()]);
    }

    #[test]
    fn nesting_counts_levels_of_four_spaces() {
        let text = "fn deep() {\n    if a {\n        if b {\n            c();\n        }\n    }\n}\n";
        let source = Source::new("d.rs", text.to_string(), false);
        assert_eq!(functions(&source)[0].depth, 3);
    }

    #[test]
    fn a_circle_is_found_and_a_chain_is_not() {
        let mut graph = Graph::default();
        graph.add("a", "b", "a.rs:1".into());
        graph.add("b", "c", "b.rs:1".into());
        graph.add("d", "a", "d.rs:1".into());
        assert!(circles(&graph).is_empty());
        graph.add("c", "a", "c.rs:1".into());
        assert_eq!(circles(&graph), vec![vec!["a".to_string(), "b".to_string(), "c".to_string()]]);
    }

    #[test]
    fn uses_are_read_from_paths_and_groups() {
        let code = "use crate::{alpha, beta::{x, y}}; fn f() { crate::jobs::uplink::run(); }";
        let at = code.find("crate::").unwrap_or(0) + 7;
        assert_eq!(paths_after(code, at), vec![vec!["alpha".to_string()], vec!["beta".to_string()]]);
        let at = code.rfind("crate::").unwrap_or(0) + 7;
        assert_eq!(paths_after(code, at), vec![vec!["jobs".to_string(), "uplink".to_string(), "run".to_string()]]);
    }

    #[test]
    fn copies_are_found_in_runs() {
        let block: String = (0..BLOCK_LINES).map(|i| format!("let value_{i} = compute({i});\n")).collect();
        let one = Source::new("one.rs", format!("{block}let other = 1;\n"), false);
        let two = Source::new("two.rs", format!("let first = 2;\n{block}"), false);
        let marked = copied_lines(&[one, two]);
        assert_eq!(marked[0].len(), BLOCK_LINES);
        assert_eq!(runs(&marked[1]), vec![(1, BLOCK_LINES, BLOCK_LINES)]);
    }

    #[test]
    fn the_way_order_is_read_from_core() {
        let sources = every_source();
        let core_job = sources.iter().find(|s| s.path == "core/src/job.rs");
        let order = core_job.map(way_trait_order).unwrap_or_default();
        let wanted =
            ["about", "looks", "see", "tuning", "in_use", "runs_here", "adopt", "fields", "take", "make", "check", "plan", "stop", "start"];
        assert_eq!(order, wanted);
    }

    #[test]
    fn a_way_out_of_order_is_counted() {
        let text = "impl Way<S> for W {\n    fn about() {}\n    fn stop() {}\n    fn see() {}\n}\n";
        let source = Source::new("w.rs", text.to_string(), false);
        let order: Vec<String> = ["about", "see", "stop"].iter().map(|s| s.to_string()).collect();
        let found = way_order(&source, &order);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].line, found[0].number), (2, 1), "only `stop` must move");
        let order: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        assert_eq!(out_of_order(&["d", "a", "b", "c"], &order), vec!["d".to_string()]);
        assert_eq!(out_of_order(&["a", "c", "b", "d"], &order).len(), 1);
    }

    #[test]
    fn a_job_naming_another_job_or_a_clock_crosses_a_layer() {
        let path = "packages/router/src/jobs/uplink/cable.rs";
        assert_eq!(crossings_of(path, "use crate::jobs::uplink::Settings;"), Vec::<&str>::new());
        assert_eq!(crossings_of(path, "use crate::jobs::tunnel::Seen;"), vec![JOB_JOB]);
        assert_eq!(crossings_of(path, "let now = std::time::SystemTime::now();"), vec![JOB_CLOCK]);
        assert_eq!(crossings_of("packages/router/src/programs/ss.rs", "use crate::firewall::X;"), vec![PROGRAM_ABOVE]);
        assert_eq!(crossings_of("packages/router/src/programs/ss.rs", "use crate::net::X;"), Vec::<&str>::new());
    }

    #[test]
    fn a_function_with_two_steps_words_is_found() {
        let text = "fn both() {\n    let f = Field::new(\"a\");\n    Node::text(\"b\")\n}\n";
        let source = Source::new("packages/router/src/jobs/x/mod.rs", text.to_string(), false);
        let found = two_steps(&source);
        assert!(found.len() == 1 && found[0].detail == "it holds the words of: choose, show", "{found:?}");
    }

    /// SEC-16: a program started in a file not on the list fails, by any
    /// path to `std::process::Command`, in the server or the router package.
    #[test]
    fn a_program_started_outside_the_list_fails() {
        let planted = [
            ("server/src/made_up.rs", "fn f() {\n    let _ = std::process::Command::new(\"ls\").output();\n}\n"),
            ("server/src/made_up.rs", "use std::process::Command;\nfn f() {\n    let _ = Command::new(\"ls\").status();\n}\n"),
            ("packages/router/src/jobs/x/mod.rs", "use std::process::{\n    Child,\n    Command as Process,\n};\n"),
        ];
        for (path, text) in planted {
            let failures = judge(&driven_from_outside(&Source::new(path, text.to_string(), false)), &[]);
            assert!(failures.len() == 1 && failures[0].starts_with(&format!("NEW  {path}:")), "{path}: {text}\n{failures:?}");
            assert!(failures[0].contains("starts a program itself"), "{}", failures[0]);
        }
    }

    /// SEC-16: a listed file passes, test code is left out, and each file on
    /// rule 9's two lists still does what it is listed for.
    #[test]
    fn every_file_listed_for_rule_nine_needs_its_place() {
        let started = "fn f() {\n    let _ = std::process::Command::new(\"ls\").output();\n}\n";
        assert!(driven_from_outside(&Source::new("server/src/install.rs", started.to_string(), false)).is_empty());
        let in_a_test = format!("#[cfg(test)]\nmod tests {{\n{started}}}\n");
        assert!(driven_from_outside(&Source::new("server/src/made_up.rs", in_a_test, false)).is_empty());
        let sources = every_source();
        for (lists, kind) in [(MAY_RUN_COMMANDS, 0), (MAY_START_PROGRAMS, 1)] {
            for (file, why) in lists {
                let source = sources.iter().find(|s| s.path == *file);
                let lines = source.filter(|s| !s.whole_test).map(command_lines).map(|both| if kind == 0 { both.0 } else { both.1 });
                assert!(lines.is_some_and(|l| !l.is_empty()), "{file} is listed ({why}) but does not do it: delete its row");
            }
        }
    }
}
