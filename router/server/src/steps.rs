//! One step on a plan, for the owner: apply, approve, turn down, keep or
//! undo. The forms (`pages.rs`) and the app's JSON (`app_api.rs`) both take
//! it here, so a press and an ask are the same step.

use std::time::Duration;

use actix_web::web;

use crate::lifecycle::{Actor, How, Lifecycle};
use crate::wick::Wick;

/// What the owner asked for.
pub enum Step {
    Apply(String),
    Approve(String),
    Decline(String),
    Keep,
    Undo,
}

/// What a form that changes something came to.
pub enum Done {
    /// It did something (or it had been done already): the change's own
    /// page says what, read by GET.
    See(String),
    /// Refused: nothing changed. Answered with 409 (RFC 9110 15.5.10), the
    /// page saying why.
    Refused(String),
}

/// Has this plan left the list of plans because it was applied, kept,
/// undone, saved or turned down (in flight, or the lifecycle remembers how
/// it ended)? Then a second press of its button only shows that. A plan let
/// go before it ran is refused instead, with the reason.
pub fn settled(life: &Lifecycle, plan: &str, now: Duration) -> bool {
    life.plan(plan).is_none()
        && (life.in_flight(now).is_some_and(|(flying, _, _)| flying == plan)
            || life.ended(plan).is_some_and(|e| !matches!(e.how, How::Dropped(_))))
}

/// Take one step on the lifecycle, off the web server's thread: the form's
/// and the app's JSON (`app_api.rs`) both come here. A plan already applied,
/// kept, undone or turned down only shows that. `None`: it could not finish.
pub async fn take_step(wick: &web::Data<Wick>, step: Step) -> Option<Done> {
    let shared = wick.clone();
    web::block(move || {
        let now = shared.now();
        let mut life = shared.life();
        // Two presses at once both got past the first look: the second
        // finds the first's change and only shows it.
        let plan = match &step {
            Step::Apply(plan) | Step::Approve(plan) | Step::Decline(plan) => plan.clone(),
            Step::Keep | Step::Undo => life.in_flight(now).map(|(plan, _, _)| plan).unwrap_or_default(),
        };
        if matches!(step, Step::Apply(_) | Step::Approve(_) | Step::Decline(_)) && settled(&life, &plan, now) {
            return Done::See(plan);
        }
        let result = match step {
            Step::Apply(plan) => life.apply(&plan, Actor::Owner, now).map(|_| ()),
            Step::Approve(plan) => life.approve(&plan, now).map(|_| ()),
            Step::Decline(plan) => life.decline(&plan).map(|_| ()),
            Step::Keep => life.keep(Actor::Owner, now).map(|_| ()),
            Step::Undo => life.undo(Actor::Owner, now).map(|_| ()),
        };
        match result {
            Ok(()) if plan.is_empty() => Done::Refused("There is no change waiting to be kept or undone.".into()),
            Ok(()) => Done::See(plan),
            Err(why) => Done::Refused(why),
        }
    })
    .await
    .ok()
}
