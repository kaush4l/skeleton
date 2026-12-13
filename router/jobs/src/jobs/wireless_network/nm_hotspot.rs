//! The NetworkManager hotspot way of running the wireless network.
//!
//! NetworkManager can run an access point itself: a Wi-Fi connection
//! profile in mode `ap`. The board ran this way before it moved to hostapd.
//! This way uses the profile named `wick-ap-<interface>` (one per radio, so
//! the name says which radio it drives).
//!
//! What it reads: the profile's Wi-Fi fields (`nmcli -t -f ...`, without
//! secrets), and `iw` for what the radio is doing and the rules it follows
//! (`iw phy`). The profile as read is this way's own fact ([`Profile`]); the
//! job never sees it. What Apply does: changes the profile's fields with
//! `nmcli connection modify` and brings it up again; undo puts the old
//! values back and brings it up again.
//!
//! Protected management frames (802.11w, NetworkManager's
//! `802-11-wireless-security.pmf`): required (`3`) with WPA3, which the
//! Wi-Fi Alliance makes a condition of WPA3 (docs/standard.md G-02); with
//! WPA2 the profile keeps whatever it has.
//!
//! What it cannot do, said as problems rather than hidden:
//!
//! - change the password: `nmcli` would carry it on its command line, where
//!   other users of the router can read it (docs/standard.md F-07). Change it
//!   in NetworkManager directly, or use the hostapd way;
//! - choose the channel width: NetworkManager 1.46 picks it itself;
//! - offer WPA2 and WPA3 together;
//! - create the profile when it does not exist yet;
//! - run a second network name (guest), 802.11k/v/r or Enterprise
//!   security: a NetworkManager hotspot is one WPA-Personal network;
//! - cap the transmit power or survey the air: not written for this way.

use std::collections::BTreeMap;

use wick_core::{Allow, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{
    air_looks, channel_check_step, check_alone, interface, notice, radio_rules, see_air, see_country, see_hardware, Band, OnAir, Security,
    Seen, Settings, Ssid, WirelessNetwork, WIDTHS_MHZ,
};
use crate::programs::{iw, nmcli};

/// What a NetworkManager hotspot cannot do (one WPA-Personal network per
/// profile, no 802.11k/v/r fields), and what is not written for this way.
fn cannot_do(old: &Settings, new: &Settings) -> Vec<Problem> {
    let other_way = "the hostapd way can.";
    let mut problems = Vec::new();
    let mut refuse = |key: &str, what: &str| problems.push(Problem::about(key, format!("{what}; {other_way}")));
    if new.guest.on {
        refuse("guest_on", "A NetworkManager hotspot runs one network name per radio, so it cannot add a guest network");
    }
    if new.security == Security::Enterprise {
        refuse("security", "A NetworkManager hotspot offers WPA-Personal only, not Enterprise");
    }
    for (on, key) in
        [(new.neighbour_report, "neighbour_report"), (new.transition_help, "transition_help"), (new.fast_roaming, "fast_roaming")]
    {
        if on {
            refuse(key, "NetworkManager's hotspot has no setting for 802.11k, 802.11v or 802.11r");
        }
    }
    if new.most_power_dbm != old.most_power_dbm {
        refuse("transmit_power", "Capping the transmit power is not written for this way");
    }
    if new.survey {
        refuse("survey", "A survey is not written for this way");
    }
    if new.country != old.country {
        refuse("country", "A NetworkManager hotspot has no country setting (the radio keeps the kernel's)");
    }
    problems
}

/// The profile fields this way reads (never the password).
const FIELDS: &str = "GENERAL.STATE,connection.interface-name,802-11-wireless.mode,802-11-wireless.ssid,802-11-wireless.band,802-11-wireless.channel,802-11-wireless.hidden,802-11-wireless.ap-isolation,802-11-wireless-security.key-mgmt,802-11-wireless-security.pmf";

/// NetworkManager's words for protected management frames
/// (`802-11-wireless-security.pmf`, nm-settings-nmcli(5)): 0 is its
/// default (the global setting, else optional), 3 requires them.
const PMF_DEFAULT: &str = "0";
const PMF_REQUIRED: &str = "3";

pub const WAY: WayAbout = WayAbout {
    job: "wireless-network",
    id: "nm-hotspot",
    title: "NetworkManager hotspot",
    trade_off: "Managed by NetworkManager with the rest of the network and no extra program; cannot set the width, mix WPA2 with WPA3, or change the password safely from here.",
    reads: &[
        iw::READ_DEVICES,
        iw::READ_STATIONS,
        iw::READ_RADIOS,
        iw::READ_REGULATORY,
        iw::READ_SURVEY,
        iw::READ_CHANNEL_LOAD,
        Allow::Program { program: "nmcli", args: &["-t", "-f", FIELDS, "connection", "show", "wick-ap-*"] },
    ],
    changes: &[
        Change::high(
            Allow::Program {
                program: "nmcli",
            args: &[
                "connection",
                "modify",
                "wick-ap-*",
                "802-11-wireless.ssid",
                "?",
                "802-11-wireless.band",
                "?",
                "802-11-wireless.channel",
                "?",
                "802-11-wireless.hidden",
                "?",
                "802-11-wireless.ap-isolation",
                "?",
                "802-11-wireless-security.key-mgmt",
                "?",
                "802-11-wireless-security.pmf",
                "?",
            ],
            },
            "changes the network name, channel or security the profile holds",
        ),
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "up", "wick-ap-*"] },
            "restarts the access point: every Wi-Fi device drops and must rejoin",
        ),
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "down", "wick-ap-*"] },
            "switches the Wi-Fi off: every Wi-Fi device drops until it is switched on again",
        ),
        iw::READ_CHANNEL_LOAD_AGAIN,
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager", install: "apt install network-manager" },
        Need { thing: Thing::Program("iw"), why: "reads what the radio is doing", install: "apt install iw" },
    ],
    source: file!(),
};

/// The profile's Wi-Fi fields, as NetworkManager reports them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    /// "activated" while it runs.
    pub state: String,
    pub ssid: String,
    /// "a" (5 GHz) or "bg" (2.4 GHz).
    pub band: String,
    pub channel: String,
    pub hidden: String,
    pub isolation: String,
    pub key_mgmt: String,
    /// Protected management frames: `0` (NetworkManager's default), `1`
    /// off, `2` optional, `3` required. Older profiles may not say.
    pub pmf: String,
}

pub struct NmHotspot;

fn profile_name(interface: &str) -> String {
    format!("wick-ap-{interface}")
}

fn show(interface: &str) -> Look {
    Look::command("nmcli", &["-t", "-f", FIELDS, "connection", "show", &profile_name(interface)])
}

impl Way<WirelessNetwork> for NmHotspot {
    type Own = ();
    type Facts = Option<Profile>;
    // Round-3 CD3-01: said, not built (integration record).
    const WHY_NO_HANDOVER: &'static str = "only one program can drive the radio, and moving it to hostapd takes every device off the Wi-Fi until hostapd's unit runs on the home bridge; an undo would have to bring the Wi-Fi back for devices that lost it, so that plan is not offered.";

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), seen: &Seen, _profile: &Option<Profile>) -> Vec<Look> {
        let mut looks = vec![iw::devices(), iw::radios(), iw::regulatory()];
        if let Some(interface) = interface(settings, seen) {
            looks.push(show(&interface));
            looks.extend(air_looks(&interface));
        }
        looks
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Option<Profile>) {
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        let access_points = radios.iter().filter(|r| r.is_access_point()).map(|r| r.interface.clone()).collect();
        let mut seen = Seen { access_points, source: "NetworkManager and iw".into(), ..Seen::default() };
        let Some(interface) = interface(settings, &seen) else { return (seen, None) };
        seen.radio = radio_rules(settings, &seen, answers.text(&iw::devices()), answers.text(&iw::radios()));
        see_country(&mut seen, answers);
        see_hardware(&mut seen, answers);
        seen.on_air = radios.iter().find(|r| r.interface == interface && r.is_access_point()).map(|r| OnAir {
            interface: r.interface.clone(),
            name: r.ssid.clone(),
            channel: r.channel,
            frequency_mhz: r.frequency_mhz,
            width_mhz: r.width_mhz,
        });
        seen.devices = answers.text(&iw::stations(&interface)).map(|t| iw::parse_stations(t).len());
        see_air(&mut seen, &interface, answers);
        let found = answers.text(&show(&interface)).map(|text| profile(&profile_name(&interface), &nmcli::parse_fields(text)));
        if found.is_none() {
            seen.notes.push(format!("There is no NetworkManager profile called {}.", profile_name(&interface)));
        }
        (seen, found)
    }

    fn in_use(&self, _seen: &Seen, profile: &Option<Profile>) -> bool {
        profile.as_ref().is_some_and(|p| p.state == "activated")
    }

    fn adopt(&self, seen: &Seen, profile: &Option<Profile>) -> (Settings, ()) {
        let interface =
            seen.on_air.as_ref().map(|a| a.interface.clone()).or_else(|| seen.access_points.first().cloned()).unwrap_or_default();
        let mut s = Settings { interface, on: seen.on_air.is_some(), ..Settings::default() };
        if let Some(p) = profile {
            s.name = Ssid::parse(&p.ssid).unwrap_or_default();
            s.band = if p.band == "bg" { Band::TwoPointFour } else { Band::Five };
            s.channel = p.channel.parse().unwrap_or(s.channel);
            s.hidden = p.hidden == "yes";
            s.isolation = p.isolation == "1";
            s.security = if p.key_mgmt == "sae" { Security::Wpa3 } else { Security::Wpa2 };
        }
        s.width = seen.on_air.as_ref().and_then(|a| a.width_mhz).filter(|w| WIDTHS_MHZ.contains(w)).unwrap_or(20);
        (s, ())
    }

    fn check(&self, old: &Settings, new: &Settings, _own: &(), _seen: &Seen, profile: &Option<Profile>) -> Vec<Problem> {
        let mut problems = Vec::new();
        if profile.is_none() {
            problems.push(Problem::general(format!(
                "There is no NetworkManager profile {} to change, and creating one is not written yet.",
                profile_name(&new.interface)
            )));
        }
        if new.password != old.password {
            problems.push(Problem::about(
                "password",
                "This way cannot change the password safely: nmcli would carry it on its command line, where other users of the router can read it. Change it in NetworkManager directly, or use the hostapd way.",
            ));
        }
        if new.width != old.width {
            problems.push(Problem::about("width", "NetworkManager's hotspot picks the channel width itself; this way cannot set it."));
        }
        if new.channel_auto && !old.channel_auto {
            problems.push(Problem::about(
                "channel",
                "NetworkManager's hotspot cannot have the radio choose its channel at start; pick a channel, or use the hostapd way (hostapd's automatic channel selection).",
            ));
        }
        if new.security == Security::Wpa2Wpa3 {
            problems.push(Problem::about("security", "This way offers WPA2 or WPA3, not both at once; the hostapd way can do both."));
        }
        if new.name.as_str().starts_with('-') {
            problems
                .push(Problem::about("name", "With this way the network name cannot start with \"-\" (nmcli would read it as an option)."));
        }
        problems.extend(cannot_do(old, new));
        problems.extend(check_alone(old, new));
        problems
    }

    fn plan(&self, old: &Settings, new: &Settings, _own: &(), seen: &Seen, profile: &Option<Profile>) -> Plan {
        let Some(current) = profile else { return Plan::empty() };
        if new.channel_check {
            // A request of its own (`check_alone`): nothing else changes.
            return Plan::new(vec![channel_check_step(&new.interface)]);
        }
        let name = profile_name(&new.interface);
        let up = Command::program_with("nmcli", vec!["connection".into(), "up".into(), name.clone()]);
        let down = Command::program_with("nmcli", vec!["connection".into(), "down".into(), name.clone()]);
        let sending = seen.on_air.is_some();
        if !new.on {
            if !sending {
                return Plan::empty();
            }
            let step = Step::new(format!("Switch the Wi-Fi off (bring the profile {name} down)"))
                .run(down)
                .undo(up)
                .notice("Every Wi-Fi device drops until the Wi-Fi is switched on again. If you are on this Wi-Fi, you lose this page: without Keep, it comes back by itself.");
            return Plan::new(vec![step]);
        }
        let wanted = values(new, current);
        let before = [
            current.ssid.clone(),
            current.band.clone(),
            current.channel.clone(),
            current.hidden.clone(),
            current.isolation.clone(),
            current.key_mgmt.clone(),
            pmf_of(current).to_string(),
        ];
        if wanted == before {
            if sending {
                return Plan::empty();
            }
            let step = Step::new(format!("Switch the Wi-Fi on (bring the profile {name} up)"))
                .run(up)
                .undo(down)
                .notice("The access point starts sending; devices join again by themselves.");
            return Plan::new(vec![step]);
        }
        let step = Step::new(format!("Change the NetworkManager profile {name} and bring it up again"))
            .run(modify(&name, &wanted))
            .run(Command::program_with("nmcli", vec!["connection".into(), "up".into(), name.clone()]))
            .undo(modify(&name, &before))
            .undo(Command::program_with("nmcli", vec!["connection".into(), "up".into(), name.clone()]))
            .notice(notice(old, new, seen.radio.as_ref()));
        Plan::new(vec![step])
    }
}

/// How many values this way sets, in the order of its allowance.
const VALUES: usize = 7;

/// The profile's protected-management-frames value; a profile that does
/// not say has NetworkManager's default.
fn pmf_of(profile: &Profile) -> &str {
    if profile.pmf.is_empty() {
        PMF_DEFAULT
    } else {
        &profile.pmf
    }
}

/// The values this way sets, in the order of its allowance. WPA3 (SAE)
/// requires protected management frames; with WPA2 the profile keeps its
/// own value.
fn values(s: &Settings, current: &Profile) -> [String; VALUES] {
    let band = match s.band {
        Band::TwoPointFour => "bg",
        Band::Five => "a",
    };
    let (key_mgmt, pmf) = if s.security == Security::Wpa3 { ("sae", PMF_REQUIRED) } else { ("wpa-psk", pmf_of(current)) };
    [
        s.name.as_str().to_string(),
        band.into(),
        s.channel.to_string(),
        if s.hidden { "yes" } else { "no" }.into(),
        if s.isolation { "1" } else { "0" }.into(),
        key_mgmt.into(),
        pmf.into(),
    ]
}

fn modify(name: &str, values: &[String; VALUES]) -> Command {
    let keys = [
        "802-11-wireless.ssid",
        "802-11-wireless.band",
        "802-11-wireless.channel",
        "802-11-wireless.hidden",
        "802-11-wireless.ap-isolation",
        "802-11-wireless-security.key-mgmt",
        "802-11-wireless-security.pmf",
    ];
    let mut args = vec!["connection".to_string(), "modify".into(), name.into()];
    for (key, value) in keys.iter().zip(values) {
        args.push(key.to_string());
        args.push(value.clone());
    }
    Command::program_with("nmcli", args)
}

fn profile(name: &str, fields: &BTreeMap<String, String>) -> Profile {
    let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
    Profile {
        name: name.to_string(),
        state: get("GENERAL.STATE"),
        ssid: get("802-11-wireless.ssid"),
        band: get("802-11-wireless.band"),
        channel: get("802-11-wireless.channel"),
        hidden: get("802-11-wireless.hidden"),
        isolation: get("802-11-wireless.ap-isolation"),
        key_mgmt: get("802-11-wireless-security.key-mgmt"),
        pmf: get("802-11-wireless-security.pmf"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use wick_core::{Answer, Proposal};

    // Written by hand in nmcli's terse shape (not recorded: the board no
    // longer runs this way).
    const PROFILE: &str = "GENERAL.STATE:activated\nconnection.interface-name:wlp3s0\n802-11-wireless.mode:ap\n802-11-wireless.ssid:Wick\n802-11-wireless.band:a\n802-11-wireless.channel:149\n802-11-wireless.hidden:no\n802-11-wireless.ap-isolation:0\n802-11-wireless-security.key-mgmt:wpa-psk\n802-11-wireless-security.pmf:0\n";

    /// A board running the hotspot way: the recorded `iw` outputs and the
    /// profile above. hostapd is not installed, so only this way can run.
    fn board(way: &WayAbout, look: &Look) -> Answer {
        let simulated = crate::simulated::Simulated::new();
        if look == &show("wlp3s0") {
            return Answer::Text(PROFILE.into());
        }
        crate::machine::Machine::look(&simulated, way, look)
    }

    fn hotspot() -> Concept {
        let mut concept = super::super::concept();
        concept.probe(&|thing| thing != &Thing::Program("hostapd"));
        concept.adopt(&mut board);
        concept.look(&mut board);
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    #[test]
    fn a_channel_chosen_at_start_is_refused_with_the_way_that_can() {
        let refused = propose(&hotspot(), &[("channel", "auto")]);
        assert!(refused.problems().iter().any(|p| p.says.contains("hostapd's automatic channel selection")), "{:?}", refused.problems());
    }

    #[test]
    fn a_guest_network_roaming_enterprise_power_and_surveys_are_refused_with_reasons() {
        let concept = hotspot();
        let typed = [("guest_on", "on"), ("guest_name", "Wick Guest"), ("guest_password", "visitors-welcome")];
        assert!(propose(&concept, &typed).problems().iter().any(|p| p.says.contains("one network name per radio")));
        let roaming = propose(&concept, &[("neighbour_report", "on")]);
        assert!(roaming.problems().iter().any(|p| p.says.contains("no setting for 802.11k")));
        let power = propose(&concept, &[("transmit_power", "10")]);
        assert!(power.problems().iter().any(|p| p.says.contains("the hostapd way can")));
        assert!(propose(&concept, &[("survey", "on")]).problems().iter().any(|p| p.setting.as_deref() == Some("survey")));
    }

    #[test]
    fn without_hostapd_the_hotspot_way_is_used_and_adopted() {
        let concept = hotspot();
        assert_eq!(concept.way().map(|w| w.id), Some("nm-hotspot"));
        assert!(concept.settings().contains("\"name\": \"Wick\""));
        assert!(concept.settings().contains("\"password\": \"\""), "NetworkManager keeps the password to itself");
    }

    #[test]
    fn a_new_name_modifies_the_profile_and_brings_it_up() {
        let proposal = propose(&hotspot(), &[("name", "Home")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let shown: Vec<String> = proposal.plan().steps[0].commands.iter().map(Command::shown).collect();
        assert!(shown[0].starts_with("nmcli connection modify wick-ap-wlp3s0 802-11-wireless.ssid Home"));
        assert_eq!(shown[1], "nmcli connection up wick-ap-wlp3s0");
        let undo: Vec<String> = proposal.plan().steps[0].undo.iter().map(Command::shown).collect();
        assert!(undo[0].contains("802-11-wireless.ssid Wick"));
    }

    #[test]
    fn it_refuses_to_put_a_password_on_a_command_line() {
        let proposal = propose(&hotspot(), &[("password", "a-new-password")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("command line")));
    }

    #[test]
    fn wpa3_requires_protected_management_frames_and_wpa2_keeps_the_profiles_own() {
        let wpa3 = propose(&hotspot(), &[("security", "wpa3")]);
        let shown: Vec<String> = wpa3.plan().steps[0].commands.iter().map(Command::shown).collect();
        assert!(shown[0].contains("802-11-wireless-security.key-mgmt sae 802-11-wireless-security.pmf 3"), "{shown:?}");
        let undo: Vec<String> = wpa3.plan().steps[0].undo.iter().map(Command::shown).collect();
        assert!(undo[0].contains("802-11-wireless-security.pmf 0"), "undo puts the profile's own value back");
        let wpa2 = propose(&hotspot(), &[("name", "Home")]);
        let shown: Vec<String> = wpa2.plan().steps[0].commands.iter().map(Command::shown).collect();
        assert!(shown[0].ends_with("802-11-wireless-security.key-mgmt wpa-psk 802-11-wireless-security.pmf 0"));
        assert!(propose(&hotspot(), &[("name", "Wick")]).plan().is_empty(), "no change, nothing to run");
    }

    #[test]
    fn it_cannot_set_the_width_or_mix_security() {
        let proposal = propose(&hotspot(), &[("width", "40"), ("security", "wpa2-wpa3")]);
        assert!(proposal.problems().iter().any(|p| p.setting.as_deref() == Some("width")));
        assert!(proposal.problems().iter().any(|p| p.setting.as_deref() == Some("security")));
    }

    #[test]
    fn the_hostapd_ways_numbers_are_not_on_this_ways_form() {
        let concept = hotspot();
        assert!(concept.way_parameters().is_empty());
        assert!(concept.fields().iter().all(|f| f.key != "most_devices" && f.key != "beacon_interval"), "NetworkManager cannot set them");
    }

    #[test]
    fn on_the_simulated_board_it_is_available_but_not_in_use() {
        let board = crate::simulated::Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| crate::machine::Machine::has(&board, thing));
        concept.adopt(&mut |way, look| crate::machine::Machine::look(&board, way, look));
        let ways = concept.ways();
        assert!(ways.iter().any(|w| w.about.id == "hostapd" && w.active));
        assert!(ways.iter().any(|w| w.about.id == "nm-hotspot" && !w.active && w.missing.is_empty()));
    }
}
