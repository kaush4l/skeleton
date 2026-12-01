//! The simulated machine's extra Wi-Fi names: the ones hostapd puts on the
//! air from its file when a plan restarts it.
//!
//! In plain words: one radio can send more than one Wi-Fi name. hostapd's
//! file lists each extra one in a block that starts with `bss=<interface>`;
//! when hostapd starts, the kernel makes that interface, and hostapd puts
//! it in the bridge the block names. On the simulated machine, a plan that
//! restarts `hostapd@<radio>.service` makes the next `iw dev` list each
//! extra interface as an access point, and `ip -j addr` and `ip -j link`
//! show it in its bridge (round-5 UI-21: the guest Wi-Fi). Stopping the
//! unit takes them away. The radio's own name stays as recorded.
//!
//! Expert terms: hostapd.conf(5)'s `bss=`, `bridge=` and `ssid=` (a BSS
//! per block, in the order of the file); iw(8)'s `dev` listing (`type AP`);
//! `ip -j link`'s `master`, the bridge a port belongs to.

use serde_json::Value;

/// The interface number of the first extra name: above every recorded one
/// and every bridge the simulated NetworkManager adds.
const FIRST_INDEX: u64 = 400;

/// One extra Wi-Fi name on the air.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bss {
    pub interface: String,
    pub bridge: String,
    pub ssid: String,
}

/// The extra names a hostapd file puts on the air: every `bss=` block,
/// with the `bridge=` and `ssid=` lines that follow it.
pub fn in_file(text: &str) -> Vec<Bss> {
    let mut found: Vec<Bss> = Vec::new();
    for line in text.lines().map(str::trim) {
        let Some((key, value)) = line.split_once('=') else { continue };
        match (key, found.last_mut()) {
            ("bss", _) => found.push(Bss { interface: value.to_string(), bridge: String::new(), ssid: String::new() }),
            ("bridge", Some(bss)) => bss.bridge = value.to_string(),
            ("ssid", Some(bss)) => bss.ssid = value.to_string(),
            _ => {}
        }
    }
    found
}

/// `iw dev` with the extra names after the recorded ones. The recording's
/// last radio is the one hostapd drives, so they go after it.
pub fn iw_devices(recorded: &str, extra: &[Bss]) -> String {
    let mut text = recorded.to_string();
    for (n, bss) in extra.iter().enumerate() {
        text.push_str(&format!(
            "\tInterface {}\n\t\tifindex {}\n\t\twdev 0x{:x}\n\t\taddr {}\n\t\tssid {}\n\t\ttype AP\n",
            bss.interface,
            FIRST_INDEX + n as u64,
            0x100 + n,
            hardware_address(n),
            bss.ssid
        ));
    }
    text
}

/// `ip -j addr` or `ip -j link` (as JSON text) with the extra names added,
/// each a port of its bridge with no address of its own.
pub fn with_interfaces(answer: &str, extra: &[Bss], with_addresses: bool) -> String {
    if extra.is_empty() {
        return answer.to_string();
    }
    let Ok(Value::Array(mut items)) = serde_json::from_str::<Value>(answer) else { return answer.to_string() };
    for (n, bss) in extra.iter().enumerate() {
        let mut item = serde_json::json!({
            "ifindex": FIRST_INDEX + n as u64, "ifname": bss.interface, "flags": ["BROADCAST", "MULTICAST", "UP", "LOWER_UP"],
            "mtu": 1500, "master": bss.bridge, "operstate": "UP", "link_type": "ether", "address": hardware_address(n),
        });
        if with_addresses {
            item["addr_info"] = Value::Array(Vec::new());
        }
        items.push(item);
    }
    Value::Array(items).to_string()
}

/// A locally administered hardware address (RFC 7042 section 2.1), made up.
fn hardware_address(n: usize) -> String {
    format!("06:00:00:00:02:{:02x}", n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bss_block_is_an_extra_name_in_its_bridge() {
        let file = "interface=wlp3s0\nbridge=br-wick\nssid=Wick\nbss=wlp3s0-guest\nbridge=br-guest\nssid=Wick Guest\n";
        let extra = in_file(file);
        assert_eq!(extra, vec![Bss { interface: "wlp3s0-guest".into(), bridge: "br-guest".into(), ssid: "Wick Guest".into() }]);
        let iw = iw_devices("phy#0\n", &extra);
        assert!(iw.contains("Interface wlp3s0-guest") && iw.contains("type AP"));
        let ip = with_interfaces("[]", &extra, true);
        assert!(ip.contains(r#""master":"br-guest""#) && ip.contains(r#""addr_info":[]"#), "{ip}");
    }
}
