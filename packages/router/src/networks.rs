//! The inside networks: every network behind the router, as read from the
//! machine, the same for every job (ARCH-1; the architect's P-2).
//!
//! In plain words: the home network job makes the streets behind the router
//! (the main one, `home`, and any others: a guest network, a network for
//! things). Every other job that does something per network (lends
//! addresses on it, answers names on it, counts it, walls it in) asks this
//! file which streets there are and what each is called, instead of
//! spelling the main one's name itself. So "which networks are inside, and
//! what restarts with each" is read in one place (A33: what one job leaves
//! for another is named once).
//!
//! What it owns: the names wick gives the networks it makes ([`MAIN`],
//! [`GUEST`]); the other networks found in NetworkManager's profile list
//! ([`OtherNetwork`], [`see_other_networks`]); the inside bridges
//! ([`inside_bridges`]); and the commands that bring networks up again with
//! the access points and the pool's own dnsmasq bound to them
//! ([`restart_networks`], A75, A125), with the words a step says about them.
//!
//! What is read: NetworkManager's profile list (`nmcli`), `ip -j addr`
//! (each bridge's ports), `iw dev` (the access points). What it does:
//! nothing on the machine; it only answers.
//!
//! Expert terms: LAN-side bridges (`br-*`), NetworkManager bridge profiles
//! in shared mode, hostapd access points as bridge ports.

use wick_core::{Allow, Answers, Command, Look};

use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::nmcli::{self, Profile};

pub use crate::programs::dnsmasq::OtherNetwork;

/// The names of one network wick makes: what the owner calls it, its
/// NetworkManager profile and its bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkNames {
    pub name: &'static str,
    pub profile: &'static str,
    pub bridge: &'static str,
}

/// The main home network: the profile `wick-lan` on the bridge `br-wick`.
/// Jobs use it when their settings name none (adopting a machine that has
/// no wick settings yet). The two names stay with the program that makes
/// them (`programs/nmcli.rs`), which the shared folders' code needs too.
pub const MAIN: NetworkNames = NetworkNames { name: "home", profile: nmcli::HOME_PROFILE, bridge: nmcli::HOME_BRIDGE };

/// The guest network: the guest Wi-Fi's hostapd block puts the guest
/// network name into its bridge (`bridge=br-guest`), the guest network job
/// walls it in, and the home network job makes it as any other network
/// (`wick-net-guest`). Named once here, so the three never drift apart.
pub const GUEST: NetworkNames = NetworkNames { name: "guest", profile: "wick-net-guest", bridge: "br-guest" };

/// The short name of the network on `bridge`, as the home network job
/// names its bridges (`br-iot` is `iot`); a bridge it did not make keeps its
/// whole name.
pub fn name_of(bridge: &str) -> &str {
    bridge.strip_prefix(nmcli::NETWORK_BRIDGE_PREFIX).unwrap_or(bridge)
}

/// Reading the profile list, to find the other networks.
pub const READ_NETWORK_LIST: Allow = nmcli::READ_LIST;

/// The question behind [`see_other_networks`]; the bridges' ports and the
/// radios come from `ip -j addr` and `iw dev`.
pub fn other_networks_look() -> Look {
    nmcli::list()
}

/// The other networks wick made, from the answers to
/// [`other_networks_look`], `ip -j addr` and `iw dev`. `Err` with why when
/// the profile list could not be read: then nobody can say there is none.
pub fn see_other_networks(answers: &Answers) -> Result<Vec<OtherNetwork>, String> {
    dnsmasq::see_other_networks(answers)
}

/// The other networks' profiles in the profile list: bridges named
/// `wick-net-<name>`.
pub fn network_profiles(list: &[Profile]) -> Vec<&Profile> {
    nmcli::network_profiles(list)
}

/// The inside bridges: the main network's bridge, then each other
/// network's bridge (round-3 judging NW3-09, CD3-14), each once.
pub fn inside_bridges(home: &str, others: &[OtherNetwork]) -> Vec<String> {
    let mut inside = vec![home.to_string()];
    for other in others.iter().filter(|o| o.bridge != home) {
        if !inside.contains(&other.bridge) {
            inside.push(other.bridge.clone());
        }
    }
    inside
}

/// Bring the main network and every other active network up again, so
/// each network's dnsmasq reads the shared folder as it is now; see
/// [`restart_networks`].
pub fn restart_every_network(home: &SharedHome, others: &[OtherNetwork]) -> Vec<Command> {
    dnsmasq::restart_every_network(home, others)
}

/// Bring these networks up again (the main one when `home` is given, then
/// each active other one), then restart hostapd once for each radio with an
/// access point in any of them, and the address pool's own dnsmasq where it
/// runs.
pub fn restart_networks(home: Option<&SharedHome>, others: &[OtherNetwork]) -> Vec<Command> {
    dnsmasq::restart_networks(home, others)
}

/// The words for a step that restarts the main network and every other
/// active one: `the home network` or `the home network and br-guest`.
pub fn networks_words(others: &[OtherNetwork]) -> String {
    dnsmasq::networks_words(others)
}

/// The start of a notice for a step that restarts the main network and
/// every other active one: `The home network restarts`.
pub fn restart_sentence(others: &[OtherNetwork]) -> String {
    dnsmasq::restart_sentence(others)
}

/// The words for the networks [`restart_networks`] restarts: `the home
/// network`, `br-guest`, or `the home network and br-guest`.
pub fn some_networks_words(home: bool, others: &[OtherNetwork]) -> String {
    dnsmasq::some_networks_words(home, others)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words a job's production code may not spell, because they are
    /// the inside networks' names this module owns.
    const OWN_WORDS: &[&str] = &["\"br-wick\"", "\"br-guest\"", "\"wick-lan\"", "HOME_BRIDGE", "HOME_PROFILE", "GUEST_BRIDGE"];

    /// The job folders this sweep has not reached yet, one commit each
    /// (ARCH-1); empty when it is done.
    const NOT_SWEPT_YET: &[&str] = &[
        "blocklist",
        "guest_network",
        "home_network",
        "ipv6",
        "name_lookup",
        "road_map",
        "time_server",
        "tunnel",
        "usage",
        "wireless_network",
    ];

    /// A file's lines outside tests and comments, with their 0-based
    /// numbers: a `#[cfg(test)]` before a one-line `mod x;` leaves out that
    /// line only; any other starts the tests, which run to the end.
    fn production_lines(text: &str) -> Vec<(usize, &str)> {
        let lines: Vec<&str> = text.lines().collect();
        let mut kept = Vec::new();
        let mut at = 0;
        while at < lines.len() {
            if lines[at].trim() == "#[cfg(test)]" {
                match lines.get(at + 1) {
                    Some(next) if next.trim_end().ends_with(';') => at += 2,
                    _ => break,
                }
                continue;
            }
            if !lines[at].trim().starts_with("//") {
                kept.push((at, lines[at]));
            }
            at += 1;
        }
        kept
    }

    /// Every place in a job's production code that names an inside network
    /// itself, instead of asking this module: `job/file:line: text`.
    fn jobs_naming_the_networks() -> Vec<String> {
        let jobs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/jobs");
        let mut found = Vec::new();
        let mut folders: Vec<_> = std::fs::read_dir(&jobs).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        folders.retain(|p| p.is_dir());
        folders.sort();
        assert!(folders.len() >= 28, "every job folder is read: {}", folders.len());
        for folder in folders {
            let job = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if NOT_SWEPT_YET.contains(&job.as_str()) {
                continue;
            }
            let mut files: Vec<_> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
            files.sort();
            for file in files {
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if !name.ends_with(".rs") || name.ends_with("tests.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                for (at, line) in production_lines(&text) {
                    if OWN_WORDS.iter().any(|word| line.contains(word)) {
                        found.push(format!("{job}/{name}:{}: {}", at + 1, line.trim()));
                    }
                }
            }
        }
        found
    }

    #[test]
    fn no_job_names_an_inside_network_in_its_production_code() {
        let found = jobs_naming_the_networks();
        assert!(
            found.is_empty(),
            "{} places in jobs name an inside network themselves; ask crate::networks (MAIN, GUEST, see_other_networks):\n{}",
            found.len(),
            found.join("\n")
        );
    }

    #[test]
    fn the_guest_network_is_named_as_the_home_network_job_makes_it() {
        assert_eq!(GUEST.profile, nmcli::network_profile(GUEST.name));
        assert_eq!(GUEST.bridge, nmcli::network_bridge(GUEST.name));
    }

    #[test]
    fn the_inside_bridges_are_the_main_one_then_each_other_once() {
        let other = |bridge: &str| OtherNetwork {
            profile: format!("wick-net-{bridge}"),
            bridge: bridge.into(),
            active: true,
            access_points: vec![],
        };
        let others = [other("br-guest"), other(MAIN.bridge), other("br-iot"), other("br-guest")];
        assert_eq!(inside_bridges(MAIN.bridge, &others), ["br-wick", "br-guest", "br-iot"]);
    }
}
