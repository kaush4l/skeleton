//! What a way declares before anything runs, and the questions it may ask.
//!
//! - [`WayAbout`]: a way's declaration: what it reads ([`Allow`]), what it
//!   changes and how much harm each change could do ([`Change`],
//!   [`Impact`]), and what must be installed ([`Need`]).
//! - [`Look`]: one read-only question for the machine: a program, a file,
//!   or a small network test ([`Probe`]).
//!
//! This is the lowest file of core: it names no other module of core, so
//! every other one may name it. These types were in `job.rs`, `reach.rs`
//! and `plan.rs`, and the three named each other in a circle (ARCH-14):
//! a plan's step names the way it runs as, a change names its impact, and
//! the checks in `reach.rs` read plans. Those files hand them on (`pub use`),
//! so every path that named them still does.
//!
//! An allowance is a pattern, written the way the command reads:
//!
//! - `iw dev * station dump`: every word is fixed, except `*`, which stands
//!   for exactly one **name** (letters, digits, `.`, `_`, `-`, `@`, like an
//!   interface name, never starting with `-`). A `*` may sit inside a word:
//!   `hostapd@*.service`. The program word is matched the same way, so a
//!   service's own init script is allowed one service at a time:
//!   `/etc/init.d/wickd restart` (OpenWrt) or `service wickd restart` (DD-WRT).
//! - `?` stands for one **value**: any text (even empty) that does not start
//!   with `-`, like an address range `10.77.0.100,10.77.0.200`.
//! - `…` (the one Unicode character, not three dots) as the last word stands
//!   for any further values, none starting with `-`: `ip route replace …`.
//! - A file allowance is a path, with the same `*`: `/etc/hostapd/*.conf`
//!   allows `/etc/hostapd/wlp3s0.conf` and nothing in any other folder.

use std::net::{IpAddr, SocketAddr};

use serde::Serialize;

/// How much harm a step could do if it were wrong.
///
/// The rule for an agent (MCP) is: low-impact plans it may apply itself;
/// a plan with any high-impact step waits for the owner to approve it on the
/// page (docs/standard.md, D-07). A step's impact is the highest impact of
/// everything it runs, undo included, as the way's declaration rates each
/// command (`Change::high` / `Change::low`, below); a step nobody
/// rated is high.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Impact {
    /// Cannot cut anyone off or open the router up, whatever the value: a
    /// program re-reading a list of fixed addresses without restarting.
    Low,
    /// Could cut connectivity or widen exposure: Wi-Fi security or radio,
    /// the home network's address, the firewall, door forwarding, the uplink,
    /// tunnels, admin settings.
    #[default]
    High,
}

impl Impact {
    pub fn says(self) -> &'static str {
        match self {
            Impact::Low => "low impact: cannot cut anyone off or open the router up",
            Impact::High => "high impact: could cut someone off or open the router up",
        }
    }
}

/// One thing a way may read, or (inside a [`Change`]) change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Allow {
    /// Run `program` with arguments matching `args` (the patterns are in this file's header).
    Program { program: &'static str, args: &'static [&'static str] },
    /// The file at `path` (a `*` stands for one name).
    File { path: &'static str },
    /// Send this kind of small network test ([`Probe`]) to any target
    /// the job's checked settings name. Only for reading: a probe changes
    /// nothing, so it is never a [`Change`].
    Probe(ProbeKind),
}

impl Allow {
    /// As a person reads it: `iw dev * station dump`, `/etc/hostapd/*.conf`.
    pub fn shown(&self) -> String {
        match self {
            Allow::Program { program, args } => std::iter::once(*program).chain(args.iter().copied()).collect::<Vec<_>>().join(" "),
            Allow::File { path } => path.to_string(),
            Allow::Probe(kind) => format!("probe {}", probe_word(*kind)),
        }
    }

    pub(crate) fn allows_program(&self, program: &str, given: &[String]) -> bool {
        match self {
            Allow::Program { program: allowed, args } => path_matches(allowed, program) && args_match(args, given),
            Allow::File { .. } | Allow::Probe(_) => false,
        }
    }

    pub(crate) fn allows_file(&self, path: &str) -> bool {
        match self {
            Allow::File { path: pattern } => path_matches(pattern, path),
            Allow::Program { .. } | Allow::Probe(_) => false,
        }
    }
}

/// `tcp`, `http`, `dns`, `name`: how a probe kind is written in a
/// declaration.
fn probe_word(kind: ProbeKind) -> &'static str {
    match kind {
        ProbeKind::Tcp => "tcp",
        ProbeKind::Http => "http",
        ProbeKind::Dns => "dns",
        ProbeKind::Name => "name",
    }
}

/// One thing a way may change, with how much harm it could do.
///
/// Rules of thumb for the impact (docs/writing-a-job.md, section 10):
/// restarting or bringing up an interface, a profile or an access point,
/// and changing the firewall, the uplink, the radio, routes or admin
/// settings are **high**. Low is only for a change that cannot cut anyone
/// off or open the router up even if its value is wrong (dnsmasq re-reading
/// its fixed-address list, say).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    pub allow: Allow,
    pub impact: Impact,
    /// What it does to people, finishing "it ...": "restarts the home
    /// network: every device drops for a few seconds".
    pub does: &'static str,
}

impl Change {
    /// A change that could cut someone off or open the router up.
    pub const fn high(allow: Allow, does: &'static str) -> Change {
        Change { allow, impact: Impact::High, does }
    }

    /// A change that cannot cut anyone off or open the router up, whatever
    /// value it carries.
    pub const fn low(allow: Allow, does: &'static str) -> Change {
        Change { allow, impact: Impact::Low, does }
    }

    /// As a person reads it: `systemctl restart hostapd@*.service (high
    /// impact: restarts the access point)`.
    pub fn shown(&self) -> String {
        let impact = match self.impact {
            Impact::Low => "low impact",
            Impact::High => "high impact",
        };
        format!("{}  ({impact}: {})", self.allow.shown(), self.does)
    }
}

/// Something that must be on the machine for a way to work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Need {
    pub thing: Thing,
    /// Why the way needs it: "runs the access point".
    pub why: &'static str,
    /// How to get it: "apt install hostapd".
    pub install: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Thing {
    /// A program, found by name in the system folders.
    Program(&'static str),
    /// A file at this exact path.
    File(&'static str),
}

impl Thing {
    pub fn shown(&self) -> String {
        match self {
            Thing::Program(name) => format!("the {name} program"),
            Thing::File(path) => format!("the file {path}"),
        }
    }
}

/// A way's declaration: what it is, what it costs, what it may touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct WayAbout {
    /// The job it does: `wireless-network`.
    pub job: &'static str,
    /// Stable id within the job: `hostapd`.
    pub id: &'static str,
    /// Plain name: "hostapd".
    pub title: &'static str,
    /// The trade-off, in one line: why pick this way over another.
    pub trade_off: &'static str,
    /// Programs and files it reads to see what the machine is doing.
    pub reads: &'static [Allow],
    /// Programs it runs and files it writes when a plan is applied, each
    /// with its impact. A step's impact is worked out from these.
    pub changes: &'static [Change],
    /// What must be installed for it to work.
    pub needs: &'static [Need],
    /// The file the way is written in (`file!()`).
    pub source: &'static str,
}

/// One read-only question for the machine.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Look {
    /// Run a read-only program and read what it prints.
    Command { program: String, args: Vec<String> },
    /// Read a file.
    File { path: String },
    /// A small test the machine does itself, without starting a program
    /// (a health check): see [`Probe`].
    Probe(Probe),
}

/// A small network test the machine does itself: no program is started,
/// nothing is changed, and each test has its own time limit. Health checks
/// ask these again and again; the answer is how long it took, or why it
/// failed.
///
/// Every target comes from the owner's checked settings, and the machine
/// checks its shape again ([`Probe::well_formed`]) before it sends a byte.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Probe {
    /// Open a TCP connection to `address`, then close it at once (is the
    /// door open?). Answer: the milliseconds it took.
    Tcp { address: SocketAddr, timeout_ms: u32 },
    /// Ask the web server at `address` for `path` with `Host: host`, over
    /// plain HTTP/1.1, and read only the status line (does the shop answer?).
    /// Answer: the status code and the milliseconds.
    Http { address: SocketAddr, host: String, path: String, timeout_ms: u32 },
    /// Ask the name server at `server` for the address (A record) of `name`
    /// (does the phone book answer?). Answer: the reply code, how many
    /// answers, and the milliseconds.
    Dns { server: SocketAddr, name: String, timeout_ms: u32 },
    /// Ask the name server at `server` for the name of `address` (a PTR
    /// record, RFC 1035 section 3.5): the home's own dnsmasq knows the name
    /// each device gave when it asked for an address. Answer: the reply
    /// code, the name when there is one, and the milliseconds.
    Name { server: SocketAddr, address: IpAddr, timeout_ms: u32 },
}

/// The kinds of [`Probe`], as a way declares them (`Allow::Probe`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum ProbeKind {
    Tcp,
    Http,
    Dns,
    Name,
}

/// The longest name or host a probe carries (RFC 1035: 253 characters).
pub const PROBE_NAME_MOST: usize = 253;

/// The longest path an HTTP probe asks for.
pub const PROBE_PATH_MOST: usize = 256;

impl Probe {
    pub fn kind(&self) -> ProbeKind {
        match self {
            Probe::Tcp { .. } => ProbeKind::Tcp,
            Probe::Http { .. } => ProbeKind::Http,
            Probe::Dns { .. } => ProbeKind::Dns,
            Probe::Name { .. } => ProbeKind::Name,
        }
    }

    /// The time limit, in milliseconds.
    pub fn timeout_ms(&self) -> u32 {
        match self {
            Probe::Tcp { timeout_ms, .. }
            | Probe::Http { timeout_ms, .. }
            | Probe::Dns { timeout_ms, .. }
            | Probe::Name { timeout_ms, .. } => *timeout_ms,
        }
    }

    /// Can this probe go out as it is? A real address and port (never
    /// "every address" or port 0), a time limit, and a name or path that can
    /// never become a second header or a second question: DNS letters,
    /// digits, `-` and `.` only; a path of visible characters starting with
    /// `/`. Both machines refuse a probe that is not.
    pub fn well_formed(&self) -> bool {
        let address_ok = |a: &SocketAddr| !a.ip().is_unspecified() && a.port() != 0;
        let name_ok = |n: &str| {
            !n.is_empty()
                && n.len() <= PROBE_NAME_MOST
                && !n.starts_with(['-', '.'])
                && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        };
        let path_ok = |p: &str| p.starts_with('/') && p.len() <= PROBE_PATH_MOST && p.chars().all(|c| c.is_ascii_graphic());
        self.timeout_ms() > 0
            && match self {
                Probe::Tcp { address, .. } => address_ok(address),
                Probe::Http { address, host, path, .. } => address_ok(address) && name_ok(host) && path_ok(path),
                Probe::Dns { server, name, .. } => address_ok(server) && name_ok(name),
                Probe::Name { server, address, .. } => address_ok(server) && !address.is_unspecified(),
            }
    }

    /// As a person reads it: `probe http 93.184.215.14:80 example.com /`.
    pub fn shown(&self) -> String {
        match self {
            Probe::Tcp { address, .. } => format!("probe tcp {address}"),
            Probe::Http { address, host, path, .. } => format!("probe http {address} {host} {path}"),
            Probe::Dns { server, name, .. } => format!("probe dns {server} {name}"),
            Probe::Name { server, address, .. } => format!("probe name {server} {address}"),
        }
    }
}

impl Look {
    pub fn command(program: &str, args: &[&str]) -> Look {
        Look::Command { program: program.to_string(), args: args.iter().map(|a| a.to_string()).collect() }
    }

    pub fn file(path: &str) -> Look {
        Look::File { path: path.to_string() }
    }

    /// As a person reads it: `ip -j neigh`, or `read /etc/hostapd/wlp3s0.conf`.
    pub fn shown(&self) -> String {
        match self {
            Look::Command { program, args } => std::iter::once(program).chain(args).cloned().collect::<Vec<_>>().join(" "),
            Look::File { path } => format!("read {path}"),
            Look::Probe(probe) => probe.shown(),
        }
    }
}

/// Do the given arguments fit the pattern, word by word?
fn args_match(pattern: &[&str], given: &[String]) -> bool {
    match pattern.split_last() {
        Some((&"…", fixed)) => {
            given.len() >= fixed.len()
                && fixed.iter().zip(given).all(|(p, g)| word_matches(p, g))
                && given[fixed.len()..].iter().all(|free| is_value(free))
        }
        _ => pattern.len() == given.len() && pattern.iter().zip(given).all(|(p, g)| word_matches(p, g)),
    }
}

fn word_matches(pattern: &str, word: &str) -> bool {
    match pattern {
        "?" => is_value(word),
        _ => path_matches(pattern, word),
    }
}

/// One value: any text that does not start with `-` and has no control
/// characters.
fn is_value(word: &str) -> bool {
    !word.starts_with('-') && !word.chars().any(char::is_control)
}

fn path_matches(pattern: &str, path: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == path,
        Some((before, after)) => path.strip_prefix(before).and_then(|rest| rest.strip_suffix(after)).is_some_and(is_one_name),
    }
}

/// One name: an interface or service name, never a path or an option.
fn is_one_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name != "."
        && name != ".."
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
}
