//! The lifecycle's six [`Stage`]s, and the apply -> keep -> undo rules: a
//! small state machine with a deadline.
//!
//! After a plan is applied, the owner has the keep window (the
//! [`KEEP_WINDOW`] parameter) to press "Keep". If they don't (because the
//! change cut them off, or they changed their mind), the change is undone. This is the safety net OpenWrt's web interface uses
//! (LuCI's "apply with rollback"), and the reason a bad Wi-Fi change can
//! never lock the owner out for good.
//!
//! Only one change is in flight at a time. The [`Keeper`] holds which one and
//! where it stands ([`KeepState`]: quiet, applying, waiting, undoing), and
//! while it waits it holds the change itself (whatever the server needs to
//! keep or undo it, `T`): there is no second record of it that could
//! disagree (research RQ-M3). The server tells it what happened ([`Event`],
//! and [`Keeper::applied`] with the change) and it answers what to do next
//! ([`Order`], handing the change back to keep or undo it), or refuses with a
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

use serde::Serialize;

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

/// The stages every change goes through, in order: look, choose, check,
/// plan, apply, keep (or undo). The word "stage" means only these six.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Stage {
    Look,
    Choose,
    Check,
    Plan,
    Apply,
    Keep,
}

impl Stage {
    pub const ALL: [Stage; 6] = [Stage::Look, Stage::Choose, Stage::Check, Stage::Plan, Stage::Apply, Stage::Keep];

    pub fn name(self) -> &'static str {
        match self {
            Stage::Look => "Look",
            Stage::Choose => "Choose",
            Stage::Check => "Check",
            Stage::Plan => "Plan",
            Stage::Apply => "Apply",
            Stage::Keep => "Keep or undo",
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            Stage::Look => "Read what the machine is doing now, through the active way. Only the questions the way declared are asked.",
            Stage::Choose => {
                "The owner (on a page) or an agent (through MCP) changes the settings. Every typed value is checked for shape first."
            }
            Stage::Check => "The job and the way list problems in plain words. A plan with problems cannot run.",
            Stage::Plan => {
                "The way writes the steps: a sentence, the exact commands and how to undo them. Core rates each step's impact from the way's declaration."
            }
            Stage::Apply => {
                "The steps run through the machine, in order. A copy of every file is kept first; a failure undoes everything at once."
            }
            Stage::Keep => "The owner has a short time to press Keep. Without it, every step is undone, newest first.",
        }
    }
}

/// Where the one change in flight stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeepState<T = ()> {
    /// Nothing is in flight; a plan may be applied.
    Quiet,
    /// A plan's steps are running.
    Applying { plan: String },
    /// Applied; waiting for Keep until `deadline`, holding the change.
    Waiting { plan: String, deadline: Duration, change: T },
    /// Being undone, and why.
    Undoing { plan: String, why: UndoReason },
}

/// Why a change is being undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoReason {
    /// Someone pressed Undo (or an agent called undo): who, in words.
    Asked { who: &'static str },
    /// The keep window ran out without Keep; it was this many seconds.
    NoKeepInTime { window_seconds: u64 },
}

impl UndoReason {
    pub fn says(self) -> String {
        match self {
            UndoReason::Asked { who } => format!("{who} asked to undo it"),
            UndoReason::NoKeepInTime { window_seconds } => format!("nobody pressed Keep within {window_seconds} seconds"),
        }
    }
}

/// Something that happened, told to the keeper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Someone wants to apply this plan.
    Apply { plan: String },
    /// A step failed; the applier already undid the steps before it.
    ApplyFailed,
    /// The owner pressed Keep.
    Keep { now: Duration },
    /// Someone asked to undo: who, in words ("the owner").
    Undo { who: &'static str },
    /// Time passed (the server sends one every second).
    Tick { now: Duration },
    /// The undo finished (whether or not every undo command worked).
    Undone,
}

/// What the server should do next. Keep and undo hand the change in flight
/// back: from then on the server alone holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order<T = ()> {
    /// Run the plan's steps.
    RunSteps,
    /// Keep it: save the new settings.
    SaveSettings(T),
    /// Undo the applied steps now.
    UndoSteps(UndoReason, T),
    /// Nothing to do.
    Nothing,
}

/// Holds the one change in flight and applies the rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keeper<T = ()> {
    stage: KeepState<T>,
    window: Duration,
}

impl<T> Default for Keeper<T> {
    fn default() -> Self {
        Keeper::new(Duration::from_secs(KEEP_WINDOW.default.unsigned_abs()))
    }
}

impl<T> Keeper<T> {
    /// A keeper whose window is the [`KEEP_WINDOW`] parameter's value.
    pub fn new(window: Duration) -> Keeper<T> {
        Keeper { stage: KeepState::Quiet, window }
    }

    pub fn stage(&self) -> &KeepState<T> {
        &self.stage
    }

    /// The change waiting for Keep, if one is.
    pub fn change(&self) -> Option<&T> {
        match &self.stage {
            KeepState::Waiting { change, .. } => Some(change),
            _ => None,
        }
    }

    /// Every step of the plan ran: hold `change` and wait for Keep. When no
    /// plan was being applied, the change comes back with why, so the
    /// caller can undo it at once.
    pub fn applied(&mut self, now: Duration, change: T) -> Result<(), (String, T)> {
        match std::mem::replace(&mut self.stage, KeepState::Quiet) {
            KeepState::Applying { plan } => {
                self.stage = KeepState::Waiting { plan, deadline: now + self.window, change };
                Ok(())
            }
            other => {
                let wrong = format!("The keeper was told a plan was applied while {}; that cannot happen.", other.word());
                self.stage = other;
                Err((wrong, change))
            }
        }
    }

    /// The keep window this keeper was made with.
    pub fn window(&self) -> Duration {
        self.window
    }

    /// Whole seconds left to press Keep, while waiting.
    pub fn seconds_left(&self, now: Duration) -> Option<u64> {
        match &self.stage {
            KeepState::Waiting { deadline, .. } => Some(deadline.saturating_sub(now).as_secs()),
            _ => None,
        }
    }

    /// The plan in flight, if any.
    pub fn plan(&self) -> Option<&str> {
        match &self.stage {
            KeepState::Quiet => None,
            KeepState::Applying { plan } | KeepState::Waiting { plan, .. } | KeepState::Undoing { plan, .. } => Some(plan),
        }
    }

    /// Apply one event. Returns what to do next, or a sentence saying why
    /// the event makes no sense now (the stage is then unchanged).
    pub fn handle(&mut self, event: Event) -> Result<Order<T>, String> {
        let stage = std::mem::replace(&mut self.stage, KeepState::Quiet);
        let (next, result) = self.step(stage, event);
        self.stage = next;
        result
    }

    fn ran_out(&self) -> UndoReason {
        UndoReason::NoKeepInTime { window_seconds: self.window.as_secs() }
    }

    fn step(&self, stage: KeepState<T>, event: Event) -> (KeepState<T>, Result<Order<T>, String>) {
        match (stage, event) {
            (KeepState::Quiet, Event::Apply { plan }) => (KeepState::Applying { plan }, Ok(Order::RunSteps)),
            (stage, Event::Apply { .. }) => {
                let busy = "Another change is still in flight. Keep it or undo it first.".to_string();
                (stage, Err(busy))
            }

            (KeepState::Applying { .. }, Event::ApplyFailed) => (KeepState::Quiet, Ok(Order::Nothing)),

            (KeepState::Waiting { plan, deadline, change }, Event::Keep { now }) => {
                if now < deadline {
                    (KeepState::Quiet, Ok(Order::SaveSettings(change)))
                } else {
                    let why = self.ran_out();
                    (KeepState::Undoing { plan, why }, Ok(Order::UndoSteps(why, change)))
                }
            }
            (KeepState::Waiting { plan, change, .. }, Event::Undo { who }) => {
                let why = UndoReason::Asked { who };
                (KeepState::Undoing { plan, why }, Ok(Order::UndoSteps(why, change)))
            }
            (KeepState::Waiting { plan, deadline, change }, Event::Tick { now }) => {
                if now >= deadline {
                    let why = self.ran_out();
                    (KeepState::Undoing { plan, why }, Ok(Order::UndoSteps(why, change)))
                } else {
                    (KeepState::Waiting { plan, deadline, change }, Ok(Order::Nothing))
                }
            }

            (KeepState::Undoing { .. }, Event::Undone) => (KeepState::Quiet, Ok(Order::Nothing)),

            (stage, Event::Tick { .. }) => (stage, Ok(Order::Nothing)),
            (stage, Event::Keep { .. }) => (stage, Err("There is no change waiting to be kept.".to_string())),
            (stage, Event::Undo { .. }) => (stage, Err("There is no applied change to undo.".to_string())),
            (stage, other) => {
                let wrong = format!("The keeper was told {other:?} while {}; that cannot happen, so nothing was done.", stage.word());
                (stage, Err(wrong))
            }
        }
    }
}

impl<T> KeepState<T> {
    /// Where it stands, in a word, for a refusal (never the change itself).
    fn word(&self) -> &'static str {
        match self {
            KeepState::Quiet => "quiet",
            KeepState::Applying { .. } => "applying",
            KeepState::Waiting { .. } => "waiting for Keep",
            KeepState::Undoing { .. } => "undoing",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn applied_at(now: u64) -> Keeper<&'static str> {
        let mut k = Keeper::default();
        assert_eq!(k.handle(Event::Apply { plan: "p-1".into() }), Ok(Order::RunSteps));
        assert_eq!(k.applied(secs(now), "the change"), Ok(()));
        k
    }

    #[test]
    fn the_keeper_holds_the_change_while_it_waits_and_hands_it_back_once() {
        let mut k = applied_at(0);
        assert_eq!(k.change(), Some(&"the change"));
        assert_eq!(k.handle(Event::Keep { now: secs(1) }), Ok(Order::SaveSettings("the change")));
        assert_eq!(k.change(), None, "kept: nobody else holds it now");
        let mut quiet: Keeper<&str> = Keeper::default();
        assert!(quiet.applied(secs(0), "stray").is_err_and(|(_, back)| back == "stray"), "a change nobody applied comes back");
    }

    #[test]
    fn keep_within_the_keep_window_saves_the_settings() {
        let mut k = applied_at(100);
        assert_eq!(k.seconds_left(secs(110)), Some(80));
        assert_eq!(k.handle(Event::Keep { now: secs(189) }), Ok(Order::SaveSettings("the change")));
        assert_eq!(k.stage(), &KeepState::Quiet);
    }

    #[test]
    fn no_keep_within_the_keep_window_undoes_the_change() {
        let mut k = applied_at(100);
        assert_eq!(k.handle(Event::Tick { now: secs(189) }), Ok(Order::Nothing));
        assert_eq!(
            k.handle(Event::Tick { now: secs(190) }),
            Ok(Order::UndoSteps(UndoReason::NoKeepInTime { window_seconds: 90 }, "the change"))
        );
        assert_eq!(k.handle(Event::Undone), Ok(Order::Nothing));
        assert_eq!(k.stage(), &KeepState::Quiet);
    }

    #[test]
    fn keep_pressed_after_the_deadline_undoes_instead() {
        let mut k = applied_at(0);
        assert_eq!(
            k.handle(Event::Keep { now: secs(90) }),
            Ok(Order::UndoSteps(UndoReason::NoKeepInTime { window_seconds: 90 }, "the change"))
        );
    }

    #[test]
    fn the_undo_reason_says_the_keep_window_in_use_not_the_default() {
        let mut k = Keeper::new(secs(120));
        let _ = k.handle(Event::Apply { plan: "p-1".into() });
        let _ = k.applied(secs(0), ());
        let Ok(Order::UndoSteps(why, ())) = k.handle(Event::Tick { now: secs(120) }) else { panic!("the window ran out") };
        assert_eq!(why.says(), "nobody pressed Keep within 120 seconds");
    }

    #[test]
    fn undo_pressed_undoes_at_once() {
        let mut k = applied_at(0);
        assert_eq!(k.handle(Event::Undo { who: "the owner" }), Ok(Order::UndoSteps(UndoReason::Asked { who: "the owner" }, "the change")));
        assert!(matches!(k.stage(), KeepState::Undoing { why: UndoReason::Asked { who: "the owner" }, .. }));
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
        let mut k: Keeper = Keeper::default();
        let _ = k.handle(Event::Apply { plan: "p-1".into() });
        assert_eq!(k.handle(Event::ApplyFailed), Ok(Order::Nothing));
        assert_eq!(k.stage(), &KeepState::Quiet);
    }

    #[test]
    fn keep_or_undo_with_nothing_applied_is_refused_in_plain_words() {
        let mut k: Keeper = Keeper::default();
        assert_eq!(k.handle(Event::Keep { now: secs(1) }), Err("There is no change waiting to be kept.".into()));
        assert_eq!(k.handle(Event::Undo { who: "the owner" }), Err("There is no applied change to undo.".into()));
    }

    #[test]
    fn ticks_while_quiet_do_nothing() {
        let mut k: Keeper = Keeper::default();
        assert_eq!(k.handle(Event::Tick { now: secs(5) }), Ok(Order::Nothing));
    }
}
