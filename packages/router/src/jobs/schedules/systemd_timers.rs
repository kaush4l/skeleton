//! The systemd-timers way of keeping the timetable: one timer per line.
//!
//! In plain words: systemd, the program that starts everything on the
//! router, also keeps alarm clocks. For each line of the timetable this way
//! sets one alarm (two for a window: one for the start, one for the end).
//! systemd keeps the time even while wickd restarts. When an alarm rings it
//! does not change the router itself: it only leaves a note, a small empty
//! file named after the line, and wickd picks the note up on its next tick
//! and makes the approved change through its usual path.
//!
//! Its files, one pair per line and edge (`<name>` is the line's name;
//! a window's end adds `-end`):
//!
//! - `/etc/systemd/system/wick-schedule-<name>.timer`: when
//!   (`OnCalendar=Mon,Tue *-*-* 23:00:00`, in the router's local time zone),
//!   `AccuracySec=1s` (on the minute, not up to a minute late), and
//!   `Persistent=false`: a time missed while the router was off is **not**
//!   caught up later (a "hide the Wi-Fi at 23:00" must not happen at 09:00
//!   because the router was off at 23:00);
//! - `/etc/systemd/system/wick-schedule-<name>.service`: what ringing does,
//!   `/usr/bin/install -D -m 600 /dev/null /var/lib/wick/schedules/due/<name>`
//!   (an empty note, owner-only, its folder made if needed).
//!
//! The units are named `wick-schedule-*`, not just `wick-*`, so this job's
//! allowance can never reach another job's units (the address pool's
//! `wick-dnsmasq@.service` lives in the same folder).
//!
//! Expert terms: systemd timer units (`systemd.timer(5)`, calendar events in
//! `systemd.time(7)`), `systemctl daemon-reload`, `enable --now`.
//!
//! What is read: the timetable file, the unit files of every line (the
//! lines in the settings and the lines armed now), which timers run
//! (`systemctl list-units --all --type=timer --plain --no-legend`), and the
//! router's local time and sync state (shared with the wickd-clock way).
//!
//! What Apply does, in up to four steps, each high impact: stop the timers
//! of lines that were removed; write the unit files that change (and remove
//! those of removed lines), then `systemctl daemon-reload`; start new timers
//! (`systemctl enable --now`) and restart changed ones; write the timetable
//! file. Undo, newest step first: put the timetable back; stop the timers
//! that were started; put every unit file back, reload, and restart the
//! changed timers; start again the timers that were stopped.

use std::collections::{BTreeMap, BTreeSet};

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{see_common, timetable_text, Edge, Entry, EntryName, Schedules, Seen, Settings, END_SUFFIX, TIMETABLE};
use crate::programs::{date, systemctl, timedatectl};

/// The folder systemd reads units written by hand (`systemd.unit(5)`).
const UNIT_FOLDER: &str = "/etc/systemd/system";
/// Every unit this way writes starts with this.
const UNIT_PREFIX: &str = "wick-schedule-";
/// Where a ringing timer leaves its note for wickd.
const DUE_FOLDER: &str = "/var/lib/wick/schedules/due";

pub const WAY: WayAbout = WayAbout {
    job: "schedules",
    id: "systemd-timers",
    title: "systemd timers",
    trade_off: "systemd keeps the time, so a timer still fires while wickd restarts and wickd picks up its note when it is back; it writes two unit files per time into /etc/systemd/system, and a time missed while the router was off is skipped, never caught up.",
    reads: &[systemctl::READ_TIMERS, date::READ_LOCAL_TIME, timedatectl::READ_SHOW, Allow::File { path: TIMETABLE }],
    changes: &[
        Change::high(
            Allow::File { path: "/etc/systemd/system/wick-schedule-*.timer" },
            "arms a timed change: systemd fires it at the line's time, even when nobody watches",
        ),
        Change::high(
            Allow::File { path: "/etc/systemd/system/wick-schedule-*.service" },
            "says what a timer does when it fires: it leaves a note that makes wickd run the approved change",
        ),
        Change::low(
            Allow::Program { program: "systemctl", args: &["daemon-reload"] },
            "makes systemd read its unit files again; running services keep running",
        ),
        Change::high(
            Allow::Program { program: "systemctl", args: &["enable", "--now", "wick-schedule-*.timer"] },
            "starts a timer: from now on its line runs at its time, even after a restart",
        ),
        Change::high(
            Allow::Program { program: "systemctl", args: &["disable", "--now", "wick-schedule-*.timer"] },
            "stops a timer: its line no longer runs (a window it started stays as it is until changed)",
        ),
        Change::high(
            Allow::Program { program: "systemctl", args: &["restart", "wick-schedule-*.timer"] },
            "restarts a timer so it follows its new time",
        ),
        Change::high(Allow::File { path: TIMETABLE }, "arms timed changes that run when nobody watches: wickd runs only the lines listed here"),
        Change::low(
            Allow::File { path: "/var/lib/wick/schedules/due/*" },
            "removes the note that a timer fired, once wickd has picked it up",
        ),
    ],
    needs: &[Need { thing: Thing::Program("systemctl"), why: "keeps the timers", install: "apt install systemd" }],
    source: file!(),
};

pub struct SystemdTimers;

/// What only this way needs: its unit files as they are now (by path,
/// only those that exist), and which of its timers run (`None` when the
/// list could not be read).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub files: BTreeMap<String, String>,
    pub running: Option<BTreeSet<String>>,
}

/// `wick-schedule-<name>` or `wick-schedule-<name>-end`.
fn unit(name: &EntryName, edge: Edge) -> String {
    match edge {
        Edge::Start => format!("{UNIT_PREFIX}{name}"),
        Edge::End => format!("{UNIT_PREFIX}{name}{END_SUFFIX}"),
    }
}

fn timer_path(name: &EntryName, edge: Edge) -> String {
    format!("{UNIT_FOLDER}/{}.timer", unit(name, edge))
}

fn service_path(name: &EntryName, edge: Edge) -> String {
    format!("{UNIT_FOLDER}/{}.service", unit(name, edge))
}

/// The note a ringing timer leaves: `/var/lib/wick/schedules/due/<name>`
/// (or `<name>-end`). wickd reads and removes it with this way's
/// declaration.
pub fn due_file(name: &EntryName, edge: Edge) -> String {
    match edge {
        Edge::Start => format!("{DUE_FOLDER}/{name}"),
        Edge::End => format!("{DUE_FOLDER}/{name}{END_SUFFIX}"),
    }
}

/// The edges a line has: its start, and its end if it is a window.
fn edges(entry: &Entry) -> Vec<Edge> {
    if entry.end.is_some() {
        vec![Edge::Start, Edge::End]
    } else {
        vec![Edge::Start]
    }
}

/// The timer file for one edge. Every value is a checked type (a name,
/// days, a time), so nothing else can get into it; none can hold a `%`
/// (systemd's specifier sign).
fn timer_file(entry: &Entry, edge: Edge) -> String {
    let (days, at, which) = match (edge, entry.end) {
        (Edge::End, Some(end)) => (entry.end_days(), end, "end"),
        _ => (entry.days, entry.start, "start"),
    };
    let day_part = days.systemd();
    let calendar = if day_part.is_empty() { format!("*-*-* {at}:00") } else { format!("{day_part} *-*-* {at}:00") };
    [
        "# Written by wick-router (schedules, systemd timers way). wickd rewrites it; change the timetable on the Schedules page."
            .to_string(),
        "[Unit]".into(),
        format!("Description=wick-router schedule {} ({which})", entry.name),
        String::new(),
        "[Timer]".into(),
        format!("OnCalendar={calendar}"),
        "AccuracySec=1s".into(),
        "Persistent=false".into(),
        format!("Unit={}.service", unit(&entry.name, edge)),
        String::new(),
        "[Install]".into(),
        "WantedBy=timers.target".into(),
    ]
    .join("\n")
        + "\n"
}

/// The service file for one edge: it only leaves the note for wickd.
fn service_file(entry: &Entry, edge: Edge) -> String {
    let which = if edge == Edge::End { "end" } else { "start" };
    [
        "# Written by wick-router (schedules, systemd timers way). wickd rewrites it; change the timetable on the Schedules page."
            .to_string(),
        "[Unit]".into(),
        format!("Description=wick-router schedule {} ({which}): tell wickd it is time", entry.name),
        String::new(),
        "[Service]".into(),
        "Type=oneshot".into(),
        format!("ExecStart=/usr/bin/install -D -m 600 /dev/null {}", due_file(&entry.name, edge)),
    ]
    .join("\n")
        + "\n"
}

/// Every unit file these lines need, by path.
fn wanted_files(entries: &[Entry]) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for entry in entries {
        for edge in edges(entry) {
            files.insert(timer_path(&entry.name, edge), timer_file(entry, edge));
            files.insert(service_path(&entry.name, edge), service_file(entry, edge));
        }
    }
    files
}

/// The unit files to look at: both edges of every line in the settings and
/// every line armed now (a removed line's files must be found to remove).
fn unit_looks(names: impl Iterator<Item = EntryName>) -> Vec<Look> {
    let mut looks = Vec::new();
    for name in names {
        for edge in [Edge::Start, Edge::End] {
            looks.push(Look::file(&timer_path(&name, edge)));
            looks.push(Look::file(&service_path(&name, edge)));
        }
    }
    looks
}

/// `/etc/systemd/system/wick-schedule-night.timer` -> `wick-schedule-night.timer`.
fn timer_unit(path: &str) -> Option<String> {
    let file = path.strip_prefix(UNIT_FOLDER)?.strip_prefix('/')?;
    file.ends_with(".timer").then(|| file.to_string())
}

impl Way<Schedules> for SystemdTimers {
    type Own = ();
    type Facts = Facts;
    // Round-3 CD3-01: said, not built (integration record).
    const WHY_NO_HANDOVER: &'static str = "both ways keep the same timetable file, and a move must stop every timer and hand each line to wickd's tick (or back) with no minute in which a line runs twice or not at all; that plan is not written, so it is not offered.";

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), seen: &Seen, _facts: &Facts) -> Vec<Look> {
        // Round one: the timetable, the clock, the running timers, and the
        // files of the lines in the settings. Round two, once the timetable
        // is read: the files of lines armed now but no longer in the settings.
        let mut looks = vec![Look::file(TIMETABLE), date::local_time(), timedatectl::show(), systemctl::timers()];
        let names = settings.entries.iter().chain(seen.armed.iter().flatten()).map(|e| e.name.clone());
        let unique: BTreeSet<EntryName> = names.collect();
        looks.extend(unit_looks(unique.into_iter()));
        looks
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let mut seen = Seen { source: "the timetable file and the wick-schedule-* units in /etc/systemd/system".into(), ..Seen::default() };
        let mut facts = Facts::default();
        see_common(answers, &mut seen);
        for (look, answer) in answers.iter() {
            let Look::File { path } = look else { continue };
            if !path.starts_with(UNIT_FOLDER) {
                continue;
            }
            match answer {
                Answer::Text(text) => {
                    facts.files.insert(path.clone(), text.clone());
                }
                Answer::Failed(why) => seen.notes.push(format!("{path} could not be read: {why}")),
                Answer::NoSuchFile => {}
            }
        }
        facts.running = answers.text(&systemctl::timers()).map(|text| {
            let units = systemctl::parse_units(text);
            units.into_iter().filter(|u| u.unit.starts_with(UNIT_PREFIX) && u.active == "active").map(|u| u.unit).collect()
        });
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, facts: &Facts) -> bool {
        match &seen.armed {
            None => false,
            Some(armed) => armed.first().is_none_or(|first| facts.files.contains_key(&timer_path(&first.name, Edge::Start))),
        }
    }

    fn adopt(&self, seen: &Seen, _facts: &Facts) -> (Settings, ()) {
        (Settings { entries: seen.armed.clone().unwrap_or_default(), tuning: Default::default() }, ())
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &Facts) -> Vec<Problem> {
        // systemd can keep any timetable the job allows: the job's grammar
        // already keeps names, days and times to what a unit file can hold.
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Plan {
        let wanted = wanted_files(&new.entries);
        let removed: Vec<&String> = facts.files.keys().filter(|path| !wanted.contains_key(*path)).collect();
        let written: Vec<(&String, &String)> = wanted.iter().filter(|(path, content)| facts.files.get(*path) != Some(*content)).collect();
        let stop: Vec<String> = removed.iter().filter_map(|p| timer_unit(p)).collect();
        // A timer is new when its file was missing; changed when its timer or
        // service file differs; stopped when its files are right but it does
        // not run.
        let mut new_timers = Vec::new();
        let mut changed_timers = Vec::new();
        let mut stopped_timers = Vec::new();
        for entry in &new.entries {
            for edge in edges(entry) {
                let (timer, service) = (timer_path(&entry.name, edge), service_path(&entry.name, edge));
                let name = format!("{}.timer", unit(&entry.name, edge));
                let differs = |path: &String| facts.files.get(path) != wanted.get(path);
                if !facts.files.contains_key(&timer) {
                    new_timers.push(name);
                } else if differs(&timer) || differs(&service) {
                    changed_timers.push(name);
                } else if facts.running.as_ref().is_some_and(|running| !running.contains(&name)) {
                    stopped_timers.push(name);
                }
            }
        }
        let mut steps = Vec::new();
        if !stop.is_empty() {
            let mut step = Step::new("Stop the timers of lines you removed");
            for timer in &stop {
                step = step.run(Command::program("systemctl", &["disable", "--now", timer]));
                step = step.undo(Command::program("systemctl", &["enable", "--now", timer]));
            }
            steps.push(step.notice("Those lines no longer run. A window that already started stays as it is until you change that page."));
        }
        if !removed.is_empty() || !written.is_empty() {
            let mut step = Step::new("Write the timer files (and remove those of lines you removed), then have systemd read them");
            for path in &removed {
                step = step.run(Command::remove_file(path));
            }
            for (path, content) in &written {
                step = step.run(Command::write_file(path, content.as_str()));
            }
            step = step.run(Command::program("systemctl", &["daemon-reload"])).undo(Command::program("systemctl", &["daemon-reload"]));
            for timer in &changed_timers {
                step = step.undo(Command::program("systemctl", &["restart", timer]));
            }
            steps.push(step);
        }
        if !new_timers.is_empty() || !changed_timers.is_empty() || !stopped_timers.is_empty() {
            let mut step = Step::new("Start the timers");
            for timer in new_timers.iter().chain(&stopped_timers) {
                step = step.run(Command::program("systemctl", &["enable", "--now", timer]));
                step = step.undo(Command::program("systemctl", &["disable", "--now", timer]));
            }
            for timer in &changed_timers {
                step = step.run(Command::program("systemctl", &["restart", timer]));
            }
            steps.push(step.notice(
                "From now on systemd fires these at their times, and wickd makes each approved change; each run is written in the journal.",
            ));
        }
        if seen.armed.clone().unwrap_or_default() != new.entries {
            steps.push(Step::new("Write the timetable wickd follows").run(Command::write_file(TIMETABLE, timetable_text(&new.entries))));
        }
        Plan::new(steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    const NIGHT: &str = "night-hide daily 23:00-07:00 wireless-network hidden=on/off";
    /// A one-shot line on a job every copy of this program has (the guide's
    /// example uses the System page's restart).
    const RESTART: &str = "sunday-signal sun 04:00 devices weak_signal_dbm=-75";

    fn entry(line: &str) -> Entry {
        super::super::parse_entry(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    fn name(text: &str) -> EntryName {
        EntryName::parse(text).unwrap_or_else(|e| panic!("{e}"))
    }

    fn concept_on(board: &Simulated) -> Concept {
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

    /// The simulated board with these lines armed: timetable and unit
    /// files written through the machine with this way's declaration
    /// (synthetic: the board runs no wick timers).
    fn armed(lines: &[&str]) -> Simulated {
        let board = Simulated::new();
        let entries: Vec<Entry> = lines.iter().map(|l| entry(l)).collect();
        for (path, content) in wanted_files(&entries) {
            assert!(board.run(&WAY, &Command::write_file(&path, content)).is_ok());
        }
        assert!(board.run(&WAY, &Command::write_file(TIMETABLE, timetable_text(&entries))).is_ok());
        board
    }

    fn shown(commands: &[Command]) -> Vec<String> {
        commands.iter().map(Command::short).collect()
    }

    #[test]
    fn on_the_board_with_nothing_armed_this_way_is_chosen_with_an_empty_timetable() {
        let concept = concept_on(&Simulated::new());
        assert_eq!(concept.way().map(|w| w.id), Some("systemd-timers"));
        assert!(concept.page().labels().join("\n").contains("Nothing happens by the clock yet"));
    }

    #[test]
    fn a_new_window_writes_four_units_reloads_starts_two_timers_and_writes_the_timetable() {
        let proposal = propose(&concept_on(&Simulated::new()), &[("entries", NIGHT)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        assert_eq!(steps.len(), 3);
        assert_eq!(
            shown(&steps[0].commands),
            [
                "write /etc/systemd/system/wick-schedule-night-hide-end.service (7 lines)",
                "write /etc/systemd/system/wick-schedule-night-hide-end.timer (12 lines)",
                "write /etc/systemd/system/wick-schedule-night-hide.service (7 lines)",
                "write /etc/systemd/system/wick-schedule-night-hide.timer (12 lines)",
                "systemctl daemon-reload",
            ]
        );
        assert_eq!(shown(&steps[0].undo), ["systemctl daemon-reload"]);
        assert_eq!(
            shown(&steps[1].commands),
            ["systemctl enable --now wick-schedule-night-hide.timer", "systemctl enable --now wick-schedule-night-hide-end.timer"]
        );
        assert_eq!(
            shown(&steps[1].undo),
            ["systemctl disable --now wick-schedule-night-hide.timer", "systemctl disable --now wick-schedule-night-hide-end.timer"]
        );
        assert_eq!(shown(&steps[2].commands), ["write /var/lib/wick/schedules/timetable.json (5 lines)"]);
        assert!(steps.iter().all(|s| s.impact() == Impact::High));
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn the_timer_fires_on_the_lines_days_on_the_minute_and_never_catches_up() {
        let restart = entry("sunday-restart sun 04:00 system reboot=on");
        let timer = timer_file(&restart, Edge::Start);
        assert!(timer.contains("OnCalendar=Sun *-*-* 04:00:00\n"));
        assert!(timer.contains("AccuracySec=1s\n") && timer.contains("Persistent=false\n"));
        assert!(timer.contains("Unit=wick-schedule-sunday-restart.service\n"));
        let night = entry("night-hide weekdays 23:00-07:00 wireless-network hidden=on/off");
        assert!(timer_file(&night, Edge::Start).contains("OnCalendar=Mon,Tue,Wed,Thu,Fri *-*-* 23:00:00\n"));
        assert!(timer_file(&night, Edge::End).contains("OnCalendar=Tue,Wed,Thu,Fri,Sat *-*-* 07:00:00\n"), "it ends the next morning");
        assert!(timer_file(&entry(NIGHT), Edge::Start).contains("OnCalendar=*-*-* 23:00:00\n"));
    }

    #[test]
    fn a_service_only_leaves_a_note_for_wickd() {
        let service = service_file(&entry(NIGHT), Edge::End);
        assert!(service.contains("Type=oneshot\n"));
        assert!(service.ends_with("ExecStart=/usr/bin/install -D -m 600 /dev/null /var/lib/wick/schedules/due/night-hide-end\n"));
        assert_eq!(service.matches("ExecStart").count(), 1);
    }

    #[test]
    fn the_note_is_named_after_the_line_and_its_end() {
        assert_eq!(due_file(&name("night-hide"), Edge::Start), "/var/lib/wick/schedules/due/night-hide");
        assert_eq!(due_file(&name("night-hide"), Edge::End), "/var/lib/wick/schedules/due/night-hide-end");
    }

    #[test]
    fn wickd_may_read_and_remove_a_note_with_this_declaration_and_nothing_else() {
        let note = due_file(&name("night-hide"), Edge::Start);
        assert!(wick_core::reach::check_look(&WAY, &Look::file(&note)).is_ok());
        assert!(wick_core::reach::check_command(&WAY, &Command::remove_file(&note)).is_ok());
        assert!(wick_core::reach::check_command(&WAY, &Command::remove_file("/var/lib/wick/journal.log")).is_err());
        assert!(wick_core::reach::check_command(&WAY, &Command::write_file("/etc/systemd/system/wick-dnsmasq@.service", "x")).is_err());
    }

    #[test]
    fn an_armed_timetable_is_adopted_and_nothing_changed_means_nothing_to_run() {
        let board = armed(&[NIGHT, RESTART]);
        let concept = concept_on(&board);
        assert_eq!(concept.way().map(|w| w.id), Some("systemd-timers"));
        assert!(concept.settings().contains(NIGHT) && concept.settings().contains(RESTART));
        assert!(propose(&concept, &[("entries", &format!("{NIGHT}\n{RESTART}"))]).plan().is_empty());
    }

    #[test]
    fn a_removed_line_stops_its_timer_and_removes_its_files() {
        let proposal = propose(&concept_on(&armed(&[NIGHT, RESTART])), &[("entries", NIGHT)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        assert_eq!(shown(&steps[0].commands), ["systemctl disable --now wick-schedule-sunday-signal.timer"]);
        assert_eq!(shown(&steps[0].undo), ["systemctl enable --now wick-schedule-sunday-signal.timer"]);
        assert_eq!(
            shown(&steps[1].commands),
            [
                "remove /etc/systemd/system/wick-schedule-sunday-signal.service",
                "remove /etc/systemd/system/wick-schedule-sunday-signal.timer",
                "systemctl daemon-reload",
            ]
        );
        assert_eq!(shown(&steps[2].commands), ["write /var/lib/wick/schedules/timetable.json (5 lines)"]);
        assert_eq!(steps.len(), 3);
    }

    #[test]
    fn a_changed_time_rewrites_the_timer_restarts_it_and_undo_restarts_it_on_the_old_file() {
        let proposal = propose(&concept_on(&armed(&[RESTART])), &[("entries", "sunday-signal sun 05:00 devices weak_signal_dbm=-75")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        assert_eq!(
            shown(&steps[0].commands),
            ["write /etc/systemd/system/wick-schedule-sunday-signal.timer (12 lines)", "systemctl daemon-reload"]
        );
        assert_eq!(shown(&steps[0].undo), ["systemctl daemon-reload", "systemctl restart wick-schedule-sunday-signal.timer"]);
        assert_eq!(shown(&steps[1].commands), ["systemctl restart wick-schedule-sunday-signal.timer"]);
        assert!(steps[1].undo.is_empty());
    }

    #[test]
    fn a_timer_with_the_right_files_that_does_not_run_is_started_again() {
        let entries = vec![entry(RESTART)];
        let mut facts = Facts { files: wanted_files(&entries), running: Some(BTreeSet::new()) };
        let seen = Seen { armed: Some(entries.clone()), ..Seen::default() };
        let settings = Settings { entries, tuning: Default::default() };
        let plan = SystemdTimers.plan(&settings, &settings, &(), &seen, &facts);
        assert_eq!(shown(&plan.steps[0].commands), ["systemctl enable --now wick-schedule-sunday-signal.timer"]);
        facts.running = Some(BTreeSet::from(["wick-schedule-sunday-signal.timer".to_string()]));
        assert!(SystemdTimers.plan(&settings, &settings, &(), &seen, &facts).is_empty());
        facts.running = None;
        assert!(SystemdTimers.plan(&settings, &settings, &(), &seen, &facts).is_empty(), "unknown is not stopped");
    }

    #[test]
    fn only_wicks_running_timers_are_kept_from_the_list() {
        let mut answers = Answers::new();
        answers.insert(
            systemctl::timers(),
            Answer::Text("apt-daily.timer loaded active waiting x\nwick-schedule-a.timer loaded active waiting y\nwick-schedule-b.timer loaded inactive dead z\n".into()),
        );
        let (_, facts) = SystemdTimers.see(&Settings::default(), &(), &answers);
        assert_eq!(facts.running, Some(BTreeSet::from(["wick-schedule-a.timer".to_string()])));
    }

    #[test]
    fn the_page_shows_each_line_with_when_and_what_and_that_it_is_armed() {
        let concept = concept_on(&armed(&[NIGHT]));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("every day from 23:00 to 07:00 the next day"));
        assert!(text.contains("hidden: on, then off at the end"));
        assert!(text.contains("starts in 22 h 25 min (Tuesday 23:00)"));
        assert!(text.contains("armed"));
    }
}
