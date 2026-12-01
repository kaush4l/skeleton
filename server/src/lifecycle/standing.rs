//! Standing approvals: what wickd may later run by itself because the
//! owner approved it in advance (ARCH-12). A job whose declaration asks
//! for it (`About::wickd.after_keep`) holds standing orders in its settings
//! (the schedules job's lines): when its plan is made, each order's change
//! is proposed to its job at its start and (for a window) its end, without
//! running anything, and the shape of each plan is shown on the plan page;
//! when the owner keeps that plan, those shapes become the approvals, kept
//! in a file of the state folder (owner-only). At run time a plan fits its
//! approval or nothing runs ([`fits`]).
//!
//! The lifecycle holds them and asks through `AfterKeep`; which job holds
//! orders and how its settings say them is the runner's (`schedule.rs`
//! hands in [`LinesOf`]), so nothing here names a job.
//!
//! What "the same plan" means: a line's plan cannot be exactly the same
//! each time (the end of a window runs when the start's change is in
//! place), so the approval holds the **commands** of the start's and the
//! end's plans and their undo (program and arguments; or which file is
//! written **and a hash of exactly what is written**, docs/judging WB2-14),
//! and the highest impact. A plan at run time that would run any other
//! command, write anything else into a file, or rate higher, is not run.
//! Approvals kept before file contents were bound hold no hash, so their
//! lines do not run until the owner keeps the orders again.

use std::path::PathBuf;

use blake2::{Blake2b256, Digest};
use serde::{Deserialize, Serialize};
use wick_core::{Command, Impact, Proposal};
use wick_router::files::{read_own, write_private};
use wick_router::Concept;

/// The most a kept approvals file may be.
const LONGEST_APPROVALS: u64 = 256 * 1024;

/// One standing order a job's settings hold: its words (the approval's
/// key), the job it changes, and the changes typed at its start and, for
/// a window, at its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub line: String,
    pub job: String,
    pub start: Vec<(String, String)>,
    pub end: Option<Vec<(String, String)>>,
}

/// Reads the standing orders out of a settings file's text.
pub type LinesOf = fn(&str) -> Vec<Line>;

/// The approvals in force, where they are kept, and the newest thing a
/// standing order could not do, until the owner looks.
#[derive(Default)]
pub struct Standing {
    approvals: Vec<Approval>,
    path: Option<PathBuf>,
    /// The newest word for the owner, and whether it is news (a check
    /// told something) rather than an order that did not run (W-4).
    note: Option<(String, bool)>,
    lines: Option<LinesOf>,
}

impl Standing {
    /// Keep the approvals in this file (owner-only), read the ones kept
    /// there before, and read orders with `lines`. A sentence for the
    /// journal when the kept file could not be read.
    pub fn keep_in(&mut self, path: PathBuf, lines: LinesOf) -> Option<String> {
        self.lines = Some(lines);
        let mut said = None;
        if let Ok(Some(text)) = read_own(&path, LONGEST_APPROVALS) {
            match serde_json::from_str::<Vec<Approval>>(&text) {
                Ok(approvals) => self.approvals = approvals,
                Err(e) => {
                    said = Some(format!(
                        "the schedule approvals in {} could not be read ({e}); no line runs until the owner keeps the orders again",
                        path.display()
                    ))
                }
            }
        }
        self.path = Some(path);
        said
    }

    /// What this order was approved to run, if it was.
    pub fn approval(&self, line: &str) -> Option<&Approval> {
        self.approvals.iter().find(|a| a.line == line)
    }

    pub fn approvals(&self) -> &[Approval] {
        &self.approvals
    }

    /// Something a standing order could not do; shown to the owner until
    /// they open its page.
    pub fn tell_owner(&mut self, says: String) {
        self.note = Some((says, false));
    }

    /// What a standing order's check told, for the owner: news, not a
    /// failure (W-4).
    pub fn tell_news(&mut self, says: String) {
        self.note = Some((says, true));
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_ref().map(|(says, _)| says.as_str())
    }

    /// Is the note news rather than an order that did not run?
    pub fn note_is_news(&self) -> bool {
        self.note.as_ref().is_some_and(|(_, news)| *news)
    }

    pub fn clear_note(&mut self) {
        self.note = None;
    }

    /// The jobs the orders in these settings name (looked at afresh before
    /// their plans are worked out).
    pub(super) fn jobs_to_look_at(&self, settings: &str) -> Vec<String> {
        let mut jobs: Vec<String> = self.lines.map(|lines| lines(settings)).unwrap_or_default().into_iter().map(|l| l.job).collect();
        jobs.sort();
        jobs.dedup();
        jobs
    }

    /// Every order's plans, worked out now, without running anything.
    pub(super) fn work_out(&self, concepts: &[Concept], settings: &str, made: &str) -> Vec<Approval> {
        work_out(concepts, self.lines.map(|lines| lines(settings)).unwrap_or_default(), made)
    }

    /// The owner kept the plan: these are the approvals now, on disk too.
    pub(super) fn store(&mut self, approvals: Vec<Approval>) -> Result<(), String> {
        self.approvals = approvals;
        match &self.path {
            Some(path) => write_private(path, &serde_json::to_string_pretty(&self.approvals).unwrap_or_default()),
            None => Ok(()),
        }
    }
}

/// What one line was approved to run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    /// The line, as the timetable writes it (the approval's key).
    pub line: String,
    pub job: String,
    pub start: Shape,
    /// For a window: the end's plan.
    pub end: Option<Shape>,
    /// When it was worked out (UTC).
    pub made: String,
}

/// A plan as the approval keeps it: whether it could run, its steps, its
/// impact and its commands (undo included), never a file's content.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shape {
    pub problems: Vec<String>,
    pub high: bool,
    pub steps: Vec<String>,
    pub commands: Vec<String>,
}

impl Approval {
    /// Can this line run at all? Its start plan (and end plan) had no
    /// problems and something to run.
    pub fn usable(&self) -> bool {
        let fine = |s: &Shape| s.problems.is_empty();
        fine(&self.start) && self.end.as_ref().is_none_or(fine) && !self.allowed().is_empty()
    }

    fn allowed(&self) -> Vec<&str> {
        self.start.commands.iter().chain(self.end.iter().flat_map(|e| &e.commands)).map(String::as_str).collect()
    }

    pub fn high(&self) -> bool {
        self.start.high || self.end.as_ref().is_some_and(|e| e.high)
    }
}

/// A command as an approval compares it: the program and its arguments
/// (secrets hidden), the file removed, or the file written with a hash of
/// its new content (never the content itself, which may hold a secret).
pub(crate) fn shape_of(command: &Command) -> String {
    match command {
        Command::Run { .. } => command.shown(),
        Command::WriteFile { path, content, .. } => format!("write {path} (content {})", content_hash(content)),
        Command::RemoveFile { path } => format!("remove {path}"),
    }
}

/// How many hex digits of the content's hash an approval keeps (128 bits).
const CONTENT_HASH_HEX: usize = 32;

/// BLAKE2b-256 of a file's content, cut to [`CONTENT_HASH_HEX`] digits.
fn content_hash(content: &str) -> String {
    let digest = Blake2b256::digest(content.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect::<String>().chars().take(CONTENT_HASH_HEX).collect()
}

pub(crate) fn shape(proposal: &Proposal) -> Shape {
    let steps = &proposal.plan().steps;
    let mut commands: Vec<String> = steps.iter().flat_map(|s| s.commands.iter().chain(&s.undo)).map(shape_of).collect();
    commands.sort();
    commands.dedup();
    Shape {
        problems: proposal.problems().iter().map(|p| p.says.clone()).collect(),
        high: proposal.impact() == Impact::High,
        steps: steps.iter().map(|s| s.says.clone()).collect(),
        commands,
    }
}

/// Work out every line's plans now, without running anything.
fn work_out(concepts: &[Concept], lines: Vec<Line>, made: &str) -> Vec<Approval> {
    lines
        .into_iter()
        .map(|line| {
            let propose = |typed: &[(String, String)]| match concepts.iter().find(|c| c.about().id == line.job) {
                Some(concept) => shape(&concept.propose(typed)),
                None => Shape {
                    problems: vec![format!("There is no built job called {}.", line.job)],
                    high: true,
                    steps: vec![],
                    commands: vec![],
                },
            };
            Approval {
                start: propose(&line.start),
                end: line.end.as_deref().map(propose),
                job: line.job.clone(),
                line: line.line,
                made: made.into(),
            }
        })
        .collect()
}

/// Does the plan at run time fit what was approved?
pub fn fits(approval: &Approval, proposal: &Proposal) -> Result<(), String> {
    if !proposal.is_ready() {
        let problems: Vec<&str> = proposal.problems().iter().map(|p| p.says.as_str()).collect();
        return Err(format!("its job finds problems now: {}", problems.join(" ")));
    }
    if proposal.impact() == Impact::High && !approval.high() {
        return Err("its plan is high impact now, but it was approved as low impact".into());
    }
    let allowed = approval.allowed();
    let now = shape(proposal);
    if let Some(other) = now.commands.iter().find(|c| !allowed.contains(&c.as_str())) {
        return Err(format!("its plan would run `{other}`, which was not in the plan the owner approved (the machine changed since)"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// ARCH-12: the standing approvals have their own home; the lifecycle
    /// holds them without knowing the timetable, and names no runner.
    #[test]
    fn the_lifecycle_knows_no_timetable() {
        let lifecycle = include_str!("../lifecycle.rs");
        let code = lifecycle.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
        assert!(!code.contains(concat!("time", "table")), "lifecycle.rs names the timetable");
        assert!(!code.contains(concat!("crate::", "schedule")), "lifecycle.rs uses the runner");
    }
}
