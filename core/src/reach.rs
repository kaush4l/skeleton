//! What a way may touch on the machine, how much harm each change could do,
//! and what it needs there.
//!
//! Every way declares, as data in its [`crate::WayAbout`]:
//!
//! - what it **reads**: programs (with the exact shape of their arguments)
//!   and files ([`Allow`]);
//! - what it **changes**: programs it runs and files it writes, each with
//!   its **impact** and a few words on what it does to people ([`Change`]);
//! - what it **needs**: programs or files that must exist for it to work at
//!   all (the `hostapd` program, say), with how to install them.
//!
//! Nothing else can happen. Core checks every look and every plan against
//! the declaration ([`check_look`], [`check_command`]) and both machines
//! check again before they do anything, so a way that tries something it
//! did not declare is refused, and the refusal is shown as a problem. There is
//! no way to run "any program". Each page lists the declaration ("What this
//! page reads / changes on the machine"), so the code documents itself.
//!
//! **Impact comes from the declaration, never from a label on a step.** A
//! step's impact is the highest impact of every command it runs (its undo
//! included), found by matching each command to the declared change that
//! allows it ([`impact_of`]). So `systemctl restart hostapd@*.service` is
//! high impact in every job that may run it: two jobs cannot disagree, and
//! a way cannot call a restart "low" to get past the owner.
//!
//! The types a way declares ([`Allow`], [`Change`], [`Need`]) and the
//! patterns an allowance is written in live in `declare.rs`, below this
//! file; this file checks looks and plans against them.
//!
//! No free word may start with `-`, so a value (a name, an address) can
//! never turn into an option of the program it is passed to.
//!
//! A file a way may change it may also read, so the applier can keep a
//! copy of it before writing over it.

pub use crate::declare::{Allow, Change, Need, Thing};
use crate::declare::{Look, WayAbout};
use crate::plan::{Command, Impact, Plan, Problem};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// May this way ask this question?
pub fn check_look(about: &WayAbout, look: &Look) -> Result<(), String> {
    let allowed = match look {
        Look::Command { program, args } => about.reads.iter().any(|a| a.allows_program(program, args)),
        Look::File { path } => {
            plain_path(path) && (about.reads.iter().any(|a| a.allows_file(path)) || about.changes.iter().any(|c| c.allow.allows_file(path)))
        }
        Look::Probe(probe) => probe.well_formed() && about.reads.contains(&Allow::Probe(probe.kind())),
    };
    if allowed {
        Ok(())
    } else {
        Err(format!("Refused: {} ({} way) did not declare that it reads `{}`.", about.job, about.id, look.shown()))
    }
}

/// May this way carry out this command?
pub fn check_command(about: &WayAbout, command: &Command) -> Result<(), String> {
    if allowing(about, command).next().is_some() {
        Ok(())
    } else {
        Err(format!("Refused: {} ({} way) did not declare that it may run `{}`.", about.job, about.id, command.short()))
    }
}

/// The declared changes that allow this command.
fn allowing<'a>(about: &'a WayAbout, command: &'a Command) -> impl Iterator<Item = &'a Change> {
    about.changes.iter().filter(move |change| match command {
        Command::Run { program, args, .. } => change.allow.allows_program(program, args),
        Command::WriteFile { path, .. } | Command::RemoveFile { path } => plain_path(path) && change.allow.allows_file(path),
    })
}

/// How much harm this command could do, from the way's declaration: the
/// highest impact of the declared changes that allow it. A command nothing
/// allows is high impact (and refused anyway).
pub fn impact_of(about: &WayAbout, command: &Command) -> Impact {
    allowing(about, command).map(|change| change.impact).max().unwrap_or(Impact::High)
}

/// Why this command is high impact: the `does` of the first high change
/// in the way's declaration that allows it (UI-39). `None` when no high
/// change allows it.
pub fn high_reason(about: &WayAbout, command: &Command) -> Option<&'static str> {
    allowing(about, command).find(|change| change.impact == Impact::High).map(|change| change.does)
}

/// Every reason a plan's commands may not run: a command (or undo command)
/// the way did not declare, or a secret on a command line, where other users
/// of the machine can read it (`/proc/<pid>/cmdline`). Secrets go into files.
pub fn refused_commands(way: &WayAbout, plan: &Plan) -> Vec<Problem> {
    let commands = plan.steps.iter().flat_map(|step| step.commands.iter().chain(&step.undo));
    let mut problems = Vec::new();
    for command in commands {
        if let Err(refused) = check_command(way, command) {
            problems.push(Problem::general(refused));
        }
        if matches!(command, Command::Run { .. }) && command.holds_a_secret() {
            let says = format!(
                "Refused: `{}` would put a secret on a command line, where other users of the router can read it. Secrets go into files only.",
                command.short()
            );
            problems.push(Problem::general(says));
        }
    }
    problems
}

/// Absolute, no `..`, no NUL: the only paths wickd touches.
fn plain_path(path: &str) -> bool {
    path.starts_with('/') && !path.contains('\0') && !path.split('/').any(|part| part == ".." || part == ".")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declare::ProbeKind;

    const ABOUT: WayAbout = WayAbout {
        job: "test",
        id: "test",
        title: "Test",
        trade_off: "test",
        source: "",
        reads: &[
            Allow::Program { program: "iw", args: &["dev", "*", "station", "dump"] },
            Allow::File { path: "/var/lib/NetworkManager/dnsmasq-*.leases" },
        ],
        changes: &[
            Change::high(Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] }, "restarts the access point"),
            Change::high(
                Allow::Program { program: "nmcli", args: &["connection", "modify", "*", "ipv4.shared-dhcp-range", "?"] },
                "changes the pool",
            ),
            Change::high(Allow::Program { program: "ip", args: &["route", "replace", "…"] }, "changes a route"),
            Change::high(Allow::File { path: "/etc/hostapd/*.conf" }, "changes the radio's settings"),
            Change::low(Allow::File { path: "/etc/hostapd/*.notes" }, "keeps notes nobody reads"),
        ],
        needs: &[],
    };

    #[test]
    fn a_declared_command_may_run() {
        assert!(check_look(&ABOUT, &Look::command("iw", &["dev", "wlp3s0", "station", "dump"])).is_ok());
        assert!(check_command(&ABOUT, &Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"])).is_ok());
        let range = Command::program("nmcli", &["connection", "modify", "wick-lan", "ipv4.shared-dhcp-range", "10.77.0.100,10.77.0.200"]);
        assert!(check_command(&ABOUT, &range).is_ok());
        let empty = Command::program("nmcli", &["connection", "modify", "wick-lan", "ipv4.shared-dhcp-range", ""]);
        assert!(check_command(&ABOUT, &empty).is_ok(), "a value may be empty");
        let route = Command::program("ip", &["route", "replace", "10.20.0.0/24", "via", "10.77.0.5", "metric", "10"]);
        assert!(check_command(&ABOUT, &route).is_ok());
    }

    #[test]
    fn any_other_word_is_refused() {
        assert!(check_look(&ABOUT, &Look::command("iw", &["dev", "wlp3s0", "del"])).is_err());
        assert!(check_command(&ABOUT, &Command::program("systemctl", &["stop", "hostapd@wlp3s0.service"])).is_err());
        assert!(check_command(&ABOUT, &Command::program("systemctl", &["restart", "ssh.service"])).is_err());
        assert!(check_command(&ABOUT, &Command::program("systemctl", &["restart", "hostapd@wlp3s0.service", "ssh"])).is_err());
    }

    #[test]
    fn a_name_is_never_a_path_or_a_value_with_spaces() {
        assert!(check_command(&ABOUT, &Command::program("systemctl", &["restart", "hostapd@../x.service"])).is_err());
        assert!(check_command(&ABOUT, &Command::program("systemctl", &["restart", "hostapd@a b.service"])).is_err());
    }

    #[test]
    fn a_service_script_is_allowed_one_service_at_a_time() {
        const SCRIPTS: &[Change] = &[
            Change::high(Allow::Program { program: "/etc/init.d/wickd", args: &["restart"] }, "restarts wickd"),
            Change::high(Allow::Program { program: "/etc/init.d/wick-dnsmasq-*", args: &["restart"] }, "restarts the pool"),
            Change::high(Allow::Program { program: "service", args: &["wickd", "restart"] }, "restarts wickd"),
        ];
        let way = WayAbout { changes: SCRIPTS, ..ABOUT };
        assert!(check_command(&way, &Command::program("/etc/init.d/wickd", &["restart"])).is_ok());
        assert!(
            check_command(&way, &Command::program("/etc/init.d/wick-dnsmasq-", &["restart"])).is_err(),
            "the star needs a name after it"
        );
        assert!(check_command(&way, &Command::program("/etc/init.d/wick-dnsmasq-br0", &["restart"])).is_ok());
        assert!(check_command(&way, &Command::program("/etc/init.d/dropbear", &["restart"])).is_err());
        assert!(check_command(&way, &Command::program("/etc/init.d/wickd", &["stop"])).is_err());
        assert!(check_command(&way, &Command::program("/etc/init.d/wick-dnsmasq-../x", &["restart"])).is_err());
        assert!(check_command(&way, &Command::program("service", &["wickd", "restart"])).is_ok());
        assert!(check_command(&way, &Command::program("service", &["sshd", "restart"])).is_err());
    }

    #[test]
    fn a_name_in_a_star_never_starts_with_a_dash() {
        assert!(check_look(&ABOUT, &Look::command("iw", &["dev", "-h", "station", "dump"])).is_err());
    }

    #[test]
    fn a_commands_impact_comes_from_the_declaration_that_allows_it() {
        let restart = Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"]);
        assert_eq!(impact_of(&ABOUT, &restart), Impact::High);
        assert_eq!(impact_of(&ABOUT, &Command::write_file("/etc/hostapd/wlp3s0.notes", "x")), Impact::Low);
        assert_eq!(impact_of(&ABOUT, &Command::program("rm", &["x"])), Impact::High, "undeclared is high (and refused)");
    }

    #[test]
    fn a_free_word_can_never_become_an_option() {
        let sneaky = Command::program("ip", &["route", "replace", "-batch", "/tmp/x"]);
        assert!(check_command(&ABOUT, &sneaky).is_err());
        let sneaky = Command::program("nmcli", &["connection", "modify", "wick-lan", "ipv4.shared-dhcp-range", "--help"]);
        assert!(check_command(&ABOUT, &sneaky).is_err());
    }

    #[test]
    fn a_probe_may_go_out_only_when_its_kind_is_declared_and_its_target_is_well_formed() {
        let way = WayAbout { reads: &[Allow::Probe(ProbeKind::Tcp)], ..ABOUT };
        let at = |text: &str| text.parse().unwrap_or_else(|_| std::net::SocketAddr::from(([0, 0, 0, 0], 0)));
        assert!(check_look(&way, &Look::Probe(crate::Probe::Tcp { address: at("10.77.0.1:53"), timeout_ms: 4000 })).is_ok());
        assert!(check_look(&way, &Look::Probe(crate::Probe::Tcp { address: at("0.0.0.0:53"), timeout_ms: 4000 })).is_err());
        let dns = crate::Probe::Dns { server: at("1.1.1.1:53"), name: "example.com".into(), timeout_ms: 4000 };
        assert!(check_look(&way, &Look::Probe(dns)).is_err(), "dns was not declared");
        assert_eq!(Allow::Probe(ProbeKind::Http).shown(), "probe http");
    }

    #[test]
    fn reading_is_not_changing() {
        assert!(check_command(&ABOUT, &Command::program("iw", &["dev", "wlp3s0", "station", "dump"])).is_err());
    }

    #[test]
    fn a_star_matches_one_name_and_never_a_folder() {
        assert!(check_command(&ABOUT, &Command::write_file("/etc/hostapd/wlp3s0.conf", "")).is_ok());
        assert!(check_command(&ABOUT, &Command::write_file("/etc/hostapd/a/b.conf", "")).is_err());
        assert!(check_command(&ABOUT, &Command::write_file("/etc/hostapd/../shadow.conf", "")).is_err());
        assert!(check_command(&ABOUT, &Command::write_file("/etc/hostapd/.conf", "")).is_err());
    }

    #[test]
    fn a_file_that_may_change_may_also_be_read() {
        assert!(check_look(&ABOUT, &Look::file("/etc/hostapd/wlp3s0.conf")).is_ok());
        assert!(check_look(&ABOUT, &Look::file("/etc/shadow")).is_err());
    }

    #[test]
    fn a_refusal_names_the_job_the_way_and_the_command() {
        let refused = check_command(&ABOUT, &Command::program("rm", &["x"])).err().unwrap_or_default();
        assert_eq!(refused, "Refused: test (test way) did not declare that it may run `rm x`.");
    }

    #[test]
    fn a_secret_on_a_command_line_is_refused_without_showing_it() {
        let leaky = Command::program("systemctl", &["restart", "pw-hunter2"]).hiding("hunter2");
        let plan = Plan::new(vec![crate::plan::Step::new("leak").run(leaky)]);
        let problems = refused_commands(&ABOUT, &plan);
        assert!(problems.iter().any(|p| p.says.contains("secret on a command line")));
        assert!(problems.iter().all(|p| !p.says.contains("hunter2")));
    }
}
