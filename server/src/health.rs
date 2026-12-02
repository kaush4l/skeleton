//! The health tick: wickd's one background job besides the keep tick.
//!
//! It sleeps, wakes when the next armed check or the next reading of the
//! watched numbers is due ("Test every" and "Read the watched numbers
//! every" on the Health checks page, 10 s and 60 s by default), and then,
//! without holding the lifecycle (a slow probe must not stall a page):
//!
//! 1. reads the armed list (`/var/lib/wick/health/checks.json`) through the
//!    machine, with the health-checks way's own declaration;
//! 2. asks the machine each due check's question (a probe the machine does
//!    itself, `ping`, or `systemctl show -p ActiveState`), each with "Wait for an
//!    answer" as its time limit;
//! 3. counts each result with core's up/down rule in the job's
//!    [`Monitor`], which keeps every answer time for the last hour and one
//!    p99 a minute for the last day;
//! 4. writes the latest states, with each check's p50, p95 and p99, to
//!    `/var/lib/wick/health/state.json` through the machine (what the
//!    Health checks page and load balancing read), and a journal line
//!    whenever a check turns up or down (talk, [`talk`]: while the journal
//!    is full it is counted, not written);
//! 5. when due, reads the watched numbers ([`drops::WATCHED`]: the uplink's
//!    Wi-Fi signal and link rate) from the jobs that measure them, by the
//!    same look their pages use ([`crate::wick::Wick::look_first`], lifecycle not
//!    held while the machine answers), even when nothing is armed;
//! 6. writes a journal line for every drop that starts or ends (an outage,
//!    a slowdown, a speed drop), and, when one starts, has the auto check
//!    run (`auto_check.rs`), at most once per "Auto check at most once per".
//!
//! With nothing armed it reads one small file every 10 s, and the watched
//! numbers once a minute (one look of the uplink job), and does nothing
//! else. The monitor lives in memory, under its own small lock, never
//! under the lifecycle: a restart starts every check afresh at "unknown",
//! and the histories learn again.

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use actix_web::web;
use wick_core::state::{At, Cap, Column, Counted, Held, Row, Shown, Table, Touch};
use wick_core::{Answer, Command, Look};
use wick_router::jobs::health_checks::{self, native, read_armed, Monitor, ARMED, STATE};
use wick_router::journal::{Journal, Kind, NO_PLAN};
use wick_router::monitoring::{drops, News};

use crate::auto_check::unix_now;
use crate::wick::Wick;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// How long the tick sleeps when nothing is armed: the health checks'
/// own default interval, read from its parameter, not typed again here.
const IDLE_SECONDS: u64 = health_checks::TEST_EVERY.default.unsigned_abs();

/// What one round found: how long to sleep, and why the auto check should
/// run now, if a drop started.
pub struct Round {
    pub sleep: u64,
    pub auto_check: Option<String>,
}

/// Sleep, wake when a check or the watched numbers are due, test, sleep
/// again: forever. When a round asks for the auto check, it runs on the
/// blocking pool while the tick sleeps on.
pub async fn health_forever(wick: web::Data<Wick>) {
    let mut wait = IDLE_SECONDS;
    loop {
        actix_web::rt::time::sleep(Duration::from_secs(wait)).await;
        let shared = wick.clone();
        let round = web::block(move || round(&shared)).await.unwrap_or(Round { sleep: IDLE_SECONDS, auto_check: None });
        wait = round.sleep;
        if let Some(why) = round.auto_check {
            let shared = wick.clone();
            actix_web::rt::spawn(async move {
                let _ = web::block(move || shared.run_auto_check(&why)).await;
            });
        }
    }
}

/// One round: test what is due, record it, write the states, read the
/// watched numbers when due, journal the drops. Returns how long to sleep
/// until the next thing is due.
pub fn round(wick: &Wick) -> Round {
    let machine = wick.life().machine();
    let armed = match machine.look(&native::WAY, &Look::file(ARMED)) {
        Answer::Text(text) => read_armed(&text).ok(),
        _ => None,
    };
    let (now, unix) = (wick.now().as_secs(), unix_now());
    let mut sleep = IDLE_SECONDS;
    if let Some(armed) = &armed {
        let due = monitor(wick).due(armed, now, unix);
        for check in &due {
            let answer = machine.look(&native::WAY, &native::probe_look(check, armed.wait_seconds, armed.https_page_bytes()));
            let sample = native::sample(check, &answer, &health_checks::utc_now());
            let turned = monitor(wick).record(armed, check, sample, unix_now());
            if let Some(turned) = turned {
                let word = health_checks::verdict_word(turned.verdict);
                talk(&wick.journal, &format!("health check {}: {word} ({})", turned.check, turned.says));
            }
        }
        if !due.is_empty() {
            let state = monitor(wick).state(armed, &health_checks::utc_now());
            let text = serde_json::to_string_pretty(&state).unwrap_or_default() + "\n";
            if let Err(why) = crate::lifecycle::outside_a_plan(
                &*machine,
                crate::lifecycle::OutsideAPlan::HealthResults,
                &native::WAY,
                &Command::write_file(STATE, text),
            ) {
                talk(&wick.journal, &format!("the health results could not be written: {why}"));
            }
        }
        sleep = monitor(wick).sleep_for(wick.now().as_secs(), armed.every_seconds);
    }
    let rules = armed.as_ref().map(health_checks::Armed::rules).unwrap_or_default();
    if monitor(wick).sample_due(now) {
        sample(wick, &rules, now, unix);
    }
    sleep = sleep.min(monitor(wick).sample_sleep(wick.now().as_secs()));
    let news = monitor(wick).take_news();
    let mut why = None;
    for line in &news {
        talk(&wick.journal, &news_line(line));
        if let (News::Started(event), None) = (line, &why) {
            why = Some(format!("the monitor saw {} of {}", event.kind.with_article(), event.what));
        }
    }
    let auto_check = why.filter(|_| monitor(wick).auto_check_due(now));
    Round { sleep, auto_check }
}

/// Read the watched numbers: look at each job that measures one (outside
/// the lifecycle), take its numbers from that look, and count them.
fn sample(wick: &Wick, rules: &drops::Rules, now: u64, unix: u64) {
    for job in drops::watched_jobs() {
        wick.look_first(job);
        let metrics = wick.life().concept(job).map(|c| c.metrics()).unwrap_or_default();
        monitor(wick).record_numbers(rules, now, unix, job, &metrics);
    }
}

/// The journal's line for a drop that started or ended.
fn news_line(news: &News) -> String {
    let time = |at: u64| wick_router::journal::utc_timestamp(std::time::UNIX_EPOCH + Duration::from_secs(at));
    match news {
        News::Started(e) => format!("health monitor: {} of {} started at {}: {}", e.kind.word(), e.what, time(e.started), e.says),
        News::Ended(e) => format!(
            "health monitor: {} of {} ended at {}, after {}",
            e.kind.word(),
            e.what,
            time(e.ended.unwrap_or(e.started)),
            drops::duration_words(e.lasted(e.started))
        ),
    }
}

/// One line of the health tick for the journal, written as talk: a check
/// that turned, a drop that started or ended, a results file that could
/// not be written. None of them is a change or a login, so while the
/// journal is full they are counted, not written, and cannot take the
/// room kept for those (journal.rs, "When the journal is full").
fn talk(journal: &Journal, what: &str) {
    let _ = journal.note_as(Kind::Talk, NO_PLAN, what);
}

fn monitor(wick: &Wick) -> MutexGuard<'_, Monitor> {
    wick.health.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A fresh monitor for the server to hold.
pub fn new_monitor() -> Mutex<Monitor> {
    Mutex::new(Monitor::new())
}

/// `--dev` only, and never in the board's build: a made-up bad stretch, so
/// the timeline, the pictures and the auto check can be seen on the
/// simulated machine, whose recordings never change. Two hours of readings
/// of a made-up check (`simulated-router`) and of the uplink's numbers go
/// through the monitor's real rules: an outage 40 minutes ago, a slowdown
/// 25 minutes ago, a signal and link rate drop 15 minutes ago. Every name
/// and word says "simulated".
#[cfg(any(feature = "simulated", not(target_env = "musl")))]
pub fn pretend_bad_stretch(wick: &Wick) {
    use wick_core::metric::Reading;
    use wick_core::Metric;
    let Ok(check) = health_checks::parse_check("simulated-router ping 192.168.8.1") else { return };
    let settings = health_checks::Settings { checks: vec![check], ..health_checks::Settings::default() };
    let armed = health_checks::Armed::from_settings(&settings);
    let rules = armed.rules();
    let end = unix_now();
    let start = end - 2 * 3_600;
    let mut monitor = monitor(wick);
    for at in (start..end).step_by(10) {
        let ago = end - at;
        let ms = match ago {
            2_400..=2_430 => None,
            1_140..=1_500 => Some(400 + ago % 7),
            _ => Some(12 + ago % 5),
        };
        for due in monitor.due(&armed, at, at) {
            let says = ms.map_or("simulated: no answer".to_string(), |ms| format!("simulated: {ms} ms"));
            monitor.record(&armed, &due, health_checks::Sample { at: String::new(), passed: ms.is_some(), ms, says }, at);
        }
        if ago.is_multiple_of(60) {
            let (dbm, rate) = if (540..=900).contains(&ago) { (-80, 54_000_000) } else { (-63, 270_000_000) };
            let numbers = [
                Metric::new("uplink_signal", "Signal from the network (simulated)", "RSSI", Reading::Dbm(dbm)),
                Metric::new("uplink_rate", "Link rate from the network (simulated)", "rx bitrate", Reading::BitsPerSecond(rate)),
            ];
            monitor.record_numbers(&rules, 0, at, drops::WATCHED[0].job, &numbers);
        }
    }
}

/// The monitor's histories: the state view's table.
pub static HISTORIES: Table = Table {
    id: "monitor-histories",
    plain: "How the network has been, kept",
    expert: "health histories (ring buffers)",
    row: "one history: a check's answer times, or a watched number",
    columns: &[
        Column { key: "what", plain: "History of", expert: "series", shown: Shown::Open },
        Column { key: "readings", plain: "Readings kept", expert: "samples", shown: Shown::Open },
    ],
    held: Held::Memory,
    cap: Cap::Parameter(&drops::DAY_HOURS),
    steps: &[Touch { at: At::Tick, writes: true, function: "round" }],
    source: file!(),
};

/// The monitor's histories, counted under its own lock, with at most
/// `rows` rows.
pub fn histories_state(monitor: &Monitor, rows: usize) -> (Counted, Vec<Row>) {
    let mut kept: Vec<(String, usize)> = Vec::new();
    for (name, times) in monitor.answer_times() {
        kept.push((format!("{name}, every answer time"), times.detail.samples().count()));
        kept.push((format!("{name}, each step's p99"), times.day.samples().count()));
    }
    for number in monitor.numbers() {
        kept.push((format!("{} ({})", number.plain, number.job), number.history.samples().count()));
    }
    let readings: usize = kept.iter().map(|(_, n)| n).sum();
    let mut counted = Counted::new(&HISTORIES, kept.len(), readings * std::mem::size_of::<wick_core::history::Sample>());
    counted.fullest = Some(monitor.bytes_at_fullest());
    counted.cap_in_use = i64::try_from(monitor.rules().get(&drops::DAY_HOURS)).ok();
    let shown = kept.into_iter().take(rows).map(|(what, n)| Row::new().cell("what", what).cell("readings", n.to_string()));
    (counted, shown.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The door lane's ask (b1-door, "Needs from others"): a line the
    /// health tick writes is talk, so a flood of turned checks or drops
    /// never takes the room the journal keeps for logins and changes.
    #[test]
    fn every_line_the_health_tick_writes_is_talk() {
        let folder = std::env::temp_dir().join(format!("wickd-health-talk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let journal = Journal::in_file(folder.join("journal.log"), 4096, 1).keeping_files_for(30);
        for _ in 0..200 {
            let _ = journal.note_as(Kind::Talk, NO_PLAN, "the agent \"desk\" called look (system): fine");
        }
        talk(&journal, "health check internet: down (no answer)");
        let everything: String = journal.files().iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect();
        assert!(!everything.contains("health check internet"), "a health line goes to the talk share, not into the chained files");
        let talk_share = std::fs::read_to_string(folder.join("journal.log.talk")).unwrap_or_default();
        assert!(talk_share.contains("health check internet"), "and it is written there (RUN-13): {talk_share}");
        let code = SOURCE_TEXT.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(!code.contains("wick.note("), "every journal line of the health tick goes through talk()");
        let _ = std::fs::remove_dir_all(&folder);
    }

    const SOURCE_TEXT: &str = include_str!("health.rs");
}
