//! Hardening presets: well-known safety rules the owner turns on one by one.
//!
//! In plain words: some doors should never be used between a home and the
//! internet. Windows file sharing belongs at home; old telnet logins send
//! passwords anyone can read; a home device sending mail straight out is
//! almost always a spam robot; the "who is there?" shouts devices use to
//! find each other should never be answered from outside. Security people
//! wrote these down long ago. Each preset here is one of them, kept as
//! data: its name, why it exists, what it might break, how risky it is to
//! turn on, where the advice comes from, and the rules it adds. None is on
//! by default: the owner reads it and turns it on.
//!
//! Where the rules go, in the gatekeeper's own table (`table inet
//! wick_gatekeeper`), so the zones and the lock-out check stay in charge:
//!
//! - **Out** (home devices to the internet): in `forward`, after replies,
//!   the shields and the owner's own rules (so an owner's rule can let one
//!   device through: `mail 10.77.0.9 uplink tcp 25 accept`), before door
//!   forwarding and the zones' "home may use the internet". Answered "not
//!   allowed" (`reject with icmpx admin-prohibited`), so a program fails at
//!   once instead of waiting.
//! - **In** (from the internet): in `input`, after the admin doors and the
//!   shields, before any door the owner opened; and in `forward`, before
//!   door forwarding. Dropped without a word, so a scanner learns nothing.
//!
//! Every rule counts what it turns away (`counter`), so the page and the
//! metrics say how often each preset worked since the rules last loaded.
//! The admin doors come before every preset, and no preset names them, so
//! a preset can never shut the owner out; the lock-out check
//! ([`super::router_takes`]) knows which doors an In preset closes.
//!
//! Expert terms: egress filtering of legacy and lateral-movement ports,
//! ingress filtering of discovery protocols, CIS Controls v8 (4.8
//! unnecessary services, 9.2 DNS filtering), RFC 7123.

use serde::{Deserialize, Serialize};

use crate::programs::nft::Ruleset;

/// Which way a preset's rule looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    /// From home devices out to the internet.
    Out,
    /// From the internet in, to the router or through it.
    In,
}

/// Which addresses a rule is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Both,
    V4,
    V6,
}

/// The protocol a rule picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried {
    Tcp,
    Udp,
    /// TCP and UDP on the same doors (DNS).
    TcpAndUdp,
    /// An IP protocol by its number (41: IPv6 inside IPv4).
    Protocol(u8),
}

/// One rule of a preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresetRule {
    pub toward: Toward,
    pub family: Family,
    pub carried: Carried,
    /// The doors (ports); empty for a protocol with none.
    pub ports: &'static [u16],
    /// Let a question pass that a device asked of the router itself and
    /// the router then sent on (its first destination, `ct original ip
    /// daddr`, is one of the router's own home addresses): the blocklist's
    /// exempt devices are sent on that way. IPv4 only.
    pub asked_of_router_passes: bool,
}

/// How much turning a preset on could cut off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    Low,
    Medium,
    High,
}

impl Risk {
    pub fn word(self) -> &'static str {
        match self {
            Risk::Low => "low",
            Risk::Medium => "medium",
            Risk::High => "high",
        }
    }
}

/// One preset, as data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    /// The settings name: `smb-stays-home`.
    pub id: &'static str,
    /// The form key of its toggle: `preset_smb_stays_home`.
    pub key: &'static str,
    pub title: &'static str,
    /// Why it exists, in plain words.
    pub why: &'static str,
    /// What might stop working.
    pub breaks: &'static str,
    pub risk: Risk,
    /// Where the advice comes from (RFCs, CISA and CERT alerts, CIS
    /// Controls), for the expert.
    pub references: &'static str,
    pub rules: &'static [PresetRule],
}

const fn out(carried: Carried, ports: &'static [u16]) -> PresetRule {
    PresetRule { toward: Toward::Out, family: Family::Both, carried, ports, asked_of_router_passes: false }
}

const fn inward(carried: Carried, ports: &'static [u16]) -> PresetRule {
    PresetRule { toward: Toward::In, family: Family::Both, carried, ports, asked_of_router_passes: false }
}

pub const SMB_STAYS_HOME: Preset = Preset {
    id: "smb-stays-home",
    key: "preset_smb_stays_home",
    title: "Windows file sharing stays at home",
    why: "File sharing (SMB) and its old name service (NetBIOS) are for the home only. Sent to the internet they hand the device's login fingerprint (an NTLM hash) to whoever answers, and worms like WannaCry (2017) spread over door 445.",
    breaks: "Opening a file share on a server across the internet without a tunnel (an office server, cloud file shares on door 445). Use the tunnel instead.",
    risk: Risk::Low,
    references: "CISA alert TA17-132A (WannaCry: block SMB at the network edge); Microsoft Learn, \"Secure SMB traffic in Windows Server\" (block TCP 445 in and out at the edge); RFC 1001 and RFC 1002 (NetBIOS over TCP/IP, doors 137 to 139)",
    rules: &[out(Carried::Tcp, &[139, 445]), out(Carried::Udp, &[137, 138])],
};

pub const NO_TELNET_OUT: Preset = Preset {
    id: "no-telnet-out",
    key: "preset_no_telnet_out",
    title: "No telnet logins to the internet",
    why: "Telnet sends names and passwords as plain text anyone on the way can read, and worms like Mirai (2016) spread between cameras and routers over doors 23 and 2323. Nothing at home should log in to the internet that way.",
    breaks: "Looking after old equipment far away over telnet. Use SSH, or the tunnel.",
    risk: Risk::Low,
    references: "RFC 854 (Telnet: no encryption); US-CERT alert TA16-288A (Mirai and other IoT botnets); CIS Controls v8 safeguard 4.8 (disable unnecessary services)",
    rules: &[out(Carried::Tcp, &[23, 2323])],
};

pub const NO_MAIL_FROM_DEVICES: Preset = Preset {
    id: "no-mail-from-devices",
    key: "preset_no_mail_from_devices",
    title: "Devices do not send mail straight out (door 25)",
    why: "Mail programs hand mail to their provider on door 587 or 465. A home device sending straight to door 25 is almost always a spam robot, and its mail would get the home's address listed as a spammer's.",
    breaks: "A mail server you run at home, or an old mail program set to door 25 (set it to 587). One device can be let through with a rule above: mail <its address> uplink tcp 25 accept.",
    risk: Risk::Medium,
    references: "RFC 6409 (message submission, door 587); RFC 8314 (submission over TLS, door 465); M3AAWG, \"Managing Port 25 for Residential or Dynamic IP Space\" (2005)",
    rules: &[out(Carried::Tcp, &[25])],
};

pub const DISCOVERY_STAYS_HOME: Preset = Preset {
    id: "discovery-stays-home",
    key: "preset_discovery_stays_home",
    title: "Nobody on the internet answers the devices' \"who is there?\"",
    why: "Devices find each other at home by calling out on the local network (SSDP and UPnP, NAT-PMP and PCP, mDNS, LLMNR). None of it should come from the internet: SSDP answers are used to multiply attacks (amplification), and the CallStranger flaw (CVE-2020-12695) lets a stranger misuse a device that answers. The uplink already turns new knocks away; this drops these first, quietly, even before a door you opened.",
    breaks: "Nothing at home should notice. A door you open on one of these doors stays shut while this is on (the check says so).",
    risk: Risk::Low,
    references: "US-CERT alert TA14-017A (UDP-based amplification attacks: SSDP, door 1900); CERT/CC VU#339275 (CallStranger); RFC 6886 (NAT-PMP, 5351), RFC 6887 (PCP), RFC 6762 (mDNS, 5353), RFC 4795 (LLMNR, 5355); UPnP Device Architecture (SSDP, 1900); Windows' UPnP host (TCP 2869)",
    rules: &[inward(Carried::Udp, &[1900, 5350, 5351, 5353, 5355]), inward(Carried::Tcp, &[2869])],
};

pub const NAMES_ONLY_THROUGH_ROUTER: Preset = Preset {
    id: "names-only-through-router",
    key: "preset_names_only_through_router",
    title: "Devices ask only the router for names",
    why: "Then the blocklist and name lookup's choices apply to every device. With forced DNS on (Name lookup), plain questions to another server are already answered by the router; this refuses what is left: encrypted DNS on door 853 and IPv6 questions to other servers. A question a device asked of the router, which the router sent on (the blocklist's exempt devices), still passes.",
    breaks: "Without forced DNS, a device with a fixed name server (some televisions and streaming sticks ask 8.8.8.8) finds no names until it falls back to the router. DNS over HTTPS (door 443) is not stopped: no rule by door can tell it from a web page.",
    risk: Risk::High,
    references: "RFC 7858 (DNS over TLS, 853); RFC 9250 (DNS over QUIC, 853); CIS Controls v8 safeguard 9.2 (use DNS filtering services)",
    rules: &[
        PresetRule {
            toward: Toward::Out,
            family: Family::V4,
            carried: Carried::TcpAndUdp,
            ports: &[53, 853],
            asked_of_router_passes: true,
        },
        PresetRule { toward: Toward::Out, family: Family::V6, carried: Carried::TcpAndUdp, ports: &[53, 853], asked_of_router_passes: false },
    ],
};

pub const NO_IPV6_TUNNELS_OUT: Preset = Preset {
    id: "no-ipv6-tunnels-out",
    key: "preset_no_ipv6_tunnels_out",
    title: "No IPv6 tunnels around the gate",
    why: "Some devices wrap IPv6 inside IPv4 (6to4 and 6in4 as protocol 41, Teredo on door 3544) to get an internet address of their own. What comes back through such a tunnel reaches the device past the gatekeeper's IPv6 rules. RFC 7123 asks networks that do not use these tunnels to filter them.",
    breaks: "An IPv6 tunnel you set up on purpose (a tunnel broker), and party chat on older Xbox consoles, which uses Teredo.",
    risk: Risk::Medium,
    references: "RFC 7123 (security implications of IPv6 on IPv4 networks: filter the tunnels a network does not use); RFC 4380 (Teredo, UDP 3544); RFC 3056 (6to4, protocol 41)",
    rules: &[
        PresetRule { toward: Toward::Out, family: Family::V4, carried: Carried::Protocol(41), ports: &[], asked_of_router_passes: false },
        out(Carried::Udp, &[3544]),
    ],
};

/// Every preset, in the order the page shows them.
pub const PRESETS: &[Preset] =
    &[SMB_STAYS_HOME, NO_TELNET_OUT, NO_MAIL_FROM_DEVICES, DISCOVERY_STAYS_HOME, NAMES_ONLY_THROUGH_ROUTER, NO_IPV6_TUNNELS_OUT];

/// A preset the owner turned on, by id. Only ids in [`PRESETS`] read, so a
/// hand-edited file cannot name a rule the page does not offer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PresetChoice(String);

impl PresetChoice {
    pub fn of(preset: &Preset) -> PresetChoice {
        PresetChoice(preset.id.to_string())
    }

    pub fn preset(&self) -> Option<&'static Preset> {
        PRESETS.iter().find(|p| p.id == self.0)
    }
}

impl TryFrom<String> for PresetChoice {
    type Error = String;
    fn try_from(id: String) -> Result<PresetChoice, String> {
        if PRESETS.iter().any(|p| p.id == id) {
            Ok(PresetChoice(id))
        } else {
            Err(format!("\"{}\" is not a preset this page offers.", wick_core::plan::shown(&id, wick_core::plan::ECHO_MOST)))
        }
    }
}

impl From<PresetChoice> for String {
    fn from(choice: PresetChoice) -> String {
        choice.0
    }
}

/// The nftables words that pick a rule's traffic, without the
/// connections: `tcp dport { 139, 445 }`, `meta nfproto ipv4 meta l4proto
/// 41`. Fixed text from this file, never from the owner.
pub fn matches(rule: &PresetRule) -> String {
    let family = match rule.family {
        Family::Both => "",
        Family::V4 => "meta nfproto ipv4 ",
        Family::V6 => "meta nfproto ipv6 ",
    };
    let ports = match rule.ports {
        [one] => one.to_string(),
        many => format!("{{ {} }}", many.iter().map(u16::to_string).collect::<Vec<_>>().join(", ")),
    };
    let carried = match rule.carried {
        Carried::Tcp => format!("tcp dport {ports}"),
        Carried::Udp => format!("udp dport {ports}"),
        Carried::TcpAndUdp => format!("meta l4proto {{ tcp, udp }} th dport {ports}"),
        Carried::Protocol(number) => format!("meta l4proto {number}"),
    };
    format!("{family}{carried}")
}

/// The words a preset's rule comments start with: `preset smb-stays-home`.
/// The page and the metrics find a preset's counters by them.
pub fn tag(preset: &Preset) -> String {
    format!("preset {}", preset.id)
}

/// Does a preset that is on drop this door from the uplink (an In rule
/// for TCP or UDP holding it)? The lock-out check and the doors check ask.
pub fn closes_from_the_uplink(on: &[&Preset], tcp: bool, port: u16) -> Option<&'static str> {
    on.iter().find_map(|preset| {
        let closes = preset.rules.iter().any(|rule| {
            let carried = match rule.carried {
                Carried::Tcp => tcp,
                Carried::Udp => !tcp,
                Carried::TcpAndUdp => true,
                Carried::Protocol(_) => false,
            };
            rule.toward == Toward::In && carried && rule.ports.contains(&port)
        });
        closes.then_some(preset.title)
    })
}

/// How many packets a preset's rules turned away since the gatekeeper's
/// table last loaded, from the running rules' counters. `None` when no
/// rule of it runs (it is off, or the table is not loaded).
pub fn turned_away(ruleset: &Ruleset, table: &str, preset: &Preset) -> Option<u64> {
    let tag = format!("{}:", tag(preset));
    let mut found = false;
    let mut packets = 0;
    for rule in ruleset.rules_of("inet", table).filter(|r| r.comment.as_deref().is_some_and(|c| c.starts_with(&tag))) {
        found = true;
        packets += rule.expr.iter().filter_map(|s| s.get("counter")?.get("packets")?.as_u64()).sum::<u64>();
    }
    found.then_some(packets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_says_why_what_breaks_and_where_the_advice_comes_from() {
        for (index, preset) in PRESETS.iter().enumerate() {
            assert_eq!(preset.key, format!("preset_{}", preset.id.replace('-', "_")));
            assert!(!preset.why.is_empty() && !preset.breaks.is_empty() && !preset.references.is_empty() && !preset.rules.is_empty());
            assert!(!PRESETS[..index].iter().any(|p| p.id == preset.id), "{}", preset.id);
        }
    }

    #[test]
    fn a_rules_words_are_the_fixed_nftables_match() {
        assert_eq!(matches(&SMB_STAYS_HOME.rules[0]), "tcp dport { 139, 445 }");
        assert_eq!(matches(&NO_MAIL_FROM_DEVICES.rules[0]), "tcp dport 25");
        assert_eq!(matches(&NAMES_ONLY_THROUGH_ROUTER.rules[1]), "meta nfproto ipv6 meta l4proto { tcp, udp } th dport { 53, 853 }");
        assert_eq!(matches(&NO_IPV6_TUNNELS_OUT.rules[0]), "meta nfproto ipv4 meta l4proto 41");
    }

    #[test]
    fn no_preset_names_an_admin_door_or_the_tunnels_own() {
        for rule in PRESETS.iter().flat_map(|p| p.rules) {
            for door in [22, 8088, 41_641, 51_820] {
                assert!(!rule.ports.contains(&door), "{door}");
            }
        }
    }

    #[test]
    fn only_the_discovery_preset_closes_doors_from_the_uplink() {
        let all: Vec<&Preset> = PRESETS.iter().collect();
        assert_eq!(closes_from_the_uplink(&all, false, 1900), Some(DISCOVERY_STAYS_HOME.title));
        assert_eq!(closes_from_the_uplink(&all, true, 2869), Some(DISCOVERY_STAYS_HOME.title));
        assert_eq!(closes_from_the_uplink(&all, true, 445), None, "445 is closed going out, not coming in");
        assert_eq!(closes_from_the_uplink(&[], false, 1900), None);
    }

    #[test]
    fn a_hand_edited_file_cannot_name_a_preset_the_page_does_not_offer() {
        assert!(serde_json::from_str::<PresetChoice>("\"smb-stays-home\"").is_ok());
        assert!(serde_json::from_str::<PresetChoice>("\"accept-everything\"").is_err());
    }
}
