//! The cable way of running the uplink: a NetworkManager Ethernet profile.
//!
//! In plain words: a cable runs from the provider's box into one of the
//! router's Ethernet ports, and NetworkManager keeps a profile for that port
//! that says how to get an address on it: ask for one (DHCP) or use the one
//! typed in. A phone sharing its internet over USB is such a port too.
//!
//! Which profile: the one named in this way's own settings (`uplink.json`,
//! `way_settings`), or, the first time, the active Ethernet profile that
//! holds the road to the internet. The board has two Ethernet ports (`end0`
//! and a USB one) and no cable in either, so this way is not in use there;
//! its plans are tested with hand-written answers.
//!
//! The port's own settings are this way's ([`Own`]): a borrowed hardware
//! address (MAC clone, `802-3-ethernet.cloned-mac-address`), the largest
//! packet (`802-3-ethernet.mtu`, the [`MTU`] parameter) and the provider's
//! VLAN tag (the [`VLAN_ID`] parameter). A tagged uplink is a second
//! profile, `wick-uplink-vlan` on `<port>.<id>`, written whole by this way
//! ([`port`](super::port)); it then holds the address settings, and the
//! port's own profile keeps only the link (`ipv4.method disabled`,
//! `ipv6.method disabled`: with neither, NetworkManager activates it at
//! once instead of waiting for an address that never comes).
//!
//! What it reads: the profile list and device list (and each Ethernet
//! port's driver, for a phone over USB), the profile's address fields
//! (`nmcli -t -f ... connection show <profile>`) and its port fields
//! (`802-3-ethernet.mtu,802-3-ethernet.cloned-mac-address`), the tagged
//! profile's file when there is one, the device's addresses and DHCP
//! answer, `ip -j addr`, the IPv4 and IPv6 routes, and the internet check
//! when it is on.
//!
//! What Apply does, as one step, without a tag: `nmcli connection modify
//! <profile> ipv4.method ... ipv4.addresses ... ipv4.gateway ... ipv4.dns
//! ...`, when the port settings change also `nmcli connection modify
//! <profile> 802-3-ethernet.mtu <n> 802-3-ethernet.cloned-mac-address
//! <mac>`, then `nmcli --wait <s> connection up <profile>`, which must bring
//! the uplink up within the time limit or the step fails. Undo sets every
//! field back exactly as it was read and brings the profile up again. There
//! is no secret here, so `nmcli connection modify` is safe to use. With a
//! tag: write the tagged profile's file, `nmcli connection reload`, take
//! the addresses off the port's profile (IPv4 and IPv6) and bring it up,
//! then bring the tagged profile up; undo removes the file (the applier),
//! reloads, puts the port's fields back and brings it up. Every step is
//! high impact.
//!
//! **Handing over** ([`Way::HANDOVER`], round-3 judging CD3-01): to another
//! way, this way's stop takes the uplink off the cable: without a tag the
//! port's own profile keeps only the link (`ipv4.method disabled`,
//! `ipv6.method disabled`), so a login can run on the same port; with a
//! tag the tagged profile's file goes. From another way, its start is the
//! usual plan, giving the port its IPv6 back when a handover left it only
//! the link. On the board, with no cable plugged in, the move is refused
//! with that sentence.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use wick_core::{
    Allow, Answer, Answers, Change, Changes, Command, Field, FieldKind, Look, Need, Parameter, Plan, Problem, Step, Thing, Tuning, Way,
    WayAbout,
};

use super::port::{self, MacChoice, VLAN_ID, VLAN_PROFILE};
use super::{
    check_look, default_route_devices, notice, profile_matches, see_interface, see_ports, see_tethers, settings_from_profile, tether_looks,
    Seen, Settings, Uplink, BRING_UP, JOIN_SECONDS, PROFILE_FIELDS, READ_DRIVER, READ_PROFILE, RELOAD,
};
use crate::address_plan::Prefix;
use crate::net::IfName;
use crate::programs::nmcli::{self, Profile};
use crate::programs::{curl, ip};

/// NetworkManager's name for an Ethernet profile's type.
const ETHERNET: &str = "802-3-ethernet";

/// The ways NetworkManager can get an IPv4 address that this way can put
/// back on undo.
const METHODS: &[&str] = &["auto", "manual", "disabled", "link-local"];

/// The port fields this way reads and sets. Never a secret. IPv6's method
/// is read so a tag can make the port's own profile link-only, and undo
/// can put it back.
pub const PORT_FIELDS: &str = "802-3-ethernet.mtu,802-3-ethernet.cloned-mac-address,ipv6.method";

/// The IPv6 methods NetworkManager has, which undo may put back.
const IPV6_METHODS: &[&str] = &["auto", "dhcp", "manual", "ignore", "disabled", "link-local", "shared"];

pub const READ_PORT: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", PORT_FIELDS, "connection", "show", "*"] };

/// The largest packet on the cable. 0 leaves it to the port, which is what
/// NetworkManager does by default (`802-3-ethernet.mtu` 0, "auto").
pub const MTU: Parameter = Parameter {
    key: "mtu",
    label: "Largest packet (MTU)",
    help: "The largest packet the uplink sends, in bytes. 0 leaves it to the port (1500 on almost every Ethernet port). Lower it only when the provider says so; from 1280, the least IPv6 allows.",
    unit: "bytes",
    default: 0,
    min: 0,
    max: 9_000,
};

pub const WAY: WayAbout = WayAbout {
    job: "uplink",
    id: "cable",
    title: "Cable (NetworkManager Ethernet profile)",
    trade_off: "The steadiest road: a cable from the provider's box (or a phone shared over USB) into an Ethernet port, nothing to join and no password, with the port's hardware address, packet size and VLAN tag; it needs a cable, and each change brings the port up again (a few seconds without internet).",
    reads: &[
        nmcli::READ_LIST,
        nmcli::READ_DEVICE_LIST,
        nmcli::READ_DEVICE,
        READ_PROFILE,
        READ_PORT,
        READ_DRIVER,
        Allow::File { path: "/etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection" },
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        curl::READ_PROBE,
    ],
    changes: &[
        Change::high(
            Allow::Program {
                program: "nmcli",
                args: &["connection", "modify", "*", "ipv4.method", "*", "ipv4.addresses", "?", "ipv4.gateway", "?", "ipv4.dns", "?"],
            },
            "sets how the uplink gets its address; a wrong address or next router cuts the internet",
        ),
        Change::high(
            Allow::Program {
                program: "nmcli",
                args: &["connection", "modify", "*", "802-3-ethernet.mtu", "*", "802-3-ethernet.cloned-mac-address", "?"],
            },
            "sets the port's packet size and hardware address; a provider that knows another address, or a size the line cannot carry, cuts the internet",
        ),
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "modify", "*", "ipv6.method", "*"] },
            "turns IPv6 on the port's own profile off while a tagged profile carries the uplink, or back on",
        ),
        Change::high(
            Allow::File { path: "/etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection" },
            "writes the tagged uplink's profile: the provider's VLAN number and how to get an address on it",
        ),
        Change::high(RELOAD, "makes NetworkManager read its profile files again; a tagged uplink may come up at once"),
        Change::high(BRING_UP, "brings the uplink up again: the internet drops while it comes up"),
    ],
    needs: &[Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the uplink", install: "apt install network-manager" }],
    source: file!(),
};

pub struct Cable;

/// This way's own settings: which profile, on which port, and the port's
/// own settings. The profile and port are adopted the first time and
/// changed by editing `uplink.json` (moving the uplink to another port is a
/// bigger change than one plan); the borrowed address is on the form, the
/// packet size and VLAN under "Advanced details".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub profile: String,
    #[serde(default, skip_serializing_if = "IfName::is_empty")]
    pub interface: IfName,
    /// The hardware address the port shows the provider; empty: its own.
    #[serde(default, skip_serializing_if = "MacChoice::is_unset")]
    pub mac: MacChoice,
    /// The packet size and VLAN tag ([`MTU`], [`VLAN_ID`]).
    #[serde(default, skip_serializing_if = "Tuning::is_empty")]
    pub tuning: Tuning,
}

/// What only this way needs from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The profile it drives, from the list, if there is one.
    pub profile: Option<Profile>,
    /// Its interface (the port).
    pub interface: Option<String>,
    /// The profile's address fields as NetworkManager printed them.
    pub fields: BTreeMap<String, String>,
    /// The profile's port fields (packet size, borrowed address).
    pub port_fields: BTreeMap<String, String>,
    /// Ethernet ports NetworkManager knows, with their state.
    pub ports: Vec<(String, String)>,
    /// The tagged uplink's profile from the list, its file (wick's own,
    /// read back) and its address fields, when there is one.
    pub vlan_profile: Option<Profile>,
    pub vlan_file: Option<String>,
    pub vlan_fields: BTreeMap<String, String>,
    /// The interface the road to the internet leaves by: the port, or its
    /// tagged interface.
    pub uplink: Option<String>,
    /// That interface holds a road to the internet now.
    pub has_default: bool,
}

impl Facts {
    /// The VLAN the tagged profile carries now, if there is one.
    fn vlan_now(&self) -> Option<u16> {
        self.vlan_file.as_deref().and_then(port::vlan_id_in)
    }
}

/// The IPv4 part of a profile as it was read, checked, so undo can put it
/// back exactly and nothing odd lands on a command line.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ipv4Now {
    method: String,
    addresses: Vec<Prefix>,
    gateway: Option<Ipv4Addr>,
    dns: Vec<Ipv4Addr>,
}

impl Ipv4Now {
    fn read(fields: &BTreeMap<String, String>) -> Option<Ipv4Now> {
        let get = |key: &str| fields.get(key).map(|v| v.trim().to_string()).unwrap_or_default();
        let method = get("ipv4.method");
        if !METHODS.contains(&method.as_str()) {
            return None;
        }
        let list = |text: String| -> Option<Vec<String>> {
            Some(text.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect())
        };
        let addresses = list(get("ipv4.addresses"))?.iter().map(|a| Prefix::parse(a).ok()).collect::<Option<Vec<_>>>()?;
        let gateway = match get("ipv4.gateway").as_str() {
            "" | "--" => None,
            text => Some(text.parse().ok()?),
        };
        let dns = list(get("ipv4.dns"))?.iter().map(|d| d.parse().ok()).collect::<Option<Vec<_>>>()?;
        Some(Ipv4Now { method, addresses, gateway, dns })
    }

    /// The four values for `nmcli connection modify`, in order.
    fn values(&self) -> [String; 4] {
        let join = |list: Vec<String>| list.join(",");
        [
            self.method.clone(),
            join(self.addresses.iter().map(Prefix::to_string).collect()),
            self.gateway.map(|g| g.to_string()).unwrap_or_default(),
            join(self.dns.iter().map(Ipv4Addr::to_string).collect()),
        ]
    }

    fn from_settings(s: &Settings) -> Ipv4Now {
        if s.fixed {
            Ipv4Now { method: "manual".into(), addresses: s.address.into_iter().collect(), gateway: s.gateway, dns: s.name_servers.clone() }
        } else {
            Ipv4Now { method: "auto".into(), addresses: Vec::new(), gateway: None, dns: Vec::new() }
        }
    }

    /// No address at all: the port's profile while a tagged profile on it
    /// carries the uplink.
    fn off() -> Ipv4Now {
        Ipv4Now { method: "disabled".into(), addresses: Vec::new(), gateway: None, dns: Vec::new() }
    }
}

/// The port fields as read and checked, so undo puts them back exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PortNow {
    /// 0: left to the port (`auto`).
    mtu: i64,
    mac: MacChoice,
}

impl PortNow {
    /// `None` when the fields were not printed (the look failed) or hold
    /// something this way could not put back.
    fn read(fields: &BTreeMap<String, String>) -> Option<PortNow> {
        let mtu = match fields.get("802-3-ethernet.mtu")?.trim() {
            "auto" | "" | "0" => 0,
            number => number.parse::<i64>().ok().filter(|n| (1..=65_535).contains(n))?,
        };
        let mac = MacChoice::parse(fields.get("802-3-ethernet.cloned-mac-address").map(String::as_str).unwrap_or_default()).ok()?;
        Some(PortNow { mtu, mac })
    }

    fn wanted(own: &Own) -> PortNow {
        PortNow { mtu: own.tuning.get(&MTU), mac: own.mac.clone() }
    }
}

/// The port profile's IPv6 method as read, when it is one NetworkManager
/// has (so undo can put it back).
fn ipv6_now(fields: &BTreeMap<String, String>) -> Option<String> {
    fields.get("ipv6.method").map(|m| m.trim().to_string()).filter(|m| IPV6_METHODS.contains(&m.as_str()))
}

/// The profile this way drives: the one in its own settings, or the active
/// Ethernet profile with the road to the internet.
fn choose(own: &Own, profiles: &[Profile], defaults: &[String]) -> Option<Profile> {
    if !own.profile.is_empty() {
        return profiles.iter().find(|p| p.name == own.profile).cloned();
    }
    let ethernet = profiles.iter().filter(|p| p.kind == ETHERNET && p.active);
    let mut ethernet: Vec<&Profile> = ethernet.collect();
    ethernet.sort_by_key(|p| !p.device.as_ref().is_some_and(|d| defaults.contains(d)));
    ethernet.first().map(|p| (*p).clone())
}

/// The port's settings as the page shows them, read from the machine: the
/// tagged profile's file while there is one, else the port's profile.
fn port_rows(port: &str, facts: &Facts) -> Vec<(String, String, String)> {
    let (mtu, mac) = match &facts.vlan_file {
        Some(file) => (port::key_in(file, "ethernet", "mtu"), port::key_in(file, "ethernet", "cloned-mac-address")),
        None => (facts.port_fields.get("802-3-ethernet.mtu").cloned(), facts.port_fields.get("802-3-ethernet.cloned-mac-address").cloned()),
    };
    let mtu = mtu.filter(|m| !m.is_empty() && m != "auto" && m != "0").unwrap_or_else(|| "left to the port (auto)".into());
    let mac = mac.filter(|m| !m.is_empty()).unwrap_or_else(|| "the port's own".into());
    let vlan = facts.vlan_now().map_or("none".to_string(), |id| format!("{id} (profile {VLAN_PROFILE})"));
    let row = |a: &str, b: &str, c: String| (a.to_string(), b.to_string(), c);
    vec![
        row("Port", "WAN port", port.to_string()),
        row("Provider VLAN", "802.1Q VLAN id", vlan),
        row("Largest packet", "MTU, bytes", mtu),
        row("Hardware address shown", "cloned MAC address", mac),
    ]
}

impl Way<Uplink> for Cable {
    type Own = Own;
    type Facts = Facts;
    const PARAMETERS: &'static [Parameter] = &[MTU, VLAN_ID];
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn tuning(own: &mut Own) -> Option<&mut Tuning> {
        Some(&mut own.tuning)
    }

    fn looks(&self, settings: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks =
            vec![nmcli::list(), nmcli::device_list(), ip::addresses(), ip::routes_v4(), ip::routes_v6(), Look::file(&port::vlan_path())];
        looks.extend(tether_looks(seen));
        if let Some(profile) = &facts.profile {
            looks.push(nmcli::show(PROFILE_FIELDS, &profile.name));
            looks.push(nmcli::show(PORT_FIELDS, &profile.name));
        }
        if facts.vlan_profile.is_some() {
            looks.push(nmcli::show(PROFILE_FIELDS, VLAN_PROFILE));
        }
        if let Some(uplink) = &facts.uplink {
            looks.push(nmcli::device(uplink));
            if settings.check_internet {
                looks.push(check_look(settings, uplink));
            }
        }
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let mut seen = Seen { medium: "a cable".into(), source: "NetworkManager (nmcli) and ip".into(), ..Seen::default() };
        let mut facts = Facts::default();
        see_ports(&mut seen, answers);
        see_tethers(&mut seen, answers);
        let profiles = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
        let devices = answers.text(&nmcli::device_list()).map(nmcli::parse_device_list).unwrap_or_default();
        facts.ports = devices.iter().filter(|d| d.kind == "ethernet").map(|d| (d.interface.clone(), d.state.clone())).collect();
        facts.vlan_profile = profiles.iter().find(|p| p.name == VLAN_PROFILE).cloned();
        match answers.get(&Look::file(&port::vlan_path())) {
            Some(Answer::Text(text)) => facts.vlan_file = Some(text.clone()),
            Some(Answer::Failed(why)) => seen.notes.push(format!("{} could not be read: {why}", port::vlan_path())),
            _ => {}
        }
        let defaults = default_route_devices(answers);
        facts.profile = choose(own, &profiles, &defaults);
        let Some(profile) = facts.profile.clone() else {
            let ports: Vec<String> = facts.ports.iter().map(|(port, state)| format!("{port} ({state})")).collect();
            seen.notes.push(format!(
                "No Ethernet profile is active, so there is no cable uplink now. Ethernet ports: {}.",
                if ports.is_empty() { "none".into() } else { ports.join(", ") }
            ));
            return (seen, facts);
        };
        let interface = if own.interface.is_empty() { profile.device.clone() } else { Some(own.interface.to_string()) };
        facts.interface = interface.clone().filter(|i| crate::net::is_interface_name(i));
        let tagged = facts.vlan_profile.as_ref().filter(|p| p.active).and_then(|p| p.device.clone());
        facts.uplink = tagged.clone().filter(|t| crate::net::is_interface_name(t)).or(facts.interface.clone());
        seen.profile = Some(if tagged.is_some() { format!("{VLAN_PROFILE} (on {})", profile.name) } else { profile.name.clone() });
        if let Some(uplink) = facts.uplink.clone() {
            facts.has_default = defaults.contains(&uplink);
            see_interface(&mut seen, settings, &uplink, answers);
        }
        match answers.get(&nmcli::show(PROFILE_FIELDS, &profile.name)) {
            Some(Answer::Text(text)) => facts.fields = nmcli::parse_fields(text),
            Some(Answer::Failed(why)) => seen.notes.push(format!("The profile {} could not be read: {why}", profile.name)),
            _ => {}
        }
        match answers.get(&nmcli::show(PORT_FIELDS, &profile.name)) {
            Some(Answer::Text(text)) => facts.port_fields = nmcli::parse_fields(text),
            Some(Answer::Failed(why)) => seen.notes.push(format!("The port settings of {} could not be read: {why}", profile.name)),
            _ => {}
        }
        if let Some(Answer::Text(text)) = answers.get(&nmcli::show(PROFILE_FIELDS, VLAN_PROFILE)) {
            facts.vlan_fields = nmcli::parse_fields(text);
        }
        let carrying = if facts.vlan_file.is_some() { &facts.vlan_fields } else { &facts.fields };
        if let Some(method) = carrying.get("ipv4.method") {
            seen.fixed = Some(method == "manual");
        }
        if let Some(port) = &facts.interface {
            seen.port_rows = port_rows(port, &facts);
        }
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.profile.as_ref().is_some_and(|p| p.kind == ETHERNET && p.active) && facts.has_default
    }

    fn adopt(&self, _seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let tagged = facts.vlan_file.is_some();
        let settings = settings_from_profile(if tagged { &facts.vlan_fields } else { &facts.fields });
        let mut own = Own {
            profile: facts.profile.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
            interface: facts.interface.as_deref().and_then(|i| IfName::parse(i).ok()).unwrap_or_default(),
            ..Own::default()
        };
        let (mtu, mac) = match &facts.vlan_file {
            Some(file) => {
                (port::key_in(file, "ethernet", "mtu").and_then(|m| m.parse().ok()), port::key_in(file, "ethernet", "cloned-mac-address"))
            }
            None => {
                let now = PortNow::read(&facts.port_fields);
                (now.as_ref().map(|p| p.mtu), now.map(|p| p.mac.as_str().to_string()))
            }
        };
        own.mac = mac.and_then(|m| MacChoice::parse(&m).ok()).unwrap_or_default();
        own.tuning.set(&MTU, mtu.unwrap_or(0));
        own.tuning.set(&VLAN_ID, i64::from(facts.vlan_now().unwrap_or(0)));
        (settings, own)
    }

    fn fields(&self, own: &Own) -> Vec<Field> {
        vec![Field::new(
            "cable_mac",
            "Borrowed hardware address",
            "MAC clone: 802-3-ethernet.cloned-mac-address (a MAC, or permanent, preserve, random, stable)",
            "Empty: the port's own hardware address. Type another device's (the old router's, like 02:00:00:00:00:1a) only when the provider serves just the device it knew.",
            FieldKind::Text { max_len: 17 },
            own.mac.as_str(),
        )]
    }

    fn take(&self, own: &mut Own, changes: &Changes) -> Vec<Problem> {
        match changes.get("cable_mac").map(MacChoice::parse) {
            Some(Ok(mac)) => own.mac = mac,
            Some(Err(why)) => return vec![Problem::about("cable_mac", why)],
            None => {}
        }
        Vec::new()
    }

    fn check(&self, _old: &Settings, _new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let Some(profile) = &facts.profile else {
            let ports: Vec<&str> = facts.ports.iter().filter(|(_, state)| state != "unmanaged").map(|(p, _)| p.as_str()).collect();
            return vec![Problem::general(format!(
                "There is no cable uplink to change: no Ethernet profile is active. Plug the provider's cable into one of the Ethernet ports ({}); NetworkManager then makes a profile this page can change.",
                if ports.is_empty() { "this router has none".to_string() } else { ports.join(", ") }
            ))];
        };
        let mut problems = Vec::new();
        if profile.kind != ETHERNET {
            problems.push(Problem::general(format!(
                "The profile {} is not an Ethernet profile ({}); the cable way only changes Ethernet profiles.",
                profile.name, profile.kind
            )));
        }
        if !nmcli::is_safe_profile_name(&profile.name) {
            problems.push(Problem::general(format!(
                "The profile \"{}\" has a name this page does not put on a command line (letters, digits, ., _, - and @ only). Rename it in NetworkManager, or set way_settings.profile in uplink.json.",
                profile.name
            )));
        }
        if facts.interface.is_none() {
            problems.push(Problem::general("The uplink's port could not be found; set way_settings.interface in uplink.json."));
        }
        if !own.profile.is_empty() && own.profile != profile.name {
            problems.push(Problem::general("The profile in uplink.json was not found."));
        }
        if Ipv4Now::read(&facts.fields).is_none() || PortNow::read(&facts.port_fields).is_none() || ipv6_now(&facts.port_fields).is_none() {
            problems.push(Problem::general(format!(
                "The address or port fields of {} could not be read (or hold something this way could not put back), so a change could not be undone. Nothing can be planned until they can.",
                profile.name
            )));
        }
        let mtu = own.tuning.get(&MTU);
        if (1..port::LEAST_MTU).contains(&mtu) {
            problems.push(Problem::about(
                "mtu",
                format!(
                    "{mtu} bytes is too small: IPv6 needs at least {} (RFC 8200, section 5). Use 0 to leave it to the port.",
                    port::LEAST_MTU
                ),
            ));
        }
        if facts.vlan_profile.is_some() && facts.vlan_file.is_none() {
            problems.push(Problem::general(format!(
                "A profile named {VLAN_PROFILE} exists, but not in {}, the one file this way writes; remove or rename it in NetworkManager first.",
                port::vlan_path()
            )));
        }
        let tagging = facts.vlan_file.is_none() && own.tuning.get(&VLAN_ID) > 0;
        if let Some(method) = ipv6_now(&facts.port_fields).filter(|m| tagging && (m == "manual" || m == "shared")) {
            problems.push(Problem::about(
                "vlan_id",
                format!("The profile {} has IPv6 set by hand (ipv6.method {method}); with a tag, the port keeps only the link. Clear its IPv6 addresses in NetworkManager first.", profile.name),
            ));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let (Some(profile), Some(port_name), Some(before), Some(port_before), Some(ipv6_before)) = (
            &facts.profile,
            &facts.interface,
            Ipv4Now::read(&facts.fields),
            PortNow::read(&facts.port_fields),
            ipv6_now(&facts.port_fields),
        ) else {
            return Plan::empty();
        };
        let name = profile.name.as_str();
        let wait = new.tuning.get(&JOIN_SECONDS).to_string();
        let up = |profile: &str| Command::program_with("nmcli", ["--wait", &wait, "connection", "up", profile].map(String::from).to_vec());
        let reload = Command::program("nmcli", &["connection", "reload"]);
        let wanted = PortNow::wanted(own);
        let vlan = u16::try_from(own.tuning.get(&VLAN_ID)).unwrap_or(0);
        let path = port::vlan_path();
        let step = match (facts.vlan_now(), vlan) {
            (None, 0) => {
                let same_address = profile_matches(new, &facts.fields);
                let same_port = port_before == wanted;
                if same_address && same_port {
                    return Plan::empty();
                }
                let mut step = Step::new(says(name, new, same_address, same_port));
                if !same_address {
                    step = step.run(modify(name, &Ipv4Now::from_settings(new))).undo(modify(name, &before));
                }
                if !same_port {
                    step = step.run(modify_port(name, &wanted)).undo(modify_port(name, &port_before));
                }
                step.run(up(name)).undo(up(name))
            }
            (None, id) => {
                let Some(file) = port::vlan_file(port_name, id, None, Some(new), wanted.mtu, &wanted.mac) else { return Plan::empty() };
                Step::new(format!(
                    "Tag the uplink with the provider's VLAN {id} ({} on {port_name}, profile {VLAN_PROFILE}); the port's own profile {name} keeps only the link",
                    port::vlan_interface(port_name, id)
                ))
                .run(Command::write_file(&path, file))
                .run(reload.clone())
                .run(modify(name, &Ipv4Now::off()))
                .run(modify_ipv6(name, "disabled"))
                .run(up(name))
                .run(up(VLAN_PROFILE))
                .undo(reload)
                .undo(modify(name, &before))
                .undo(modify_ipv6(name, &ipv6_before))
                .undo(up(name))
            }
            (Some(_), 0) => Step::new(format!(
                "Take the provider's VLAN tag off the uplink: remove {VLAN_PROFILE}, and {name} on {port_name} carries the uplink again"
            ))
            .run(Command::remove_file(&path))
            .run(reload.clone())
            .run(modify(name, &Ipv4Now::from_settings(new)))
            .run(modify_port(name, &wanted))
            .run(modify_ipv6(name, "auto"))
            .run(up(name))
            .undo(reload)
            .undo(modify(name, &before))
            .undo(modify_port(name, &port_before))
            .undo(modify_ipv6(name, &ipv6_before))
            .undo(up(name))
            .undo(up(VLAN_PROFILE)),
            (Some(_), id) => {
                let Some(file) = port::vlan_file(port_name, id, None, Some(new), wanted.mtu, &wanted.mac) else { return Plan::empty() };
                if facts.vlan_file.as_deref() == Some(file.as_str()) {
                    return Plan::empty();
                }
                Step::new(format!("Change the tagged uplink ({VLAN_PROFILE}, VLAN {id} on {port_name}) and bring it up again"))
                    .run(Command::write_file(&path, file))
                    .run(reload.clone())
                    .run(up(VLAN_PROFILE))
                    .undo(reload)
                    .undo(up(VLAN_PROFILE))
            }
        };
        Plan::new(vec![step.notice(notice(seen))])
    }

    /// Hand the uplink to another way (a login on the cable, someone
    /// else's Wi-Fi): the cable stops carrying it. Without a tag, the
    /// port's profile keeps only the link (no IPv4, no IPv6), the way it
    /// does under a tag, so PPPoE can log in on the same port; with a tag,
    /// the tagged profile's file goes (the port's profile already keeps
    /// only the link). Undo puts every field and the file back and brings
    /// the profile up again.
    fn stop(&self, settings: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Step> {
        let (Some(profile), Some(port_name), Some(before), Some(ipv6_before)) =
            (&facts.profile, &facts.interface, Ipv4Now::read(&facts.fields), ipv6_now(&facts.port_fields))
        else {
            return Vec::new();
        };
        let name = profile.name.as_str();
        let wait = settings.tuning.get(&JOIN_SECONDS).to_string();
        let up = |profile: &str| Command::program_with("nmcli", ["--wait", &wait, "connection", "up", profile].map(String::from).to_vec());
        let reload = Command::program("nmcli", &["connection", "reload"]);
        let step = match facts.vlan_now() {
            None => Step::new(format!("Take the address off the cable ({name} on {port_name}): the port keeps only the link"))
                .run(modify(name, &Ipv4Now::off()))
                .run(modify_ipv6(name, "disabled"))
                .run(up(name))
                .undo(modify(name, &before))
                .undo(modify_ipv6(name, &ipv6_before))
                .undo(up(name)),
            Some(id) => Step::new(format!("Take the tagged uplink off the cable ({VLAN_PROFILE}, VLAN {id} on {port_name})"))
                .run(Command::remove_file(&port::vlan_path()))
                .run(reload.clone())
                .undo(reload)
                .undo(up(VLAN_PROFILE)),
        };
        vec![step.notice("The internet stops going through the cable now; the next step brings the new uplink up.")]
    }

    /// Take the uplink over from another way: the usual plan, and IPv6 back
    /// on the port's profile when a handover away from the cable left it
    /// only the link (its usual plan changes only IPv4 without a tag).
    fn start(&self, old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Result<Plan, Vec<Problem>> {
        let mut plan = self.plan(old, new, own, seen, facts);
        let untagged = facts.vlan_now().is_none() && own.tuning.get(&VLAN_ID) == 0;
        if let (true, Some(profile), Some(ipv6_before)) = (untagged, &facts.profile, ipv6_now(&facts.port_fields)) {
            if ipv6_before == "disabled" {
                let name = profile.name.as_str();
                let ipv6 = Step::new(format!("Let the cable's profile ({name}) take IPv6 from the provider again"))
                    .run(modify_ipv6(name, "auto"))
                    .undo(modify_ipv6(name, &ipv6_before));
                plan.steps.insert(0, ipv6);
            }
        }
        Ok(plan)
    }
}

/// `nmcli connection modify <profile> ipv4.method ... ipv4.dns ...`.
fn modify(profile: &str, ipv4: &Ipv4Now) -> Command {
    let [method, addresses, gateway, dns] = ipv4.values();
    let args =
        ["connection", "modify", profile, "ipv4.method", &method, "ipv4.addresses", &addresses, "ipv4.gateway", &gateway, "ipv4.dns", &dns];
    Command::program_with("nmcli", args.map(String::from).to_vec())
}

/// `nmcli connection modify <profile> 802-3-ethernet.mtu <n>
/// 802-3-ethernet.cloned-mac-address <mac>` (an empty address: unset).
fn modify_port(profile: &str, port: &PortNow) -> Command {
    let mtu = port.mtu.to_string();
    let args = ["connection", "modify", profile, "802-3-ethernet.mtu", &mtu, "802-3-ethernet.cloned-mac-address", port.mac.as_str()];
    Command::program_with("nmcli", args.map(String::from).to_vec())
}

/// `nmcli connection modify <profile> ipv6.method <method>`.
fn modify_ipv6(profile: &str, method: &str) -> Command {
    Command::program_with("nmcli", ["connection", "modify", profile, "ipv6.method", method].map(String::from).to_vec())
}

/// What an untagged step does, in one sentence.
fn says(profile: &str, new: &Settings, same_address: bool, same_port: bool) -> String {
    let address = if new.fixed {
        format!("give the uplink ({profile}) the fixed address {}", new.address.map(|a| a.to_string()).unwrap_or_default())
    } else {
        format!("let the uplink ({profile}) ask its network for an address")
    };
    let said = match (same_address, same_port) {
        (false, true) => address,
        (true, _) => format!("set the port's packet size and hardware address on {profile}"),
        (false, false) => format!("{address}, and set the port's packet size and hardware address"),
    };
    let mut said = format!("{said} and bring it up again");
    if let Some(first) = said.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    const WIRED_LIST: &str = "# synthetic: a cable in end0, its profile active with the road to the internet\nWired connection 1:00000000-0000-4000-8000-000000000008:802-3-ethernet:end0:yes:\nwick-lan:00000000-0000-4000-8000-000000000001:bridge:br-wick:yes:/etc/NetworkManager/system-connections/wick-lan.nmconnection\n";
    const WIRED_FIELDS: &str = "# synthetic\nconnection.id:wired-uplink\nconnection.type:802-3-ethernet\nconnection.interface-name:end0\nipv4.method:auto\nipv4.addresses:\nipv4.gateway:\nipv4.dns:\n";
    const WIRED_PORT: &str =
        "# synthetic: NetworkManager's defaults (nmcli prints an MTU of 0 as auto)\n802-3-ethernet.mtu:auto\n802-3-ethernet.cloned-mac-address:\nipv6.method:auto\n";
    const WIRED_DEVICE: &str = "# synthetic\nGENERAL.STATE:100 (connected)\nGENERAL.CONNECTION:wired-uplink\nIP4.ADDRESS[1]:198.51.100.20/24\nIP4.GATEWAY:198.51.100.1\nIP4.DNS[1]:198.51.100.1\nDHCP4.OPTION[1]:dhcp_lease_time = 86400\n";
    const WIRED_ROUTES: &str = r#"[{"dst":"default","gateway":"198.51.100.1","dev":"end0","protocol":"dhcp","metric":100,"flags":[]},{"dst":"10.77.0.0/24","dev":"br-wick","protocol":"kernel","scope":"link","flags":[]}]"#;

    /// A board with a cable in `end0` (hand-written answers; the real board
    /// has no cable), named `wired-uplink`.
    fn wired(way: &WayAbout, look: &Look) -> Answer {
        let list = WIRED_LIST.replace("Wired connection 1", "wired-uplink");
        match look {
            _ if look == &nmcli::list() => Answer::Text(list),
            _ if look == &nmcli::show(PROFILE_FIELDS, "wired-uplink") => Answer::Text(WIRED_FIELDS.into()),
            _ if look == &nmcli::show(PORT_FIELDS, "wired-uplink") => Answer::Text(WIRED_PORT.into()),
            _ if look == &nmcli::device("end0") => Answer::Text(WIRED_DEVICE.into()),
            _ if look == &ip::routes_v4() => Answer::Text(WIRED_ROUTES.into()),
            _ => Simulated::new().look(way, look),
        }
    }

    /// The same cable, tagged with VLAN 7 by this way before (synthetic):
    /// the tagged profile is active on `end0.7` with the road out, and the
    /// port's own profile has no address.
    fn tagged(way: &WayAbout, look: &Look) -> Answer {
        let file = port::vlan_file("end0", 7, None, Some(&Settings::default()), 1492, &MacChoice::default()).unwrap_or_default();
        match look {
            Look::File { path } if *path == port::vlan_path() => Answer::Text(file),
            _ if look == &nmcli::list() => Answer::Text(format!(
                "{}{VLAN_PROFILE}:00000000-0000-4000-8000-00000000000d:vlan:end0.7:yes:{}\n",
                WIRED_LIST.replace("Wired connection 1", "wired-uplink"),
                port::vlan_path()
            )),
            _ if look == &nmcli::show(PROFILE_FIELDS, "wired-uplink") => {
                Answer::Text(WIRED_FIELDS.replace("ipv4.method:auto", "ipv4.method:disabled"))
            }
            _ if look == &nmcli::show(PORT_FIELDS, "wired-uplink") => {
                Answer::Text(WIRED_PORT.replace("ipv6.method:auto", "ipv6.method:disabled"))
            }
            _ if look == &nmcli::show(PROFILE_FIELDS, VLAN_PROFILE) => Answer::Text(
                WIRED_FIELDS.replace("wired-uplink", VLAN_PROFILE).replace("802-3-ethernet", "vlan").replace(":end0", ":end0.7"),
            ),
            _ if look == &nmcli::device("end0.7") => Answer::Text(WIRED_DEVICE.replace("wired-uplink", VLAN_PROFILE)),
            _ if look == &ip::routes_v4() => Answer::Text(WIRED_ROUTES.replace("\"end0\"", "\"end0.7\"")),
            _ => wired(way, look),
        }
    }

    fn on(board: fn(&WayAbout, &Look) -> Answer) -> Concept {
        let sim = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| sim.has(thing));
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        concept
    }

    fn adopted() -> Concept {
        on(wired)
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    fn shown(commands: &[Command]) -> Vec<String> {
        commands.iter().map(Command::shown).collect()
    }

    #[test]
    fn a_cable_with_the_road_to_the_internet_is_adopted() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("cable"));
        let settings = concept.settings();
        assert!(settings.contains("\"profile\": \"wired-uplink\"") && settings.contains("\"interface\": \"end0\""), "{settings}");
        assert!(!settings.contains("\"mac\"") && !settings.contains("\"mtu\""), "defaults are not stored: {settings}");
        let page = concept.page().labels().join("\n");
        assert!(page.contains("198.51.100.20/24") && page.contains("automatic (DHCP), lent for 86400 s"), "{page}");
        assert!(page.contains("left to the port (auto)") && page.contains("the port's own"), "{page}");
    }

    #[test]
    fn a_fixed_address_is_set_with_nmcli_and_undone_to_what_was_read() {
        let proposal = propose(
            &adopted(),
            &[("addressing", "fixed"), ("address", "198.51.100.20/24"), ("gateway", "198.51.100.1"), ("name_servers", "9.9.9.9")],
        );
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(
            shown(&step.commands),
            [
                "nmcli connection modify wired-uplink ipv4.method manual ipv4.addresses 198.51.100.20/24 ipv4.gateway 198.51.100.1 ipv4.dns 9.9.9.9",
                "nmcli --wait 15 connection up wired-uplink",
            ]
        );
        assert_eq!(
            shown(&step.undo),
            [
                "nmcli connection modify wired-uplink ipv4.method auto ipv4.addresses '' ipv4.gateway '' ipv4.dns ''",
                "nmcli --wait 15 connection up wired-uplink"
            ]
        );
        assert_eq!(step.impact(), Impact::High);
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("no second uplink")));
    }

    #[test]
    fn a_borrowed_address_and_a_packet_size_are_set_on_the_port_and_undone_to_what_was_read() {
        let proposal = propose(&adopted(), &[("cable_mac", "02:00:00:00:00:1A"), ("mtu", "1492")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(
            shown(&step.commands),
            [
                "nmcli connection modify wired-uplink 802-3-ethernet.mtu 1492 802-3-ethernet.cloned-mac-address 02:00:00:00:00:1a",
                "nmcli --wait 15 connection up wired-uplink",
            ]
        );
        assert_eq!(
            shown(&step.undo),
            [
                "nmcli connection modify wired-uplink 802-3-ethernet.mtu 0 802-3-ethernet.cloned-mac-address ''",
                "nmcli --wait 15 connection up wired-uplink"
            ]
        );
        assert_eq!(proposal.impact(), Impact::High);
        assert_eq!(proposal.advanced_changes(), ["Largest packet (MTU)"]);
    }

    #[test]
    fn a_packet_size_ipv6_cannot_carry_and_a_group_address_are_refused() {
        let says = |typed: &[(&str, &str)]| propose(&adopted(), typed).problems().iter().map(|p| p.says.clone()).collect::<String>();
        assert!(says(&[("mtu", "1000")]).contains("IPv6 needs at least 1280 (RFC 8200, section 5)"));
        assert!(says(&[("cable_mac", "ff:ff:ff:ff:ff:ff")]).contains("group"));
        assert!(says(&[("vlan_id", "4095")]).contains("4094"), "4095 is reserved");
    }

    #[test]
    fn a_provider_vlan_is_a_tagged_profile_and_the_port_keeps_only_the_link() {
        let proposal = propose(&adopted(), &[("vlan_id", "7")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let commands = shown(&step.commands);
        assert!(commands[0].starts_with("write /etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection:"), "{commands:?}");
        for line in ["type=vlan", "interface-name=end0.7", "[vlan]\nparent=end0\nid=7", "[ipv4]\nmethod=auto"] {
            assert!(commands[0].contains(line), "{line} in {}", commands[0]);
        }
        assert_eq!(
            commands[1..],
            [
                "nmcli connection reload",
                "nmcli connection modify wired-uplink ipv4.method disabled ipv4.addresses '' ipv4.gateway '' ipv4.dns ''",
                "nmcli connection modify wired-uplink ipv6.method disabled",
                "nmcli --wait 15 connection up wired-uplink",
                "nmcli --wait 15 connection up wick-uplink-vlan",
            ]
        );
        assert_eq!(
            shown(&step.undo),
            [
                "nmcli connection reload",
                "nmcli connection modify wired-uplink ipv4.method auto ipv4.addresses '' ipv4.gateway '' ipv4.dns ''",
                "nmcli connection modify wired-uplink ipv6.method auto",
                "nmcli --wait 15 connection up wired-uplink",
            ]
        );
        assert!(!step.commands[0].holds_a_secret(), "a VLAN profile has no secret");
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_tagged_uplink_is_adopted_with_its_vlan_and_untagging_puts_the_port_back() {
        let concept = on(tagged);
        assert_eq!(concept.way().map(|w| w.id), Some("cable"));
        let settings = concept.settings();
        assert!(settings.contains("\"vlan_id\": 7") && settings.contains("\"mtu\": 1492"), "{settings}");
        let page = concept.page().labels().join("\n");
        assert!(page.contains("end0.7 (a cable)") && page.contains("7 (profile wick-uplink-vlan)"), "{page}");
        assert!(propose(&concept, &[("check_internet", "on")]).plan().is_empty(), "the file already says it all");
        let proposal = propose(&concept, &[("vlan_id", "0")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(
            shown(&step.commands),
            [
                "remove /etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection",
                "nmcli connection reload",
                "nmcli connection modify wired-uplink ipv4.method auto ipv4.addresses '' ipv4.gateway '' ipv4.dns ''",
                "nmcli connection modify wired-uplink 802-3-ethernet.mtu 1492 802-3-ethernet.cloned-mac-address ''",
                "nmcli connection modify wired-uplink ipv6.method auto",
                "nmcli --wait 15 connection up wired-uplink",
            ]
        );
        assert_eq!(shown(&step.undo).last().map(String::as_str), Some("nmcli --wait 15 connection up wick-uplink-vlan"));
        let moved = propose(&concept, &[("vlan_id", "10")]);
        let commands = shown(&moved.plan().steps[0].commands);
        assert!(commands[0].contains("interface-name=end0.10") && commands[2] == "nmcli --wait 15 connection up wick-uplink-vlan");
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&adopted(), &[("addressing", "automatic")]).plan().is_empty());
        assert!(propose(&adopted(), &[("cable_mac", ""), ("mtu", "0"), ("vlan_id", "0")]).plan().is_empty());
        let check = propose(&adopted(), &[("check_internet", "on")]);
        assert!(check.is_ready() && check.plan().is_empty(), "the internet check changes nothing on the machine");
    }

    #[test]
    fn without_a_cable_there_is_nothing_to_change() {
        let board = Simulated::new();
        let mut concept = Concept::new(super::super::Uplink).way(Cable).build();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        let proposal = propose(&concept, &[("addressing", "fixed")]);
        let says: String = proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" ");
        assert!(says.contains("end0, enx020000000e70"), "{says}");
        assert!(concept.page().labels().join("\n").contains("no cable uplink now"));
    }

    #[test]
    fn a_phone_shared_over_usb_is_named_by_its_driver() {
        let phone = |way: &WayAbout, look: &Look| match look {
            _ if look == &super::super::driver("enx020000000e70") => Answer::Text("GENERAL.DRIVER:rndis_host\n".into()),
            _ if look == &super::super::driver("end0") => Answer::Text("GENERAL.DRIVER:st_gmac\n".into()),
            _ => wired(way, look),
        };
        let mut concept = adopted();
        concept.look(&mut { phone });
        let page = concept.page().labels().join("\n");
        assert!(page.contains("enx020000000e70 is an Android phone sharing its internet over USB (RNDIS), driver rndis_host"), "{page}");
        assert!(!page.contains("end0 is"), "a plain port is not a phone");
    }

    #[test]
    fn odd_values_read_from_the_profile_never_reach_a_command_line() {
        let mut fields = BTreeMap::new();
        fields.insert("ipv4.method".to_string(), "auto".to_string());
        fields.insert("ipv4.addresses".to_string(), "--help".to_string());
        assert_eq!(Ipv4Now::read(&fields), None);
        fields.insert("ipv4.addresses".to_string(), "192.0.2.5/24, 198.51.100.7/24".to_string());
        assert_eq!(Ipv4Now::read(&fields).map(|v| v.values()[1].clone()), Some("192.0.2.5/24,198.51.100.7/24".to_string()));
        let mut port = BTreeMap::new();
        port.insert("802-3-ethernet.mtu".to_string(), "--x".to_string());
        assert_eq!(PortNow::read(&port), None);
        port.insert("802-3-ethernet.mtu".to_string(), "1500".to_string());
        port.insert("802-3-ethernet.cloned-mac-address".to_string(), "-rf".to_string());
        assert_eq!(PortNow::read(&port), None);
    }
}
