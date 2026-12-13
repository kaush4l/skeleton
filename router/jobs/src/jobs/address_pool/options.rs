//! DHCP options: the extra things the address pool tells a device with its
//! address, shared by both of the address pool's ways.
//!
//! In plain words: when the router lends a phone an address, it also says
//! "send letters for the internet to me" (the gateway), "ask me for names"
//! (the name servers) and a few more things. Usually the router names
//! itself for all of them. These lines let the owner name someone else: a
//! time server on the home network, a second name server, the boot server a
//! computer should start from over the network (PXE).
//!
//! Expert terms: DHCP options (RFC 2132), each written as dnsmasq's
//! `dhcp-option=tag:<bridge>,option:<name>,<value>` or
//! `dhcp-boot=tag:<bridge>,<file>,<server name>,<server address>`
//! (dnsmasq(8), `--dhcp-option`, `--dhcp-boot`). The tag is the bridge's own
//! name: dnsmasq sets "a tag whose name is the name of the interface on
//! which the request arrived" (dnsmasq(8), NOTES), so a line reaches only
//! the devices of its network, even in the one folder every NetworkManager
//! dnsmasq reads.
//!
//! Only these named options, each a checked type:
//!
//! | Line | Option | RFC 2132 |
//! |---|---|---|
//! | `router 10.77.0.1` | 3, router (gateway) | 3.5 |
//! | `dns 10.77.0.1,192.0.2.53` | 6, domain name servers | 3.8 |
//! | `domain home.arpa` | 15, domain name | 3.17 |
//! | `ntp 10.77.0.5` | 42, NTP servers | 8.3 |
//! | `tftp-server 10.77.0.5` | 66, TFTP server name | 9.4 |
//! | `boot pxelinux.0 nas 10.77.0.5` | the BOOTP `file` and `sname` fields and `siaddr` (RFC 2131, section 2), 67 | 9.5 |
//!
//! No option by number, on purpose: option 252 (web proxy auto-discovery,
//! WPAD) would let one line send every browser through a proxy, and option
//! 121 (classless static routes, RFC 3442) can steer a device's traffic
//! past a VPN (TunnelVision, CVE-2024-3661). A free-form option is a free
//! way to do either.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};

use crate::net::{Cidr, DomainName, HostName, IfName};

/// An option's length is one octet (RFC 2132, section 2), so a list of IPv4
/// addresses (4 octets each) holds at most 63.
pub const ADDRESSES_MOST: usize = 63;

/// The BOOTP `file` field is 128 octets, ended by a zero (RFC 2131, section
/// 2): a boot file name has at most 127.
pub const BOOT_FILE_MOST: usize = 127;

/// One option line: the network (its bridge) and what it says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DhcpOption {
    pub network: IfName,
    pub says: Says,
}

/// What one option line says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Says {
    Router(Ipv4Addr),
    NameServers(Vec<Ipv4Addr>),
    Domain(DomainName),
    TimeServers(Vec<Ipv4Addr>),
    TftpServer(Ipv4Addr),
    Boot { file: BootFile, server: HostName, address: Ipv4Addr },
}

impl Says {
    /// The word a line starts with, also the option's kind.
    pub fn word(&self) -> &'static str {
        match self {
            Says::Router(_) => "router",
            Says::NameServers(_) => "dns",
            Says::Domain(_) => "domain",
            Says::TimeServers(_) => "ntp",
            Says::TftpServer(_) => "tftp-server",
            Says::Boot { .. } => "boot",
        }
    }

    /// The addresses it hands out, for the checks.
    pub fn addresses(&self) -> Vec<Ipv4Addr> {
        match self {
            Says::Router(a) | Says::TftpServer(a) | Says::Boot { address: a, .. } => vec![*a],
            Says::NameServers(list) | Says::TimeServers(list) => list.clone(),
            Says::Domain(_) => Vec::new(),
        }
    }

    fn value(&self) -> String {
        let list = |l: &[Ipv4Addr]| l.iter().map(Ipv4Addr::to_string).collect::<Vec<_>>().join(",");
        match self {
            Says::Router(a) | Says::TftpServer(a) => a.to_string(),
            Says::NameServers(l) | Says::TimeServers(l) => list(l),
            Says::Domain(d) => d.to_string(),
            Says::Boot { file, server, address } => format!("{file} {server} {address}"),
        }
    }
}

/// A boot file name, as a PXE client asks its TFTP server for it:
/// `pxelinux.0`, `efi64/syslinux.efi`. 1 to [`BOOT_FILE_MOST`] letters,
/// digits, `.`, `_`, `-` and `/`, never a `..` part, so it can never carry a
/// comma (dnsmasq's separator), a space or a new line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootFile(String);

impl BootFile {
    pub fn parse(text: &str) -> Result<BootFile, String> {
        let shown: String = text.chars().filter(|c| !c.is_control()).take(40).collect();
        let fits = (1..=BOOT_FILE_MOST).contains(&text.len())
            && text.chars().all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
            && !text.split('/').any(|part| part == "..");
        if fits {
            Ok(BootFile(text.to_string()))
        } else {
            Err(format!("\"{shown}\" is not a boot file name: 1 to {BOOT_FILE_MOST} letters, digits, ., _, - or /, like pxelinux.0."))
        }
    }
}

impl fmt::Display for BootFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A single unicast IPv4 address a device can be sent to: not 0.0.0.0,
/// not a broadcast, group (multicast) or loopback address.
fn unicast(text: &str) -> Result<Ipv4Addr, String> {
    let shown: String = text.chars().filter(|c| !c.is_control()).take(40).collect();
    let address: Ipv4Addr = text.parse().map_err(|_| format!("\"{shown}\" is not an IPv4 address like 10.77.0.5."))?;
    if address.is_unspecified() || address.is_broadcast() || address.is_multicast() || address.is_loopback() {
        return Err(format!("{address} is not one machine's address."));
    }
    Ok(address)
}

/// `10.77.0.1,192.0.2.53`: one to [`ADDRESSES_MOST`] addresses.
fn unicast_list(text: &str) -> Result<Vec<Ipv4Addr>, String> {
    let list = text.split(',').map(str::trim).map(unicast).collect::<Result<Vec<_>, _>>()?;
    if list.len() > ADDRESSES_MOST {
        return Err(format!("at most {ADDRESSES_MOST} addresses fit in one option (RFC 2132, section 2)."));
    }
    Ok(list)
}

impl DhcpOption {
    /// `br-wick ntp 10.77.0.5`: the network's bridge, the option's word,
    /// and its value (the rest of the line).
    pub fn parse(line: &str) -> Result<DhcpOption, String> {
        let mut words = line.split_whitespace();
        let (Some(network), Some(word)) = (words.next(), words.next()) else {
            return Err("write the network's bridge, the option and its value, like br-wick ntp 10.77.0.5.".into());
        };
        let network = IfName::parse(network)?;
        let rest: Vec<&str> = words.collect();
        let one = |what: &str| -> Result<&str, String> {
            match rest.as_slice() {
                [value] => Ok(value),
                _ => Err(format!("{word} takes one value: {what}.")),
            }
        };
        let says = match word {
            "router" => Says::Router(unicast(one("the gateway's address")?)?),
            "dns" => Says::NameServers(unicast_list(one("addresses separated by commas")?)?),
            "domain" => Says::Domain(DomainName::parse(one("a domain like home.arpa")?)?),
            "ntp" => Says::TimeServers(unicast_list(one("addresses separated by commas")?)?),
            "tftp-server" => Says::TftpServer(unicast(one("the TFTP server's address")?)?),
            "boot" => match rest.as_slice() {
                [file, server, address] => {
                    Says::Boot { file: BootFile::parse(file)?, server: HostName::parse(server)?, address: unicast(address)? }
                }
                _ => {
                    return Err(
                        "boot takes the boot file, the boot server's name and its address, like boot pxelinux.0 nas 10.77.0.5.".into()
                    )
                }
            },
            other => {
                let shown: String = other.chars().filter(|c| !c.is_control()).take(20).collect();
                return Err(format!(
                    "\"{shown}\" is not an option this page offers: router, dns, domain, ntp, tftp-server or boot. Options by number are not offered (option 252 or 121 could send every device's traffic elsewhere)."
                ));
            }
        };
        Ok(DhcpOption { network, says })
    }

    /// As the owner writes it.
    pub fn line(&self) -> String {
        format!("{} {} {}", self.network, self.says.word(), self.says.value())
    }

    /// The dnsmasq line, limited to this network's bridge by its tag. Every
    /// part is a checked type, so it can never hold a second line or option.
    pub fn dnsmasq_line(&self) -> String {
        let tag = format!("tag:{}", self.network);
        let list = |l: &[Ipv4Addr]| l.iter().map(Ipv4Addr::to_string).collect::<Vec<_>>().join(",");
        match &self.says {
            Says::Router(a) => format!("dhcp-option={tag},option:router,{a}"),
            Says::NameServers(l) => format!("dhcp-option={tag},option:dns-server,{}", list(l)),
            Says::Domain(d) => format!("dhcp-option={tag},option:domain-name,{d}"),
            Says::TimeServers(l) => format!("dhcp-option={tag},option:ntp-server,{}", list(l)),
            Says::TftpServer(a) => format!("dhcp-option={tag},option:tftp-server,{a}"),
            Says::Boot { file, server, address } => format!("dhcp-boot={tag},{file},{server},{address}"),
        }
    }
}

/// Read back a line [`DhcpOption::dnsmasq_line`] wrote; any other line
/// (a comment, a line without a network's tag) is `None`.
pub fn from_dnsmasq_line(line: &str) -> Option<DhcpOption> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("dhcp-boot=tag:") {
        let [network, file, server, address] = rest.split(',').collect::<Vec<_>>()[..] else { return None };
        return DhcpOption::parse(&format!("{network} boot {file} {server} {address}")).ok();
    }
    let rest = line.strip_prefix("dhcp-option=tag:")?;
    let (network, rest) = rest.split_once(",option:")?;
    let (name, value) = rest.split_once(',')?;
    let word = match name {
        "router" => "router",
        "dns-server" => "dns",
        "domain-name" => "domain",
        "ntp-server" => "ntp",
        "tftp-server" => "tftp-server",
        _ => return None,
    };
    DhcpOption::parse(&format!("{network} {word} {value}")).ok()
}

impl TryFrom<String> for DhcpOption {
    type Error = String;
    fn try_from(text: String) -> Result<DhcpOption, String> {
        DhcpOption::parse(&text)
    }
}

impl From<DhcpOption> for String {
    fn from(option: DhcpOption) -> String {
        option.line()
    }
}

/// The options file: a header, then one dnsmasq line per option, in the
/// order the owner wrote them.
pub fn file_text(options: &[DhcpOption]) -> String {
    let mut text =
        String::from("# Written by wick-router (address pool: DHCP options). wickd rewrites it; change them on the Address pool page.\n");
    for option in options {
        text.push_str(&option.dnsmasq_line());
        text.push('\n');
    }
    text
}

/// The line before the options wick adds by itself, from what the machine
/// shows rather than from settings. Everything after it is wick's, and is
/// never read back as the owner's (adoption reads only what is before it).
pub const AUTOMATIC_MARK: &str =
    "# Added by wick from the machine, not from settings: the time server runs, so devices are told to ask the router for the time.";

/// The owner's part of an options file or a configuration: everything
/// before [`AUTOMATIC_MARK`].
pub fn owners_part(text: &str) -> &str {
    text.split(AUTOMATIC_MARK).next().unwrap_or_default()
}

/// Option 42 naming the router on each network whose router address is in
/// a subnet the time server serves (`served`, a machine fact:
/// `programs::chrony::served`), unless the owner already wrote an `ntp`
/// line for that network (the owner's choice wins). `networks` are each
/// network's bridge and the router's IPv4 address on it.
pub fn time_options(served: &[Cidr], networks: &[(String, Ipv4Addr)], owners: &[DhcpOption]) -> Vec<DhcpOption> {
    let owners_ntp = |bridge: &str| owners.iter().any(|o| o.network.as_str() == bridge && matches!(o.says, Says::TimeServers(_)));
    networks
        .iter()
        .filter(|(bridge, router)| !owners_ntp(bridge) && served.iter().any(|s| s.contains(IpAddr::V4(*router))))
        .filter_map(|(bridge, router)| Some(DhcpOption { network: IfName::parse(bridge).ok()?, says: Says::TimeServers(vec![*router]) }))
        .collect()
}

/// The mark and wick's own lines, to put after the owner's; empty when
/// there are none.
pub fn automatic_text(automatic: &[DhcpOption]) -> String {
    if automatic.is_empty() {
        return String::new();
    }
    let lines: String = automatic.iter().map(|o| o.dnsmasq_line() + "\n").collect();
    format!("{AUTOMATIC_MARK}\n{lines}")
}

/// What the page says when the options file does not tell devices about
/// the time server as it runs now (`file`: the options as written): the
/// next plan on the Address pool page puts it right.
pub fn time_note(automatic: &[DhcpOption], file: Option<&str>) -> Option<String> {
    let written = file.and_then(|f| f.split_once(AUTOMATIC_MARK)).map(|(_, rest)| rest.trim_start_matches('\n')).unwrap_or_default();
    let wanted: String = automatic.iter().map(|o| o.dnsmasq_line() + "\n").collect();
    if written == wanted {
        return None;
    }
    Some(if automatic.is_empty() {
        "The time server no longer serves these networks: the next plan on this page stops telling devices to ask the router for the time (DHCP option 42).".to_string()
    } else {
        let networks: Vec<&str> = automatic.iter().map(|o| o.network.as_str()).collect();
        format!(
            "The time server runs: the next plan on this page tells devices on {} to ask the router for the time (DHCP option 42). Each network named restarts once.",
            networks.join(", ")
        )
    })
}

/// The bridges whose lines differ between two option files: each such
/// network's dnsmasq must start again to read them.
pub fn networks_changed(old: &str, new: &str) -> Vec<String> {
    let lines_of = |text: &str, bridge: &str| -> Vec<String> {
        let tag = format!("=tag:{bridge},");
        text.lines().filter(|l| l.contains(&tag)).map(String::from).collect()
    };
    let mut bridges: Vec<String> = Vec::new();
    for line in old.lines().chain(new.lines()) {
        let Some(bridge) = line.split_once("=tag:").and_then(|(_, rest)| rest.split(',').next()) else { continue };
        if !bridges.iter().any(|b| b == bridge) && lines_of(old, bridge) != lines_of(new, bridge) {
            bridges.push(bridge.to_string());
        }
    }
    bridges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(line: &str) -> DhcpOption {
        DhcpOption::parse(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn each_option_becomes_one_dnsmasq_line_for_its_network_only() {
        let cases = [
            ("br-wick router 10.77.0.1", "dhcp-option=tag:br-wick,option:router,10.77.0.1"),
            ("br-wick dns 10.77.0.1,192.0.2.53", "dhcp-option=tag:br-wick,option:dns-server,10.77.0.1,192.0.2.53"),
            ("br-guest domain guest.home.arpa", "dhcp-option=tag:br-guest,option:domain-name,guest.home.arpa"),
            ("br-wick ntp 10.77.0.5", "dhcp-option=tag:br-wick,option:ntp-server,10.77.0.5"),
            ("br-wick tftp-server 10.77.0.5", "dhcp-option=tag:br-wick,option:tftp-server,10.77.0.5"),
            ("br-wick boot pxelinux.0 nas 10.77.0.5", "dhcp-boot=tag:br-wick,pxelinux.0,nas,10.77.0.5"),
        ];
        for (line, dnsmasq) in cases {
            let parsed = option(line);
            assert_eq!(parsed.dnsmasq_line(), dnsmasq);
            assert_eq!(parsed.line(), line, "it reads back as written");
        }
    }

    #[test]
    fn a_file_reads_back_the_options_it_was_written_from() {
        let written = vec![
            option("br-wick router 10.77.0.1"),
            option("br-guest dns 10.78.0.1,192.0.2.53"),
            option("br-wick boot pxelinux.0 nas 10.77.0.5"),
        ];
        let back: Vec<DhcpOption> = file_text(&written).lines().filter_map(from_dnsmasq_line).collect();
        assert_eq!(back, written);
        assert_eq!(from_dnsmasq_line("dhcp-option=option:dns-server,10.77.0.1"), None, "a line without a network's tag is not the owner's");
        assert_eq!(from_dnsmasq_line("dhcp-option=tag:br-wick,option:252,http://x"), None);
    }

    #[test]
    fn options_by_number_wpad_and_anything_that_could_start_a_new_line_are_refused() {
        for bad in [
            "br-wick 252 http://evil/wpad.dat",
            "br-wick option:121 0.0.0.0/1,10.77.0.9",
            "br-wick wpad http://evil",
            "br-wick router 10.77.0.1,10.77.0.2",
            "br-wick router 255.255.255.255",
            "br-wick dns 127.0.0.1",
            "br-wick dns 224.0.0.1",
            "br-wick ntp 0.0.0.0",
            "br-wick domain bad_domain!",
            "br-wick boot ../etc/shadow nas 10.77.0.5",
            "br-wick boot pxe,linux.0 nas 10.77.0.5",
            "br-wick boot pxelinux.0 10.77.0.5",
            "-x router 10.77.0.1",
            "br-wick",
        ] {
            assert!(DhcpOption::parse(bad).is_err(), "{bad}");
        }
        assert!(DhcpOption::parse("br-wick 252 x").is_err_and(|e| e.contains("option 252 or 121")));
    }

    #[test]
    fn a_list_holds_at_most_what_one_option_octet_allows() {
        let many = vec!["10.77.0.9"; ADDRESSES_MOST + 1].join(",");
        assert!(DhcpOption::parse(&format!("br-wick dns {many}")).is_err_and(|e| e.contains("at most 63")));
        assert!(BootFile::parse(&"a".repeat(BOOT_FILE_MOST)).is_ok() && BootFile::parse(&"a".repeat(BOOT_FILE_MOST + 1)).is_err());
    }

    #[test]
    fn only_the_networks_whose_lines_differ_restart() {
        let old = file_text(&[option("br-wick ntp 10.77.0.5"), option("br-guest dns 10.78.0.1")]);
        let new = file_text(&[option("br-wick ntp 10.77.0.6"), option("br-guest dns 10.78.0.1")]);
        assert_eq!(networks_changed(&old, &new), ["br-wick"]);
        assert_eq!(networks_changed(&old, &old), Vec::<String>::new());
        assert_eq!(networks_changed("", &new), ["br-wick", "br-guest"]);
    }

    #[test]
    fn a_settings_file_holds_the_line_and_refuses_a_bad_one() {
        let json = serde_json::to_string(&option("br-wick ntp 10.77.0.5")).unwrap_or_default();
        assert_eq!(json, "\"br-wick ntp 10.77.0.5\"");
        assert!(serde_json::from_str::<DhcpOption>("\"br-wick ntp 10.77.0.5\\ndhcp-script=/tmp/x\"").is_err());
    }
}
