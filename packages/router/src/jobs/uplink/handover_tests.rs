//! Tests: the uplink's three ways hand the job to each other in one plan.
//!
//! In plain words: a household moving from a hotel's Wi-Fi or a cable to a
//! DSL login (or back) chooses the new way under Way, and one plan takes
//! the old uplink down and brings the new one up; without Keep, undo puts
//! the old one back. These tests go through the concept, as the page and
//! MCP do, on the recorded board (the hotel Wi-Fi) and on hand-written
//! answers for a cable and a login (round-3 judging CD3-01, NW3-06,
//! UI3-02).

use wick_core::{Answer, Command, Impact, Look, Proposal, WayAbout};

use super::{cable, pppoe, wifi_client, PROFILE_FIELDS};
use crate::concept::Concept;
use crate::machine::Machine;
use crate::programs::{ip, nmcli};
use crate::simulated::Simulated;

fn held(answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) -> Concept {
    let board = Simulated::new();
    let mut concept = super::concept();
    concept.probe(&|thing| board.has(thing));
    concept.adopt(answer);
    concept.look(answer);
    concept
}

fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
    concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
}

fn says(proposal: &Proposal) -> String {
    proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
}

fn shown(proposal: &Proposal) -> Vec<(Option<&'static str>, String)> {
    let steps = proposal.plan().steps.iter();
    steps.flat_map(|s| s.commands.iter().map(move |c| (s.way().map(|w| w.id), c.short()))).collect()
}

const LOGIN: [(&str, &str); 4] =
    [("way", "pppoe"), ("pppoe_port", "end0"), ("pppoe_user", "home123@isp.example"), ("pppoe_password", "s3cret-line")];

#[test]
fn on_the_board_every_other_uplink_way_is_offered_and_its_fields_are_on_the_form() {
    let board = Simulated::new();
    let concept = held(&mut |way, look| board.look(way, look));
    assert_eq!(concept.way().map(|w| w.id), Some("wifi-client"), "the board's uplink is the hotel Wi-Fi");
    let fields = concept.fields();
    let way = fields.iter().find(|f| f.key == "way").unwrap_or_else(|| panic!("the way is offered"));
    let wick_core::FieldKind::Choice { options } = &way.kind else { panic!("a choice") };
    let offered: Vec<&str> = options.iter().map(|o| o.value.as_str()).collect();
    assert_eq!(offered, ["wifi-client", "cable", "pppoe"]);
    for key in ["pppoe_port", "pppoe_user", "pppoe_password", "cable_mac"] {
        assert!(fields.iter().any(|f| f.key == key), "{key} can be filled in the same change");
    }
    let port = fields.iter().find(|f| f.key == "pppoe_port").map(|f| f.value.clone());
    assert_eq!(port.as_deref(), Some("end0"), "the first cable port that is not a phone");
}

#[test]
fn on_the_board_the_hotel_wifi_hands_the_uplink_to_a_new_login_in_one_plan() {
    let board = Simulated::new();
    let concept = held(&mut |way, look| board.look(way, look));
    let proposal = propose(&concept, &LOGIN);
    assert!(proposal.is_ready(), "{}", says(&proposal));
    assert_eq!((proposal.way().map(|w| w.id), proposal.impact()), (Some("pppoe"), Impact::High));
    assert_eq!(
        shown(&proposal),
        [
            (Some("wifi-client"), "nmcli connection modify guest-a9000 connection.autoconnect no".to_string()),
            (Some("wifi-client"), "nmcli connection down guest-a9000".to_string()),
            (None, "write /etc/NetworkManager/system-connections/wick-uplink-pppoe.nmconnection (25 lines)".to_string()),
            (None, "nmcli connection reload".to_string()),
            (None, "nmcli --wait 15 connection up wick-uplink-pppoe".to_string()),
        ]
    );
    let write = &proposal.plan().steps[1].commands[0];
    assert!(write.holds_a_secret() && !write.shown().contains("s3cret-line"), "the password is written owner-only, never shown");
    assert!(write.shown().contains("parent=end0"), "{}", write.shown());
    let undo: Vec<String> = proposal.plan().steps[0].undo.iter().map(Command::shown).collect();
    assert_eq!(undo, ["nmcli connection modify guest-a9000 connection.autoconnect yes", "nmcli --wait 15 connection up guest-a9000"]);
    let file = proposal.settings();
    assert!(file.contains("\"way\": \"pppoe\"") && file.contains("\"port\": \"end0\""), "{file}");
}

#[test]
fn the_whole_form_posted_as_a_browser_does_hands_over_with_the_new_ways_own_packet_size() {
    let board = Simulated::new();
    let concept = held(&mut |way, look| board.look(way, look));
    let mut typed: Vec<(String, String)> = concept.fields().into_iter().filter(|f| !f.is_secret()).map(|f| (f.key, f.value)).collect();
    typed.retain(|(key, _)| !LOGIN.iter().any(|(k, _)| k == key));
    typed.extend(LOGIN.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let proposal = concept.propose(&typed);
    assert!(proposal.is_ready(), "{}", says(&proposal));
    let file = proposal.plan().steps[1].commands[0].shown();
    assert!(file.contains("mtu=1492"), "the cable's drawn 0 is not PPPoE's packet size: {file}");
}

#[test]
fn the_handover_runs_on_the_simulated_board_and_undo_puts_the_hotel_wifi_back() {
    let board = Simulated::new();
    let concept = held(&mut |way, look| board.look(way, look));
    let proposal = propose(&concept, &LOGIN);
    let journal = crate::journal::Journal::in_memory();
    let pending = crate::applier::Pending::nowhere();
    let way = proposal.way().copied().unwrap_or(pppoe::WAY);
    let applied =
        crate::applier::apply(&board, &journal, &pending, "p-login", &way, proposal.plan()).unwrap_or_else(|f| panic!("{}", f.says));
    assert!(board.file("/etc/NetworkManager/system-connections/wick-uplink-pppoe.nmconnection").is_some());
    assert!(crate::applier::undo(&board, &journal, &pending, applied, "nobody pressed Keep").complete());
    assert!(board.file("/etc/NetworkManager/system-connections/wick-uplink-pppoe.nmconnection").is_none(), "the new profile goes");
    let last: Vec<String> = board.ran().iter().rev().take(2).map(Command::shown).collect();
    assert_eq!(last, ["nmcli --wait 15 connection up guest-a9000", "nmcli connection modify guest-a9000 connection.autoconnect yes"]);
}

#[test]
fn on_the_board_choosing_the_cable_without_one_plugged_in_says_what_to_do() {
    let board = Simulated::new();
    let concept = held(&mut |way, look| board.look(way, look));
    let refused = propose(&concept, &[("way", "cable")]);
    assert!(!refused.is_ready() && refused.plan().is_empty());
    assert!(
        says(&refused).contains("Plug the provider's cable into one of the Ethernet ports (end0, enx020000000e70)"),
        "{}",
        says(&refused)
    );
}

/// A cable in `end0` with the road to the internet, its profile `wan`
/// (hand-written answers; the board has no cable plugged in).
fn on_a_cable(way: &WayAbout, look: &Look) -> Answer {
    match look {
        _ if look == &nmcli::list() => Answer::Text("# synthetic\nwan:00000000-0000-4000-8000-000000000010:802-3-ethernet:end0:yes:/etc/NetworkManager/system-connections/wan.nmconnection\n".into()),
        _ if look == &nmcli::show(PROFILE_FIELDS, "wan") => Answer::Text("# synthetic\nconnection.id:wan\nconnection.type:802-3-ethernet\nconnection.interface-name:end0\nipv4.method:auto\nipv4.addresses:\nipv4.gateway:\nipv4.dns:\n".into()),
        _ if look == &nmcli::show(cable::PORT_FIELDS, "wan") => Answer::Text("# synthetic\n802-3-ethernet.mtu:auto\n802-3-ethernet.cloned-mac-address:\nipv6.method:auto\n".into()),
        _ if look == &ip::routes_v4() => Answer::Text(r#"[{"dst":"default","dev":"end0","protocol":"dhcp","metric":100,"flags":[]}]"#.into()),
        _ => Simulated::new().look(way, look),
    }
}

#[test]
fn a_cable_hands_the_uplink_to_a_login_on_its_own_port_which_keeps_only_the_link() {
    let concept = held(&mut on_a_cable);
    assert_eq!(concept.way().map(|w| w.id), Some("cable"));
    let proposal = propose(&concept, &LOGIN);
    assert!(proposal.is_ready(), "{}", says(&proposal));
    let commands = shown(&proposal);
    assert_eq!(
        commands[..3],
        [
            (Some("cable"), "nmcli connection modify wan ipv4.method disabled ipv4.addresses '' ipv4.gateway '' ipv4.dns ''".to_string()),
            (Some("cable"), "nmcli connection modify wan ipv6.method disabled".to_string()),
            (Some("cable"), "nmcli --wait 15 connection up wan".to_string()),
        ]
    );
    assert!(commands[3..].iter().all(|(way, _)| way.is_none()), "then the login, as the PPPoE way");
    let undo: Vec<String> = proposal.plan().steps[0].undo.iter().map(Command::shown).collect();
    assert_eq!(undo[1], "nmcli connection modify wan ipv6.method auto", "undo gives the cable its IPv6 back");
}

/// The same router after the move: logged in as `dsl` on `ppp0` over
/// `end0`, whose own profile keeps only the link.
fn on_a_login(way: &WayAbout, look: &Look) -> Answer {
    match look {
        _ if look == &nmcli::list() => Answer::Text("# synthetic\ndsl:00000000-0000-4000-8000-00000000000e:pppoe:ppp0:yes:/etc/NetworkManager/system-connections/dsl.nmconnection\nwan:00000000-0000-4000-8000-000000000010:802-3-ethernet:end0:yes:/etc/NetworkManager/system-connections/wan.nmconnection\n".into()),
        _ if look == &nmcli::show(PROFILE_FIELDS, "dsl") => Answer::Text("# synthetic\nconnection.id:dsl\nconnection.uuid:00000000-0000-4000-8000-00000000000e\nconnection.type:pppoe\nconnection.interface-name:ppp0\nipv4.method:auto\nipv4.addresses:\nipv4.gateway:\nipv4.dns:\n".into()),
        _ if look == &nmcli::show(pppoe::PPPOE_FIELDS, "dsl") => Answer::Text("# synthetic\npppoe.parent:end0\npppoe.username:home123@isp.example\nppp.mtu:0\n".into()),
        _ if look == &nmcli::show(PROFILE_FIELDS, "wan") => Answer::Text("# synthetic\nconnection.id:wan\nconnection.type:802-3-ethernet\nconnection.interface-name:end0\nipv4.method:disabled\nipv4.addresses:\nipv4.gateway:\nipv4.dns:\n".into()),
        _ if look == &nmcli::show(cable::PORT_FIELDS, "wan") => Answer::Text("# synthetic\n802-3-ethernet.mtu:auto\n802-3-ethernet.cloned-mac-address:\nipv6.method:disabled\n".into()),
        _ if look == &ip::routes_v4() => Answer::Text(r#"[{"dst":"default","dev":"ppp0","protocol":"static","metric":50,"flags":[]}]"#.into()),
        _ => Simulated::new().look(way, look),
    }
}

#[test]
fn a_login_hands_back_to_the_cable_which_asks_for_an_address_and_ipv6_again() {
    let concept = held(&mut on_a_login);
    assert_eq!(concept.way().map(|w| w.id), Some("pppoe"));
    let proposal = propose(&concept, &[("way", "cable")]);
    assert!(proposal.is_ready(), "{}", says(&proposal));
    assert_eq!(
        shown(&proposal),
        [
            (Some("pppoe"), "nmcli connection modify dsl connection.autoconnect no".to_string()),
            (Some("pppoe"), "nmcli connection down dsl".to_string()),
            (None, "nmcli connection modify wan ipv6.method auto".to_string()),
            (None, "nmcli connection modify wan ipv4.method auto ipv4.addresses '' ipv4.gateway '' ipv4.dns ''".to_string()),
            (None, "nmcli --wait 15 connection up wan".to_string()),
        ]
    );
    assert!(proposal.settings().contains("\"way\": \"cable\""));
}

#[test]
fn a_login_hands_the_uplink_to_someone_elses_wifi_and_only_one_way_says_it_runs_after() {
    let concept = held(&mut on_a_login);
    let proposal = propose(&concept, &[("way", "wifi-client"), ("wifi_network", "Cafe"), ("wifi_password", "correct horse")]);
    assert!(proposal.is_ready(), "{}", says(&proposal));
    assert_eq!(proposal.way().map(|w| w.id), Some("wifi-client"));
    assert_eq!(proposal.plan().steps[0].way().map(|w| w.id), Some("pppoe"), "the login goes first, as its own way");
    let _ = wifi_client::WAY;
}
