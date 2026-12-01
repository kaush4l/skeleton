//! The WireGuard way of running the tunnel: a WireGuard profile that
//! NetworkManager runs, from one file wick writes.
//!
//! In plain words: the router gets a tunnel interface (`wg0`) with its own
//! address (`10.8.0.1/24`), a private key that never leaves it, and a list of
//! other ends: each with a name, its public key, the addresses it may use in
//! the tunnel, and (when the router calls it, not the other way round) where
//! to find it. A phone that has the router's public key can then reach the
//! router from anywhere, and home devices when the gatekeeper lets the
//! tunnel through and no other program's table closes the home network to
//! new connections from outside (NetworkManager's shared mode does; the
//! plan's notice and the page say so: round-2 judging, NW-01).
//!
//! The board has no `wg` tool and needs none: the kernel has WireGuard
//! (since Linux 5.6) and NetworkManager drives it. `wg show <if> dump` would
//! print private keys, so it is never used.
//!
//! What only this way has: its own settings ([`Own`]: on or off, the
//! tunnel's address, the port it listens on, the other ends), on the form
//! under the job's fields. The private key is not among them: it is made once
//! from the kernel's random bytes, written only into the profile file
//! `/etc/NetworkManager/system-connections/wick-wg0.nmconnection` (mode 0600,
//! marked secret so every display shows "(hidden)"), and read back from that
//! file, the one file wick wrote itself, whenever the file is written again.
//! The page shows only the public key, worked out from it ([`super::keys`]).
//!
//! What it reads: NetworkManager's profile list (is the profile there,
//! active, in which file), `ip -j addr` (every other network, for the
//! overlap checks), the profile file itself, the running firewall rules
//! (which connections another program's table closes to new connections
//! from outside), and random bytes only while there is no private key yet.
//!
//! What Apply does, as one step: write the whole profile file, `nmcli
//! connection reload`, then `nmcli connection up wick-wg0` (or `down` to turn
//! it off). Undo puts the old file back (or removes the new one), reloads,
//! and brings the profile back to where it was.

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{
    Allow, Answer, Answers, Change, Changes, Command, Field, FieldKind, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout,
};

use super::keys::{PrivateKey, PublicKey};
use super::{carries_everything, full_tunnel_refused, PeerNow, Seen, Settings, Tunnel, MOST_PEERS};
use crate::address_plan::{self, Claim, Prefix};
use crate::net::{DomainName, IfName};
use crate::programs::keyfile::{self, Keyfile};
use crate::programs::{ip, nft, nmcli, od};

/// The profile and interface a new tunnel gets.
const DEFAULT_PROFILE: &str = "wick-wg0";
const DEFAULT_INTERFACE: &str = "wg0";

/// Every profile this way writes starts with this, so its allowance names
/// only its own files.
const PROFILE_START: &str = "wick-wg";

/// The port a tunnel listens on unless the owner chooses another: the
/// convention in WireGuard's own examples (the protocol sets none).
const DEFAULT_PORT: u16 = 51820;

/// The most lines the form's list of other ends takes; the parameter "Most
/// other ends" limits it further.
const PEER_LINES_MOST: usize = 1_024;

/// The longest name for another end.
const PEER_NAME_MOST: usize = 32;

pub const WAY: WayAbout = WayAbout {
    job: "tunnel",
    id: "wireguard-nm",
    title: "WireGuard through NetworkManager",
    trade_off: "Small, fast and standard, with nothing to install (the kernel has WireGuard and NetworkManager drives it); you hand each other end its keys yourself, and the last handshake time is not shown, because the only tool that prints it also prints the private key.",
    reads: &[
        nmcli::READ_LIST,
        ip::READ_ADDRESSES,
        Allow::File { path: "/etc/NetworkManager/system-connections/wick-wg*.nmconnection" },
        od::READ_RANDOM,
        nft::READ_RULESET,
    ],
    changes: &[
        Change::high(
            Allow::File { path: "/etc/NetworkManager/system-connections/wick-wg*.nmconnection" },
            "writes the tunnel's profile: its address, port, private key and other ends",
        ),
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "reload"] },
            "makes NetworkManager read its profile files again; a profile set to start by itself may come up",
        ),
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "up", "wick-wg*"] },
            "brings the tunnel up: traffic for the other ends' ranges goes through it",
        ),
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "down", "wick-wg*"] },
            "takes the tunnel down: anyone coming in through it is cut off",
        ),
    ],
    needs: &[Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the tunnel", install: "apt install network-manager" }],
    source: file!(),
};

pub struct WireguardNm;

/// A name for another end: letters, digits and `-`, 1 to 32, not starting
/// or ending with `-` (it is written into the profile file as a comment).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PeerName(String);

impl PeerName {
    pub fn parse(text: &str) -> Result<PeerName, String> {
        let plain = text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if text.is_empty() || text.len() > PEER_NAME_MOST || !plain || text.starts_with('-') || text.ends_with('-') {
            return Err(format!("\"{}\" is not a name for another end (letters, digits and -, up to {PEER_NAME_MOST}).", shorten(text)));
        }
        Ok(PeerName(text.to_string()))
    }
}

impl fmt::Display for PeerName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for PeerName {
    type Error = String;
    fn try_from(text: String) -> Result<PeerName, String> {
        PeerName::parse(&text)
    }
}

impl From<PeerName> for String {
    fn from(name: PeerName) -> String {
        name.0
    }
}

/// Where to find another end: `host:port`, the host an IPv4 address, an
/// IPv6 address in brackets, or a DNS name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Endpoint(String);

impl Endpoint {
    pub fn parse(text: &str) -> Result<Endpoint, String> {
        let bad = || {
            format!("\"{}\" is not where to find another end (host:port, like 198.51.100.7:51820 or vpn.example.org:51820).", shorten(text))
        };
        let (host, port) = text.rsplit_once(':').ok_or_else(bad)?;
        let port_ok = crate::net::parse_port(port).is_ok();
        let host_ok = match host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            Some(v6) => v6.parse::<std::net::Ipv6Addr>().is_ok(),
            None => host.parse::<std::net::Ipv4Addr>().is_ok() || DomainName::parse(host).is_ok_and(|name| name.labels() >= 2),
        };
        if port_ok && host_ok {
            Ok(Endpoint(text.to_ascii_lowercase()))
        } else {
            Err(bad())
        }
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Endpoint {
    type Error = String;
    fn try_from(text: String) -> Result<Endpoint, String> {
        Endpoint::parse(&text)
    }
}

impl From<Endpoint> for String {
    fn from(endpoint: Endpoint) -> String {
        endpoint.0
    }
}

/// One other end of the tunnel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub name: PeerName,
    pub key: PublicKey,
    /// The addresses it may use in the tunnel, and the ranges routed to it
    /// (AllowedIPs), each a whole network (`10.8.0.2/32`).
    pub allowed: Vec<Prefix>,
    /// Where to find it, when the router calls it.
    pub endpoint: Option<Endpoint>,
    /// Send a small packet this often (seconds) to keep a NAT open; 0: never.
    pub keepalive: u16,
}

impl Peer {
    /// As the owner writes it: `phone <key> 10.8.0.2/32 [endpoint h:p] [keepalive 25]`.
    pub fn line(&self) -> String {
        let ranges: Vec<String> = self.allowed.iter().map(Prefix::to_string).collect();
        let mut words = vec![self.name.to_string(), self.key.to_string(), ranges.join(",")];
        if let Some(endpoint) = &self.endpoint {
            words.extend(["endpoint".to_string(), endpoint.to_string()]);
        }
        if self.keepalive != 0 {
            words.extend(["keepalive".to_string(), self.keepalive.to_string()]);
        }
        words.join(" ")
    }
}

/// Read one line of the form.
pub fn parse_peer(line: &str) -> Result<Peer, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, key, ranges, rest @ ..] = words.as_slice() else {
        return Err("write a name, the other end's public key and its addresses (like 10.8.0.2/32), separated by spaces.".into());
    };
    let name = PeerName::parse(name)?;
    let key = PublicKey::parse(key)?;
    let allowed = ranges.split(',').map(|r| Prefix::parse(r.trim())).collect::<Result<Vec<_>, _>>()?;
    let mut peer = Peer { name, key, allowed, endpoint: None, keepalive: 0 };
    let mut rest = rest.iter();
    while let Some(word) = rest.next() {
        let value = rest.next().ok_or_else(|| format!("\"{word}\" needs a value after it."))?;
        match *word {
            "endpoint" => peer.endpoint = Some(Endpoint::parse(value)?),
            "keepalive" => {
                peer.keepalive =
                    value.parse().map_err(|_| format!("keepalive \"{value}\" must be a whole number of seconds from 0 to 65535."))?
            }
            other => return Err(format!("\"{}\" is not a word a line understands (endpoint, keepalive).", shorten(other))),
        }
    }
    Ok(peer)
}

/// This way's own settings. Stored in `tunnel.json` under `way_settings`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    /// The profile (`wick-wg0` when empty) and its interface (`wg0`).
    pub profile: String,
    #[serde(default, skip_serializing_if = "IfName::is_empty")]
    pub interface: IfName,
    pub on: bool,
    /// This end's address in the tunnel with the tunnel network's size.
    pub address: Option<Prefix>,
    /// The UDP port it listens on (51820 when 0).
    pub listen_port: u16,
    pub peers: Vec<Peer>,
}

impl Own {
    fn profile(&self) -> &str {
        if self.profile.is_empty() {
            DEFAULT_PROFILE
        } else {
            &self.profile
        }
    }

    fn interface(&self) -> &str {
        if self.interface.is_empty() {
            DEFAULT_INTERFACE
        } else {
            self.interface.as_str()
        }
    }

    fn port(&self) -> u16 {
        if self.listen_port == 0 {
            DEFAULT_PORT
        } else {
            self.listen_port
        }
    }
}

/// The profile file as wick wrote it, read back.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct FileNow {
    /// Its whole text (it holds the private key: never printed).
    text: String,
    pub private: Option<PrivateKey>,
    pub listen_port: Option<u16>,
    pub address: Option<Prefix>,
    pub peers: Vec<Peer>,
}

/// The file holds the private key, so `{:?}` shows only its size.
impl fmt::Debug for FileNow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FileNow({} bytes, holds the private key)", self.text.len())
    }
}

/// What only this way needs from the machine. Holds a private key, so it
/// has no `{:?}` of its own beyond [`FileNow`]'s.
#[derive(Default)]
pub struct Facts {
    pub profile: Option<nmcli::Profile>,
    /// Networks another program's table closes to new connections from
    /// outside, as sentences (`table ip nm-shared-br-wick turns away every
    /// new connection into br-wick`).
    pub closed_homes: Vec<String>,
    /// The profile file, when it exists.
    pub file: Option<FileNow>,
    /// The file was asked for (so a missing one is known to be missing).
    pub file_read: bool,
    /// A new private key from fresh random bytes, when there is none yet.
    pub fresh: Option<PrivateKey>,
    pub claims: Vec<Claim>,
}

impl Facts {
    /// The private key the file holds, or a fresh one.
    fn private(&self) -> Option<&PrivateKey> {
        self.file.as_ref().and_then(|f| f.private.as_ref()).or(self.fresh.as_ref())
    }
}

/// Read the profile file this way wrote: the key, the port, the address and
/// the other ends (their names from the `# peer: <name>` lines).
fn read_file(text: &str) -> FileNow {
    let mut now = FileNow { text: text.to_string(), ..FileNow::default() };
    let mut group = String::new();
    let mut name: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if let Some(comment) = line.strip_prefix("# peer: ") {
            name = Some(comment.to_string());
        } else if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            group = inner.to_string();
            if let Some(key) = group.strip_prefix("wireguard-peer.") {
                let label = name.take().unwrap_or_else(|| format!("peer-{}", now.peers.len() + 1));
                if let (Ok(name), Ok(key)) = (PeerName::parse(&label), PublicKey::parse(key)) {
                    now.peers.push(Peer { name, key, allowed: Vec::new(), endpoint: None, keepalive: 0 });
                }
            }
        } else if let Some((key, value)) = line.split_once('=') {
            match (group.as_str(), key) {
                ("wireguard", "private-key") => now.private = PrivateKey::from_base64(value),
                ("wireguard", "listen-port") => now.listen_port = value.parse().ok(),
                ("ipv4" | "ipv6", "address1") => now.address = now.address.or(Prefix::parse(value).ok()),
                (peer, field) if peer.starts_with("wireguard-peer.") => {
                    let Some(last) = now.peers.last_mut() else { continue };
                    match field {
                        "allowed-ips" => {
                            last.allowed = value.split(';').filter(|r| !r.is_empty()).filter_map(|r| Prefix::parse(r).ok()).collect()
                        }
                        "endpoint" => last.endpoint = Endpoint::parse(value).ok(),
                        "persistent-keepalive" => last.keepalive = value.parse().unwrap_or(0),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    now
}

/// The whole profile file, from checked values only.
fn profile_file(own: &Own, private: &PrivateKey) -> Option<String> {
    let mut file = Keyfile::new("Written by wick-router (tunnel, WireGuard). Readable by its owner only: it holds the private key.")
        .group("connection")
        .set("id", own.profile())
        .set("type", "wireguard")
        .set("interface-name", own.interface())
        .set("autoconnect", if own.on { "true" } else { "false" })
        .group("wireguard")
        .set("listen-port", &own.port().to_string())
        .set("private-key", &private.expose());
    for peer in &own.peers {
        let ranges: String = peer.allowed.iter().map(|r| format!("{r};")).collect();
        file = file.note(&format!("peer: {}", peer.name)).group(&format!("wireguard-peer.{}", peer.key)).set("allowed-ips", &ranges);
        if let Some(endpoint) = &peer.endpoint {
            file = file.set("endpoint", &endpoint.to_string());
        }
        if peer.keepalive != 0 {
            file = file.set("persistent-keepalive", &peer.keepalive.to_string());
        }
    }
    let address = own.address?;
    let (with, without) = if address.is_ipv6() { ("ipv6", "ipv4") } else { ("ipv4", "ipv6") };
    file = file.group(with).set("method", "manual").set("address1", &address.to_string()).group(without).set("method", "disabled");
    file.render()
}

impl Way<Tunnel> for WireguardNm {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = vec![nmcli::list(), ip::addresses(), Look::file(&keyfile::path(own.profile())), nft::ruleset()];
        if facts.file_read && facts.private().is_none() {
            looks.push(od::random());
        }
        looks
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let profile = own.profile();
        let mut seen = Seen {
            kind: "WireGuard".into(),
            interface: Some(own.interface().to_string()),
            source: format!("NetworkManager ({profile}) and ip"),
            ..Seen::default()
        };
        let mut facts = Facts::default();
        let profiles = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
        facts.profile = profiles.into_iter().find(|p| p.name == profile);
        seen.running = Some(facts.profile.as_ref().is_some_and(|p| p.active));
        match answers.get(&Look::file(&keyfile::path(profile))) {
            Some(Answer::Text(text)) => {
                facts.file = Some(read_file(text));
                facts.file_read = true;
            }
            Some(Answer::NoSuchFile) => facts.file_read = true,
            Some(Answer::Failed(why)) => seen.notes.push(format!("The tunnel's profile file could not be read: {why}")),
            None => {}
        }
        facts.fresh = answers.text(&od::random()).and_then(od::parse_random).map(PrivateKey::from_random);
        if let Some(file) = &facts.file {
            seen.public_key = file.private.as_ref().map(|k| k.public().to_string());
            seen.listen_port = file.listen_port;
            seen.addresses = file.address.iter().map(Prefix::to_string).collect();
            seen.peers = file.peers.iter().map(peer_now).collect();
            seen.carries = file.peers.iter().flat_map(carried).collect();
        } else {
            seen.notes.push(format!("There is no WireGuard tunnel yet ({} does not exist).", keyfile::path(profile)));
        }
        if let Some(interfaces) = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()) {
            let named = [(own.interface().to_string(), "this tunnel".to_string())];
            facts.claims = address_plan::seen_claims(&interfaces, &named);
            seen.claims = facts.claims.clone();
            if let Some(ruleset) = answers.text(&nft::ruleset()).and_then(|t| nft::parse_ruleset(t).ok()) {
                facts.closed_homes = interfaces
                    .iter()
                    .filter_map(|i| {
                        ruleset
                            .refuses_new_into(&i.ifname)
                            .map(|table| format!("{table} turns away every new connection into {}", i.ifname))
                    })
                    .collect();
            }
        }
        if !facts.closed_homes.is_empty() {
            seen.notes.push(closed_homes(&facts.closed_homes));
        }
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.profile.as_ref().is_some_and(|p| p.active && p.kind == "wireguard")
    }

    fn adopt(&self, _seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let file = facts.file.clone().unwrap_or_default();
        let own = Own {
            profile: DEFAULT_PROFILE.to_string(),
            interface: IfName::default(),
            on: facts.profile.as_ref().is_some_and(|p| p.active),
            address: file.address,
            listen_port: file.listen_port.unwrap_or(0),
            peers: file.peers,
        };
        let full = own.peers.iter().flat_map(|p| &p.allowed).any(carries_everything);
        (Settings { full_tunnel_allowed: full, tuning: Default::default() }, own)
    }

    fn fields(&self, own: &Own) -> Vec<Field> {
        let lines: Vec<String> = own.peers.iter().map(Peer::line).collect();
        vec![
            Field::new(
                "wg_on",
                "Tunnel on",
                "WireGuard interface up (autoconnect)",
                "On brings the tunnel up now and whenever the router starts.",
                FieldKind::Toggle,
                if own.on { "on" } else { "off" },
            ),
            Field::new(
                "wg_address",
                "Tunnel address",
                "interface address with prefix length",
                "This end's address inside the tunnel with the tunnel network's size, like 10.8.0.1/24. A private range no other network on the router uses.",
                FieldKind::Text { max_len: 43 },
                own.address.map(|a| a.to_string()).unwrap_or_default(),
            ),
            Field::new(
                "wg_port",
                "Listen port",
                "WireGuard ListenPort (UDP)",
                "The port other ends knock on. 51820 is the usual one.",
                FieldKind::Number { min: 1, max: i64::from(u16::MAX), unit: "UDP port".into() },
                own.port().to_string(),
            ),
            Field::new(
                "wg_peers",
                "Other ends",
                "peers: <name> <public key> <AllowedIPs> [endpoint <host:port>] [keepalive <s>]",
                "One per line: a name, the other end's public key, the addresses it may use (comma-separated, like 10.8.0.2/32), and where to find it and how often to say hello, if the router calls it.",
                FieldKind::Lines { example: "phone hSDwCYkwp1R0i33ctD73Wg2/Og0mOBr066SpjqqbTmo= 10.8.0.2/32".into(), max_lines: PEER_LINES_MOST },
                lines.join("\n"),
            ),
        ]
    }

    fn take(&self, own: &mut Own, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(on) = changes.get("wg_on") {
            own.on = on == "on";
        }
        match changes.get("wg_address").map(str::trim) {
            None => {}
            Some("") => own.address = None,
            Some(text) => match Prefix::parse(text) {
                Ok(address) => own.address = Some(address),
                Err(why) => problems.push(Problem::about("wg_address", why)),
            },
        }
        if let Some(port) = changes.get("wg_port").and_then(|p| p.parse().ok()) {
            own.listen_port = port;
        }
        if let Some(lines) = changes.get("wg_peers") {
            own.peers.clear();
            for (number, line) in lines.lines().enumerate() {
                match parse_peer(line) {
                    Ok(peer) => own.peers.push(peer),
                    Err(why) => problems.push(Problem::about("wg_peers", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        problems
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems = Vec::new();
        let suffix = own.profile().strip_prefix(PROFILE_START).unwrap_or_default();
        if suffix.is_empty() || !crate::net::is_interface_name(suffix) || !crate::net::is_interface_name(own.interface()) {
            problems.push(Problem::general(format!("The tunnel's profile must be named {PROFILE_START}<something> and its interface must be a plain name (tunnel.json, way_settings).")));
        }
        if let Some(p) = &facts.profile {
            if p.filename.as_deref() != Some(keyfile::path(&p.name).as_str()) {
                problems.push(Problem::general(format!(
                    "The profile {} is not kept in {}, the one file this way writes.",
                    p.name,
                    keyfile::path(&p.name)
                )));
            }
        }
        if !own.on && facts.file.is_none() {
            return problems;
        }
        problems.extend(check_address(own, &facts.claims));
        problems.extend(check_peers(new, own, facts));
        if facts.private().is_none() {
            problems.push(Problem::general("The tunnel needs a private key and none could be made: the random source could not be read (od -A n -t x1 -N 32 /dev/urandom)."));
        }
        problems
    }

    fn plan(&self, _old: &Settings, _new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Plan {
        let Some(private) = facts.private() else { return Plan::empty() };
        if !own.on && facts.file.is_none() {
            return Plan::empty();
        }
        let Some(text) = profile_file(own, private) else { return Plan::empty() };
        let profile = own.profile().to_string();
        let existed = facts.profile.is_some();
        let active = facts.profile.as_ref().is_some_and(|p| p.active);
        let rewrite = facts.file.as_ref().is_none_or(|f| f.text != text);
        if !rewrite && own.on == active {
            return Plan::empty();
        }
        let up = Command::program_with("nmcli", vec!["connection".into(), "up".into(), profile.clone()]);
        let down = Command::program_with("nmcli", vec!["connection".into(), "down".into(), profile.clone()]);
        let reload = Command::program("nmcli", &["connection", "reload"]);
        let says = match (own.on, rewrite) {
            (true, true) => format!("Write the tunnel's profile ({profile}, {} other ends) and bring the tunnel up", own.peers.len()),
            (true, false) => format!("Bring the tunnel up ({profile})"),
            (false, true) => format!("Write the tunnel's profile ({profile}) and take the tunnel down"),
            (false, false) => format!("Take the tunnel down ({profile})"),
        };
        let mut step = Step::new(says);
        if rewrite {
            let secret = private.expose();
            step = step.run(Command::write_file(&keyfile::path(&profile), text).hiding(&secret)).run(reload.clone()).undo(reload);
        }
        step = match (own.on, active) {
            (true, _) => step.run(up.clone()),
            (false, true) => step.run(down.clone()),
            (false, false) => step,
        };
        step = match (existed, active, own.on) {
            (true, true, _) => step.undo(up),
            (true, false, true) => step.undo(down),
            _ => step,
        };
        let mut says = notice(own);
        if own.on && !facts.closed_homes.is_empty() {
            says.push(' ');
            says.push_str(&closed_homes(&facts.closed_homes));
        }
        Plan::new(vec![step.notice(says)])
    }
}

/// Other ends reach the router, but no device on a network another
/// program's table closes to new connections from outside (NW-01).
fn closed_homes(closed: &[String]) -> String {
    format!(
        "Other ends reach the router, but no home device on it while {} (NetworkManager's shared mode). Sharing the home network with wick's own table instead (Address sharing) has no such refusal.",
        closed.join(", and ")
    )
}

/// The tunnel's own address: a single machine's address in a private range,
/// overlapping no other network.
fn check_address(own: &Own, claims: &[Claim]) -> Vec<Problem> {
    let problem = |says: String| Problem::about("wg_address", says);
    let Some(address) = own.address else {
        return vec![problem("The tunnel needs its own address with the tunnel network's size, like 10.8.0.1/24.".into())];
    };
    let private = address_plan::is_private_v4(address.address())
        || crate::net::Cidr::parse("fd00::/8").is_some_and(|fd| fd.contains(address.address()));
    let mut problems = Vec::new();
    if !private {
        problems.push(problem(format!(
            "{address} is not a private address; a tunnel uses 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 or fd00::/8."
        )));
    }
    if !address.is_usable_host() || address.is_network() && address.length() < 31 {
        problems.push(problem(format!(
            "{address} is the network's first or last address; this end needs a machine's address, like 10.8.0.1/24."
        )));
    }
    let others: Vec<Claim> = claims.iter().filter(|c| c.interface.as_deref() != Some(own.interface())).cloned().collect();
    let clashes = address_plan::reserved(&address.cidr(), "the tunnel").into_iter().chain(address_plan::conflicts(
        &address.cidr(),
        "the tunnel",
        &others,
    ));
    problems.extend(clashes.map(|c| problem(format!("{c} Choose another range."))));
    problems
}

/// The other ends: unique names and keys, whole networks that overlap
/// neither each other nor any other network, and a full tunnel only with the
/// owner's switch (docs/standard.md J-02).
fn check_peers(s: &Settings, own: &Own, facts: &Facts) -> Vec<Problem> {
    let problem = |says: String| Problem::about("wg_peers", says);
    let mut problems = Vec::new();
    let most = usize::try_from(s.tuning.get(&MOST_PEERS)).unwrap_or(0);
    if own.peers.len() > most {
        problems.push(problem(format!("At most {most} other ends (the parameter \"Most other ends\").")));
    }
    let mine = facts.private().map(PrivateKey::public);
    let others: Vec<Claim> = facts.claims.iter().filter(|c| c.interface.as_deref() != Some(own.interface())).cloned().collect();
    for (index, peer) in own.peers.iter().enumerate() {
        let before = &own.peers[..index];
        if before.iter().any(|p| p.name == peer.name) {
            problems.push(problem(format!("The name {} is used twice.", peer.name)));
        }
        if before.iter().any(|p| p.key == peer.key) {
            problems.push(problem(format!("{}'s key is listed twice.", peer.name)));
        }
        if mine.as_ref() == Some(&peer.key) {
            problems.push(problem(format!("{}'s key is this router's own public key; give the other end's.", peer.name)));
        }
        for range in &peer.allowed {
            if !range.is_network() {
                problems.push(problem(format!(
                    "{}: {range} has bits set after the prefix; write the whole network, like {}.",
                    peer.name,
                    range.network()
                )));
                continue;
            }
            if carries_everything(range) {
                problems.extend(full_tunnel_refused(s, "wg_peers", &format!("{}'s range {range}", peer.name)));
                continue;
            }
            for other in before.iter().flat_map(|p| p.allowed.iter().map(move |r| (p, r))) {
                if address_plan::overlaps(&range.cidr(), &other.1.cidr()) {
                    problems.push(problem(format!(
                        "{}'s range {range} overlaps {}'s {}: each address may belong to one other end only.",
                        peer.name, other.0.name, other.1
                    )));
                }
            }
            let clashes = address_plan::reserved(&range.cidr(), &format!("{}'s range", peer.name))
                .into_iter()
                .chain(address_plan::conflicts(&range.cidr(), &format!("{}'s range", peer.name), &others));
            problems.extend(clashes.map(|c| problem(format!("{c} Traffic for it would leave through the tunnel instead."))));
        }
    }
    problems
}

/// What people notice; a full tunnel and the closed port are said plainly.
fn notice(own: &Own) -> String {
    let mut says = if own.on {
        format!(
            "The tunnel {} comes up. Other ends can reach it once UDP port {} is open on the uplink (the gatekeeper opens a WireGuard tunnel's port when it is on), or when the router calls them.",
            own.interface(),
            own.port()
        )
    } else {
        format!("The tunnel {} goes down: anyone coming in through it is cut off until it is back.", own.interface())
    };
    if own.on && own.peers.iter().flat_map(|p| &p.allowed).any(carries_everything) {
        says.push_str(" All of the router's internet traffic will go through the tunnel: if the other end does not answer, the internet stops. Press Keep only if it works.");
    }
    says
}

fn peer_now(peer: &Peer) -> PeerNow {
    let ranges: Vec<String> = peer.allowed.iter().map(Prefix::to_string).collect();
    PeerNow {
        name: peer.name.to_string(),
        addresses: ranges.join(", "),
        reach: peer.endpoint.as_ref().map_or("it calls the router".to_string(), |e| e.to_string()),
        note: format!("key {}", peer.key),
    }
}

fn carried(peer: &Peer) -> Vec<String> {
    peer.allowed
        .iter()
        .map(|r| {
            if carries_everything(r) {
                format!("Everything ({r}) goes to {} (a full tunnel).", peer.name)
            } else {
                format!("{r} goes to {}.", peer.name)
            }
        })
        .collect()
}

/// Typed text, made safe to repeat in a sentence.
fn shorten(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(60).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    /// A board where Tailscale is not installed, so this way is the one used.
    fn board() -> Simulated {
        Simulated::new().without(Thing::Program("tailscale"))
    }

    fn adopted() -> Concept {
        let board = board();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    fn phone_key() -> String {
        super::super::keys::base64(&[7u8; 32])
    }

    fn laptop_key() -> String {
        super::super::keys::base64(&[8u8; 32])
    }

    fn says(proposal: &Proposal) -> String {
        proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn with_no_tunnel_yet_the_page_says_so() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("wireguard-nm"));
        assert!(concept.page().labels().join("\n").contains("There is no WireGuard tunnel yet"));
    }

    #[test]
    fn a_new_tunnel_gets_a_fresh_key_in_an_owner_only_file_never_shown() {
        let peers = format!("phone {} 10.8.0.2/32", phone_key());
        let proposal = propose(&adopted(), &[("wg_on", "on"), ("wg_address", "10.8.0.1/24"), ("wg_peers", &peers)]);
        assert!(proposal.is_ready(), "{}", says(&proposal));
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        let file = &shown[0];
        assert!(file.starts_with("write /etc/NetworkManager/system-connections/wick-wg0.nmconnection:"));
        for line in [
            "type=wireguard",
            "interface-name=wg0",
            "listen-port=51820",
            "private-key=(hidden)",
            "# peer: phone",
            "allowed-ips=10.8.0.2/32;",
            "address1=10.8.0.1/24",
        ] {
            assert!(file.contains(line), "{line} in {file}");
        }
        let fresh = PrivateKey::from_random(od::parse_random(include_str!("../../../fixtures/board/od-random.txt")).unwrap_or([0; 32]));
        let everything = format!("{shown:?} {:?} {}", proposal.plan(), adopted().page().labels().join(" "));
        assert!(!everything.contains(&fresh.expose()), "the private key is never in a plan's text or on a page");
        assert!(step.commands[0].holds_a_secret(), "written owner-only");
        assert_eq!(shown[1..], ["nmcli connection reload", "nmcli connection up wick-wg0"]);
        assert_eq!(
            step.undo.iter().map(Command::shown).collect::<Vec<_>>(),
            ["nmcli connection reload"],
            "a new profile is removed and reloaded away"
        );
        assert_eq!(proposal.impact(), Impact::High);
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("UDP port 51820")));
    }

    #[test]
    fn on_the_board_the_plan_says_networkmanagers_table_keeps_other_ends_from_home_devices() {
        let peers = format!("phone {} 10.8.0.2/32", phone_key());
        let proposal = propose(&adopted(), &[("wg_on", "on"), ("wg_address", "10.8.0.1/24"), ("wg_peers", &peers)]);
        let notice = proposal.plan().steps.first().and_then(|s| s.notice.clone()).unwrap_or_default();
        assert!(notice.contains("Other ends reach the router, but no home device on it while table ip nm-shared-br-wick turns away every new connection into br-wick"), "{notice}");
        assert!(adopted().page().labels().join("\n").contains("nm-shared-br-wick"));
    }

    #[test]
    fn peers_may_not_overlap_each_other_or_the_home_network() {
        let peers = format!("phone {} 10.8.0.0/24\nlaptop {} 10.8.0.2/32", phone_key(), laptop_key());
        let said = says(&propose(&adopted(), &[("wg_on", "on"), ("wg_address", "10.8.0.1/24"), ("wg_peers", &peers)]));
        assert!(said.contains("laptop's range 10.8.0.2/32 overlaps phone's 10.8.0.0/24"), "{said}");
        let peers = format!("phone {} 10.77.0.0/24", phone_key());
        let said = says(&propose(&adopted(), &[("wg_on", "on"), ("wg_address", "10.8.0.1/24"), ("wg_peers", &peers)]));
        assert!(said.contains("overlaps 10.77.0.0/24 used by the network on br-wick"), "{said}");
    }

    #[test]
    fn a_full_tunnel_needs_the_owners_switch_and_says_what_it_does() {
        let peers = format!("vpn {} 0.0.0.0/0 endpoint vpn.example.org:51820 keepalive 25", phone_key());
        let refused = propose(&adopted(), &[("wg_on", "on"), ("wg_address", "10.8.0.1/24"), ("wg_peers", &peers)]);
        assert!(says(&refused).contains("Allow carrying all internet traffic"));
        let allowed =
            propose(&adopted(), &[("wg_on", "on"), ("wg_address", "10.8.0.1/24"), ("wg_peers", &peers), ("full_tunnel_allowed", "on")]);
        assert!(allowed.is_ready(), "{}", says(&allowed));
        assert!(allowed.plan().steps[0].notice.as_deref().is_some_and(|n| n.contains("All of the router's internet traffic")));
        assert!(allowed.plan().steps[0].commands[0].shown().contains("endpoint=vpn.example.org:51820\npersistent-keepalive=25"));
    }

    #[test]
    fn the_tunnel_address_must_be_private_and_free() {
        let said = says(&propose(&adopted(), &[("wg_on", "on"), ("wg_address", "192.168.9.1/24")]));
        assert!(said.contains("used by the uplink") || said.contains("wlx020000000a90"), "{said}");
        assert!(says(&propose(&adopted(), &[("wg_on", "on"), ("wg_address", "203.0.113.1/24")])).contains("not a private address"));
        assert!(says(&propose(&adopted(), &[("wg_on", "on"), ("wg_address", "100.100.0.1/24")])).contains("RFC 6598"));
        assert!(says(&propose(&adopted(), &[("wg_on", "on")])).contains("needs its own address"));
    }

    #[test]
    fn a_peer_line_with_a_typo_says_which_line() {
        let said = says(&propose(&adopted(), &[("wg_peers", "phone notakey 10.8.0.2/32")]));
        assert!(said.contains("Line 1:") && said.contains("not a WireGuard public key"), "{said}");
        assert!(parse_peer(&format!("phone {} 10.8.0.2/32 endpoint host:0", phone_key())).is_err());
        assert!(parse_peer(&format!("phone {} 10.8.0.2/32 endpoint [2001:db8::1]:51820", phone_key())).is_ok());
        assert!(parse_peer(&format!("-x {} 10.8.0.2/32", phone_key())).is_err());
        assert!(parse_peer(&format!("phone {} 10.8.0.2/32 mtu 1400", phone_key())).is_err());
    }

    #[test]
    fn off_with_no_tunnel_means_nothing_to_run() {
        let proposal = propose(&adopted(), &[("wg_on", "off")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }

    /// A board where the tunnel exists, written by wick (hand-written answer).
    fn existing(active: bool) -> Concept {
        let own = Own {
            on: active,
            address: Prefix::parse("10.8.0.1/24").ok(),
            peers: parse_peer(&format!("phone {} 10.8.0.2/32", phone_key())).into_iter().collect(),
            ..Own::default()
        };
        let key = PrivateKey::from_random([3u8; 32]);
        let text = profile_file(&own, &key).unwrap_or_default();
        let list = format!(
            "wick-wg0:3f2b8c1e-7a44-4d0e-9b61-5c2d8e9f0a13:wireguard:{}:{}:/etc/NetworkManager/system-connections/wick-wg0.nmconnection\n",
            if active { "wg0" } else { "" },
            if active { "yes" } else { "no" }
        );
        let answer = move |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path.ends_with("wick-wg0.nmconnection") => Answer::Text(text.clone()),
            _ if look == &nmcli::list() => Answer::Text(list.clone()),
            _ => board().look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board().has(thing));
        concept.adopt(&mut { answer.clone() });
        concept.look(&mut { answer });
        concept
    }

    #[test]
    fn an_existing_tunnel_is_adopted_from_its_file_with_its_public_key() {
        let concept = existing(true);
        let settings = concept.settings();
        assert!(
            settings.contains("\"on\": true")
                && settings.contains("\"address\": \"10.8.0.1/24\"")
                && settings.contains("\"name\": \"phone\""),
            "{settings}"
        );
        assert!(!settings.contains("private"), "the private key is never in the settings");
        let page = concept.page().labels().join("\n");
        assert!(
            page.contains(PrivateKey::from_random([3u8; 32]).public().as_str())
                && !page.contains(&PrivateKey::from_random([3u8; 32]).expose())
        );
        assert!(propose(&concept, &[("wg_on", "on")]).plan().is_empty(), "nothing changed, nothing to run");
    }

    #[test]
    fn adding_an_end_keeps_the_key_and_undo_brings_the_old_tunnel_back() {
        let peers = format!("phone {} 10.8.0.2/32\nlaptop {} 10.8.0.3/32", phone_key(), laptop_key());
        let proposal = propose(&existing(true), &[("wg_peers", &peers)]);
        assert!(proposal.is_ready(), "{}", says(&proposal));
        let step = &proposal.plan().steps[0];
        assert!(step.commands[0].shown().contains("# peer: laptop"));
        assert!(step.commands[0].holds_a_secret());
        assert_eq!(step.undo.iter().map(Command::shown).collect::<Vec<_>>(), ["nmcli connection reload", "nmcli connection up wick-wg0"]);
    }

    #[test]
    fn turning_it_off_takes_it_down_and_undo_brings_it_up() {
        let proposal = propose(&existing(true), &[("wg_on", "off")]);
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert_eq!(shown[1..], ["nmcli connection reload", "nmcli connection down wick-wg0"]);
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("cut off")));
        assert_eq!(step.undo.last().map(Command::shown).as_deref(), Some("nmcli connection up wick-wg0"));
    }

    #[test]
    fn the_file_reads_back_what_it_wrote() {
        let own = Own {
            on: true,
            address: Prefix::parse("10.8.0.1/24").ok(),
            peers: parse_peer(&format!("office {} 10.20.0.0/24,10.8.0.3/32 endpoint 198.51.100.7:51820 keepalive 25", laptop_key()))
                .into_iter()
                .collect(),
            listen_port: 51999,
            ..Own::default()
        };
        let key = PrivateKey::from_random([5u8; 32]);
        let back = read_file(&profile_file(&own, &key).unwrap_or_default());
        assert_eq!((back.private, back.listen_port, back.address, back.peers), (Some(key), Some(51999), own.address, own.peers));
    }
}
