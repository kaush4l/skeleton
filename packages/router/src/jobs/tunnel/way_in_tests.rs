//! Tests: a handover never stops, changes or logs out Tailscale.
//!
//! In plain words: on the board, Tailscale may be the road the owner uses
//! to reach these very pages from far away. If moving the tunnel job from
//! Tailscale to WireGuard stopped Tailscale, logged it out or changed it,
//! the owner could lock themselves out with one click. So no step of a
//! handover may name `tailscale` or `tailscaled` together with a word that
//! stops, restarts, changes or logs it out, and no file of Tailscale's may
//! be written or removed. These tests fail the moment one does.
//!
//! Three layers, each tested here:
//!
//! 1. the check itself catches every usual way of stopping Tailscale
//!    (`tailscale down`, `logout`, `up --reset`, `systemctl stop
//!    tailscaled`, `pkill`, its state file), so it cannot pass by accident;
//! 2. the handover from Tailscale to WireGuard, planned through the concept
//!    on the recorded board for several owner's inputs, has none, and
//!    Tailscale's own stop half is empty;
//! 3. no way of any job that takes part in handovers even declares such a
//!    command (a plan step is refused unless its way declares it), except
//!    Tailscale's own `tailscale set`, which is its everyday job and never
//!    part of a handover away from it.
//!
//! Expert terms: tailscaled is the Tailscale daemon (systemd unit
//! `tailscaled.service`, state in `/var/lib/tailscale`); the handover seam
//! is architecture A67, the old way's stop then the new way's start.

use wick_core::reach::check_command;
use wick_core::{Command, Proposal};

use crate::concept::Concept;
use crate::machine::Machine;
use crate::simulated::Simulated;

/// Words that stop, restart, change or log out a program or its service.
const STOPPING_OR_CHANGING: &[&str] = &[
    "down",
    "logout",
    "up",
    "set",
    "--reset",
    "reset",
    "switch",
    "stop",
    "disable",
    "mask",
    "restart",
    "try-restart",
    "reload",
    "reload-or-restart",
    "try-reload-or-restart",
    "kill",
    "pkill",
    "killall",
    "remove",
    "purge",
    "uninstall",
];

fn names_tailscale(word: &str) -> bool {
    word.to_ascii_lowercase().contains("tailscale")
}

/// Does this command name Tailscale (its program, daemon, unit or files)
/// with a stopping or changing word, or write or remove one of its files?
pub(crate) fn stops_or_changes_tailscale(command: &Command) -> bool {
    match command {
        Command::Run { program, args, .. } => {
            let argv: Vec<&str> = std::iter::once(program.as_str()).chain(args.iter().map(String::as_str)).collect();
            argv.iter().any(|w| names_tailscale(w)) && argv.iter().any(|w| STOPPING_OR_CHANGING.contains(w))
        }
        Command::WriteFile { path, .. } | Command::RemoveFile { path } => names_tailscale(path),
    }
}

/// Every command a proposal would run, and every one its undo would.
fn every_command(proposal: &Proposal) -> Vec<&Command> {
    proposal.plan().steps.iter().flat_map(|s| s.commands.iter().chain(s.undo.iter())).collect()
}

/// The usual ways of stopping, changing or logging out Tailscale.
fn ways_to_stop_tailscale() -> Vec<Command> {
    vec![
        Command::program("tailscale", &["down"]),
        Command::program("tailscale", &["logout"]),
        Command::program("tailscale", &["up", "--reset"]),
        Command::program("tailscale", &["set", "--advertise-routes="]),
        Command::program("systemctl", &["stop", "tailscaled.service"]),
        Command::program("systemctl", &["disable", "--now", "tailscaled"]),
        Command::program("systemctl", &["restart", "tailscaled.service"]),
        Command::program("systemctl", &["mask", "tailscaled.service"]),
        Command::program("pkill", &["tailscaled"]),
        Command::remove_file("/var/lib/tailscale/tailscaled.state"),
        Command::write_file("/etc/default/tailscaled", "FLAGS=\"\"\n"),
    ]
}

fn held_on(board: &Simulated) -> Concept {
    let mut concept = super::concept();
    concept.probe(&|thing| board.has(thing));
    concept.adopt(&mut |way, look| board.look(way, look));
    concept.look(&mut |way, look| board.look(way, look));
    concept
}

fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
    concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
}

#[test]
fn the_check_catches_every_usual_way_of_stopping_tailscale_and_nothing_else() {
    for command in ways_to_stop_tailscale() {
        assert!(stops_or_changes_tailscale(&command), "{} is caught", command.shown());
    }
    assert!(!stops_or_changes_tailscale(&Command::program("tailscale", &["status", "--json"])), "reading is not changing");
    assert!(!stops_or_changes_tailscale(&Command::program("nmcli", &["connection", "up", "wick-wg0"])));
    assert!(!stops_or_changes_tailscale(&Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"])));
}

#[test]
fn handing_the_tunnel_from_tailscale_to_wireguard_never_stops_changes_or_logs_out_tailscale() {
    let board = Simulated::new();
    let concept = held_on(&board);
    assert_eq!(concept.way().map(|w| w.id), Some("tailscale"), "the recorded board runs Tailscale");
    let key = super::keys::base64(&[7u8; 32]);
    let full = format!("vpn {key} 0.0.0.0/0 endpoint vpn.example.org:51820 keepalive 25");
    let phone = format!("phone {key} 10.8.0.2/32");
    let inputs: Vec<Vec<(&str, &str)>> = vec![
        vec![("way", "wireguard-nm")],
        vec![("way", "wireguard-nm"), ("wg_on", "off")],
        vec![("way", "wireguard-nm"), ("wg_on", "on"), ("wg_address", "10.8.0.1/24"), ("wg_peers", &phone)],
        vec![
            ("way", "wireguard-nm"),
            ("wg_on", "on"),
            ("wg_address", "10.8.0.1/24"),
            ("wg_peers", "phone new 10.8.0.2/32"),
            ("wg_reached_at", "vpn.example.org:51820"),
        ],
        vec![("way", "wireguard-nm"), ("wg_on", "on"), ("wg_address", "10.8.0.1/24"), ("wg_peers", &full), ("full_tunnel_allowed", "on")],
    ];
    let mut planned = 0;
    for typed in &inputs {
        let proposal = propose(&concept, typed);
        for command in every_command(&proposal) {
            assert!(!stops_or_changes_tailscale(command), "{typed:?} would run {}", command.shown());
        }
        if proposal.is_ready() && !proposal.plan().is_empty() {
            planned += 1;
            assert!(proposal.plan().steps.iter().all(|s| s.way().is_none()), "Tailscale has no stop step: {typed:?}");
            assert_eq!(proposal.way().map(|w| w.id), Some("wireguard-nm"));
        }
    }
    assert!(planned >= 3, "the handovers are planned, not only refused ({planned} of {})", inputs.len());
}

#[test]
fn no_way_that_hands_over_may_declare_stopping_or_changing_tailscale() {
    let mut ways = 0;
    for concept in crate::registry::built() {
        for way in concept.ways().into_iter().filter(|w| w.hands_over) {
            ways += 1;
            for command in ways_to_stop_tailscale() {
                let its_everyday_set = way.about.id == "tailscale"
                    && matches!(&command, Command::Run { program, args, .. } if program == "tailscale" && args.first().is_some_and(|a| a == "set"));
                assert!(
                    check_command(&way.about, &command).is_err() || its_everyday_set,
                    "{} of {} declares {}",
                    way.about.id,
                    concept.about().id,
                    command.shown()
                );
            }
        }
    }
    assert!(ways >= 6, "name lookup, tunnel and address pool hand over ({ways} ways)");
}
