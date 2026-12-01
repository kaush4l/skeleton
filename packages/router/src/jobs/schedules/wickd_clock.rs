//! The wickd-clock way of keeping the timetable: wickd's own tick.
//!
//! In plain words: wickd looks at its watch once a minute and, when a line
//! of the timetable is due, makes that change itself. Nothing extra is
//! installed and nothing is written outside wick's own folder; but while
//! wickd is not running (stopped, restarting, crashed), nobody is watching
//! the clock, and a line that was due then simply does not happen.
//!
//! What this way writes: only the timetable file
//! (`/var/lib/wick/schedules/timetable.json`). wickd's tick (server side,
//! `server/`) reads it through this way's declaration, together with the
//! router's local time ([`local_time`], `date "+%u %H:%M"`: the weekday,
//! 1 = Monday, and the time in the router's own time zone) and whether the
//! clock is synced with internet time ([`clock_synced`], `timedatectl`).
//! The board has no battery clock: until it is synced its time can be
//! 1970, and wickd runs no line until it is (docs/standard.md L-08).
//!
//! Expert terms: an in-process timetable checked once a minute against
//! local wall-clock time from `date(1)` (`%u` is ISO 8601's weekday).
//!
//! What Apply does: write the timetable file (high impact: it arms changes
//! that run when nobody watches). Undo puts the old file back (or removes
//! it). There is nothing to restart: wickd reads the file on its next tick.

use wick_core::{Allow, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{see_common, timetable_text, Schedules, Seen, Settings, TIMETABLE};

/// `date "+%u %H:%M"`: the local weekday (1 = Monday) and time.
pub const READ_LOCAL_TIME: Allow = Allow::Program { program: "date", args: &["+%u %H:%M"] };
/// `timedatectl show -p NTPSynchronized --value`: `yes` or `no`.
pub const READ_SYNCED: Allow = Allow::Program { program: "timedatectl", args: &["show", "-p", "NTPSynchronized", "--value"] };

pub const WAY: WayAbout = WayAbout {
    job: "schedules",
    id: "wickd-clock",
    title: "wickd's own clock",
    trade_off: "Nothing to install and nothing written outside wick's own folder; but it only runs while wickd runs: a line due while wickd is stopped or restarting does not happen.",
    reads: &[Allow::File { path: TIMETABLE }, READ_LOCAL_TIME, READ_SYNCED],
    changes: &[Change::high(
        Allow::File { path: TIMETABLE },
        "arms timed changes that run when nobody watches: wickd follows this timetable once a minute",
    )],
    needs: &[
        Need { thing: Thing::Program("date"), why: "tells wickd the router's local day and time", install: "apt install coreutils" },
        Need {
            thing: Thing::Program("timedatectl"),
            why: "tells wickd whether the clock is synced, so nothing runs on a 1970 clock",
            install: "apt install systemd",
        },
    ],
    source: file!(),
};

pub struct WickdClock;

/// The question for the router's local weekday and time.
pub fn local_time() -> Look {
    Look::command("date", &["+%u %H:%M"])
}

/// The question: is the clock synced with internet time?
pub fn clock_synced() -> Look {
    Look::command("timedatectl", &["show", "-p", "NTPSynchronized", "--value"])
}

/// `2 00:35` -> `(2, 35)`: the weekday (1 = Monday ... 7 = Sunday) and the
/// minute of the day. The last line that is not a `#` comment counts;
/// anything else is `None`.
pub fn parse_local_time(text: &str) -> Option<(u8, u16)> {
    let line = last_line(text)?;
    let (day, time) = line.split_once(' ')?;
    let day: u8 = day.parse().ok().filter(|d| (1..=7).contains(d) && day.len() == 1)?;
    let time = super::ClockTime::parse(time).ok()?;
    Some((day, time.minute()))
}

/// `yes` -> true; anything else (`no`, nothing, a surprise) -> false, so an
/// unsure answer never lets a line run.
pub fn parse_synced(text: &str) -> bool {
    last_line(text) == Some("yes")
}

fn last_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).rfind(|l| !l.is_empty() && !l.starts_with('#'))
}

impl Way<Schedules> for WickdClock {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        vec![Look::file(TIMETABLE), local_time(), clock_synced()]
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = Seen { source: "the timetable file wickd's own clock follows".into(), ..Seen::default() };
        see_common(answers, &mut seen);
        (seen, ())
    }

    fn in_use(&self, seen: &Seen, _facts: &()) -> bool {
        seen.armed.is_some()
    }

    fn adopt(&self, seen: &Seen, _facts: &()) -> (Settings, ()) {
        (Settings { entries: seen.armed.clone().unwrap_or_default(), tuning: Default::default() }, ())
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Problem> {
        // wickd's clock can follow any timetable the job allows; that it
        // only runs while wickd runs is the trade-off, said on the page.
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        let armed = seen.armed.clone().unwrap_or_default();
        if armed == new.entries {
            return Plan::empty();
        }
        let step = Step::new("Write the timetable wickd's own clock follows")
            .run(Command::write_file(TIMETABLE, timetable_text(&new.entries)))
            .notice("From the next minute on, wickd makes these changes by itself at their times, as approved here; each run is written in the journal.");
        Plan::new(vec![step])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::programs::fixture;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    /// The board without systemctl, so this way is the one that can run.
    fn adopted(board: &Simulated) -> Concept {
        let mut concept = super::super::concept();
        concept.probe(&|thing| thing != &Thing::Program("systemctl") && board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    const NIGHT: &str = "night-hide daily 23:00-07:00 wireless-network hidden=on/off";

    #[test]
    fn the_local_time_and_the_sync_answer_are_read_from_the_recordings() {
        assert_eq!(parse_local_time(&fixture("date-weekday-time.txt")), Some((2, 35)));
        assert!(parse_synced(&fixture("timedatectl-ntp-synchronized.txt")));
        assert!(!parse_synced("no\n") && !parse_synced("") && !parse_synced("yes please"));
        for odd in ["8 00:35", "2 24:00", "2 0:35", "22 00:35", "x"] {
            assert_eq!(parse_local_time(odd), None, "{odd}");
        }
    }

    #[test]
    fn without_systemd_this_way_is_used_and_the_page_shows_the_clock() {
        let concept = adopted(&Simulated::new());
        assert_eq!(concept.way().map(|w| w.id), Some("wickd-clock"));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("It is Tuesday 00:35") && text.contains("synced"));
    }

    #[test]
    fn a_new_line_writes_only_the_timetable_and_is_high_impact() {
        let proposal = propose(&adopted(&Simulated::new()), &[("entries", NIGHT)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands.len(), 1);
        assert_eq!(step.commands[0].shown(), format!("write {TIMETABLE}:\n{{\n  \"entries\": [\n    \"{NIGHT}\"\n  ]\n}}\n"));
        assert!(step.undo.is_empty(), "the applier puts the old file back; nothing to restart");
        assert_eq!(step.impact(), Impact::High);
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn an_armed_timetable_is_adopted_and_nothing_changed_means_nothing_to_run() {
        let board = Simulated::new();
        let armed = timetable_text(&[super::super::parse_entry(NIGHT).unwrap_or_else(|e| panic!("{e}"))]);
        assert!(board.run(&WAY, &Command::write_file(TIMETABLE, armed)).is_ok());
        let concept = adopted(&board);
        assert!(concept.settings().contains(NIGHT));
        assert!(propose(&concept, &[("entries", NIGHT)]).plan().is_empty());
        assert!(concept.page().labels().contains(&"armed"));
    }

    #[test]
    fn the_server_may_ask_the_time_and_the_sync_state_with_this_declaration() {
        assert!(wick_core::reach::check_look(&WAY, &local_time()).is_ok());
        assert!(wick_core::reach::check_look(&WAY, &clock_synced()).is_ok());
        assert!(wick_core::reach::check_look(&WAY, &Look::command("date", &["-s", "1970-01-01"])).is_err());
    }
}
