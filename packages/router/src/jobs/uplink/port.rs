//! What the cable and PPPoE ways share about the Ethernet port the uplink
//! leaves by: the provider's VLAN tag, a borrowed hardware address, and the
//! largest packet. Only those two ways import this file.
//!
//! In plain words: some internet companies put a small label on every
//! packet on their cable (a VLAN tag, a number like 7 or 101) and ignore
//! packets without it. Some only serve the one device they first saw, known
//! by its hardware address, so the router borrows that device's address.
//! And some lines carry slightly smaller packets than usual.
//!
//! Expert terms: an IEEE 802.1Q VLAN sub-interface on the WAN port (VLAN
//! id 1 to 4094: the id is 12 bits, 0 only marks priority and 4095 is
//! reserved; NetworkManager's `vlan.id` takes 0 to 4094, nm-settings-nmcli(5)
//! "vlan setting"); MAC address cloning (`ethernet.cloned-mac-address`: a
//! MAC, or `preserve`, `permanent`, `random`, `stable`; unset means
//! `preserve`, nm-settings-nmcli(5) "802-3-ethernet setting"); the
//! interface MTU (`ethernet.mtu`, 0 = leave it to the device).
//!
//! A tagged uplink is a profile of its own, `wick-uplink-vlan`, of type
//! `vlan`, written whole as a keyfile (it holds no secret, but one file is
//! one exact undo): `[vlan] parent=<port> id=<n>`, the interface
//! `<port>.<n>`. For the cable way it carries the uplink's IPv4 settings;
//! for the PPPoE way it carries no address at all, and PPPoE runs on it
//! (`pppoe.parent=<port>.<n>`). Nothing here reads or changes the machine.

use serde::{Deserialize, Serialize};
use wick_core::Parameter;

use super::Settings;
use crate::net::Mac;
use crate::programs::keyfile::{self, Keyfile};

/// The profile wick writes for a tagged uplink.
pub const VLAN_PROFILE: &str = "wick-uplink-vlan";

/// NetworkManager's name for a VLAN profile's type.
pub const VLAN: &str = "vlan";

/// The provider's VLAN tag on the cable: 0 for none, else 1 to 4094 (IEEE
/// 802.1Q: 12 bits, 4095 reserved). A parameter of the cable and PPPoE ways.
pub const VLAN_ID: Parameter = Parameter {
    key: "vlan_id",
    label: "Provider VLAN (802.1Q)",
    help: "Some providers only answer packets that carry their VLAN number (7, 10, 101...). 0 means none: leave it unless the provider gave you a number.",
    unit: "VLAN id",
    default: 0,
    min: 0,
    max: 4_094,
};

/// The least MTU an IPv6 link may have (RFC 8200, section 5).
pub const LEAST_MTU: i64 = 1_280;

/// The tagged interface on a port: `end0.7`, or `vlan7` when that name
/// would be longer than Linux allows (15 bytes, `IFNAMSIZ`; a USB port's
/// `enx...` name is already 15).
pub fn vlan_interface(port: &str, id: u16) -> String {
    let name = format!("{port}.{id}");
    if crate::net::is_interface_name(&name) {
        name
    } else {
        format!("vlan{id}")
    }
}

/// The keyfile path of the tagged uplink's profile.
pub fn vlan_path() -> String {
    keyfile::path(VLAN_PROFILE)
}

/// The borrowed hardware address, as NetworkManager's
/// `cloned-mac-address` takes it: empty (unset: NetworkManager keeps the
/// address the port has, `preserve`), one of its four words, or one
/// device's own address (a [`Mac`]: not a group address, not all zeros).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MacChoice(String);

impl MacChoice {
    /// NetworkManager's words for "no fixed address".
    pub const WORDS: &'static [&'static str] = &["permanent", "preserve", "random", "stable"];

    pub fn parse(text: &str) -> Result<MacChoice, String> {
        let text = text.trim();
        if text.is_empty() || MacChoice::WORDS.contains(&text) {
            return Ok(MacChoice(text.to_string()));
        }
        Mac::parse(text)
            .map(|mac| MacChoice(mac.to_string()))
            .map_err(|why| format!("{why} Leave it empty for the port's own address, or write permanent, preserve, random or stable."))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_unset(&self) -> bool {
        self.0.is_empty()
    }
}

impl TryFrom<String> for MacChoice {
    type Error = String;
    fn try_from(text: String) -> Result<MacChoice, String> {
        MacChoice::parse(&text)
    }
}

impl From<MacChoice> for String {
    fn from(choice: MacChoice) -> String {
        choice.0
    }
}

/// The tagged uplink's whole profile file. `ipv4` is the uplink's address
/// settings (the cable way), or `None` for a tag that carries no address
/// of its own (PPPoE runs on it). `mtu` 0 leaves the size to the port.
pub fn vlan_file(port: &str, id: u16, uuid: Option<&str>, ipv4: Option<&Settings>, mtu: i64, mac: &MacChoice) -> Option<String> {
    let mut file = Keyfile::new(
        "Written by wick-router (uplink, the provider's VLAN). Every value comes from a checked setting; the plan showed this whole file.",
    )
    .group("connection")
    .set("id", VLAN_PROFILE);
    if let Some(uuid) = uuid {
        file = file.set("uuid", uuid);
    }
    file = file
        .set("type", VLAN)
        .set("interface-name", &vlan_interface(port, id))
        .set("autoconnect", "true")
        .group("vlan")
        .set("parent", port)
        .set("id", &id.to_string())
        .group("ethernet");
    if mtu > 0 {
        file = file.set("mtu", &mtu.to_string());
    }
    if !mac.is_unset() {
        file = file.set("cloned-mac-address", mac.as_str());
    }
    match ipv4 {
        Some(settings) => super::ipv4_group(file, settings)?
            .group("ipv6")
            .set("method", "auto")
            .set("addr-gen-mode", "stable-privacy")
            .set(super::SEND_NO_HOSTNAME.0, super::SEND_NO_HOSTNAME.1),
        None => file.group("ipv4").set("method", "disabled").group("ipv6").set("method", "disabled"),
    }
    .render()
}

/// The VLAN id in a tagged uplink's file wick wrote (`id=` in `[vlan]`).
pub fn vlan_id_in(file: &str) -> Option<u16> {
    key_in(file, "vlan", "id")?.parse().ok().filter(|n| (1..=4094).contains(n))
}

/// One value in a profile file wick wrote: `key=` in `[group]`.
pub fn key_in(file: &str, group: &str, key: &str) -> Option<String> {
    let mut in_group = false;
    for line in file.lines().map(str::trim) {
        if line.starts_with('[') {
            in_group = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) == Some(group);
        } else if in_group {
            if let Some(value) = line.strip_prefix(key).and_then(|rest| rest.strip_prefix('=')) {
                return Some(value.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_borrowed_address_is_a_devices_own_or_one_of_networkmanagers_words() {
        for good in ["", "permanent", "preserve", "random", "stable", "02:00:00:00:00:1a"] {
            assert!(MacChoice::parse(good).is_ok(), "{good}");
        }
        assert_eq!(MacChoice::parse("02:00:00:00:00:1A").map(String::from), Ok("02:00:00:00:00:1a".to_string()));
        for bad in ["ff:ff:ff:ff:ff:ff", "00:00:00:00:00:00", "01:00:5e:00:00:01", "--help", "02:00:00:00:00", "auto"] {
            assert!(MacChoice::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_tagged_uplink_is_one_whole_vlan_profile() {
        let file = vlan_file("end0", 7, None, Some(&Settings::default()), 1492, &MacChoice::parse("02:00:00:00:00:1a").unwrap_or_default());
        let file = file.unwrap_or_default();
        for line in [
            "id=wick-uplink-vlan",
            "type=vlan",
            "interface-name=end0.7",
            "[vlan]\nparent=end0\nid=7\n",
            "[ethernet]\nmtu=1492\ncloned-mac-address=02:00:00:00:00:1a\n",
            "[ipv4]\nmethod=auto\ndhcp-send-hostname=false\n",
            "[ipv6]\nmethod=auto\naddr-gen-mode=stable-privacy\ndhcp-send-hostname=false\n",
        ] {
            assert!(file.contains(line), "{line} in {file}");
        }
        assert_eq!(vlan_id_in(&file), Some(7));
        let bare = vlan_file("end0", 101, None, None, 0, &MacChoice::default()).unwrap_or_default();
        assert!(bare.contains("[ethernet]\n\n[ipv4]\nmethod=disabled\n\n[ipv6]\nmethod=disabled\n"), "{bare}");
        assert_eq!(vlan_interface("enx020000000e70", 4094), "vlan4094", "the port and the id are longer than 15 bytes");
    }
}
