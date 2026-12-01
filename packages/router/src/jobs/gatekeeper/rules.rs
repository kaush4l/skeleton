//! The gatekeeper's lists, as the owner writes them: other zones, rules for
//! traffic passing through, roads by port or protocol, and address lists
//! (typed by the owner, or downloaded from a source the owner names).
//!
//! In plain words: the zones say who may go where in big strokes ("home may
//! use the internet"). These lists say the small things: "the camera may
//! talk to the video recorder and nothing else", "games go out by line 2",
//! "never talk to these addresses". Each line is read into a checked type,
//! so nothing the owner types can start a new rule, a new word or a new
//! line in the firewall's file.
//!
//! Line shapes (one per line; the page shows them as rows):
//!
//! ```text
//! zone:          iot guest br-iot                       <name> <home|guest> <connections...>
//! forward rule:  camera-nvr 10.77.0.20 10.77.0.30 tcp 554 accept
//!                <name> <from> <to> <tcp|udp|both|any> <doors|-> <accept|drop|reject>
//! road:          games home udp 3074-3076 road 2         <name> <from> <protocol> <doors|-> road <1-7> [only <connection>]
//! address list:  nvr 10.77.0.30 10.77.0.31                <name> <address or network...>
//! downloaded:    cn https://example.org/cn.zone           <name> <https address>
//! ```
//!
//! A *from* or *to* is a zone (`home`, `uplink`, `tunnel`, `guest`,
//! `containers`, or another zone's name), an address or network
//! (`10.77.0.20`, `fd00::/64`), an address list (`@nvr`), or `any`.
//!
//! The settings file keeps each line as written, read back through the same
//! parser (`try_from = "String"`), so a hand-edited file is checked exactly
//! as the form is.
//!
//! Expert terms: zone-based forwarding rules (OpenWrt firewall4 "traffic
//! rules"), named address sets (nftables interval sets, LuCI "IP Sets",
//! banIP feeds), firewall marks for policy routing (`meta mark`, matched by
//! `ip rule fwmark`, architecture O17).

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Action, ColumnName, Node, Problem, Status};

use super::known::{KnownChoice, KnownList, KNOWN};
use super::{zone_members, FeedSeen, Seen, Settings, Zone, MOST_LIST_ADDRESSES};
use crate::firewall::{Label, Ports, Protocol, RoadMark, ROAD_MARK_MASK};
use crate::net::{Cidr, DomainName, IfName};

/// Words a zone of the owner's may not be called: the built-in zones, and
/// the words a rule uses for "everywhere".
const RESERVED: &[&str] = &["home", "uplink", "tunnel", "guest", "containers", "any", "router"];

/// The longest download address the form takes.
pub const URL_MOST: usize = 200;

/// A zone the owner adds (a VLAN's bridge, a second guest network, a
/// network for cameras): its name, how it behaves, and its connections.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NamedZone {
    pub name: Label,
    /// Like home, like guests, or isolated (which behaves like guests).
    pub like: ZoneKind,
    pub members: Vec<IfName>,
}

/// How an owner's zone behaves: like home (reaches the router's services,
/// the internet and the tunnel; never the admin doors), like guests (an
/// address and names from the router, then the internet only), or
/// **isolated**, for cameras and smart plugs: the same rules as guests (the
/// internet yes; other home networks no; the router only for an address,
/// names and the ICMP IP needs), under the word an owner reads for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneKind {
    Home,
    Guest,
    Isolated,
}

impl ZoneKind {
    /// The built-in zone whose rules it follows.
    pub fn zone(self) -> Zone {
        match self {
            ZoneKind::Home => Zone::Home,
            ZoneKind::Guest | ZoneKind::Isolated => Zone::Guest,
        }
    }

    /// Its word in a zone line.
    pub fn word(self) -> &'static str {
        match self {
            ZoneKind::Home => "home",
            ZoneKind::Guest => "guest",
            ZoneKind::Isolated => "isolated",
        }
    }
}

impl NamedZone {
    pub fn line(&self) -> String {
        let members: Vec<&str> = self.members.iter().map(IfName::as_str).collect();
        format!("{} {} {}", self.name, self.like.word(), members.join(" "))
    }

    /// The zone a home network's own bridge gets when the gatekeeper first
    /// adopts it (`br-iot` gives `iot isolated br-iot`): isolated, the
    /// safest kind, until the owner says otherwise. `None` when the bridge's
    /// name makes no zone name (a reserved word, or too long): it then
    /// stays in no zone and is turned away (fail closed).
    pub fn adopted(bridge: &IfName) -> Option<NamedZone> {
        let name = bridge.as_str().strip_prefix("br-").unwrap_or(bridge.as_str());
        if RESERVED.contains(&name) {
            return None;
        }
        Some(NamedZone { name: Label::parse(name).ok()?, like: ZoneKind::Isolated, members: vec![bridge.clone()] })
    }
}

/// Read `iot guest br-iot` (or `cameras isolated br-cam`).
pub fn parse_zone(line: &str) -> Result<NamedZone, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, like, members @ ..] = words.as_slice() else {
        return Err("write a name, home, guest or isolated, then its connections, like: iot isolated br-iot".into());
    };
    if RESERVED.contains(name) {
        return Err(format!("{name} is a word the gatekeeper already uses; choose another name."));
    }
    let like = match *like {
        "home" => ZoneKind::Home,
        "guest" => ZoneKind::Guest,
        "isolated" => ZoneKind::Isolated,
        other => return Err(format!("\"{}\" is not home, guest or isolated.", shorten(other))),
    };
    if members.is_empty() {
        return Err("name at least one connection for the zone.".into());
    }
    let members = crate::firewall::parse_names(&members.join(" "))?;
    Ok(NamedZone { name: Label::parse(name)?, like, members })
}

/// One end of a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    /// Anywhere.
    Any,
    /// A zone by its word or the owner's name for it.
    Zone(Label),
    /// One address or a network, written with no host bits.
    Address(Cidr),
    /// An address list (`@nvr`).
    List(Label),
    /// One device by its hardware address (`02:00:00:00:00:0d`), for the
    /// end traffic comes from: it matches the device's IPv4 and IPv6
    /// alike (`ether saddr`), so a road or kill switch for it cannot leak
    /// over the family it did not name (round-3 NW3-08).
    Device(crate::net::Mac),
}

impl Endpoint {
    pub fn parse(text: &str) -> Result<Endpoint, String> {
        if text == "any" {
            return Ok(Endpoint::Any);
        }
        if let Some(list) = text.strip_prefix('@') {
            return Ok(Endpoint::List(Label::parse(list)?));
        }
        if crate::net::parse_mac(text).is_some() {
            return Ok(Endpoint::Device(crate::net::Mac::parse(text)?));
        }
        if text.contains(['.', ':']) {
            let cidr = Cidr::parse(text).ok_or_else(|| format!("\"{}\" is not an address or a network.", shorten(text)))?;
            if !cidr.is_network() {
                return Err(format!("{text} has bits set after its size; write the network, like {}.", crate::address_plan::network(cidr)));
            }
            return Ok(Endpoint::Address(cidr));
        }
        Ok(Endpoint::Zone(Label::parse(text)?))
    }

    /// The family an address end forces: `Some(true)` for IPv6.
    pub fn ipv6(&self) -> Option<bool> {
        match self {
            Endpoint::Address(cidr) => Some(cidr.address.is_ipv6()),
            _ => None,
        }
    }

    /// Is it the uplink zone, or anywhere (which takes in the uplink)?
    pub fn takes_in_the_uplink(&self) -> bool {
        matches!(self, Endpoint::Any) || matches!(self, Endpoint::Zone(z) if z.as_str() == "uplink")
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Endpoint::Any => f.write_str("any"),
            Endpoint::Zone(zone) => write!(f, "{zone}"),
            // A single address is written without its size, as typed.
            Endpoint::Address(cidr) if u32::from(cidr.prefix) == if cidr.address.is_ipv6() { 128 } else { 32 } => {
                write!(f, "{}", cidr.address)
            }
            Endpoint::Address(cidr) => write!(f, "{cidr}"),
            Endpoint::List(list) => write!(f, "@{list}"),
            Endpoint::Device(mac) => write!(f, "{mac}"),
        }
    }
}

/// What a rule does with what it matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Accept,
    Drop,
    Reject,
}

impl Decision {
    pub fn word(self) -> &'static str {
        match self {
            Decision::Accept => "accept",
            Decision::Drop => "drop",
            Decision::Reject => "reject",
        }
    }

    /// The nftables verdict: a reject says "not allowed" for both families.
    pub fn nft(self) -> &'static str {
        match self {
            Decision::Accept => "accept",
            Decision::Drop => "drop",
            Decision::Reject => "reject with icmpx admin-prohibited",
        }
    }
}

/// Which traffic: a protocol (none: every protocol) and doors (none: all).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Traffic {
    pub protocol: Option<Protocol>,
    pub ports: Option<Ports>,
}

impl Traffic {
    /// Read the two words `tcp 443`, `both 3074-3076`, `udp -`, `any -`.
    fn parse(protocol: &str, ports: &str) -> Result<Traffic, String> {
        let protocol = if protocol == "any" { None } else { Some(Protocol::parse(protocol)?) };
        let ports = if ports == "-" { None } else { Some(Ports::parse(ports)?) };
        if protocol.is_none() && ports.is_some() {
            return Err("doors belong to tcp, udp or both; with any, write - for the doors.".into());
        }
        Ok(Traffic { protocol, ports })
    }

    pub fn words(&self) -> String {
        let protocol = self.protocol.map_or("any", Protocol::word);
        let ports = self.ports.map_or("-".to_string(), |p| p.to_string());
        format!("{protocol} {ports}")
    }

    /// The nftables match: `tcp dport 443`, `meta l4proto udp`, or nothing.
    pub fn nft(&self) -> String {
        match (self.protocol, self.ports) {
            (Some(protocol), Some(ports)) => protocol.nft_dport(ports),
            (Some(Protocol::Both), None) => "meta l4proto { tcp, udp }".into(),
            (Some(protocol), None) => format!("meta l4proto {}", protocol.word()),
            (None, _) => String::new(),
        }
    }
}

/// A rule for traffic passing through the router.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ForwardRule {
    pub name: Label,
    pub from: Endpoint,
    pub to: Endpoint,
    pub traffic: Traffic,
    pub decision: Decision,
}

impl ForwardRule {
    pub fn line(&self) -> String {
        format!("{} {} {} {} {}", self.name, self.from, self.to, self.traffic.words(), self.decision.word())
    }
}

/// Read `camera-nvr 10.77.0.20 10.77.0.30 tcp 554 accept`.
pub fn parse_forward_rule(line: &str) -> Result<ForwardRule, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, from, to, protocol, ports, decision] = words.as_slice() else {
        return Err("write a name, from, to, tcp/udp/both/any, the doors (- for all), then accept, drop or reject, like: camera-out 10.77.0.20 uplink any - drop".into());
    };
    let decision = match *decision {
        "accept" => Decision::Accept,
        "drop" => Decision::Drop,
        "reject" => Decision::Reject,
        other => return Err(format!("\"{}\" is not accept, drop or reject.", shorten(other))),
    };
    let rule = ForwardRule {
        name: Label::parse(name)?,
        from: Endpoint::parse(from)?,
        to: Endpoint::parse(to)?,
        traffic: Traffic::parse(protocol, ports)?,
        decision,
    };
    if let (Some(a), Some(b)) = (rule.from.ipv6(), rule.to.ipv6()) {
        if a != b {
            return Err("from and to must both be IPv4 or both IPv6.".into());
        }
    }
    Ok(rule)
}

/// Traffic sent down a road by its kind: the road rules page then picks a
/// road map for the mark (`mark road 2`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MarkRule {
    pub name: Label,
    pub from: Endpoint,
    pub traffic: Traffic,
    pub road: RoadMark,
    /// The kill switch: traffic on this road may leave only through this
    /// connection; anything else is dropped.
    pub only: Option<IfName>,
}

impl MarkRule {
    pub fn line(&self) -> String {
        let only = self.only.as_ref().map(|o| format!(" only {o}")).unwrap_or_default();
        format!("{} {} {} road {}{only}", self.name, self.from, self.traffic.words(), u8::from(self.road))
    }
}

/// Read `games home udp 3074-3076 road 2` or `tv 10.77.0.50 any - road 1 only wg0`.
pub fn parse_mark_rule(line: &str) -> Result<MarkRule, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (name, from, protocol, ports, road, only) = match words.as_slice() {
        [name, from, protocol, ports, "road", road] => (name, from, protocol, ports, road, None),
        [name, from, protocol, ports, "road", road, "only", only] => (name, from, protocol, ports, road, Some(IfName::parse(only)?)),
        _ => return Err("write a name, from, tcp/udp/both/any, the doors (- for all), then road 1 to 7 (and only <connection> for a kill switch), like: games home udp 3074 road 2".into()),
    };
    let number: u8 = road.parse().map_err(|_| format!("\"{}\" is not a road number from 1 to {}.", shorten(road), RoadMark::MOST))?;
    Ok(MarkRule {
        name: Label::parse(name)?,
        from: Endpoint::parse(from)?,
        traffic: Traffic::parse(protocol, ports)?,
        road: RoadMark::try_from(number)?,
        only,
    })
}

/// One address or network with no host bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network(pub Cidr);

impl Network {
    fn parse(text: &str) -> Result<Network, String> {
        match Endpoint::parse(text)? {
            Endpoint::Address(cidr) => Ok(Network(cidr)),
            _ => Err(format!("\"{}\" is not an address or a network.", shorten(text))),
        }
    }
}

/// A list of addresses the owner typed: `nvr 10.77.0.30 10.77.0.31`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AddressList {
    pub name: Label,
    pub addresses: Vec<Network>,
}

impl AddressList {
    pub fn line(&self) -> String {
        let shown: Vec<String> = self.addresses.iter().map(|a| Endpoint::Address(a.0).to_string()).collect();
        format!("{} {}", self.name, shown.join(" "))
    }
}

/// Read `nvr 10.77.0.30 10.77.0.31 192.0.2.0/24`.
pub fn parse_address_list(line: &str) -> Result<AddressList, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, addresses @ ..] = words.as_slice() else { return Err("write a name, then addresses or networks.".into()) };
    if addresses.is_empty() {
        return Err("write at least one address or network after the name.".into());
    }
    let mut list = Vec::new();
    for word in addresses {
        list.push(Network::parse(word)?);
    }
    Ok(AddressList { name: Label::parse(name)?, addresses: list })
}

/// A list the router downloads from an address the owner names (a
/// country's networks, a list of known bad addresses).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Feed {
    pub name: Label,
    pub url: ListUrl,
}

impl Feed {
    pub fn line(&self) -> String {
        format!("{} {}", self.name, self.url)
    }

    /// Where its download goes: nothing reads it until a plan has read and
    /// checked it.
    pub fn download(&self) -> String {
        format!("{DOWNLOADS}/{}.download", self.name)
    }
}

/// The folder downloads live in.
pub const DOWNLOADS: &str = "/var/lib/wick-gatekeeper";

/// Read `cn https://example.org/cn.zone`.
pub fn parse_feed(line: &str) -> Result<Feed, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, url] = words.as_slice() else { return Err("write a name, then the https address of the list.".into()) };
    Ok(Feed { name: Label::parse(name)?, url: ListUrl::parse(url)? })
}

/// An address a list is downloaded from: `https://`, a host name (no
/// address, no user name, no port), and a plain path. HTTPS only, so the
/// list cannot be changed on the way (docs/standard.md D-11); the fetch
/// also refuses to follow anything but HTTPS (`curl --proto =https`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListUrl(String);

impl ListUrl {
    pub fn parse(text: &str) -> Result<ListUrl, String> {
        let bad = || format!("\"{}\" is not an address like https://example.org/list.txt.", shorten(text));
        if text.len() > URL_MOST {
            return Err(format!("A list address can be at most {URL_MOST} characters."));
        }
        let rest = text.strip_prefix("https://").ok_or_else(bad)?;
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let host_ok = DomainName::parse(host).is_ok_and(|h| h.labels() >= 2 && h.as_str() == host.to_ascii_lowercase());
        let path_ok = path.chars().all(|c| c.is_ascii_alphanumeric() || "-._~/%+".contains(c));
        if !host_ok || !path_ok {
            return Err(bad());
        }
        Ok(ListUrl(text.to_string()))
    }

    pub fn host(&self) -> &str {
        let rest = self.0.trim_start_matches("https://");
        rest.split('/').next().unwrap_or(rest)
    }
}

impl fmt::Display for ListUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// Each owner's line is kept in the settings file as the owner wrote it,
// and read back through the same parser, so a hand-edited file is checked
// exactly as the form is.
impl TryFrom<String> for NamedZone {
    type Error = String;
    fn try_from(line: String) -> Result<NamedZone, String> {
        parse_zone(&line)
    }
}

impl From<NamedZone> for String {
    fn from(value: NamedZone) -> String {
        value.line()
    }
}

impl TryFrom<String> for ForwardRule {
    type Error = String;
    fn try_from(line: String) -> Result<ForwardRule, String> {
        parse_forward_rule(&line)
    }
}

impl From<ForwardRule> for String {
    fn from(value: ForwardRule) -> String {
        value.line()
    }
}

impl TryFrom<String> for MarkRule {
    type Error = String;
    fn try_from(line: String) -> Result<MarkRule, String> {
        parse_mark_rule(&line)
    }
}

impl From<MarkRule> for String {
    fn from(value: MarkRule) -> String {
        value.line()
    }
}

impl TryFrom<String> for AddressList {
    type Error = String;
    fn try_from(line: String) -> Result<AddressList, String> {
        parse_address_list(&line)
    }
}

impl From<AddressList> for String {
    fn from(value: AddressList) -> String {
        value.line()
    }
}

impl TryFrom<String> for Feed {
    type Error = String;
    fn try_from(line: String) -> Result<Feed, String> {
        parse_feed(&line)
    }
}

impl From<Feed> for String {
    fn from(value: Feed) -> String {
        value.line()
    }
}

/// A download as read: its networks, or why it was refused. Strict: every
/// line is a comment (`#`, or `;` as Spamhaus writes them), empty, or one
/// address or network with no host bits (a comment may follow it:
/// `1.10.16.0/20 ; SBL256894`); one other line refuses the whole list,
/// never a guess.
pub fn read_download(text: &str) -> Result<Vec<Cidr>, String> {
    let mut list: Vec<Cidr> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.split(['#', ';']).next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        match Cidr::parse(line).filter(Cidr::is_network) {
            Some(cidr) => list.push(cidr),
            None => return Err(format!("line {} is not an address or a network: \"{}\"", number + 1, shorten(line))),
        }
    }
    if list.is_empty() {
        return Err("it holds no address".into());
    }
    list.sort_unstable_by_key(|c| (c.address, c.prefix));
    list.dedup();
    Ok(list)
}

/// The nftables name of a list's set for one family: `list_nvr_v4`.
/// Dashes become underscores (a test checks two lists cannot meet).
pub fn set_name(list: &Label, ipv6: bool) -> String {
    format!("list_{}_{}", list.as_str().replace('-', "_"), if ipv6 { "v6" } else { "v4" })
}

/// Every list's addresses as the table will hold them: the typed ones, and
/// each downloaded one that was read and checked (others hold nothing).
pub fn lists(s: &Settings, seen: &Seen) -> Vec<(Label, Vec<Cidr>)> {
    let typed = s.address_lists.iter().map(|l| (l.name.clone(), l.addresses.iter().map(|a| a.0).collect()));
    let downloaded = s.all_feeds().into_iter().map(|f| match seen.feed(&f.name) {
        FeedSeen::Read(list) => (f.name.clone(), list),
        _ => (f.name.clone(), Vec::new()),
    });
    typed.chain(downloaded).collect()
}

/// Do two ranges meet (one holds the other's first address)?
fn overlap(a: &Cidr, b: &Cidr) -> bool {
    a.contains(b.address) || b.contains(a.address)
}

/// Rules for every list and rule: names once, zones and lists that exist,
/// no way in from the uplink, one kill switch per road, the size cap, every
/// download read and checked, and never turning away the router's own
/// networks or someone talking to it now (that would shut them out).
pub fn check_lists(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    let feeds = s.all_feeds();
    let known: Vec<Label> = KNOWN.iter().filter_map(KnownList::label).collect();
    for name in s.address_lists.iter().map(|l| &l.name).chain(s.feeds.iter().map(|f| &f.name)) {
        if known.iter().any(|k| set_name(k, false) == set_name(name, false)) {
            problems.push(Problem::about(
                "address_lists",
                format!("{name} is the name of a known list (its switch is below); give your list another name."),
            ));
        }
    }
    let names: Vec<&Label> = s.address_lists.iter().map(|l| &l.name).chain(feeds.iter().map(|f| &f.name)).collect();
    for (index, name) in names.iter().enumerate() {
        if names[..index].iter().any(|other| set_name(other, false) == set_name(name, false)) {
            problems.push(Problem::about(
                "address_lists",
                format!("Two lists are called {name} (or differ only by - and _); give each its own name."),
            ));
        }
    }
    let end_problem = |end: &Endpoint| match end {
        Endpoint::Zone(zone) if zone_members(s, &[], zone.as_str()).is_none() => Some(format!("{zone} is not a zone.")),
        Endpoint::List(list) if !names.contains(&list) => Some(format!("@{list} is not an address list.")),
        _ => None,
    };
    for name in s.blocked_lists.iter().filter(|n| !names.contains(n)) {
        problems.push(Problem::about("blocked_lists", format!("{name} is not an address list.")));
    }
    for (index, rule) in s.forward_rules.iter().enumerate() {
        let problem = |says: String| Problem::about("forward_rules", format!("{}: {says}", rule.line()));
        if s.forward_rules[..index].iter().any(|other| other.name == rule.name) {
            problems.push(problem("another rule has this name.".into()));
        }
        problems.extend([&rule.from, &rule.to].into_iter().filter_map(end_problem).map(problem));
        if matches!(rule.to, Endpoint::Device(_)) {
            problems.push(problem(
                "a hardware address names where traffic comes from, never where it goes: write the device's address or zone as the to."
                    .into(),
            ));
        }
        if rule.decision == Decision::Accept && rule.from.takes_in_the_uplink() {
            problems.push(problem("a rule may turn traffic from the uplink away, never let it in: doors in are Door forwarding's (IPv4 doors and IPv6 pinholes).".into()));
        }
    }
    for (index, rule) in s.mark_rules.iter().enumerate() {
        let problem = |says: String| Problem::about("mark_rules", format!("{}: {says}", rule.line()));
        if s.mark_rules[..index].iter().any(|other| other.name == rule.name) {
            problems.push(problem("another road has this name.".into()));
        }
        problems.extend(end_problem(&rule.from).map(problem));
        if matches!(&rule.from, Endpoint::Zone(z) if z.as_str() == "uplink") {
            problems.push(problem("roads are for traffic leaving through the router, not arriving from the uplink.".into()));
        }
        if s.mark_rules[..index].iter().any(|other| other.road == rule.road && other.only != rule.only) {
            problems.push(problem("another line puts traffic on this road with another \"only\"; one road has one kill switch.".into()));
        }
    }
    // A refused or unreadable download stops planning, unless this plan
    // downloads it again (otherwise the owner could never fix it).
    for feed in feeds.iter().filter(|_| !s.fetch_lists) {
        match seen.feed(&feed.name) {
            FeedSeen::Refused(why) => problems.push(Problem::about(
                "feeds",
                format!("The download of {} was refused: {why}. Check its address, then download it again.", feed.name),
            )),
            FeedSeen::Unreadable(why) => problems.push(Problem::about(
                "feeds",
                format!("The download of {} could not be read, so what it holds is not known: {why}", feed.name),
            )),
            FeedSeen::Missing | FeedSeen::Read(_) => {}
        }
    }
    if s.fetch_lists && feeds.is_empty() {
        problems.push(Problem::about("fetch_lists", "No downloaded list is named, so there is nothing to download."));
    }
    // A known list's keeper asks that it is not fetched too often; the
    // router never is the one that gets the home's address blocked.
    for list in s.known_on().into_iter().filter(|_| s.fetch_lists) {
        let Some(label) = list.label() else { continue };
        if let Some(age) = seen.feed_age(&label).filter(|age| *age < list.hours_apart * 3600) {
            problems.push(Problem::about(
                list.key,
                format!(
                    "{} was downloaded {} ago; its keeper asks for at least {} hour(s) between downloads (and at most one a day). The copy in use stays.",
                    list.title,
                    crate::programs::stat::age_words(age),
                    list.hours_apart
                ),
            ));
        }
    }
    let all = lists(s, seen);
    let count: usize = all.iter().map(|(_, l)| l.len()).sum();
    let most = s.tuning.get(&MOST_LIST_ADDRESSES);
    if count as i64 > most {
        problems.push(Problem::about(
            "address_lists",
            format!("The lists hold {count} addresses together; at most {most} (Most addresses in all lists)."),
        ));
    }
    let protected = protected(seen);
    let turned_away = s.turned_away_lists();
    for (name, list) in all.iter().filter(|(n, _)| turned_away.contains(n)) {
        if let Some((range, what)) = list.iter().find_map(|r| protected.iter().find(|(p, _)| overlap(r, p)).map(|(p, w)| (p, w))) {
            problems.push(Problem::about("blocked_lists", format!("{name} holds {range}, {what}; turning it away could cut the router off or shut someone out. Take it out of the list first.")));
        }
    }
    problems
}

/// Ranges a turned-away list must never hold, with what each is: the
/// router's own addresses and networks (home, uplink, every zone), and
/// whoever talks to an admin door right now.
fn protected(seen: &Seen) -> Vec<(Cidr, String)> {
    let mut out: Vec<(Cidr, String)> = Vec::new();
    for interface in seen.interfaces.iter().filter(|i| i.ifname != "lo") {
        for address in &interface.addr_info {
            if let Some(cidr) = Cidr::parse(&format!("{}/{}", address.local, address.prefixlen)) {
                out.push((crate::address_plan::network(cidr), format!("the network of the router's own {}", interface.ifname)));
            }
        }
    }
    for visitor in seen.visitors() {
        if let Some(cidr) = Cidr::parse(&visitor.from.to_string()) {
            out.push((cidr, format!("someone talking to the router's door {} right now", visitor.door)));
        }
    }
    out
}

/// The address lists and what is turned away (the `ip-sets` place).
pub fn lists_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("ip-sets"), Node::heading("Address lists")];
    if s.address_lists.is_empty() && s.feeds.is_empty() {
        card.push(Node::muted("None."));
    }
    for list in &s.address_lists {
        card.push(Node::body(format!("{}: {} addresses or networks, typed.", list.name, list.addresses.len())));
    }
    for feed in &s.feeds {
        let (badge, status) = match seen.feed(&feed.name) {
            FeedSeen::Read(list) => (format!("{} networks", list.len()), Status::Ok),
            FeedSeen::Missing => ("not downloaded yet: Apply downloads it".into(), Status::Neutral),
            FeedSeen::Refused(why) => (format!("refused: {why}"), Status::Problem),
            FeedSeen::Unreadable(why) => (format!("not known: {why}"), Status::Warning),
        };
        card.push(Node::row(vec![Node::body(format!("{}, from {}", feed.name, feed.url.host())), Node::badge(badge, status)]));
    }
    let blocked: Vec<String> = s.turned_away_lists().iter().map(Label::to_string).collect();
    card.push(Node::body(format!(
        "Turned away through the uplink, both ways: {}.",
        if blocked.is_empty() { "none".to_string() } else { blocked.join(", ") }
    )));
    card.push(Node::anchor("known-lists"));
    card.push(Node::heading("Known address lists"));
    let rows = KNOWN
        .iter()
        .map(|list| {
            let on = s.known_lists.contains(&KnownChoice::of(list));
            let now = match (on, list.label().map(|l| (seen.feed(&l), seen.feed_age(&l)))) {
                (false, _) => "-".to_string(),
                (true, Some((FeedSeen::Read(networks), age))) => {
                    let age = age.map(|a| format!(", fetched {} ago", crate::programs::stat::age_words(a))).unwrap_or_default();
                    format!("{} networks{age}", networks.len())
                }
                (true, Some((FeedSeen::Missing, _)) | None) => "not downloaded yet: Apply downloads it".to_string(),
                (true, Some((FeedSeen::Refused(why), _))) => format!("refused: {why}"),
                (true, Some((FeedSeen::Unreadable(why), _))) => format!("not known: {why}"),
            };
            vec![
                Node::body(list.title),
                if on { Node::badge("on", Status::Ok) } else { Node::muted("off") },
                Node::body(now),
                Node::muted(format!("about {} networks, {} KiB", list.typical_entries, list.typical_kib)),
                Node::muted(format!("{}. Kept by {}.", list.licence, list.maintainer)),
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("list", "IP reputation feed"),
        ColumnName::new("on", "enabled"),
        ColumnName::new("now", "set elements"),
        ColumnName::new("usual size", "typical entries (2026-12-01)"),
        ColumnName::new("licence", "terms, maintainer"),
    ];
    card.push(Node::Table { columns, rows });
    card.push(Node::muted("A known list is one switch below: downloaded over HTTPS like your own lists, checked line by line, kept as the last good copy, and turned away through the uplink both ways. Refresh it with \"Download the address lists again now\" (a schedule may do it once a day)."));
    card.push(Node::muted("A downloaded list is only as good as its source: the router never makes one up, and a country's list says where an address was handed out, not who uses it. Every line is checked before use; a list that changes is used only from the next Apply."));
    Node::card(card)
}

/// The roads by port or protocol (the `marks` place).
pub fn roads_card(s: &Settings) -> Node<Action> {
    let mut card = vec![Node::anchor("marks"), Node::heading("Roads by port or protocol")];
    if s.mark_rules.is_empty() {
        card.push(Node::muted("None: every packet takes the road the road map gives it."));
    }
    for rule in &s.mark_rules {
        let only = rule.only.as_ref().map(|o| format!("; it may leave only through {o} (kill switch)")).unwrap_or_default();
        card.push(Node::body(format!(
            "{}: {} from {} goes on road {} (mark {}){only}.",
            rule.name,
            rule.traffic.words(),
            rule.from,
            u8::from(rule.road),
            rule.road.with_mask()
        )));
    }
    card.push(Node::muted(format!(
        "A road is chosen on the Road rules page: a rule with mark road 2 (fwmark {}/{ROAD_MARK_MASK:#010x}) picks its road map; without one, marked traffic takes the normal road. Only traffic the router passes on is marked, never traffic for the router's own networks.",
        RoadMark::try_from(2).map(RoadMark::value).map_or(String::new(), |v| format!("{v:#010x}"))
    )));
    card.push(Node::link("Road rules", Action::open("road-rules")));
    Node::card(card)
}

/// Typed text, made safe to repeat in a sentence.
fn shorten(text: &str) -> String {
    wick_core::plan::shown(text, wick_core::plan::ECHO_MOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_line_reads_back_as_written() {
        assert_eq!(parse_zone("iot guest br-iot br-iot2").map(|z| z.line()), Ok("iot guest br-iot br-iot2".into()));
        assert_eq!(parse_zone("cameras isolated br-cam").map(|z| z.line()), Ok("cameras isolated br-cam".into()));
        for line in ["camera-nvr 10.77.0.20 10.77.0.30 tcp 554 accept", "out @bad uplink any - drop", "lab lab home both 80-81 reject"] {
            assert_eq!(parse_forward_rule(line).map(|r| r.line()), Ok(line.to_string()));
        }
        for line in ["games home udp 3074-3076 road 2", "tv 10.77.0.50 any - road 1 only wg0"] {
            assert_eq!(parse_mark_rule(line).map(|r| r.line()), Ok(line.to_string()));
        }
        assert_eq!(parse_address_list("nvr 10.77.0.30 fd00::/64").map(|l| l.line()), Ok("nvr 10.77.0.30 fd00::/64".into()));
        assert_eq!(
            parse_feed("cn https://example.org/zones/cn.zone").map(|f| f.download()),
            Ok("/var/lib/wick-gatekeeper/cn.download".into())
        );
    }

    #[test]
    fn badly_written_lines_say_what_is_wrong() {
        assert!(parse_zone("home home br-x").is_err_and(|e| e.contains("already uses")));
        assert!(parse_zone("iot trusted br-iot").is_err_and(|e| e.contains("not home, guest or isolated")));
        assert!(parse_forward_rule("x home uplink any 80 accept").is_err_and(|e| e.contains("doors belong to")));
        assert!(parse_forward_rule("x 10.77.0.5 fd00::1 tcp 80 accept").is_err_and(|e| e.contains("both be IPv4 or both IPv6")));
        assert!(parse_forward_rule("x 10.77.0.5/24 uplink any - drop").is_err_and(|e| e.contains("bits set after")));
        assert!(parse_forward_rule("x home uplink tcp 80 allow").is_err_and(|e| e.contains("not accept, drop or reject")));
        assert!(parse_forward_rule("x home \"uplink tcp 80 accept").is_err());
        assert!(parse_mark_rule("x home udp 53 road 8").is_err_and(|e| e.contains("1 to 7")));
        assert!(parse_mark_rule("x home udp 53 road 2 only ../x").is_err());
        assert!(parse_address_list("x home").is_err());
    }

    #[test]
    fn a_list_address_is_https_with_a_host_name_and_a_plain_path() {
        assert!(ListUrl::parse("https://www.example.org/ipblocks/cn-aggregated.zone").is_ok());
        for bad in [
            "http://example.org/x",
            "https://192.0.2.1/x",
            "https://user@example.org/x",
            "https://example.org:8443/x",
            "https://example.org/x?y=1",
            "https://example.org/a b",
            "-https://example.org",
        ] {
            assert!(ListUrl::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_download_is_read_strictly_and_one_bad_line_refuses_it() {
        assert_eq!(read_download("# cn\n203.0.113.0/24\n198.51.100.0/24 # two\n\n203.0.113.0/24\n2001:db8::/32\n").map(|l| l.len()), Ok(3));
        assert!(read_download("203.0.113.0/24\n<html>\n").is_err_and(|e| e.contains("line 2")));
        assert!(read_download("203.0.113.5/24\n").is_err(), "host bits are not a network");
        assert!(read_download("# nothing\n").is_err_and(|e| e.contains("no address")));
    }

    #[test]
    fn set_names_are_nft_words_one_per_family() {
        let name = Label::parse("bad-list").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(set_name(&name, false), "list_bad_list_v4");
        assert_eq!(set_name(&name, true), "list_bad_list_v6");
    }
}
