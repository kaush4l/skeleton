//! The simulated machine's NetworkManager: the profiles plans changed.
//!
//! In plain words: the recorded board knows its profiles only as nmcli
//! printed them once. When a plan changes a profile (`nmcli connection
//! modify`), makes one (`connection add`) or removes one (`connection
//! delete`), this keeps the change, and the next look reads it back: the
//! profile's fields, the list of profiles, the list of devices, the bridge
//! a new profile makes (in `ip -j addr` and `ip -j link`) and the table
//! NetworkManager's shared mode keeps for each shared bridge (round-5
//! UI-21). A profile no plan touched answers exactly as recorded.
//!
//! What it does not do: it never checks a value as NetworkManager would,
//! a new bridge has no port and carries nothing, and a profile's other
//! settings (Wi-Fi, IPv6 addresses) stay as recorded.
//!
//! Expert terms: nmcli(1)'s terse output (`-t -f <fields>`: one
//! `field:value` line each, `:` and `\` escaped), NetworkManager's
//! `ipv4.method shared` (dnsmasq for DHCP and DNS, and the nftables table
//! `ip nm-shared-<interface>` that masquerades the bridge and refuses new
//! connections into it), and a software bridge, which NetworkManager makes
//! when a bridge profile with autoconnect (its default) is added.

use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

use serde_json::Value;

/// The method NetworkManager's shared mode runs with.
const SHARED: &str = "shared";

/// The bridge the recorded shared-mode table and interface belong to: the
/// template a new bridge is drawn from.
const RECORDED_BRIDGE: &str = "br-wick";

/// The recorded shared-mode table's network, as `nft -j` writes it.
const RECORDED_NETWORK: &str = r#"{"addr":"10.77.0.0","len":24}"#;

/// The first interface number a new bridge gets: above every recorded one.
const FIRST_NEW_INDEX: u64 = 300;

/// A profile's fields, by nmcli's names (`ipv4.method`).
type Fields = BTreeMap<String, String>;

/// The profiles plans touched. The recorded ones are read through the
/// board's recordings; only the fields a plan set are kept here.
#[derive(Default)]
pub struct NetworkManager {
    /// Fields a plan set, by profile name (a recorded profile or one a plan
    /// added).
    set: BTreeMap<String, Fields>,
    /// Profiles a plan added, in the order they were added.
    added: Vec<String>,
    /// Profiles a plan deleted (recorded or added).
    deleted: BTreeSet<String>,
}

impl NetworkManager {
    /// Keep what `nmcli <args>` does to the profiles. An `Err` is nmcli's
    /// own refusal: a profile a plan deleted is not there any more. (A
    /// profile this machine never heard of is let through: a plan may make
    /// one from a file it wrote, `nmcli connection load`.)
    pub fn run(&mut self, args: &[&str]) -> Result<(), String> {
        match args {
            ["connection", "modify", name, pairs @ ..] => {
                self.must_have(name)?;
                self.set.entry(name.to_string()).or_default().extend(field_pairs(pairs));
            }
            ["connection", "add", "type", kind, "con-name", name, "ifname", interface, pairs @ ..] => {
                let mut fields = field_pairs(pairs);
                fields.insert("connection.id".into(), name.to_string());
                fields.insert("connection.type".into(), kind.to_string());
                fields.insert("connection.interface-name".into(), interface.to_string());
                fields.insert("connection.uuid".into(), format!("00000000-0000-4000-8000-{:012x}", 0x100 + self.added.len()));
                self.deleted.remove(*name);
                self.added.retain(|added| added != name);
                self.added.push(name.to_string());
                self.set.insert(name.to_string(), fields);
            }
            ["connection", "delete", name] => {
                self.must_have(name)?;
                self.added.retain(|added| added != name);
                self.set.remove(*name);
                self.deleted.insert(name.to_string());
            }
            ["connection", "up", name] => self.must_have(name)?,
            _ => {}
        }
        Ok(())
    }

    fn must_have(&self, name: &str) -> Result<(), String> {
        if self.deleted.contains(name) {
            Err(format!("Error: unknown connection '{name}'."))
        } else {
            Ok(())
        }
    }

    /// Whether a plan changed anything about this profile.
    pub fn touched(&self, name: &str) -> bool {
        self.set.contains_key(name) || self.deleted.contains(name)
    }

    /// `nmcli -t -f <fields> connection show <name>` for a profile a plan
    /// touched: the recorded answer (if any) with the fields a plan set in
    /// place. `None` when nothing was kept for it; an `Err` when it was
    /// deleted, as nmcli says it.
    pub fn show(&self, fields: &str, name: &str, recorded: Option<&str>) -> Option<Result<String, String>> {
        if self.deleted.contains(name) {
            return Some(Err(format!("Error: {name} - no such connection profile.")));
        }
        let set = self.set.get(name)?;
        let before = recorded.map(crate::programs::nmcli::parse_fields).unwrap_or_default();
        let mut text = String::new();
        for field in fields.split(',') {
            // nmcli leaves out the fields of a setting the profile does not
            // have; a field neither recorded nor set is such a one.
            if let Some(value) = set.get(field).or(before.get(field)) {
                text.push_str(&format!("{field}:{}\n", escaped(value)));
            }
        }
        Some(Ok(text))
    }

    /// `nmcli -t -f NAME,UUID,TYPE,DEVICE,ACTIVE,FILENAME connection show`:
    /// the recorded list without the deleted profiles, then the added ones,
    /// active on their bridges, each kept in its own file.
    pub fn list(&self, recorded: &str) -> String {
        let mut text = self.without_deleted(recorded);
        for name in &self.added {
            let field = |key: &str| self.set.get(name).and_then(|f| f.get(key)).cloned().unwrap_or_default();
            let (uuid, kind, device) = (field("connection.uuid"), field("connection.type"), field("connection.interface-name"));
            text.push_str(&format!("{name}:{uuid}:{kind}:{device}:yes:/etc/NetworkManager/system-connections/{name}.nmconnection\n"));
        }
        text
    }

    /// `nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device`: the recorded
    /// devices without those of deleted profiles, then each added bridge.
    pub fn devices(&self, recorded: &str) -> String {
        let mut text: String = recorded
            .lines()
            .filter(|line| !line.rsplit(':').next().is_some_and(|profile| self.deleted.contains(profile)))
            .map(|line| format!("{line}\n"))
            .collect();
        for bridge in self.bridges() {
            text.push_str(&format!("{}:bridge:connected:{}\n", bridge.interface, bridge.profile));
        }
        text
    }

    fn without_deleted(&self, recorded: &str) -> String {
        recorded
            .lines()
            .filter(|line| line.starts_with('#') || !line.split(':').next().is_some_and(|name| self.deleted.contains(name)))
            .map(|line| format!("{line}\n"))
            .collect()
    }

    /// The bridges added profiles made, with their address.
    fn bridges(&self) -> Vec<Bridge> {
        self.added
            .iter()
            .filter_map(|name| {
                let fields = self.set.get(name)?;
                (fields.get("connection.type").map(String::as_str) == Some("bridge")).then(|| Bridge {
                    profile: name.clone(),
                    interface: fields.get("connection.interface-name").cloned().unwrap_or_default(),
                    address: fields.get("ipv4.addresses").and_then(|a| ipv4_with_prefix(a)),
                    shared: fields.get("ipv4.method").map(String::as_str) == Some(SHARED),
                })
            })
            .collect()
    }

    /// `ip -j addr` or `ip -j link`: the recorded interfaces without the
    /// bridges of deleted profiles, then each added bridge, drawn from the
    /// recorded home bridge with its own name, number and address.
    pub fn interfaces(&self, recorded: &str, with_addresses: bool, gone: &dyn Fn(&str) -> bool) -> String {
        if self.added.is_empty() && self.deleted.is_empty() {
            return recorded.to_string();
        }
        let Ok(Value::Array(mut items)) = serde_json::from_str::<Value>(recorded) else { return recorded.to_string() };
        let template = items.iter().find(|i| i["ifname"] == RECORDED_BRIDGE).cloned();
        items.retain(|item| !item["ifname"].as_str().is_some_and(gone));
        for (n, bridge) in self.bridges().into_iter().enumerate() {
            let Some(mut item) = template.clone() else { break };
            item["ifname"] = Value::from(bridge.interface.as_str());
            item["ifindex"] = Value::from(FIRST_NEW_INDEX + n as u64);
            item["address"] = Value::from(format!("02:00:00:00:01:{:02x}", n));
            if with_addresses {
                item["addr_info"] = Value::Array(bridge.address.map(|a| address_info(&bridge.interface, a)).into_iter().collect());
            }
            items.push(item);
        }
        Value::Array(items).to_string()
    }

    /// The interfaces of profiles a plan deleted or took out of shared mode
    /// whose shared-mode table NetworkManager has dropped, given how to read
    /// a recorded profile's interface.
    pub fn no_longer_shared(&self, interface_of: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
        let left = self.set.iter().filter(|(_, f)| f.get("ipv4.method").is_some_and(|m| m != SHARED)).map(|(name, _)| name);
        left.chain(self.deleted.iter())
            .filter_map(|name| self.set.get(name).and_then(|f| f.get("connection.interface-name").cloned()).or_else(|| interface_of(name)))
            .collect()
    }

    /// The bridges of deleted profiles, which NetworkManager took down.
    pub fn deleted_interfaces(&self, interface_of: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
        self.deleted.iter().filter_map(|name| interface_of(name)).collect()
    }

    /// The shared-mode tables of added shared bridges, as `nft -j` lists
    /// them: the recorded home bridge's table with the new bridge's name
    /// and network in place.
    pub fn shared_tables(&self, recorded_table: &[Value]) -> Vec<Value> {
        let text = Value::Array(recorded_table.to_vec()).to_string();
        let mut tables = Vec::new();
        for bridge in self.bridges().into_iter().filter(|b| b.shared) {
            let Some((address, prefix)) = bridge.address else { continue };
            let network = network_of(address, prefix);
            let made = text
                .replace(&format!("\"{RECORDED_BRIDGE}\""), &format!("\"{}\"", bridge.interface))
                .replace(&format!("nm-shared-{RECORDED_BRIDGE}"), &format!("nm-shared-{}", bridge.interface))
                .replace(RECORDED_NETWORK, &format!(r#"{{"addr":"{network}","len":{prefix}}}"#));
            if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&made) {
                tables.extend(items);
            }
        }
        tables
    }
}

/// One bridge an added profile made.
struct Bridge {
    profile: String,
    interface: String,
    address: Option<(Ipv4Addr, u8)>,
    shared: bool,
}

/// `field value field value...` after a profile's name.
fn field_pairs(pairs: &[&str]) -> Fields {
    pairs.as_chunks::<2>().0.iter().map(|[field, value]| (field.to_string(), value.to_string())).collect()
}

/// nmcli's terse escaping: `\` and `:` get a `\` before them.
fn escaped(value: &str) -> String {
    value.replace('\\', "\\\\").replace(':', "\\:")
}

/// `10.78.0.1/24`, the first of a profile's addresses.
fn ipv4_with_prefix(text: &str) -> Option<(Ipv4Addr, u8)> {
    let (address, prefix) = text.split(',').next()?.trim().split_once('/')?;
    let prefix: u8 = prefix.parse().ok().filter(|p| *p <= 32)?;
    Some((address.parse().ok()?, prefix))
}

fn mask(prefix: u8) -> u32 {
    u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0)
}

fn network_of(address: Ipv4Addr, prefix: u8) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(address) & mask(prefix))
}

/// One `addr_info` entry of `ip -j addr`, as the recorded home bridge has
/// its own.
fn address_info(interface: &str, (address, prefix): (Ipv4Addr, u8)) -> Value {
    let broadcast = Ipv4Addr::from(u32::from(address) | !mask(prefix));
    serde_json::json!({
        "family": "inet", "local": address.to_string(), "prefixlen": prefix, "broadcast": broadcast.to_string(),
        "scope": "global", "noprefixroute": true, "label": interface,
        "valid_life_time": 4_294_967_295_u64, "preferred_life_time": 4_294_967_295_u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_modified_field_reads_back_and_the_others_stay_as_recorded() {
        let mut nm = NetworkManager::default();
        assert!(nm.run(&["connection", "modify", "wick-lan", "ipv4.method", "manual"]).is_ok());
        let before = "connection.interface-name:br-wick\nipv4.method:shared\nipv4.addresses:10.77.0.1/24\n";
        let shown = nm.show("connection.interface-name,ipv4.method,ipv4.addresses", "wick-lan", Some(before));
        assert_eq!(shown, Some(Ok("connection.interface-name:br-wick\nipv4.method:manual\nipv4.addresses:10.77.0.1/24\n".into())));
        assert_eq!(nm.no_longer_shared(&|_| Some("br-wick".into())), vec!["br-wick".to_string()]);
    }

    #[test]
    fn a_deleted_profile_is_refused_as_nmcli_refuses_it() {
        let mut nm = NetworkManager::default();
        assert!(nm.run(&["connection", "delete", "wick-net-old"]).is_ok());
        assert!(nm.run(&["connection", "modify", "wick-net-old", "ipv4.method", "manual"]).is_err());
        assert!(nm.run(&["connection", "up", "wick-net-old"]).is_err());
    }

    #[test]
    fn an_added_shared_bridge_has_its_interface_address_and_shared_table() {
        let mut nm = NetworkManager::default();
        let add = [
            "connection",
            "add",
            "type",
            "bridge",
            "con-name",
            "wick-net-guest",
            "ifname",
            "br-guest",
            "ipv4.method",
            "shared",
            "ipv4.addresses",
            "10.78.0.1/24",
            "ipv6.method",
            "disabled",
            "bridge.stp",
            "no",
        ];
        assert!(nm.run(&add).is_ok());
        let addr = r#"[{"ifindex":206,"ifname":"br-wick","addr_info":[]}]"#;
        let text = nm.interfaces(addr, true, &|_| false);
        assert!(text.contains(r#""ifname":"br-guest""#) && text.contains(r#""local":"10.78.0.1""#), "{text}");
        assert!(text.contains(r#""broadcast":"10.78.0.255""#), "{text}");
        let table: Vec<Value> = vec![
            serde_json::json!({"table": {"family": "ip", "name": "nm-shared-br-wick"}}),
            serde_json::json!({"rule": {"right": {"addr": "10.77.0.0", "len": 24}, "oif": "br-wick"}}),
        ];
        let made = Value::Array(nm.shared_tables(&table)).to_string();
        assert!(made.contains("nm-shared-br-guest") && made.contains("10.78.0.0") && made.contains(r#""oif":"br-guest""#), "{made}");
        assert!(nm.list("").starts_with("wick-net-guest:00000000-0000-4000-8000-000000000100:bridge:br-guest:yes:"));
        assert!(nm.run(&["connection", "delete", "wick-net-guest"]).is_ok());
        assert!(!nm.interfaces(addr, true, &|_| false).contains("br-guest"));
        assert!(matches!(nm.show("ipv4.method", "wick-net-guest", None), Some(Err(_))));
    }
}
