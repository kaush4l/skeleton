//! `nmcli`: NetworkManager's command line, which owns the board's home
//! network bridge and its uplink.
//!
//! With `-t` ("terse") and `-f <fields>`, `nmcli connection show <profile>`
//! prints one `field:value` line per field. A `:` or `\` inside a value is
//! written as `\:` or `\\`; the reader undoes that. An unset value prints as
//! nothing after the colon.
//!
//! Lists (`nmcli -t -f <columns> connection show`, `... device`) print one
//! line per row with the columns joined by `:`; a `:` inside a value is
//! written `\:`. [`split_terse`] splits such a line back into its columns.
//! `nmcli -t -f <fields> device show <interface>` prints one `FIELD:value`
//! line per field, numbered when there are several (`IP4.DNS[1]:...`).
//!
//! Asking for a field this NetworkManager does not have fails the whole
//! command ("invalid field"), so fields that came later are asked only when
//! `nmcli --version` says they exist: the shared-mode pool fields arrived in
//! NetworkManager 1.52 (its NEWS file: "Add new ipv4.shared-dhcp-range and
//! ipv4.shared-dhcp-lease-time"); the board runs 1.46.

use std::collections::BTreeMap;

use wick_core::{Allow, Change, Command, Look};

use crate::programs::hostapd;

/// The board's home network: the NetworkManager profile, and the bridge it
/// makes. Jobs use these when their settings name none (adopting a machine
/// that has no wick settings yet).
pub const HOME_PROFILE: &str = "wick-lan";
pub const HOME_BRIDGE: &str = "br-wick";

/// The longest profile name wick passes to nmcli.
const PROFILE_NAME_MOST: usize = 64;

/// A profile name that fits a declaration's `*` and can never become an
/// option or a path: letters, digits, `.`, `_`, `-` and `@`, 1 to 64 of
/// them, not starting with `-`, and not `.` or `..`.
pub fn is_safe_profile_name(name: &str) -> bool {
    (1..=PROFILE_NAME_MOST).contains(&name.len())
        && name != "."
        && name != ".."
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
}

/// The profile fields every NetworkManager this project knows has.
pub const PROFILE_FIELDS: &str = "connection.interface-name,ipv4.method,ipv4.addresses";

/// The shared-mode pool fields, only in NetworkManager 1.52 and later.
pub const POOL_FIELDS: &str = "ipv4.shared-dhcp-range,ipv4.shared-dhcp-lease-time";

/// The first NetworkManager version with [`POOL_FIELDS`].
pub const POOL_FIELDS_SINCE: Version = Version(1, 52, 0);

pub const READ_PROFILE: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", PROFILE_FIELDS, "connection", "show", "*"] };
pub const READ_POOL: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", POOL_FIELDS, "connection", "show", "*"] };
pub const READ_VERSION: Allow = Allow::Program { program: "nmcli", args: &["--version"] };

/// What NetworkManager last found when it checked the internet: `full`,
/// `portal` (a sign-in page is in the way), `limited`, `none` or `unknown`
/// (its check is off, or has not run). Without `check` nmcli only prints
/// what NetworkManager already knows, so this question sends nothing out.
pub const READ_CONNECTIVITY: Allow = Allow::Program { program: "nmcli", args: &["-t", "networking", "connectivity"] };

/// Bringing a profile up again restarts everything on it. On the board that
/// is the home network: the bridge, its address and NetworkManager's
/// dnsmasq (the address pool and the name server of the home network).
/// Every job that brings the home profile up declares this one change, with
/// [`hostapd::RESTART`] beside it, and builds the commands with
/// [`bring_up_bridge`], so the same command is rated the same everywhere.
pub const BRING_UP: Change = Change::high(
    Allow::Program { program: "nmcli", args: &["connection", "up", "*"] },
    "restarts the home network: every device drops for a few seconds",
);

/// The columns of the profile list this project asks for: name, id, type,
/// the interface it is active on, whether it is active, and the file it is
/// kept in (so a way only writes the file the profile really lives in).
pub const LIST_FIELDS: &str = "NAME,UUID,TYPE,DEVICE,ACTIVE,FILENAME";

/// The columns of the device list.
pub const DEVICE_LIST_FIELDS: &str = "DEVICE,TYPE,STATE,CONNECTION";

/// What one device holds now: its state, profile, IPv4 setup, and what the
/// DHCP server said (the options, among them the sign-in page of RFC 8910
/// and classless routes of RFC 3442).
pub const DEVICE_FIELDS: &str = "GENERAL.STATE,GENERAL.CONNECTION,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,DHCP4";

/// The home profile's fields the home-network and IPv6 jobs read: its
/// bridge, IPv4 setup, spanning tree and IPv6 setup. Every NetworkManager
/// this project knows has them.
pub const HOME_FIELDS: &str =
    "connection.id,connection.uuid,connection.interface-name,ipv4.method,ipv4.addresses,bridge.stp,ipv6.method,ipv6.addresses";

pub const READ_HOME: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", HOME_FIELDS, "connection", "show", "*"] };

/// A profile's route cost (`-1`: NetworkManager's default for its kind).
pub const METRIC_FIELDS: &str = "connection.id,connection.interface-name,ipv4.route-metric";

pub const READ_METRIC: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", METRIC_FIELDS, "connection", "show", "*"] };

/// A WireGuard profile's interface and the UDP port it listens on (`0`:
/// the kernel picks one). Asked only of profiles whose type is
/// `wireguard`; it never shows the private key (that needs
/// `--show-secrets`, which no way asks).
pub const WIREGUARD_FIELDS: &str = "connection.id,connection.interface-name,wireguard.listen-port";

pub const READ_WIREGUARD: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", WIREGUARD_FIELDS, "connection", "show", "*"] };

pub const READ_LIST: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", LIST_FIELDS, "connection", "show"] };
pub const READ_DEVICE_LIST: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", DEVICE_LIST_FIELDS, "device"] };
pub const READ_DEVICE: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", DEVICE_FIELDS, "device", "show", "*"] };

/// A NetworkManager version: major, minor, micro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// `nmcli -t -f <profile fields> connection show <profile>`
pub fn profile(name: &str) -> Look {
    Look::command("nmcli", &["-t", "-f", PROFILE_FIELDS, "connection", "show", name])
}

/// `nmcli -t -f <pool fields> connection show <profile>` (1.52 and later).
pub fn pool(name: &str) -> Look {
    Look::command("nmcli", &["-t", "-f", POOL_FIELDS, "connection", "show", name])
}

/// `nmcli --version`
pub fn version() -> Look {
    Look::command("nmcli", &["--version"])
}

/// `nmcli -t networking connectivity`
pub fn connectivity() -> Look {
    Look::command("nmcli", &["-t", "networking", "connectivity"])
}

/// `nmcli -t -f <fields> connection show <profile>`, for any field set a
/// way declared (each way declares its own, with the profile as `*`).
pub fn show(fields: &str, profile: &str) -> Look {
    Look::command("nmcli", &["-t", "-f", fields, "connection", "show", profile])
}

/// `nmcli -t -f NAME,UUID,TYPE,DEVICE,ACTIVE,FILENAME connection show`
pub fn list() -> Look {
    Look::command("nmcli", &["-t", "-f", LIST_FIELDS, "connection", "show"])
}

/// `nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device`
pub fn device_list() -> Look {
    Look::command("nmcli", &["-t", "-f", DEVICE_LIST_FIELDS, "device"])
}

/// `nmcli -t -f <device fields> device show <interface>`
pub fn device(interface: &str) -> Look {
    Look::command("nmcli", &["-t", "-f", DEVICE_FIELDS, "device", "show", interface])
}

/// `nmcli connection up <profile>`, then `systemctl restart
/// hostapd@<ap>.service` for every access point that was a port of its
/// bridge. Every job that brings the home profile up uses this one helper
/// (address pool, name lookup, blocklist and hosting through
/// `dnsmasq::SharedHome`; home network and IPv6 directly): on the board
/// hostapd adds the radio to the bridge itself, and bringing the profile up
/// can rebuild the bridge without it. Declared as [`BRING_UP`] and
/// [`hostapd::RESTART`], both high.
pub fn bring_up_bridge(profile: &str, access_points: &[String]) -> Vec<Command> {
    let up = Command::program_with("nmcli", vec!["connection".into(), "up".into(), profile.to_string()]);
    std::iter::once(up).chain(access_points.iter().map(|ap| hostapd::restart(ap))).collect()
}

/// One profile from the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub uuid: String,
    /// `802-11-wireless`, `802-3-ethernet`, `bridge`, `wireguard`, `tun`...
    pub kind: String,
    /// The interface it is active on, if it is.
    pub device: Option<String>,
    pub active: bool,
    /// The file NetworkManager keeps it in, if it has one.
    pub filename: Option<String>,
}

/// One device from the device list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub interface: String,
    /// `ethernet`, `wifi`, `bridge`, `tun`, `wireguard`...
    pub kind: String,
    /// `connected`, `disconnected`, `unavailable` (no cable), `unmanaged`...
    pub state: String,
    pub profile: Option<String>,
}

/// What one device holds now (`device show`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceNow {
    /// `100 (connected)`, `30 (disconnected)`...
    pub state: String,
    pub profile: Option<String>,
    /// `192.168.10.212/22`
    pub addresses: Vec<String>,
    pub gateway: Option<String>,
    pub dns: Vec<String>,
    /// What the DHCP server sent, by NetworkManager's option names.
    pub dhcp: BTreeMap<String, String>,
}

/// Split one terse list line into its columns, undoing `\:` and `\\`.
pub fn split_terse(line: &str) -> Vec<String> {
    let mut columns = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        let kept = match c {
            ':' => {
                columns.push(String::new());
                continue;
            }
            '\\' => match chars.next() {
                Some(next) => next,
                None => continue,
            },
            other => other,
        };
        if let Some(column) = columns.last_mut() {
            column.push(kept);
        }
    }
    columns
}

/// Read the profile list (columns [`LIST_FIELDS`]). Lines with too few
/// columns (or starting with `#`) are skipped.
pub fn parse_list(text: &str) -> Vec<Profile> {
    let rows = text.lines().filter(|l| !l.starts_with('#')).map(split_terse);
    rows.filter(|c| c.len() >= 6)
        .map(|c| Profile {
            name: c[0].clone(),
            uuid: c[1].clone(),
            kind: c[2].clone(),
            device: Some(c[3].clone()).filter(|d| !d.is_empty()),
            active: c[4] == "yes",
            filename: Some(c[5].clone()).filter(|f| !f.is_empty()),
        })
        .collect()
}

/// Read the device list (columns [`DEVICE_LIST_FIELDS`]).
pub fn parse_device_list(text: &str) -> Vec<Device> {
    let rows = text.lines().filter(|l| !l.starts_with('#')).map(split_terse);
    rows.filter(|c| c.len() >= 4)
        .map(|c| Device {
            interface: c[0].clone(),
            kind: c[1].clone(),
            state: c[2].clone(),
            profile: Some(c[3].clone()).filter(|p| !p.is_empty()),
        })
        .collect()
}

/// Read `device show`: `IP4.ADDRESS[1]:...`, `IP4.DNS[2]:...`, and
/// `DHCP4.OPTION[n]:name = value`.
pub fn parse_device(text: &str) -> DeviceNow {
    let mut now = DeviceNow::default();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let Some((key, value)) = line.split_once(':') else { continue };
        let value = unescape(value);
        let field = key.split('[').next().unwrap_or_default();
        match field {
            "GENERAL.STATE" => now.state = value,
            "GENERAL.CONNECTION" => now.profile = Some(value).filter(|p| !p.is_empty() && p != "--"),
            "IP4.ADDRESS" if !value.is_empty() => now.addresses.push(value),
            "IP4.GATEWAY" => now.gateway = Some(value).filter(|g| !g.is_empty() && g != "--"),
            "IP4.DNS" if !value.is_empty() => now.dns.push(value),
            "DHCP4.OPTION" => {
                if let Some((name, said)) = value.split_once(" = ") {
                    now.dhcp.insert(name.trim().to_string(), said.trim().to_string());
                }
            }
            _ => {}
        }
    }
    now
}

/// Read `nmcli tool, version 1.46.0` (other lines are skipped).
pub fn parse_version(text: &str) -> Option<Version> {
    let line = text.lines().find(|l| l.starts_with("nmcli tool, version "))?;
    let number = line.trim_start_matches("nmcli tool, version ").split(['-', ' ']).next()?;
    let mut parts = number.split('.').map(|p| p.parse::<u32>().ok());
    Some(Version(parts.next()??, parts.next()??, parts.next().flatten().unwrap_or(0)))
}

/// Read terse `field:value` lines into a map. Lines without a colon (or
/// that start with `#`, as the synthetic fixture's first line does) are
/// skipped.
pub fn parse_fields(text: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            fields.insert(key.to_string(), unescape(value));
        }
    }
    fields
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_safe_profile_name_can_never_be_an_option_or_a_path() {
        assert!(is_safe_profile_name(HOME_PROFILE) && is_safe_profile_name("guest-a9000"));
        for bad in ["", ".", "..", "-x", "a/b", "a b", &"x".repeat(65)] {
            assert!(!is_safe_profile_name(bad), "{bad:?}");
        }
    }
    use crate::programs::fixture;

    #[test]
    fn the_home_profile_is_shared_on_its_bridge() {
        let fields = parse_fields(&fixture("nmcli-wick-lan.txt"));
        assert_eq!(fields.get("ipv4.method").map(String::as_str), Some("shared"));
        assert_eq!(fields.get("ipv4.addresses").map(String::as_str), Some("10.77.0.1/24"));
        assert_eq!(fields.get("connection.interface-name").map(String::as_str), Some("br-wick"));
        assert!(!fields.contains_key("ipv4.shared-dhcp-range"), "1.46 has no such field, so it is never asked");
    }

    #[test]
    fn the_boards_networkmanager_is_too_old_for_the_pool_fields() {
        let version = parse_version(&fixture("nmcli-version.txt"));
        assert_eq!(version, Some(Version(1, 46, 0)));
        assert!(version.is_some_and(|v| v < POOL_FIELDS_SINCE));
        assert_eq!(parse_version("nmcli tool, version 1.52.0-1ubuntu1\n"), Some(Version(1, 52, 0)));
        assert_eq!(parse_version("Error: something"), None);
    }

    #[test]
    fn the_board_lists_its_profiles_with_the_uplink_active_on_the_usb_radio() {
        let real = fixture("nmcli-connections.txt");
        let first = real.lines().next().map(split_terse).unwrap_or_default();
        assert_eq!(first, ["wick-lan", "5efa33c4-9941-492d-bf2e-bc0134d01416", "bridge", "br-wick", "no", "yes"]);
        let profiles = parse_list(&fixture("nmcli-connections-files.txt"));
        let uplink = profiles.iter().find(|p| p.name == "guest-a9000");
        assert!(uplink.is_some_and(|p| p.kind == "802-11-wireless" && p.active && p.device.as_deref() == Some("wlx020000000a90")));
        assert!(uplink.is_some_and(|p| p.filename.as_deref() == Some("/etc/NetworkManager/system-connections/guest-a9000.nmconnection")));
        assert!(profiles.iter().any(|p| p.name == "Wired connection 1" && !p.active && p.device.is_none()));
    }

    #[test]
    fn the_board_has_two_ethernet_ports_without_a_cable() {
        let devices = parse_device_list(&fixture("nmcli-devices.txt"));
        assert_eq!(devices.len(), 12);
        let wifi = devices.iter().find(|d| d.interface == "wlx020000000a90");
        assert!(wifi.is_some_and(|d| d.kind == "wifi" && d.state == "connected" && d.profile.as_deref() == Some("guest-a9000")));
        let cables: Vec<&str> =
            devices.iter().filter(|d| d.kind == "ethernet" && d.state == "unavailable").map(|d| d.interface.as_str()).collect();
        assert_eq!(cables, ["end0", "enx020000000e70"]);
    }

    #[test]
    fn the_uplink_device_shows_its_address_gateway_and_dhcp_answer() {
        let now = parse_device(&fixture("nmcli-device-wlx020000000a90.txt"));
        assert_eq!(now.addresses, ["192.168.10.212/22"]);
        assert_eq!(now.gateway.as_deref(), Some("192.168.8.1"));
        assert_eq!(now.dns, ["192.168.8.1"]);
        assert_eq!(now.profile.as_deref(), Some("guest-a9000"));
        assert_eq!(now.dhcp.get("dhcp_lease_time").map(String::as_str), Some("3600"));
    }

    #[test]
    fn a_colon_inside_a_list_value_stays_in_its_column() {
        assert_eq!(split_terse("Cafe\\: Free:uuid:802-11-wireless::no:"), ["Cafe: Free", "uuid", "802-11-wireless", "", "no", ""]);
    }

    #[test]
    fn escaped_colons_come_back() {
        let fields = parse_fields("ipv6.addresses:fd00\\:\\:1/64\n");
        assert_eq!(fields.get("ipv6.addresses").map(String::as_str), Some("fd00::1/64"));
    }

    #[test]
    fn bringing_up_the_home_profile_restarts_its_access_points_and_is_rated_high() {
        let shown: Vec<String> = bring_up_bridge("wick-lan", &["wlp3s0".to_string()]).iter().map(Command::shown).collect();
        assert_eq!(shown, ["nmcli connection up wick-lan", "systemctl restart hostapd@wlp3s0.service"]);
        assert_eq!(bring_up_bridge("wick-lan", &[]).len(), 1, "no access point in the bridge: only the profile");
        assert_eq!(BRING_UP.impact, wick_core::Impact::High);
        assert_eq!(hostapd::RESTART.impact, wick_core::Impact::High);
    }
}
