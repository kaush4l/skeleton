//! Wrong passwords, kept between requests: the first of a minute from one
//! address is journaled as it happens, the rest of that minute counted and
//! written as one line when the minute is over (docs/judging WB2-10). The
//! keep tick asks every second ([`WrongPasswords::due`]); `Wick` holds it.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::time::Duration;

use wick_core::state::{At, Cap, Column, Counted, Held, Row, Shown, Table, Touch};

/// How long the wrong passwords from one address are summed into one
/// journal line.
const WRONG_PASSWORD_MINUTE: Duration = Duration::from_secs(60);

/// Wrong passwords, written to the journal once a minute per address
/// (docs/judging WB2-10): the first one of a minute as it happens; the
/// rest of that minute counted, and written as one line when the minute
/// is over (the keep tick asks every second, [`WrongPasswords::due`]).
#[derive(Default)]
pub struct WrongPasswords {
    /// Per address: when its minute began, and the wrong passwords since
    /// the line that opened it.
    minutes: BTreeMap<IpAddr, (Duration, u32)>,
}

impl WrongPasswords {
    /// A wrong password from `source` at `now` (time since wickd started),
    /// `asked` saying where it was typed. The line to write now, if any.
    pub fn wrong(&mut self, source: IpAddr, asked: &str, now: Duration) -> Option<String> {
        let mut said = self.closed(source, now);
        match self.minutes.get_mut(&source) {
            Some((_, more)) => *more += 1,
            None => {
                self.minutes.insert(source, (now, 0));
                said = Some(said.map_or(String::new(), |line| format!("{line}; ")) + &format!("wrong password from {source}{asked}"));
            }
        }
        said
    }

    /// The summary lines of every minute that is over.
    pub fn due(&mut self, now: Duration) -> Vec<String> {
        let sources: Vec<IpAddr> = self.minutes.keys().copied().collect();
        sources.into_iter().filter_map(|source| self.closed(source, now)).collect()
    }

    /// End this address's minute if it is over: its summary line, if more
    /// wrong passwords came after the first.
    fn closed(&mut self, source: IpAddr, now: Duration) -> Option<String> {
        let (began, more) = *self.minutes.get(&source)?;
        if now.saturating_sub(began) < WRONG_PASSWORD_MINUTE {
            return None;
        }
        self.minutes.remove(&source);
        (more > 0).then(|| format!("{more} more wrong password(s) from {source} in the minute after the first"))
    }
}

/// The wrong passwords being counted: the state view's table.
pub static WRONG: Table = Table {
    id: "wrong-passwords",
    plain: "Wrong passwords being counted",
    expert: "login failures, per minute",
    row: "one address that gave a wrong password this minute",
    columns: &[
        Column { key: "from", plain: "From", expert: "source address", shown: Shown::Personal },
        Column { key: "more", plain: "More since the first", expert: "count", shown: Shown::Open },
    ],
    held: Held::Memory,
    cap: Cap::Constant("WRONG_PASSWORD_MINUTE, seconds", WRONG_PASSWORD_MINUTE.as_secs()),
    steps: &[
        Touch { at: At::Request, writes: true, function: "WrongPasswords::wrong" },
        Touch { at: At::Tick, writes: true, function: "WrongPasswords::due" },
    ],
    source: file!(),
};

impl WrongPasswords {
    /// The table, with at most `rows` rows.
    pub fn state(&self, rows: usize) -> (Counted, Vec<Row>) {
        let each = std::mem::size_of::<(IpAddr, (Duration, u32))>();
        let counted = Counted::new(&WRONG, self.minutes.len(), self.minutes.len() * each);
        let shown = self
            .minutes
            .iter()
            .take(rows)
            .map(|(from, (_, more))| Row::new().cell("from", from.to_string()).cell("more", more.to_string()));
        (counted, shown.collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_passwords_are_written_once_a_minute_per_address() {
        let mut wrong = WrongPasswords::default();
        let (here, there) = (IpAddr::from([10, 77, 0, 20]), IpAddr::from([10, 77, 0, 21]));
        let at = Duration::from_secs;
        assert_eq!(wrong.wrong(here, "", at(1)).as_deref(), Some("wrong password from 10.77.0.20"));
        assert_eq!(wrong.wrong(here, "", at(2)), None, "counted, not written");
        assert_eq!(wrong.wrong(here, "", at(30)), None);
        assert!(
            wrong.wrong(there, " (asked again)", at(31)).is_some_and(|l| l.ends_with("10.77.0.21 (asked again)")),
            "each address its own"
        );
        assert!(wrong.due(at(59)).is_empty(), "the minute is not over");
        assert_eq!(wrong.due(at(62)), ["2 more wrong password(s) from 10.77.0.20 in the minute after the first"]);
        assert!(wrong.due(at(200)).is_empty(), "one wrong password alone needs no summary");
        assert_eq!(wrong.wrong(here, "", at(300)).as_deref(), Some("wrong password from 10.77.0.20"), "a new minute starts");
    }
}
