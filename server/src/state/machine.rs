//! The state view's third group: what the machine holds, that wick reads
//! (ST-6, from the declarations of ST-2 in `programs::TABLES`).
//!
//! In plain words: wick keeps none of these tables. For the list, each is
//! drawn from what the machine said lately (the lifecycle's `Said`, one
//! answer per question): its size and its age, and nothing is asked. A
//! table's own page asks its one question, as an active way that declared
//! it (A150), and not at all when an answer younger than
//! `look_cache_seconds` is kept; with no such way, it asks nothing and
//! says so. The devices on the Wi-Fi ask one question per access point the
//! radios name, and the radios' own question when no answer is kept.
//!
//! The answer's text is never shown: only the columns a table declares,
//! read by its rows function.
//!
//! Expert terms: on-demand read-through of a shared answer cache.

use std::sync::Arc;
use std::time::Duration;

use wick_core::state::{Counted, Row};
use wick_core::{Allow, Answer, Look, WayAbout};
use wick_router::machine::Machine;
use wick_router::programs::{iw, MachineTable, Question, TABLES};

use crate::lifecycle::{Asking, Fresh, Said};
use crate::wick::Wick;

/// Who the state view's questions are asked for, in what the machine said.
pub const ASKER: &str = "the state view";

/// Every machine table for the list, from what the machine said lately
/// and is still fresh for a page (`asking`): the size and age of the
/// answers kept for its question, and its rows read from them. Asks
/// nothing: with no fresh answer kept, its rows are not known.
pub fn counts(said: &Said, asking: Asking) -> Vec<Counted> {
    let kept = said.questions(asking.now);
    TABLES
        .iter()
        .map(|machine| {
            let pattern = machine.read.shown();
            let found: Vec<_> = kept.iter().filter(|q| fits(&pattern, &q.asked)).collect();
            let bytes = found.iter().map(|q| q.bytes).sum();
            let mut counted = match kept_rows(machine, said, asking) {
                Some(rows) => Counted::new(machine.table, rows, bytes),
                None => Counted::rows_not_known(machine.table, bytes),
            };
            counted.age = found.iter().map(|q| q.age).max();
            counted
        })
        .collect()
}

/// A machine table's rows, read from the answers kept for its questions,
/// when every one it needs is kept and fresh: the devices on the Wi-Fi
/// need the radios' answer and each access point's.
fn kept_rows(machine: &MachineTable, said: &Said, asking: Asking) -> Option<usize> {
    let text = |look: &Look| match said.kept(look, asking)?.0.as_ref() {
        Answer::Text(text) => Some(text.clone()),
        _ => None,
    };
    let count = |look: &Look| text(look).and_then(|t| (machine.rows)(&t).ok()).map(|rows| rows.len());
    match machine.question {
        Question::Once(question) => count(&question()),
        Question::EachAccessPoint(question) => {
            let radios = iw::parse_devices(&text(&iw::devices())?);
            radios.iter().filter(|r| r.is_access_point()).map(|r| count(&question(&r.interface))).sum()
        }
    }
}

/// Does a question as asked (`iw dev wlp3s0 station dump`) fit a read as
/// declared (`iw dev * station dump`)? A `*` stands for one word.
fn fits(pattern: &str, asked: &str) -> bool {
    let (want, have): (Vec<&str>, Vec<&str>) = (pattern.split(' ').collect(), asked.split(' ').collect());
    want.len() == have.len() && want.iter().zip(&have).all(|(w, h)| *w == "*" || w == h)
}

/// What reading one machine table found: its count and rows, how many
/// questions the machine was asked for it, and what the page should say
/// about how it was read.
pub struct Read {
    pub counted: Counted,
    pub rows: Vec<Row>,
    pub asked: usize,
    pub notes: Vec<String>,
}

/// What a read needs, taken under the lifecycle's lock and let go before
/// the machine is asked: the active ways and what the machine said.
pub struct Reads {
    ways: Vec<WayAbout>,
    said: Arc<Said>,
    asking: Asking,
    now: Duration,
}

/// Take what a read needs, under the lifecycle's lock, briefly.
pub fn asking(wick: &Wick) -> Reads {
    let now = wick.now();
    let life = wick.life();
    let (said, asking) = life.said_for_a_page(now);
    Reads { ways: life.concepts().iter().filter_map(|c| c.way()).collect(), said, asking, now }
}

/// Read one machine table now, with no lock held, with at most `most`
/// rows copied out.
pub fn read(machine_table: &MachineTable, with: &Reads, machine: &dyn Machine, most: usize) -> Read {
    let mut read = Read { counted: Counted::new(machine_table.table, 0, 0), rows: Vec::new(), asked: 0, notes: Vec::new() };
    // The total is known only when every question needed was answered and read.
    let mut known = true;
    let questions = match machine_table.question {
        Question::Once(question) => vec![(None, question())],
        Question::EachAccessPoint(question) => {
            access_points(with, machine, &mut read).into_iter().map(|ap| (Some(ap.clone()), question(&ap))).collect()
        }
    };
    for (interface, look) in questions {
        let Some(text) = ask(with, machine, &machine_table.read, &look, &mut read) else {
            known = false;
            continue;
        };
        read.counted.bytes += text.len();
        match (machine_table.rows)(&text) {
            Ok(rows) => {
                read.counted.rows = read.counted.rows.map(|n| n + rows.len());
                let room = most.saturating_sub(read.rows.len());
                let tagged = rows.into_iter().take(room).map(|row| match &interface {
                    Some(name) => row.cell("interface", name.clone()),
                    None => row,
                });
                read.rows.extend(tagged);
            }
            Err(why) => {
                known = false;
                read.notes.push(why);
            }
        }
    }
    if !known {
        read.counted.rows = None;
    }
    read
}

/// The access points the radios table names, read as it is read.
fn access_points(with: &Reads, machine: &dyn Machine, read: &mut Read) -> Vec<String> {
    let text = ask(with, machine, &iw::READ_DEVICES, &iw::devices(), read).unwrap_or_default();
    let points: Vec<String> = iw::parse_devices(&text).into_iter().filter(iw::Radio::is_access_point).map(|r| r.interface).collect();
    if points.is_empty() {
        read.notes.push("The radios name no access point, so no device on the Wi-Fi is asked for.".into());
    }
    points
}

/// Ask one question as the first active way that declared `allow`: the
/// kept answer when it is fresh enough, else the machine's (counted in
/// `read.asked`). None, with a note, when no active way declared it or
/// the machine did not answer with text.
fn ask(with: &Reads, machine: &dyn Machine, allow: &Allow, look: &Look, read: &mut Read) -> Option<String> {
    let Some(way) = with.ways.iter().find(|way| way.reads.contains(allow)) else {
        read.notes.push(format!("No active way declares {}, so it is not asked.", allow.shown()));
        return None;
    };
    let before = with.said.questions(with.now).iter().any(|q| q.asked == look.shown() && q.age < kept_for(with));
    let (answer, when) = with.said.ask(machine, way, look, ASKER, with.asking);
    let age = with.now.saturating_sub(when);
    read.counted.age = Some(read.counted.age.map_or(age, |a| a.max(age)));
    if !before {
        read.asked += 1;
    }
    let how = if before { format!("from what the machine said {} s ago", age.as_secs()) } else { "asked just now".to_string() };
    read.notes.push(format!("{}: {how}, as the {} job's way {}.", look.shown(), way.job, way.id));
    match answer.as_ref() {
        Answer::Text(text) => Some(text.clone()),
        Answer::NoSuchFile => {
            read.notes.push(format!("{}: there is no such file.", look.shown()));
            None
        }
        Answer::Failed(why) => {
            read.notes.push(format!("{} did not answer: {why}", look.shown()));
            None
        }
    }
}

/// How fresh a kept answer must be for a page (`look_cache_seconds`).
fn kept_for(with: &Reads) -> Duration {
    match with.asking.fresh {
        Fresh::Within(age) => age,
        Fresh::Round(_) => Duration::ZERO,
    }
}

/// One way that touches a machine table: its job, its id, and what it does
/// to the table.
pub type Toucher = (&'static str, &'static str, &'static str);

/// The ways that read a machine table (its read is in their `reads`) and
/// the ways that may change it (they run its program in their `changes`),
/// as (job, way, reads or changes), among every built way.
pub fn touched_by(machine_table: &MachineTable, concepts: &[wick_router::Concept]) -> Vec<Toucher> {
    let Allow::Program { program, .. } = machine_table.read else { return Vec::new() };
    let mut found = Vec::new();
    for concept in concepts {
        for way in concept.ways() {
            let about = way.about;
            if about.reads.contains(&machine_table.read) {
                found.push((about.job, about.id, "reads it when it looks"));
            }
            if about.changes.iter().any(|c| matches!(c.allow, Allow::Program { program: p, .. } if p == program)) {
                found.push((about.job, about.id, "may change it when its plan is applied"));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use wick_core::{Command, Thing};
    use wick_router::programs::ip;
    use wick_router::simulated::Simulated;

    use super::*;

    /// The recorded board, counting what it is asked.
    #[derive(Default)]
    struct Counting {
        board: Simulated,
        asked: AtomicUsize,
    }

    impl Machine for Counting {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, way: &WayAbout, look: &Look) -> Answer {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.board.look(way, look)
        }
        fn run(&self, way: &WayAbout, command: &Command) -> Result<String, String> {
            self.board.run(way, command)
        }
        fn has(&self, thing: &Thing) -> bool {
            self.board.has(thing)
        }
    }

    /// The list counts a machine table's rows from a fresh kept answer and
    /// asks nothing; with none kept, or one too old, the rows are not known.
    #[test]
    fn the_list_counts_rows_from_a_fresh_kept_answer_and_asks_nothing() {
        let (board, said) = (Counting::default(), Said::new(1 << 20));
        let way =
            wick_router::registry::built().iter().flat_map(|c| c.ways()).map(|w| w.about).find(|w| w.reads.contains(&ip::READ_ADDRESSES));
        let Some(way) = way else { panic!("a way reads the addresses") };
        let page = |at: u64| said.asking(Duration::from_secs(at), Fresh::Within(Duration::from_secs(2)));
        let _ = said.ask(&board, &way, &ip::addresses(), "a look", page(1));
        let asked = board.asked.load(Ordering::SeqCst);
        let rows = |counts: &[Counted], id: &str| counts.iter().find(|c| c.table.id == id).and_then(|c| c.rows);
        let fresh = counts(&said, page(2));
        let interfaces = ip::addresses_rows(&match board.board.look(&way, &ip::addresses()) {
            Answer::Text(text) => text,
            _ => String::new(),
        });
        assert_eq!(rows(&fresh, "addresses"), interfaces.ok().map(|r| r.len()), "counted from the kept answer");
        assert!(rows(&fresh, "addresses").is_some_and(|n| n > 0));
        assert_eq!(rows(&fresh, "firewall"), None, "nothing kept: not known");
        assert_eq!(rows(&counts(&said, page(10)), "addresses"), None, "too old: not known");
        assert_eq!(board.asked.load(Ordering::SeqCst), asked, "the list asked the machine nothing");
    }
}
