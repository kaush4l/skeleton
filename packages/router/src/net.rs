//! Small networking words as Rust values: address ranges, MAC addresses,
//! interface names and host names, each with a strict reader.
//!
//! - A [`Cidr`] is an address and a prefix length, `10.77.0.0/24`: "the
//!   addresses that start with the same first 24 bits". It is how routes and
//!   home networks are written (RFC 4632 for IPv4, RFC 4291 for IPv6).
//! - A MAC address is a device's hardware name, six bytes. When the second
//!   lowest bit of the first byte is set, the address was made up locally
//!   (IEEE 802 "locally administered"); phones do this on purpose, a new one
//!   per network, to be harder to track ("private Wi-Fi address").
//!
//! - A [`Mac`] is a hardware address that may be given a fixed address:
//!   one device's own (unicast), never all zeros, never a group address
//!   (multicast or broadcast: the lowest bit of the first byte set, IEEE 802).
//! - A [`HostName`] is a name the address pool may publish for a device: an
//!   RFC 952 / RFC 1123 label, and never a name with a meaning of its own on
//!   a home network (`wpad` makes Windows send web traffic through whoever
//!   has it; `localhost` and `isatap` are taken; see [`RESERVED_NAMES`]).
//! - A [`DomainName`] is a whole DNS name (`dns.quad9.net`,
//!   `printer.home.arpa`): labels of letters, digits and `-` joined by
//!   dots (RFC 1035, RFC 1123). Name lookup, the blocklist, hosting and
//!   diagnostics write these into files and command arguments.
//!
//! Everything here reads strictly: anything that is not exactly the expected
//! shape is `None` (or a sentence saying why), never a guess. The newtypes
//! check themselves when settings files are read too, so a hand-edited file
//! cannot carry a value the form would refuse.

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

/// An address with a prefix length: `10.77.0.0/24`, `fd7a:115c:a1e0::/48`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cidr {
    pub address: IpAddr,
    pub prefix: u8,
}

impl Cidr {
    /// Read `address/prefix`. A bare address is a single host (/32 or /128).
    pub fn parse(text: &str) -> Option<Cidr> {
        let (address, prefix) = match text.split_once('/') {
            Some((address, prefix)) => (address.parse::<IpAddr>().ok()?, Some(prefix)),
            None => (text.parse::<IpAddr>().ok()?, None),
        };
        let longest = if address.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(p) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => p.parse::<u8>().ok()?,
            Some(_) => return None,
            None => longest,
        };
        (prefix <= longest).then_some(Cidr { address, prefix })
    }

    /// Does this range hold that address?
    pub fn contains(&self, address: IpAddr) -> bool {
        match (self.address, address) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => same_prefix(u32::from(net).into(), u32::from(ip).into(), self.prefix, 32),
            (IpAddr::V6(net), IpAddr::V6(ip)) => same_prefix(u128::from(net), u128::from(ip), self.prefix, 128),
            _ => false,
        }
    }

    /// True when the host part is all zeros (`10.77.0.0/24`, not
    /// `10.77.0.5/24`), which is how a route's destination must be written.
    pub fn is_network(&self) -> bool {
        let host_bits = |value: u128, width: u32| match width - u32::from(self.prefix) {
            0 => true,
            128 => value == 0,
            host => value & ((1u128 << host) - 1) == 0,
        };
        match self.address {
            IpAddr::V4(a) => host_bits(u32::from(a).into(), 32),
            IpAddr::V6(a) => host_bits(u128::from(a), 128),
        }
    }

    /// The first and last addresses of an IPv4 range (network and
    /// broadcast). `None` for IPv6.
    pub fn ipv4_bounds(&self) -> Option<(u32, u32)> {
        let IpAddr::V4(a) = self.address else { return None };
        let host = 32 - u32::from(self.prefix);
        let mask = if host == 32 { 0 } else { u32::MAX << host };
        let first = u32::from(a) & mask;
        Some((first, first | !mask))
    }
}

impl std::fmt::Display for Cidr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.address, self.prefix)
    }
}

fn same_prefix(a: u128, b: u128, prefix: u8, width: u32) -> bool {
    let host = width - u32::from(prefix);
    if host >= 128 {
        return true;
    }
    (a >> host) == (b >> host)
}

/// Read `aa:bb:cc:dd:ee:ff` (any case). Exactly six two-digit hex parts.
pub fn parse_mac(text: &str) -> Option<[u8; 6]> {
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() != 6 || parts.iter().any(|p| p.len() != 2) {
        return None;
    }
    let mut mac = [0u8; 6];
    for (byte, part) in mac.iter_mut().zip(&parts) {
        *byte = u8::from_str_radix(part, 16).ok()?;
    }
    Some(mac)
}

/// The MAC address written the one way we show and store it: lower case.
pub fn mac_text(mac: [u8; 6]) -> String {
    mac.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":")
}

/// A made-up ("locally administered") address, as phones use for privacy.
pub fn is_private_mac(mac: [u8; 6]) -> bool {
    mac[0] & 0b0000_0010 != 0
}

/// The longest Linux interface name: `IFNAMSIZ` (16) less its final NUL.
pub const IFNAMSIZ_MOST: usize = 15;

/// A Linux interface name: 1 to 15 bytes of letters, digits, `.`, `_`, `-`
/// and `@`, and never `.` or `..`. Strict, because names end up in file
/// paths and command arguments.
pub fn is_interface_name(name: &str) -> bool {
    (1..=IFNAMSIZ_MOST).contains(&name.len())
        && name != "."
        && name != ".."
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
}

/// An interface name that has passed [`is_interface_name`]: the only kind a
/// setting may hold, because it ends up in commands, `/proc/sys` paths and
/// nftables files (docs/standard.md N-07). This is the one checked type for
/// an interface name; every job uses it. A hand-edited settings file with a
/// bad one does not load. `IfName::default()` (empty) means "not chosen
/// yet" and exists only in memory.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct IfName(String);

impl IfName {
    pub fn parse(text: &str) -> Result<IfName, String> {
        if is_interface_name(text) {
            Ok(IfName(text.to_string()))
        } else {
            Err(format!(
                "\"{}\" is not an interface name (1 to {IFNAMSIZ_MOST} letters, digits, ., _, - or @, not starting with -).",
                text.chars().filter(|c| !c.is_control()).take(40).collect::<String>()
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Empty only when nothing was chosen yet (a default).
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for IfName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for IfName {
    type Error = String;
    /// A file holds only real names. A way whose setting may be "not chosen
    /// yet" leaves the field out instead (`#[serde(default,
    /// skip_serializing_if = "IfName::is_empty")]`), so an empty name in a
    /// firewall list can never load.
    fn try_from(text: String) -> Result<IfName, String> {
        IfName::parse(&text)
    }
}

impl From<IfName> for String {
    fn from(name: IfName) -> String {
        name.0
    }
}

/// A door number (TCP or UDP port): 1 to 65535, in plain digits with no
/// sign and no leading zero, so each port has one spelling. Port 0 is
/// reserved (IANA). The one reader every job uses for a single port; the
/// firewall's `Ports` builds door ranges from it.
pub fn parse_port(text: &str) -> Result<u16, String> {
    let shaped = !text.is_empty() && text.len() <= 5 && !text.starts_with('0') && text.chars().all(|c| c.is_ascii_digit());
    match text.parse::<u32>() {
        Ok(n) if shaped && (1..=65_535).contains(&n) => Ok(n as u16),
        _ => Err(format!(
            "\"{}\" is not a door number from 1 to 65535.",
            text.chars().filter(|c| !c.is_control()).take(20).collect::<String>()
        )),
    }
}

/// A device's host name, as DHCP hands it out: letters, digits and `-`,
/// 1 to 63 bytes (`LABEL_MOST`, RFC 1035), not starting or ending with `-`
/// (RFC 1123).
pub fn is_host_name(name: &str) -> bool {
    (1..=LABEL_MOST).contains(&name.len())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The longest DNS label (RFC 1035, section 2.3.4).
pub const LABEL_MOST: usize = 63;

/// Names a fixed address may never publish, whatever the case:
///
/// - `wpad`: browsers and Windows look it up to find a web proxy (Web Proxy
///   Auto-Discovery), so whoever holds it can see and change web traffic;
/// - `isatap`: Windows looks it up to find an IPv6 tunnel router;
/// - `localhost`, `localdomain`, `broadcasthost`, `local`, `ip6-localhost`,
///   `ip6-loopback`: names every machine already uses for itself or its
///   network (`/etc/hosts`, RFC 6761, RFC 6762).
pub const RESERVED_NAMES: &[&str] =
    &["wpad", "isatap", "localhost", "localdomain", "broadcasthost", "local", "ip6-localhost", "ip6-loopback"];

/// Where wickd writes, at start, the names a browser may use for its own
/// pages (`hostnames` in `wickd.json`), one per line. Not a secret. Jobs
/// that give out names at home (name lookup, hosting) read it, a machine
/// fact (architecture A23), and refuse to point one of them anywhere else:
/// a look-alike page there would collect the owner's password (round-2
/// judging, WB2-13).
pub const ADMIN_NAMES_FILE: &str = "/run/wick/admin-names";

/// The names in [`ADMIN_NAMES_FILE`], lower case; lines that are not a
/// plain name are left out. No file: no names.
pub fn admin_names(text: Option<&str>) -> Vec<String> {
    text.into_iter()
        .flat_map(str::lines)
        .map(|l| l.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && DomainName::parse(l).is_ok())
        .collect()
}

/// Is `name` (alone, or under the local `domain`) one of the names wickd's
/// own pages answer to (architecture A43)? Name lookup's local names and
/// hosting's services both keep this one rule.
pub fn is_an_admin_name(admin_names: &[String], name: &str, domain: &str) -> bool {
    let with_domain = format!("{name}.{domain}").to_ascii_lowercase();
    admin_names.iter().any(|admin| admin.eq_ignore_ascii_case(name) || *admin == with_domain)
}

/// The longest name from the network that a page shows (a device's name
/// from its lease, a listen address from a file); anything longer is cut.
pub const LONGEST_NAME_SHOWN: usize = 63;

/// A name from the network, made safe to show: no control characters and
/// no invisible or direction-changing ones (the ones the page's escaping
/// would only turn into a mark, BB-L1; a name made of nothing else is
/// empty, and the caller says it gave none), at most [`LONGEST_NAME_SHOWN`] characters. Escaping for HTML is the
/// renderer's job. Shared by every job that shows such a name (devices,
/// admin access, health checks) and the server, so no job imports another
/// for it (A33, round-3 CD3-02).
pub fn safe_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && !wick_core::field::is_invisible(*c)).take(LONGEST_NAME_SHOWN).collect()
}

/// The longest Wi-Fi network name, in bytes (IEEE 802.11: an SSID is 0 to
/// 32 octets).
pub const SSID_MOST_BYTES: usize = 32;

/// A Wi-Fi network's name (SSID): one type for the network the router sends
/// (the wireless network) and the one it joins (the uplink's Wi-Fi), round-3
/// judging CD3-13. Two ways to make one:
///
/// - [`Ssid::parse`]: any name a radio may send: at most
///   [`SSID_MOST_BYTES`] bytes and no control characters, so it can never
///   start a new line in a settings file. Empty until the owner sets one.
///   A kept settings file is read this way.
/// - [`Ssid::parse_for_keyfile`]: a name NetworkManager's keyfile keeps
///   exactly as written: 1 to 32 bytes of plain printable ASCII, without
///   `\` or `;` (it treats them specially in that field) and without a space
///   at either end. Whatever writes a keyfile checks
///   [`Ssid::fits_a_keyfile`] first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ssid(String);

impl Ssid {
    pub fn parse(text: &str) -> Result<Ssid, String> {
        if text.len() > SSID_MOST_BYTES {
            return Err(format!("The network name can be at most {SSID_MOST_BYTES} bytes long."));
        }
        if text.chars().any(|c| c.is_control()) {
            return Err("The network name cannot contain line breaks or control characters.".into());
        }
        Ok(Ssid(text.to_string()))
    }

    pub fn parse_for_keyfile(text: &str) -> Result<Ssid, String> {
        let ssid = Ssid(text.to_string());
        if ssid.fits_a_keyfile() {
            Ok(ssid)
        } else {
            Err(format!(
                "The Wi-Fi network's name must be 1 to {SSID_MOST_BYTES} plain characters (letters, digits, spaces and punctuation except \\ and ;), not starting or ending with a space."
            ))
        }
    }

    /// Can NetworkManager's keyfile keep this name exactly as written?
    pub fn fits_a_keyfile(&self) -> bool {
        let text = self.0.as_str();
        let plain = text.bytes().all(|b| (0x20..0x7f).contains(&b) && b != b'\\' && b != b';');
        !text.is_empty() && text.len() <= SSID_MOST_BYTES && plain && !text.starts_with(' ') && !text.ends_with(' ')
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Ssid {
    type Error = String;
    fn try_from(text: String) -> Result<Ssid, String> {
        Ssid::parse(&text)
    }
}

impl From<Ssid> for String {
    fn from(ssid: Ssid) -> String {
        ssid.0
    }
}

/// A hardware address that may be given a fixed address. Written lower case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Mac([u8; 6]);

impl Mac {
    /// Read `aa:bb:cc:dd:ee:ff` and refuse what no single device can own.
    pub fn parse(text: &str) -> Result<Mac, String> {
        let bytes = parse_mac(text).ok_or_else(|| format!("\"{text}\" is not a MAC address like 02:00:00:00:00:0d."))?;
        if bytes == [0; 6] {
            return Err(format!("{text} is all zeros, which no device has."));
        }
        if bytes[0] & 1 != 0 {
            return Err(format!("{text} is a group (multicast or broadcast) address, which no single device has."));
        }
        Ok(Mac(bytes))
    }

    pub fn bytes(self) -> [u8; 6] {
        self.0
    }
}

impl fmt::Display for Mac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&mac_text(self.0))
    }
}

impl TryFrom<String> for Mac {
    type Error = String;
    fn try_from(text: String) -> Result<Mac, String> {
        Mac::parse(&text)
    }
}

impl From<Mac> for String {
    fn from(mac: Mac) -> String {
        mac.to_string()
    }
}

/// A name the pool may publish for one device. Written lower case.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct HostName(String);

impl HostName {
    /// An RFC 952 / RFC 1123 label (letters, digits and `-`, 1 to 63, not
    /// starting or ending with `-`), not only digits (it would read like an
    /// address), and not one of [`RESERVED_NAMES`].
    pub fn parse(text: &str) -> Result<HostName, String> {
        let name = text.to_ascii_lowercase();
        if !is_host_name(&name) {
            return Err(format!(
                "\"{text}\" is not a host name (letters, digits and -, up to {LABEL_MOST}, not starting or ending with -)."
            ));
        }
        if name.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("\"{text}\" is only digits, so it would read like an address."));
        }
        if RESERVED_NAMES.contains(&name.as_str()) {
            return Err(format!("\"{text}\" is a reserved name with a meaning of its own on a home network; choose another."));
        }
        Ok(HostName(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HostName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for HostName {
    type Error = String;
    fn try_from(text: String) -> Result<HostName, String> {
        HostName::parse(&text)
    }
}

impl From<HostName> for String {
    fn from(name: HostName) -> String {
        name.0
    }
}

/// The longest DNS name as text: 255 octets on the wire (RFC 1035, section
/// 2.3.4) less the first length byte and the final root byte.
pub const NAME_MOST: usize = 253;

/// A DNS name: `example.com`, `printer.home.arpa`, `dns.quad9.net`. Written
/// lower case, without the final dot.
///
/// The grammar is strict on purpose, because these names end up in
/// dnsmasq files, in resolved's file and as one argument of `ping` or
/// `resolvectl`: RFC 1035 section 2.3.1's "preferred name syntax" as RFC
/// 1123 section 2.1 relaxed it (a label may start with a digit):
///
/// - labels of 1 to 63 letters, digits and `-`, never starting or ending
///   with `-` (so a name can never start with `-` and become an option);
/// - at most [`NAME_MOST`] characters in all, ASCII only (an international
///   name is written in its `xn--` form);
/// - the last label is not only digits (RFC 3696, section 2), so
///   `10.77.0.1` is an address, never a name.
///
/// One final dot is allowed when reading (`example.com.`) and dropped.
/// Underscores, spaces, `*`, `/`, `#` and every control character are
/// refused.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DomainName(String);

impl DomainName {
    pub fn parse(text: &str) -> Result<DomainName, String> {
        let shown: String = text.chars().filter(|c| !c.is_control()).take(80).collect();
        let name = text.strip_suffix('.').unwrap_or(text).to_ascii_lowercase();
        let bad = || format!("\"{shown}\" is not a domain name like example.com (letters, digits, - and dots).");
        if name.is_empty() || name.len() > NAME_MOST || !name.is_ascii() {
            return Err(bad());
        }
        let labels: Vec<&str> = name.split('.').collect();
        if !labels.iter().all(|label| is_host_name(label)) {
            return Err(bad());
        }
        if labels.last().is_some_and(|last| last.chars().all(|c| c.is_ascii_digit())) {
            return Err(format!("\"{shown}\" ends in a number, so it reads like an address, not a name."));
        }
        Ok(DomainName(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// How many labels: `ads.example.com` has three.
    pub fn labels(&self) -> usize {
        self.0.split('.').count()
    }

    /// Is this name `other`, or a name under it (`ads.example.com` is under
    /// `example.com`; `badexample.com` is not)?
    pub fn is_within(&self, other: &DomainName) -> bool {
        self.0 == other.0 || self.0.strip_suffix(other.as_str()).is_some_and(|rest| rest.ends_with('.'))
    }
}

impl fmt::Display for DomainName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for DomainName {
    type Error = String;
    fn try_from(text: String) -> Result<DomainName, String> {
        DomainName::parse(&text)
    }
}

impl From<DomainName> for String {
    fn from(name: DomainName) -> String {
        name.0
    }
}

#[cfg(test)]
mod tests {
    /// A43: a name alone or under the local domain, in any case, is one of
    /// wickd's own names; another name, or one under another domain, is not.
    /// UI-2: a name from the network keeps no invisible or direction
    /// changing character (a name of nothing else is empty).
    #[test]
    fn a_name_from_the_network_keeps_nothing_invisible() {
        assert_eq!(safe_name("pi\u{202E}xel\u{200B}-9\n"), "pixel-9");
        assert_eq!(safe_name("\u{200B}\u{FEFF}"), "");
        assert_eq!(safe_name("Café 家"), "Café 家");
    }

    #[test]
    fn an_admin_name_is_known_alone_or_under_the_local_domain() {
        let names = vec!["router.home.arpa".to_string(), "wick".to_string()];
        assert!(super::is_an_admin_name(&names, "router", "home.arpa"));
        assert!(super::is_an_admin_name(&names, "Wick", "home.arpa"));
        assert!(!super::is_an_admin_name(&names, "router", "lan.internal"));
        assert!(!super::is_an_admin_name(&names, "printer", "home.arpa"));
        assert!(!super::is_an_admin_name(&[], "wick", "home.arpa"), "no file, no names");
    }

    use super::*;

    #[test]
    fn the_admin_names_file_gives_plain_names_in_lower_case() {
        assert_eq!(admin_names(Some("Router.home.arpa\n# a note\n\nbad name\nwick.\n")), ["router.home.arpa", "wick"]);
        assert!(admin_names(None).is_empty());
    }

    #[test]
    fn a_door_number_has_one_spelling_from_1_to_65535() {
        assert_eq!(parse_port("443"), Ok(443));
        assert_eq!(parse_port("65535"), Ok(65_535));
        for bad in ["0", "65536", "0443", "+80", "-1", "8 0", "", "1e3", "443\naccept"] {
            assert!(parse_port(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn an_empty_interface_name_never_loads_from_a_file() {
        assert!(serde_json::from_str::<IfName>("\"\"").is_err());
        assert!(serde_json::from_str::<IfName>("\"br-wick\"").is_ok());
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
    }

    #[test]
    fn a_home_network_holds_its_devices_and_nothing_else() {
        let home = Cidr::parse("10.77.0.0/24");
        assert!(home.is_some_and(|c| c.contains(ip("10.77.0.203"))));
        assert!(home.is_some_and(|c| !c.contains(ip("10.77.1.1"))));
        assert!(home.is_some_and(|c| !c.contains(ip("fd00::1"))));
    }

    #[test]
    fn ipv6_ranges_work_too() {
        let tailscale = Cidr::parse("fd7a:115c:a1e0::/48");
        assert!(tailscale.is_some_and(|c| c.contains(ip("fd7a:115c:a1e0::10"))));
    }

    #[test]
    fn badly_written_ranges_are_refused() {
        for bad in ["10.77.0.0/33", "10.77.0/24", "10.77.0.0/", "10.77.0.0/+4", "x/24", "::/129"] {
            assert_eq!(Cidr::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_route_destination_must_have_no_host_bits() {
        assert!(Cidr::parse("10.77.0.0/24").is_some_and(|c| c.is_network()));
        assert!(Cidr::parse("10.77.0.5/24").is_some_and(|c| !c.is_network()));
        assert!(Cidr::parse("0.0.0.0/0").is_some_and(|c| c.is_network()));
    }

    #[test]
    fn ipv4_bounds_are_the_network_and_broadcast_addresses() {
        let bounds = Cidr::parse("10.77.0.1/24").and_then(|c| c.ipv4_bounds());
        assert_eq!(bounds, Some((u32::from(std::net::Ipv4Addr::new(10, 77, 0, 0)), u32::from(std::net::Ipv4Addr::new(10, 77, 0, 255)))));
    }

    #[test]
    fn private_mac_addresses_have_the_local_bit() {
        assert_eq!(parse_mac("02:00:00:00:00:0D").map(is_private_mac), Some(true));
        assert_eq!(parse_mac("00:00:5e:00:53:01").map(is_private_mac), Some(false));
        assert_eq!(parse_mac("00:00:5e:00:53"), None);
        assert_eq!(parse_mac("0:00:5e:00:53:01:02"), None);
    }

    #[test]
    fn a_fixed_address_needs_one_devices_own_mac() {
        assert_eq!(Mac::parse("02:00:00:00:00:0D").map(|m| m.to_string()), Ok("02:00:00:00:00:0d".to_string()));
        for group in ["ff:ff:ff:ff:ff:ff", "01:00:5e:00:00:01", "33:33:00:00:00:01", "00:00:00:00:00:00"] {
            assert!(Mac::parse(group).is_err(), "{group}");
        }
        assert!(Mac::parse("02:00:00:00:00").is_err());
    }

    #[test]
    fn reserved_and_badly_shaped_host_names_are_refused() {
        assert_eq!(HostName::parse("Printer-2").map(|n| n.to_string()), Ok("printer-2".to_string()));
        for bad in ["wpad", "WPAD", "localhost", "isatap", "broadcasthost", "-x", "x-", "a_b", "a.b", "1234", "", &"a".repeat(64)] {
            assert!(HostName::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_hand_edited_file_with_a_reserved_name_does_not_load() {
        assert!(serde_json::from_str::<HostName>("\"wpad\"").is_err());
        assert!(serde_json::from_str::<Mac>("\"ff:ff:ff:ff:ff:ff\"").is_err());
        assert!(serde_json::from_str::<HostName>("\"printer\"").is_ok());
    }

    #[test]
    fn interface_names_are_strict() {
        assert!(is_interface_name("wlp3s0"));
        assert!(is_interface_name("br-wick"));
        assert!(!is_interface_name("../etc"));
        assert!(!is_interface_name("-x"));
        assert!(!is_interface_name("a-very-long-interface-name"));
    }

    #[test]
    fn domain_names_are_read_strictly_and_written_lower_case() {
        assert_eq!(DomainName::parse("Ads.Example.COM.").map(|n| n.to_string()), Ok("ads.example.com".to_string()));
        assert_eq!(DomainName::parse("xn--bcher-kva.example").map(|n| n.labels()), Ok(2));
        assert!(DomainName::parse("printer").is_ok(), "one label is a name; jobs that need two say so");
        for bad in [
            "",
            ".",
            "-f",
            "a..b",
            "-x.example.com",
            "x-.example.com",
            "a_b.example.com",
            "*.example.com",
            "a b.example",
            "a/b",
            "x.example.com\nserver=1.1.1.1",
            "bücher.example",
            "10.77.0.1",
            "example.123",
            &format!("{}.com", "a".repeat(64)),
            &format!("{}com", "abcdefghi.".repeat(26)),
        ] {
            assert!(DomainName::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_name_is_within_itself_and_its_parents_only() {
        let name = |text: &str| DomainName::parse(text).unwrap_or_else(|e| panic!("{e}"));
        assert!(name("ads.example.com").is_within(&name("example.com")));
        assert!(name("example.com").is_within(&name("example.com")));
        assert!(!name("badexample.com").is_within(&name("example.com")));
        assert!(!name("example.com").is_within(&name("ads.example.com")));
    }

    #[test]
    fn a_hand_edited_file_with_a_bad_domain_does_not_load() {
        assert!(serde_json::from_str::<DomainName>("\"-rf.example\"").is_err());
        assert!(serde_json::from_str::<DomainName>("\"dns.quad9.net\"").is_ok());
    }
}
