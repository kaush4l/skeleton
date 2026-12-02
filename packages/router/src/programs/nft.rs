//! `nft`, from nftables: the firewall's tables, read as JSON, and the one
//! way every firewall job puts its own table in place.
//!
//! In plain words: the Linux firewall is a set of tables. Each table holds
//! chains (lists of rules) hooked to a moment in a packet's trip: arriving
//! for the router itself (input), passing through (forward), just before
//! leaving (postrouting). Several programs keep tables at once: wick, and on
//! the board NetworkManager, Docker and Tailscale. A packet must get past
//! every table's chains for its moment; a "drop" in any one of them wins.
//!
//! **Reading.** `nft -j list ruleset` prints every table as JSON (the
//! schema is in `libnftables-json(5)`). [`parse_ruleset`] reads the tables,
//! chains, rules (with their comments) and sets (with their elements and
//! per-element counters), and keeps each rule's statements as JSON so a
//! page can show it ([`Rule::shown`]) without this file knowing every kind
//! of statement. It needs `CAP_NET_ADMIN` (root) on the machine; without
//! it the answer is a failure, and pages say so.
//!
//! **Writing: one table per job, atomically** (`docs/architecture.md`, A22).
//! Each firewall job owns one table, `table inet wick_<job>`, kept as one
//! file in [`FOLDER`]. The file starts with two lines that make
//! `nft -f` replace that table and nothing else, in one transaction:
//!
//! ```text
//! table inet wick_gatekeeper          (makes it, if it is not there)
//! delete table inet wick_gatekeeper   (so this always has something to delete)
//! table inet wick_gatekeeper { ... }  (the whole new table)
//! ```
//!
//! Either all of it loads or none of it does (the nftables wiki, "Atomic
//! rule replacement"). The plan ([`load`]) first writes a scratch copy and
//! checks it with `nft -c -f` (which loads nothing), then writes the live
//! file and loads it. Undo puts the old file back and loads it again, or,
//! when no table was loaded before, removes the table with
//! `nft destroy table` (nftables 1.0.8 and later; it does not fail when
//! the table is already gone). Tables wick does not own are only read.
//!
//! Every rule wick writes carries a comment saying what it is for, in plain
//! words. That makes `nft list ruleset` readable on its own, and lets
//! [`drift`] notice a rule someone added or removed by hand. A rule changed
//! by hand under its own comment is noticed too ([`body_agrees`]): its
//! verdict, and every number, address and quoted name its line in the file
//! holds, must still be in the running rule (round-3 judging WB3-13).
//!
//! **At boot.** The files load at boot when `/etc/nftables.conf` holds the
//! line [`BOOT_LINE`] and `nftables.service` is enabled (the guide says
//! how); [`loads_at_boot`] reads that file.
//!
//! **Logged drops.** A rule with `log prefix "wick-drop <tag>: "` makes the
//! kernel write one line per packet it turns away (rate-limited by a
//! `limit` before it), and journald keeps the kernel's lines. [`drops`]
//! reads them back from `journalctl -k` (this boot's kernel lines only, as
//! JSON) into [`Dropped`]: which rule, the connections, the addresses and
//! the door, each parsed as its type, since every one came from the network.

use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use serde_json::Value;
use wick_core::state;
use wick_core::{Allow, Command, Look, Problem, Step};

pub const READ_RULESET: Allow = Allow::Program { program: "nft", args: &["-j", "list", "ruleset"] };

pub fn ruleset() -> Look {
    Look::command("nft", &["-j", "list", "ruleset"])
}

/// What the board printed for these reads, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: ruleset, said: include_str!("../../fixtures/board/nft-ruleset.json") },
    super::Recorded { asks: || drop_log(200), said: include_str!("../../fixtures/board/journalctl-kernel-drops.txt") },
];

/// The folder every wick table's file lives in, one `<table>.nft` each.
pub const FOLDER: &str = "/etc/wick/nftables";

/// The file `nftables.service` loads at boot (Debian and Ubuntu).
pub const BOOT_FILE: &str = "/etc/nftables.conf";

pub const READ_BOOT_FILE: Allow = Allow::File { path: BOOT_FILE };

/// The line in [`BOOT_FILE`] that loads every wick table at boot.
pub const BOOT_LINE: &str = "include \"/etc/wick/nftables/*.nft\"";

/// The family of every wick table: `inet` holds IPv4 and IPv6 together, so
/// a rule can never cover one and forget the other.
pub const FAMILY: &str = "inet";

/// Tables whose name starts with this are wick's own.
pub const OWN_PREFIX: &str = "wick_";

/// One table wick owns, and its two files. Each job declares one as a
/// `const` and names the same paths in its way's allowances, so no job can
/// load another job's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnTable {
    /// `wick_gatekeeper`.
    pub name: &'static str,
    /// `/etc/wick/nftables/wick_gatekeeper.nft`: loaded now and at boot.
    pub file: &'static str,
    /// `/etc/wick/nftables/wick_gatekeeper.check`: the scratch copy checked
    /// first. Not `*.nft`, so boot never loads it.
    pub check_file: &'static str,
}

impl OwnTable {
    /// `table inet wick_gatekeeper`.
    pub fn shown(&self) -> String {
        format!("table {FAMILY} {}", self.name)
    }
}

/// The kernel's lines in the journal, newest `*` of them, as JSON. Reading
/// needs the `systemd-journal` or `adm` group.
pub const READ_DROP_LOG: Allow = Allow::Program { program: "journalctl", args: &["-k", "-o", "json", "--no-pager", "-n", "*"] };

/// This boot's newest `count` kernel lines.
pub fn drop_log(count: u32) -> Look {
    Look::command("journalctl", &["-k", "-o", "json", "--no-pager", "-n", &count.to_string()])
}

/// Every log prefix wick writes starts so, then a tag and `: `.
pub const DROP_PREFIX: &str = "wick-drop ";

/// One packet a wick rule turned away and logged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    /// Seconds since 1970, if the journal said.
    pub at: Option<u64>,
    /// The tag after the prefix: `in`, `through`, or a rule's name.
    pub tag: String,
    /// The connection it came in on, and the one it was going out of.
    pub inbound: Option<String>,
    pub outbound: Option<String>,
    pub from: Option<IpAddr>,
    pub to: Option<IpAddr>,
    /// `TCP`, `UDP`, `ICMP`...
    pub protocol: Option<String>,
    pub door: Option<u16>,
}

/// The logged drops among the kernel's journal lines, oldest first.
pub fn drops(text: &str) -> Result<Vec<Dropped>, String> {
    let entries = crate::programs::journalctl::parse_entries(text)?;
    Ok(entries.iter().filter_map(|e| dropped(e.at, &e.message)).collect())
}

/// Read `wick-drop in: IN=wlx.. OUT= SRC=198.51.100.7 DST=.. PROTO=TCP SPT=.. DPT=23 ...`.
fn dropped(at: Option<u64>, message: &str) -> Option<Dropped> {
    let (tag, fields) = message.strip_prefix(DROP_PREFIX)?.split_once(": ")?;
    let field = |key: &str| fields.split_whitespace().find_map(|w| w.strip_prefix(key)?.strip_prefix('=')).filter(|v| !v.is_empty());
    let interface = |key: &str| field(key).filter(|v| crate::net::is_interface_name(v)).map(String::from);
    let tag_ok = !tag.is_empty() && tag.len() <= 40 && tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    Some(Dropped {
        at,
        tag: if tag_ok { tag.to_string() } else { "?".to_string() },
        inbound: interface("IN"),
        outbound: interface("OUT"),
        from: field("SRC").and_then(|v| v.parse().ok()),
        to: field("DST").and_then(|v| v.parse().ok()),
        protocol: field("PROTO").filter(|v| v.len() <= 10 && v.chars().all(|c| c.is_ascii_alphanumeric())).map(String::from),
        door: field("DPT").and_then(|v| v.parse().ok()),
    })
}

/// Door forwarding's table. Named here, not in the job, because another
/// job reads its file too (hosting shows which doors are open, by the
/// rules' comments): one constant, so the two never drift apart.
pub const DOORS: OwnTable =
    OwnTable { name: "wick_doors", file: "/etc/wick/nftables/wick_doors.nft", check_file: "/etc/wick/nftables/wick_doors.check" };

/// The guest network's wall. Named here, not in the job, because the
/// wireless network reads it too: it puts the guest Wi-Fi on the air only
/// while this table is loaded, so guests are walled in from the first moment.
pub const GUEST: OwnTable =
    OwnTable { name: "wick_guest", file: "/etc/wick/nftables/wick_guest.nft", check_file: "/etc/wick/nftables/wick_guest.check" };

/// The whole ruleset, as `nft -j list ruleset` printed it.
///
/// Read once and shared: many jobs keep the ruleset in what they saw, and
/// what a job saw is copied often, so a copy of a `Ruleset` points at the
/// same [`RulesetParts`] instead of copying every rule (research-quality
/// RQ-H3: a parsed ruleset is about 18 times the size of its text). Its
/// parts are read through it, as `ruleset.rules`. Changing them (only tests
/// do) first makes that one ruleset its own copy, so no other holder sees
/// the change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ruleset(Arc<RulesetParts>);

/// What a [`Ruleset`] holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RulesetParts {
    /// The nftables version (`metainfo`).
    pub version: Option<String>,
    pub tables: Vec<Table>,
    pub chains: Vec<Chain>,
    pub rules: Vec<Rule>,
    pub sets: Vec<Set>,
}

impl std::ops::Deref for Ruleset {
    type Target = RulesetParts;

    fn deref(&self) -> &RulesetParts {
        &self.0
    }
}

impl std::ops::DerefMut for Ruleset {
    fn deref_mut(&mut self) -> &mut RulesetParts {
        Arc::make_mut(&mut self.0)
    }
}

impl From<RulesetParts> for Ruleset {
    fn from(parts: RulesetParts) -> Ruleset {
        Ruleset(Arc::new(parts))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    /// `ip`, `ip6`, `inet`, `bridge`, `arp` or `netdev`.
    pub family: String,
    pub name: String,
}

impl Table {
    pub fn is_own(&self) -> bool {
        self.name.starts_with(OWN_PREFIX)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chain {
    pub family: String,
    pub table: String,
    pub name: String,
    /// A base chain's type: `filter`, `nat` or `route`. `None` for a chain
    /// only reached by a jump.
    pub kind: Option<String>,
    /// The moment it runs: `input`, `forward`, `postrouting`...
    pub hook: Option<String>,
    pub priority: Option<i64>,
    /// What happens to a packet no rule decided: `accept` or `drop`.
    pub policy: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub family: String,
    pub table: String,
    pub chain: String,
    /// The statements, as nftables' JSON.
    pub expr: Vec<Value>,
    pub comment: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Set {
    pub family: String,
    pub table: String,
    pub name: String,
    pub elements: Vec<Element>,
}

/// One element of a set, with its counter when the set counts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Element {
    pub value: String,
    pub packets: Option<u64>,
    pub bytes: Option<u64>,
}

/// A table another program keeps, described for the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreign {
    pub family: String,
    pub name: String,
    /// Who keeps it, as far as its names tell: "NetworkManager's shared
    /// mode", "Docker and Tailscale (iptables)".
    pub made_by: String,
    /// Its base chains: `forward (filter, policy accept)`.
    pub hooks: Vec<String>,
    pub rules: usize,
    /// Rules that drop or reject: these apply whatever wick's tables say.
    pub refusals: usize,
}

/// A rule that shares an address (masquerade), and from where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Masquerade {
    pub family: String,
    pub table: String,
    /// The source network it matches (`10.77.0.0/24`), if it names one.
    pub source: Option<String>,
    /// The whole rule, as nft prints it.
    pub rule: String,
}

/// Read `nft -j list ruleset`. Anything that is not the expected JSON is an
/// error sentence; objects of kinds this file does not use are skipped.
///
/// The same text is read once (research-quality RQ-M1): every firewall job
/// reads the same answer in one look, and the look runs again under the
/// lifecycle's lock. While anyone still holds what was read from a text,
/// reading that text again hands back the same [`Ruleset`].
pub fn parse_ruleset(text: &str) -> Result<Ruleset, String> {
    if let Some(known) = already_read(text) {
        return Ok(known);
    }
    let ruleset = Ruleset::from(parse_parts(text)?);
    remember(text, &ruleset);
    Ok(ruleset)
}

/// The rulesets read lately, each with its text, held weakly: an entry
/// whose ruleset nobody keeps any more is forgotten at the next read, so
/// this holds texts, never a ruleset nobody uses.
static READ_LATELY: Mutex<Vec<(String, Weak<RulesetParts>)>> = Mutex::new(Vec::new());

/// The ruleset read from exactly this text, if someone still holds it.
fn already_read(text: &str) -> Option<Ruleset> {
    // A panic elsewhere while the list was held leaves it whole (it only
    // ever gains or loses whole entries), so a poisoned lock is used as is.
    let lately = READ_LATELY.lock().unwrap_or_else(PoisonError::into_inner);
    lately.iter().find(|(read, _)| read == text).and_then(|(_, parts)| parts.upgrade()).map(Ruleset)
}

/// Remember what was read from this text, and forget every entry nobody holds.
fn remember(text: &str, ruleset: &Ruleset) {
    let mut lately = READ_LATELY.lock().unwrap_or_else(PoisonError::into_inner);
    lately.retain(|(read, parts)| parts.strong_count() > 0 && read != text);
    lately.push((text.to_string(), Arc::downgrade(&ruleset.0)));
}

/// The parsing itself. Values are taken out of the JSON tree, not copied
/// out of it: the tree is this function's own (RQ-H3).
fn parse_parts(text: &str) -> Result<RulesetParts, String> {
    let mut root: Value = serde_json::from_str(text).map_err(|e| format!("Could not read the output of `nft -j list ruleset`: {e}."))?;
    let Some(Value::Array(items)) = root.get_mut("nftables").map(Value::take) else {
        return Err("The output of `nft -j list ruleset` has no \"nftables\" list.".to_string());
    };
    let mut ruleset = RulesetParts::default();
    for mut item in items {
        if let Some(meta) = item.get("metainfo") {
            ruleset.version = meta.get("version").and_then(Value::as_str).map(String::from);
        } else if let Some(t) = item.get("table") {
            ruleset.tables.push(Table { family: field(t, "family"), name: field(t, "name") });
        } else if let Some(c) = item.get("chain") {
            ruleset.chains.push(Chain {
                family: field(c, "family"),
                table: field(c, "table"),
                name: field(c, "name"),
                kind: c.get("type").and_then(Value::as_str).map(String::from),
                hook: c.get("hook").and_then(Value::as_str).map(String::from),
                priority: c.get("prio").and_then(Value::as_i64),
                policy: c.get("policy").and_then(Value::as_str).map(String::from),
            });
        } else if let Some(r) = item.get_mut("rule") {
            let expr = match r.get_mut("expr").map(Value::take) {
                Some(Value::Array(statements)) => statements,
                _ => Vec::new(),
            };
            ruleset.rules.push(Rule {
                family: field(r, "family"),
                table: field(r, "table"),
                chain: field(r, "chain"),
                expr,
                comment: r.get("comment").and_then(Value::as_str).map(String::from),
            });
        } else if let Some(s) = item.get("set") {
            let elements = s.get("elem").and_then(Value::as_array).map(|list| list.iter().map(element).collect()).unwrap_or_default();
            ruleset.sets.push(Set { family: field(s, "family"), table: field(s, "table"), name: field(s, "name"), elements });
        }
    }
    Ok(ruleset)
}

fn field(object: &Value, key: &str) -> String {
    object.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// A set element: a plain value, or `{"elem": {"val": ..., "counter": ...}}`.
fn element(value: &Value) -> Element {
    match value.get("elem") {
        Some(inner) => {
            let counter = inner.get("counter");
            Element {
                value: shown(inner.get("val").unwrap_or(&Value::Null)),
                packets: counter.and_then(|c| c.get("packets")).and_then(Value::as_u64),
                bytes: counter.and_then(|c| c.get("bytes")).and_then(Value::as_u64),
            }
        }
        None => Element { value: shown(value), packets: None, bytes: None },
    }
}

impl Ruleset {
    pub fn has_table(&self, family: &str, name: &str) -> bool {
        self.tables.iter().any(|t| t.family == family && t.name == name)
    }

    /// The rules of one table, in order.
    pub fn rules_of<'a>(&'a self, family: &'a str, table: &'a str) -> impl Iterator<Item = &'a Rule> + 'a {
        self.rules.iter().filter(move |r| r.family == family && r.table == table)
    }

    /// One set of one table.
    pub fn set(&self, family: &str, table: &str, name: &str) -> Option<&Set> {
        self.sets.iter().find(|s| s.family == family && s.table == table && s.name == name)
    }

    /// Every table wick does not own, described.
    pub fn foreign(&self) -> Vec<Foreign> {
        self.tables
            .iter()
            .filter(|t| !t.is_own())
            .map(|t| {
                let chains: Vec<&Chain> = self.chains.iter().filter(|c| c.family == t.family && c.table == t.name).collect();
                let hooks = chains
                    .iter()
                    .filter_map(|c| {
                        let hook = c.hook.as_deref()?;
                        Some(format!(
                            "{hook} ({}, policy {})",
                            c.kind.as_deref().unwrap_or("filter"),
                            c.policy.as_deref().unwrap_or("accept")
                        ))
                    })
                    .collect();
                let rules: Vec<&Rule> = self.rules_of(&t.family, &t.name).collect();
                let refusals = rules.iter().filter(|r| r.refuses()).count();
                Foreign {
                    family: t.family.clone(),
                    name: t.name.clone(),
                    made_by: made_by(t, &chains),
                    hooks,
                    rules: rules.len(),
                    refusals,
                }
            })
            .collect()
    }

    /// The interface names one table's rules mention (`iifname`/`oifname`,
    /// alone or in a set: `iifname { "br-wick", "br-guest" }`).
    pub fn interfaces_in(&self, family: &str, table: &str) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for m in self.rules_of(family, table).flat_map(|r| &r.expr).filter_map(|s| s.get("match")) {
            let key = m.get("left").and_then(|l| l.get("meta")).and_then(|meta| meta.get("key")).and_then(Value::as_str);
            if !matches!(key, Some("iifname" | "oifname")) {
                continue;
            }
            let right = m.get("right").unwrap_or(&Value::Null);
            let values = match right.get("set") {
                Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).collect(),
                _ => right.as_str().into_iter().collect::<Vec<_>>(),
            };
            for value in values {
                if !names.iter().any(|n| n == value) {
                    names.push(value.to_string());
                }
            }
        }
        names
    }

    /// The table (`table ip nm-shared-br-wick`) that turns away every new
    /// connection forwarded into this interface, if one does: a forward
    /// chain with a rule that says only "out through <interface>: reject"
    /// (or drop). NetworkManager's shared mode has one for its bridge, so
    /// nothing from outside the bridge can start a conversation into it.
    pub fn refuses_new_into(&self, interface: &str) -> Option<String> {
        let forward = |rule: &&Rule| {
            self.chains
                .iter()
                .any(|c| c.family == rule.family && c.table == rule.table && c.name == rule.chain && c.hook.as_deref() == Some("forward"))
        };
        self.rules.iter().filter(|r| !r.table.starts_with(OWN_PREFIX)).filter(forward).find_map(|rule| {
            let deciding: Vec<&Value> = rule.expr.iter().filter(|s| s.get("counter").is_none()).collect();
            let [only_match, verdict] = deciding.as_slice() else { return None };
            let out = rule.matches().into_iter().any(|(key, op, value)| key == "oifname" && op == "==" && value == interface);
            let refuses = verdict.get("reject").is_some() || verdict.get("drop").is_some();
            (out && refuses && only_match.get("match").is_some()).then(|| format!("table {} {}", rule.family, rule.table))
        })
    }

    /// Every rule that shares an address (masquerade), in any table.
    pub fn masquerades(&self) -> Vec<Masquerade> {
        self.rules
            .iter()
            .filter(|r| r.expr.iter().any(is_masquerade))
            .map(|r| {
                let source = r.matches().into_iter().find(|(key, op, _)| key == "ip saddr" && op == "==").map(|(_, _, value)| value);
                Masquerade { family: r.family.clone(), table: r.table.clone(), source, rule: r.shown() }
            })
            .collect()
    }
}

fn is_masquerade(statement: &Value) -> bool {
    statement.get("masquerade").is_some()
        || statement.get("xt").is_some_and(|xt| xt.get("name").and_then(Value::as_str) == Some("MASQUERADE"))
}

/// Who keeps a foreign table, as far as its names tell.
fn made_by(table: &Table, chains: &[&Chain]) -> String {
    if table.name.starts_with("nm-shared-") {
        return "NetworkManager's shared mode".to_string();
    }
    if table.name == "firewalld" {
        return "firewalld".to_string();
    }
    let mut makers: Vec<&str> = Vec::new();
    for chain in chains {
        let maker = if chain.name.starts_with("DOCKER") {
            "Docker"
        } else if chain.name.starts_with("ts-") {
            "Tailscale"
        } else if chain.name.starts_with("ufw") {
            "ufw"
        } else {
            continue;
        };
        if !makers.contains(&maker) {
            makers.push(maker);
        }
    }
    let iptables = ["filter", "nat", "mangle", "raw", "security"].contains(&table.name.as_str());
    match (makers.as_slice(), iptables) {
        ([], true) => "iptables rules (nft backend)".to_string(),
        ([], false) => "another program".to_string(),
        (list, true) => format!("{} (iptables, nft backend)", list.join(" and ")),
        (list, false) => list.join(" and "),
    }
}

impl Rule {
    /// The rule as a person reads it, close to how `nft list` prints it:
    /// `oifname "br-wick" reject`. Counters are left out.
    pub fn shown(&self) -> String {
        let words: Vec<String> = self.expr.iter().filter(|s| s.get("counter").is_none()).map(statement).collect();
        words.join(" ")
    }

    /// Does it drop or reject packets?
    pub fn refuses(&self) -> bool {
        self.expr.iter().any(|s| s.get("drop").is_some() || s.get("reject").is_some())
    }

    /// Every simple match: (what, operator, value), as
    /// `("oifname", "==", "br-wick")` or `("ip saddr", "==", "10.77.0.0/24")`.
    pub fn matches(&self) -> Vec<(String, String, String)> {
        self.expr
            .iter()
            .filter_map(|s| s.get("match"))
            .map(|m| {
                let op = m.get("op").and_then(Value::as_str).unwrap_or("==").to_string();
                (shown(m.get("left").unwrap_or(&Value::Null)), op, shown(m.get("right").unwrap_or(&Value::Null)))
            })
            .collect()
    }
}

/// One statement as nft prints it, roughly. Kinds this file does not know
/// are shown by their name.
fn statement(s: &Value) -> String {
    let Some((kind, body)) = s.as_object().and_then(|o| o.iter().next()) else { return shown(s) };
    match kind.as_str() {
        "match" => {
            let left = shown(body.get("left").unwrap_or(&Value::Null));
            let right = shown(body.get("right").unwrap_or(&Value::Null));
            match body.get("op").and_then(Value::as_str).unwrap_or("==") {
                "==" | "in" => format!("{left} {right}"),
                op => format!("{left} {op} {right}"),
            }
        }
        "jump" | "goto" => format!("{kind} {}", field(body, "target")),
        "xt" => format!("{} {} (iptables extension)", field(body, "type"), field(body, "name")),
        "dnat" | "snat" => {
            let port = body.get("port").map(|p| format!(":{}", shown(p))).unwrap_or_default();
            format!("{kind} to {}{port}", shown(body.get("addr").unwrap_or(&Value::Null)))
        }
        "limit" => format!("limit rate {}/{}", shown(body.get("rate").unwrap_or(&Value::Null)), field(body, "per")),
        "set" => format!("{} @{}", field(body, "op"), field(body, "set").trim_start_matches('@')),
        other => other.to_string(),
    }
}

/// An expression as nft prints it, roughly: `iifname`, `ip saddr`,
/// `10.77.0.0/24`, `{ established, related }`.
fn shown(e: &Value) -> String {
    match e {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        Value::Array(list) => list.iter().map(shown).collect::<Vec<_>>().join(","),
        Value::Object(o) => {
            let Some((kind, body)) = o.iter().next() else { return String::new() };
            match kind.as_str() {
                "meta" => field(body, "key"),
                "payload" if body.get("protocol").is_some() => format!("{} {}", field(body, "protocol"), field(body, "field")),
                "ct" => format!("ct {}", field(body, "key")),
                "prefix" => {
                    format!("{}/{}", shown(body.get("addr").unwrap_or(&Value::Null)), shown(body.get("len").unwrap_or(&Value::Null)))
                }
                "range" => body.as_array().map(|r| r.iter().map(shown).collect::<Vec<_>>().join("-")).unwrap_or_default(),
                "set" => match body {
                    Value::Array(list) => format!("{{ {} }}", list.iter().map(shown).collect::<Vec<_>>().join(", ")),
                    one => shown(one),
                },
                "&" | "|" | "^" => {
                    body.as_array().map(|r| r.iter().map(shown).collect::<Vec<_>>().join(&format!(" {kind} "))).unwrap_or_default()
                }
                other => other.to_string(),
            }
        }
    }
}

/// Where a wick table stands on the machine, before a plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loaded {
    /// Neither loaded nor written.
    #[default]
    Absent,
    /// Loaded, and its file is there.
    Loaded,
    /// Its file is there, but the table is not loaded (a restart with
    /// nothing loading it at boot).
    FileOnly,
    /// Loaded, but its file is missing: an undo could not put it back.
    WithoutFile,
}

/// Where this table stands: from the ruleset and its file's text.
pub fn loaded(ruleset: &Ruleset, own: &OwnTable, file: Option<&str>) -> Loaded {
    match (ruleset.has_table(FAMILY, own.name), file.is_some()) {
        (true, true) => Loaded::Loaded,
        (true, false) => Loaded::WithoutFile,
        (false, true) => Loaded::FileOnly,
        (false, false) => Loaded::Absent,
    }
}

/// Why a plan for this table cannot be undone exactly, if it cannot: the
/// table is loaded but wick has no file for it.
pub fn cannot_undo(own: &OwnTable, now: Loaded) -> Option<Problem> {
    (now == Loaded::WithoutFile).then(|| {
        Problem::general(format!(
            "{} is loaded, but its file {} is missing, so an undo could not put it back as it is. Put the file back, or remove the table by hand (nft delete table {FAMILY} {}), then plan again.",
            own.shown(),
            own.file,
            own.name
        ))
    })
}

/// The longest rule comment wick writes (nftables keeps at most 128 bytes
/// of a comment).
pub const LONGEST_COMMENT: usize = 120;

/// One chain of a wick table, written rule by rule, each rule with the
/// reason for it as its comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewChain {
    name: &'static str,
    head: String,
    rules: Vec<String>,
}

impl NewChain {
    /// `head` is the base chain line without its `;` ends, as nft reads it:
    /// `type filter hook input priority filter; policy drop`.
    pub fn new(name: &'static str, head: &str) -> NewChain {
        NewChain { name, head: head.to_string(), rules: Vec::new() }
    }

    /// Add one rule, built only from checked values, and why it is there,
    /// in plain words. The reason loses `"`, `\` and control characters and
    /// is cut to [`LONGEST_COMMENT`], so it cannot end the comment early.
    pub fn rule(&mut self, rule: &str, why: &str) {
        let why: String =
            why.chars().filter(|c| !c.is_control() && *c != '"' && *c != '\\').collect::<String>().chars().take(LONGEST_COMMENT).collect();
        self.rules.push(format!("{rule} comment \"{why}\""));
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The chain as it goes inside its table's braces.
    pub fn text(&self) -> String {
        let mut text = format!("\tchain {} {{\n\t\t{};\n", self.name, self.head);
        for rule in &self.rules {
            text.push_str(&format!("\t\t{rule}\n"));
        }
        text.push_str("\t}\n");
        text
    }
}

/// The whole file for one table: a header, the two lines that make
/// `nft -f` replace only this table, and the table. `body` is what goes
/// inside the table's braces, one line per declaration or rule.
pub fn table_text(own: &OwnTable, job_title: &str, body: &str) -> String {
    let name = own.name;
    format!(
        "# Written by wick-router ({job_title}). wickd rewrites this file; change it on the {job_title} page.\n\
         # nft -f reads it as one transaction: the next two lines remove only this table, the block builds it again.\n\
         table {FAMILY} {name}\n\
         delete table {FAMILY} {name}\n\
         table {FAMILY} {name} {{\n{body}}}\n"
    )
}

/// The two steps that put a table's new text in place.
///
/// 1. Write a scratch copy and check it with `nft -c -f` (it loads
///    nothing). A failing check stops the plan before anything changed.
/// 2. Write the live file and load it with `nft -f`: one transaction that
///    replaces only this table. Undo: the applier puts the old file back
///    first, then the old table is loaded again from it, or, when no table
///    was loaded before, the new one is removed (`nft destroy table`).
pub fn load(own: &OwnTable, text: &str, now: Loaded, says: &str, notice: &str) -> Vec<Step> {
    let check = Step::new(format!("Check the new rules for {} with nft, without loading them", own.shown()))
        .run(Command::write_file(own.check_file, text))
        .run(Command::program("nft", &["-c", "-f", own.check_file]));
    let step = Step::new(says).run(Command::write_file(own.file, text)).run(Command::program("nft", &["-f", own.file]));
    let step = match now {
        Loaded::Loaded => step.undo(Command::program("nft", &["-f", own.file])),
        Loaded::Absent | Loaded::FileOnly | Loaded::WithoutFile => step.undo(destroy(own)),
    };
    vec![check, step.notice(notice)]
}

/// The step that removes a table and its file. Undo: the applier puts the
/// file back, then the table is loaded from it again (if it was loaded).
pub fn unload(own: &OwnTable, now: Loaded, says: &str, notice: &str) -> Vec<Step> {
    let step = Step::new(says).run(destroy(own)).run(Command::remove_file(own.file)).notice(notice);
    match now {
        Loaded::Loaded => vec![step.undo(Command::program("nft", &["-f", own.file]))],
        Loaded::FileOnly | Loaded::WithoutFile => vec![step],
        Loaded::Absent => Vec::new(),
    }
}

/// `nft destroy table inet <name>`: removes it, and does not fail when it
/// is already gone.
fn destroy(own: &OwnTable) -> Command {
    Command::program("nft", &["destroy", "table", FAMILY, own.name])
}

/// Every rule comment in a file wick wrote, in order (`comment "..."`).
pub fn comments_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
        if let Some((_, rest)) = line.split_once("comment \"") {
            if let Some((comment, _)) = rest.split_once('"') {
                found.push(comment.to_string());
            }
        }
    }
    found
}

/// The comment of the first running rule whose statements no line of the
/// file with the same comment agrees with ([`body_agrees`]).
fn changed_by_hand(running: &[&Rule], text: &str) -> Option<String> {
    let lines = rule_lines(text);
    running.iter().find_map(|rule| {
        let comment = rule.comment.as_ref()?;
        let agrees = lines.iter().filter(|(c, _)| c == comment).any(|(_, statements)| body_agrees(rule, statements));
        (!agrees).then(|| comment.clone())
    })
}

/// Every rule line of a file wick wrote, as `(comment, statements)`: the
/// statements are the line's text before its comment.
fn rule_lines(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
        if let Some((statements, rest)) = line.split_once("comment \"") {
            if let Some((comment, _)) = rest.split_once('"') {
                found.push((comment.to_string(), statements.trim().to_string()));
            }
        }
    }
    found
}

/// The verdicts nftables has: words that only ever end a rule, never a
/// value a rule matches.
const VERDICTS: [&str; 7] = ["accept", "drop", "reject", "return", "jump", "goto", "queue"];

/// Does a running rule still say what its line in the file says (round-3
/// judging WB3-13)? Three checks, each on what nftables keeps as written:
///
/// - the same verdicts (`accept`, `drop`, `jump <chain>`...): a rule
///   turned from drop to accept by hand is caught;
/// - every quoted name in the line (an interface, a log prefix) is a text
///   in the running rule;
/// - every number and address in the line (a port, a range's ends, a
///   prefix and its length, a mark in hex) is in the running rule, so a
///   door moved or a match removed by hand is caught.
///
/// A match added by hand that holds nothing of the line's is not caught
/// (it only narrows the rule). A running rule with no statements at all is
/// not judged: nftables never lists one, only hand-made test answers do.
pub fn body_agrees(rule: &Rule, statements: &str) -> bool {
    if rule.expr.is_empty() {
        return true;
    }
    let mut running = Leaves::default();
    rule.expr.iter().for_each(|statement| running.collect(statement));
    running.verdicts.sort();
    let line = LineValues::read(statements);
    let running_addresses: Vec<IpAddr> = running.texts.iter().filter_map(|s| s.parse().ok()).collect();
    line.verdicts == running.verdicts
        && line.names.iter().all(|q| running.texts.contains(q))
        && line.numbers.iter().all(|n| running.numbers.contains(n))
        && line.addresses.iter().all(|a| running_addresses.contains(a))
}

/// What a running rule's JSON holds: its verdicts, and every text and
/// number anywhere in it.
#[derive(Default)]
struct Leaves {
    verdicts: Vec<String>,
    texts: Vec<String>,
    numbers: Vec<u64>,
}

impl Leaves {
    fn collect(&mut self, value: &Value) {
        match value {
            Value::String(text) => self.texts.push(text.clone()),
            Value::Number(number) => self.numbers.extend(number.as_u64()),
            Value::Array(items) => items.iter().for_each(|item| self.collect(item)),
            Value::Object(map) => {
                for (key, inner) in map {
                    if VERDICTS.contains(&key.as_str()) {
                        let target = inner.get("target").and_then(Value::as_str).map(|t| format!(" {t}")).unwrap_or_default();
                        self.verdicts.push(format!("{key}{target}"));
                    }
                    self.collect(inner);
                }
            }
            Value::Bool(_) | Value::Null => {}
        }
    }
}

/// What a rule line in a file holds: its verdicts (with a jump's chain),
/// its names (quoted, or a set's `@name`), its numbers (decimal or hex)
/// and its addresses (a prefix's as its network, as the kernel keeps it).
#[derive(Default)]
struct LineValues {
    verdicts: Vec<String>,
    names: Vec<String>,
    numbers: Vec<u64>,
    addresses: Vec<IpAddr>,
}

impl LineValues {
    fn read(statements: &str) -> LineValues {
        let mut values = LineValues::default();
        let mut outside = String::new();
        for (i, part) in statements.split('"').enumerate() {
            if i % 2 == 1 {
                values.names.push(part.to_string());
            } else {
                outside.push(' ');
                outside.push_str(part);
            }
        }
        let words: Vec<&str> = outside.split(|c: char| c.is_whitespace() || "{},[]()".contains(c)).filter(|w| !w.is_empty()).collect();
        for (at, word) in words.iter().enumerate() {
            if VERDICTS.contains(word) {
                let target = matches!(*word, "jump" | "goto").then(|| words.get(at + 1)).flatten();
                values.verdicts.push(target.map_or_else(|| word.to_string(), |t| format!("{word} {t}")));
            } else if word.starts_with('@') {
                values.names.push(word.to_string());
            } else {
                values.read_value(word);
            }
        }
        values.verdicts.sort();
        values
    }

    /// One word: a number (`22`, `0x08000000`), an address with or without
    /// its length or door (`10.77.0.0/24`, `fe80::/10`, `10.77.0.50:443`),
    /// a range of numbers (`3074-3076`) or a rate (`1000/second`). Other
    /// words (names nftables knows) are left out.
    fn read_value(&mut self, word: &str) {
        if let Some(number) = number_of(word) {
            self.numbers.push(number);
        } else if let Ok(address) = word.parse::<IpAddr>() {
            self.addresses.push(address);
        } else if let Some((address, length)) =
            word.split_once('/').and_then(|(a, l)| Some((a.parse::<IpAddr>().ok()?, l.parse::<u8>().ok()?)))
        {
            // The kernel keeps a prefix as its network, and a whole-length
            // one (`/32`, `/128`) as a plain address.
            self.addresses.push(network_of(address, length));
            if u32::from(length) < full_length(address) {
                self.numbers.push(u64::from(length));
            }
        } else if let Some((left, right)) = word.split_once('/') {
            self.read_value(left);
            self.read_value(right);
        } else if let Some((low, high)) = word.split_once('-').filter(|(l, h)| number_of(l).is_some() && number_of(h).is_some()) {
            self.read_value(low);
            self.read_value(high);
        } else if let Some((address, door)) = word.rsplit_once(':').filter(|(a, d)| a.contains('.') && number_of(d).is_some()) {
            self.read_value(address);
            self.read_value(door);
        } else if let Some(door) = word.strip_prefix(':') {
            self.read_value(door);
        }
    }
}

/// How many bits an address of this family has.
fn full_length(address: IpAddr) -> u32 {
    match address {
        IpAddr::V4(_) => 32,
        IpAddr::V6(_) => 128,
    }
}

/// The network of a prefix: its address with the host bits cleared.
fn network_of(address: IpAddr, length: u8) -> IpAddr {
    let host_bits = full_length(address).saturating_sub(u32::from(length));
    match address {
        IpAddr::V4(v4) => IpAddr::V4(std::net::Ipv4Addr::from(u32::from(v4) & u32::MAX.checked_shl(host_bits).unwrap_or(0))),
        IpAddr::V6(v6) => IpAddr::V6(std::net::Ipv6Addr::from(u128::from(v6) & u128::MAX.checked_shl(host_bits).unwrap_or(0))),
    }
}

/// A decimal or `0x` hex number, as nftables writes them.
fn number_of(word: &str) -> Option<u64> {
    match word.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None if word.chars().all(|c| c.is_ascii_digit()) => word.parse().ok(),
        None => None,
    }
}

/// What differs between a wick table as it runs and its file, in a
/// sentence; `None` when they agree. Every rule wick writes has a comment,
/// so a rule added by hand (no comment) or one removed shows up here, and
/// a rule changed by hand under its own comment ([`body_agrees`]).
pub fn drift(ruleset: &Ruleset, own: &OwnTable, file: Option<&str>) -> Option<String> {
    let running: Vec<&Rule> = ruleset.rules_of(FAMILY, own.name).collect();
    match (ruleset.has_table(FAMILY, own.name), file) {
        (false, None) => None,
        (true, None) => Some(format!("{} is loaded, but its file {} is missing.", own.shown(), own.file)),
        (false, Some(_)) => Some(format!(
            "The file {} is there, but its table is not loaded: after a restart nothing loaded it (see \"Loaded at boot\").",
            own.file
        )),
        (true, Some(text)) => {
            let mut wanted = comments_in(text);
            let mut have: Vec<String> = running.iter().filter_map(|r| r.comment.clone()).collect();
            wanted.sort();
            have.sort();
            let unmarked = running.iter().filter(|r| r.comment.is_none()).count();
            if wanted == have && unmarked == 0 {
                changed_by_hand(&running, text).map(|comment| {
                    format!(
                        "The rule \"{comment}\" of {} runs other statements than its file says: someone changed it by hand. Applying again puts the file's rules back.",
                        own.shown()
                    )
                })
            } else {
                Some(format!(
                    "{} runs {} rules, but its file has {}: someone changed the running table by hand. Applying again puts the file's rules back.",
                    own.shown(),
                    running.len(),
                    wanted.len()
                ))
            }
        }
    }
}

/// What a firewall way knows about its own table after a look: the whole
/// ruleset, its file, where the table stands, whether it drifted, and
/// whether it loads at boot. Every firewall way asks the same three looks
/// ([`table_looks`]) and reads them with [`see_table`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableState {
    /// `None` when `nft -j list ruleset` could not be read (no root).
    pub ruleset: Option<Ruleset>,
    pub file: Option<String>,
    pub loaded: Loaded,
    pub drift: Option<String>,
    pub at_boot: bool,
    /// What could not be read, in sentences.
    pub notes: Vec<String>,
}

impl TableState {
    /// Is the table loaded in the kernel now?
    pub fn running(&self) -> bool {
        matches!(self.loaded, Loaded::Loaded | Loaded::WithoutFile)
    }
}

/// The three looks every firewall way asks about its own table.
pub fn table_looks(own: &OwnTable) -> Vec<Look> {
    vec![ruleset(), Look::file(own.file), Look::file(BOOT_FILE)]
}

/// Read the answers to [`table_looks`].
pub fn see_table(own: &OwnTable, answers: &wick_core::Answers) -> TableState {
    use wick_core::Answer;
    let mut state = TableState::default();
    match answers.get(&ruleset()) {
        Some(Answer::Text(text)) => match parse_ruleset(text) {
            Ok(ruleset) => state.ruleset = Some(ruleset),
            Err(why) => state.notes.push(why),
        },
        Some(Answer::Failed(why)) => state.notes.push(format!("The running firewall rules could not be read (it needs root): {why}")),
        _ => {}
    }
    match answers.get(&Look::file(own.file)) {
        Some(Answer::Text(text)) => state.file = Some(text.clone()),
        Some(Answer::Failed(why)) => state.notes.push(format!("{} could not be read: {why}", own.file)),
        _ => {}
    }
    state.at_boot = loads_at_boot(answers.text(&Look::file(BOOT_FILE)));
    if let Some(ruleset) = &state.ruleset {
        state.loaded = loaded(ruleset, own, state.file.as_deref());
        state.drift = drift(ruleset, own, state.file.as_deref());
    }
    state
}

/// Why no plan for this table can be made now, if none can: the running
/// rules could not be read (so an undo could not be exact), or the table is
/// loaded without its file.
pub fn plan_problems(own: &OwnTable, state: &TableState) -> Vec<Problem> {
    if state.ruleset.is_none() {
        return vec![Problem::general(format!(
            "The running firewall rules could not be read (nft -j list ruleset needs root), so a change to {} could not be undone exactly. Nothing can be planned until wickd can read them.",
            own.shown()
        ))];
    }
    cannot_undo(own, state.loaded).into_iter().collect()
}

/// The plan that makes the table hold `text`: nothing when it already does
/// (same file, loaded, no drift), else [`load`].
pub fn plan_load(own: &OwnTable, state: &TableState, text: &str, says: &str, notice: &str) -> wick_core::Plan {
    if state.file.as_deref() == Some(text) && state.loaded == Loaded::Loaded && state.drift.is_none() {
        return wick_core::Plan::empty();
    }
    wick_core::Plan::new(load(own, text, state.loaded, says, notice))
}

/// The plan that removes the table: nothing when there is none.
pub fn plan_unload(own: &OwnTable, state: &TableState, says: &str, notice: &str) -> wick_core::Plan {
    wick_core::Plan::new(unload(own, state.loaded, says, notice))
}

/// Does the boot file load wick's tables (holds [`BOOT_LINE`])?
pub fn loads_at_boot(boot_file: Option<&str>) -> bool {
    boot_file.is_some_and(|text| text.lines().map(str::trim).any(|line| line == BOOT_LINE))
}

// ------------------------------------------------ the state view (ST-2)

/// `nft -j list ruleset`: every rule of every firewall table, wick's
/// (`wick_*`, one a job) and the other programs'. A rule may name a
/// device's address, so its text is personal.
pub static FIREWALL: state::Table = super::machine_table(
    [
        "firewall",
        "The firewall",
        "nft -j list ruleset",
        "one rule: the table and chain it is in, what it is for, and what it matches and does",
    ],
    &[
        state::Column { key: "table", plain: "Table", expert: "family and name", shown: state::Shown::Open },
        state::Column { key: "chain", plain: "Chain", expert: "chain", shown: state::Shown::Open },
        state::Column { key: "for", plain: "What it is for", expert: "comment", shown: state::Shown::Open },
        state::Column { key: "rule", plain: "Rule", expert: "expr, as nft prints it", shown: state::Shown::Personal },
    ],
    &super::read_at_look("ruleset", "parse_ruleset"),
    file!(),
);

/// The rows of [`FIREWALL`], from `nft -j list ruleset`'s answer.
pub fn firewall_rows(text: &str) -> Result<Vec<state::Row>, String> {
    let ruleset = parse_ruleset(text)?;
    let row = |r: &Rule| {
        state::Row::new()
            .cell("table", format!("{} {}", r.family, r.table))
            .cell("chain", r.chain.clone())
            .cell("for", super::or_dash(r.comment.clone()))
            .cell("rule", r.shown())
    };
    Ok(ruleset.rules.iter().map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    const TEST: OwnTable =
        OwnTable { name: "wick_test", file: "/etc/wick/nftables/wick_test.nft", check_file: "/etc/wick/nftables/wick_test.check" };

    fn board() -> Ruleset {
        parse_ruleset(&fixture("nft-ruleset.json")).unwrap_or_default()
    }

    /// Do two rulesets hold the very same rules in memory, not two copies?
    fn share_one_copy(a: &Ruleset, b: &Ruleset) -> bool {
        std::ptr::eq(a.rules.as_ptr(), b.rules.as_ptr()) && std::ptr::eq(a.tables.as_ptr(), b.tables.as_ptr())
    }

    #[test]
    fn a_copy_of_a_ruleset_shares_its_rules_instead_of_copying_them() {
        // RQ-H3: every job keeps the ruleset in what it saw, and what a job
        // saw is copied; each copy used to be a deep copy of every rule's
        // JSON (265 KB for the board's 15 KB ruleset).
        let read = board();
        let copy = read.clone();
        assert!(!read.rules.is_empty());
        assert!(share_one_copy(&read, &copy), "a copy points at the same rules");
        assert_eq!(read, copy);
    }

    #[test]
    fn reading_the_same_text_again_hands_back_the_ruleset_already_read() {
        // RQ-M1: fourteen jobs read the same `nft -j list ruleset` answer in
        // one look, and a look runs again under the lifecycle's lock; each
        // used to parse it again and keep its own copy.
        let text = fixture("nft-ruleset.json");
        let first = parse_ruleset(&text).unwrap_or_default();
        let again = parse_ruleset(&text).unwrap_or_default();
        assert!(share_one_copy(&first, &again), "the second read is the first one, shared");
        let other = parse_ruleset(&text.replacen("nm-shared-br-wick", "nm-shared-br-wifi", 1)).unwrap_or_default();
        assert!(!share_one_copy(&first, &other), "other text is read for itself");
        assert_ne!(first.tables, other.tables);
    }

    #[test]
    fn the_boards_ruleset_reads_with_every_table() {
        let r = board();
        assert_eq!(r.version.as_deref(), Some("1.0.9"));
        let names: Vec<String> = r.tables.iter().map(|t| format!("{} {}", t.family, t.name)).collect();
        assert_eq!(names, ["ip nm-shared-br-wick", "ip filter", "ip nat", "ip6 filter"]);
        let forward = r.chains.iter().find(|c| c.table == "nm-shared-br-wick" && c.name == "filter_forward");
        assert!(forward.is_some_and(|c| c.hook.as_deref() == Some("forward") && c.priority == Some(0)));
    }

    #[test]
    fn foreign_tables_say_who_made_them() {
        let foreign = board().foreign();
        let by: Vec<&str> = foreign.iter().map(|f| f.made_by.as_str()).collect();
        assert_eq!(
            by,
            [
                "NetworkManager's shared mode",
                "Docker and Tailscale (iptables, nft backend)",
                "Docker and Tailscale (iptables, nft backend)",
                "Tailscale (iptables, nft backend)"
            ]
        );
        assert_eq!(foreign[0].refusals, 2, "NetworkManager rejects what is not the bridge's own");
        assert!(foreign[0].hooks.contains(&"forward (filter, policy accept)".to_string()));
    }

    #[test]
    fn networkmanager_turns_away_new_connections_into_its_bridge() {
        let r = board();
        assert_eq!(r.refuses_new_into("br-wick").as_deref(), Some("table ip nm-shared-br-wick"));
        assert_eq!(r.refuses_new_into("docker0"), None);
    }

    #[test]
    fn masquerades_are_found_with_their_source() {
        let found = board().masquerades();
        assert!(found.iter().any(|m| m.table == "nm-shared-br-wick" && m.source.as_deref() == Some("10.77.0.0/24")));
        assert!(found.iter().any(|m| m.table == "nat" && m.source.as_deref() == Some("172.17.0.0/16")));
    }

    #[test]
    fn a_rule_reads_like_nft_prints_it() {
        let r = board();
        let shown: Vec<String> = r.rules_of("ip", "nm-shared-br-wick").map(Rule::shown).collect();
        assert_eq!(shown[0], "ip saddr 10.77.0.0/24 ip daddr != 10.77.0.0/24 masquerade");
        assert_eq!(shown[1], "ip daddr 10.77.0.0/24 oifname br-wick ct state { established, related } accept");
        assert_eq!(shown[5], "oifname br-wick reject");
        assert!(r.interfaces_in("ip", "filter").contains(&"docker0".to_string()));
        let set = parse_ruleset(
            r#"{"nftables": [{"rule": {"family": "inet", "table": "t", "chain": "c", "expr": [{"match": {"op": "==", "left": {"meta": {"key": "iifname"}}, "right": {"set": ["br-wick", "br-guest"]}}}]}}]}"#,
        )
        .unwrap_or_default();
        assert_eq!(set.interfaces_in("inet", "t"), ["br-wick", "br-guest"], "names inside a set count one by one");
    }

    #[test]
    fn output_that_is_not_json_is_a_sentence_not_a_crash() {
        assert!(parse_ruleset("Error: Could not process rule: Operation not permitted").is_err_and(|e| e.starts_with("Could not read")));
        assert!(parse_ruleset("{}").is_err());
    }

    #[test]
    fn set_elements_keep_their_counters() {
        let text = r#"{"nftables": [{"set": {"family": "inet", "table": "wick_usage", "name": "sent4", "type": "ipv4_addr", "handle": 2, "size": 1024, "flags": ["dynamic"], "elem": [{"elem": {"val": "10.77.0.203", "counter": {"packets": 12, "bytes": 3456}}}, "10.77.0.9"]}}]}"#;
        let r = parse_ruleset(text).unwrap_or_default();
        let set = r.set("inet", "wick_usage", "sent4").map(|s| s.elements.clone()).unwrap_or_default();
        assert_eq!(set[0], Element { value: "10.77.0.203".into(), packets: Some(12), bytes: Some(3456) });
        assert_eq!(set[1].bytes, None);
    }

    #[test]
    fn loading_checks_a_scratch_copy_first_then_replaces_the_table_in_one_step() {
        let text = table_text(&TEST, "Test", "\tchain input {\n\t}\n");
        assert!(text.contains("table inet wick_test\ndelete table inet wick_test\ntable inet wick_test {\n"));
        let steps = load(&TEST, &text, Loaded::Absent, "Load it", "nothing");
        let shown = |s: &Step| s.commands.iter().map(Command::short).collect::<Vec<_>>();
        assert_eq!(
            shown(&steps[0]),
            ["write /etc/wick/nftables/wick_test.check (8 lines)", "nft -c -f /etc/wick/nftables/wick_test.check"]
        );
        assert!(steps[0].undo.is_empty(), "a check changes nothing; the applier removes the scratch copy");
        assert_eq!(shown(&steps[1]), ["write /etc/wick/nftables/wick_test.nft (8 lines)", "nft -f /etc/wick/nftables/wick_test.nft"]);
        assert_eq!(steps[1].undo[0].shown(), "nft destroy table inet wick_test", "no table before: undo removes it");
        let again = load(&TEST, &text, Loaded::Loaded, "Load it", "nothing");
        assert_eq!(again[1].undo[0].shown(), "nft -f /etc/wick/nftables/wick_test.nft", "a table before: undo loads the old file again");
    }

    #[test]
    fn unloading_removes_the_table_and_its_file_and_undo_loads_it_back() {
        let steps = unload(&TEST, Loaded::Loaded, "Remove it", "nothing");
        let commands: Vec<String> = steps[0].commands.iter().map(Command::shown).collect();
        assert_eq!(commands, ["nft destroy table inet wick_test", "remove /etc/wick/nftables/wick_test.nft"]);
        assert_eq!(steps[0].undo[0].shown(), "nft -f /etc/wick/nftables/wick_test.nft");
        assert!(unload(&TEST, Loaded::Absent, "Remove it", "nothing").is_empty());
    }

    #[test]
    fn a_loaded_table_without_its_file_cannot_be_undone_exactly() {
        let r = parse_ruleset(r#"{"nftables": [{"table": {"family": "inet", "name": "wick_test", "handle": 1}}]}"#).unwrap_or_default();
        let now = loaded(&r, &TEST, None);
        assert_eq!(now, Loaded::WithoutFile);
        assert!(cannot_undo(&TEST, now).is_some_and(|p| p.says.contains("missing")));
        assert_eq!(cannot_undo(&TEST, Loaded::Loaded), None);
    }

    #[test]
    fn a_rule_added_by_hand_is_drift() {
        let file = table_text(&TEST, "Test", "\tchain input {\n\t\tiifname \"lo\" accept comment \"itself\"\n\t}\n");
        let running = |extra: &str| {
            parse_ruleset(&format!(
                r#"{{"nftables": [{{"table": {{"family": "inet", "name": "wick_test"}}}}, {{"rule": {{"family": "inet", "table": "wick_test", "chain": "input", "expr": [{{"match": {{"op": "==", "left": {{"meta": {{"key": "iifname"}}}}, "right": "lo"}}}}, {{"accept": null}}], "comment": "itself"}}}}{extra}]}}"#
            ))
            .unwrap_or_default()
        };
        assert_eq!(drift(&running(""), &TEST, Some(&file)), None);
        let by_hand = running(r#", {"rule": {"family": "inet", "table": "wick_test", "chain": "input", "expr": [{"accept": null}]}}"#);
        assert!(drift(&by_hand, &TEST, Some(&file)).is_some_and(|d| d.contains("runs 2 rules, but its file has 1")));
        assert!(drift(&Ruleset::default(), &TEST, Some(&file)).is_some_and(|d| d.contains("not loaded")));
    }

    /// One running rule as `nft -j list ruleset` shows it (synthetic, from
    /// the schema in libnftables-json(5)).
    fn rule_with(expr: serde_json::Value) -> Rule {
        Rule {
            family: "inet".into(),
            table: "wick_test".into(),
            chain: "input".into(),
            expr: expr.as_array().cloned().unwrap_or_default(),
            comment: Some("x".into()),
        }
    }

    fn port_rule(interface: &str, port: u64, verdict: &str) -> Rule {
        rule_with(serde_json::json!([
            { "match": { "op": "==", "left": { "meta": { "key": "iifname" } }, "right": interface } },
            { "match": { "op": "==", "left": { "payload": { "protocol": "tcp", "field": "dport" } }, "right": port } },
            { verdict: null }
        ]))
    }

    /// WB3-13: a rule changed by hand under its own comment.
    #[test]
    fn a_rule_changed_by_hand_under_its_own_comment_is_caught_by_its_statements() {
        let line = "iifname \"br-wick\" tcp dport 22 accept";
        assert!(body_agrees(&port_rule("br-wick", 22, "accept"), line), "as written");
        assert!(!body_agrees(&port_rule("br-wick", 22, "drop"), line), "the verdict turned");
        assert!(!body_agrees(&port_rule("br-wick", 2222, "accept"), line), "the door moved");
        assert!(!body_agrees(&port_rule("wlan0", 22, "accept"), line), "another interface");
        let broadened = rule_with(serde_json::json!([
            { "match": { "op": "==", "left": { "payload": { "protocol": "tcp", "field": "dport" } }, "right": 22 } },
            { "accept": null }
        ]));
        assert!(!body_agrees(&broadened, line), "a match removed: the rule now lets in every interface");
        let jump = |target: &str| rule_with(serde_json::json!([{ "jump": { "target": target } }]));
        assert!(body_agrees(&jump("guests"), "jump guests") && !body_agrees(&jump("home"), "jump guests"));
        assert!(body_agrees(&rule_with(serde_json::json!([])), line), "no statements: only a hand-made answer, not judged");
    }

    #[test]
    fn what_nftables_keeps_differently_from_the_file_is_still_the_same_rule() {
        let prefix = rule_with(serde_json::json!([
            { "match": { "op": "==", "left": { "payload": { "protocol": "ip", "field": "saddr" } }, "right": { "prefix": { "addr": "10.77.0.0", "len": 24 } } } },
            { "match": { "op": "==", "left": { "payload": { "protocol": "ip", "field": "daddr" } }, "right": "10.77.0.50" } },
            { "accept": null }
        ]));
        assert!(body_agrees(&prefix, "ip saddr 10.77.0.1/24 ip daddr 10.77.0.50/32 accept"), "a prefix as its network, /32 as an address");
        let mark = rule_with(serde_json::json!([
            { "match": { "op": "==", "left": { "&": [{ "meta": { "key": "mark" } }, 117440512] }, "right": 16777216 } },
            { "match": { "op": "!=", "left": { "meta": { "key": "oifname" } }, "right": "wg0" } },
            { "drop": null }
        ]));
        assert!(body_agrees(&mark, "meta mark & 0x07000000 == 0x01000000 oifname != \"wg0\" drop"), "hex in the file, decimal in JSON");
        let door = rule_with(serde_json::json!([
            { "match": { "op": "==", "left": { "payload": { "protocol": "tcp", "field": "dport" } }, "right": { "range": [3074, 3076] } } },
            { "dnat": { "family": "ip", "addr": "10.77.0.50", "port": 80 } }
        ]));
        assert!(body_agrees(&door, "tcp dport 3074-3076 dnat ip to 10.77.0.50:80"), "a range and an address with its door");
        assert!(!body_agrees(&door, "tcp dport 3074-3076 dnat ip to 10.77.0.50:81"), "the door it forwards to moved");
        let limited = rule_with(serde_json::json!([
            { "match": { "op": "==", "left": { "payload": { "protocol": "icmp", "field": "type" } }, "right": "echo-request" } },
            { "limit": { "rate": 1000, "per": "second", "burst": 5 } },
            { "counter": { "packets": 12, "bytes": 960 } },
            { "accept": null }
        ]));
        assert!(
            body_agrees(&limited, "icmp type echo-request limit rate 1000/second counter accept"),
            "defaults and counters nftables adds"
        );
        let v6 = rule_with(serde_json::json!([
            { "match": { "op": "==", "left": { "payload": { "protocol": "ip6", "field": "saddr" } }, "right": { "set": [{ "prefix": { "addr": "::ffff:0.0.0.0", "len": 96 } }, "::1"] } } },
            { "drop": null }
        ]));
        assert!(body_agrees(&v6, "ip6 saddr { ::ffff:0:0/96, ::1/128 } drop"), "IPv6 written two ways is one address");
    }

    #[test]
    fn a_table_whose_rule_was_changed_by_hand_has_drifted() {
        let file = table_text(&TEST, "Test", "\tchain input {\n\t\tiifname \"lo\" accept comment \"itself\"\n\t}\n");
        let running = |verdict: &str| {
            parse_ruleset(&format!(
                r#"{{"nftables": [{{"table": {{"family": "inet", "name": "wick_test"}}}}, {{"rule": {{"family": "inet", "table": "wick_test", "chain": "input", "expr": [{{"match": {{"op": "==", "left": {{"meta": {{"key": "iifname"}}}}, "right": "lo"}}}}, {{"{verdict}": null}}], "comment": "itself"}}}}]}}"#
            ))
            .unwrap_or_default()
        };
        assert_eq!(drift(&running("accept"), &TEST, Some(&file)), None);
        assert!(drift(&running("drop"), &TEST, Some(&file)).is_some_and(|d| d.contains("The rule \"itself\"") && d.contains("by hand")));
    }

    #[test]
    fn a_rules_reason_can_never_end_its_comment_early() {
        let mut chain = NewChain::new("input", "type filter hook input priority filter; policy drop");
        chain.rule("iifname \"lo\" accept", "say \"hi\"\\\n accept");
        assert_eq!(chain.text(), "\tchain input {\n\t\ttype filter hook input priority filter; policy drop;\n\t\tiifname \"lo\" accept comment \"say hi accept\"\n\t}\n");
        assert_eq!(comments_in(&chain.text()), ["say hi accept"]);
    }

    #[test]
    fn logged_drops_are_read_from_the_kernels_journal_lines_and_others_skipped() {
        let found = drops(&fixture("journalctl-kernel-drops.txt")).unwrap_or_default();
        assert_eq!(found.len(), 3, "the line that is not wick's is skipped");
        assert_eq!(found[0].tag, "in");
        assert_eq!(found[0].inbound.as_deref(), Some("wlx020000000a90"));
        assert_eq!(found[0].outbound, None, "OUT= is empty for a knock on the router");
        assert_eq!(found[0].from, "198.51.100.7".parse().ok());
        assert_eq!((found[0].protocol.as_deref(), found[0].door), (Some("TCP"), Some(23)));
        assert_eq!(found[2].tag, "camera-out");
        assert_eq!(found[2].outbound.as_deref(), Some("wlx020000000a90"));
        assert_eq!(found[0].at, Some(1_796_090_000));
        let forged = r#"{"MESSAGE": "wick-drop x\"y: IN=a;b SRC=not-an-address DPT=99999 PROTO=<b>", "SYSLOG_IDENTIFIER": "kernel"}"#;
        let odd = drops(forged).unwrap_or_default();
        assert_eq!((odd[0].tag.as_str(), &odd[0].inbound, odd[0].from, odd[0].door, &odd[0].protocol), ("?", &None, None, None, &None));
    }

    #[test]
    fn the_boot_file_must_hold_the_exact_include_line() {
        assert!(loads_at_boot(Some("#!/usr/sbin/nft -f\nflush ruleset\ninclude \"/etc/wick/nftables/*.nft\"\n")));
        assert!(!loads_at_boot(Some("# include \"/etc/wick/nftables/*.nft\"\n")));
        assert!(!loads_at_boot(None));
    }
}
