//! The apply -> keep -> undo rules: a small state machine with a deadline.
//!
//! After a plan is applied, the owner has 90 seconds (the [`KEEP_WINDOW`]
//! parameter) to press "Keep". If they
//! don't (because the change cut them off, or they changed their mind), the
//! change is undone. This is the safety net OpenWrt's web interface uses
//! (LuCI's "apply with rollback"), and the reason a bad Wi-Fi change can
//! never lock the owner out for good.
//!
//! Only one change is in flight at a time. The [`Keeper`] holds which one and
//! where it stands ([`Stage`]); the server tells it what happened
//! ([`Event`]) and it answers what to do next ([`Order`]), or refuses with a
//! sentence. It never reads a clock: every event that needs the time carries
//! `now`, measured by the caller from any fixed start (the server uses the
//! moment it started). That is why every rule below is tested with plain
//! numbers.
//!
//! ```text
//!  Quiet ──Apply──> Applying ──Applied──> Waiting ──Keep (in time)──> Quiet
//!    ^                 │                     │
//!    └──ApplyFailed────┘                     ├──Undo / Tick past deadline / Keep too late──> Undoing
//!    └──────────────────────Undone───────────────────────────────────────────────────────────┘
//! ```
//!
//! When a step fails during apply, the applier undoes the steps already done
//! before it reports `ApplyFailed`, so that path goes straight back to Quiet.

use std::time::Duration;

use crate::parameter::Parameter;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// How long the owner has to press Keep. A server parameter: `wickd.json`
/// may choose another value in this range.
pub const KEEP_WINDOW: Parameter = Parameter {
    key: "keep_window_seconds",
    label: "Time to press Keep",
    help: "After Apply, how long the owner has to press Keep before every step is undone. Long enough to rejoin a Wi-Fi network that just changed.",
    unit: "seconds",
    default: 90,
    min: 30,
    max: 600,
};

/// Where the one change in flight stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Nothing is in flight; a plan may be applied.
    Quiet,
    /// A plan's steps are running.
    Applying { plan: String },
    /// Applied; waiting for Keep until `deadline`.
    Waiting { plan: String, deadline: Duration },
    /// Being undone, and why.
    Undoing { plan: String, why: UndoReason },
}

/// Why a change is being undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoReason {
    /// The owner pressed Undo.
    OwnerAsked,
    /// The 90 seconds ran out without Keep.
    NoKeepInTime,
}

impl UndoReason {
    pub fn says(self) -> &'static str {
        match self {
            UndoReason::OwnerAsked => "the owner asked to undo it",
            UndoReason::NoKeepInTime => "nobody pressed Keep within 90 seconds",
        }
    }
}

/// Something that happened, told to the keeper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Someone wants to apply this plan.
    Apply { plan: String },
    /// Every step of the plan ran.
    Applied { now: Duration },
    /// A step failed; the applier already undid the steps before it.
    ApplyFailed,
    /// The owner pressed Keep.
    Keep { now: Duration },
    /// The owner pressed Undo.
    Undo,
    /// Time passed (the server sends one every second).
    Tick { now: Duration },
    /// The undo finished (whether or not every undo command worked).
    Undone,
}

/// What the server should do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Run the plan's steps.
    RunSteps,
    /// Keep it: save the new settings.
    SaveSettings,
    /// Undo the applied steps now.
    UndoSteps(UndoReason),
    /// Nothing to do.
    Nothing,
}

/// Holds the one change in flight and applies the rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keeper {
    stage: Stage,
    window: Duration,
}

impl Default for Keeper {
    fn default() -> Self {
        Keeper::new(Duration::from_secs(KEEP_WINDOW.default.unsigned_abs()))
    }
}

impl Keeper {
    /// A keeper whose window is the [`KEEP_WINDOW`] parameter's value.
    pub fn new(window: Duration) -> Keeper {
        Keeper { stage: Stage::Quiet, window }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// Whole seconds left to press Keep, while waiting.
    pub fn seconds_left(&self, now: Duration) -> Option<u64> {
        match &self.stage {
            Stage::Waiting { deadline, .. } => Some(deadline.saturating_sub(now).as_secs()),
            _ => None,
        }
    }

    /// The plan in flight, if any.
    pub fn plan(&self) -> Option<&str> {
        match &self.stage {
            Stage::Quiet => None,
            Stage::Applying { plan } | Stage::Waiting { plan, .. } | Stage::Undoing { plan, .. } => Some(plan),
        }
    }

    /// Apply one event. Returns what to do next, or a sentence saying why
    /// the event makes no sense now (the stage is then unchanged).
    pub fn handle(&mut self, event: Event) -> Result<Order, String> {
        let stage = std::mem::replace(&mut self.stage, Stage::Quiet);
        let (next, result) = self.step(stage, event);
        self.stage = next;
        result
    }

    fn step(&self, stage: Stage, event: Event) -> (Stage, Result<Order, String>) {
        match (stage, event) {
            (Stage::Quiet, Event::Apply { plan }) => (Stage::Applying { plan }, Ok(Order::RunSteps)),
            (stage, Event::Apply { .. }) => {
                let busy = "Another change is still in flight. Keep it or undo it first.".to_string();
                (stage, Err(busy))
            }

            (Stage::Applying { plan }, Event::Applied { now }) => {
                (Stage::Waiting { plan, deadline: now + self.window }, Ok(Order::Nothing))
            }
            (Stage::Applying { .. }, Event::ApplyFailed) => (Stage::Quiet, Ok(Order::Nothing)),

            (Stage::Waiting { plan, deadline }, Event::Keep { now }) => {
                if now < deadline {
                    (Stage::Quiet, Ok(Order::SaveSettings))
                } else {
                    let why = UndoReason::NoKeepInTime;
                    (Stage::Undoing { plan, why }, Ok(Order::UndoSteps(why)))
                }
            }
            (Stage::Waiting { plan, .. }, Event::Undo) => {
                let why = UndoReason::OwnerAsked;
                (Stage::Undoing { plan, why }, Ok(Order::UndoSteps(why)))
            }
            (Stage::Waiting { plan, deadline }, Event::Tick { now }) => {
                if now >= deadline {
                    let why = UndoReason::NoKeepInTime;
                    (Stage::Undoing { plan, why }, Ok(Order::UndoSteps(why)))
                } else {
                    (Stage::Waiting { plan, deadline }, Ok(Order::Nothing))
                }
            }

            (Stage::Undoing { .. }, Event::Undone) => (Stage::Quiet, Ok(Order::Nothing)),

            (stage, Event::Tick { .. }) => (stage, Ok(Order::Nothing)),
            (stage, Event::Keep { .. }) => (stage, Err("There is no change waiting to be kept.".to_string())),
            (stage, Event::Undo) => (stage, Err("There is no applied change to undo.".to_string())),
            (stage, other) => {
                let wrong = format!("The keeper was told {other:?} while {stage:?}; that cannot happen, so nothing was done.");
                (stage, Err(wrong))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn applied_at(now: u64) -> Keeper {
        let mut k = Keeper::default();
        assert_eq!(k.handle(Event::Apply { plan: "p-1".into() }), Ok(Order::RunSteps));
        assert_eq!(k.handle(Event::Applied { now: secs(now) }), Ok(Order::Nothing));
        k
    }

    #[test]
    fn keep_within_ninety_seconds_saves_the_settings() {
        let mut k = applied_at(100);
        assert_eq!(k.seconds_left(secs(110)), Some(80));
        assert_eq!(k.handle(Event::Keep { now: secs(189) }), Ok(Order::SaveSettings));
        assert_eq!(k.stage(), &Stage::Quiet);
    }

    #[test]
    fn no_keep_in_ninety_seconds_undoes_the_change() {
        let mut k = applied_at(100);
        assert_eq!(k.handle(Event::Tick { now: secs(189) }), Ok(Order::Nothing));
        assert_eq!(k.handle(Event::Tick { now: secs(190) }), Ok(Order::UndoSteps(UndoReason::NoKeepInTime)));
        assert_eq!(k.handle(Event::Undone), Ok(Order::Nothing));
        assert_eq!(k.stage(), &Stage::Quiet);
    }

    #[test]
    fn keep_pressed_after_the_deadline_undoes_instead() {
        let mut k = applied_at(0);
        assert_eq!(k.handle(Event::Keep { now: secs(90) }), Ok(Order::UndoSteps(UndoReason::NoKeepInTime)));
    }

    #[test]
    fn undo_pressed_undoes_at_once() {
        let mut k = applied_at(0);
        assert_eq!(k.handle(Event::Undo), Ok(Order::UndoSteps(UndoReason::OwnerAsked)));
        assert!(matches!(k.stage(), Stage::Undoing { why: UndoReason::OwnerAsked, .. }));
    }

    #[test]
    fn a_second_apply_is_refused_while_one_is_waiting() {
        let mut k = applied_at(0);
        let refused = k.handle(Event::Apply { plan: "p-2".into() });
        assert!(refused.is_err());
        assert_eq!(k.plan(), Some("p-1"), "the waiting change is untouched");
    }

    #[test]
    fn a_failed_apply_goes_back_to_quiet() {
        let mut k = Keeper::default();
        let _ = k.handle(Event::Apply { plan: "p-1".into() });
        assert_eq!(k.handle(Event::ApplyFailed), Ok(Order::Nothing));
        assert_eq!(k.stage(), &Stage::Quiet);
    }

    #[test]
    fn keep_or_undo_with_nothing_applied_is_refused_in_plain_words() {
        let mut k = Keeper::default();
        assert_eq!(k.handle(Event::Keep { now: secs(1) }), Err("There is no change waiting to be kept.".into()));
        assert_eq!(k.handle(Event::Undo), Err("There is no applied change to undo.".into()));
    }

    #[test]
    fn ticks_while_quiet_do_nothing() {
        let mut k = Keeper::default();
        assert_eq!(k.handle(Event::Tick { now: secs(5) }), Ok(Order::Nothing));
    }
}
