//! What DD-WRT's settings mean in wick: for each DD-WRT name the importer
//! knows, the wick job and the field on its form, the value in the form's
//! own words, or why it is left out.
//!
//! Read it as a table, one function per wick job, in the order the plans
//! should be applied ([`ORDER`]): the router's name first, its home
//! network's address before the address pool that lends inside it, the
//! internet connection near the end (it may cut the line), the rest after.
//! Every name and value format is from a public description of DD-WRT; the
//! sources and the whole table are in `docs/dropin/dd-wrt.md`, "What comes
//! across".
//!
//! Three rules hold everywhere:
//!
//! - A list setting (doors, fixed addresses, roads) is **replaced** by the
//!   import, not added to: DD-WRT's list is the owner's list. The plan
//!   shows every line that goes.
//! - A value that might mean two things is **left out**, never guessed
//!   (DD-WRT's days for a scheduled restart, a door open only to some
//!   senders that wick cannot limit yet).
//! - The **admin password is never imported**; a Wi-Fi password or a
//!   provider login is carried as a secret ([`Setting::secret`]).

use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

use super::countries;
use super::nvram::Nvram;
use super::{After, Import, JobImport, LeftOut, Setting};
use crate::firewall::{Label, LABEL_MOST};
use crate::net::{is_host_name, Cidr, DomainName, HostName, Mac, Ssid};
use crate::programs::rsyslog::LogServer;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The jobs an import fills in, in the order their plans should be applied.
pub const ORDER: &[&str] = &[
    "system",
    "home-network",
    "address-pool",
    "name-lookup",
    "wireless-network",
    "uplink",
    "door-forwarding",
    "traffic-shaping",
    "road-map",
    "ipv6",
    "gatekeeper",
    "admin-access",
    "schedules",
];

/// Why a name read twice is not used.
const TWICE: &str = "it appears twice in the text with two different values (one is probably a line inside a script), so the text form cannot tell which is the setting. Use the backup file (nvrambak.bin), or set it on the page.";

/// Why a value with line breaks is not used where one line is expected.
const MANY_LINES: &str = "its value runs over more than one line in the text, so the text form cannot tell where it ends. Use the backup file (nvrambak.bin), or set it on the page.";

/// Read DD-WRT's settings into wick jobs' settings.
pub fn import(nvram: &Nvram) -> Import {
    let mut reader = Reader::new(nvram);
    system(&mut reader);
    home_network(&mut reader);
    address_pool(&mut reader);
    name_lookup(&mut reader);
    wireless_network(&mut reader);
    uplink(&mut reader);
    door_forwarding(&mut reader);
    traffic_shaping(&mut reader);
    road_map(&mut reader);
    ipv6(&mut reader);
    gatekeeper(&mut reader);
    admin_access(&mut reader);
    schedules(&mut reader);
    features(&mut reader);
    reader.finish()
}

/// What is being read, and what has come of it so far.
struct Reader<'a> {
    nvram: &'a Nvram,
    jobs: BTreeMap<&'static str, Vec<Setting>>,
    after: BTreeMap<&'static str, After>,
    used: BTreeSet<String>,
    left_out: Vec<LeftOut>,
    understood: Vec<LeftOut>,
    notes: Vec<String>,
}

impl<'a> Reader<'a> {
    fn new(nvram: &'a Nvram) -> Reader<'a> {
        Reader {
            nvram,
            jobs: BTreeMap::new(),
            after: BTreeMap::new(),
            used: BTreeSet::new(),
            left_out: Vec::new(),
            understood: Vec::new(),
            notes: nvram.notes().to_vec(),
        }
    }

    /// The value of `name`, marked as read. A name read twice with two
    /// values is left out once, with why, and gives `None`.
    fn get(&mut self, name: &str) -> Option<&'a str> {
        let nvram: &'a Nvram = self.nvram;
        if nvram.is_twice(name) {
            if self.used.insert(name.to_string()) {
                self.left_out.push(LeftOut::new(name, TWICE));
            }
            return None;
        }
        let value = nvram.get(name)?;
        self.used.insert(name.to_string());
        Some(value)
    }

    /// One line of text, trimmed; a value over many lines is left out.
    fn line(&mut self, name: &str) -> Option<&'a str> {
        let value = self.get(name)?;
        if value.contains('\n') {
            self.leave(name, MANY_LINES);
            return None;
        }
        Some(value.trim())
    }

    /// A non-empty line.
    fn text(&mut self, name: &str) -> Option<&'a str> {
        self.line(name).filter(|v| !v.is_empty())
    }

    /// DD-WRT's switches are `1`/`0` (some `on`/`off`): `Some(true)` for on.
    fn switch(&mut self, name: &str) -> Option<bool> {
        match self.line(name)? {
            "1" | "on" => Some(true),
            "0" | "off" | "" => Some(false),
            _ => {
                self.leave(name, "it is neither 1 nor 0, so it is not read as on or off.");
                None
            }
        }
    }

    fn set<S: AsRef<str>>(&mut self, job: &'static str, key: &'static str, value: impl Into<String>, from: &[S]) {
        self.jobs.entry(job).or_default().push(Setting::plain(key, value, from));
    }

    fn secret<S: AsRef<str>>(&mut self, job: &'static str, key: &'static str, value: impl Into<String>, from: &[S]) {
        self.jobs.entry(job).or_default().push(Setting::secret(key, value, from));
    }

    /// A setting the job changes only in a plan of its own.
    fn set_on_its_own(&mut self, job: &'static str, key: &'static str, value: impl Into<String>, from: &[&str]) {
        self.jobs.entry(job).or_default().push(Setting::plain(key, value, from).on_its_own());
    }

    /// Whether `job` has a setting `key` read so far.
    fn has(&self, job: &str, key: &str) -> bool {
        self.jobs.get(job).is_some_and(|settings| settings.iter().any(|s| s.key() == key))
    }

    fn leave(&mut self, name: impl Into<String>, why: impl Into<String>) {
        let name = name.into();
        self.used.insert(name.clone());
        self.left_out.push(LeftOut::new(name, why));
    }

    fn understand(&mut self, name: &str, why: &str) {
        self.used.insert(name.to_string());
        self.understood.push(LeftOut::new(name, why));
    }

    /// Mark every name starting with `prefix` as read (a radio left out
    /// whole is said once, not once per setting).
    fn cover(&mut self, prefix: &str) {
        let names: Vec<String> = self.nvram.names().filter(|n| n.starts_with(prefix)).map(str::to_string).collect();
        self.used.extend(names);
    }

    fn finish(self) -> Import {
        let mut hardware = Vec::new();
        let mut not_read = Vec::new();
        for name in self.nvram.names().filter(|n| !self.used.contains(*n)) {
            if is_hardware(name) {
                hardware.push(name.to_string());
            } else {
                not_read.push(name.to_string());
            }
        }
        let jobs = ORDER
            .iter()
            .copied()
            .filter_map(|job| {
                let settings = self.jobs.get(job).filter(|s| !s.is_empty())?.clone();
                Some(JobImport { job, settings, after: self.after.get(job).cloned() })
            })
            .collect();
        Import { jobs, left_out: self.left_out, understood: self.understood, hardware, not_read, notes: self.notes }
    }
}

/// A name that describes the old router's hardware or firmware, never a
/// setting: radio calibration (`pci/…`, `sb/…`, `0:…`), its own hardware
/// addresses, the board and the build.
fn is_hardware(name: &str) -> bool {
    const STARTS: &[&str] = &[
        "pci/",
        "pcie/",
        "sb/",
        "0:",
        "1:",
        "2:",
        "3:",
        "et0",
        "et1",
        "et2",
        "board",
        "DD_BOARD",
        "os_",
        "dist_type",
        "cfe_",
        "sdram",
        "clkfreq",
        "bootflags",
        "boot_",
        "nvram_",
        "dl_ram_addr",
        "hardware",
    ];
    STARTS.iter().any(|s| name.starts_with(s)) || name.ends_with("_hwaddr") || name.ends_with("macaddr")
}

/// `255.255.255.0` -> 24. Only a mask whose ones come first is a mask.
pub(super) fn prefix_of(mask: &str) -> Option<u8> {
    let bits = u32::from(mask.parse::<Ipv4Addr>().ok()?);
    let ones = bits.leading_ones();
    (ones + bits.trailing_zeros() == 32 && ones > 0).then(|| u8::try_from(ones).ok()).flatten()
}

/// An address DD-WRT may write whole (`192.168.1.100`) or as its last
/// number on the home network (`100`), depending on the build.
fn on_home(value: &str, home: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    if value.contains('.') {
        return value.parse().ok();
    }
    let last: u8 = value.parse().ok()?;
    let [a, b, c, _] = home?.octets();
    Some(Ipv4Addr::new(a, b, c, last))
}

/// The first and last address a device may have on DD-WRT's home network
/// (after its network address, before its broadcast address), from
/// `lan_ipaddr` and `lan_netmask`.
fn hosts(r: &Reader, home: Option<Ipv4Addr>) -> Option<(Ipv4Addr, Ipv4Addr)> {
    let prefix = r.nvram.get("lan_netmask").and_then(|m| prefix_of(m.trim()))?;
    let host_bits = 32 - u32::from(prefix);
    let broadcast = u32::from(home?) | u32::MAX.checked_shr(u32::from(prefix)).unwrap_or(0);
    let network = broadcast & !u32::MAX.checked_shr(u32::from(prefix)).unwrap_or(0);
    (host_bits >= 2).then(|| (Ipv4Addr::from(network + 1), Ipv4Addr::from(broadcast - 1)))
}

/// The router's home address, if DD-WRT's is readable.
fn home_address(r: &Reader) -> Option<Ipv4Addr> {
    r.nvram.get("lan_ipaddr").and_then(|v| v.trim().parse().ok())
}

// ---- System -------------------------------------------------------------

fn system(r: &mut Reader) {
    if let Some(name) = r.text("router_name") {
        if is_host_name(name) {
            r.set("system", "hostname", name.to_ascii_lowercase(), &["router_name"]);
        } else {
            r.leave("router_name", "a router's name here is letters, digits and - only (a host name, RFC 1123), so DD-WRT's name is not used as it is: choose one on the System page.");
        }
    }
    if r.text("wan_hostname").is_some() {
        r.leave("wan_hostname", "the name DD-WRT gave the internet provider's DHCP server; wick has no separate name for that, the router's own name is on the System page.");
    }
    match r.text("time_zone") {
        Some(zone) if is_zone_name(zone) => r.set("system", "time_zone", zone, &["time_zone"]),
        Some(_) => r.leave("time_zone", "an older DD-WRT build wrote the time zone as an hour offset, not a place name like Europe/Berlin; choose the place on the System page."),
        None => {}
    }
    if r.nvram.get("daylight_time").is_some() {
        r.understand("daylight_time", "summer time comes with the time zone's place name; nothing to set.");
    }
    if let Some(on) = r.switch("ntp_enable") {
        r.set("system", "ntp", if on { "on" } else { "off" }, &["ntp_enable"]);
    }
    if r.text("ntp_server").is_some() {
        r.leave("ntp_server", "wick sets the clock from the system's own time servers; a chosen server is not a setting yet.");
    }
    let remote = r.text("syslogd_rem_ip");
    if r.switch("syslogd_enable") == Some(true) {
        if let Some(target) = remote {
            match LogServer::parse(target, false) {
                Ok(server) => r.set("system", "log_server", server.target(), &["syslogd_enable", "syslogd_rem_ip"]),
                Err(why) => r.leave("syslogd_rem_ip", why),
            }
        }
    } else if remote.is_some() {
        r.understand("syslogd_rem_ip", "remote logging was off in DD-WRT; nothing to bring.");
    }
}

/// A time zone by place, as the zone database names it: `Europe/Berlin`,
/// `America/Argentina/Salta`, `UTC`. The system job checks it against the
/// zones this router knows.
pub(super) fn is_zone_name(zone: &str) -> bool {
    let part = |p: &str| {
        (1..=30).contains(&p.len())
            && p.starts_with(|c: char| c.is_ascii_alphabetic())
            && p.chars().all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c))
    };
    zone.len() <= 64 && zone.split('/').count() <= 3 && zone.split('/').all(part)
}

// ---- Home network -------------------------------------------------------

fn home_network(r: &mut Reader) {
    let address = r.text("lan_ipaddr");
    let mask = r.text("lan_netmask");
    match (address.and_then(|a| a.parse::<Ipv4Addr>().ok()), mask.and_then(prefix_of)) {
        (Some(address), Some(prefix)) => r.set("home-network", "address", format!("{address}/{prefix}"), &["lan_ipaddr", "lan_netmask"]),
        (None, _) if address.is_some() => r.leave("lan_ipaddr", "it is not an IPv4 address like 192.168.1.1."),
        (Some(_), None) => {
            r.leave("lan_netmask", "it is missing or not a network mask like 255.255.255.0, so the network's size is not known.")
        }
        _ => {}
    }
    if let Some(on) = r.switch("lan_stp") {
        r.set("home-network", "spanning_tree", if on { "on" } else { "off" }, &["lan_stp"]);
    }
    for name in ["lan_gateway", "lan_dns"] {
        if r.text(name).is_some_and(|v| v != "0.0.0.0") {
            r.leave(name, "DD-WRT uses this when it is an access point behind another router; wick's home network is the router's own, so its gateway and name server are the router itself.");
        }
    }
}

// ---- Address pool -------------------------------------------------------

fn address_pool(r: &mut Reader) {
    let home = home_address(r);
    match r.line("lan_proto") {
        Some("static") => {
            r.leave("lan_proto", "DD-WRT's DHCP server was off. wick's address pool has no off switch (it lends on the home network); its range is left as it is.");
            for name in ["dhcp_start", "dhcp_num", "dhcp_lease"] {
                if r.get(name).is_some() {
                    r.understand(name, "the DHCP server was off in DD-WRT; nothing to bring.");
                }
            }
        }
        _ => pool_range(r, home),
    }
    if let Some(leases) = r.get("static_leases") {
        fixed_addresses(r, leases);
    }
    after_home(r, "address-pool");
    if r.nvram.get("static_leasenum").is_some() {
        r.understand("static_leasenum", "a count of the rows on DD-WRT's page; the list itself is static_leases.");
    }
    if r.switch("dhcpfwd_enable") == Some(true) {
        r.leave(
            "dhcpfwd_enable",
            "DD-WRT passed DHCP to another server (a relay). A relay is not planned: each home network has its own pool.",
        );
    }
    for name in ["dhcp_dnsmasq", "dns_dnsmasq", "local_dns", "auth_dnsmasq", "dnsmasq_enable"] {
        if r.get(name).is_some() {
            r.understand(name, "wick always lends addresses and answers names with dnsmasq; nothing to set.");
        }
    }
}

/// DD-WRT's pool, fixed addresses and doors name addresses on DD-WRT's
/// home network, which this router takes on only when the Home network
/// plan is kept; until then `job` checks them against the home network it
/// has now, and would call them wrong. So they come after that plan
/// (docs/board NET-25).
fn after_home(r: &mut Reader, job: &'static str) {
    if !r.has("home-network", "address") || !r.jobs.contains_key(job) {
        return;
    }
    let home = r.jobs.get("home-network").and_then(|s| s.iter().find(|s| s.key() == "address")).map(|s| s.shown()).unwrap_or_default();
    r.after.insert(job, After { job: "home-network", why: super::after_home_network("DD-WRT", &home) });
}

fn pool_range(r: &mut Reader, home: Option<Ipv4Addr>) {
    let (start, count) = (r.text("dhcp_start"), r.text("dhcp_num"));
    if let (Some(start), Some(count)) = (start, count) {
        let first = on_home(start, home);
        let count: Option<u32> = count.parse().ok().filter(|n| (1..=65_534).contains(n));
        match (first, count) {
            (Some(first), Some(count)) => match u32::from(first).checked_add(count - 1).map(Ipv4Addr::from) {
                Some(last) => match hosts(r, home) {
                    // DD-WRT's start and count describe addresses on its own
                    // LAN; a range outside the LAN's hosts, or over the
                    // router's own address, is not one the address pool can
                    // lend, so it is left out (docs/board NET-12, NET-25).
                    Some((_, end)) if last > end || first > end => r.leave(
                        "dhcp_num",
                        format!("{first} and {count} addresses after it run past {end}, the last address of DD-WRT's home network; set the range on the Address pool page."),
                    ),
                    Some((start, _)) if first < start => r.leave(
                        "dhcp_start",
                        format!("{first} is before {start}, the first address of DD-WRT's home network; set the range on the Address pool page."),
                    ),
                    _ if home.is_some_and(|h| first <= h && h <= last) => r.leave(
                        "dhcp_start",
                        format!("the range {first} to {last} holds the router's own address; set the range on the Address pool page."),
                    ),
                    _ => {
                        r.set("address-pool", "first", first.to_string(), &["dhcp_start", "lan_ipaddr"]);
                        r.set("address-pool", "last", last.to_string(), &["dhcp_start", "dhcp_num"]);
                    }
                },
                None => r.leave("dhcp_num", "the range runs past the last IPv4 address."),
            },
            (None, _) => r.leave("dhcp_start", "it is neither an address nor the last number of one on the home network."),
            (_, None) => r.leave("dhcp_num", "it is not a count of addresses from 1 to 65534."),
        }
    }
    match r.text("dhcp_lease").map(|m| m.parse::<u32>()) {
        Some(Ok(minutes)) if minutes > 0 => match minutes.checked_mul(60) {
            Some(seconds) => r.set("address-pool", "lease_seconds", seconds.to_string(), &["dhcp_lease"]),
            None => r.leave("dhcp_lease", "it is longer than the address pool can lend for."),
        },
        Some(_) => r.leave(
            "dhcp_lease",
            "0 or a word: whether DD-WRT meant 'for ever' or 'its default' is not described publicly, so the lease time is left as it is.",
        ),
        None => {}
    }
}

/// `static_leases`: entries separated by spaces, each `MAC=name=address`
/// and, since DD-WRT build 13832, `=minutes` (empty: for ever).
fn fixed_addresses(r: &mut Reader, leases: &str) {
    let mut lines = Vec::new();
    let mut own_times = false;
    for (index, entry) in leases.split_whitespace().enumerate() {
        let at = format!("static_leases (entry {})", index + 1);
        let parts: Vec<&str> = entry.split('=').collect();
        let (Some(mac), Some(name), Some(address)) = (parts.first(), parts.get(1), parts.get(2)) else {
            r.leave(at, "it is not MAC=name=address.");
            continue;
        };
        let (Ok(mac), Ok(address)) = (Mac::parse(mac), address.parse::<Ipv4Addr>()) else {
            r.leave(at, "its hardware address or its IPv4 address cannot be read.");
            continue;
        };
        own_times |= parts.get(3).is_some_and(|t| !t.is_empty());
        match HostName::parse(name) {
            Ok(name) => lines.push(format!("{mac} {address} {name}")),
            Err(_) if name.is_empty() => lines.push(format!("{mac} {address}")),
            Err(_) => {
                lines.push(format!("{mac} {address}"));
                r.leave(at, "its name is not a host name (letters, digits and -), so the address comes across without it.");
            }
        }
    }
    if own_times {
        r.leave(
            "static_leases (lease times)",
            "DD-WRT can give one fixed address its own lease time; wick lends every address for the pool's one lease time.",
        );
    }
    if !lines.is_empty() {
        r.set("address-pool", "fixed", lines.join("\n"), &["static_leases"]);
    }
}

// ---- Name lookup --------------------------------------------------------

fn name_lookup(r: &mut Reader) {
    if let Some(servers) = r.text("wan_dns") {
        let found: Vec<&str> = servers.split_whitespace().filter(|s| *s != "0.0.0.0").collect();
        if found.iter().all(|s| s.parse::<Ipv4Addr>().is_ok()) && !found.is_empty() {
            r.set("name-lookup", "servers", found.join("\n"), &["wan_dns"]);
        } else if !found.is_empty() {
            r.leave("wan_dns", "it is not a list of IPv4 addresses separated by spaces.");
        }
    }
    if let Some(domain) = r.text("lan_domain") {
        match DomainName::parse(domain) {
            Ok(domain) => r.set("name-lookup", "local_domain", domain.as_str(), &["lan_domain"]),
            Err(why) => r.leave("lan_domain", why),
        }
    }
    if r.text("wan_domain").is_some() {
        r.leave("wan_domain", "the domain DD-WRT sent the internet provider; wick's home names use the local domain (Name lookup page).");
    }
    for (name, key) in [("dns_redirect", "forced_dns"), ("dnssec", "dnssec")] {
        if let Some(on) = r.switch(name) {
            r.set("name-lookup", key, if on { "on" } else { "off" }, &[name]);
        }
    }
}

// ---- Wireless network ---------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Band {
    Two,
    Five,
    Six,
}

impl Band {
    fn word(self) -> &'static str {
        match self {
            Band::Two => "2.4",
            Band::Five => "5",
            Band::Six => "6",
        }
    }
}

/// One DD-WRT radio: its name prefix (`wlan0`), and what can be told of it.
struct Radio {
    prefix: String,
    band: Option<Band>,
    on: bool,
    access_point: bool,
}

/// DD-WRT's radio families, newest first: `wlanN` (Atheros and MediaTek,
/// mac80211), `athN` (the same in older builds), `wlN` (Broadcom). The
/// first family that has a network name is the router's.
const FAMILIES: &[&str] = &["wlan", "ath", "wl"];

/// A channel as DD-WRT writes it: a frequency in MHz on mac80211 builds
/// (`2437`, `5180`), a channel number on Broadcom ones (`6`, `36`), `0` for
/// "the router picks". `Some((band, channel))`, `Some((band, 0))` never.
fn channel_of(value: &str) -> Option<(Band, u32)> {
    let n: u32 = value.trim().parse().ok()?;
    match n {
        2484 => Some((Band::Two, 14)),
        2412..=2472 => Some((Band::Two, (n - 2407) / 5)),
        5160..=5885 => Some((Band::Five, (n - 5000) / 5)),
        5925..=7125 => Some((Band::Six, (n - 5950) / 5)),
        1..=14 => Some((Band::Two, n)),
        32..=196 => Some((Band::Five, n)),
        _ => None,
    }
}

/// The band from DD-WRT's radio mode words, when the channel does not say.
fn band_of_mode(mode: &str) -> Option<Band> {
    match mode {
        "b-only" | "g-only" | "bg-mixed" | "ng-only" | "n2-only" | "axg-only" => Some(Band::Two),
        m if m.starts_with('a') || m.starts_with("na") || m.starts_with("n5") || m.contains("ac") => Some(Band::Five),
        _ => None,
    }
}

fn radios(r: &Reader) -> Vec<Radio> {
    for family in FAMILIES {
        let mut found = Vec::new();
        for index in 0..4 {
            let prefix = format!("{family}{index}");
            if r.nvram.get(&format!("{prefix}_ssid")).is_none() {
                continue;
            }
            let get = |name: &str| r.nvram.get(&format!("{prefix}_{name}")).map(str::trim).unwrap_or_default();
            let band = channel_of(get("channel")).map(|(band, _)| band).or_else(|| band_of_mode(get("net_mode")));
            let on = get("net_mode") != "disabled" && get("radio") != "0";
            let access_point = matches!(get("mode"), "" | "ap" | "wdsap");
            found.push(Radio { prefix, band, on, access_point });
        }
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

fn wireless_network(r: &mut Reader) {
    let radios = radios(r);
    if radios.is_empty() {
        return;
    }
    let serving: Vec<&Radio> = radios.iter().filter(|radio| radio.on && radio.access_point).collect();
    // wick runs one radio's access point: the 5 GHz one if DD-WRT used one.
    let chosen = serving.iter().find(|radio| radio.band == Some(Band::Five)).or_else(|| serving.first()).copied();
    for radio in &radios {
        if chosen.is_some_and(|c| c.prefix == radio.prefix) {
            continue;
        }
        let why = if !radio.on {
            "this radio was off in DD-WRT; nothing to bring."
        } else if !radio.access_point {
            "this radio joined another network or bridged (client, repeater or WDS mode) in DD-WRT. To use another Wi-Fi as the internet connection, set it on the Uplink page; WDS is not planned."
        } else {
            "wick runs the access point on one radio, and took the other one; a second radio's network is not built yet."
        };
        r.cover(&format!("{}_", radio.prefix));
        if radio.on && radio.access_point {
            r.leave(format!("{}_*", radio.prefix), why);
        } else {
            r.understand(&format!("{}_*", radio.prefix), why);
        }
    }
    let Some(radio) = chosen else {
        r.set("wireless-network", "on", "off", &["net_mode"]);
        return;
    };
    let p = radio.prefix.clone();
    let name = |n: &str| format!("{p}_{n}");
    r.set("wireless-network", "on", "on", &[&name("net_mode")]);
    if let Some(ssid) = r.line(&name("ssid")) {
        match Ssid::parse(ssid) {
            Ok(_) if !ssid.is_empty() => r.set("wireless-network", "name", ssid, &[&name("ssid")]),
            _ => r.leave(name("ssid"), "the network name is empty or longer than 32 bytes."),
        }
    }
    if let Some(band) = radio.band {
        match band {
            Band::Six => r.leave(name("channel"), "a 6 GHz channel: wick's access point uses 5 or 2.4 GHz."),
            band => r.set("wireless-network", "band", band.word(), &[&name("channel"), &name("net_mode")]),
        }
    }
    match r.text(&name("channel")).map(|c| (c, channel_of(c))) {
        // 0: the radio chooses its channel itself each time it starts
        // (DD-WRT's mac80211.c, read for the fact only; see the source list
        // in docs/dropin/dd-wrt.md, D3). wick's "chosen at start" is the same
        // choice, without radar channels.
        Some(("0", _)) if radio.band != Some(Band::Six) => {
            r.set("wireless-network", "channel", crate::jobs::wireless_network::CHANNEL_AUTO, &[&name("channel")]);
        }
        // A 6 GHz radio's channel was left out with its band, above.
        Some(("0", _)) => {}
        Some((_, Some((band, channel)))) if band != Band::Six => {
            r.set("wireless-network", "channel", channel.to_string(), &[&name("channel")]);
        }
        Some((_, None)) => r.leave(name("channel"), "it is neither a frequency nor a channel number."),
        _ => {}
    }
    let width = if p.starts_with("wl") && !p.starts_with("wlan") { name("nbw") } else { name("channelbw") };
    match r.text(&width) {
        Some("20") => r.set("wireless-network", "width", "20", &[&width]),
        Some("40" | "2040") => r.set("wireless-network", "width", "40", &[&width]),
        Some("80") => r.set("wireless-network", "width", "80", &[&width]),
        Some(_) => r.leave(width, "wick offers 20, 40 or 80 MHz wide channels; this width is not one of them."),
        None => {}
    }
    security(r, &p, false);
    for (dd, key) in [("closed", "hidden"), ("ap_isolate", "isolation")] {
        if let Some(on) = r.switch(&name(dd)) {
            r.set("wireless-network", key, if on { "on" } else { "off" }, &[&name(dd)]);
        }
    }
    for (dd, key) in [("bcn", "beacon_interval"), ("dtim", "dtim_period"), ("maxassoc", "most_devices")] {
        if let Some(n) = r.text(&name(dd)).filter(|v| v.chars().all(|c| c.is_ascii_digit())) {
            r.set("wireless-network", key, n, &[&name(dd)]);
        }
    }
    match r.text(&name("txpwrdbm")).map(str::parse::<u8>) {
        Some(Ok(dbm @ 1..=30)) => r.set("wireless-network", "transmit_power", dbm.to_string(), &[&name("txpwrdbm")]),
        Some(_) => r.leave(name("txpwrdbm"), "wick caps transmit power from 1 to 30 dBm; this value is outside that."),
        None => {}
    }
    if r.text(&name("txpwr")).is_some() {
        r.leave(name("txpwr"), "Broadcom builds write transmit power in milliwatts; wick sets it in dBm on the Wireless network page.");
    }
    country(r, &p);
    guest(r, &p);
}

/// The Wi-Fi's country. DD-WRT's mac80211 builds keep one for every radio,
/// as a name (`wlan0_regdomain=UNITED_STATES`), and write its two letters
/// into hostapd's file ([`countries`] says where this was read). wick takes
/// the two letters, and a new country only in a plan of its own, as the
/// Wireless network page asks.
fn country(r: &mut Reader, radio: &str) {
    let own = format!("{radio}_regdomain");
    if radio != "wlan0" && r.nvram.get(&own).is_some() {
        r.understand(&own, "DD-WRT takes every radio's country from wlan0_regdomain; this one is not used.");
    }
    if let Some(name) = r.text("wlan0_regdomain") {
        match countries::code_of(name) {
            Some(code) => r.set_on_its_own("wireless-network", "country", code, &["wlan0_regdomain"]),
            None => r.leave("wlan0_regdomain", "this name is not a country wick knows (DD-WRT also names regions, tests and bands this way); set the country's two letters on the Wireless network page."),
        }
    }
    if r.text("wl_regdomain").is_some() {
        r.leave("wl_regdomain", "a Broadcom build's country: how it is written is not described in a source read here; set the country's two letters on the Wireless network page.");
    }
}

/// A second network on the same radio (DD-WRT's "virtual interface",
/// `wlan0.1_…`): wick's guest Wi-Fi. Its name, password, security and
/// isolation come across; it goes on the air only once the guest network
/// exists (Home network: guest; Guest network: the wall), so "Guest Wi-Fi
/// on" is left for the owner.
fn guest(r: &mut Reader, radio: &str) {
    let vif = format!("{radio}.1");
    let Some(ssid) = r.line(&format!("{vif}_ssid")) else { return };
    match Ssid::parse(ssid) {
        Ok(_) if !ssid.is_empty() => r.set("wireless-network", "guest_name", ssid, &[&format!("{vif}_ssid")]),
        _ => r.leave(format!("{vif}_ssid"), "the guest network's name is empty or longer than 32 bytes."),
    }
    security(r, &vif, true);
    if let Some(on) = r.switch(&format!("{vif}_ap_isolate")) {
        r.set("wireless-network", "guest_isolation", if on { "on" } else { "off" }, &[&format!("{vif}_ap_isolate")]);
    }
    r.leave(format!("{vif} (on the air)"), "the guest Wi-Fi's name and password come across, but wick puts it on the air only once the guest network exists: make it on the Home network page (guest), turn on the wall on the Guest network page, then turn on Guest Wi-Fi.");
    for index in 2..8 {
        let more = format!("{radio}.{index}");
        if r.nvram.get(&format!("{more}_ssid")).is_some() {
            r.cover(&format!("{more}_"));
            r.leave(format!("{more}_*"), "wick has one guest network per radio; a third network is not built.");
        }
    }
}

/// The security words DD-WRT keeps for one network (`psk2`, `psk psk2`,
/// `psk2 psk3`, `wpa2` for 802.1X), from `_akm` or `_security_mode`, and the
/// newer one-switch-per-method names (`_psk2=1`).
fn security(r: &mut Reader, network: &str, guest: bool) {
    let name = |n: &str| format!("{network}_{n}");
    let mut words: BTreeSet<String> = BTreeSet::new();
    for list in [name("akm"), name("security_mode")] {
        if let Some(value) = r.line(&list) {
            words.extend(value.split_whitespace().map(str::to_ascii_lowercase));
        }
    }
    for method in ["psk", "psk2", "psk3", "sae", "wpa", "wpa2", "wpa3", "wep"] {
        if r.switch(&name(method)) == Some(true) {
            words.insert(method.to_string());
        }
    }
    for cipher in ["crypto", "ccmp", "tkip", "aes"] {
        let _ = r.get(&name(cipher));
    }
    let (security_key, password_key) = if guest { ("guest_security", "guest_password") } else { ("security", "password") };
    let from = [name("akm"), name("security_mode")];
    let from: Vec<&str> = from.iter().map(String::as_str).filter(|n| r.nvram.get(n).is_some()).collect();
    let has = |w: &str| words.contains(w);
    let personal_3 = has("psk3") || has("sae");
    let personal_2 = has("psk2") || has("psk");
    let enterprise = has("wpa") || has("wpa2") || has("wpa3") || has("802.1x");
    let choice = if words.is_empty() || has("disabled") {
        if guest {
            Some("open")
        } else {
            r.leave(name("security_mode"), "the main network was open (no password) in DD-WRT. wick's main network always has a password: set one on the Wireless network page.");
            None
        }
    } else if has("wep") {
        r.leave(
            name("security_mode"),
            "WEP can be broken in minutes and is not offered; choose WPA2 or WPA3 on the Wireless network page.",
        );
        None
    } else if enterprise && !guest {
        enterprise_server(r, network);
        Some("enterprise")
    } else if personal_3 && personal_2 {
        Some("wpa2-wpa3")
    } else if personal_3 {
        Some("wpa3")
    } else if personal_2 {
        if has("psk") && !has("psk2") {
            r.leave(
                name("security_mode"),
                "DD-WRT allowed the first WPA (TKIP), which is broken; wick offers WPA2 and WPA3, so it comes across as WPA2.",
            );
        }
        Some("wpa2")
    } else if r.get(&name("wpa_psk")).is_some_and(is_pass_phrase) {
        // A name and its password move together, or the access point would
        // send DD-WRT's name with wick's password and nobody could join
        // (docs/board NET-13).
        r.leave(
            name("security_mode"),
            "this security setting is not one wick knows (WPA2, WPA3, Enterprise); it has a pass phrase, so it comes across as WPA2 with it. Check the security on the Wireless network page.",
        );
        Some("wpa2")
    } else {
        r.leave(name("security_mode"), "this security setting is not one wick knows (WPA2, WPA3, Enterprise).");
        None
    };
    if let Some(choice) = choice {
        r.set("wireless-network", security_key, choice, &from);
    }
    if choice.is_some_and(|c| c != "open" && c != "enterprise") {
        if let Some(phrase) = r.get(&name("wpa_psk")) {
            if is_pass_phrase(phrase) {
                r.secret("wireless-network", password_key, phrase, &[&name("wpa_psk")]);
            } else {
                r.leave(name("wpa_psk"), "a Wi-Fi password here is a pass phrase of 8 to 63 plain characters; this one is not (a raw 64-digit key, say). Set it on the Wireless network page.");
            }
        }
    } else if r.get(&name("wpa_psk")).is_some() {
        r.understand(&name("wpa_psk"), "a password kept from another security setting; it is not used with this one.");
    }
}

/// A WPA pass phrase: 8 to 63 plain characters (not a raw 64-digit key).
pub(super) fn is_pass_phrase(phrase: &str) -> bool {
    (8..=63).contains(&phrase.len()) && phrase.chars().all(|c| c.is_ascii() && !c.is_ascii_control())
}

fn enterprise_server(r: &mut Reader, network: &str) {
    let name = |n: &str| format!("{network}_{n}");
    match r.text(&name("radius_ipaddr")).map(|a| (a, a.parse::<Ipv4Addr>())) {
        Some((address, Ok(_))) => r.set("wireless-network", "radius_server", address, &[&name("radius_ipaddr")]),
        Some(_) => r.leave(name("radius_ipaddr"), "it is not an IPv4 address."),
        None => {}
    }
    if let Some(port) = r.text(&name("radius_port")) {
        r.set("wireless-network", "radius_port", port, &[&name("radius_port")]);
    }
    if let Some(secret) = r.get(&name("radius_key")).filter(|s| !s.is_empty()) {
        r.secret("wireless-network", "radius_secret", secret, &[&name("radius_key")]);
    }
}

// ---- Uplink -------------------------------------------------------------

fn uplink(r: &mut Reader) {
    let Some(kind) = r.text("wan_proto") else { return };
    match kind {
        "dhcp" => {
            r.set("uplink", "way", "cable", &["wan_proto"]);
            r.set("uplink", "addressing", "automatic", &["wan_proto"]);
            mac_clone(r);
        }
        "static" => {
            r.set("uplink", "way", "cable", &["wan_proto"]);
            r.set("uplink", "addressing", "fixed", &["wan_proto"]);
            let address = r.text("wan_ipaddr").and_then(|a| a.parse::<Ipv4Addr>().ok());
            match (address, r.text("wan_netmask").and_then(prefix_of)) {
                (Some(address), Some(prefix)) => r.set("uplink", "address", format!("{address}/{prefix}"), &["wan_ipaddr", "wan_netmask"]),
                _ => r.leave(
                    "wan_ipaddr, wan_netmask",
                    "the fixed internet address or its mask cannot be read; set them on the Uplink page.",
                ),
            }
            match r.text("wan_gateway").map(|g| (g, g.parse::<Ipv4Addr>())) {
                Some((gateway, Ok(_))) => r.set("uplink", "gateway", gateway, &["wan_gateway"]),
                Some(_) => r.leave("wan_gateway", "it is not an IPv4 address."),
                None => {}
            }
            if let Some(servers) = r.nvram.get("wan_dns").map(str::trim).filter(|s| !s.is_empty() && !s.contains('\n')) {
                let servers: Vec<&str> = servers.split_whitespace().filter(|s| *s != "0.0.0.0").collect();
                if !servers.is_empty() {
                    r.set("uplink", "name_servers", servers.join(" "), &["wan_dns"]);
                }
            }
            mac_clone(r);
        }
        "pppoe" => {
            r.set("uplink", "way", "pppoe", &["wan_proto"]);
            let user = ["ppp_username", "pppoe_username"].into_iter().find_map(|n| r.text(n).map(|v| (n, v)));
            if let Some((from, user)) = user {
                r.set("uplink", "pppoe_user", user, &[from]);
            }
            let password = ["ppp_passwd", "pppoe_passwd"].into_iter().find_map(|n| r.get(n).filter(|v| !v.is_empty()).map(|v| (n, v)));
            if let Some((from, password)) = password {
                r.secret("uplink", "pppoe_password", password, &[from]);
            }
            if r.text("ppp_service").is_some() {
                r.leave("ppp_service", "a PPPoE service name: wick's PPPoE way has no such setting yet; most providers need none.");
            }
            if r.switch("mac_clone_enable") == Some(true) {
                r.leave("mac_clone_enable, def_hwaddr", "wick borrows a hardware address on a cable uplink only, not on PPPoE.");
            }
        }
        "disabled" => r.leave(
            "wan_proto",
            "DD-WRT had no internet connection of its own (it was an access point behind another router). wick's uplink is left as it is.",
        ),
        other => {
            let why = match other {
                "pptp" | "l2tp" => {
                    "PPTP and L2TP uplinks are not planned (PPTP's encryption is broken; wick does PPPoE, a cable and Wi-Fi)."
                }
                "3g" | "iphone" | "android" => "a mobile-data uplink is not planned: there is no modem to drive.",
                "heartbeat" => "Heartbeat (a provider's old login) is not planned.",
                "pppoe_dual" => "PPPoE with a second line (dual access, MLPPP) is not planned; wick's PPPoE way is one login.",
                "dhcp_auth" => "DHCP with a provider login (option 90) is not planned.",
                _ => "this uplink kind is not one wick knows (cable with DHCP or a fixed address, PPPoE, Wi-Fi).",
            };
            r.leave(format!("wan_proto ({other})"), why);
        }
    }
    if r.switch("mtu_enable") == Some(true) {
        match r.text("wan_mtu").and_then(|m| m.parse::<u32>().ok()) {
            Some(mtu) => r.set("uplink", "mtu", mtu.to_string(), &["mtu_enable", "wan_mtu"]),
            None => r.leave("wan_mtu", "it is not a number of bytes."),
        }
    } else if r.get("wan_mtu").is_some() {
        r.understand("wan_mtu", "DD-WRT chose the packet size itself (MTU automatic); so does wick.");
    }
    for name in ["wan_vlantag", "wan_vdsl", "dtag_vlan8"] {
        if r.text(name).is_some_and(|v| v != "0") {
            r.leave(name, "the provider's VLAN: DD-WRT's keys for it are not described publicly well enough to read safely. Set the VLAN on the Uplink page (Provider VLAN).");
        }
    }
}

fn mac_clone(r: &mut Reader) {
    if r.switch("mac_clone_enable") != Some(true) {
        return;
    }
    match r.text("def_hwaddr").map(Mac::parse) {
        Some(Ok(mac)) => r.set("uplink", "cable_mac", mac.to_string(), &["mac_clone_enable", "def_hwaddr"]),
        _ => r.leave("def_hwaddr", "the borrowed hardware address cannot be read."),
    }
}

// ---- Door forwarding ----------------------------------------------------

fn door_forwarding(r: &mut Reader) {
    let home = home_address(r);
    let mut doors = Vec::new();
    let mut names: BTreeSet<String> = BTreeSet::new();
    for (list, ranges) in [("forward_spec", false), ("forward_port", true)] {
        let Some(value) = r.get(list) else { continue };
        for (index, entry) in value.split_whitespace().enumerate() {
            let at = format!("{list} (entry {})", index + 1);
            match door(entry, ranges) {
                Ok(Door::Off) => r.understand(&at, "this door was switched off in DD-WRT; nothing to bring."),
                Ok(Door::Open { name, line }) => {
                    let name = unique_label(&name, &mut names, doors.len() + 1);
                    doors.push(format!("{name} {line}"));
                }
                Err(why) => r.leave(at, why),
            }
        }
    }
    if !doors.is_empty() {
        r.set("door-forwarding", "doors", doors.join("\n"), &["forward_spec", "forward_port"]);
    }
    for count in ["forwardspec_entries", "forward_entries"] {
        if r.nvram.get(count).is_some() {
            r.understand(count, "a count of the rows on DD-WRT's page; the doors themselves are read from the list.");
        }
    }
    if r.switch("dmz_enable") == Some(true) {
        match r.text("dmz_ipaddr").and_then(|v| on_home(v, home)) {
            Some(device) => r.set("door-forwarding", "dmz", device.to_string(), &["dmz_enable", "dmz_ipaddr"]),
            None => r.leave("dmz_ipaddr", "the device's address cannot be read."),
        }
    } else if r.get("dmz_ipaddr").is_some() {
        r.understand("dmz_ipaddr", "the DMZ was off in DD-WRT; nothing to bring.");
    }
    after_home(r, "door-forwarding");
}

enum Door {
    Off,
    Open { name: String, line: String },
}

/// One door from DD-WRT's lists, as wick writes it after its name
/// (`tcp 8080 10.77.0.50:80`):
///
/// - `forward_spec` (one door): `name:on:tcp:8080>192.168.1.50:80`,
///   optionally `<senders` at the end: DD-WRT passes them to iptables as
///   the source (`-s`), so they are one IPv4 address or network, and the
///   door is for them only;
/// - `forward_port` (a range): `name:on:both:6000:6010>192.168.1.50`.
///
/// A door for some senders keeps them last, as wick writes it (`… 198.51.100.0/24`);
/// senders wick cannot read leave the door out, since opening it to
/// everyone would widen it.
fn door(entry: &str, range: bool) -> Result<Door, String> {
    let (rule, senders) = match entry.split_once('<') {
        Some((rule, senders)) => (rule, Some(senders)),
        None => (entry, None),
    };
    let (outside, to) = rule.split_once('>').ok_or("it is not name:on:protocol:door>address.")?;
    let words: Vec<&str> = outside.split(':').collect();
    let (name, on, protocol, ports) = match (range, words.as_slice()) {
        (false, [name, on, protocol, door]) => (*name, *on, *protocol, (*door).to_string()),
        (true, [name, on, protocol, first, last]) if first == last => (*name, *on, *protocol, (*first).to_string()),
        (true, [name, on, protocol, first, last]) => (*name, *on, *protocol, format!("{first}-{last}")),
        _ => return Err("it is not name:on:protocol:door>address.".into()),
    };
    if on == "off" {
        return Ok(Door::Off);
    }
    let only_from = match senders.filter(|s| !s.is_empty()) {
        Some(text) => sender_network(text)?,
        None => None,
    };
    let protocol = match protocol {
        "tcp" | "udp" | "both" => protocol,
        _ => return Err(format!("\"{protocol}\" is not tcp, udp or both.")),
    };
    let ports_ok = ports.split('-').all(|p| p.parse::<u16>().is_ok_and(|n| n > 0));
    if !ports_ok {
        return Err("its door numbers cannot be read.".into());
    }
    let target = match to.split_once(':') {
        Some((address, inside)) if !range && inside.parse::<u16>().is_ok_and(|n| n > 0) => (address, Some(inside)),
        Some(_) => return Err("its inside door cannot be read.".into()),
        None => (to, None),
    };
    let address: Ipv4Addr = target.0.parse().map_err(|_| "its device address is not an IPv4 address.".to_string())?;
    let mut line = match target.1 {
        Some(inside) if inside != ports => format!("{protocol} {ports} {address}:{inside}"),
        _ => format!("{protocol} {ports} {address}"),
    };
    if let Some(senders) = only_from {
        line.push_str(&format!(" {senders}"));
    }
    Ok(Door::Open { name: name.to_string(), line })
}

/// The senders after `<`, as wick's door list writes them: `198.51.100.7`
/// or `198.51.100.0/24`; `None` for everyone (`0.0.0.0/0`). A network
/// written with host bits, an IPv6 one or a word is refused, so the door
/// is left out rather than opened to more senders than DD-WRT allowed.
pub(super) fn sender_network(text: &str) -> Result<Option<String>, String> {
    let refuse = "this door was only for some senders, written in a way that is not one IPv4 address or network like 198.51.100.0/24; it is left out rather than opened to everyone. Add it on the Door forwarding page.";
    let cidr = Cidr::parse(text).filter(|c| c.address.is_ipv4() && c.is_network()).ok_or(refuse)?;
    Ok(match cidr.prefix {
        0 => None,
        32 => Some(cidr.address.to_string()),
        _ => Some(cidr.to_string()),
    })
}

/// A short name for a door or rule (wick's labels: letters, digits, `-`,
/// `_`, at most 32), made from DD-WRT's, each used once.
pub(super) fn unique_label(wanted: &str, taken: &mut BTreeSet<String>, number: usize) -> String {
    let tidy: String =
        wanted.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).take(LABEL_MOST - 4).collect();
    let base = if Label::parse(&tidy).is_ok() && !tidy.chars().all(|c| c == '-') { tidy } else { format!("door-{number}") };
    let mut name = base.clone();
    let mut again = 2;
    while taken.contains(&name) {
        name = format!("{base}-{again}");
        again += 1;
    }
    taken.insert(name.clone());
    name
}

// ---- Traffic shaping ----------------------------------------------------

fn traffic_shaping(r: &mut Reader) {
    if r.switch("wshaper_enable") != Some(true) {
        for name in ["wshaper_downlink", "wshaper_uplink"] {
            if r.get(name).is_some() {
                r.understand(name, "QoS was off in DD-WRT; nothing to bring.");
            }
        }
        return;
    }
    for (name, key) in [("wshaper_downlink", "download_kbit"), ("wshaper_uplink", "upload_kbit")] {
        match r.text(name).map(str::parse::<u32>) {
            Some(Ok(kbit)) => r.set("traffic-shaping", key, kbit.to_string(), &["wshaper_enable", name]),
            Some(Err(_)) => r.leave(name, "it is not a speed in kbit/s."),
            None => {}
        }
    }
    if let Some(queue) = r.text("svqos_aqd") {
        let why = if queue == "cake" || queue.contains("codel") {
            "wick's traffic shaping uses CAKE where the kernel has it, else HTB with fq_codel; the way is chosen on its page."
        } else {
            "this queue is not one of wick's (CAKE, or HTB with fq_codel); the way is chosen on the Traffic shaping page."
        };
        r.understand("svqos_aqd", why);
    }
    for name in ["svqos_svcs", "svqos_ips", "svqos_macs", "svqos_devs"] {
        if r.text(name).is_some() {
            r.leave(name, "DD-WRT's priority and per-device QoS rules are not described publicly well enough to read safely; set priorities and device limits on the Traffic shaping page.");
        }
    }
}

// ---- Road map -----------------------------------------------------------

/// `static_route`: entries separated by spaces, each
/// `network:mask:next router:cost:connection`.
fn road_map(r: &mut Reader) {
    let Some(routes) = r.get("static_route") else { return };
    let mut roads = Vec::new();
    for (index, entry) in routes.split_whitespace().enumerate() {
        let at = format!("static_route (entry {})", index + 1);
        let words: Vec<&str> = entry.split(':').collect();
        let [network, mask, via, cost, _connection] = words.as_slice() else {
            r.leave(
                at,
                "it is not network:mask:next router:cost:connection (newer builds add fields whose meaning is not described publicly).",
            );
            continue;
        };
        let (Ok(network), Some(prefix), Ok(via)) = (network.parse::<Ipv4Addr>(), prefix_of(mask), via.parse::<Ipv4Addr>()) else {
            r.leave(at, "its network, mask or next router cannot be read.");
            continue;
        };
        if via.is_unspecified() {
            r.leave(at, "a road with no next router names DD-WRT's own connection (vlan2, br0), which has another name here; add it on the Road map page.");
            continue;
        }
        if u32::from(network) & !(u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0)) != 0 {
            r.leave(at, "its network has bits set after the mask.");
            continue;
        }
        let cost = cost.parse::<u32>().unwrap_or(0);
        let mut line = format!("{network}/{prefix} via {via}");
        if cost > 0 {
            line.push_str(&format!(" cost {cost}"));
        }
        roads.push(line);
    }
    if !roads.is_empty() {
        r.set("road-map", "roads", roads.join("\n"), &["static_route"]);
    }
    if r.nvram.get("static_route_name").is_some() {
        r.understand("static_route_name", "the roads' names on DD-WRT's page; wick's roads have none.");
    }
}

// ---- IPv6 ---------------------------------------------------------------

fn ipv6(r: &mut Reader) {
    let Some(on) = r.switch("ipv6_enable") else { return };
    r.set("ipv6", "enabled", if on { "on" } else { "off" }, &["ipv6_enable"]);
    if !on {
        return;
    }
    match r.text("ipv6_typ") {
        Some("ipv6pd") => r.set("ipv6", "delegated", "on", &["ipv6_typ"]),
        Some("ipv6native") | None => {}
        Some(other) => r.leave(
            format!("ipv6_typ ({other})"),
            "an IPv6 tunnel (6in4, 6rd, 6to4): designed only in wick, not built. Native IPv6 and a prefix from the provider are.",
        ),
    }
    if r.get("radvd_enable").is_some() {
        r.understand("radvd_enable", "wick's IPv6 job announces the home network's prefix itself when IPv6 is on; nothing to set.");
    }
}

// ---- Gatekeeper ---------------------------------------------------------

fn gatekeeper(r: &mut Reader) {
    match r.line("filter") {
        Some("off") => r.leave("filter", "DD-WRT's firewall (SPI) was off. An import never turns wick's gatekeeper off; it keeps strangers out once it is on (Gatekeeper page)."),
        Some(_) => r.understand("filter", "wick's gatekeeper does this; turn it on on the Gatekeeper page."),
        None => {}
    }
    if r.get("block_wan").is_some() {
        r.understand("block_wan", "wick does not answer pings from the internet unless you turn that on (Gatekeeper page).");
    }
    if let Some(on) = r.switch("log_enable") {
        r.set("gatekeeper", "log_drops", if on { "on" } else { "off" }, &["log_enable"]);
    }
}

// ---- Admin access -------------------------------------------------------

fn admin_access(r: &mut Reader) {
    for name in ["http_username", "http_passwd"] {
        if r.get(name).is_some() {
            r.leave(name, "the admin login is never imported: DD-WRT keeps only a scrambled copy (a hash), and you set wick's own password on its first start (Admin access page).");
        }
    }
    let keys = r.get("sshd_authorized_keys").unwrap_or_default();
    let keys: Vec<&str> =
        keys.lines().map(str::trim).filter(|k| k.starts_with("ssh-") || k.starts_with("ecdsa-") || k.starts_with("sk-")).collect();
    if r.switch("sshd_enable") == Some(true) {
        if !keys.is_empty() {
            r.set("admin-access", "ssh_keys", keys.join("\n"), &["sshd_authorized_keys"]);
            r.leave("sshd_enable", "the SSH keys come across; they take effect once \"Let wick keep SSH's login rules\" is on (Admin access page), which the import leaves to you.");
        }
        if let Some(on) = r.switch("sshd_passwd_auth") {
            r.set("admin-access", "ssh_passwords", if on { "on" } else { "off" }, &["sshd_passwd_auth"]);
        }
    }
    if r.switch("remote_management") == Some(true) {
        r.leave(
            "remote_management",
            "admin from the internet: wickd listens where wickd.json says (Admin access page), never turned on by an import.",
        );
    }
}

// ---- Schedules ----------------------------------------------------------

/// DD-WRT's "Schedule Reboot" at a time of day, every day, becomes a
/// timetable line that restarts the router through the System page. Other
/// days are left out: DD-WRT's day numbers are not described publicly well
/// enough to read safely.
fn schedules(r: &mut Reader) {
    if r.switch("schedule_enable") != Some(true) {
        return;
    }
    let at_time = r.line("schedule_hour_time") == Some("2");
    let hours = r.text("schedule_hours").and_then(|h| h.parse::<u8>().ok()).filter(|h| *h < 24);
    let minutes = r.text("schedule_minutes").and_then(|m| m.parse::<u8>().ok()).filter(|m| *m < 60);
    let every_day = r.line("schedule_weekdays") == Some("*");
    match (at_time, hours, minutes, every_day) {
        (true, Some(h), Some(m), true) => {
            r.set("schedules", "entries", format!("dd-wrt-restart daily {h:02}:{m:02} system reboot=on"), &["schedule_enable", "schedule_hours", "schedule_minutes", "schedule_weekdays"]);
        }
        _ => r.leave("schedule_enable", "a scheduled restart every few hours or on some days: DD-WRT's interval and day numbers are not described publicly well enough to read safely. Add it on the Schedules page (a line like: sunday-restart sun 04:00 system reboot=on)."),
    }
    let _ = r.get("schedule_time");
}

// ---- Features with no setting to bring ----------------------------------

/// DD-WRT features wick leaves out on purpose, or does without a setting:
/// left out with why when DD-WRT had them on, read with nothing to bring
/// when off.
fn features(r: &mut Reader) {
    const FEATURES: &[(&str, &str)] = &[
        ("upnp_enable", "automatic door opening (UPnP) is not planned: any device at home could open a door to itself unasked."),
        ("port_trigger", "port triggering is not planned: any device at home could take the door. Door forwarding to one named device covers it."),
        ("telnetd_enable", "Telnet sends the admin password in clear text; wick offers SSH only."),
        ("cron_enable", "commands on a timer are not planned (no free-form commands); the Schedules page changes job settings on a timetable."),
        ("cron_jobs", "commands on a timer are not planned (no free-form commands); the Schedules page changes job settings on a timetable."),
        ("rc_startup", "a shell script: wick runs none (every change is a plan of checked commands)."),
        ("rc_firewall", "a shell script: wick runs none (every change is a plan of checked commands)."),
        ("rc_shutdown", "a shell script: wick runs none (every change is a plan of checked commands)."),
        ("rc_custom", "a shell script: wick runs none (every change is a plan of checked commands)."),
        ("rc_usb", "a shell script: wick runs none (every change is a plan of checked commands)."),
        ("dnsmasq_options", "free-form dnsmasq lines would skip wick's checks and plans; the Name lookup and Address pool pages have settings for the common ones."),
        ("openvpn_enable", "OpenVPN is not planned as a way; WireGuard and Tailscale do the tunnel's job (Tunnel page)."),
        ("openvpncl_enable", "OpenVPN is not planned as a way; WireGuard and Tailscale do the tunnel's job (Tunnel page)."),
        ("pptpd_enable", "PPTP's encryption is broken; not planned."),
        ("pptpd_client_enable", "PPTP's encryption is broken; not planned."),
        ("pppoeserver_enable", "a dial-in (PPPoE) server is an internet provider's job, not planned."),
        ("samba3_enable", "file sharing belongs to a later storage package."),
        ("usb_enable", "USB drives belong to a later storage package."),
        ("nfs_enable", "file sharing belongs to a later storage package."),
        ("ftpsrv_enable", "file sharing belongs to a later storage package."),
        ("dlna_enable", "media serving belongs to a later media package."),
        ("transmission_enable", "downloading belongs to a later media package."),
        ("privoxy_enable", "a filtering web proxy cannot see inside HTTPS; blocking ads by name is the Blocklist page."),
        ("tor_enable", "anonymity proxies are not planned."),
        ("snmpd_enable", "metrics export is not planned (another listener); the JSON API and MCP serve reads."),
        ("zabbix_enable", "metrics export is not planned (another listener); the JSON API and MCP serve reads."),
        ("smartdns", "another resolver is not planned; Name lookup does the job."),
        ("dns_crypt", "DNSCrypt is not one of wick's ways; DNS over TLS is (Name lookup page)."),
        ("recursive_dns", "a recursive resolver (Unbound) is not one of wick's ways; name lookup asks the servers you list."),
        ("chilli_enable", "a captive portal (hotspot sign-in page) is not planned now; the Guest network page covers guest access."),
        ("hotss_enable", "a vendor hotspot service, not planned."),
        ("ddns_enable", "the public name: wick's providers are Duck DNS and deSEC, and DD-WRT's provider list differs; set it on the Hosting page (its token is not read)."),
    ];
    for (name, why) in FEATURES {
        match r.get(name).map(str::trim) {
            Some(v) if !v.is_empty() && v != "0" && v != "off" && v != "disabled" => r.leave(*name, *why),
            Some(_) => r.understand(name, "off in DD-WRT; nothing to bring."),
            None => {}
        }
    }
    if r.switch("ttraff_enable") == Some(true) {
        r.understand("ttraff_enable", "wick counts traffic by month on the Usage page; nothing to set.");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A DD-WRT router's settings, made up here (no real backup, no private
    /// value): a mac80211 build with two radios and a guest network.
    pub(crate) const SAMPLE: &str = "\
DD_BOARD=Netgear R7800
router_name=attic
wan_hostname=isp-name
time_zone=Europe/Berlin
daylight_time=1
ntp_enable=1
lan_ipaddr=10.77.0.1
lan_netmask=255.255.255.0
lan_proto=dhcp
lan_stp=0
lan_domain=home.example
dhcp_start=100
dhcp_num=50
dhcp_lease=1440
static_leases=02:00:00:00:00:0d=printer=10.77.0.50= 02:00:00:00:00:0e=Laptop_One=10.77.0.51=60
static_leasenum=2
wan_proto=dhcp
wan_dns=9.9.9.9 149.112.112.112
dns_redirect=1
dnssec=0
wlan0_ssid=Upstairs
wlan0_net_mode=ng-only
wlan0_channel=2437
wlan0_channelbw=20
wlan0_akm=psk2
wlan0_wpa_psk=two-four-pass-phrase
wlan0_mode=ap
wlan1_ssid=Home
wlan1_net_mode=acn-mixed
wlan1_channel=5180
wlan1_channelbw=80
wlan1_akm=psk2 psk3
wlan1_wpa_psk=sample-pass-phrase-5
wlan1_closed=0
wlan1_ap_isolate=0
wlan1_txpwrdbm=20
wlan1_regdomain=UNITED_STATES
wlan0_regdomain=GERMANY
wlan1_mode=ap
wlan1.1_ssid=Visitors
wlan1.1_akm=psk2
wlan1.1_wpa_psk=guest-pass-phrase
wlan1.1_ap_isolate=1
forward_spec=web:on:tcp:8080>10.77.0.50:80 game:on:both:3074>10.77.0.51:3074 cam:on:tcp:554>10.77.0.52:554<198.51.100.0/24 old:off:udp:9>10.77.0.50:9
forward_port=range:on:udp:6000:6010>10.77.0.51
dmz_enable=0
upnp_enable=1
wshaper_enable=1
wshaper_downlink=90000
wshaper_uplink=18000
static_route=10.20.0.0:255.255.255.0:10.77.0.5:10:br0
http_username=$1$abcdefgh$notarealhash000000000
http_passwd=$1$abcdefgh$notarealhash111111111
sshd_enable=1
sshd_passwd_auth=0
sshd_authorized_keys=ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAImadeupkeyforatest owner@laptop
rc_startup=#!/bin/sh
echo hello
pci/1/1/ccode=US
wlan0_hwaddr=02:00:00:00:00:aa
wl0_bcn=100
size: 32775 bytes (-7 left)
";

    fn sample() -> Import {
        import(&Nvram::from_text(SAMPLE).unwrap_or_default())
    }

    fn value(import: &Import, job: &str, key: &str) -> Option<String> {
        import.job(job)?.settings.iter().find(|s| s.key() == key).map(|s| s.shown())
    }

    #[test]
    fn the_basic_setup_page_comes_across_into_its_jobs() {
        let i = sample();
        assert_eq!(value(&i, "system", "hostname").as_deref(), Some("attic"));
        assert_eq!(value(&i, "system", "time_zone").as_deref(), Some("Europe/Berlin"));
        assert_eq!(value(&i, "system", "ntp").as_deref(), Some("on"));
        assert_eq!(value(&i, "home-network", "address").as_deref(), Some("10.77.0.1/24"));
        assert_eq!(value(&i, "address-pool", "first").as_deref(), Some("10.77.0.100"));
        assert_eq!(value(&i, "address-pool", "last").as_deref(), Some("10.77.0.149"));
        assert_eq!(value(&i, "address-pool", "lease_seconds").as_deref(), Some("86400"));
        assert_eq!(value(&i, "name-lookup", "servers").as_deref(), Some("9.9.9.9\n149.112.112.112"));
        assert_eq!(value(&i, "name-lookup", "local_domain").as_deref(), Some("home.example"));
        assert_eq!(value(&i, "name-lookup", "forced_dns").as_deref(), Some("on"));
        assert_eq!(value(&i, "uplink", "addressing").as_deref(), Some("automatic"));
        let order: Vec<&str> = i.jobs.iter().map(|j| j.job).collect();
        let mut sorted = order.clone();
        sorted.sort_by_key(|j| ORDER.iter().position(|o| o == j));
        assert_eq!(order, sorted, "jobs come in the order to apply them");
    }

    #[test]
    fn a_fixed_address_keeps_its_name_only_when_it_is_a_host_name() {
        let i = sample();
        assert_eq!(
            value(&i, "address-pool", "fixed").as_deref(),
            Some("02:00:00:00:00:0d 10.77.0.50 printer\n02:00:00:00:00:0e 10.77.0.51")
        );
        assert!(i.left_out.iter().any(|l| l.key == "static_leases (entry 2)" && l.why.contains("not a host name")));
        assert!(i.left_out.iter().any(|l| l.key == "static_leases (lease times)"));
    }

    #[test]
    fn the_five_gigahertz_radio_is_the_access_point_and_its_password_stays_secret() {
        let i = sample();
        assert_eq!(value(&i, "wireless-network", "name").as_deref(), Some("Home"));
        assert_eq!(value(&i, "wireless-network", "band").as_deref(), Some("5"));
        assert_eq!(value(&i, "wireless-network", "channel").as_deref(), Some("36"), "5180 MHz is channel 36");
        assert_eq!(value(&i, "wireless-network", "width").as_deref(), Some("80"));
        assert_eq!(value(&i, "wireless-network", "security").as_deref(), Some("wpa2-wpa3"));
        assert_eq!(value(&i, "wireless-network", "password").as_deref(), Some(super::super::HIDDEN));
        assert_eq!(value(&i, "wireless-network", "transmit_power").as_deref(), Some("20"));
        assert_eq!(value(&i, "wireless-network", "guest_name").as_deref(), Some("Visitors"));
        assert_eq!(value(&i, "wireless-network", "guest_password").as_deref(), Some(super::super::HIDDEN));
        assert_eq!(value(&i, "wireless-network", "guest_isolation").as_deref(), Some("on"));
        assert!(i.left_out.iter().any(|l| l.key == "wlan0_*"), "the 2.4 GHz radio is said once");
        assert!(!i.not_read.iter().any(|n| n.starts_with("wlan0_")), "and all its settings are covered by that line");
        let shown = format!("{i:?}");
        for secret in ["sample-pass-phrase-5", "guest-pass-phrase", "two-four-pass-phrase", "notarealhash"] {
            assert!(!shown.contains(secret), "no secret in an import's debug: {secret}");
        }
    }

    /// K-43: DD-WRT gives `forward_spec`'s senders to iptables as the
    /// source, so they come across as wick's "only from"; senders wick
    /// cannot read leave the door out, never open it to everyone.
    #[test]
    fn doors_come_across_with_their_senders_and_a_switched_off_one_does_not() {
        let i = sample();
        assert_eq!(
            value(&i, "door-forwarding", "doors").as_deref(),
            Some("web tcp 8080 10.77.0.50:80\ngame both 3074 10.77.0.51\ncam tcp 554 10.77.0.52 198.51.100.0/24\nrange udp 6000-6010 10.77.0.51")
        );
        assert!(i.understood.iter().any(|l| l.key == "forward_spec (entry 4)"));
        let spec = |entry: &'static str| import(&Nvram::from_pairs(&[("forward_spec", entry)]));
        assert_eq!(
            value(&spec("one:on:udp:9>10.77.0.9:9<203.0.113.7"), "door-forwarding", "doors").as_deref(),
            Some("one udp 9 10.77.0.9 203.0.113.7")
        );
        assert_eq!(value(&spec("all:on:udp:9>10.77.0.9:9<0.0.0.0/0"), "door-forwarding", "doors").as_deref(), Some("all udp 9 10.77.0.9"));
        for odd in ["a:on:udp:9>10.77.0.9:9<203.0.113.7/24", "a:on:udp:9>10.77.0.9:9<2001:db8::/32", "a:on:udp:9>10.77.0.9:9<office"] {
            let i = spec(odd);
            assert_eq!(value(&i, "door-forwarding", "doors"), None, "{odd}");
            assert!(
                i.left_out.iter().any(|l| l.key == "forward_spec (entry 1)" && l.why.contains("rather than opened to everyone")),
                "{odd}"
            );
        }
        assert!(i.left_out.iter().any(|l| l.key == "upnp_enable"));
    }

    #[test]
    fn the_admin_password_is_never_imported_and_scripts_are_left_out_with_why() {
        let i = sample();
        assert!(i.jobs.iter().flat_map(|j| &j.settings).all(|s| !s.from().iter().any(|f| f.starts_with("http_"))));
        assert!(i.left_out.iter().any(|l| l.key == "http_passwd" && l.why.contains("never imported")));
        assert!(i.left_out.iter().any(|l| l.key == "rc_startup"));
        assert_eq!(value(&i, "admin-access", "ssh_passwords").as_deref(), Some("off"));
        assert!(value(&i, "admin-access", "ssh_keys").is_some_and(|k| k.starts_with("ssh-ed25519 ")));
    }

    #[test]
    fn hardware_facts_and_unknown_names_are_listed_by_name_only() {
        let i = sample();
        for name in ["pci/1/1/ccode", "DD_BOARD"] {
            assert!(i.hardware.iter().any(|h| h == name), "{name}");
        }
        assert!(i.not_read.iter().any(|n| n == "wl0_bcn"), "a Broadcom name on a mac80211 router has no rule");
    }

    #[test]
    fn a_dhcp_range_that_runs_past_the_home_network_is_left_out_with_why() {
        let lan = |start: &'static str, count: &'static str| {
            import(&Nvram::from_pairs(&[
                ("lan_ipaddr", "192.168.50.1"),
                ("lan_netmask", "255.255.255.0"),
                ("dhcp_start", start),
                ("dhcp_num", count),
            ]))
        };
        let past = lan("200", "100");
        assert_eq!(value(&past, "address-pool", "first"), None);
        assert_eq!(value(&past, "address-pool", "last"), None);
        assert!(past.left_out.iter().any(|l| l.key == "dhcp_num" && l.why.contains("192.168.50.254")), "{:?}", past.left_out);
        let inside = lan("200", "55");
        assert_eq!(value(&inside, "address-pool", "last").as_deref(), Some("192.168.50.254"), "the last host fits");
    }

    #[test]
    fn an_unknown_security_word_with_a_pass_phrase_keeps_the_name_and_its_password_together() {
        let i = import(&Nvram::from_pairs(&[
            ("ath0_ssid", "AthNet"),
            ("ath0_security_mode", "psk2-sha256"),
            ("ath0_wpa_psk", "made-up-pass-phrase"),
        ]));
        assert_eq!(value(&i, "wireless-network", "name").as_deref(), Some("AthNet"));
        assert_eq!(value(&i, "wireless-network", "security").as_deref(), Some("wpa2"));
        assert_eq!(value(&i, "wireless-network", "password").as_deref(), Some(super::super::HIDDEN));
        assert!(i.left_out.iter().any(|l| l.key == "ath0_security_mode" && l.why.contains("WPA2")), "{:?}", i.left_out);
    }

    #[test]
    fn the_other_uplink_kinds_come_across_or_say_why_not() {
        let fixed = import(&Nvram::from_pairs(&[
            ("wan_proto", "static"),
            ("wan_ipaddr", "203.0.113.7"),
            ("wan_netmask", "255.255.255.248"),
            ("wan_gateway", "203.0.113.1"),
            ("wan_dns", "9.9.9.9"),
            ("mtu_enable", "1"),
            ("wan_mtu", "1492"),
            ("mac_clone_enable", "1"),
            ("def_hwaddr", "02:AA:BB:CC:DD:EE"),
        ]));
        assert_eq!(value(&fixed, "uplink", "address").as_deref(), Some("203.0.113.7/29"));
        assert_eq!(value(&fixed, "uplink", "gateway").as_deref(), Some("203.0.113.1"));
        assert_eq!(value(&fixed, "uplink", "name_servers").as_deref(), Some("9.9.9.9"));
        assert_eq!(value(&fixed, "uplink", "mtu").as_deref(), Some("1492"));
        assert_eq!(value(&fixed, "uplink", "cable_mac").as_deref(), Some("02:aa:bb:cc:dd:ee"));
        let pppoe =
            import(&Nvram::from_pairs(&[("wan_proto", "pppoe"), ("ppp_username", "me@isp.example"), ("ppp_passwd", "line-secret")]));
        assert_eq!(value(&pppoe, "uplink", "way").as_deref(), Some("pppoe"));
        assert_eq!(value(&pppoe, "uplink", "pppoe_user").as_deref(), Some("me@isp.example"));
        assert_eq!(value(&pppoe, "uplink", "pppoe_password").as_deref(), Some(super::super::HIDDEN));
        let pptp = import(&Nvram::from_pairs(&[("wan_proto", "pptp")]));
        assert!(pptp.job("uplink").is_none());
        assert!(pptp.left_out.iter().any(|l| l.key == "wan_proto (pptp)" && l.why.contains("not planned")));
    }

    #[test]
    fn a_broadcom_router_reads_channel_numbers_and_an_open_or_wep_network_is_never_carried_as_open() {
        let broadcom = import(&Nvram::from_pairs(&[
            ("wl0_ssid", "Cafe"),
            ("wl0_net_mode", "mixed"),
            ("wl0_channel", "6"),
            ("wl0_nbw", "40"),
            ("wl0_akm", "disabled"),
        ]));
        assert_eq!(value(&broadcom, "wireless-network", "channel").as_deref(), Some("6"));
        assert_eq!(value(&broadcom, "wireless-network", "band").as_deref(), Some("2.4"));
        assert_eq!(value(&broadcom, "wireless-network", "width").as_deref(), Some("40"));
        assert_eq!(value(&broadcom, "wireless-network", "security"), None, "an open main network is not carried");
        assert!(broadcom.left_out.iter().any(|l| l.why.contains("always has a password")));
        let wep = import(&Nvram::from_pairs(&[("wlan0_ssid", "Old"), ("wlan0_security_mode", "wep"), ("wlan0_channel", "0")]));
        assert_eq!(value(&wep, "wireless-network", "security"), None);
        assert!(wep.left_out.iter().any(|l| l.why.contains("WEP")));
        assert!(!wep.left_out.iter().any(|l| l.key == "wlan0_channel"), "{:?}", wep.left_out);
    }

    /// DD-WRT's `<radio>_channel` at 0 has the radio choose its channel
    /// when it starts: the wireless network job's "chosen at start".
    #[test]
    fn a_channel_dd_wrt_chose_at_start_comes_across_as_chosen_at_start() {
        let auto = import(&Nvram::from_pairs(&[("wlan0_ssid", "Home"), ("wlan0_net_mode", "mixed"), ("wlan0_channel", "0")]));
        assert_eq!(value(&auto, "wireless-network", "channel").as_deref(), Some(crate::jobs::wireless_network::CHANNEL_AUTO));
        assert!(!auto.left_out.iter().any(|l| l.key == "wlan0_channel"), "{:?}", auto.left_out);
    }

    #[test]
    fn a_name_read_twice_is_left_out_not_guessed() {
        let text = "wan_proto=dhcp\nrc_startup=#!/bin/sh\nwan_proto=static\n";
        let i = import(&Nvram::from_text(text).unwrap_or_default());
        assert!(i.job("uplink").is_none());
        assert!(i.left_out.iter().any(|l| l.key == "wan_proto" && l.why.contains("appears twice")));
    }

    #[test]
    fn a_daily_scheduled_restart_comes_across_and_other_days_do_not() {
        let daily = import(&Nvram::from_pairs(&[
            ("schedule_enable", "1"),
            ("schedule_hour_time", "2"),
            ("schedule_hours", "4"),
            ("schedule_minutes", "30"),
            ("schedule_weekdays", "*"),
        ]));
        assert_eq!(value(&daily, "schedules", "entries").as_deref(), Some("dd-wrt-restart daily 04:30 system reboot=on"));
        let tuesday = import(&Nvram::from_pairs(&[("schedule_enable", "1"), ("schedule_hour_time", "2"), ("schedule_weekdays", "02")]));
        assert!(tuesday.job("schedules").is_none());
        assert!(tuesday.left_out.iter().any(|l| l.key == "schedule_enable"));
    }

    /// K-43: the country DD-WRT keeps by name for every radio comes across
    /// as two letters, to change on its own; a name that is no country is
    /// left out with why.
    #[test]
    fn the_wifi_country_comes_across_as_two_letters_to_change_on_its_own() {
        let i = sample();
        assert_eq!(value(&i, "wireless-network", "country").as_deref(), Some("DE"));
        let wifi = i.job("wireless-network").map(|j| j.settings.clone()).unwrap_or_default();
        assert!(wifi.iter().any(|s| s.key() == "country" && s.is_on_its_own()), "a new country is a plan of its own");
        assert!(i.understood.iter().any(|l| l.key == "wlan1_regdomain"), "only wlan0's is DD-WRT's country");
        let region = import(&Nvram::from_pairs(&[("wlan0_ssid", "Home"), ("wlan0_akm", "psk2"), ("wlan0_regdomain", "EUROPE")]));
        assert_eq!(value(&region, "wireless-network", "country"), None);
        assert!(region.left_out.iter().any(|l| l.key == "wlan0_regdomain"));
    }

    /// NET-25: a pool inside DD-WRT's own LAN is right for that LAN; it is
    /// checked against it, and its plan comes after the Home network's.
    #[test]
    fn a_pool_is_checked_against_dd_wrts_home_network_and_comes_after_its_plan() {
        let lan = |start: &'static str| {
            import(&Nvram::from_pairs(&[
                ("lan_ipaddr", "192.168.50.1"),
                ("lan_netmask", "255.255.255.0"),
                ("dhcp_start", start),
                ("dhcp_num", "50"),
            ]))
        };
        let i = lan("100");
        assert_eq!(value(&i, "address-pool", "first").as_deref(), Some("192.168.50.100"));
        let after = i.job("address-pool").and_then(|j| j.after.clone());
        assert!(after.is_some_and(|a| a.job == "home-network" && a.why.contains("192.168.50.1/24")), "{:?}", i.job("address-pool"));
        let before = lan("192.168.49.5");
        assert_eq!(value(&before, "address-pool", "first"), None);
        assert!(before.left_out.iter().any(|l| l.key == "dhcp_start" && l.why.contains("192.168.50.1")), "{:?}", before.left_out);
        let door = import(&Nvram::from_pairs(&[
            ("lan_ipaddr", "192.168.50.1"),
            ("lan_netmask", "255.255.255.0"),
            ("forward_spec", "cam:on:tcp:554>192.168.50.52:554"),
        ]));
        assert!(
            door.job("door-forwarding").and_then(|j| j.after.as_ref()).is_some_and(|a| a.job == "home-network"),
            "doors name DD-WRT's addresses too"
        );
        let over_router = lan("1");
        assert!(over_router.left_out.iter().any(|l| l.why.contains("router's own address")), "{:?}", over_router.left_out);
    }

    /// NET-25 on this router's forms (home network 10.77.0.1/24): the pool
    /// waits for the Home network plan with why, and names no wrong network.
    #[test]
    fn on_this_routers_forms_the_pool_waits_for_the_home_network_plan() {
        let concepts = looked_concepts();
        let i = import(&Nvram::from_pairs(&[
            ("lan_ipaddr", "192.168.50.1"),
            ("lan_netmask", "255.255.255.0"),
            ("dhcp_start", "100"),
            ("dhcp_num", "50"),
        ]));
        let mut changed = BTreeSet::new();
        let fits: Vec<(&str, super::super::Fit)> = i
            .jobs
            .iter()
            .filter_map(|job| Some((job.job, job.fit_after(&concepts.iter().find(|c| c.about().id == job.job)?.fields(), &mut changed))))
            .collect();
        let pool = fits.iter().find(|(job, _)| *job == "address-pool").map(|(_, fit)| fit.clone()).unwrap_or_default();
        assert!(pool.typed.is_empty(), "nothing proposed for the pool yet");
        assert!(pool.refused.iter().any(|l| l.why.starts_with("ready after the Home network plan")), "{pool:?}");
        assert!(!pool.refused.iter().any(|l| l.why.contains("10.77.0.1")));
        let same_lan = import(&Nvram::from_pairs(&[
            ("lan_ipaddr", "10.77.0.1"),
            ("lan_netmask", "255.255.255.0"),
            ("dhcp_start", "100"),
            ("dhcp_num", "50"),
        ]));
        let mut changed = BTreeSet::new();
        let typed: Vec<String> = same_lan
            .jobs
            .iter()
            .filter_map(|job| Some(job.fit_after(&concepts.iter().find(|c| c.about().id == job.job)?.fields(), &mut changed)))
            .flat_map(|fit| fit.typed.into_iter().map(|(key, _)| key))
            .collect();
        assert!(typed.contains(&"first".to_string()), "the same home network: the pool is proposed now ({typed:?})");
    }

    /// The jobs as the registry builds them, looked at on the simulated board.
    pub(crate) fn looked_concepts() -> Vec<crate::concept::Concept> {
        use crate::machine::Machine;
        let machine = crate::simulated::Simulated::new();
        let mut concepts = crate::registry::built();
        for concept in &mut concepts {
            concept.probe(&|thing| machine.has(thing));
            concept.adopt(&mut |way, look| machine.look(way, look));
            concept.look(&mut |way, look| machine.look(way, look));
        }
        concepts
    }

    /// Every key the importer writes is a field on its job's form, as the
    /// registry builds the job and the simulated board shows it (a way's
    /// own fields appear after a look). So no job's code is imported: the
    /// form is the contract (A23, A33).
    #[test]
    fn every_setting_the_importer_writes_is_a_field_on_its_jobs_form() {
        let concepts = looked_concepts();
        let more = [
            ("wan_proto", "static"),
            ("wan_ipaddr", "203.0.113.7"),
            ("wan_netmask", "255.255.255.0"),
            ("wan_gateway", "203.0.113.1"),
            ("mac_clone_enable", "1"),
            ("def_hwaddr", "02:00:00:00:00:01"),
            ("mtu_enable", "1"),
            ("wan_mtu", "1492"),
            ("dmz_enable", "1"),
            ("dmz_ipaddr", "50"),
            ("ipv6_enable", "1"),
            ("ipv6_typ", "ipv6pd"),
            ("log_enable", "1"),
            ("syslogd_enable", "1"),
            ("syslogd_rem_ip", "10.77.0.9"),
            ("schedule_enable", "1"),
            ("schedule_hour_time", "2"),
            ("schedule_hours", "4"),
            ("schedule_minutes", "0"),
            ("schedule_weekdays", "*"),
            ("wlan0_ssid", "Office"),
            ("wlan0_akm", "wpa2"),
            ("wlan0_radius_ipaddr", "10.77.0.8"),
            ("wlan0_radius_port", "1812"),
            ("wlan0_radius_key", "made-up"),
            ("wlan0_bcn", "100"),
            ("wlan0_dtim", "2"),
            ("wlan0_maxassoc", "64"),
        ];
        let pppoe = [("wan_proto", "pppoe"), ("ppp_username", "me"), ("ppp_passwd", "made-up")];
        let imports = [sample(), import(&Nvram::from_pairs(&more)), import(&Nvram::from_pairs(&pppoe))];
        let mut seen = 0;
        for import in &imports {
            for job in &import.jobs {
                let concept = concepts.iter().find(|c| c.about().id == job.job).unwrap_or_else(|| panic!("{} is a built job", job.job));
                let fields = concept.fields();
                for setting in &job.settings {
                    assert!(fields.iter().any(|f| f.key == setting.key()), "{} has a field {}", job.job, setting.key());
                    seen += 1;
                }
            }
        }
        assert!(seen >= 50, "the samples cover most of the table: {seen}");
    }

    #[test]
    fn channels_frequencies_and_masks_read_as_wick_writes_them() {
        assert_eq!(channel_of("2412"), Some((Band::Two, 1)));
        assert_eq!(channel_of("2484"), Some((Band::Two, 14)));
        assert_eq!(channel_of("5745"), Some((Band::Five, 149)));
        assert_eq!(channel_of("36"), Some((Band::Five, 36)));
        assert_eq!(channel_of("0"), None);
        assert_eq!(prefix_of("255.255.255.0"), Some(24));
        assert_eq!(prefix_of("255.255.0.255"), None, "ones must come first");
        assert_eq!(prefix_of("0.0.0.0"), None);
        assert_eq!(on_home("100", Some(Ipv4Addr::new(192, 168, 1, 1))), Some(Ipv4Addr::new(192, 168, 1, 100)));
        assert_eq!(on_home("192.168.1.100", None), Some(Ipv4Addr::new(192, 168, 1, 100)), "newer builds write the whole address");
        let mut taken = BTreeSet::new();
        assert_eq!(unique_label("web server!", &mut taken, 1), "web-server-");
        assert_eq!(unique_label("web server!", &mut taken, 2), "web-server--2");
        assert_eq!(unique_label("!!!", &mut taken, 3), "door-3");
    }
}
