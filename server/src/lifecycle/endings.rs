//! How a change ended: the last undo and its cause, and how each plan
//! left the list of plans (research RQ-M5, black-box L7, UI-10). The
//! lifecycle keeps these as values; the pages and a second Apply read
//! them, never the journal's sentences.

use wick_core::UndoReason;

use super::{Actor, Lifecycle, Planned};

/// How many plan endings are remembered, of each kind ([`Ended`]).
pub(super) const ENDINGS_KEPT: usize = 64;

/// The last change that was undone, and why (research RQ-M5): kept as a
/// value, so a page asks the lifecycle rather than reading the journal's
/// sentences back. Kept in memory: the first one after a start is the
/// undo of a change the stop left un-kept, if there was one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastUndo {
    pub plan: String,
    pub job: String,
    /// When, as the journal writes its time (UTC, `journal::utc_timestamp`).
    pub when: String,
    pub cause: UndoCause,
    /// Every undo command ran.
    pub complete: bool,
}

/// How a plan that left the list of plans ended (research RQ-M5): the
/// change's page, the undo banner and a second Apply read this value,
/// never the journal's sentences. Kept in memory, the newest
/// [`ENDINGS_KEPT`] of each kind (what ran or was decided, and what was let
/// go unrun), so a flood of replaced plans cannot push out a kept change.
/// A plan from before wickd last started is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    pub plan: String,
    pub job: String,
    /// When, as the journal writes its time (UTC, `journal::utc_timestamp`).
    pub when: String,
    pub how: How,
}

/// The end of a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum How {
    /// Kept. `next`: what the job's page newly warns about once the change
    /// is kept, in the job's own words: a step still waiting (UI-10).
    Kept { next: Option<String> },
    /// Nothing on the machine needed to change; the settings were saved.
    Saved,
    /// Applied, then undone, and why.
    Undone(UndoCause),
    /// A step failed while applying, and what had run was undone at once:
    /// the failure, as the applier said it.
    Failed(String),
    /// The owner turned this agent's plan down; nothing ran (UI-19).
    TurnedDown,
    /// Never applied: let go, and why.
    Dropped(Dropped),
}

/// Why a plan was let go before it ran (black-box L7: say which).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// A newer plan for the same job, from the same asker, took its place.
    Replaced,
    /// The same asker made more plans than `most_plans`; this was its oldest.
    Forgotten,
    /// It was older than `plan_lifetime_minutes`.
    TooOld,
    /// Another change was applied or saved after it was made.
    Overtaken,
}

impl Dropped {
    /// Why it was let go, in a sentence that ends with what to do.
    pub fn says(self) -> &'static str {
        match self {
            Dropped::Replaced => "A newer plan for the same job, from the same asker, replaced this one; nothing ran. Apply the newer one.",
            Dropped::Forgotten => "The same asker made more plans after it than most_plans keeps, so this older one was let go; nothing ran. Check the settings again for a fresh plan.",
            Dropped::TooOld => "It waited longer than plan_lifetime_minutes and was let go: the machine may have changed since. Nothing ran. Check the settings again for a fresh plan.",
            Dropped::Overtaken => "Another change was applied or saved after this plan was made, so it was let go; nothing ran. Check the settings again for a fresh plan.",
        }
    }
}

/// What a plan id wickd does not know at all is told: it ended too long
/// ago to be remembered, or before wickd last started.
pub const UNKNOWN_PLAN: &str =
    "wickd does not know this plan: it ended long ago, or before wickd last started (the journal on the System page has what happened). Check the settings again for a fresh plan.";

/// Why a change was undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoCause {
    /// Someone pressed Undo, or an agent or wickd itself called it.
    Asked(Actor),
    /// Nobody pressed Keep within the keep window, this many seconds.
    NoKeepInTime { window_seconds: u64 },
    /// A step failed while applying, so what had run went back at once.
    StepFailed,
    /// Keep could not finish (the settings not saved, the record not
    /// removed), so the change went back instead.
    KeepFailed,
    /// An apply, keep or undo stopped on an internal error (a panic); the
    /// change was undone from its record.
    Panicked,
    /// wickd stopped before anyone pressed Keep; the next start undid it.
    StoppedBeforeKeep,
}

impl UndoCause {
    /// Undone without the owner asking: the pages tell the owner about it.
    pub fn by_itself(self) -> bool {
        !matches!(self, UndoCause::Asked(Actor::Owner))
    }

    /// Why, in the journal's words ("undo, because ...").
    pub fn says(self) -> String {
        match self {
            UndoCause::Asked(who) => format!("{} asked to undo it", who.says()),
            UndoCause::NoKeepInTime { window_seconds } => format!("nobody pressed Keep within {window_seconds} seconds"),
            UndoCause::StepFailed => "a step failed".to_string(),
            UndoCause::KeepFailed => "it could not be kept".to_string(),
            UndoCause::Panicked => "wickd stopped on an internal error in the middle of the change".to_string(),
            UndoCause::StoppedBeforeKeep => "wickd stopped before anyone pressed Keep".to_string(),
        }
    }

    pub(super) fn of(why: UndoReason, by: Option<Actor>) -> UndoCause {
        match (why, by) {
            (UndoReason::NoKeepInTime { window_seconds }, _) => UndoCause::NoKeepInTime { window_seconds },
            (UndoReason::Asked { .. }, Some(by)) => UndoCause::Asked(by),
            (UndoReason::Asked { .. }, None) => UndoCause::Asked(Actor::Owner),
        }
    }
}

impl Lifecycle {
    /// How plan `plan` ended, if wickd remembers it.
    pub fn ended(&self, plan: &str) -> Option<&Ended> {
        self.ended.iter().chain(&self.dropped).rev().find(|e| e.plan == plan)
    }

    /// Was a change kept or saved after `when` (the journal's time)? Then
    /// the owner has moved on, and a notice about an older undo would read
    /// as if the newer change was lost (research M4).
    pub fn kept_after(&self, when: &str) -> bool {
        self.ended.iter().any(|e| matches!(e.how, How::Kept { .. } | How::Saved) && e.when.as_str() > when)
    }

    /// Remember how a plan ended (the newest ending of a plan wins).
    pub(super) fn end(&mut self, plan: &str, job: &str, how: How) {
        let when = wick_router::journal::utc_timestamp(std::time::SystemTime::now());
        let list = if matches!(how, How::Dropped(_)) { &mut self.dropped } else { &mut self.ended };
        list.retain(|e| e.plan != plan);
        if list.len() >= ENDINGS_KEPT {
            list.remove(0);
        }
        list.push(Ended { plan: plan.to_string(), job: job.to_string(), when, how });
    }

    /// Let go of the plans `which` picks, remembering why.
    pub(super) fn drop_plans(&mut self, why: Dropped, which: impl Fn(&Planned) -> bool) {
        let (gone, kept): (Vec<Planned>, Vec<Planned>) = std::mem::take(&mut self.plans).into_iter().partition(|p| which(p));
        self.plans = kept;
        for planned in gone {
            self.end(&planned.id, &planned.job, How::Dropped(why));
        }
    }

    /// Why there is no plan `plan_id` to apply: how it ended, when wickd
    /// remembers (black-box L7, UI-19), never a guess among reasons.
    pub(super) fn not_planned(&self, plan_id: &str) -> String {
        let Some(ended) = self.ended(plan_id) else { return UNKNOWN_PLAN.to_string() };
        match &ended.how {
            How::Kept { .. } => "This plan was applied and kept already.".to_string(),
            How::Saved => "This plan was applied already: its settings are saved.".to_string(),
            How::Undone(cause) => {
                format!("This plan was applied, then undone because {}. Check the settings again for a fresh plan.", cause.says())
            }
            How::Failed(why) => {
                format!("This plan was applied and failed ({why}); what had run was undone. Check the settings again for a fresh plan.")
            }
            How::TurnedDown => "The owner turned this plan down; nothing ran. Propose it again only if the owner asks.".to_string(),
            How::Dropped(why) => why.says().to_string(),
        }
    }
}
