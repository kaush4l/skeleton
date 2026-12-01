//! The cable way of running the uplink: a NetworkManager Ethernet profile.
//!
//! In plain words: a cable runs from the provider's box into one of the
//! router's Ethernet ports, and NetworkManager keeps a profile for that port
//! that says how to get an address on it: ask for one (DHCP) or use the one
//! typed in.
//!
//! Which profile: the one named in this way's own settings (`uplink.json`,
//! `way_settings`), or, the first time, the active Ethernet profile that
//! holds the road to the internet. The board has two Ethernet ports (`end0`
//! and a USB one) and no cable in either, so this way is not in use there;
//! its plans are tested with hand-written answers.
//!
//! What it reads: the profile list and device list, the profile's address
//! fields (`nmcli -t -f ... connection show <profile>`), the device's
//! addresses and DHCP answer, `ip -j addr`, the IPv4 routes, and the internet
//! check when it is on.
//!
//! What Apply does, as one step: `nmcli connection modify <profile>
//! ipv4.method ... ipv4.addresses ... ipv4.gateway ... ipv4.dns ...` and
//! `nmcli --wait <s> connection up <profile>`, which must bring the uplink up
//! within the time limit or the step fails. Undo sets the four fields back
//! exactly as they were read and brings the profile up again. There is no
//! secret here, so `nmcli connection modify` is safe to use.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{
    check_look, default_route_devices, notice, profile_matches, see_interface, settings_from_profile, Seen, Settings, Uplink, BRING_UP,
    JOIN_SECONDS, PROFILE_FIELDS, READ_PROFILE,
};
use crate::address_plan::Prefix;
use crate::net::IfName;
use crate::programs::nmcli::{self, Profile};
use crate::programs::{curl, ip};

/// NetworkManager's name for an Ethernet profile's type.
const ETHERNET: &str = "802-3-ethernet";

/// The ways NetworkManager can get an IPv4 address that this way can put
/// back on undo.
const METHODS: &[&str] = &["auto", "manual", "disabled", "link-local"];

pub const WAY: WayAbout = WayAbout {
    job: "uplink",
    id: "cable",
    title: "Cable (NetworkManager Ethernet profile)",
    trade_off: "The steadiest road: a cable from the provider's box into an Ethernet port, nothing to join and no password; it needs a cable, and each change brings the port up again (a few seconds without internet).",
    reads: &[nmcli::READ_LIST, nmcli::READ_DEVICE_LIST, nmcli::READ_DEVICE, READ_PROFILE, ip::READ_ADDRESSES, ip::READ_ROUTES_V4, curl::READ_PROBE],
    changes: &[
        Change::high(
            Allow::Program {
                program: "nmcli",
                args: &["connection", "modify", "*", "ipv4.method", "*", "ipv4.addresses", "?", "ipv4.gateway", "?", "ipv4.dns", "?"],
            },
            "sets how the uplink gets its address; a wrong address or next router cuts the internet",
        ),
        Change::high(BRING_UP, "brings the uplink up again: the internet drops while it comes up"),
    ],
    needs: &[Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the uplink", install: "apt install network-manager" }],
    source: file!(),
};

pub struct Cable;

/// This way's own settings: which profile, on which port. Adopted the first
/// time; changed by editing `uplink.json` (moving the uplink to another
/// port is a bigger change than one plan).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub profile: String,
    #[serde(default, skip_serializing_if = "IfName::is_empty")]
    pub interface: IfName,
}

/// What only this way needs from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The profile it drives, from the list, if there is one.
    pub profile: Option<Profile>,
    /// Its interface.
    pub interface: Option<String>,
    /// The profile's address fields as NetworkManager printed them.
    pub fields: BTreeMap<String, String>,
    /// Ethernet ports NetworkManager knows, with their state.
    pub ports: Vec<(String, String)>,
    /// The profile's interface holds a road to the internet now.
    pub has_default: bool,
}

/// The IPv4 part of a profile as it was read, checked, so undo can put it
/// back exactly and nothing odd lands on a command line.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ipv4Now {
    method: String,
    addresses: Vec<Prefix>,
    gateway: Option<Ipv4Addr>,
    dns: Vec<Ipv4Addr>,
}

impl Ipv4Now {
    fn read(fields: &BTreeMap<String, String>) -> Option<Ipv4Now> {
        let get = |key: &str| fields.get(key).map(|v| v.trim().to_string()).unwrap_or_default();
        let method = get("ipv4.method");
        if !METHODS.contains(&method.as_str()) {
            return None;
        }
        let list = |text: String| -> Option<Vec<String>> {
            Some(text.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect())
        };
        let addresses = list(get("ipv4.addresses"))?.iter().map(|a| Prefix::parse(a).ok()).collect::<Option<Vec<_>>>()?;
        let gateway = match get("ipv4.gateway").as_str() {
            "" | "--" => None,
            text => Some(text.parse().ok()?),
        };
        let dns = list(get("ipv4.dns"))?.iter().map(|d| d.parse().ok()).collect::<Option<Vec<_>>>()?;
        Some(Ipv4Now { method, addresses, gateway, dns })
    }

    /// The four values for `nmcli connection modify`, in order.
    fn values(&self) -> [String; 4] {
        let join = |list: Vec<String>| list.join(",");
        [
            self.method.clone(),
            join(self.addresses.iter().map(Prefix::to_string).collect()),
            self.gateway.map(|g| g.to_string()).unwrap_or_default(),
            join(self.dns.iter().map(Ipv4Addr::to_string).collect()),
        ]
    }

    fn from_settings(s: &Settings) -> Ipv4Now {
        if s.fixed {
            Ipv4Now { method: "manual".into(), addresses: s.address.into_iter().collect(), gateway: s.gateway, dns: s.name_servers.clone() }
        } else {
            Ipv4Now { method: "auto".into(), addresses: Vec::new(), gateway: None, dns: Vec::new() }
        }
    }
}

/// The profile this way drives: the one in its own settings, or the active
/// Ethernet profile with the road to the internet.
fn choose(own: &Own, profiles: &[Profile], defaults: &[String]) -> Option<Profile> {
    if !own.profile.is_empty() {
        return profiles.iter().find(|p| p.name == own.profile).cloned();
    }
    let ethernet = profiles.iter().filter(|p| p.kind == ETHERNET && p.active);
    let mut ethernet: Vec<&Profile> = ethernet.collect();
    ethernet.sort_by_key(|p| !p.device.as_ref().is_some_and(|d| defaults.contains(d)));
    ethernet.first().map(|p| (*p).clone())
}

impl Way<Uplink> for Cable {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = vec![nmcli::list(), nmcli::device_list(), ip::addresses(), ip::routes_v4()];
        if let (Some(profile), Some(interface)) = (&facts.profile, &facts.interface) {
            looks.push(nmcli::show(PROFILE_FIELDS, &profile.name));
            looks.push(nmcli::device(interface));
            if settings.check_internet {
                looks.push(check_look(settings, interface));
            }
        }
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let mut seen = Seen { medium: "a cable".into(), source: "NetworkManager (nmcli) and ip".into(), ..Seen::default() };
        let mut facts = Facts::default();
        let profiles = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
        let devices = answers.text(&nmcli::device_list()).map(nmcli::parse_device_list).unwrap_or_default();
        facts.ports = devices.iter().filter(|d| d.kind == "ethernet").map(|d| (d.interface.clone(), d.state.clone())).collect();
        let defaults = default_route_devices(answers);
        facts.profile = choose(own, &profiles, &defaults);
        let Some(profile) = facts.profile.clone() else {
            let ports: Vec<String> = facts.ports.iter().map(|(port, state)| format!("{port} ({state})")).collect();
            seen.notes.push(format!(
                "No Ethernet profile is active, so there is no cable uplink now. Ethernet ports: {}.",
                if ports.is_empty() { "none".into() } else { ports.join(", ") }
            ));
            return (seen, facts);
        };
        let interface = if own.interface.is_empty() { profile.device.clone() } else { Some(own.interface.to_string()) };
        facts.interface = interface.clone().filter(|i| crate::net::is_interface_name(i));
        seen.profile = Some(profile.name.clone());
        if let Some(interface) = &facts.interface {
            facts.has_default = defaults.contains(interface);
            see_interface(&mut seen, settings, interface, answers);
        }
        match answers.get(&nmcli::show(PROFILE_FIELDS, &profile.name)) {
            Some(Answer::Text(text)) => {
                facts.fields = nmcli::parse_fields(text);
                seen.fixed = Some(facts.fields.get("ipv4.method").is_some_and(|m| m == "manual"));
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The profile {} could not be read: {why}", profile.name)),
            _ => {}
        }
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.profile.as_ref().is_some_and(|p| p.kind == ETHERNET && p.active) && facts.has_default
    }

    fn adopt(&self, _seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let settings = settings_from_profile(&facts.fields);
        let own = Own {
            profile: facts.profile.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
            interface: facts.interface.as_deref().and_then(|i| IfName::parse(i).ok()).unwrap_or_default(),
        };
        (settings, own)
    }

    fn check(&self, _old: &Settings, _new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let Some(profile) = &facts.profile else {
            let ports: Vec<&str> = facts.ports.iter().map(|(p, _)| p.as_str()).collect();
            return vec![Problem::general(format!(
                "There is no cable uplink to change: no Ethernet profile is active. Plug the provider's cable into one of the Ethernet ports ({}); NetworkManager then makes a profile this page can change.",
                if ports.is_empty() { "this router has none".to_string() } else { ports.join(", ") }
            ))];
        };
        let mut problems = Vec::new();
        if profile.kind != ETHERNET {
            problems.push(Problem::general(format!(
                "The profile {} is not an Ethernet profile ({}); the cable way only changes Ethernet profiles.",
                profile.name, profile.kind
            )));
        }
        if !wifi_safe_name(&profile.name) {
            problems.push(Problem::general(format!(
                "The profile \"{}\" has a name this page does not put on a command line (letters, digits, ., _, - and @ only). Rename it in NetworkManager, or set way_settings.profile in uplink.json.",
                profile.name
            )));
        }
        if facts.interface.is_none() {
            problems.push(Problem::general("The uplink's port could not be found; set way_settings.interface in uplink.json."));
        }
        if !own.profile.is_empty() && own.profile != profile.name {
            problems.push(Problem::general("The profile in uplink.json was not found."));
        }
        if Ipv4Now::read(&facts.fields).is_none() {
            problems.push(Problem::general(format!(
                "The address fields of {} could not be read (or hold something this way could not put back), so a change could not be undone. Nothing can be planned until they can.",
                profile.name
            )));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let (Some(profile), Some(before)) = (&facts.profile, Ipv4Now::read(&facts.fields)) else { return Plan::empty() };
        if profile_matches(new, &facts.fields) {
            return Plan::empty();
        }
        let wait = new.tuning.get(&JOIN_SECONDS).to_string();
        let modify = |ipv4: &Ipv4Now| {
            let [method, addresses, gateway, dns] = ipv4.values();
            let args = [
                "connection",
                "modify",
                &profile.name,
                "ipv4.method",
                &method,
                "ipv4.addresses",
                &addresses,
                "ipv4.gateway",
                &gateway,
                "ipv4.dns",
                &dns,
            ];
            Command::program_with("nmcli", args.map(String::from).to_vec())
        };
        let up = Command::program_with("nmcli", ["--wait", &wait, "connection", "up", &profile.name].map(String::from).to_vec());
        let says = if new.fixed {
            format!(
                "Give the uplink ({}) the fixed address {} and bring it up again",
                profile.name,
                new.address.map(|a| a.to_string()).unwrap_or_default()
            )
        } else {
            format!("Let the uplink ({}) ask its network for an address and bring it up again", profile.name)
        };
        let step =
            Step::new(says).run(modify(&Ipv4Now::from_settings(new))).run(up.clone()).undo(modify(&before)).undo(up).notice(notice(seen));
        Plan::new(vec![step])
    }
}

/// A profile name that fits the declaration's `*`: letters, digits, `.`,
/// `_`, `-` and `@`, at most 64, not starting with `-`.
pub(crate) fn wifi_safe_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name != "."
        && name != ".."
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    const WIRED_LIST: &str = "# synthetic: a cable in end0, its profile active with the road to the internet\nWired connection 1:e881caf2-0948-3f26-ae3e-afe7d5699538:802-3-ethernet:end0:yes:\nwick-lan:5efa33c4-9941-492d-bf2e-bc0134d01416:bridge:br-wick:yes:/etc/NetworkManager/system-connections/wick-lan.nmconnection\n";
    const WIRED_FIELDS: &str = "# synthetic\nconnection.id:wired-uplink\nconnection.type:802-3-ethernet\nconnection.interface-name:end0\nipv4.method:auto\nipv4.addresses:\nipv4.gateway:\nipv4.dns:\n";
    const WIRED_DEVICE: &str = "# synthetic\nGENERAL.STATE:100 (connected)\nGENERAL.CONNECTION:wired-uplink\nIP4.ADDRESS[1]:198.51.100.20/24\nIP4.GATEWAY:198.51.100.1\nIP4.DNS[1]:198.51.100.1\nDHCP4.OPTION[1]:dhcp_lease_time = 86400\n";
    const WIRED_ROUTES: &str = r#"[{"dst":"default","gateway":"198.51.100.1","dev":"end0","protocol":"dhcp","metric":100,"flags":[]},{"dst":"10.77.0.0/24","dev":"br-wick","protocol":"kernel","scope":"link","flags":[]}]"#;

    /// A board with a cable in `end0` (hand-written answers; the real board
    /// has no cable), named `wired-uplink`.
    fn wired(way: &WayAbout, look: &Look) -> Answer {
        let list = WIRED_LIST.replace("Wired connection 1", "wired-uplink");
        match look {
            _ if look == &nmcli::list() => Answer::Text(list),
            _ if look == &nmcli::show(PROFILE_FIELDS, "wired-uplink") => Answer::Text(WIRED_FIELDS.into()),
            _ if look == &nmcli::device("end0") => Answer::Text(WIRED_DEVICE.into()),
            _ if look == &ip::routes_v4() => Answer::Text(WIRED_ROUTES.into()),
            _ => Simulated::new().look(way, look),
        }
    }

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut wired);
        concept.look(&mut wired);
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    #[test]
    fn a_cable_with_the_road_to_the_internet_is_adopted() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("cable"));
        let settings = concept.settings();
        assert!(settings.contains("\"profile\": \"wired-uplink\"") && settings.contains("\"interface\": \"end0\""), "{settings}");
        let page = concept.page().labels().join("\n");
        assert!(page.contains("198.51.100.20/24") && page.contains("automatic (DHCP), lent for 86400 s"), "{page}");
    }

    #[test]
    fn a_fixed_address_is_set_with_nmcli_and_undone_to_what_was_read() {
        let proposal = propose(
            &adopted(),
            &[("addressing", "fixed"), ("address", "198.51.100.20/24"), ("gateway", "198.51.100.1"), ("name_servers", "9.9.9.9")],
        );
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert_eq!(
            shown,
            [
                "nmcli connection modify wired-uplink ipv4.method manual ipv4.addresses 198.51.100.20/24 ipv4.gateway 198.51.100.1 ipv4.dns 9.9.9.9",
                "nmcli --wait 15 connection up wired-uplink",
            ]
        );
        let undo: Vec<String> = step.undo.iter().map(Command::shown).collect();
        assert_eq!(
            undo,
            [
                "nmcli connection modify wired-uplink ipv4.method auto ipv4.addresses '' ipv4.gateway '' ipv4.dns ''",
                "nmcli --wait 15 connection up wired-uplink"
            ]
        );
        assert_eq!(step.impact(), Impact::High);
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("no second uplink")));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&adopted(), &[("addressing", "automatic")]).plan().is_empty());
        let check = propose(&adopted(), &[("check_internet", "on")]);
        assert!(check.is_ready() && check.plan().is_empty(), "the internet check changes nothing on the machine");
    }

    #[test]
    fn without_a_cable_there_is_nothing_to_change() {
        let board = Simulated::new();
        let mut concept = Concept::new(super::super::Uplink).way(Cable).build();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        let proposal = propose(&concept, &[("addressing", "fixed")]);
        let says: String = proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" ");
        assert!(says.contains("end0, enx020000000e70"), "{says}");
        assert!(concept.page().labels().join("\n").contains("no cable uplink now"));
    }

    #[test]
    fn odd_values_read_from_the_profile_never_reach_a_command_line() {
        let mut fields = BTreeMap::new();
        fields.insert("ipv4.method".to_string(), "auto".to_string());
        fields.insert("ipv4.addresses".to_string(), "--help".to_string());
        assert_eq!(Ipv4Now::read(&fields), None);
        fields.insert("ipv4.addresses".to_string(), "192.0.2.5/24, 198.51.100.7/24".to_string());
        assert_eq!(Ipv4Now::read(&fields).map(|v| v.values()[1].clone()), Some("192.0.2.5/24,198.51.100.7/24".to_string()));
    }
}
