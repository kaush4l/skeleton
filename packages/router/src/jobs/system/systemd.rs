//! The systemd way of the system job: the tools Ubuntu already runs.
//!
//! In plain words: Ubuntu keeps the router's name, its clock and its diary
//! with a family of small programs called systemd. This way asks them, and
//! when the owner changes something, asks them to change it.
//!
//! Expert terms: `hostnamectl` (systemd-hostnamed, the static host name in
//! `/etc/hostname`), `timedatectl` (systemd-timedated: the time zone link
//! `/etc/localtime`, and systemd-timesyncd, an SNTP client, RFC 5905),
//! `journalctl` (the systemd journal), `systemctl reboot`, and the kernel's
//! `/proc/uptime`, `/proc/loadavg` and `/proc/meminfo`.
//!
//! What is read: `/etc/hostname`, the three `/proc` files, `timedatectl
//! show`, `timedatectl list-timezones`, `journalctl -o json --no-pager -n
//! <count>` (the count is the "System log lines shown" parameter) and
//! wickd's journal `/var/lib/wick/journal.log`.
//!
//! What Apply does, one step per thing that can fail on its own:
//!
//! - rename: `hostnamectl set-hostname <new>` (low impact: devices that
//!   find the router by name use the new one; nobody's connection drops);
//!   undo `hostnamectl set-hostname <the name read before>`;
//! - time zone: `timedatectl set-timezone <zone>` (high impact: schedules
//!   follow the local hour); undo with the zone read before;
//! - time sync: `timedatectl set-ntp true|false` (high impact: the clock
//!   can jump, or stops being set); undo with the switch read before;
//! - restart: `systemctl reboot` (high impact), with no undo command: a
//!   restart cannot be taken back;
//! - the log's copy (parity.md 3.3 row 94): write `/etc/rsyslog.d/60-wick-remote.conf`
//!   (or remove it), `rsyslogd -N1`, `systemctl restart rsyslog.service`
//!   (high impact: the file decides where the router's diary goes); undo
//!   puts the file back and restarts rsyslog again.
//!
//! Undo always puts back what the machine had as read just before, never
//! what the old settings said. Nothing runs when the machine already
//! matches.

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{name_change, ntp_change, zone_change, Seen, Settings, System, TimeZone, CHANGE_JOURNAL, LOG_LINES};
use crate::net::HostName;
use crate::programs::{journalctl, proc, rsyslog, timedatectl};

/// The router's static host name.
const HOSTNAME_FILE: &str = "/etc/hostname";

pub const WAY: WayAbout = WayAbout {
    job: "system",
    id: "systemd",
    title: "systemd's own tools",
    trade_off: "Uses what Ubuntu already runs (hostnamectl, timedatectl, the journal, systemctl, rsyslog), so nothing to install; it does not serve the time to home devices (the Time server page does, with chrony), and a restart cannot be undone.",
    reads: &[
        Allow::File { path: HOSTNAME_FILE },
        proc::READ_UPTIME,
        proc::READ_LOAD,
        proc::READ_MEMORY,
        timedatectl::READ_SHOW,
        timedatectl::READ_ZONES,
        journalctl::READ_TAIL,
        Allow::File { path: CHANGE_JOURNAL },
        rsyslog::READ_MAIN,
    ],
    changes: &[
        Change::low(
            Allow::Program { program: "hostnamectl", args: &["set-hostname", "*"] },
            "renames the router; devices that find it by name use the new name, and nobody's connection drops",
        ),
        Change::high(
            Allow::Program { program: "timedatectl", args: &["set-timezone", "?"] },
            "changes the local hour that schedules run by and pages show: a schedule can fire at another time",
        ),
        Change::high(
            Allow::Program { program: "timedatectl", args: &["set-ntp", "true"] },
            "lets time servers set the clock: it can jump once, which moves schedules and certificate checks",
        ),
        Change::high(
            Allow::Program { program: "timedatectl", args: &["set-ntp", "false"] },
            "stops setting the clock from time servers: on a board without a clock battery the time is wrong after the next start",
        ),
        Change::high(
            Allow::Program { program: "systemctl", args: &["reboot"] },
            "restarts the router: everyone is cut off for about a minute, and there is nothing to undo",
        ),
        rsyslog::WRITE_DROP_IN,
        rsyslog::CHECK,
        rsyslog::RESTART,
    ],
    needs: &[
        Need { thing: Thing::Program("hostnamectl"), why: "renames the router", install: "apt install systemd" },
        Need { thing: Thing::Program("timedatectl"), why: "reads and sets the clock and the time zone", install: "apt install systemd" },
        Need { thing: Thing::Program("journalctl"), why: "reads the system log", install: "apt install systemd" },
        Need { thing: Thing::Program("systemctl"), why: "restarts the router", install: "apt install systemd" },
    ],
    source: file!(),
};

pub struct Systemd;

/// The log line count to ask for: the parameter, within its range.
fn log_lines(settings: &Settings) -> u32 {
    let wanted = settings.tuning.get(&LOG_LINES).clamp(LOG_LINES.min, LOG_LINES.max);
    u32::try_from(wanted).unwrap_or(0)
}

fn hostname() -> Look {
    Look::file(HOSTNAME_FILE)
}

fn change_journal() -> Look {
    Look::file(CHANGE_JOURNAL)
}

impl Way<System> for Systemd {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        vec![
            hostname(),
            proc::uptime(),
            proc::load(),
            proc::memory(),
            timedatectl::show(),
            timedatectl::zones(),
            journalctl::tail(log_lines(settings)),
            change_journal(),
            rsyslog::main_config(),
            rsyslog::drop_in(),
        ]
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = Seen { source: "/etc/hostname, /proc, timedatectl, journalctl and wickd's journal".into(), ..Seen::default() };
        let mut unread = |what: &str, look: &Look| {
            if let Some(Answer::Failed(why)) = answers.get(look) {
                seen.notes.push(format!("{what} could not be read: {why}"));
            }
        };
        for (what, look) in [
            ("The router's name (/etc/hostname)", hostname()),
            ("/proc/uptime", proc::uptime()),
            ("/proc/loadavg", proc::load()),
            ("/proc/meminfo", proc::memory()),
            ("The list of time zones", timedatectl::zones()),
        ] {
            unread(what, &look);
        }
        let first_line = |text: &str| {
            text.lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
                .map(|l| journalctl::tidy(l, crate::net::LABEL_MOST + 1))
        };
        seen.hostname = answers.text(&hostname()).and_then(first_line);
        seen.uptime = answers.text(&proc::uptime()).and_then(proc::parse_uptime);
        seen.load = answers.text(&proc::load()).and_then(proc::parse_load);
        seen.memory = answers.text(&proc::memory()).and_then(proc::parse_memory);
        match answers.get(&timedatectl::show()) {
            Some(Answer::Text(text)) => match timedatectl::parse_show(text) {
                Ok(clock) => seen.clock = Some(clock),
                Err(why) => seen.notes.push(why),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("The clock (timedatectl show) could not be read: {why}")),
            _ => {}
        }
        seen.zones = answers.text(&timedatectl::zones()).map(timedatectl::parse_zones);
        match answers.get(&journalctl::tail(log_lines(settings))) {
            Some(Answer::Text(text)) => match journalctl::parse_entries(text) {
                Ok(entries) => seen.logs = Some(entries),
                Err(why) => seen.notes.push(why),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("The system log could not be read: {why}")),
            _ => {}
        }
        seen.rsyslog = match answers.get(&rsyslog::main_config()) {
            Some(Answer::Text(_)) => Some(true),
            Some(Answer::NoSuchFile) => Some(false),
            _ => None,
        };
        match answers.get(&rsyslog::drop_in()) {
            Some(Answer::Text(text)) => seen.remote_log = Some(text.clone()),
            Some(Answer::Failed(why)) => seen.notes.push(format!("wick's rsyslog file could not be read: {why}")),
            _ => {}
        }
        match answers.get(&change_journal()) {
            Some(Answer::Text(text)) => {
                seen.changes = Some(text.lines().filter(|l| !l.trim().is_empty()).map(super::change_line).collect())
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("wickd's journal could not be read: {why}")),
            _ => {}
        }
        (seen, ())
    }

    fn in_use(&self, _seen: &Seen, _facts: &()) -> bool {
        // systemd runs the board; there is no other way to choose from.
        true
    }

    fn adopt(&self, seen: &Seen, _facts: &()) -> (Settings, ()) {
        let hostname = seen.hostname.as_deref().and_then(|name| HostName::parse(name).ok());
        let time_zone = seen.clock.as_ref().and_then(|c| TimeZone::parse(&c.time_zone).ok());
        let ntp = seen.clock.as_ref().is_none_or(|c| c.ntp);
        let log_server = seen.remote_log.as_deref().and_then(rsyslog::parse_drop_in);
        (Settings { hostname, time_zone, ntp, log_server, ..Settings::default() }, ())
    }

    fn check(&self, old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Problem> {
        let mut problems = Vec::new();
        if new.hostname != old.hostname && new.hostname.is_some() && seen.hostname.is_none() {
            problems.push(Problem::about(
                "hostname",
                "The router's name (/etc/hostname) could not be read, so it cannot be changed: undo would not know what to put back.",
            ));
        }
        if name_change(new, seen).is_some() && seen.hostname.as_deref().is_some_and(|now| HostName::parse(now).is_err()) {
            problems.push(Problem::about(
                "hostname",
                "The router's name now is not a plain host name (letters, digits and -), so undo could not put it back. Rename it on the router with hostnamectl first.",
            ));
        }
        let clock_wanted = new.time_zone != old.time_zone || new.ntp != old.ntp;
        if clock_wanted && seen.clock.is_none() {
            problems.push(Problem::general("The clock (timedatectl show) could not be read, so the time zone and time sync cannot be changed: undo would not know what to put back."));
        }
        if zone_change(new, seen).is_some() && seen.clock.as_ref().is_some_and(|c| TimeZone::parse(&c.time_zone).is_err()) {
            problems.push(Problem::about("time_zone", "The time zone now is not one this page could put back, so it cannot be changed here. Set it on the router with timedatectl first."));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        let mut steps = Vec::new();
        if let (Some(wanted), Some(now)) = (name_change(new, seen), seen.hostname.as_deref().and_then(|n| HostName::parse(n).ok())) {
            steps.push(
                Step::new(format!("Rename the router from {now} to {wanted}"))
                    .run(Command::program("hostnamectl", &["set-hostname", wanted.as_str()]))
                    .undo(Command::program("hostnamectl", &["set-hostname", now.as_str()]))
                    .notice("Devices that reach the router by its name use the new name from now on."),
            );
        }
        if let (Some(wanted), Some(now)) = (zone_change(new, seen), seen.clock.as_ref().and_then(|c| TimeZone::parse(&c.time_zone).ok())) {
            steps.push(
                Step::new(format!("Set the time zone to {wanted} (it is {now} now)"))
                    .run(Command::program("timedatectl", &["set-timezone", wanted.as_str()]))
                    .undo(Command::program("timedatectl", &["set-timezone", now.as_str()]))
                    .notice("The clock itself does not change; the local hour on pages and for schedules does."),
            );
        }
        if let Some(on) = ntp_change(new, seen) {
            let (word, back, says, notice) = if on {
                ("true", "false", "Switch on setting the clock from time servers", "The clock may jump once to the right time.")
            } else {
                (
                    "false",
                    "true",
                    "Switch off setting the clock from time servers",
                    "From now on the clock drifts; on this board it is wrong after every start.",
                )
            };
            steps.push(
                Step::new(says)
                    .run(Command::program("timedatectl", &["set-ntp", word]))
                    .undo(Command::program("timedatectl", &["set-ntp", back]))
                    .notice(notice),
            );
        }
        steps.extend(remote_log_step(new, seen));
        if new.reboot {
            steps.push(Step::new("Restart the router").run(Command::program("systemctl", &["reboot"])).notice(
                "Everyone is cut off for about a minute while the router restarts. A restart has no undo; the router comes back with the settings it has, and wickd notes in its journal that the change was never kept.",
            ));
        }
        Plan::new(steps)
    }
}

/// The step that makes wick's rsyslog file what the settings say, or none
/// when it already is. `rsyslogd -N1` checks before rsyslog restarts; undo
/// puts the file back (the applier) and restarts rsyslog again.
fn remote_log_step(new: &Settings, seen: &Seen) -> Option<Step> {
    let (says, command) = match &new.log_server {
        Some(server) => {
            let text = rsyslog::drop_in_text(server);
            if seen.remote_log.as_deref() == Some(text.as_str()) {
                return None;
            }
            (format!("Send a copy of the system log to {server}"), Command::write_file(rsyslog::DROP_IN, text))
        }
        None => {
            seen.remote_log.as_ref()?;
            ("Stop sending a copy of the system log elsewhere".to_string(), Command::remove_file(rsyslog::DROP_IN))
        }
    };
    Some(
        Step::new(says)
            .run(command)
            .run(rsyslog::check())
            .run(rsyslog::restart())
            .undo(rsyslog::restart())
            .notice("rsyslog restarts; lines written meanwhile wait in the journal. Nobody's connection changes."),
    )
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
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    fn shown(commands: &[Command]) -> Vec<String> {
        commands.iter().map(Command::shown).collect()
    }

    #[test]
    fn the_board_is_adopted_as_it_is_so_the_first_start_changes_nothing() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("systemd"));
        let settings = concept.settings();
        assert!(settings.contains("\"hostname\": \"wick-board\"") && settings.contains("\"time_zone\": \"Etc/UTC\""));
        assert!(settings.contains("\"ntp\": true") && !settings.contains("reboot"));
        assert!(propose(&concept, &[("ntp", "on"), ("reboot", "off")]).plan().is_empty());
    }

    #[test]
    fn a_log_server_writes_one_forwarding_file_checks_it_and_restarts_rsyslog() {
        let proposal = propose(&adopted(), &[("log_server", "192.168.1.20"), ("log_protocol", "tcp")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let commands = shown(&step.commands);
        assert!(commands[0].starts_with("write /etc/rsyslog.d/60-wick-remote.conf:"));
        assert!(commands[0].contains("target=\"192.168.1.20\" port=\"514\" protocol=\"tcp\""));
        assert_eq!(commands[1..], ["rsyslogd -N1".to_string(), "systemctl restart rsyslog.service".to_string()]);
        assert_eq!(shown(&step.undo), ["systemctl restart rsyslog.service"]);
        assert_eq!(proposal.impact(), Impact::High, "it decides where the router's diary goes");
        assert!(proposal.settings().contains("\"log_server\": \"tcp 192.168.1.20:514\""));
    }

    #[test]
    fn a_log_server_that_is_not_one_address_is_refused() {
        let proposal = propose(&adopted(), &[("log_server", "192.0.2.1\" protocol=\"x")]);
        assert!(proposal.problems().iter().any(|p| p.setting.as_deref() == Some("log_server")), "{:?}", proposal.problems());
    }

    #[test]
    fn the_page_warns_that_the_boards_battery_clock_reads_1970() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("no battery clock") && text.contains("Thu 1970-01-01 21:03:51 UTC"));
        assert!(text.contains("21 h 3 min") && text.contains("4.65, 4.36, 4.32"));
        assert!(text.contains("AP-STA-CONNECTED"), "the system log is shown");
    }

    #[test]
    fn a_new_time_zone_is_one_high_impact_step_undone_with_the_zone_read_before() {
        let proposal = propose(&adopted(), &[("time_zone", "Europe/Berlin")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(shown(&step.commands), ["timedatectl set-timezone Europe/Berlin"]);
        assert_eq!(shown(&step.undo), ["timedatectl set-timezone Etc/UTC"]);
        assert_eq!((step.impact(), proposal.impact()), (Impact::High, Impact::High));
    }

    #[test]
    fn a_new_name_is_one_low_impact_step_undone_with_the_name_read_before() {
        let proposal = propose(&adopted(), &[("hostname", "Home-Router")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(shown(&step.commands), ["hostnamectl set-hostname home-router"]);
        assert_eq!(shown(&step.undo), ["hostnamectl set-hostname wick-board"]);
        assert_eq!(proposal.impact(), Impact::Low);
    }

    #[test]
    fn switching_time_sync_off_is_high_impact_and_undone_by_switching_it_on() {
        let proposal = propose(&adopted(), &[("ntp", "off")]);
        let step = &proposal.plan().steps[0];
        assert_eq!(
            (shown(&step.commands), shown(&step.undo)),
            (vec!["timedatectl set-ntp false".to_string()], vec!["timedatectl set-ntp true".to_string()])
        );
        assert_eq!(step.impact(), Impact::High);
    }

    #[test]
    fn a_restart_is_one_high_impact_step_with_no_undo_and_is_not_stored() {
        let proposal = propose(&adopted(), &[("reboot", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(shown(&step.commands), ["systemctl reboot"]);
        assert!(step.undo.is_empty());
        assert_eq!(proposal.impact(), Impact::High);
        assert!(!proposal.settings().contains("reboot"), "after the restart the form shows it off again");
    }

    #[test]
    fn a_restart_with_a_rename_in_the_same_plan_is_refused() {
        let proposal = propose(&adopted(), &[("reboot", "on"), ("hostname", "home-router")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("as a change of its own")));
    }

    #[test]
    fn a_reserved_or_badly_shaped_name_is_refused_before_any_plan() {
        for bad in ["wpad", "-x", "two words", "a.b", "1234"] {
            let proposal = propose(&adopted(), &[("hostname", bad)]);
            assert!(!proposal.is_ready(), "{bad}");
        }
    }

    #[test]
    fn the_page_lists_the_time_zone_names_it_accepts() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("written Region/City. Regions: Africa, America"), "{text}");
    }

    #[test]
    fn a_hostile_time_zone_never_reaches_a_command() {
        let proposal = propose(&adopted(), &[("time_zone", "Etc/UTC --adjust-system-clock")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("not a time zone name")));
        assert!(proposal.plan().is_empty());
    }

    /// A board whose /etc/hostname holds a name undo could not put back and
    /// whose clock cannot be asked (written by hand: synthetic).
    fn odd_board(way: &WayAbout, look: &Look) -> Answer {
        match look {
            Look::File { path } if path == HOSTNAME_FILE => Answer::Text("ubuntu.localdomain\n".into()),
            _ if look == &timedatectl::show() => Answer::Failed("timedatectl: not found".into()),
            _ => Simulated::new().look(way, look),
        }
    }

    #[test]
    fn what_undo_could_not_put_back_cannot_be_changed() {
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut odd_board);
        concept.look(&mut odd_board);
        let renamed = propose(&concept, &[("hostname", "router")]);
        assert!(renamed.problems().iter().any(|p| p.says.contains("not a plain host name")));
        let zoned = propose(&concept, &[("time_zone", "Europe/Berlin")]);
        assert!(zoned.problems().iter().any(|p| p.says.contains("could not be read")));
        assert!(concept.page().labels().join("\n").contains("timedatectl could not be asked"));
    }

    #[test]
    fn a_parameter_out_of_range_in_a_hand_edited_file_is_refused() {
        let mut concept = super::super::concept();
        let file = r#"{"way": "systemd", "settings": {"hostname": "wick-board", "time_zone": "Etc/UTC", "ntp": true, "tuning": {"log_lines_shown": 100000}}}"#;
        assert!(concept.load(file).is_err_and(|e| e.contains("System log lines shown")));
    }

    #[test]
    fn the_log_count_asked_for_follows_the_parameter() {
        let concept = adopted();
        let proposal = propose(&concept, &[("log_lines_shown", "50")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
        assert_eq!(proposal.impact(), Impact::High, "a parameter is an advanced setting");
        let mut settings = Settings::default();
        settings.tuning.set(&LOG_LINES, 50);
        assert!(Systemd.looks(&settings, &(), &Seen::default(), &()).contains(&journalctl::tail(50)));
    }
}
