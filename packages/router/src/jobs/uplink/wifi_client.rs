//! The someone-else's-Wi-Fi way of running the uplink: a NetworkManager
//! Wi-Fi client profile on a second radio.
//!
//! In plain words: the router joins another Wi-Fi network (a hotel's, a
//! phone's hotspot) the way a laptop does, with that network's name and
//! password, and uses it as its road to the internet. It needs a second
//! radio: the first one runs the home Wi-Fi. On the board this is the real
//! uplink: the hotel network `Hotel-Guest` on the USB adapter
//! `wlx020000000a90`, profile `guest-a9000`.
//!
//! What only this way has: the network to join, its security and its
//! password ([`Own`], on the form under the job's fields). The password is
//! kept in `uplink.json` (owner-only) and in the profile file (mode 0600),
//! and nowhere else: never on a command line, never on a page, never in a
//! plan's text (docs/standard.md F-06, F-07). When wickd adopted a profile
//! someone else made, it does not know that profile's password
//! (NetworkManager keeps it to itself, and this way never reads a secret it
//! did not write), so the first change asks for it.
//!
//! What it reads: the profile list (with the file each profile lives in),
//! the device list (and each Ethernet port's driver, for a phone shared
//! over USB), `iw dev` (which radio is a client and which is the home
//! access point), the profile's plain fields, the device's addresses and
//! DHCP answer, `iw dev <if> link` (the network joined and its signal),
//! `ip -j addr`, the IPv4 and IPv6 routes and the internet check when it is
//! on.
//!
//! What Apply does, as one step: write the whole profile file
//! (`/etc/NetworkManager/system-connections/<profile>.nmconnection`, owner
//! only, the password marked secret so every display shows "(hidden)"),
//! `nmcli connection reload`, then `nmcli --wait <s> connection up
//! <profile>`, which must join and get an address within the time limit or
//! the step fails. Undo puts the old file back (the applier keeps it),
//! reloads, and brings the old profile up again. Settings of the profile
//! that this page does not know are not kept in the new file: the plan shows
//! the whole new file, and undo restores the old one.
//!
//! **Handing over** ([`Way::HANDOVER`], round-3 judging CD3-01): to another
//! way, this way's stop leaves the other Wi-Fi and keeps its profile, with
//! its password, no longer joining by itself ([`super::park_profile`]);
//! from another way, its start is the usual plan, which writes a new
//! profile (`wick-uplink-wifi`) when none is active.

use serde::{Deserialize, Serialize};
use wick_core::{
    Allow, Answer, Answers, Change, Changes, Choice, Command, Field, FieldKind, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout,
};

use super::{
    check_look, default_route_devices, ipv4_group, is_uuid, notice, profile_matches, see_interface, see_ports, see_tethers,
    settings_from_profile, tether_looks, Seen, Settings, Uplink, BRING_UP, JOIN_SECONDS, PROFILE_FIELDS, READ_DRIVER, READ_PROFILE, RELOAD,
};
use crate::net::IfName;
use crate::programs::keyfile::{self, Keyfile};
use crate::programs::nmcli::is_safe_profile_name;
use crate::programs::nmcli::{self, Profile};
use crate::programs::wpa::Passphrase;
use crate::programs::{curl, ip, iw};

/// NetworkManager's name for a Wi-Fi profile's type.
const WIFI: &str = "802-11-wireless";

/// The longest Wi-Fi network name, in bytes (IEEE 802.11: 0 to 32 octets).
const NAME_MOST_BYTES: usize = 32;

pub const WAY: WayAbout = WayAbout {
    job: "uplink",
    id: "wifi-client",
    title: "Someone else's Wi-Fi (NetworkManager Wi-Fi client)",
    trade_off: "No cable needed: join a hotel's or a phone's Wi-Fi on a second radio; it is slower and less steady than a cable, often behind a sign-in page and someone else's address sharing, and each change rewrites the whole profile file and joins again.",
    reads: &[
        nmcli::READ_LIST,
        nmcli::READ_DEVICE_LIST,
        nmcli::READ_DEVICE,
        READ_PROFILE,
        iw::READ_DEVICES,
        iw::READ_LINK,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        READ_DRIVER,
        curl::READ_PROBE,
    ],
    changes: &[
        Change::high(
            Allow::File { path: "/etc/NetworkManager/system-connections/*.nmconnection" },
            "writes the uplink's profile: which Wi-Fi to join, its password, and how to get an address",
        ),
        Change::high(RELOAD, "makes NetworkManager read its profile files again; a new profile may join at once"),
        Change::high(BRING_UP, "joins the Wi-Fi again: the internet drops while it joins and gets an address"),
        Change::high(super::AUTOCONNECT, "stops the Wi-Fi profile from joining by itself when the uplink moves to another way, or lets it again on undo"),
        Change::high(super::TAKE_DOWN, "leaves the other Wi-Fi when the uplink moves to another way: the internet goes through the new one"),
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which joins the Wi-Fi", install: "apt install network-manager" },
        Need { thing: Thing::Program("iw"), why: "tells the client radio from the home access point", install: "apt install iw" },
    ],
    source: file!(),
};

pub struct WifiClient;

/// How the other network is protected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Security {
    /// WPA2 with a password (`wpa-psk`).
    #[default]
    #[serde(rename = "wpa2")]
    Wpa2,
    /// WPA3 with a password (`sae`).
    #[serde(rename = "wpa3")]
    Wpa3,
    /// No password (hotels often; a sign-in page usually follows).
    #[serde(rename = "open")]
    Open,
}

impl Security {
    fn value(self) -> &'static str {
        match self {
            Security::Wpa2 => "wpa2",
            Security::Wpa3 => "wpa3",
            Security::Open => "open",
        }
    }

    /// NetworkManager's `key-mgmt` for it (none for an open network).
    fn key_mgmt(self) -> Option<&'static str> {
        match self {
            Security::Wpa2 => Some("wpa-psk"),
            Security::Wpa3 => Some("sae"),
            Security::Open => None,
        }
    }

    fn from_key_mgmt(text: &str) -> Security {
        match text {
            "sae" => Security::Wpa3,
            "" | "none" => Security::Open,
            _ => Security::Wpa2,
        }
    }
}

/// The name of the network to join, an SSID (the same idea as the wireless
/// network's `Ssid`), narrowed to what NetworkManager's keyfile reads back
/// exactly as written: 1 to 32 bytes of plain printable ASCII, without `\`
/// or `;` (it treats them specially in that field) and without a space at
/// either end. Once the one SSID type lives in `net.rs` (round-3 judging,
/// CD3-13; asked of its owner), this becomes its keyfile constructor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct KeyfileSsid(String);

impl KeyfileSsid {
    pub fn parse(text: &str) -> Result<KeyfileSsid, String> {
        let plain = text.bytes().all(|b| (0x20..0x7f).contains(&b) && b != b'\\' && b != b';');
        if text.is_empty() || text.len() > NAME_MOST_BYTES || !plain || text.starts_with(' ') || text.ends_with(' ') {
            return Err(format!(
                "The Wi-Fi network's name must be 1 to {NAME_MOST_BYTES} plain characters (letters, digits, spaces and punctuation except \\ and ;), not starting or ending with a space."
            ));
        }
        Ok(KeyfileSsid(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for KeyfileSsid {
    type Error = String;
    fn try_from(text: String) -> Result<KeyfileSsid, String> {
        if text.is_empty() {
            Ok(KeyfileSsid::default())
        } else {
            KeyfileSsid::parse(&text)
        }
    }
}

impl From<KeyfileSsid> for String {
    fn from(name: KeyfileSsid) -> String {
        name.0
    }
}

/// This way's own settings. Stored in `uplink.json` under `way_settings`
/// (owner-only: it holds the password).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    /// The NetworkManager profile (`guest-a9000`; a new one is
    /// `wick-uplink-wifi`).
    pub profile: String,
    /// The client radio (`wlx020000000a90`).
    #[serde(default, skip_serializing_if = "IfName::is_empty")]
    pub interface: IfName,
    /// The network to join.
    pub network: KeyfileSsid,
    pub security: Security,
    /// Its password; empty when wickd does not know it.
    pub password: Passphrase,
    /// The owner typed a password in this change (so the file is written
    /// again even if nothing else changed). Never stored.
    #[serde(skip)]
    pub password_typed: bool,
}

/// What only this way needs from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The profile from NetworkManager's list, when it exists.
    pub profile: Option<Profile>,
    /// The client radio it uses.
    pub interface: Option<String>,
    /// The profile's plain fields as NetworkManager printed them.
    pub fields: std::collections::BTreeMap<String, String>,
    /// Radios in access-point mode (the home Wi-Fi): never an uplink.
    pub access_points: Vec<String>,
    /// Radios in client mode.
    pub clients: Vec<String>,
    /// The interface holds a road to the internet now.
    pub has_default: bool,
}

/// The profile a new uplink gets when none exists yet.
const NEW_PROFILE: &str = "wick-uplink-wifi";

/// The profile this way drives: the one in its own settings, or the active
/// Wi-Fi client profile with the road to the internet.
fn choose(own: &Own, profiles: &[Profile], clients: &[String], defaults: &[String]) -> Option<Profile> {
    let wanted = if own.profile.is_empty() { None } else { Some(own.profile.as_str()) };
    if let Some(name) = wanted {
        return profiles.iter().find(|p| p.name == name).cloned();
    }
    let on_client = |p: &&Profile| p.kind == WIFI && p.active && p.device.as_ref().is_some_and(|d| clients.contains(d));
    let mut found: Vec<&Profile> = profiles.iter().filter(on_client).collect();
    found.sort_by_key(|p| !p.device.as_ref().is_some_and(|d| defaults.contains(d)));
    found.first().map(|p| (*p).clone())
}

impl Way<Uplink> for WifiClient {
    type Own = Own;
    type Facts = Facts;
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = vec![nmcli::list(), nmcli::device_list(), iw::devices(), ip::addresses(), ip::routes_v4(), ip::routes_v6()];
        looks.extend(tether_looks(seen));
        if let Some(profile) = &facts.profile {
            looks.push(nmcli::show(PROFILE_FIELDS, &profile.name));
        }
        if let Some(interface) = &facts.interface {
            looks.push(nmcli::device(interface));
            looks.push(iw::link(interface));
            if settings.check_internet {
                looks.push(check_look(settings, interface));
            }
        }
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let mut seen = Seen { medium: "Wi-Fi".into(), source: "NetworkManager (nmcli), iw and ip".into(), ..Seen::default() };
        let mut facts = Facts::default();
        see_ports(&mut seen, answers);
        see_tethers(&mut seen, answers);
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        facts.access_points = radios.iter().filter(|r| r.is_access_point()).map(|r| r.interface.clone()).collect();
        facts.clients = radios.iter().filter(|r| r.kind == "managed").map(|r| r.interface.clone()).collect();
        let profiles = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
        let defaults = default_route_devices(answers);
        facts.profile = choose(own, &profiles, &facts.clients, &defaults);
        let interface = if own.interface.is_empty() {
            facts.profile.as_ref().and_then(|p| p.device.clone()).or_else(|| facts.clients.first().cloned())
        } else {
            Some(own.interface.to_string())
        };
        facts.interface = interface.filter(|i| crate::net::is_interface_name(i));
        seen.profile = facts.profile.as_ref().map(|p| p.name.clone());
        if facts.profile.is_none() {
            seen.notes.push("No Wi-Fi client profile is active, so the router is not joined to another Wi-Fi now.".to_string());
        }
        if let Some(interface) = facts.interface.clone() {
            facts.has_default = defaults.contains(&interface);
            see_interface(&mut seen, settings, &interface, answers);
        }
        if let Some(profile) = &facts.profile {
            match answers.get(&nmcli::show(PROFILE_FIELDS, &profile.name)) {
                Some(Answer::Text(text)) => {
                    facts.fields = nmcli::parse_fields(text);
                    seen.fixed = Some(facts.fields.get("ipv4.method").is_some_and(|m| m == "manual"));
                }
                Some(Answer::Failed(why)) => seen.notes.push(format!("The profile {} could not be read: {why}", profile.name)),
                _ => {}
            }
        }
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.profile.as_ref().is_some_and(|p| p.kind == WIFI && p.active) && facts.has_default
    }

    fn adopt(&self, _seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let get = |key: &str| facts.fields.get(key).cloned().unwrap_or_default();
        let own = Own {
            profile: facts.profile.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
            interface: facts.interface.as_deref().and_then(|i| IfName::parse(i).ok()).unwrap_or_default(),
            network: KeyfileSsid::parse(&get("802-11-wireless.ssid")).unwrap_or_default(),
            security: Security::from_key_mgmt(&get("802-11-wireless-security.key-mgmt")),
            password: Passphrase::default(),
            password_typed: false,
        };
        (settings_from_profile(&facts.fields), own)
    }

    fn fields(&self, own: &Own) -> Vec<Field> {
        vec![
            Field::new(
                "wifi_network",
                "Wi-Fi network to join",
                "SSID (station / client mode)",
                "The name of the other Wi-Fi network, exactly as a phone shows it: the hotel's, the café's, your phone's hotspot.",
                FieldKind::Text { max_len: NAME_MOST_BYTES },
                own.network.as_str(),
            ),
            Field::new(
                "wifi_security",
                "Its security",
                "WPA2-PSK, WPA3-SAE or open",
                "How that network is protected. Most ask for a password with WPA2. Open networks have no password and usually a sign-in page.",
                FieldKind::Choice {
                    options: vec![
                        Choice::new("wpa2", "WPA2 (password)"),
                        Choice::new("wpa3", "WPA3 (password)"),
                        Choice::new("open", "Open (no password)"),
                    ],
                },
                own.security.value(),
            ),
            Field::new(
                "wifi_password",
                "Its password",
                "WPA passphrase (8 to 63 characters)",
                "The other network's password. Leave empty to keep the current one. It is kept only in this router's own files, readable by their owner alone.",
                FieldKind::Secret { max_len: 63 },
                "",
            ),
        ]
    }

    fn take(&self, own: &mut Own, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(name) = changes.get("wifi_network") {
            match KeyfileSsid::parse(name) {
                Ok(name) => own.network = name,
                Err(why) => problems.push(Problem::about("wifi_network", why)),
            }
        }
        match changes.get("wifi_security") {
            Some("wpa2") => own.security = Security::Wpa2,
            Some("wpa3") => own.security = Security::Wpa3,
            Some("open") => own.security = Security::Open,
            _ => {}
        }
        if let Some(password) = changes.get("wifi_password") {
            match Passphrase::parse(password) {
                Ok(password) => {
                    own.password = password;
                    own.password_typed = true;
                }
                Err(why) => problems.push(Problem::about("wifi_password", why)),
            }
        }
        problems
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems = Vec::new();
        let Some(interface) = &facts.interface else {
            return vec![Problem::general("There is no Wi-Fi client radio to join another network with: the uplink needs a radio of its own (a USB Wi-Fi adapter), apart from the home Wi-Fi's.")];
        };
        if facts.access_points.contains(interface) {
            problems.push(Problem::general(format!(
                "{interface} is the home Wi-Fi's access point; joining another network needs a second radio."
            )));
        }
        let profile = facts.profile.as_ref().map_or(NEW_PROFILE.to_string(), |p| p.name.clone());
        if !is_safe_profile_name(&profile) {
            problems.push(Problem::general(format!(
                "The profile \"{profile}\" has a name this page does not put in a file name or on a command line (letters, digits, ., _, - and @ only)."
            )));
        }
        if let Some(p) = &facts.profile {
            if p.kind != WIFI {
                problems.push(Problem::general(format!("The profile {} is not a Wi-Fi profile ({}).", p.name, p.kind)));
            }
            if p.filename.as_deref() != Some(keyfile::path(&p.name).as_str()) {
                problems.push(Problem::general(format!(
                    "The profile {} is not kept in {}, the one file this way writes ({}). Change it in NetworkManager directly.",
                    p.name,
                    keyfile::path(&p.name),
                    p.filename.as_deref().map_or("NetworkManager keeps it only in memory".to_string(), |f| format!("it is in {f}"))
                )));
            }
        }
        if !problems.is_empty() || !rewrites(new, own, facts) {
            return problems;
        }
        if own.network.as_str().is_empty() {
            problems.push(Problem::about("wifi_network", "Give the name of the Wi-Fi network to join."));
        }
        if own.security != Security::Open && own.password.is_empty() {
            problems.push(Problem::about(
                "wifi_password",
                format!("NetworkManager keeps the password of {profile} to itself, and this way writes the whole profile file: type the Wi-Fi password once to change this uplink."),
            ));
        }
        problems
    }

    /// Hand the uplink to another way (a cable, a login on the cable):
    /// leave the other Wi-Fi and keep its profile, with its password, for
    /// a return ([`super::park_profile`]).
    fn stop(&self, settings: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Step> {
        facts.profile.as_ref().map(|p| super::park_profile(p, "the other Wi-Fi", settings)).unwrap_or_default()
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let Some(interface) = &facts.interface else { return Plan::empty() };
        if !rewrites(new, own, facts) {
            return Plan::empty();
        }
        let profile = facts.profile.as_ref().map_or(NEW_PROFILE.to_string(), |p| p.name.clone());
        let uuid = facts.fields.get("connection.uuid").filter(|u| is_uuid(u)).cloned();
        let Some(file) = profile_file(&profile, uuid.as_deref(), interface, new, own) else { return Plan::empty() };
        let path = keyfile::path(&profile);
        let secret = own.password.expose();
        let write = Command::write_file(&path, file).hiding(secret).hiding(&keyfile::escape(secret));
        let wait = new.tuning.get(&JOIN_SECONDS).to_string();
        let up = Command::program_with("nmcli", ["--wait", &wait, "connection", "up", &profile].map(String::from).to_vec());
        let reload = Command::program("nmcli", &["connection", "reload"]);
        let mut step = Step::new(format!(
            "Join the Wi-Fi network \"{}\" on {interface} (profile {profile}) and bring the uplink up",
            own.network.as_str()
        ))
        .run(write)
        .run(reload.clone())
        .run(up.clone())
        .undo(reload);
        if facts.profile.as_ref().is_some_and(|p| p.active) {
            step = step.undo(up);
        }
        Plan::new(vec![step.notice(notice(seen))])
    }
}

/// Must the profile file be written? When anything it holds differs from
/// what NetworkManager shows now, when the owner typed a password, or when
/// there is no profile yet.
fn rewrites(new: &Settings, own: &Own, facts: &Facts) -> bool {
    let Some(_) = &facts.profile else { return !own.network.as_str().is_empty() };
    let get = |key: &str| facts.fields.get(key).cloned().unwrap_or_default();
    let same_network = get("802-11-wireless.ssid") == own.network.as_str();
    let same_security = Security::from_key_mgmt(&get("802-11-wireless-security.key-mgmt")) == own.security;
    let same_radio = own.interface.is_empty() || get("connection.interface-name") == own.interface.as_str();
    own.password_typed || !same_network || !same_security || !same_radio || !profile_matches(new, &facts.fields)
}

/// The whole profile file, from checked values only. A profile that exists
/// keeps its id (`uuid`); a new one has none written, and NetworkManager
/// makes it from the file's path.
fn profile_file(profile: &str, uuid: Option<&str>, interface: &str, s: &Settings, own: &Own) -> Option<String> {
    let mut file = Keyfile::new(
        "Written by wick-router (uplink, someone else's Wi-Fi). Every value comes from a checked setting; the plan showed this whole file.",
    )
    .group("connection")
    .set("id", profile);
    if let Some(uuid) = uuid {
        file = file.set("uuid", uuid);
    }
    file = file
        .set("type", "wifi")
        .set("interface-name", interface)
        .set("autoconnect", "true")
        .group("wifi")
        .set("mode", "infrastructure")
        .set("ssid", own.network.as_str());
    if let Some(key_mgmt) = own.security.key_mgmt() {
        file = file.group("wifi-security").set("key-mgmt", key_mgmt).set("psk", own.password.expose());
    }
    let no_name = super::SEND_NO_HOSTNAME;
    ipv4_group(file, s)?.group("ipv6").set("method", "auto").set("addr-gen-mode", "stable-privacy").set(no_name.0, no_name.1).render()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    fn says(proposal: &Proposal) -> String {
        proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_boards_hotel_wifi_is_adopted_without_its_password() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("wifi-client"));
        let settings = concept.settings();
        for expected in [
            "\"profile\": \"guest-a9000\"",
            "\"interface\": \"wlx020000000a90\"",
            "\"network\": \"Hotel-Guest\"",
            "\"security\": \"wpa2\"",
            "\"password\": \"\"",
            "\"check_internet\": false",
        ] {
            assert!(settings.contains(expected), "{expected} in {settings}");
        }
    }

    #[test]
    fn the_page_shows_the_hotel_link_its_signal_and_double_nat() {
        let text = adopted().page().labels().join("\n");
        for expected in [
            "wlx020000000a90 (Wi-Fi)",
            "guest-a9000",
            "192.168.10.212/22",
            "192.168.8.1",
            "Hotel-Guest",
            "-63 dBm",
            "lent for 3600 s",
            "double NAT",
            "not checked",
            "Turn on \"Check the internet\"",
        ] {
            assert!(text.contains(expected), "{expected} in {text}");
        }
    }

    #[test]
    fn the_internet_check_runs_only_when_turned_on_and_says_where_it_goes() {
        let mut concept = adopted();
        assert!(!concept.look(&mut |way, look| Simulated::new().look(way, look)).iter().any(|(l, _)| l.shown().starts_with("curl")));
        let text = concept.settings().replace("\"check_internet\": false", "\"check_internet\": true");
        assert!(concept.load(&text).is_ok());
        let answers = concept.look(&mut |way, look| Simulated::new().look(way, look));
        let check = answers.iter().find(|(l, _)| l.shown().starts_with("curl"));
        assert!(check.is_some_and(|(l, _)| l.shown().contains("--interface wlx020000000a90")));
        let page = concept.page().labels().join("\n");
        assert!(
            page.contains("Works: the check address answered") && page.contains("asks http://connectivitycheck.gstatic.com/generate_204"),
            "{page}"
        );
    }

    #[test]
    fn a_sign_in_page_is_reported_with_where_it_points() {
        let mut concept = adopted();
        let text = concept.settings().replace("\"check_internet\": false", "\"check_internet\": true");
        assert!(concept.load(&text).is_ok());
        let portal = |way: &WayAbout, look: &Look| match look {
            Look::Command { program, .. } if program == "curl" => Answer::Text("302 http://portal.hotel.example/login\n".into()),
            _ => Simulated::new().look(way, look),
        };
        concept.look(&mut { portal });
        assert!(concept
            .page()
            .labels()
            .join("\n")
            .contains("A sign-in page is in the way (the network answered 302 and points to http://portal.hotel.example/login)"));
    }

    #[test]
    fn changing_the_adopted_profile_asks_for_its_password_once() {
        let proposal = propose(
            &adopted(),
            &[("addressing", "fixed"), ("address", "192.168.10.50/22"), ("gateway", "192.168.8.1"), ("name_servers", "192.168.8.1")],
        );
        assert!(says(&proposal).contains("type the Wi-Fi password once"), "{}", says(&proposal));
        let quiet = propose(&adopted(), &[("check_internet", "on")]);
        assert!(quiet.is_ready() && quiet.plan().is_empty(), "turning on the check rewrites nothing and needs no password");
    }

    #[test]
    fn joining_writes_the_whole_profile_owner_only_and_never_shows_the_password() {
        let secret = "corr\\ect horse; battery";
        let proposal = propose(&adopted(), &[("wifi_network", "Cafe Free"), ("wifi_password", secret)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert!(shown[0].starts_with("write /etc/NetworkManager/system-connections/guest-a9000.nmconnection:"));
        for line in [
            "id=guest-a9000",
            "uuid=00000000-0000-4000-8000-000000000002",
            "interface-name=wlx020000000a90",
            "ssid=Cafe Free",
            "key-mgmt=wpa-psk",
            "psk=(hidden)",
            "method=auto",
        ] {
            assert!(shown[0].contains(line), "{line} in {}", shown[0]);
        }
        assert_eq!(shown[1..], ["nmcli connection reload", "nmcli --wait 15 connection up guest-a9000"]);
        assert_eq!(
            step.undo.iter().map(Command::shown).collect::<Vec<_>>(),
            ["nmcli connection reload", "nmcli --wait 15 connection up guest-a9000"]
        );
        assert!(step.commands[0].holds_a_secret(), "the file is written owner-only");
        let everything = format!("{shown:?} {:?} {:?}", proposal.plan(), adopted().page().labels());
        assert!(!everything.contains("battery") && !everything.contains("horse"), "the password is never shown");
        assert_eq!(proposal.impact(), Impact::High);
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("no second uplink")));
    }

    #[test]
    fn the_password_never_reaches_a_command_line_or_the_form() {
        let proposal = propose(&adopted(), &[("wifi_password", "hunter2hunter2")]);
        for step in &proposal.plan().steps {
            for command in &step.commands {
                if let Command::Run { args, .. } = command {
                    assert!(args.iter().all(|a| !a.contains("hunter2")));
                }
            }
        }
        let form = WifiClient.fields(&Own { password: Passphrase::parse("hunter2hunter2").unwrap_or_default(), ..Own::default() });
        assert!(form.iter().all(|f| !f.value.contains("hunter2")));
    }

    #[test]
    fn a_name_that_could_break_the_file_is_refused() {
        for bad in ["Cafe;x", "a\\b", " lead", "", &"x".repeat(33), "Café"] {
            assert!(KeyfileSsid::parse(bad).is_err(), "{bad:?}");
        }
        assert!(KeyfileSsid::parse("Hotel-Guest 5G").is_ok());
    }

    #[test]
    fn the_home_access_point_is_never_the_uplink() {
        let mut facts = Facts { interface: Some("wlp3s0".into()), access_points: vec!["wlp3s0".into()], ..Facts::default() };
        facts.profile = None;
        let problems = WifiClient.check(&Settings::default(), &Settings::default(), &Own::default(), &Seen::default(), &facts);
        assert!(problems.iter().any(|p| p.says.contains("home Wi-Fi's access point")));
    }

    #[test]
    fn an_open_network_needs_no_password_and_writes_no_security_group() {
        let proposal = propose(&adopted(), &[("wifi_network", "Lobby"), ("wifi_security", "open")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let file = proposal.plan().steps[0].commands[0].shown();
        assert!(!file.contains("[wifi-security]") && file.contains("ssid=Lobby"));
    }

    #[test]
    fn a_fixed_address_goes_into_the_file_with_its_gateway_and_name_servers() {
        let typed = [
            ("wifi_password", "example-hotel-pass"),
            ("addressing", "fixed"),
            ("address", "192.168.10.50/22"),
            ("gateway", "192.168.8.1"),
            ("name_servers", "192.168.8.1 9.9.9.9"),
        ];
        let proposal = propose(&adopted(), &typed);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let file = proposal.plan().steps[0].commands[0].shown();
        assert!(file.contains("method=manual\naddress1=192.168.10.50/22\ngateway=192.168.8.1\ndns=192.168.8.1;9.9.9.9;"), "{file}");
    }
}
