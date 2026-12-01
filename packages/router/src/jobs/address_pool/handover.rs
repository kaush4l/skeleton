//! Handing the address pool from one way to the other: the plans the
//! concept's handover seam calls (architecture O6, A31).
//!
//! In plain words: on the board, NetworkManager lends the home network's
//! addresses, and it chooses the range and the lease time itself
//! (NetworkManager 1.46 has no setting for them). To choose them, the
//! owner moves the pool to wick's own dnsmasq. That move must not drop a
//! device's address or a fixed address on the way, and it must be undone
//! as one piece if any part fails. These are the plans for that move and
//! the move back.
//!
//! **To dnsmasq of its own** ([`TO_DNSMASQ`]), one high-impact step:
//!
//! 1. write the dnsmasq way's configuration (checked first with
//!    `dnsmasq --test` on a copy), its fixed-address list (the settings'
//!    fixed addresses: carried across) and its lease file (NetworkManager's
//!    leases as read: carried across, so every device keeps its address);
//! 2. write `wick-no-pool-<bridge>.conf` into NetworkManager's dnsmasq
//!    folder: `dhcp-ignore=tag:<bridge>` makes NetworkManager's dnsmasq
//!    ignore DHCP on that bridge, while it keeps answering names and sending
//!    IPv6 announcements there, and NetworkManager keeps the bridge and its
//!    NAT;
//! 3. remove the NetworkManager way's fixed-address and options files
//!    (they now live in the dnsmasq way's files);
//! 4. bring the home profile up again (NetworkManager's dnsmasq restarts and
//!    reads the drop-in) and restart its access points;
//! 5. `systemctl enable --now wick-dnsmasq@<bridge>.service`: the new pool
//!    starts on the rebuilt bridge, and at every boot.
//!
//! Undo: the applier puts every file back (the drop-in goes, the old files
//! return), then `systemctl disable --now wick-dnsmasq@<bridge>.service`,
//! the profile up again and the access points restarted: NetworkManager
//! lends the addresses again, from its own leases.
//!
//! **Back to NetworkManager** ([`TO_NM_SHARED`]), one high-impact step: turn
//! wick's dnsmasq folders on if they are not (the first time), write the
//! NetworkManager way's fixed-address and options files, remove the no-pool
//! drop-in, `systemctl disable --now wick-dnsmasq@<bridge>.service`, bring
//! the profile up and restart its access points. NetworkManager's dnsmasq
//! does not know the leases the other one gave, but it pings an address
//! before lending it (dnsmasq(8), `--no-ping` is not set) and accepts a
//! device renewing a free address in its range, so devices keep theirs.
//!
//! **The seam.** Each [`Handover`] says which way it leaves and which it
//! joins, the questions it asks (in rounds, like a way's looks: ask again
//! while it wants more), and its plan from the answers. Every question is
//! one the joining way declares in its `reads`, and every command one it
//! declares in its `changes`, so the seam can check them against the
//! joining way's declaration (the tests here do). `own` is the leaving
//! way's own setting: the profile for NetworkManager (`wick-lan` when
//! empty), the interface for dnsmasq (`br-wick` when empty).
//!
//! **How the concept's handover seam calls them** (`wick_core::Way`,
//! docs/writing-a-job.md 15.9). Both ways say `HANDOVER = true`. The
//! joining way asks the handover's questions in its own look (dnsmasq only
//! while its own dnsmasq does not run, NetworkManager only while its pool
//! is handed over), keeps their answers in its facts ([`kept_answers`]),
//! and its `start` is the handover's plan. Each way's `stop` is empty: the
//! move is one step that changes both sides together, so there is never a
//! moment with two pools on the bridge or none, and it runs with the
//! joining way's declaration, which names both sides' files and commands.
//! The leaving way's own setting is its default (`""`): the profile and
//! bridge wick makes (A33), the only ones a handover is offered for.
//!
//! **To verify on the board** (NetworkManager 1.46, dnsmasq 2.90), before
//! apply mode offers it: that `dhcp-ignore=tag:br-wick` silences
//! NetworkManager's dnsmasq on the bridge only, and that unicast renewals
//! reach `wick-dnsmasq@br-wick` (both bind port 67 with `SO_REUSEPORT`, as
//! dnsmasq does for several instances with `bind-interfaces`); if they do
//! not, devices still renew at seven eighths of the lease, by broadcast
//! (RFC 2131, section 4.4.5).

use std::net::IpAddr;

use wick_core::{Answer, Answers, Command, Look, Plan, Problem, Step};

use super::{dnsmasq as own_dnsmasq, Settings};
use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::{chrony, ip, iw, nmcli};

/// One move of the pool from one way to another.
pub struct Handover {
    /// The way it leaves and the way it joins (their ids).
    pub from: &'static str,
    pub to: &'static str,
    /// One sentence for the page.
    pub says: &'static str,
    /// The questions to ask, given the answers so far (ask again while it
    /// returns new ones, at most `wick_core::LOOK_ROUNDS` rounds).
    pub looks: fn(own: &str, answers: &Answers) -> Vec<Look>,
    /// The plan, or why there can be none.
    pub plan: fn(own: &str, new: &Settings, answers: &Answers) -> Result<Plan, Vec<Problem>>,
}

/// From NetworkManager's shared mode to dnsmasq of its own.
pub const TO_DNSMASQ: Handover = Handover {
    from: "nm-shared",
    to: "dnsmasq",
    says: "Move the pool to dnsmasq of its own: you choose the range and the lease time; NetworkManager keeps the bridge, the names and the internet sharing.",
    looks: to_dnsmasq_looks,
    plan: to_dnsmasq,
};

/// From dnsmasq of its own back to NetworkManager's shared mode.
pub const TO_NM_SHARED: Handover = Handover {
    from: "dnsmasq",
    to: "nm-shared",
    says: "Move the pool back to NetworkManager: it chooses the range and the lease time again (before NetworkManager 1.52).",
    looks: to_nm_shared_looks,
    plan: to_nm_shared,
};

/// Every handover this job has.
pub const HANDOVERS: &[Handover] = &[TO_DNSMASQ, TO_NM_SHARED];

/// The answers a handover needs, kept from a way's look: each question the
/// handover asks, round by round as it would ask them, that `answers`
/// holds. The joining way keeps them in its facts so its `start` can plan
/// the move from exactly what was read.
pub fn kept_answers(handover: &Handover, answers: &Answers) -> Answers {
    let mut kept = Answers::new();
    for _ in 0..wick_core::LOOK_ROUNDS {
        let wanted: Vec<Look> = (handover.looks)("", &kept).into_iter().filter(|l| !kept.has(l)).collect();
        let found: Vec<(Look, Answer)> = wanted.into_iter().filter_map(|l| answers.get(&l).cloned().map(|a| (l, a))).collect();
        if found.is_empty() {
            break;
        }
        for (look, answer) in found {
            kept.insert(look, answer);
        }
    }
    kept
}

fn profile_or_default(own: &str) -> &str {
    if own.is_empty() {
        nmcli::HOME_PROFILE
    } else {
        own
    }
}

fn interface_or_default(own: &str) -> &str {
    if own.is_empty() {
        nmcli::HOME_BRIDGE
    } else {
        own
    }
}

fn to_dnsmasq_looks(own: &str, answers: &Answers) -> Vec<Look> {
    let profile = profile_or_default(own);
    let mut looks = dnsmasq::shared_home_looks(profile);
    looks.extend([Look::file(dnsmasq::FIXED_ADDRESSES), Look::file(dnsmasq::OPTIONS_DROP_IN)]);
    looks.extend(chrony::looks());
    if let Some(bridge) = dnsmasq::see_shared_home(answers, profile).bridge {
        looks.push(dnsmasq::leases(&bridge));
    }
    looks
}

/// What must hold before the pool can move to dnsmasq of its own: a shared
/// home network, a range (dnsmasq has none of its own), and every fixed
/// address and option on that one network (dnsmasq of its own serves one).
fn to_dnsmasq_problems(home: &SharedHome, new: &Settings) -> Vec<Problem> {
    if let Some(says) = home.problem() {
        return vec![Problem::general(says)];
    }
    let (Some(bridge), Some(network)) = (&home.bridge, home.home) else {
        return vec![Problem::general("The home network's bridge or address could not be read, so nothing can be planned.")];
    };
    let mut problems = Vec::new();
    if new.first.is_none() || new.last.is_none() {
        problems.push(Problem::about("first", "Choose the first and last address to lend: dnsmasq of its own has no range of its own."));
    }
    for fixed in new.fixed.iter().filter(|f| !network.contains(IpAddr::V4(f.address))) {
        problems.push(Problem::about(
            "fixed",
            format!(
                "dnsmasq of its own serves only {bridge} ({network}); the fixed address {} is on another network. Remove it first.",
                fixed.address
            ),
        ));
    }
    for option in new.options.iter().filter(|o| o.network.as_str() != bridge) {
        problems.push(Problem::about(
            "options",
            format!(
                "dnsmasq of its own serves only {bridge}; the option for {} stays with NetworkManager. Remove it first.",
                option.network
            ),
        ));
    }
    problems
}

fn to_dnsmasq(own: &str, new: &Settings, answers: &Answers) -> Result<Plan, Vec<Problem>> {
    let profile = profile_or_default(own);
    let home = dnsmasq::see_shared_home(answers, profile);
    let problems = to_dnsmasq_problems(&home, new);
    if !problems.is_empty() {
        return Err(problems);
    }
    let (Some(bridge), Some(network)) = (home.bridge.clone(), home.home) else { return Err(Vec::new()) };
    let IpAddr::V4(router) = network.address else {
        return Err(vec![Problem::general("The home network has no IPv4 address; the pool lends IPv4 addresses only.")]);
    };
    let leases = match answers.get(&dnsmasq::leases(&bridge)) {
        Some(Answer::Text(text)) => text.clone(),
        Some(Answer::NoSuchFile) => String::new(),
        other => {
            let why = match other {
                Some(Answer::Failed(why)) => why.clone(),
                _ => "not asked".to_string(),
            };
            return Err(vec![Problem::general(format!(
                "NetworkManager's leases on {bridge} could not be read ({why}); without them the new pool could lend an address a device holds."
            ))]);
        }
    };
    let automatic = super::options::time_options(&chrony::served(answers), &[(bridge.clone(), router)], &new.options);
    let Some(conf) = own_dnsmasq::conf_text(&bridge, new, Some(router), &automatic) else { return Err(Vec::new()) };
    let mut step = Step::new(format!("Hand the pool on {bridge} from NetworkManager to dnsmasq of its own"))
        .run(Command::write_file(&format!("/etc/wick-dnsmasq/{bridge}.check"), conf.clone()))
        .run(own_dnsmasq::check(&bridge))
        .run(Command::write_file(&format!("/etc/wick-dnsmasq/{bridge}.conf"), conf))
        .run(Command::write_file(&dnsmasq::own_fixed_addresses(&bridge), own_dnsmasq::hosts_file(&new.fixed)))
        .run(Command::write_file(&own_dnsmasq::own_leases_path(&bridge), leases))
        .run(Command::write_file(&dnsmasq::no_pool(&bridge), dnsmasq::no_pool_text(&bridge)));
    for (file, look) in [dnsmasq::FIXED_ADDRESSES, dnsmasq::OPTIONS_DROP_IN].map(|f| (f, Look::file(f))) {
        if matches!(answers.get(&look), Some(Answer::Text(_))) {
            step = step.run(Command::remove_file(file));
        }
    }
    let restarts = home.restart_commands();
    for command in &restarts {
        step = step.run(command.clone());
    }
    step = step.run(dnsmasq::enable_pool_unit(&bridge)).undo(dnsmasq::disable_pool_unit(&bridge));
    for command in restarts {
        step = step.undo(command);
    }
    let range =
        format!("{} to {}", new.first.map(|a| a.to_string()).unwrap_or_default(), new.last.map(|a| a.to_string()).unwrap_or_default());
    Ok(Plan::new(vec![step.notice(format!(
        "The home network restarts: every device drops for a few seconds, Wi-Fi devices too. Then wick-dnsmasq@{bridge} lends addresses ({range}), starting from the leases lent now, so devices keep their addresses; NetworkManager keeps answering names on {router}. Names devices give themselves are no longer answered by the router (give a name that matters a line on the Name lookup page)."
    ))]))
}

fn to_nm_shared_looks(own: &str, answers: &Answers) -> Vec<Look> {
    let interface = interface_or_default(own);
    let mut looks = vec![
        nmcli::list(),
        nmcli::version(),
        ip::addresses(),
        iw::devices(),
        Look::file(dnsmasq::DROP_IN),
        Look::file(&dnsmasq::no_pool(interface)),
    ];
    if let Some(profile) = profile_on(answers, interface) {
        looks.push(nmcli::profile(&profile));
    }
    looks
}

/// The NetworkManager profile active on this interface, from the list.
fn profile_on(answers: &Answers, interface: &str) -> Option<String> {
    let list = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
    list.into_iter().find(|p| p.kind == "bridge" && p.active && p.device.as_deref() == Some(interface)).map(|p| p.name)
}

fn to_nm_shared(own: &str, new: &Settings, answers: &Answers) -> Result<Plan, Vec<Problem>> {
    let interface = interface_or_default(own);
    let Some(profile) = profile_on(answers, interface) else {
        return Err(vec![Problem::general(format!(
            "No NetworkManager bridge profile is active on {interface}, so NetworkManager cannot lend its addresses."
        ))]);
    };
    // This very step stops the pool's own dnsmasq: bringing the bridge up
    // must never start it again.
    let home = SharedHome { pool_runs: false, ..dnsmasq::see_shared_home(answers, &profile) };
    if let Some(says) = home.problem() {
        return Err(vec![Problem::general(says)]);
    }
    let version = answers.text(&nmcli::version()).and_then(nmcli::parse_version);
    let own_pool = new.first.is_some() || new.last.is_some() || new.lease_seconds != 0;
    if own_pool && version.is_none_or(|v| v < nmcli::POOL_FIELDS_SINCE) {
        let version = version.map_or("of unknown version".to_string(), |v| v.to_string());
        return Err(vec![Problem::about(
            "first",
            format!("NetworkManager {version} chooses the range and the lease time itself: leave both addresses empty and the lease 0 to move the pool back."),
        )]);
    }
    let mut step = Step::new(format!("Hand the pool on {interface} back to NetworkManager ({profile})"));
    if !home.ready() {
        for command in dnsmasq::folder_commands() {
            step = step.run(command);
        }
    }
    if !new.fixed.is_empty() {
        let text: String = new.fixed.iter().map(|f| f.dhcp_host() + "\n").collect();
        step = step.run(Command::write_file(dnsmasq::FIXED_ADDRESSES, text));
    }
    if !new.options.is_empty() {
        let text = super::options::file_text(&new.options);
        step = step
            .run(Command::write_file(dnsmasq::OPTIONS_CHECK_COPY, text.clone()))
            .run(dnsmasq::check_options())
            .run(Command::write_file(dnsmasq::OPTIONS_DROP_IN, text));
    }
    step = step.run(Command::remove_file(&dnsmasq::no_pool(interface))).run(dnsmasq::disable_pool_unit(interface));
    let restarts = home.restart_commands();
    for command in &restarts {
        step = step.run(command.clone()).undo(command.clone());
    }
    step = step.undo(dnsmasq::enable_pool_unit(interface));
    Ok(Plan::new(vec![step.notice(
        "The home network restarts: every device drops for a few seconds, Wi-Fi devices too. Then NetworkManager lends the addresses again, in its own range for an hour; devices keep their addresses (it pings an address before lending it).",
    )]))
}

#[cfg(test)]
mod tests {
    use super::super::{dnsmasq as own_way, nm_shared};
    use super::*;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::reach::{check_look, refused_commands};
    use wick_core::{Impact, WayAbout, LOOK_ROUNDS};

    /// Ask a handover's questions the way the seam would: in rounds, each
    /// question checked against the joining way's declaration first.
    fn ask(handover: &Handover, joining: &WayAbout, own: &str, answer: &dyn Fn(&Look) -> Answer) -> Answers {
        let mut answers = Answers::new();
        for _ in 0..LOOK_ROUNDS {
            let new: Vec<Look> = (handover.looks)(own, &answers).into_iter().filter(|l| !answers.has(l)).collect();
            if new.is_empty() {
                break;
            }
            for look in new {
                assert!(check_look(joining, &look).is_ok(), "{} is not in {}'s reads", look.shown(), joining.id);
                answers.insert(look.clone(), answer(&look));
            }
        }
        answers
    }

    fn settings(first: &str, last: &str, fixed: &[&str], options: &[&str]) -> Settings {
        Settings {
            first: first.parse().ok(),
            last: last.parse().ok(),
            lease_seconds: 7200,
            fixed: fixed.iter().filter_map(|l| super::super::parse_fixed(l).ok()).collect(),
            options: options.iter().filter_map(|l| super::super::DhcpOption::parse(l).ok()).collect(),
            tuning: Default::default(),
        }
    }

    fn the_board() -> Simulated {
        let board = Simulated::new();
        let fixed = Command::write_file(dnsmasq::FIXED_ADDRESSES, "02:00:00:00:00:0e,10.77.0.50,console\n");
        assert!(board.run(&nm_shared::WAY, &fixed).is_ok());
        board
    }

    #[test]
    fn the_board_hands_its_pool_to_dnsmasq_in_one_step_carrying_fixed_addresses_and_leases() {
        let board = the_board();
        let answers = ask(&TO_DNSMASQ, &own_way::WAY, "", &|look| board.look(&own_way::WAY, look));
        let new = settings("10.77.0.100", "10.77.0.200", &["02:00:00:00:00:0e 10.77.0.50 console"], &["br-wick ntp 10.77.0.5"]);
        let plan = (TO_DNSMASQ.plan)("", &new, &answers).unwrap_or_else(|p| panic!("{p:?}"));
        assert_eq!(plan.steps.len(), 1);
        let step = &plan.steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert_eq!(
            shown,
            [
                "write /etc/wick-dnsmasq/br-wick.check (13 lines)",
                "dnsmasq --test --conf-file=/etc/wick-dnsmasq/br-wick.check",
                "write /etc/wick-dnsmasq/br-wick.conf (13 lines)",
                "write /etc/wick-dnsmasq/br-wick.hosts (1 lines)",
                "write /var/lib/wick-dnsmasq/br-wick.leases (4 lines)",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick-no-pool-br-wick.conf (3 lines)",
                "remove /etc/wick/dnsmasq/dhcp-hosts.d/address-pool",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
                "systemctl enable --now wick-dnsmasq@br-wick.service",
            ]
        );
        let undo: Vec<String> = step.undo.iter().map(Command::shown).collect();
        assert_eq!(
            undo,
            [
                "systemctl disable --now wick-dnsmasq@br-wick.service",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service"
            ]
        );
        let conf = step.commands[2].shown();
        for line in [
            "dhcp-range=10.77.0.100,10.77.0.200,7200",
            "port=0",
            "dhcp-option=option:dns-server,10.77.0.1",
            "dhcp-option=tag:br-wick,option:ntp-server,10.77.0.5",
        ] {
            assert!(conf.contains(line), "{line} in {conf}");
        }
        assert!(step.commands[3].shown().contains("02:00:00:00:00:0e,10.77.0.50,console"), "the fixed address is carried across");
        let leases = board.file("/var/lib/NetworkManager/dnsmasq-br-wick.leases").unwrap_or_default();
        assert!(step.commands[4].shown().ends_with(&leases), "NetworkManager's leases are carried across as read");
        assert!(refused_commands(&own_way::WAY, &plan).is_empty(), "{:?}", refused_commands(&own_way::WAY, &plan));
        let rated = wick_core::Proposal::from_way(own_way::WAY, String::new(), plan.clone());
        assert_eq!(rated.impact(), Impact::High, "the joining way's declaration rates it high");
    }

    #[test]
    fn the_plan_runs_on_the_simulated_board_and_its_files_make_each_way_see_the_other_side() {
        let board = the_board();
        let answers = ask(&TO_DNSMASQ, &own_way::WAY, "", &|look| board.look(&own_way::WAY, look));
        let new = settings("10.77.0.100", "10.77.0.200", &["02:00:00:00:00:0e 10.77.0.50 console"], &[]);
        let plan = (TO_DNSMASQ.plan)("", &new, &answers).unwrap_or_else(|p| panic!("{p:?}"));
        for command in plan.steps.iter().flat_map(|s| &s.commands) {
            assert!(board.run(&own_way::WAY, command).is_ok(), "{}", command.short());
        }
        assert!(board.file(&dnsmasq::no_pool("br-wick")).is_some_and(|t| t.contains("dhcp-ignore=tag:br-wick")));
        assert!(board.file(dnsmasq::FIXED_ADDRESSES).is_none());
        // NetworkManager's way no longer claims the pool; dnsmasq's way
        // (once its unit runs) does: at most one way says it runs (A32).
        let answer = |way: &WayAbout, look: &Look| {
            if look == &dnsmasq::pool_unit_state("br-wick") {
                Answer::Text("active\n".into())
            } else {
                board.look(way, look)
            }
        };
        let mut pool = super::super::concept();
        pool.probe(&|thing| board.has(thing));
        pool.adopt(&mut { answer });
        assert_eq!(pool.way().map(|w| w.id), Some("dnsmasq"), "the running way is adopted after the handover");
        assert!(pool.way_note().is_none(), "only one way says it runs: {:?}", pool.way_note());
        assert!(pool.settings().contains("\"first\": \"10.77.0.100\""), "{}", pool.settings());
    }

    #[test]
    fn a_handover_without_a_range_or_with_another_networks_addresses_is_refused() {
        let board = the_board();
        let answers = ask(&TO_DNSMASQ, &own_way::WAY, "", &|look| board.look(&own_way::WAY, look));
        let says = |new: &Settings| match (TO_DNSMASQ.plan)("", new, &answers) {
            Ok(_) => String::new(),
            Err(problems) => problems.iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | "),
        };
        assert!(says(&settings("", "", &[], &[])).contains("Choose the first and last address"));
        assert!(says(&settings("10.77.0.100", "10.77.0.200", &["02:00:00:00:00:0f 10.78.0.9"], &[])).contains("on another network"));
        assert!(says(&settings("10.77.0.100", "10.77.0.200", &[], &["br-guest ntp 10.78.0.1"])).contains("stays with NetworkManager"));
    }

    #[test]
    fn handing_back_puts_networkmanagers_files_back_stops_the_unit_and_restarts_the_bridge() {
        let board = the_board();
        let handed = Command::write_file(&dnsmasq::no_pool("br-wick"), dnsmasq::no_pool_text("br-wick"));
        assert!(board.run(&own_way::WAY, &handed).is_ok());
        let answers = ask(&TO_NM_SHARED, &nm_shared::WAY, "", &|look| board.look(&nm_shared::WAY, look));
        let new = settings("", "", &["02:00:00:00:00:0e 10.77.0.50 console"], &["br-wick ntp 10.77.0.5"]);
        let new = Settings { lease_seconds: 0, ..new };
        let plan = (TO_NM_SHARED.plan)("", &new, &answers).unwrap_or_else(|p| panic!("{p:?}"));
        let shown: Vec<String> = plan.steps[0].commands.iter().map(Command::short).collect();
        assert_eq!(
            shown,
            [
                "write /etc/wick/dnsmasq/hosts.d/wick-folder (0 lines)",
                "write /etc/wick/dnsmasq/dhcp-hosts.d/wick-folder (0 lines)",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick.conf (6 lines)",
                "write /etc/wick/dnsmasq/dhcp-hosts.d/address-pool (1 lines)",
                "write /etc/wick-dnsmasq/shared-options.check (2 lines)",
                "dnsmasq --test --conf-file=/etc/wick-dnsmasq/shared-options.check",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick-dhcp-options.conf (2 lines)",
                "remove /etc/NetworkManager/dnsmasq-shared.d/wick-no-pool-br-wick.conf",
                "systemctl disable --now wick-dnsmasq@br-wick.service",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
            ]
        );
        let undo: Vec<String> = plan.steps[0].undo.iter().map(Command::shown).collect();
        assert_eq!(
            undo,
            [
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
                "systemctl enable --now wick-dnsmasq@br-wick.service"
            ]
        );
        assert!(refused_commands(&nm_shared::WAY, &plan).is_empty(), "{:?}", refused_commands(&nm_shared::WAY, &plan));
        let refused = (TO_NM_SHARED.plan)("", &settings("10.77.0.100", "10.77.0.200", &[], &[]), &answers);
        assert!(refused.is_err_and(|p| p.iter().any(|p| p.says.contains("NetworkManager 1.46.0 chooses the range"))));
    }

    /// The address pool as wickd holds it on this board: probed, adopted,
    /// and looked at (beside the active way too).
    fn held_on(answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer, board: &Simulated) -> crate::concept::Concept {
        let mut pool = super::super::concept();
        pool.probe(&|thing| board.has(thing));
        pool.adopt(answer);
        pool.look(answer);
        pool
    }

    fn typed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn on_the_recorded_board_choosing_dnsmasq_is_one_handover_plan_that_sets_the_range_and_lease() {
        let board = the_board();
        let pool = held_on(&mut |way, look| board.look(way, look), &board);
        assert_eq!(pool.way().map(|w| w.id), Some("nm-shared"), "the board's NetworkManager lends the addresses");
        assert!(pool.fields().iter().any(|f| f.key == "way" && f.level == wick_core::Level::Advanced), "the way is offered");
        let wanted = typed(&[("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "7200")]);
        let proposal = pool.propose(&wanted);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.way().map(|w| w.id), Some("dnsmasq"));
        assert_eq!(proposal.impact(), Impact::High);
        let steps = &proposal.plan().steps;
        assert_eq!(steps.len(), 1, "one step changes both sides: NetworkManager's stop is empty");
        assert!(steps[0].way().is_none(), "it runs with the joining way's declaration");
        assert!(steps[0].says.starts_with("New way (dnsmasq of its own): Hand the pool on br-wick"), "{}", steps[0].says);
        let shown: Vec<String> = steps[0].commands.iter().map(Command::short).collect();
        assert!(shown.contains(&"systemctl enable --now wick-dnsmasq@br-wick.service".to_string()), "{shown:?}");
        assert!(steps[0].commands[0].shown().contains("dhcp-range=10.77.0.100,10.77.0.200,7200"));
        let file = proposal.settings();
        assert!(file.contains("\"way\": \"dnsmasq\"") && file.contains("\"interface\": \"br-wick\""), "{file}");
    }

    #[test]
    fn a_handover_the_pool_cannot_make_is_refused_with_the_reason() {
        let board = the_board();
        let pool = held_on(&mut |way, look| board.look(way, look), &board);
        let without_range = pool.propose(&typed(&[("way", "dnsmasq")]));
        assert!(without_range.problems().iter().any(|p| p.says.contains("first and last address")), "{:?}", without_range.problems());
        let elsewhere =
            typed(&[("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("options", "br-guest ntp 10.78.0.1")]);
        let refused = pool.propose(&elsewhere);
        assert!(!refused.is_ready() && refused.plan().is_empty(), "never an empty plan that would only rename the way");
    }

    #[test]
    fn after_the_handover_dnsmasq_runs_the_pool_and_offers_the_way_back() {
        let board = the_board();
        let pool = held_on(&mut |way, look| board.look(way, look), &board);
        let wanted = typed(&[("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "7200")]);
        let proposal = pool.propose(&wanted);
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(board.run(&own_way::WAY, command).is_ok(), "{}", command.short());
        }
        let mut answer = |way: &WayAbout, look: &Look| {
            if look == &dnsmasq::pool_unit_state("br-wick") {
                Answer::Text("active\n".into())
            } else {
                board.look(way, look)
            }
        };
        let pool = held_on(&mut answer, &board);
        assert_eq!(pool.way().map(|w| w.id), Some("dnsmasq"));
        let back = pool.propose(&typed(&[("way", "nm-shared"), ("first", ""), ("last", ""), ("lease_seconds", "0")]));
        assert!(back.is_ready(), "{:?}", back.problems());
        assert_eq!(back.way().map(|w| w.id), Some("nm-shared"));
        let shown: Vec<String> = back.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::short)).collect();
        assert!(shown.contains(&"systemctl disable --now wick-dnsmasq@br-wick.service".to_string()), "{shown:?}");
        assert!(shown.contains(&"remove /etc/NetworkManager/dnsmasq-shared.d/wick-no-pool-br-wick.conf".to_string()), "{shown:?}");
    }

    #[test]
    fn every_handover_names_two_ways_of_this_job() {
        let ways: Vec<&str> = [nm_shared::WAY.id, own_way::WAY.id].to_vec();
        for handover in HANDOVERS {
            assert!(ways.contains(&handover.from) && ways.contains(&handover.to) && handover.from != handover.to);
        }
    }
}
