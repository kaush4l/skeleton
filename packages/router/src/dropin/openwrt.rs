//! What OpenWrt's settings mean in wick (features 12.9, F-61): for each
//! section and option the importer knows, the wick job and the field on
//! its form, or why it is left out. The same [`Import`] as DD-WRT's, so
//! the same pages and plans carry it: nothing is applied unseen.
//!
//! The text is what `uci export` prints ([`uci`] reads it). This first
//! part reads the settings most homes change: the router's name and time
//! zone, the home network's address, the address pool and its fixed
//! addresses, the internet connection (DHCP, a fixed address or PPPoE),
//! the Wi-Fi access point on the home network, and doors (port forwards).
//! Every other option is listed by name, never by value.
//!
//! Each option's meaning is from OpenWrt's own code, read for the facts
//! only, nothing copied: `docs/dropin/openwrt.md` names the file for each.
//! The rules of the DD-WRT importer hold here too: a list replaces wick's,
//! a value that could mean two things is left out, a password is a
//! secret, and the admin login is never read.

use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

use super::dd_wrt::{is_pass_phrase, is_zone_name, prefix_of, sender_network, unique_label, ORDER};
use super::uci::{self, Section, Uci};
use super::{After, Import, JobImport, LeftOut, Setting};
use crate::net::{is_host_name, Cidr, HostName, Mac, Ssid};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// OpenWrt's pool when `start` and `limit` are not written: from the 100th
/// address, 150 addresses, for 12 hours (dnsmasq's start script).
const POOL_START: u32 = 100;
const POOL_LIMIT: u32 = 150;
const POOL_LEASE: &str = "12h";

/// Read OpenWrt's settings (`uci export`) into wick jobs' settings.
pub fn import(text: &str) -> Import {
    let uci = uci::parse(text);
    let mut out = Out::new(&uci);
    system(&mut out);
    let home = home_network(&mut out);
    address_pool(&mut out, home);
    wireless(&mut out);
    uplink(&mut out);
    doors(&mut out);
    after_home(&mut out, "door-forwarding", home);
    out.finish()
}

/// What is being read, and what has come of it so far.
struct Out<'a> {
    uci: &'a Uci,
    jobs: BTreeMap<&'static str, Vec<Setting>>,
    after: BTreeMap<&'static str, After>,
    used: BTreeSet<String>,
    left_out: Vec<LeftOut>,
    understood: Vec<LeftOut>,
}

impl<'a> Out<'a> {
    fn new(uci: &'a Uci) -> Out<'a> {
        Out { uci, jobs: BTreeMap::new(), after: BTreeMap::new(), used: BTreeSet::new(), left_out: Vec::new(), understood: Vec::new() }
    }

    /// The value of `option`, trimmed and marked as read.
    fn take<'s>(&mut self, section: &'s Section, option: &str) -> Option<&'s str> {
        let value = section.get(option)?.trim();
        self.used.insert(section.name_of(option));
        Some(value)
    }

    fn set(&mut self, job: &'static str, key: &'static str, value: impl Into<String>, from: &[String]) {
        self.jobs.entry(job).or_default().push(Setting::plain(key, value, from));
    }

    fn push(&mut self, job: &'static str, setting: Setting) {
        self.jobs.entry(job).or_default().push(setting);
    }

    fn leave(&mut self, name: impl Into<String>, why: impl Into<String>) {
        let name = name.into();
        self.used.insert(name.clone());
        self.left_out.push(LeftOut::new(name, why));
    }

    fn understand(&mut self, name: String, why: &str) {
        self.used.insert(name.clone());
        self.understood.push(LeftOut::new(name, why));
    }

    /// Mark every option of a section as read (a section left out whole is
    /// said once, not once per option).
    fn cover(&mut self, section: &Section) {
        self.used.extend(section.options().map(|o| section.name_of(o)));
    }

    fn finish(self) -> Import {
        let mut hardware = Vec::new();
        let mut not_read = Vec::new();
        for section in &self.uci.sections {
            for name in section.options().map(|o| (o, section.name_of(o))).filter(|(_, n)| !self.used.contains(n)) {
                let describes_hardware = matches!(name.0, "macaddr" | "path" | "phy" | "type" | "ports") && section.kind != "interface";
                if describes_hardware {
                    hardware.push(name.1);
                } else {
                    not_read.push(name.1);
                }
            }
        }
        let jobs = ORDER
            .iter()
            .filter_map(|job| {
                let settings = self.jobs.get(job).filter(|s| !s.is_empty())?.clone();
                Some(JobImport { job, settings, after: self.after.get(job).cloned() })
            })
            .collect();
        let notes = self.uci.notes.clone();
        Import { jobs, left_out: self.left_out, understood: self.understood, hardware, not_read, notes }
    }
}

// ---- System -------------------------------------------------------------

fn system(out: &mut Out) {
    let Some(system) = out.uci.of_kind("system").next() else { return };
    if let Some(name) = out.take(system, "hostname") {
        if is_host_name(name) {
            out.set("system", "hostname", name.to_ascii_lowercase(), &[system.name_of("hostname")]);
        } else {
            out.leave(
                system.name_of("hostname"),
                "a router's name here is letters, digits and - only (a host name, RFC 1123); choose one on the System page.",
            );
        }
    }
    // LuCI writes a zone's name with spaces where the zone database has `_`.
    match out.take(system, "zonename").map(|z| z.replace(' ', "_")) {
        Some(zone) if is_zone_name(&zone) => out.set("system", "time_zone", zone, &[system.name_of("zonename")]),
        Some(_) => out.leave(
            system.name_of("zonename"),
            "it is not a time zone's place name like Europe/Berlin; choose the place on the System page.",
        ),
        None => {}
    }
    if out.take(system, "timezone").is_some() {
        out.understand(system.name_of("timezone"), "the clock rule OpenWrt makes from the zone's name; wick reads the name (zonename).");
    }
}

// ---- Home network -------------------------------------------------------

/// The home network's address (`network.lan`, a fixed address), if read.
fn home_network(out: &mut Out) -> Option<Cidr> {
    let lan = out.uci.named("interface", "lan")?;
    if out.take(lan, "proto") != Some("static") {
        out.leave(lan.name_of("proto"), "the home network does not have a fixed address in OpenWrt (it was a client of another router); wick's home network is the router's own, so set it on the Home network page.");
        return None;
    }
    let mask = out.take(lan, "netmask").map(prefix_of);
    out.used.insert(lan.name_of("ipaddr"));
    let addresses: Vec<&str> = lan.list("ipaddr").iter().map(|a| a.trim()).collect();
    let first = addresses.first().and_then(|a| match (a.split_once('/'), mask) {
        (Some(_), _) => Cidr::parse(a),
        (None, Some(Some(prefix))) => Cidr::parse(&format!("{a}/{prefix}")),
        (None, _) => None,
    });
    let Some(home) = first.filter(|c| c.address.is_ipv4() && (8..=30).contains(&c.prefix)) else {
        out.leave(lan.name_of("ipaddr"), "it is not an IPv4 address with its network's size (192.168.1.1/24, or an address and a netmask), so the home network is left as it is.");
        return None;
    };
    out.set("home-network", "address", home.to_string(), &[lan.name_of("ipaddr")]);
    if addresses.len() > 1 {
        out.leave(
            lan.name_of("ipaddr"),
            "the home network had more than one address; the first comes across, a second address is not built.",
        );
    }
    Some(home)
}

// ---- Address pool -------------------------------------------------------

fn address_pool(out: &mut Out, home: Option<Cidr>) {
    let lan_pool = out.uci.of_kind("dhcp").find(|s| s.get("interface") == Some("lan"));
    if let Some(dhcp) = lan_pool {
        out.used.insert(dhcp.name_of("interface"));
        if out.take(dhcp, "ignore") == Some("1") {
            out.cover(dhcp);
            out.leave(
                dhcp.name_of("ignore"),
                "OpenWrt's DHCP server was off on the home network. wick's address pool has no off switch; its range is left as it is.",
            );
        } else {
            pool_range(out, dhcp, home);
        }
    }
    let mut fixed = Vec::new();
    for host in out.uci.of_kind("host") {
        if let Some(line) = fixed_address(out, host) {
            fixed.push(line);
        }
    }
    if !fixed.is_empty() {
        out.set("address-pool", "fixed", fixed.join("\n"), &["dhcp.@host".to_string()]);
    }
    after_home(out, "address-pool", home);
}

/// `start` is a count from the network's address, `limit` how many: the
/// range OpenWrt's `ipcalc.sh` makes from them, which moves a start or an
/// end outside the network's hosts back inside. A range it would move is
/// left out with why, never moved here.
fn pool_range(out: &mut Out, dhcp: &Section, home: Option<Cidr>) {
    let names = [dhcp.name_of("start"), dhcp.name_of("limit")];
    let start = out.take(dhcp, "start").map_or(Some(POOL_START), |s| s.parse().ok());
    let limit = out.take(dhcp, "limit").map_or(Some(POOL_LIMIT), |l| l.parse().ok());
    let (Some(home), Some(bounds)) = (home, home.and_then(|h| h.ipv4_bounds())) else {
        out.leave(names.join(", "), "the home network's address was not read, so the range it lends in is not known.");
        return;
    };
    let (Some(start), Some(limit)) = (start, limit.filter(|l| *l > 0)) else {
        out.leave(names.join(", "), "start and limit are counts of addresses; one of them is not.");
        return;
    };
    let (network, broadcast) = bounds;
    let router = match home.address {
        std::net::IpAddr::V4(a) => u32::from(a),
        std::net::IpAddr::V6(_) => network,
    };
    let first = network.checked_add(start);
    let last = first.and_then(|f| f.checked_add(limit - 1));
    match (first, last) {
        (Some(first), Some(last)) if first > network && last < broadcast && !(first..=last).contains(&router) => {
            out.set("address-pool", "first", Ipv4Addr::from(first).to_string(), &names);
            out.set("address-pool", "last", Ipv4Addr::from(last).to_string(), &names);
        }
        _ => out.leave(names.join(", "), format!("start {start} and limit {limit} do not fit inside the home network {home} beside the router's own address, so OpenWrt itself moved the range; set it on the Address pool page.")),
    }
    let lease = out.take(dhcp, "leasetime").unwrap_or(POOL_LEASE);
    match seconds_of(lease) {
        Some(seconds) => out.set("address-pool", "lease_seconds", seconds.to_string(), &[dhcp.name_of("leasetime")]),
        None => out.leave(
            dhcp.name_of("leasetime"),
            "it is not a time like 12h, 30m or 3600 (infinite is not offered here); set the lease on the Address pool page.",
        ),
    }
}

/// `12h`, `30m`, `2d`, `1w`, `3600` (seconds) as seconds, as dnsmasq reads
/// a lease time.
fn seconds_of(time: &str) -> Option<u32> {
    let (number, unit) = match time.char_indices().last()? {
        (at, c) if c.is_ascii_alphabetic() => (&time[..at], c.to_ascii_lowercase()),
        _ => (time, 's'),
    };
    let scale = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3_600,
        'd' => 86_400,
        'w' => 604_800,
        _ => return None,
    };
    number.parse::<u32>().ok().filter(|n| *n > 0)?.checked_mul(scale)
}

/// A `host` section: one MAC address, an IPv4 address and, if it is a host
/// name, its name, as the pool's fixed-address list writes it.
fn fixed_address(out: &mut Out, host: &Section) -> Option<String> {
    let (mac, ip, name) = (out.take(host, "mac"), out.take(host, "ip"), out.take(host, "name"));
    let at = format!("dhcp.{}", host.id);
    let (Some(Ok(mac)), Some(Ok(ip))) = (mac.filter(|m| !m.contains(' ')).map(Mac::parse), ip.map(str::parse::<Ipv4Addr>)) else {
        out.leave(
            at,
            "a fixed address here is one MAC address and one IPv4 address; this one has another shape (several MACs, a DUID, no address).",
        );
        return None;
    };
    match name.map(HostName::parse) {
        Some(Ok(name)) => Some(format!("{mac} {ip} {name}")),
        Some(Err(_)) => {
            out.leave(at, "its name is not a host name (letters, digits and -), so the address comes across without it.");
            Some(format!("{mac} {ip}"))
        }
        None => Some(format!("{mac} {ip}")),
    }
}

// ---- Wireless network ---------------------------------------------------

/// The band of a radio: `band` (2g, 5g, 6g), or `hwmode` in older files.
fn band_of(device: &Section) -> Option<&'static str> {
    match (device.get("band"), device.get("hwmode")) {
        (Some("2g"), _) | (None, Some("11b" | "11g")) => Some("2.4"),
        (Some("5g"), _) | (None, Some("11a")) => Some("5"),
        (Some(other), _) => Some(if other == "6g" { "6" } else { "other" }),
        (None, _) => None,
    }
}

/// The access points on the home network: `mode` ap (or none written),
/// not turned off, on a radio that is not turned off.
fn serving(uci: &Uci) -> Vec<(&Section, &Section)> {
    let on = |s: &Section| s.get("disabled") != Some("1");
    uci.of_kind("wifi-iface")
        .filter(|i| {
            on(i)
                && matches!(i.get("mode"), None | Some("ap"))
                && i.list("network").iter().any(|n| n.split_whitespace().any(|n| n == "lan"))
        })
        .filter_map(|i| Some((i, uci.of_kind("wifi-device").find(|d| Some(d.id.as_str()) == i.get("device") && on(d))?)))
        .collect()
}

fn wireless(out: &mut Out) {
    let serving = serving(out.uci);
    // wick runs one radio's access point: the 5 GHz one if OpenWrt had one.
    let chosen = serving.iter().find(|(_, d)| band_of(d) == Some("5")).or(serving.first()).copied();
    for iface in out.uci.of_kind("wifi-iface").filter(|i| chosen.is_none_or(|(c, _)| c.id != i.id)) {
        out.cover(iface);
        let why = if serving.iter().any(|(s, _)| s.id == iface.id) {
            "wick runs the access point on one radio and took another network; a second network is not built yet."
        } else {
            "this network was off, joined another network, or was not on the home network (a guest network is made on wick's Home network page)."
        };
        out.leave(format!("wireless.{}", iface.id), why);
    }
    let Some((iface, device)) = chosen else { return };
    out.set("wireless-network", "on", "on", &[iface.name_of("disabled")]);
    match out.take(iface, "ssid") {
        Some(ssid) if !ssid.is_empty() && Ssid::parse(ssid).is_ok() => out.set("wireless-network", "name", ssid, &[iface.name_of("ssid")]),
        Some(_) => out.leave(iface.name_of("ssid"), "the network name is empty or longer than 32 bytes."),
        None => {}
    }
    radio(out, device);
    access_point_security(out, iface);
    for (option, key) in [("hidden", "hidden"), ("isolate", "isolation")] {
        if let Some(on) = out.take(iface, option) {
            out.set("wireless-network", key, if on == "1" { "on" } else { "off" }, &[iface.name_of(option)]);
        }
    }
}

/// The radio's band, channel, width and country.
fn radio(out: &mut Out, device: &Section) {
    out.used.extend(["band", "hwmode"].map(|o| device.name_of(o)));
    let band = band_of(device);
    match band {
        Some(band @ ("2.4" | "5")) => out.set("wireless-network", "band", band, &[device.name_of("band")]),
        Some(_) => out.leave(device.name_of("band"), "a 6 or 60 GHz radio: wick's access point uses 5 or 2.4 GHz."),
        None => {}
    }
    match out.take(device, "channel") {
        // hostapd chooses at start [O5]: wick's "chosen at start", without radar channels.
        Some("auto") if matches!(band, None | Some("2.4" | "5")) => {
            out.set("wireless-network", "channel", crate::jobs::wireless_network::CHANNEL_AUTO, &[device.name_of("channel")]);
        }
        Some("auto") => out.leave(device.name_of("channel"), "the radio's band does not come across, so neither does its channel."),
        Some(channel) if channel.parse::<u8>().is_ok_and(|c| c > 0) => {
            out.set("wireless-network", "channel", channel, &[device.name_of("channel")])
        }
        Some(_) => out.leave(device.name_of("channel"), "it is neither a channel number nor auto."),
        None => {}
    }
    let width = out.take(device, "htmode").map(|m| m.trim_start_matches(|c: char| c.is_ascii_alphabetic()).trim_end_matches(['+', '-']));
    match width {
        Some(w @ ("20" | "40" | "80")) => out.set("wireless-network", "width", w, &[device.name_of("htmode")]),
        Some(_) => out.leave(device.name_of("htmode"), "wick offers 20, 40 or 80 MHz wide channels; this width is not one of them."),
        None => {}
    }
    match out.take(device, "country") {
        Some(code) if code.len() == 2 && code.bytes().all(|b| b.is_ascii_alphabetic()) => {
            out.push("wireless-network", Setting::plain("country", code.to_ascii_uppercase(), &[device.name_of("country")]).on_its_own())
        }
        Some(_) => out.leave(device.name_of("country"), "it is not a country's two letters; set the country on the Wireless network page."),
        None => {}
    }
}

/// `encryption` is a method and, after `+`, a cipher (`psk2+ccmp`), as
/// OpenWrt's Wi-Fi scripts read it; `key` is the pass phrase.
fn access_point_security(out: &mut Out, iface: &Section) {
    let at = iface.name_of("encryption");
    let method = out.take(iface, "encryption").unwrap_or("none").split('+').next().unwrap_or_default();
    let choice = match method {
        "psk2" => Some("wpa2"),
        "psk" | "psk-mixed" => {
            out.leave(
                at.clone(),
                "OpenWrt allowed the first WPA (TKIP), which is broken; wick offers WPA2 and WPA3, so it comes across as WPA2.",
            );
            Some("wpa2")
        }
        "sae" | "psk3" => Some("wpa3"),
        "sae-mixed" | "psk3-mixed" => Some("wpa2-wpa3"),
        "none" | "owe" => {
            out.leave(at.clone(), "the network was open (no password) in OpenWrt. wick's main network always has a password: set one on the Wireless network page.");
            None
        }
        m if m.starts_with("wep") => {
            out.leave(at.clone(), "WEP can be broken in minutes and is not offered; choose WPA2 or WPA3 on the Wireless network page.");
            None
        }
        _ => {
            out.leave(at.clone(), "Enterprise (802.1X) or another method: its server settings are not read from OpenWrt yet; set the security on the Wireless network page.");
            None
        }
    };
    let Some(choice) = choice else { return };
    out.set("wireless-network", "security", choice, &[at]);
    match out.take(iface, "key") {
        Some(phrase) if is_pass_phrase(phrase) => out.push("wireless-network", Setting::secret("password", phrase, &[iface.name_of("key")])),
        Some(_) => out.leave(iface.name_of("key"), "a Wi-Fi password here is a pass phrase of 8 to 63 plain characters; this one is not (a raw 64-digit key, say). Set it on the Wireless network page."),
        None => {}
    }
}

// ---- Uplink -------------------------------------------------------------

fn uplink(out: &mut Out) {
    let Some(wan) = out.uci.named("interface", "wan") else { return };
    match out.take(wan, "proto") {
        Some("dhcp") => {
            out.set("uplink", "way", "cable", &[wan.name_of("proto")]);
            out.set("uplink", "addressing", "automatic", &[wan.name_of("proto")]);
        }
        Some("static") => {
            out.set("uplink", "way", "cable", &[wan.name_of("proto")]);
            out.set("uplink", "addressing", "fixed", &[wan.name_of("proto")]);
            out.used.insert(wan.name_of("ipaddr"));
            let prefix = out.take(wan, "netmask").and_then(prefix_of);
            let address =
                wan.get("ipaddr").and_then(|a| if a.contains('/') { Cidr::parse(a) } else { Cidr::parse(&format!("{a}/{}", prefix?)) });
            match address.filter(|c| c.address.is_ipv4()) {
                Some(address) => out.set("uplink", "address", address.to_string(), &[wan.name_of("ipaddr")]),
                None => {
                    out.leave(wan.name_of("ipaddr"), "the fixed internet address or its size cannot be read; set them on the Uplink page.")
                }
            }
            match out.take(wan, "gateway").map(|g| (g, g.parse::<Ipv4Addr>())) {
                Some((gateway, Ok(_))) => out.set("uplink", "gateway", gateway, &[wan.name_of("gateway")]),
                Some(_) => out.leave(wan.name_of("gateway"), "it is not an IPv4 address."),
                None => {}
            }
        }
        Some("pppoe") => {
            out.set("uplink", "way", "pppoe", &[wan.name_of("proto")]);
            if let Some(user) = out.take(wan, "username").filter(|u| !u.is_empty()) {
                out.set("uplink", "pppoe_user", user, &[wan.name_of("username")]);
            }
            if let Some(password) = out.take(wan, "password").filter(|p| !p.is_empty()) {
                out.push("uplink", Setting::secret("pppoe_password", password, &[wan.name_of("password")]));
            }
        }
        Some(other) => out.leave(
            wan.name_of("proto"),
            format!("a {other} internet connection is not one wick plans (it does DHCP, a fixed address, PPPoE and Wi-Fi)."),
        ),
        None => {}
    }
}

// ---- Doors --------------------------------------------------------------

/// Options that limit a door in ways wick's doors do not: such a door is
/// left out rather than opened wider.
const DOOR_LIMITS: &[&str] =
    &["src_dip", "src_mac", "src_port", "ipset", "start_time", "stop_time", "weekdays", "start_date", "stop_date", "limit"];

fn doors(out: &mut Out) {
    let mut lines = Vec::new();
    let mut taken = BTreeSet::new();
    for redirect in out.uci.of_kind("redirect") {
        out.cover(redirect);
        let at = format!("firewall.{}", redirect.id);
        if redirect.get("enabled") == Some("0") {
            out.understand(at, "this door was switched off in OpenWrt; nothing to bring.");
            continue;
        }
        match door(redirect) {
            Ok(line) => {
                let name = unique_label(redirect.get("name").unwrap_or_default(), &mut taken, lines.len() + 1);
                lines.push(format!("{name} {line}"));
            }
            Err(why) => out.leave(at, why),
        }
    }
    if !lines.is_empty() {
        out.set("door-forwarding", "doors", lines.join("\n"), &["firewall.@redirect".to_string()]);
    }
}

/// The pool and the doors name addresses on OpenWrt's home network: they
/// come after the Home network plan (as DD-WRT's do, docs/board NET-25).
fn after_home(out: &mut Out, job: &'static str, home: Option<Cidr>) {
    if let (true, Some(home)) = (out.jobs.contains_key(job), home) {
        out.after.insert(job, After { job: "home-network", why: super::after_home_network("OpenWrt", &home.to_string()) });
    }
}

/// One `redirect` as wick writes a door after its name:
/// `tcp 8080 192.168.1.50:80 198.51.100.0/24`.
fn door(redirect: &Section) -> Result<String, String> {
    let get = |option: &str| redirect.get(option).map(str::trim);
    if !matches!(get("target"), None | Some("DNAT" | "dnat")) || get("src") != Some("wan") {
        return Err(
            "only a door from the internet to a home device (target DNAT, from the wan zone) comes across; this rule does something else."
                .into(),
        );
    }
    if matches!(get("family"), Some("ipv6")) {
        return Err("an IPv6 door: add it on the Door forwarding page (IPv6 doors).".into());
    }
    if let Some(limit) = DOOR_LIMITS.iter().find(|o| get(o).is_some()) {
        return Err(format!("this door is limited by {limit}, which wick's doors cannot limit by, and opening it wider is not done; add it on the Door forwarding page."));
    }
    let words: Vec<&str> = redirect.list("proto").iter().flat_map(|p| p.split_whitespace()).collect();
    let protocol = match words.as_slice() {
        [] | ["tcpudp"] | ["tcp", "udp"] | ["udp", "tcp"] => "both",
        ["tcp"] => "tcp",
        ["udp"] => "udp",
        _ => return Err("its protocol is not tcp, udp or both.".into()),
    };
    let ports = |option: &str| -> Option<(u16, u16)> {
        let text = get(option)?;
        let (low, high) = text.split_once(['-', ':']).unwrap_or((text, text));
        let (low, high) = (low.parse::<u16>().ok()?, high.parse::<u16>().ok()?);
        (low > 0 && low <= high).then_some((low, high))
    };
    let outside = ports("src_dport").ok_or("its outside door (src_dport) is missing or cannot be read.")?;
    let address: Ipv4Addr =
        get("dest_ip").and_then(|a| a.parse().ok()).ok_or("its device address (dest_ip) is missing or not an IPv4 address.")?;
    let mut line = match (outside, ports("dest_port")) {
        // wick's range door keeps the same numbers inside (NET-32).
        ((low, high), Some(inside)) if low != high && inside != (low, high) => {
            return Err("its inside doors (dest_port) differ from the outside range, and wick's range doors keep the same numbers; add it on the Door forwarding page.".into())
        }
        ((low, high), _) if low != high => format!("{protocol} {low}-{high} {address}"),
        ((low, _), Some((inside, _))) if inside != low => format!("{protocol} {low} {address}:{inside}"),
        ((low, _), _) => format!("{protocol} {low} {address}"),
    };
    if let Some(senders) = get("src_ip").map(sender_network).transpose()?.flatten() {
        line.push_str(&format!(" {senders}"));
    }
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home's settings as `uci export` prints them, made up here (no real
    /// router, no private value).
    pub(crate) const SAMPLE: &str = "\
package system

config system
\toption hostname 'Attic'
\toption zonename 'Europe/Berlin'
\toption timezone 'CET-1CEST,M3.5.0,M10.5.0/3'

package network

config device
\toption name 'br-lan'
\toption type 'bridge'
\tlist ports 'lan1'

config interface 'lan'
\toption device 'br-lan'
\toption proto 'static'
\tlist ipaddr '192.168.50.1/24'

config interface 'wan'
\toption device 'wan'
\toption proto 'pppoe'
\toption username 'me@provider.example'
\toption password 'made-up-line-password'

package dhcp

config dhcp 'lan'
\toption interface 'lan'
\toption start '100'
\toption limit '50'
\toption leasetime '12h'

config host
\toption name 'printer'
\toption mac '02:00:00:00:00:0d'
\toption ip '192.168.50.50'

package wireless

config wifi-device 'radio0'
\toption type 'mac80211'
\toption path 'platform/soc/a000000.wifi'
\toption band '2g'
\toption channel '6'
\toption htmode 'HE20'
\toption country 'DE'

config wifi-device 'radio1'
\toption type 'mac80211'
\toption band '5g'
\toption channel '36'
\toption htmode 'HE80'
\toption country 'DE'

config wifi-iface 'default_radio0'
\toption device 'radio0'
\toption network 'lan'
\toption mode 'ap'
\toption ssid 'Upstairs'
\toption encryption 'psk2'
\toption key 'two-four-pass-phrase'

config wifi-iface 'default_radio1'
\toption device 'radio1'
\toption network 'lan'
\toption mode 'ap'
\toption ssid 'Home'
\toption encryption 'sae-mixed'
\toption key 'sample-pass-phrase-5'

package firewall

config redirect
\toption name 'web'
\toption src 'wan'
\toption src_dport '8080'
\toption dest_ip '192.168.50.50'
\toption dest_port '80'
\toption proto 'tcp'

config redirect
\toption name 'cam'
\toption src 'wan'
\toption src_dport '554'
\toption dest_ip '192.168.50.52'
\toption src_ip '198.51.100.0/24'

config redirect
\toption name 'night'
\toption src 'wan'
\toption src_dport '22'
\toption dest_ip '192.168.50.9'
\toption start_time '22:00:00'

config redirect
\toption name 'old'
\toption enabled '0'
\toption src 'wan'
\toption src_dport '9'
\toption dest_ip '192.168.50.9'
";

    fn value(import: &Import, job: &str, key: &str) -> Option<String> {
        import.job(job)?.settings.iter().find(|s| s.key() == key).map(Setting::shown)
    }

    #[test]
    fn a_homes_settings_come_across_into_wicks_jobs() {
        let i = import(SAMPLE);
        assert_eq!(value(&i, "system", "hostname").as_deref(), Some("attic"));
        assert_eq!(value(&i, "system", "time_zone").as_deref(), Some("Europe/Berlin"));
        assert_eq!(value(&i, "home-network", "address").as_deref(), Some("192.168.50.1/24"));
        assert_eq!(value(&i, "address-pool", "first").as_deref(), Some("192.168.50.100"));
        assert_eq!(value(&i, "address-pool", "last").as_deref(), Some("192.168.50.149"));
        assert_eq!(value(&i, "address-pool", "lease_seconds").as_deref(), Some("43200"));
        assert_eq!(value(&i, "address-pool", "fixed").as_deref(), Some("02:00:00:00:00:0d 192.168.50.50 printer"));
        for job in ["address-pool", "door-forwarding"] {
            assert!(i.job(job).and_then(|j| j.after.as_ref()).is_some_and(|a| a.job == "home-network"), "{job} waits for the home network");
        }
        assert_eq!(value(&i, "uplink", "way").as_deref(), Some("pppoe"));
        assert_eq!(value(&i, "uplink", "pppoe_password").as_deref(), Some(super::super::HIDDEN));
        assert!(!format!("{i:?}").contains("made-up-line-password") && !format!("{i:?}").contains("sample-pass-phrase-5"));
    }

    #[test]
    fn the_five_gigahertz_access_point_comes_across_with_its_country_on_its_own() {
        let i = import(SAMPLE);
        assert_eq!(value(&i, "wireless-network", "name").as_deref(), Some("Home"));
        assert_eq!(value(&i, "wireless-network", "band").as_deref(), Some("5"));
        assert_eq!(value(&i, "wireless-network", "channel").as_deref(), Some("36"));
        assert_eq!(value(&i, "wireless-network", "width").as_deref(), Some("80"));
        assert_eq!(value(&i, "wireless-network", "security").as_deref(), Some("wpa2-wpa3"));
        assert_eq!(value(&i, "wireless-network", "password").as_deref(), Some(super::super::HIDDEN));
        assert_eq!(value(&i, "wireless-network", "country").as_deref(), Some("DE"));
        assert!(i.job("wireless-network").is_some_and(|j| j.settings.iter().any(|s| s.key() == "country" && s.is_on_its_own())));
        assert!(i.left_out.iter().any(|l| l.key == "wireless.default_radio0"), "the other radio's network is said once");
        assert!(i.hardware.iter().any(|h| h == "wireless.radio0.path"));
    }

    /// OpenWrt's `channel 'auto'` is the Wireless network page's "chosen at start".
    #[test]
    fn a_channel_openwrt_chose_itself_comes_across_as_chosen_at_start() {
        let i = import(&SAMPLE.replace("\toption channel '36'", "\toption channel 'auto'"));
        assert_eq!(value(&i, "wireless-network", "channel").as_deref(), Some(crate::jobs::wireless_network::CHANNEL_AUTO));
        assert!(!i.left_out.iter().any(|l| l.key == "wireless.radio1.channel"), "{:?}", i.left_out);
    }

    #[test]
    fn doors_come_across_with_their_senders_and_a_door_limited_otherwise_is_left_out() {
        let i = import(SAMPLE);
        assert_eq!(
            value(&i, "door-forwarding", "doors").as_deref(),
            Some("web tcp 8080 192.168.50.50:80\ncam both 554 192.168.50.52 198.51.100.0/24")
        );
        assert!(i.left_out.iter().any(|l| l.key == "firewall.@redirect[2]" && l.why.contains("start_time")));
        assert!(i.understood.iter().any(|l| l.key == "firewall.@redirect[3]"));
    }

    /// NET-32: a range door whose inside numbers differ is left out with
    /// the reason, never brought as a door to the outside numbers.
    #[test]
    fn a_range_door_to_other_inside_numbers_is_left_out_and_one_to_the_same_comes_across() {
        let range = |inside: &str| {
            format!("{SAMPLE}\nconfig redirect\n\toption name 'games'\n\toption src 'wan'\n\toption src_dport '8000-8010'\n\toption dest_ip '192.168.50.60'\n\toption dest_port '{inside}'\n\toption proto 'tcp'\n")
        };
        let moved = import(&range("9000-9010"));
        assert!(!value(&moved, "door-forwarding", "doors").unwrap_or_default().contains("8000-8010"));
        assert!(moved.left_out.iter().any(|l| l.key == "firewall.@redirect[4]" && l.why.contains("dest_port")), "{:?}", moved.left_out);
        let same = import(&range("8000-8010"));
        assert!(value(&same, "door-forwarding", "doors").unwrap_or_default().contains("games tcp 8000-8010 192.168.50.60"));
    }

    #[test]
    fn a_pool_openwrt_would_move_is_left_out_and_lease_times_read_as_dnsmasq_reads_them() {
        let pool = |start: &str, limit: &str| {
            import(&format!("config interface 'lan'\noption proto static\noption ipaddr 10.1.2.1\noption netmask 255.255.255.0\nconfig dhcp 'lan'\noption interface lan\noption start {start}\noption limit {limit}\n"))
        };
        assert_eq!(value(&pool("10", "20"), "address-pool", "last").as_deref(), Some("10.1.2.29"));
        for (start, limit) in [("200", "100"), ("0", "10"), ("300", "5")] {
            let i = pool(start, limit);
            assert_eq!(value(&i, "address-pool", "first"), None, "{start} {limit}");
            assert!(i.left_out.iter().any(|l| l.key == "dhcp.lan.start, dhcp.lan.limit"), "{start} {limit}: {:?}", i.left_out);
        }
        assert_eq!(seconds_of("12h"), Some(43_200));
        assert_eq!(seconds_of("90"), Some(90));
        assert_eq!(seconds_of("2d"), Some(172_800));
        assert_eq!(seconds_of("infinite"), None);
        assert_eq!(seconds_of("0"), None);
    }

    #[test]
    fn options_with_no_rule_are_listed_by_name_and_unread_lines_are_noted() {
        let i = import(&format!(
            "{SAMPLE}package dhcp\nconfig dnsmasq\n\toption rebind_protection '1'\nconfig rule\n\toption name 'x; y'\noops\n"
        ));
        assert!(i.not_read.iter().any(|n| n == "dhcp.@dnsmasq[0].rebind_protection"));
        assert!(i.notes.iter().any(|n| n.starts_with("Line")), "{:?}", i.notes);
    }

    /// Every key this importer writes is a field on its job's form, as the
    /// registry builds the job and the simulated board shows it.
    #[test]
    fn every_setting_the_importer_writes_is_a_field_on_its_jobs_form() {
        let concepts = super::super::dd_wrt::tests::looked_concepts();
        let fixed = "config interface 'wan'\noption proto static\noption ipaddr 203.0.113.7/24\noption gateway 203.0.113.1\n";
        for import in [import(SAMPLE), import(fixed)] {
            for job in &import.jobs {
                let fields = concepts.iter().find(|c| c.about().id == job.job).map(|c| c.fields()).unwrap_or_default();
                for setting in &job.settings {
                    assert!(fields.iter().any(|f| f.key == setting.key()), "{} has a field {}", job.job, setting.key());
                }
            }
        }
    }
}
