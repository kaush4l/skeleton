//! Tests: handing the address pool from NetworkManager to dnsmasq of its
//! own and back, through the concept's one handover seam.
//!
//! In plain words: on the board NetworkManager lends the home network's
//! addresses and chooses the range and the lease time itself. To choose
//! them, the owner moves the pool to wick's own dnsmasq. One plan does it:
//! first NetworkManager's half (it stops lending on the bridge), run with
//! the NetworkManager way's declaration, then the dnsmasq way's half (its
//! files, the fixed addresses and leases carried across, its unit), run
//! with its own. Neither way's declaration names the other's commands any
//! more (round-3 judging, CD3-03), and without Keep the whole move is
//! undone.
//!
//! **To verify on the board** (NetworkManager 1.46, dnsmasq 2.90), before
//! apply mode offers it: that `dhcp-ignore=tag:br-wick` silences
//! NetworkManager's dnsmasq on the bridge only, and that unicast renewals
//! reach `wick-dnsmasq@br-wick` (both bind port 67 with `SO_REUSEPORT`, as
//! dnsmasq does for several instances with `bind-interfaces`); if they do
//! not, devices still renew at seven eighths of the lease, by broadcast
//! (RFC 2131, section 4.4.5).

use wick_core::reach::check_command;
use wick_core::{Answer, Command, Impact, Look, Proposal, WayAbout};

use super::{dnsmasq as own_way, nm_shared};
use crate::concept::Concept;
use crate::machine::Machine;
use crate::programs::dnsmasq;
use crate::simulated::Simulated;

/// The recorded board with one fixed address in NetworkManager's file.
fn the_board() -> Simulated {
    let board = Simulated::new();
    let fixed = Command::write_file(dnsmasq::FIXED_ADDRESSES, "02:00:00:00:00:0e,10.77.0.50,console\n");
    assert!(board.run(&nm_shared::WAY, &fixed).is_ok());
    board
}

/// The board's answers, with the pool's own unit running when `running`.
fn answers(board: &Simulated, running: bool) -> impl FnMut(&WayAbout, &Look) -> Answer + '_ {
    move |way, look| {
        if running && look == &dnsmasq::pool_unit_state("br-wick") {
            Answer::Text("active\n".into())
        } else {
            board.look(way, look)
        }
    }
}

/// The address pool as wickd holds it: probed, adopted, looked at.
fn held(board: &Simulated, running: bool) -> Concept {
    let mut pool = super::concept();
    pool.probe(&|thing| board.has(thing));
    pool.adopt(&mut answers(board, running));
    pool.look(&mut answers(board, running));
    pool
}

fn typed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn shown(proposal: &Proposal, step: usize) -> Vec<String> {
    proposal.plan().steps[step].commands.iter().map(Command::short).collect()
}

const TO_DNSMASQ: [(&str, &str); 5] = [
    ("way", "dnsmasq"),
    ("first", "10.77.0.100"),
    ("last", "10.77.0.200"),
    ("lease_seconds", "7200"),
    ("options", "br-wick ntp 10.77.0.5"),
];

#[test]
fn on_the_board_choosing_dnsmasq_is_networkmanagers_stop_then_dnsmasqs_start_each_as_its_own_way() {
    let board = the_board();
    let pool = held(&board, false);
    assert_eq!(pool.way().map(|w| w.id), Some("nm-shared"), "the board's NetworkManager lends the addresses");
    let proposal = pool.propose(&typed(&TO_DNSMASQ));
    assert!(proposal.is_ready(), "{:?}", proposal.problems());
    assert_eq!((proposal.way().map(|w| w.id), proposal.impact()), (Some("dnsmasq"), Impact::High));
    let ways: Vec<Option<&str>> = proposal.plan().steps.iter().map(|s| s.way().map(|w| w.id)).collect();
    assert_eq!(ways, [Some("nm-shared"), None], "NetworkManager's half runs as its way, then dnsmasq's as the plan's");
    assert_eq!(
        shown(&proposal, 0),
        [
            "write /etc/NetworkManager/dnsmasq-shared.d/wick-no-pool-br-wick.conf (3 lines)",
            "remove /etc/wick/dnsmasq/dhcp-hosts.d/address-pool",
            "nmcli connection up wick-lan",
            "systemctl restart hostapd@wlp3s0.service",
        ]
    );
    assert_eq!(
        shown(&proposal, 1),
        [
            "write /etc/wick-dnsmasq/br-wick.check (13 lines)",
            "dnsmasq --test --conf-file=/etc/wick-dnsmasq/br-wick.check",
            "write /etc/wick-dnsmasq/br-wick.conf (13 lines)",
            "write /etc/wick-dnsmasq/br-wick.hosts (1 lines)",
            "write /var/lib/wick-dnsmasq/br-wick.leases (4 lines)",
            "systemctl enable --now wick-dnsmasq@br-wick.service",
        ]
    );
    let conf = proposal.plan().steps[1].commands[2].shown();
    for line in [
        "dhcp-range=10.77.0.100,10.77.0.200,7200",
        "port=0",
        "dhcp-option=option:dns-server,10.77.0.1",
        "dhcp-option=tag:br-wick,option:ntp-server,10.77.0.5",
    ] {
        assert!(conf.contains(line), "{line} in {conf}");
    }
    assert!(proposal.plan().steps[1].commands[3].shown().contains("02:00:00:00:00:0e,10.77.0.50,console"), "the fixed address is carried");
    let leases = board.file("/var/lib/NetworkManager/dnsmasq-br-wick.leases").unwrap_or_default();
    assert!(proposal.plan().steps[1].commands[4].shown().ends_with(&leases), "NetworkManager's leases are carried across as read");
    let file = proposal.settings();
    assert!(file.contains("\"way\": \"dnsmasq\"") && file.contains("\"interface\": \"br-wick\""), "{file}");
}

#[test]
fn neither_ways_declaration_names_the_others_commands_any_more() {
    let (nm, own) = (nm_shared::WAY, own_way::WAY);
    let bring_up = Command::program("nmcli", &["connection", "up", "wick-lan"]);
    let radio = Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"]);
    let silence = Command::write_file(&dnsmasq::no_pool("br-wick"), dnsmasq::no_pool_text("br-wick"));
    for command in [&bring_up, &radio, &silence, &Command::remove_file(dnsmasq::FIXED_ADDRESSES)] {
        assert!(check_command(&own, command).is_err(), "the dnsmasq way may not run {}", command.shown());
    }
    for command in [dnsmasq::enable_pool_unit("br-wick"), dnsmasq::disable_pool_unit("br-wick")] {
        assert!(check_command(&nm, &command).is_err(), "the NetworkManager way may not run {}", command.shown());
    }
}

#[test]
fn the_move_runs_on_the_simulated_board_the_dnsmasq_way_is_then_the_one_and_undo_puts_networkmanager_back() {
    let board = the_board();
    let proposal = held(&board, false).propose(&typed(&TO_DNSMASQ));
    let journal = crate::journal::Journal::in_memory();
    let pending = crate::applier::Pending::nowhere();
    let way = proposal.way().copied().unwrap_or(own_way::WAY);
    let applied =
        crate::applier::apply(&board, &journal, &pending, "p-pool", &way, proposal.plan()).unwrap_or_else(|f| panic!("{}", f.says));
    assert!(board.file(&dnsmasq::no_pool("br-wick")).is_some_and(|t| t.contains("dhcp-ignore=tag:br-wick")));
    assert!(board.file(dnsmasq::FIXED_ADDRESSES).is_none(), "NetworkManager's file moved into dnsmasq's");
    let after = held(&board, true);
    assert_eq!(after.way().map(|w| w.id), Some("dnsmasq"), "the running way is the one found after the move");
    assert!(after.way_note().is_none(), "only one way says it runs: {:?}", after.way_note());
    assert!(crate::applier::undo(&board, &journal, &pending, applied, "nobody pressed Keep").complete());
    assert!(board.file(&dnsmasq::no_pool("br-wick")).is_none(), "the drop-in goes");
    assert!(board.file(dnsmasq::FIXED_ADDRESSES).is_some_and(|t| t.contains("10.77.0.50")), "NetworkManager's file is back");
}

#[test]
fn a_move_with_half_a_range_or_with_another_networks_addresses_is_refused_with_the_reason() {
    let board = the_board();
    let pool = held(&board, false);
    let says =
        |pairs: &[(&str, &str)]| pool.propose(&typed(pairs)).problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ");
    assert!(says(&[("way", "dnsmasq"), ("first", "10.77.0.100")]).contains("or leave both empty"));
    let elsewhere = [("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("fixed", "02:00:00:00:00:0f 10.78.0.9")];
    assert!(says(&elsewhere).contains("on another network"), "{}", says(&elsewhere));
    let option = [("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("options", "br-guest ntp 10.78.0.1")];
    assert!(says(&option).contains("stays with NetworkManager"), "{}", says(&option));
}

#[test]
fn handing_back_turns_the_unit_off_as_the_dnsmasq_way_then_networkmanager_lends_again() {
    let board = the_board();
    let proposal = held(&board, false).propose(&typed(&TO_DNSMASQ));
    let way = proposal.way().copied().unwrap_or(own_way::WAY);
    let journal = crate::journal::Journal::in_memory();
    let pending = crate::applier::Pending::nowhere();
    crate::applier::apply(&board, &journal, &pending, "p-pool", &way, proposal.plan()).unwrap_or_else(|f| panic!("{}", f.says));
    let pool = held(&board, true);
    let back = pool.propose(&typed(&[("way", "nm-shared"), ("first", ""), ("last", ""), ("lease_seconds", "0")]));
    assert!(back.is_ready(), "{:?}", back.problems());
    assert_eq!(back.way().map(|w| w.id), Some("nm-shared"));
    assert_eq!(back.plan().steps[0].way().map(|w| w.id), Some("dnsmasq"));
    assert_eq!(shown(&back, 0), ["systemctl disable --now wick-dnsmasq@br-wick.service"]);
    let undo: Vec<String> = back.plan().steps[0].undo.iter().map(Command::shown).collect();
    assert_eq!(undo, ["systemctl enable --now wick-dnsmasq@br-wick.service"]);
    let shown_back = shown(&back, 1);
    assert!(shown_back.contains(&"write /etc/wick/dnsmasq/dhcp-hosts.d/address-pool (1 lines)".to_string()), "{shown_back:?}");
    assert!(shown_back.contains(&"remove /etc/NetworkManager/dnsmasq-shared.d/wick-no-pool-br-wick.conf".to_string()), "{shown_back:?}");
    assert!(
        !shown_back.iter().any(|c| c.contains("wick-dnsmasq@")),
        "bringing the bridge up never starts the other dnsmasq again: {shown_back:?}"
    );
    let ranged = pool.propose(&typed(&[("way", "nm-shared"), ("first", "10.77.0.100"), ("last", "10.77.0.200")]));
    assert!(ranged.problems().iter().any(|p| p.says.contains("NetworkManager 1.46.0 chooses the range")), "{:?}", ranged.problems());
}

/// UI-18: choosing dnsmasq of its own with the range left empty takes the
/// range NetworkManager lends now (10.77.0.10 to 10.77.0.254 on the
/// board), so devices keep their addresses, instead of refusing.
#[test]
fn choosing_dnsmasq_with_no_range_takes_the_range_lent_now() {
    let pool = held(&the_board(), false);
    let proposal = pool.propose(&typed(&[("way", "dnsmasq")]));
    assert!(proposal.is_ready(), "{:?}", proposal.problems());
    let conf = proposal.plan().steps.iter().flat_map(|s| &s.commands).map(Command::shown).find(|c| c.contains("dhcp-range="));
    assert!(conf.is_some_and(|c| c.contains("dhcp-range=10.77.0.10,10.77.0.254\n")), "the range lent now");
}
