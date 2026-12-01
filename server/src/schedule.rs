//! The schedules runner: a timetable line runs only the change the owner
//! approved, through the same lifecycle as the owner.
//!
//! The schedules job (`packages/router/src/jobs/schedules/`) owns the
//! timetable's grammar and arms it (systemd timers, or wickd's own clock).
//! What only the server can do lives here:
//!
//! 1. **Approval, when a line is made.** When the schedules job's plan is
//!    made, every line's change is proposed to its job, at the start and (for
//!    a window) at the end, without running anything ([`approvals`]). The plan
//!    page shows each one: its steps, its impact, its problems ([`preview`]).
//!    When the owner keeps that plan, these become the lines' approvals
//!    (kept in `schedule-approvals.json` in the state folder, owner-only).
//!    A schedules plan is high impact, so an agent's waits for the owner.
//! 2. **Running, when a line is due** ([`tick`]). With systemd timers, a
//!    timer leaves a due file that wickd removes and acts on; with wickd's own
//!    clock, wickd reads the local time (`date "+%u %H:%M"`) every
//!    [`CLOCK_READ_SECONDS`] and finds the lines due in that minute. Then:
//!    the line must have an approval; the clock must be synced (the board has
//!    no battery clock, docs/standard.md L-08); the change is proposed to its
//!    job as the owner would (`Lifecycle::propose`, actor "a schedule the
//!    owner approved"); the plan must use only commands the approval held,
//!    at no higher impact ([`fits`]); then it is applied and kept at once
//!    (nobody is there to press Keep: the owner approved it in advance).
//!    Anything else, and nothing runs: the journal says why, and every page
//!    shows it to the owner until the schedules page is opened.
//!
//! What "the same plan" means: a line's plan cannot be exactly the same
//! each time (the end of a window runs when the start's change is in
//! place), so the approval holds the **commands** of the start's and the
//! end's plans and their undo (program and arguments; or which file is
//! written **and a hash of exactly what is written**, docs/judging WB2-14),
//! and the highest impact. A plan at run time that would run any other
//! command, write anything else into a file, or rate higher, is not run:
//! the machine or the settings changed since the owner looked, and the
//! owner is told. Approvals kept before file contents were bound hold no
//! hash, so their lines do not run until the owner keeps the timetable
//! again.

use std::time::Duration;

use wick_core::{Action, Answer, ColumnName, Command, Look, Node, Proposal, Status};
use wick_router::jobs::schedules::{self, systemd_timers, wickd_clock, Edge, Entry};
use wick_router::programs::{date, timedatectl};
use wick_router::Concept;

pub use crate::lifecycle::standing::{fits, Approval, Shape};
use crate::lifecycle::standing::{Line, Standing};
use crate::lifecycle::{Actor, ByItself, Lifecycle};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The timetable's way in use: the way of the job that declares wickd
/// must keep its lines' approvals once its plan is kept
/// (`AfterKeep::StoreTimetableApprovals`), found by that declaration, not
/// by the job's name (round-3 judging CD3-11).
fn timetable_way(life: &Lifecycle) -> Option<wick_core::WayAbout> {
    let timetable = |c: &&Concept| c.about().wickd.after_keep == wick_core::AfterKeep::StoreTimetableApprovals;
    life.concepts().iter().find(timetable).and_then(Concept::way)
}

/// How often wickd's own clock reads the local time: less than a minute,
/// so no minute is missed, and each minute is acted on once.
pub const CLOCK_READ_SECONDS: u64 = 20;

/// How often the systemd way's due files are looked for.
pub const DUE_CHECK_SECONDS: u64 = 5;

/// The lines of a schedules settings file (`{"settings": {"entries": [...]}}`).
pub fn entries(settings_text: &str) -> Vec<Entry> {
    let value: serde_json::Value = serde_json::from_str(settings_text).unwrap_or_default();
    let lines = value["settings"]["entries"].as_array().cloned().unwrap_or_default();
    lines.iter().filter_map(|l| l.as_str()).filter_map(|l| schedules::parse_entry(l).ok()).collect()
}

/// The standing orders of a schedules settings file, for the lifecycle
/// (`Lifecycle::keep_approvals_in`): each line's words, its job, and what
/// it types at its start and its end.
pub fn lines(settings_text: &str) -> Vec<Line> {
    entries(settings_text)
        .into_iter()
        .map(|e| Line { line: e.line(), job: e.job.clone(), start: e.typed(Edge::Start), end: e.end.map(|_| e.typed(Edge::End)) })
        .collect()
}

/// The plan page's card for a schedules plan: what each line would run.
pub fn preview(approvals: &[Approval]) -> Node<Action> {
    let mut card = vec![
        Node::heading("What each line would run (you approve it by keeping this plan)"),
        Node::muted("Worked out now, for every line, at its start and (for a window) at its end. At its time, a line runs only if its plan uses these commands and no higher impact; otherwise nothing runs and you are told."),
    ];
    if approvals.is_empty() {
        card.push(Node::muted("The timetable is empty."));
    }
    for approval in approvals {
        card.push(Node::code(approval.line.clone()));
        for (edge, shape) in [("At its start", Some(&approval.start)), ("At its end", approval.end.as_ref())] {
            let Some(shape) = shape else { continue };
            card.push(shape_row(edge, shape));
        }
        if !approval.usable() {
            card.push(Node::row(vec![
                Node::badge("cannot be approved", Status::Warning),
                Node::body("This line will not run: its plan has problems, or nothing would change now so there is nothing to approve. Make it a window (from-to), or make it when it would change something."),
            ]));
        }
    }
    Node::card(card)
}

fn shape_row(edge: &str, shape: &Shape) -> Node<Action> {
    let impact = if shape.high { Node::badge("high impact", Status::Warning) } else { Node::badge("low impact", Status::Ok) };
    let mut parts = vec![Node::body(edge.to_string()), impact];
    if !shape.problems.is_empty() {
        parts.push(Node::badge("problems", Status::Problem));
        parts.push(Node::body(shape.problems.join(" ")));
    } else if shape.steps.is_empty() {
        parts.push(Node::muted("nothing would change now"));
    } else {
        parts.push(Node::body(shape.steps.join("; ")));
    }
    Node::row(parts)
}

/// The schedules page's card: the approvals in force, and what the
/// schedules did lately.
pub fn status(standing: &Standing, recent: &[String]) -> Node<Action> {
    let approvals = standing.approvals();
    let mut card = vec![Node::heading("Approved by the owner, and what ran")];
    if let Some(note) = standing.note() {
        // A check's news reads as news, not as a line that failed (W-4).
        let badge =
            if standing.note_is_news() { Node::badge("news", Status::Neutral) } else { Node::badge("did not run", Status::Warning) };
        card.push(Node::row(vec![badge, Node::body(note.to_string())]));
    }
    if approvals.is_empty() {
        card.push(Node::muted("No line is approved yet: a line runs only after you kept the timetable's plan."));
    } else {
        let columns = vec![
            ColumnName::new("line", "timetable entry"),
            ColumnName::new("approved", "approval time (UTC)"),
            ColumnName::new("impact", "highest step"),
            ColumnName::new("may run", "approval usable"),
        ];
        let rows = approvals
            .iter()
            .map(|a| {
                vec![
                    Node::code(a.line.clone()),
                    Node::muted(a.made.clone()),
                    if a.high() { Node::badge("high", Status::Warning) } else { Node::badge("low", Status::Ok) },
                    if a.usable() { Node::badge("yes", Status::Ok) } else { Node::badge("no", Status::Neutral) },
                ]
            })
            .collect();
        card.push(Node::Table { columns, rows });
    }
    card.push(Node::heading("Recent runs"));
    if recent.is_empty() {
        card.push(Node::muted("None in the journal's newest lines."));
    } else {
        card.push(Node::code(recent.join("\n")));
    }
    Node::card(card)
}

/// The runner's memory between ticks.
#[derive(Debug, Default)]
pub struct Runner {
    /// The last local minute acted on (wickd's clock): each minute once.
    last_minute: Option<(u8, u16)>,
    next_clock_read: u64,
    next_due_check: u64,
}

/// One tick (once a second, from the keep tick): act on any line that is
/// due. Cheap when nothing is: a file read every few seconds, `date`
/// every [`CLOCK_READ_SECONDS`] for wickd's clock.
pub fn tick(life: &mut Lifecycle, runner: &mut Runner, now: Duration) {
    let seconds = now.as_secs();
    let Some(way) = timetable_way(life) else { return };
    let clock = way.id == wickd_clock::WAY.id;
    let next = if clock { &mut runner.next_clock_read } else { &mut runner.next_due_check };
    if seconds < *next {
        return;
    }
    *next = seconds + if clock { CLOCK_READ_SECONDS } else { DUE_CHECK_SECONDS };
    let machine = life.machine();
    let entries = match machine.look(&way, &Look::file(schedules::TIMETABLE)) {
        Answer::Text(text) => schedules::read_timetable(&text).unwrap_or_default(),
        _ => return,
    };
    if entries.is_empty() {
        return;
    }
    let due: Vec<(Entry, Edge)> = if clock {
        let Answer::Text(text) = machine.look(&way, &date::local_time()) else { return };
        let Some(minute) = date::parse_local_time(&text) else { return };
        if runner.last_minute == Some(minute) {
            return;
        }
        runner.last_minute = Some(minute);
        schedules::due(&entries, minute.0, minute.1)
    } else {
        let mut fired = Vec::new();
        for entry in &entries {
            let edges = if entry.end.is_some() { vec![Edge::Start, Edge::End] } else { vec![Edge::Start] };
            for edge in edges {
                let file = systemd_timers::due_file(&entry.name, edge);
                if matches!(machine.look(&way, &Look::file(&file)), Answer::Text(_)) {
                    if let Err(why) = crate::lifecycle::outside_a_plan(
                        &*machine,
                        crate::lifecycle::OutsideAPlan::DueNote,
                        &way,
                        &Command::remove_file(&file),
                    ) {
                        life.note(&format!(
                            "schedule {}: the due note {file} could not be removed ({why}); not run, so it cannot run twice",
                            entry.name
                        ));
                        continue;
                    }
                    fired.push((entry.clone(), edge));
                }
            }
        }
        fired
    };
    for (entry, edge) in due {
        run(life, &entry, edge, now);
    }
}

/// Run one due line, if everything allows it.
fn run(life: &mut Lifecycle, entry: &Entry, edge: Edge, now: Duration) {
    let which = match edge {
        Edge::Start => "start",
        Edge::End => "end",
    };
    let name = format!("schedule {} ({which})", entry.name);
    let refuse = |life: &mut Lifecycle, why: String| {
        let says = format!("{name} did not run: {why}.");
        life.note(&says);
        life.standing_mut().tell_owner(says);
    };
    let Some(approval) = life.standing().approval(&entry.line()).cloned() else {
        return refuse(life, "this line was never approved (keep the timetable's plan to approve it)".into());
    };
    let way = match timetable_way(life) {
        Some(way) => way,
        None => return refuse(life, "the schedules job has no way that can run here".into()),
    };
    let synced = match life.machine().look(&way, &timedatectl::show()) {
        Answer::Text(text) => timedatectl::parse_show(&text).is_ok_and(|clock| clock.is_set()),
        _ => false,
    };
    if !synced {
        return refuse(
            life,
            "the router's clock is not synced with the internet yet (it has no battery clock), so the time cannot be trusted".into(),
        );
    }
    let allowed = |proposal: &Proposal| fits(&approval, proposal);
    match life.apply_and_keep(&entry.job, &entry.typed(edge), Actor::Clock, now, &allowed) {
        ByItself::NotPlanned(why) | ByItself::NotRun(why) => refuse(life, why),
        ByItself::Told(news) => {
            let says = format!("{name} checked, and its job tells you: {news}");
            life.note(&says);
            life.standing_mut().tell_news(says);
        }
        ByItself::AlreadySo | ByItself::Saved => {
            life.note(&format!("{name} ran: nothing on the machine needed to change; the settings are saved"))
        }
        ByItself::Kept { plan, .. } => life.note(&format!("{name} ran plan {plan} and kept it (approved {})", approval.made)),
        ByItself::Undone(why) => refuse(life, format!("it was applied but could not be kept, so it was undone: {why}")),
    }
}

// ------------------------------------------------ the state view (ST-5)

/// The standing approvals, as kept on disk for the next start.
pub static APPROVALS_FILE: wick_core::state::Table = wick_core::state::Table {
    id: "approvals-file",
    plain: "Standing approvals, kept",
    expert: "schedule-approvals.json in the state folder",
    row: "one timetable line the owner approved: the line, its job, and whether it can still run",
    columns: &[
        wick_core::state::Column { key: "line", plain: "Line", expert: "timetable entry", shown: wick_core::state::Shown::Open },
        wick_core::state::Column { key: "job", plain: "Job", expert: "concept", shown: wick_core::state::Shown::Open },
        wick_core::state::Column { key: "usable", plain: "Can run", expert: "shape checks pass", shown: wick_core::state::Shown::Open },
    ],
    held: wick_core::state::Held::Disk,
    cap: wick_core::state::Cap::Parameter(&schedules::MOST_ENTRIES),
    steps: &[
        wick_core::state::Touch { at: wick_core::state::At::Tick, writes: false, function: "tick" },
        wick_core::state::Touch { at: wick_core::state::At::Start, writes: false, function: "lines" },
    ],
    source: file!(),
};

/// The standing approvals as a table, from what wickd keeps of the file
/// in memory, with the file's size; at most `rows` rows copied out.
pub fn approvals_state(
    standing: &Standing,
    file: Option<&std::path::Path>,
    rows: usize,
) -> (wick_core::state::Counted, Vec<wick_core::state::Row>) {
    let bytes = file.and_then(|f| std::fs::metadata(f).ok()).map_or(0, |m| usize::try_from(m.len()).unwrap_or(usize::MAX));
    let approvals = standing.approvals();
    let counted = wick_core::state::Counted::new(&APPROVALS_FILE, approvals.len(), bytes);
    let row = |a: &Approval| {
        let usable = if a.usable() { "yes" } else { "no" };
        wick_core::state::Row::new().cell("line", a.line.clone()).cell("job", a.job.clone()).cell("usable", usable)
    };
    (counted, approvals.iter().take(rows).map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifecycle::standing::{shape, shape_of};
    use wick_core::{Plan, Problem, Step};

    fn approval(commands: &[&str], high: bool) -> Approval {
        let shape =
            Shape { problems: vec![], high, steps: vec!["Change it".into()], commands: commands.iter().map(|c| c.to_string()).collect() };
        Approval {
            line: "night-hide daily 23:00-07:00 wireless-network hidden=on/off".into(),
            job: "wireless-network".into(),
            start: shape,
            end: None,
            made: "x".into(),
        }
    }

    fn proposal(commands: Vec<Command>) -> Proposal {
        let way = wick_router::jobs::wireless_network::hostapd::WAY;
        let step = commands.into_iter().fold(Step::new("Change it"), Step::run);
        Proposal::from_way(way, "{}".into(), Plan::new(vec![step]))
    }

    #[test]
    fn a_plan_that_uses_the_approved_commands_and_contents_fits() {
        let write = Command::write_file("/etc/hostapd/wlp3s0.conf", "ignore_broadcast_ssid=1\n");
        let restart = Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"]);
        let approved_shape = shape(&proposal(vec![write.clone(), restart.clone()]));
        let refs: Vec<&str> = approved_shape.commands.iter().map(String::as_str).collect();
        let approved = approval(&refs, true);
        assert_eq!(fits(&approved, &proposal(vec![write, restart])), Ok(()));
    }

    #[test]
    fn a_plan_that_writes_other_content_into_an_approved_file_does_not_run() {
        let write = |content: &str| Command::write_file("/etc/hostapd/wlp3s0.conf", content);
        let approved_shape = shape(&proposal(vec![write("ignore_broadcast_ssid=1\n")]));
        let refs: Vec<&str> = approved_shape.commands.iter().map(String::as_str).collect();
        let approved = approval(&refs, true);
        let now = proposal(vec![write("ignore_broadcast_ssid=1\nwpa=0\n")]);
        assert!(fits(&approved, &now).is_err_and(|e| e.contains("write /etc/hostapd/wlp3s0.conf (content")), "same file, other content");
        let shown = approved_shape.commands.join(" ");
        assert!(!shown.contains("ignore_broadcast_ssid"), "an approval keeps a hash, never the content");
    }

    #[test]
    fn an_approval_kept_before_contents_were_bound_runs_nothing_that_writes_a_file() {
        let old = approval(&["write /etc/hostapd/wlp3s0.conf"], true);
        let now = proposal(vec![Command::write_file("/etc/hostapd/wlp3s0.conf", "x")]);
        assert!(fits(&old, &now).is_err());
    }

    #[test]
    fn a_plan_with_a_command_nobody_approved_does_not_run() {
        let write = Command::write_file("/etc/hostapd/wlp3s0.conf", "x");
        let approved = approval(&[shape_of(&write).as_str()], true);
        let now = proposal(vec![write, Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"])]);
        assert!(
            fits(&approved, &now).is_err_and(|e| e.contains("systemctl restart hostapd@wlp3s0.service") && e.contains("machine changed"))
        );
    }

    #[test]
    fn a_plan_rated_higher_than_approved_does_not_run() {
        let approved = approval(&["systemctl restart hostapd@wlp3s0.service"], false);
        let now = proposal(vec![Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"])]);
        assert!(fits(&approved, &now).is_err_and(|e| e.contains("high impact now")));
    }

    #[test]
    fn a_plan_with_problems_does_not_run() {
        let refused = Proposal::refused(Problem::general("The radio is gone."));
        assert!(fits(&approval(&["x"], true), &refused).is_err_and(|e| e.contains("The radio is gone.")));
    }

    #[test]
    fn a_line_whose_plan_was_empty_cannot_be_approved() {
        let mut empty = approval(&[], true);
        empty.start.steps.clear();
        assert!(!empty.usable());
        assert!(approval(&["x"], true).usable());
    }

    /// W-4: what a line's check tells the owner (a better channel exists)
    /// reads as news on the schedules page, not as a line that did not run.
    #[test]
    fn a_checks_news_reads_as_news_not_as_a_failure() {
        let mut standing = Standing::default();
        standing.tell_news("schedule air (start) checked, and its job tells you: A better channel exists.".into());
        let card = format!("{:?}", status(&standing, &[]));
        assert!(card.contains("news") && !card.contains("did not run"), "{card}");
        standing.tell_owner("schedule air (start) did not run: the clock is not synced.".into());
        assert!(format!("{:?}", status(&standing, &[])).contains("did not run"));
    }

    #[test]
    fn the_lines_are_read_from_the_settings_file() {
        let text =
            r#"{"way":"wickd-clock","settings":{"entries":["night-hide daily 23:00-07:00 wireless-network hidden=on/off","bad line"]}}"#;
        assert_eq!(entries(text).len(), 1);
        let read = lines(text);
        assert_eq!(read.iter().map(|l| l.job.as_str()).collect::<Vec<_>>(), ["wireless-network"]);
        assert_eq!(read[0].start, [("hidden".to_string(), "on".to_string())]);
        assert_eq!(read[0].end.as_deref(), Some(&[("hidden".to_string(), "off".to_string())][..]));
    }
}
