//! The health tick: wickd's one background job besides the keep tick.
//!
//! It sleeps, wakes when the next armed check is due ("Test every" on the
//! Health checks page, 10 s by default), and then, without holding the
//! lifecycle (a slow probe must not stall a page):
//!
//! 1. reads the armed list (`/var/lib/wick/health/checks.json`) through the
//!    machine, with the health-checks way's own declaration;
//! 2. asks the machine each due check's question (a probe the machine does
//!    itself, `ping`, or `systemctl show -p ActiveState`), each with "Wait for an
//!    answer" as its time limit;
//! 3. counts each result with core's up/down rule in the job's
//!    [`Monitor`], which keeps a small ring of results per check;
//! 4. writes the latest states to `/var/lib/wick/health/state.json` through
//!    the machine (what the Health checks page and load balancing read),
//!    and a journal line whenever a check turns up or down.
//!
//! With nothing armed it reads one small file every "Test every" seconds
//! and does nothing else (docs/architecture.md A20). The monitor lives in
//! memory: a restart starts every check afresh at "unknown".

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use actix_web::web;
use wick_core::{Answer, Command, Look};
use wick_router::jobs::health_checks::{self, native, read_armed, Monitor, ARMED, STATE};

use crate::Wick;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// How long the tick sleeps when nothing is armed: the health checks'
/// own default interval, read from its parameter, not typed again here.
const IDLE_SECONDS: u64 = health_checks::TEST_EVERY.default.unsigned_abs();

/// Sleep, wake when a check is due, test, sleep again: forever.
pub async fn health_forever(wick: web::Data<Wick>) {
    let mut wait = IDLE_SECONDS;
    loop {
        actix_web::rt::time::sleep(Duration::from_secs(wait)).await;
        let shared = wick.clone();
        wait = web::block(move || round(&shared)).await.unwrap_or(IDLE_SECONDS);
    }
}

/// One round: test what is due, record it, write the states. Returns how
/// long to sleep until the next check is due.
pub fn round(wick: &Wick) -> u64 {
    let machine = wick.life().machine();
    let armed = match machine.look(&native::WAY, &Look::file(ARMED)) {
        Answer::Text(text) => read_armed(&text).ok(),
        _ => None,
    };
    let Some(armed) = armed else { return IDLE_SECONDS };
    let now = wick.now().as_secs();
    let due = monitor(wick).due(&armed, now);
    if due.is_empty() {
        return monitor(wick).sleep_for(now, armed.every_seconds);
    }
    for check in &due {
        let answer = machine.look(&native::WAY, &native::probe_look(check, armed.wait_seconds));
        let sample = native::sample(check, &answer, &health_checks::utc_now());
        let turned = monitor(wick).record(&armed, check, sample);
        if let Some(turned) = turned {
            let word = health_checks::verdict_word(turned.verdict);
            wick.note(&format!("health check {}: {word} ({})", turned.check, turned.says));
        }
    }
    let state = monitor(wick).state(&armed, &health_checks::utc_now());
    let text = serde_json::to_string_pretty(&state).unwrap_or_default() + "\n";
    if let Err(why) = machine.run(&native::WAY, &Command::write_file(STATE, text)) {
        wick.note(&format!("the health results could not be written: {why}"));
    }
    monitor(wick).sleep_for(wick.now().as_secs(), armed.every_seconds)
}

fn monitor(wick: &Wick) -> MutexGuard<'_, Monitor> {
    wick.health.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A fresh monitor for the server to hold.
pub fn new_monitor() -> Mutex<Monitor> {
    Mutex::new(Monitor::new())
}
