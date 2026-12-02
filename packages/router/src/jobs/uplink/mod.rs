//! The uplink job: the router's own road to the internet.
//!
//! In plain words: the home network is a quiet street, and the uplink is the
//! road from that street to the rest of the world. It can be a cable from the
//! provider's box, or someone else's Wi-Fi (a hotel's, a phone's). Either way
//! the router needs an address on that road, the next router to hand its
//! letters to, and someone to ask for names. Often all three are handed out
//! automatically; sometimes you type them in. And in hotels a sign-in page
//! often stands in the road until somebody accepts it: this page can check
//! for that.
//!
//! This file is the **job**: settings (how the address is got, the internet
//! check), the form, the checks and the page. Three ways do it, each in its
//! own file:
//!
//! - [`cable`]: a NetworkManager Ethernet profile; its own settings are the
//!   port's: a borrowed hardware address (MAC clone), the largest packet
//!   (MTU) and the provider's VLAN tag ([`port`], shared with PPPoE).
//! - [`pppoe`]: a login on the cable (PPPoE, RFC 2516), the usual way onto
//!   DSL and many fibre lines: a NetworkManager `pppoe` profile with the
//!   login's name and password, written whole, owner-only.
//! - [`wifi_client`]: a NetworkManager Wi-Fi client profile on a second
//!   radio: the board's real case, the hotel Wi-Fi on a USB adapter (profile
//!   `guest-a9000`). The network's name and password are that way's own
//!   settings.
//!
//! The three ways hand the job to each other ([`wick_core::Way::HANDOVER`],
//! round-3 judging CD3-01, NW3-06, UI3-02): one plan takes the old uplink
//! down (the old way's stop: [`park_profile`] for a login or a Wi-Fi, the
//! cable keeping only the link) and brings the new one up (the new way's
//! start). The tests are in `handover_tests.rs`.
//!
//! A phone sharing its internet over USB (USB tethering) appears as one
//! more Ethernet port (`usb0`, `enx...`), with NetworkManager's own cable
//! profile: the page names it by its driver (`rndis_host`, `ipheth`), and
//! the cable way drives it like any cable. A mobile-broadband modem
//! (ModemManager) is not a way: see the page's "Not here" card.
//!
//! IPv6 on the uplink is NetworkManager's `ipv6.method auto` (every way
//! keeps or writes it): router advertisements and SLAAC, a DHCPv6 client
//! when the advertisement asks for one (RFC 7084 W-1, WAA-3), and a prefix
//! delegation request (WPD-1) when the home profile shares IPv6 (the
//! Next-generation addresses job). The page shows what the uplink got.
//!
//! Expert terms: the WAN interface; a DHCPv4 client (RFC 2131) or a static
//! address with gateway and DNS servers; captive-portal detection with the
//! legacy HTTP probe (RFC 8952 describes the architecture; RFC 8910 is how a
//! network names its portal in DHCP option 114, RFC 8908 the portal's API);
//! double NAT when the uplink address is private (RFC 1918) or shared space
//! (RFC 6598).
//!
//! What is read (every way): NetworkManager's profile list and device list,
//! the profile's plain fields (never its secrets), the device's addresses
//! and DHCP answer, each Ethernet port's driver, `ip -j addr`, the IPv4 and
//! IPv6 routes, and, only when the owner turns it on, one web request
//! through the uplink (`programs/curl.rs`).
//! What Apply does is each way's: change the profile, bring it up again (it
//! must come up within a time limit, or the step fails and is undone), and
//! undo by putting the old profile back and bringing it up. Changing the
//! uplink is always high impact.

pub mod cable;
#[cfg(test)]
mod handover_tests;
pub mod port;
pub mod pppoe;
pub mod wifi_client;

use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};
use wick_core::{
    Action, Allow, Answer, Answers, Changes, Choice, ColumnName, Command, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading,
    Status, Tuning,
};

use crate::address_plan::{self, Claim, Prefix};
use crate::net::Cidr;
use crate::programs::curl::{self, Internet, ProbeUrl};
use crate::programs::{internet_check, ip, iw, nmcli};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "uplink",
    title: "Uplink",
    expert: "WAN: DHCP client or fixed address, PPPoE (RFC 2516), provider VLAN (802.1Q), MAC clone, MTU, someone else's Wi-Fi, USB tethering; IPv6 SLAAC/DHCPv6 client; captive-portal check (RFC 8952, 8910, 8908)",
    summary: "The router's own road to the internet: a cable (with a login, or a phone on USB), or someone else's Wi-Fi.",
    parameters: &[CHECK_SECONDS, JOIN_SECONDS],
    guide: include_str!("../../../../../docs/manual/uplink.md"),
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const CHECK_SECONDS: Parameter = Parameter {
    key: "check_seconds",
    label: "Longest the internet check waits",
    help: "How long the internet check waits for an answer before it says there is none.",
    unit: "seconds",
    default: 5,
    min: 1,
    max: 15,
};

pub const JOIN_SECONDS: Parameter = Parameter {
    key: "join_seconds",
    label: "Longest the uplink may take to come up",
    help: "After a change, NetworkManager must have the uplink up (joined and with an address) within this time, or the change counts as failed and is undone. Keep it below wickd's own time limit for one command (20 s unless wickd.json says otherwise).",
    unit: "seconds",
    default: 15,
    min: 5,
    max: 90,
};

/// The most name servers a fixed setup may list: the C library reads at
/// most three (`MAXNS` in glibc's `resolv.h`).
pub const MOST_NAME_SERVERS: usize = 3;

/// The profile fields every way reads. Never a secret: nmcli shows secrets
/// only when asked with `-s`, which no way declares. Fields of a setting the
/// profile does not have (the Wi-Fi name of a cable profile) are left out of
/// the answer.
pub const PROFILE_FIELDS: &str = nmcli::UPLINK_FIELDS;

pub const READ_PROFILE: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", PROFILE_FIELDS, "connection", "show", "*"] };

/// Brings a profile up and waits at most the given seconds for it: shared
/// by every way's declaration.
pub const BRING_UP: Allow = Allow::Program { program: "nmcli", args: &["--wait", "*", "connection", "up", "*"] };

/// Makes NetworkManager read its profile files again: shared by the ways
/// that write a whole profile file.
pub const RELOAD: Allow = Allow::Program { program: "nmcli", args: &["connection", "reload"] };

/// Stops a profile from coming up by itself, or lets it again: what a
/// handover's stop does to the old way's profile, and its undo.
pub const AUTOCONNECT: Allow = Allow::Program { program: "nmcli", args: &["connection", "modify", "*", "connection.autoconnect", "*"] };

/// Takes a profile down: the old uplink in a handover.
pub const TAKE_DOWN: Allow = Allow::Program { program: "nmcli", args: &["connection", "down", "*"] };

/// The stop of a way whose work is one profile that logs in or joins (PPPoE,
/// someone else's Wi-Fi): the profile stays, with its password, but no
/// longer comes up by itself, and goes down now, so the new way's uplink
/// carries the internet. Undo lets it come up by itself again and brings
/// it up within the time limit. Nothing when the profile is not up.
pub(crate) fn park_profile(profile: &nmcli::Profile, what: &str, settings: &Settings) -> Vec<wick_core::Step> {
    if !profile.active {
        return Vec::new();
    }
    let name = profile.name.clone();
    let words = |list: &[&str]| list.iter().map(|w| w.to_string()).collect::<Vec<String>>();
    let wait = settings.tuning.get(&JOIN_SECONDS).to_string();
    let autoconnect = |on: &str| Command::program_with("nmcli", words(&["connection", "modify", &name, "connection.autoconnect", on]));
    let down = Command::program_with("nmcli", words(&["connection", "down", &name]));
    let up = Command::program_with("nmcli", words(&["--wait", &wait, "connection", "up", &name]));
    vec![wick_core::Step::new(format!("Take {what} ({name}) down; its profile stays, with its password, but no longer comes up by itself"))
        .run(autoconnect("no"))
        .run(down)
        .undo(autoconnect("yes"))
        .undo(up)
        .notice(format!("The internet stops going through {what} now; the next step brings the new uplink up."))]
}

/// The kernel driver of one network device, which tells a phone shared
/// over USB from a plain Ethernet port.
pub const DRIVER_FIELDS: &str = "GENERAL.DRIVER";

pub const READ_DRIVER: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", DRIVER_FIELDS, "device", "show", "*"] };

/// The driver question for one device.
pub fn driver(interface: &str) -> wick_core::Look {
    wick_core::Look::command("nmcli", &["-t", "-f", DRIVER_FIELDS, "device", "show", interface])
}

/// Drivers of a phone sharing its internet over USB (USB tethering), with
/// what they mean. From the Linux kernel's USB network drivers
/// (`drivers/net/usb/`): RNDIS is Android's tethering, `ipheth` the
/// iPhone's. `cdc_ncm` serves newer phones and some USB Ethernet adapters
/// alike, so it is named as either.
pub const PHONE_DRIVERS: &[(&str, &str)] = &[
    ("rndis_host", "an Android phone sharing its internet over USB (RNDIS)"),
    ("ipheth", "an iPhone sharing its internet over USB"),
    ("cdc_ncm", "a phone sharing its internet over USB, or a USB Ethernet adapter (CDC NCM)"),
];

pub struct Uplink;

/// What the owner wants. Stored as `uplink.json`. The network to join and
/// its password belong to the Wi-Fi way alone, in its own settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Type the address in (true), or ask the network for one (false:
    /// DHCP).
    pub fixed: bool,
    /// The fixed address with the size of its network: `192.168.1.20/24`.
    pub address: Option<Prefix>,
    /// The next router on the uplink (the default gateway).
    pub gateway: Option<Ipv4Addr>,
    /// Who to ask for names, when the address is fixed.
    pub name_servers: Vec<Ipv4Addr>,
    /// Run the internet check when the page is looked at. Off unless the
    /// owner turns it on: it sends one request to the check address
    /// (docs/standard.md K-03).
    pub check_internet: bool,
    /// Where the check goes.
    #[serde(default)]
    pub check_address: ProbeUrl,
    #[serde(default)]
    pub tuning: Tuning,
}

/// What the uplink is doing now, as every way sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The uplink's interface (`wlx020000000a90`).
    pub interface: Option<String>,
    /// Its NetworkManager profile.
    pub profile: Option<String>,
    /// "a cable" or "Wi-Fi".
    pub medium: String,
    /// NetworkManager's state for the device (`100 (connected)`).
    pub state: Option<String>,
    pub connected: bool,
    /// Its IPv4 addresses with their network size.
    pub addresses: Vec<Cidr>,
    pub gateway: Option<String>,
    pub name_servers: Vec<String>,
    /// How the address was got now: true when it is fixed in the profile.
    pub fixed: Option<bool>,
    /// How long the network lends the address, from its DHCP answer.
    pub lease_seconds: Option<u32>,
    /// The Wi-Fi network it is joined to, and how well it hears it.
    pub network: Option<String>,
    pub signal_dbm: Option<i32>,
    /// The speed the radios agreed to receive at, in bit/s (`rx bitrate`).
    pub link_rate: Option<u64>,
    /// What the internet check found.
    pub internet: Internet,
    /// The sign-in page the network named in its DHCP answer (RFC 8910).
    pub portal_from_dhcp: Option<String>,
    /// The network sent routes of its own in DHCP (option 121, RFC 3442).
    pub dhcp_routes: Option<String>,
    /// Other interfaces with a road to the internet now (a second uplink).
    pub other_uplinks: Vec<String>,
    /// The uplink's own IPv6 addresses that reach the internet (global,
    /// 2000::/3), from SLAAC or DHCPv6.
    pub ipv6_addresses: Vec<Cidr>,
    /// The IPv6 road to the internet through the uplink: its next router.
    pub ipv6_gateway: Option<String>,
    /// The port settings the way drives, as (what, expert term, now): the
    /// port, the VLAN tag, the largest packet, a borrowed hardware address.
    pub port_rows: Vec<(String, String, String)>,
    /// Every Ethernet port NetworkManager knows.
    pub ethernet_ports: Vec<String>,
    /// Ports that are a phone shared over USB: (port, what its driver says).
    pub phones: Vec<(String, String)>,
    /// Every address block on the machine (for overlap checks).
    pub claims: Vec<Claim>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for Uplink {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let text = |v: Option<String>| v.unwrap_or_default();
        let servers: Vec<String> = s.name_servers.iter().map(Ipv4Addr::to_string).collect();
        let mut fields = vec![
            Field::new(
                "addressing",
                "How the uplink gets its address",
                "IPv4 method: DHCP client (auto) or static (manual)",
                "Automatic suits almost every provider and every hotel. Choose fixed only when your provider gave you an address to type in.",
                FieldKind::Choice { options: vec![Choice::new("automatic", "Automatic (DHCP)"), Choice::new("fixed", "Fixed (typed in)")] },
                if s.fixed { "fixed" } else { "automatic" },
            ),
            Field::new(
                "address",
                "Fixed address",
                "IPv4 address with prefix length (CIDR)",
                "Only for a fixed address: the router's address on the uplink with the size of its network, like 192.168.1.20/24.",
                FieldKind::Text { max_len: 18 },
                text(s.address.map(|a| a.to_string())),
            ),
            Field::new(
                "gateway",
                "Next router",
                "default gateway",
                "Only for a fixed address: the provider's router that leads to the internet, like 192.168.1.1. It must be inside the fixed address's network.",
                FieldKind::Text { max_len: 15 },
                text(s.gateway.map(|g| g.to_string())),
            ),
            Field::new(
                "name_servers",
                "Name servers",
                "DNS servers (at most 3)",
                "Only for a fixed address: who the router asks to turn names into addresses, separated by spaces. Your provider tells you which.",
                FieldKind::Text { max_len: 50 },
                servers.join(" "),
            ),
            Field::new(
                "check_internet",
                "Check the internet",
                "captive-portal and connectivity probe (HTTP 204)",
                "When on, each time this page is looked at the router asks the check address once through the uplink, to tell whether the internet works or a sign-in page is in the way. That address learns the router's public address.",
                FieldKind::Toggle,
                if s.check_internet { "on" } else { "off" },
            ),
            Field::new(
                "check_address",
                "Check address",
                "probe URL; must answer HTTP 204 with no content",
                "The web address the check asks. It must answer \"204, no content\". The default is the one Android phones use. Use one you run yourself if you prefer.",
                FieldKind::Text { max_len: curl::URL_MOST },
                s.check_address.as_str(),
            )
            .advanced(),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(how) = changes.get("addressing") {
            s.fixed = how == "fixed";
        }
        match changes.get("address").map(str::trim) {
            None => {}
            Some("") => s.address = None,
            Some(text) => match Prefix::parse(text) {
                Ok(address) => s.address = Some(address),
                Err(why) => problems.push(Problem::about("address", why)),
            },
        }
        match changes.get("gateway").map(str::trim) {
            None => {}
            Some("") => s.gateway = None,
            Some(text) => match text.parse::<Ipv4Addr>() {
                Ok(gateway) => s.gateway = Some(gateway),
                Err(_) => problems.push(Problem::about("gateway", format!("\"{text}\" is not an IPv4 address like 192.168.1.1."))),
            },
        }
        if let Some(text) = changes.get("name_servers") {
            s.name_servers.clear();
            for word in text.split([' ', ',']).filter(|w| !w.is_empty()) {
                match word.parse::<Ipv4Addr>() {
                    Ok(server) => s.name_servers.push(server),
                    Err(_) => problems.push(Problem::about("name_servers", format!("\"{word}\" is not an IPv4 address like 9.9.9.9."))),
                }
            }
        }
        if let Some(on) = changes.get("check_internet") {
            s.check_internet = on == "on";
        }
        internet_check::take(changes, &mut s.check_address, &mut problems);
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers the uplink measures now, from its look: is it connected,
/// how many addresses it holds, does the internet answer, how long its
/// address is lent, the signal of someone else's Wi-Fi, and how many other
/// roads lead out. What a failed look would have said is not known,
/// never zero (BD-05).
fn metrics(seen: &Seen) -> Vec<Metric> {
    // State, addresses and the lease come from one answer of
    // NetworkManager's about the uplink's device.
    let device_read = seen.state.is_some();
    let not_read = || {
        Reading::Unknown(match &seen.interface {
            Some(interface) => format!("NetworkManager did not say what {interface} holds"),
            None => "no uplink is active, so there was nothing to read".to_string(),
        })
    };
    let connected = match (&seen.interface, device_read) {
        (None, _) => Reading::State { words: "no uplink".into(), good: Some(false) },
        (Some(_), false) => not_read(),
        (Some(_), true) => {
            Reading::State { words: if seen.connected { "connected" } else { "not connected" }.into(), good: Some(seen.connected) }
        }
    };
    let internet = match &seen.internet {
        Internet::Works => Reading::State { words: "works".into(), good: Some(true) },
        Internet::SignIn { .. } => Reading::State { words: "a sign-in page is in the way".into(), good: Some(false) },
        Internet::NoAnswer(_) => Reading::State { words: "no answer".into(), good: Some(false) },
        Internet::NotChecked(why) => Reading::Unknown(format!("not checked: {}", why.trim_end_matches('.'))),
    };
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let mut metrics = vec![
        Metric::new("uplink_connected", "Connected", "WAN link state", connected),
        Metric::new("internet", "The internet answers", "connectivity check (HTTP 204)", internet),
        Metric::new(
            "uplink_addresses",
            "Addresses on the uplink",
            "IPv4 addresses",
            if device_read { count(seen.addresses.len()) } else { not_read() },
        ),
        Metric::new(
            "uplink_ipv6_addresses",
            "IPv6 addresses on the uplink",
            "global IPv6 addresses (2000::/3)",
            count(seen.ipv6_addresses.len()),
        ),
        Metric::new("other_uplinks", "Other roads out", "other interfaces with a default route", count(seen.other_uplinks.len())),
    ];
    if seen.fixed != Some(true) {
        let lease = match seen.lease_seconds {
            Some(seconds) => Reading::Seconds(u64::from(seconds)),
            None if device_read => Reading::Unknown("the network's DHCP answer named no lease time".into()),
            None => not_read(),
        };
        metrics.push(Metric::new("lease_seconds", "Address lent for", "DHCP lease time", lease));
    }
    if seen.medium == "Wi-Fi" {
        let signal = match seen.signal_dbm {
            Some(dbm) => Reading::Dbm(dbm),
            None => Reading::Unknown("iw did not say how well the router hears the network".into()),
        };
        metrics.push(Metric::new("uplink_signal", "Signal from the network", "RSSI", signal));
        let rate = match seen.link_rate {
            Some(bits) => Reading::BitsPerSecond(bits),
            None => Reading::Unknown("iw did not say the link rate".into()),
        };
        metrics.push(Metric::new("uplink_rate", "Link rate from the network", "PHY receive bitrate (iw rx bitrate)", rate));
    }
    metrics
}

/// Rules for every way: a fixed address must be whole and must not collide
/// with any other network on the router.
fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    if !s.fixed {
        return Vec::new();
    }
    let mut problems = Vec::new();
    let Some(address) = s.address else {
        return vec![Problem::about("address", "A fixed address needs the address itself, like 192.168.1.20/24.")];
    };
    let IpAddr::V4(own) = address.address() else {
        return vec![Problem::about("address", "The uplink's fixed address must be IPv4 (IPv6 on the uplink comes from the network).")];
    };
    if address.length() == 0 || address.length() > 30 {
        problems
            .push(Problem::about("address", "The fixed address's network must be from /1 to /30, so there is room for the next router."));
    } else if !address.is_usable_host() || own.is_unspecified() || own.is_loopback() || own.is_multicast() || own.is_broadcast() {
        problems.push(Problem::about(
            "address",
            format!("{address} is not an address one machine may have (it is the network's first or last address, or special)."),
        ));
    }
    match s.gateway {
        None => problems.push(Problem::about("gateway", "A fixed address needs the next router, like 192.168.1.1.")),
        Some(gateway) => {
            let on_link = address.network().contains(IpAddr::V4(gateway));
            let as_host = Prefix::parse(&format!("{gateway}/{}", address.length())).is_ok_and(|g| g.is_usable_host());
            if !on_link {
                problems.push(Problem::about(
                    "gateway",
                    format!("The next router {gateway} must be inside {}, the fixed address's network.", address.network()),
                ));
            } else if gateway == own {
                problems.push(Problem::about("gateway", "The next router cannot be the router's own address."));
            } else if !as_host {
                problems.push(Problem::about(
                    "gateway",
                    format!("{gateway} is the first or last address of {}, not a machine on it.", address.network()),
                ));
            }
        }
    }
    if s.name_servers.is_empty() || s.name_servers.len() > MOST_NAME_SERVERS {
        problems
            .push(Problem::about("name_servers", format!("A fixed address needs 1 to {MOST_NAME_SERVERS} name servers, like 9.9.9.9.")));
    }
    if let Some(odd) = s.name_servers.iter().find(|n| n.is_unspecified() || n.is_multicast() || n.is_broadcast()) {
        problems.push(Problem::about("name_servers", format!("{odd} cannot answer name lookups.")));
    }
    let others: Vec<Claim> = seen.claims.iter().filter(|c| c.interface.is_none() || c.interface != seen.interface).cloned().collect();
    for clash in address_plan::conflicts(&address.cidr(), "the uplink's fixed address", &others) {
        problems.push(Problem::about("address", format!("{clash} Two networks cannot share addresses.")));
    }
    problems
}

/// What every way reads the same way about the uplink's interface: its
/// addresses and DHCP answer from NetworkManager, the Wi-Fi link, the
/// internet check, the other uplinks and every address block.
pub(crate) fn see_interface(seen: &mut Seen, settings: &Settings, interface: &str, answers: &Answers) {
    seen.interface = Some(interface.to_string());
    match answers.get(&nmcli::device(interface)) {
        Some(Answer::Text(text)) => {
            let now = nmcli::parse_device(text);
            seen.connected = now.state.starts_with("100");
            seen.state = Some(now.state.clone()).filter(|s| !s.is_empty());
            seen.addresses = now.addresses.iter().filter_map(|a| Cidr::parse(a)).collect();
            seen.gateway = now.gateway.clone();
            seen.name_servers = now.dns.clone();
            seen.lease_seconds = now.dhcp.get("dhcp_lease_time").and_then(|t| t.parse().ok());
            seen.portal_from_dhcp = now.dhcp.get("captive_portal").map(|p| safe(p));
            seen.dhcp_routes =
                ["classless_static_routes", "rfc3442_classless_static_routes"].iter().find_map(|k| now.dhcp.get(*k)).map(|r| safe(r));
        }
        Some(Answer::Failed(why)) => seen.notes.push(format!("NetworkManager could not say what {interface} holds: {why}")),
        _ => {}
    }
    if let Some(Answer::Text(text)) = answers.get(&iw::link(interface)) {
        if let Some(link) = iw::parse_link(text) {
            seen.network = link.ssid.map(|s| safe(&s));
            seen.signal_dbm = link.signal_dbm;
            seen.link_rate = iw::parse_link_rates(text).0;
        }
    }
    if settings.check_internet {
        seen.internet = curl::verdict(answers.get(&check_look(settings, interface)));
    }
    let defaults = default_route_devices(answers);
    seen.other_uplinks = defaults.into_iter().filter(|d| d != interface).collect();
    if let Some(Answer::Text(text)) = answers.get(&ip::addresses()) {
        if let Ok(interfaces) = ip::parse_interfaces(text) {
            let named = [(interface.to_string(), "the uplink".to_string())];
            seen.claims = address_plan::seen_claims(&interfaces, &named);
            let global = Cidr::parse("2000::/3");
            let on_uplink = interfaces.iter().filter(|i| i.ifname == interface).flat_map(|i| &i.addr_info);
            seen.ipv6_addresses = on_uplink
                .filter(|a| a.family == "inet6")
                .filter_map(|a| Cidr::parse(&format!("{}/{}", a.local, a.prefixlen)))
                .filter(|a| global.is_some_and(|g| g.contains(a.address)))
                .collect();
        }
    }
    let routes_v6 = answers.text(&ip::routes_v6()).and_then(|t| ip::parse_routes(t, true).ok()).unwrap_or_default();
    seen.ipv6_gateway = routes_v6
        .iter()
        .find(|r| r.is_internet_road() && r.dev.as_deref() == Some(interface))
        .map(|r| r.gateway.clone().unwrap_or_else(|| "on the link".into()));
}

/// The Ethernet ports from NetworkManager's device list, for the driver
/// question ([`tether_looks`]).
pub(crate) fn see_ports(seen: &mut Seen, answers: &Answers) {
    let devices = answers.text(&nmcli::device_list()).map(nmcli::parse_device_list).unwrap_or_default();
    seen.ethernet_ports = devices
        .iter()
        .filter(|d| d.kind == "ethernet" && crate::net::is_interface_name(&d.interface))
        .map(|d| d.interface.clone())
        .collect();
}

/// Ask each Ethernet port's driver, once the ports are known.
pub(crate) fn tether_looks(seen: &Seen) -> Vec<wick_core::Look> {
    seen.ethernet_ports.iter().map(|port| driver(port)).collect()
}

/// Which Ethernet ports are a phone shared over USB, by their driver. A
/// driver that could not be read says nothing: most ports are not phones.
pub(crate) fn see_tethers(seen: &mut Seen, answers: &Answers) {
    for port in &seen.ethernet_ports {
        let fields = answers.text(&driver(port)).map(nmcli::parse_fields).unwrap_or_default();
        let name = fields.get(DRIVER_FIELDS).map(String::as_str).unwrap_or_default();
        if let Some((_, what)) = PHONE_DRIVERS.iter().find(|(driver, _)| *driver == name) {
            seen.phones.push((port.clone(), format!("{what}, driver {name}")));
        }
    }
}

/// The internet check through this interface, as these settings ask it.
pub(crate) fn check_look(settings: &Settings, interface: &str) -> wick_core::Look {
    curl::probe(interface, &settings.check_address, settings.tuning.get(&CHECK_SECONDS))
}

/// Interfaces with a road to the internet now: the main table's unicast
/// default routes.
pub(crate) fn default_route_devices(answers: &Answers) -> Vec<String> {
    let routes = answers.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
    ip::uplinks(&routes)
}

/// The fixed setup as NetworkManager holds it in a profile's plain fields.
pub(crate) fn settings_from_profile(fields: &std::collections::BTreeMap<String, String>) -> Settings {
    let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
    let fixed = get("ipv4.method") == "manual";
    let address = get("ipv4.addresses").split(',').next().and_then(|a| Prefix::parse(a.trim()).ok());
    let gateway = get("ipv4.gateway").trim().parse().ok();
    let name_servers = get("ipv4.dns").split(',').filter_map(|d| d.trim().parse().ok()).collect();
    Settings {
        fixed,
        address: address.filter(|_| fixed),
        gateway: gateway.filter(|_| fixed),
        name_servers: if fixed { name_servers } else { Vec::new() },
        ..Settings::default()
    }
}

/// A profile id as NetworkManager prints it: 36 characters, hex and `-`.
pub(crate) fn is_uuid(text: &str) -> bool {
    text.len() == 36 && text.chars().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// NetworkManager's keyfile value that keeps the router's name out of its
/// DHCP and DHCPv6 requests to the provider: the provider learns no more
/// than it must (round-3 judging WB3-18; docs/standard.md K-03).
pub(crate) const SEND_NO_HOSTNAME: (&str, &str) = ("dhcp-send-hostname", "false");

/// The `[ipv4]` group of a profile file, from checked settings: shared by
/// the ways that write a whole profile (`None` only for a fixed setup
/// without its address or next router, which the job's checks refuse). An
/// automatic address is asked for without the router's name.
pub(crate) fn ipv4_group(file: crate::programs::keyfile::Keyfile, s: &Settings) -> Option<crate::programs::keyfile::Keyfile> {
    let file = file.group("ipv4");
    if !s.fixed {
        return Some(file.set("method", "auto").set(SEND_NO_HOSTNAME.0, SEND_NO_HOSTNAME.1));
    }
    let servers: String = s.name_servers.iter().map(|n| format!("{n};")).collect();
    Some(file.set("method", "manual").set("address1", &s.address?.to_string()).set("gateway", &s.gateway?.to_string()).set("dns", &servers))
}

/// Does the profile, as read, already hold these settings? "Automatic"
/// means exactly `ipv4.method auto`: a profile that keeps only the link
/// (`disabled`, after a handover away from the cable) does not hold it.
pub(crate) fn profile_matches(s: &Settings, fields: &std::collections::BTreeMap<String, String>) -> bool {
    let now = settings_from_profile(fields);
    let method = fields.get("ipv4.method").map(|m| m.trim());
    let automatic = !s.fixed && method == Some("auto");
    let fixed = s.fixed && now.fixed && now.address == s.address && now.gateway == s.gateway && now.name_servers == s.name_servers;
    automatic || fixed
}

/// What the network sent, made safe to show: no control characters, cut
/// short.
fn safe(text: &str) -> String {
    wick_core::plan::shown(text, curl::URL_MOST)
}

/// What people will notice when the uplink is brought up again, and how to
/// stay safe: make-before-break when a second uplink carries the internet
/// meanwhile, a warning when nothing does.
pub(crate) fn notice(seen: &Seen) -> String {
    match seen.other_uplinks.first() {
        Some(other) => format!(
            "Make before break: {other} keeps carrying the internet while this uplink comes up again, then traffic moves back. Connections that were open through this uplink start again."
        ),
        None => "The internet drops for up to the time limit while the uplink comes up again (there is no second uplink to carry it meanwhile). If you reach this page through the internet (Tailscale, a tunnel), you are cut off until it is back: press Keep only once it is; with no Keep in time, everything goes back.".to_string(),
    }
}

/// Whether the uplink has its link and address, as a badge and the
/// connection it rides on: the "now" card's first badge, which the Status
/// page's "The internet" tile reads (UI-32).
fn connected_badge(seen: &Seen) -> Node<Action> {
    let through = seen.interface.as_deref().map_or_else(String::new, |i| format!("through {i} ({})", seen.medium));
    let (words, status) = if seen.connected { ("connected", Status::Ok) } else { ("not connected", Status::Problem) };
    Node::row(vec![Node::badge(words, status), Node::body(through)])
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let unknown = || "unknown".to_string();
    let joined = |list: &[String]| if list.is_empty() { "none".to_string() } else { list.join(", ") };
    let addresses: Vec<String> = seen.addresses.iter().map(Cidr::to_string).collect();
    let how = match (seen.fixed, seen.lease_seconds) {
        (Some(true), _) => "fixed (typed in)".to_string(),
        (_, Some(lease)) => format!("automatic (DHCP), lent for {lease} s"),
        (Some(false), None) => "automatic (DHCP)".to_string(),
        (None, None) => unknown(),
    };
    let mut rows = vec![
        ("Connected", "link and address", if seen.connected { "yes".to_string() } else { "no".to_string() }),
        ("Through", "WAN interface", seen.interface.clone().map(|i| format!("{i} ({})", seen.medium)).unwrap_or_else(unknown)),
        ("Profile", "NetworkManager connection", seen.profile.clone().unwrap_or_else(unknown)),
        ("Address", "IPv4 address", joined(&addresses)),
        ("Next router", "default gateway", seen.gateway.clone().unwrap_or_else(unknown)),
        ("Name servers", "DNS servers", joined(&seen.name_servers)),
        ("Address got", "IPv4 method", how),
    ];
    if let Some(network) = &seen.network {
        rows.push(("Wi-Fi network", "SSID", network.clone()));
    }
    if let Some(signal) = seen.signal_dbm {
        rows.push(("Signal", "RSSI", format!("{signal} dBm")));
    }
    let v6: Vec<String> = seen.ipv6_addresses.iter().map(Cidr::to_string).collect();
    rows.push(("IPv6 address", "global IPv6 (SLAAC or DHCPv6)", if v6.is_empty() { "none".to_string() } else { v6.join(", ") }));
    rows.push(("IPv6 next router", "IPv6 default route", seen.ipv6_gateway.clone().unwrap_or_else(|| "none".to_string())));
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), Node::body(value)]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
    let mut now = vec![
        Node::anchor("status"),
        Node::anchor("kind"),
        Node::anchor("wifi"),
        Node::heading("The road to the internet now"),
        connected_badge(seen),
        Node::Table { columns, rows },
    ];
    now.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let (badge, status) = match &seen.internet {
        Internet::Works => ("works", Status::Ok),
        Internet::SignIn { .. } => ("sign-in page", Status::Warning),
        Internet::NoAnswer(_) => ("no answer", Status::Problem),
        Internet::NotChecked(_) => ("not checked", Status::Neutral),
    };
    let mut check = vec![
        Node::heading("Is the internet reachable?"),
        Node::row(vec![Node::badge(badge, status), Node::body(seen.internet.says())]),
        Node::muted(if s.check_internet {
            format!("The check asks {} once through the uplink each time this page is looked at; that address learns the router's public address.", s.check_address)
        } else {
            format!("Turn on \"Check the internet\" to test it: the router would ask {} once through the uplink each time this page is looked at.", s.check_address)
        }),
    ];
    if let Some(portal) = &seen.portal_from_dhcp {
        check.push(Node::body(format!("The network names its sign-in page in its DHCP answer (RFC 8910): {portal}")));
    }
    let mut warnings = Vec::new();
    for address in &seen.addresses {
        if address_plan::is_behind_another_nat(address.address) {
            warnings.push(format!(
                "The uplink's address {address} is private, so this router sits behind another router's address sharing (double NAT): door forwarding from the internet cannot reach it. A tunnel can."
            ));
        }
        let home: Vec<Claim> = seen.claims.iter().filter(|c| c.interface != seen.interface).cloned().collect();
        for clash in address_plan::conflicts(address, "the uplink's address now", &home) {
            warnings.push(format!("{clash} Devices may not reach one of the two networks; change the home network's address."));
        }
    }
    if let Some(routes) = &seen.dhcp_routes {
        warnings.push(format!(
            "The uplink's network sent routes of its own in its DHCP answer (option 121): {routes}. Such routes can pull traffic out of a tunnel (TunnelVision, CVE-2024-3661)."
        ));
    }
    if !seen.other_uplinks.is_empty() {
        warnings.push(format!(
            "Another road to the internet is up too: {}. The load balancing page decides which one is used first.",
            seen.other_uplinks.join(", ")
        ));
    }
    let mut children = vec![Node::card(now), Node::card(check), port_card(seen)];
    if !warnings.is_empty() {
        let mut card = vec![Node::heading("Worth knowing")];
        card.extend(warnings.into_iter().map(|w| Node::row(vec![Node::badge("note", Status::Warning), Node::body(w)])));
        children.push(Node::card(card));
    }
    children.push(Node::card(vec![
        Node::link("See the road map (where packets go)", Action::open("road-map")),
        Node::link("See load balancing (more than one uplink)", Action::open("load-balancing")),
    ]));
    children.push(Node::not_here(&[(
        "modem",
        "A mobile-broadband modem (LTE or 5G, through ModemManager): not a way here. ModemManager is not on the board and no modem was ever recorded on it, and a wrong SIM PIN in a plan that is tried again locks the SIM after three tries, which only the PUK (from the provider) undoes: no undo here could put it back. A phone sharing its internet over USB works today, as a cable.",
    )]));
    Node::column(children)
}

/// The port card: the port settings the way drives (MAC clone, MTU, VLAN)
/// and the phones shared over USB.
fn port_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("mac-clone"), Node::anchor("mtu"), Node::anchor("vlan"), Node::heading("The port")];
    if seen.port_rows.is_empty() {
        card.push(Node::muted(format!(
            "This way has no port settings: a borrowed hardware address (MAC clone), the largest packet (MTU) and the provider's VLAN belong to the cable and PPPoE ways, on {}.",
            if seen.ethernet_ports.is_empty() { "an Ethernet port".to_string() } else { seen.ethernet_ports.join(", ") }
        )));
    } else {
        let rows = seen
            .port_rows
            .iter()
            .map(|(plain, expert, value)| vec![Node::body(plain.clone()), Node::muted(expert.clone()), Node::body(value.clone())])
            .collect();
        let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
        card.push(Node::Table { columns, rows });
    }
    card.push(Node::anchor("tether"));
    for (port, what) in &seen.phones {
        card.push(Node::row(vec![
            Node::badge("phone over USB", Status::Neutral),
            Node::body(format!("{port} is {what}. NetworkManager gives it a cable profile of its own: the cable way drives it like any cable, and another way shows it as one more road to the internet.")),
        ]));
    }
    if seen.phones.is_empty() {
        card.push(Node::muted(
            "No phone is sharing its internet over USB. Plug one in and turn on its USB tethering: it appears here as one more port.",
        ));
    }
    Node::card(card)
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Uplink).way(cable::Cable).way(pppoe::Pppoe).way(wifi_client::WifiClient).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert_eq!(on_board("uplink_connected"), Some(Reading::State { words: "connected".into(), good: Some(true) }));
        assert_eq!(on_board("uplink_addresses"), Some(Reading::Count(1)));
        assert_eq!(on_board("uplink_signal"), Some(Reading::Dbm(-63)), "the board's uplink is someone else's Wi-Fi");
        assert_eq!(on_board("uplink_rate"), Some(Reading::BitsPerSecond(270_000_000)), "the speed the radios agreed, not traffic");
        assert_eq!(on_board("lease_seconds"), Some(Reading::Seconds(3600)));
        assert!(matches!(on_board("internet"), Some(Reading::Unknown(why)) if why.contains("the check is off")));
    }

    #[test]
    fn what_nobody_could_read_is_not_known_never_zero() {
        let seen = Seen { interface: Some("end0".into()), medium: "a cable".into(), ..Seen::default() };
        let metrics = metrics(&seen);
        for id in ["uplink_connected", "uplink_addresses", "lease_seconds"] {
            let reading = metrics.iter().find(|m| m.id == id).map(|m| &m.reading);
            assert!(matches!(reading, Some(Reading::Unknown(why)) if why.contains("end0")), "{id}: {reading:?}");
        }
        assert!(!metrics.iter().any(|m| m.id == "uplink_signal"), "a cable has no signal");
    }

    fn seen() -> Seen {
        let interfaces = ip::parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let named = [("wlx020000000a90".to_string(), "the uplink".to_string())];
        Seen { interface: Some("wlx020000000a90".into()), claims: address_plan::seen_claims(&interfaces, &named), ..Seen::default() }
    }

    fn fixed(address: &str, gateway: &str, servers: &[&str]) -> Settings {
        Settings {
            fixed: true,
            address: Prefix::parse(address).ok(),
            gateway: gateway.parse().ok(),
            name_servers: servers.iter().filter_map(|s| s.parse().ok()).collect(),
            ..Settings::default()
        }
    }

    fn says(s: &Settings) -> String {
        check(s, &seen()).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn automatic_needs_nothing_more() {
        assert_eq!(says(&Settings::default()), "");
    }

    #[test]
    fn a_good_fixed_setup_passes() {
        assert_eq!(says(&fixed("192.168.10.50/22", "192.168.8.1", &["9.9.9.9"])), "");
    }

    #[test]
    fn a_fixed_setup_needs_its_address_gateway_and_name_servers() {
        let s = Settings { fixed: true, ..Settings::default() };
        assert!(says(&s).contains("needs the address itself"));
        assert!(says(&fixed("192.168.10.50/22", "", &["9.9.9.9"])).contains("needs the next router"));
        assert!(says(&fixed("192.168.10.50/22", "192.168.8.1", &[])).contains("1 to 3 name servers"));
        assert!(says(&fixed("192.168.10.50/22", "192.168.8.1", &["1.1.1.1", "9.9.9.9", "8.8.8.8", "8.8.4.4"])).contains("1 to 3"));
    }

    #[test]
    fn the_next_router_must_be_on_the_same_network_and_another_machine() {
        assert!(says(&fixed("192.168.10.50/24", "192.168.8.1", &["9.9.9.9"])).contains("must be inside 192.168.10.0/24"));
        assert!(says(&fixed("192.168.10.50/24", "192.168.10.50", &["9.9.9.9"])).contains("cannot be the router's own"));
        assert!(says(&fixed("192.168.10.50/24", "192.168.10.255", &["9.9.9.9"])).contains("first or last address"));
    }

    #[test]
    fn the_networks_first_and_last_address_are_not_fixed_addresses() {
        assert!(says(&fixed("192.168.10.0/24", "192.168.10.1", &["9.9.9.9"])).contains("not an address one machine may have"));
        assert!(says(&fixed("192.168.10.1/31", "192.168.10.0", &["9.9.9.9"])).contains("/1 to /30"));
    }

    #[test]
    fn a_fixed_address_inside_the_home_network_or_docker_is_refused() {
        assert!(says(&fixed("10.77.0.20/24", "10.77.0.2", &["9.9.9.9"])).contains("overlaps 10.77.0.0/24 used by the network on br-wick"));
        assert!(says(&fixed("172.17.5.5/24", "172.17.5.1", &["9.9.9.9"])).contains("a Docker bridge (docker0)"));
    }

    #[test]
    fn the_same_networks_address_on_the_uplink_itself_is_not_an_overlap() {
        assert_eq!(says(&fixed("192.168.9.9/22", "192.168.8.1", &["192.168.8.1"])), "");
    }

    #[test]
    fn name_servers_are_typed_as_addresses_with_spaces_or_commas() {
        let mut s = Settings::default();
        let fields = Uplink.fields(&s);
        let changes = Changes::check(&[("name_servers".to_string(), "9.9.9.9, 1.1.1.1".to_string())], &fields).unwrap_or_default();
        assert!(Uplink.take(&mut s, &changes).is_empty());
        assert_eq!(s.name_servers.len(), 2);
        let changes = Changes::check(&[("name_servers".to_string(), "9.9.9.9;rm".to_string())], &fields).unwrap_or_default();
        assert!(!Uplink.take(&mut s, &changes).is_empty());
    }

    #[test]
    fn a_private_uplink_address_is_double_nat() {
        let mut s = seen();
        s.addresses = vec![Cidr::parse("192.168.10.212/22").unwrap_or(Cidr { address: IpAddr::V4(Ipv4Addr::UNSPECIFIED), prefix: 0 })];
        let text = page(&Settings::default(), &s).labels().join("\n");
        assert!(text.contains("double NAT"), "{text}");
    }
}
