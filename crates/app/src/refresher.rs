//! The refresher: keeps the router's cache (store/remote.rs) filled. Every
//! half second it sends what waits in the outbox; every two seconds it asks
//! the router each route the places are filled from. When an answer
//! differs from the one held, the window reads its state again (`reload`),
//! so a page shows the router as it is now.
//!
//! Which router: the preferences' `router.address`; in a browser with none,
//! the router that served the page (wickd serves the app under `/app/`).
//! None at all: nothing is asked, and the pages show the demo.
//!
//! How a request travels is the target's: a browser fetches (the session
//! cookie goes with it, so the router knows its owner); the desktop opens
//! a connection itself (`native`), plain on the machine's own loopback, and
//! TLS (rustls) to any other address, pinned to the router's certificate.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{App, BackgroundExecutor, Global};
use serde_json::{Value, json};
use skeleton_core::Preferences;

use crate::state;
use crate::store::RouterCache;
use crate::store::remote::{Ask, lock};

/// How often the outbox is looked at.
const TICK: Duration = Duration::from_millis(500);

/// How many ticks between two readings: two seconds.
const TICKS_PER_READING: u32 = 4;

/// The router's cache, held by the app: the one place its state is.
pub struct Router(pub Arc<Mutex<RouterCache>>);

impl Global for Router {}

/// One round's work, taken from the cache: where, what to send, and
/// whether to read.
struct Round {
    address: String,
    /// The router's certificate's SHA-256 (the desktop's TLS checks it).
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    pins: Option<String>,
    asks: Vec<Ask>,
    read: bool,
}

/// What one round brought back.
#[derive(Default)]
struct Brought {
    answers: Vec<(String, Value)>,
    said: Option<String>,
    trouble: Option<String>,
}

/// Start the refresher, once, as the app starts.
pub fn start(cx: &mut App) {
    let cache = Arc::new(Mutex::new(RouterCache { offset: utc_offset(), ..RouterCache::default() }));
    cx.set_global(Router(cache.clone()));
    let executor = cx.background_executor().clone();
    cx.spawn(async move |cx| {
        let mut tick = 0u32;
        loop {
            cx.background_executor().timer(TICK).await;
            let read = tick % TICKS_PER_READING == 0;
            tick = tick.wrapping_add(1);
            let Some(round) = cx.update(|cx| take_round(cx, &cache, read)) else { continue };
            let brought = send(&executor, round).await;
            let changed = keep(&cache, brought);
            if changed {
                let _ = cx.update(|cx| {
                    if let Err(problem) = crate::reload(cx) {
                        crate::report(&format!("the router's answer is not shown: {problem}"));
                    }
                });
            }
        }
    })
    .detach();
}

/// How many minutes this machine's clock is ahead of UTC: the browser's
/// own (`Date`, which counts the other way, minutes behind).
#[cfg(target_family = "wasm")]
fn utc_offset() -> i32 {
    -(js_sys::Date::new_0().get_timezone_offset() as i32)
}

/// On the desktop, as `date +%z` prints it ("+0100"). Not read: 0, UTC,
/// and said (STANDARD b2).
#[cfg(not(target_family = "wasm"))]
fn utc_offset() -> i32 {
    let printed = std::process::Command::new("date").arg("+%z").output().map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string());
    match printed.as_deref().map(minutes_from_utc) {
        Ok(Some(minutes)) => minutes,
        _ => {
            crate::report("the time zone was not read, so times show in UTC");
            0
        }
    }
}

/// "+0130" is 90 minutes ahead, "-0500" 300 behind; anything else is none.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
fn minutes_from_utc(printed: &str) -> Option<i32> {
    let (sign, digits) = match printed.split_at_checked(1)? {
        ("+", digits) => (1, digits),
        ("-", digits) => (-1, digits),
        _ => return None,
    };
    if digits.len() != 4 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hours: i32 = digits[..2].parse().ok()?;
    let minutes: i32 = digits[2..].parse().ok()?;
    Some(sign * (hours * 60 + minutes))
}

/// The round to make now, or none: no router picked, or nothing to do.
fn take_round(cx: &mut App, cache: &Mutex<RouterCache>, read: bool) -> Option<Round> {
    let (address, pins) = picked(cx);
    let mut held = lock(cache);
    if held.address != address {
        // Another router: nothing the old one said holds.
        *held = RouterCache { address: address.clone(), offset: held.offset, ..RouterCache::default() };
    }
    let address = address?;
    let asks = std::mem::take(&mut held.outbox);
    (read || !asks.is_empty()).then_some(Round { address, pins, asks, read })
}

/// The router the preferences pick, and its pinned certificate.
fn picked(cx: &mut App) -> (Option<String>, Option<String>) {
    let preferences: Preferences = crate::with_own_store(cx, |store| state::read_or_new(store, state::PREFERENCES)).unwrap_or_default();
    let address = preferences.router.address.or_else(served_from);
    (address, preferences.router.fingerprint)
}

/// In a browser, the router that served the page: its origin, when the page
/// is wickd's `/app/`.
fn served_from() -> Option<String> {
    #[cfg(target_family = "wasm")]
    {
        let location = web_sys::window()?.location();
        let path = location.pathname().ok()?;
        return path.starts_with("/app/").then(|| location.origin().ok()).flatten();
    }
    #[cfg(not(target_family = "wasm"))]
    None
}

/// Send the round's asks, oldest first, then read every route.
async fn send(executor: &BackgroundExecutor, round: Round) -> Brought {
    let mut brought = Brought::default();
    for ask in &round.asks {
        match post(executor, &round, &ask.route, &ask.body).await {
            Ok(answer) => brought.said = Some(answer.get("said").and_then(Value::as_str).unwrap_or("done").to_string()),
            Err(why) => {
                brought.trouble = Some(why);
                return brought;
            }
        }
    }
    if !round.read && round.asks.is_empty() {
        return brought;
    }
    for route in RouterCache::routes() {
        match request(executor, &round, "GET", &route, None).await {
            Ok(answer) => brought.answers.push((route, answer)),
            Err(why) => {
                brought.trouble = Some(why);
                break;
            }
        }
    }
    brought
}

/// Keep what a round brought; true when what the pages show changed.
fn keep(cache: &Mutex<RouterCache>, brought: Brought) -> bool {
    let mut held = lock(cache);
    let before = (held.trouble.clone(), held.said.clone());
    let mut changed = false;
    for (route, answer) in brought.answers {
        if held.answers.get(&route) != Some(&answer) {
            if let Some(at) = answer.get("at").and_then(Value::as_str) {
                held.read_at = Some(at.to_string());
            }
            held.answers.insert(route, answer);
            changed = true;
        }
    }
    held.trouble = brought.trouble;
    if brought.said.is_some() {
        held.said = brought.said;
    }
    changed || before != (held.trouble.clone(), held.said.clone())
}

/// POST JSON to a route, its answer as JSON. A browser's ask carries the
/// session's CSRF token, read first from `/api/session`.
async fn post(executor: &BackgroundExecutor, round: &Round, route: &str, body: &Value) -> Result<Value, String> {
    let session = request(executor, round, "GET", "/api/session", None).await?;
    let mut body = body.clone();
    if let (Some(csrf), Some(fields)) = (session.get("csrf"), body.as_object_mut()) {
        fields.insert("csrf".to_string(), csrf.clone());
    }
    request(executor, round, "POST", route, Some(&body)).await
}

/// One request, by the target's own way. A refusal from the router comes
/// back as its own sentence (`{"error": ...}`).
async fn request(executor: &BackgroundExecutor, round: &Round, method: &str, route: &str, body: Option<&Value>) -> Result<Value, String> {
    let url = format!("{}{route}", round.address);
    #[cfg(target_family = "wasm")]
    let (status, text) = {
        let _ = executor;
        web::request(method, &url, body).await?
    };
    // The desktop's request blocks while it waits, so it runs on one of
    // GPUI's background threads, never the window's.
    #[cfg(not(target_family = "wasm"))]
    let (status, text) = {
        let (url, pins, method, body) = (url.clone(), round.pins.clone(), method.to_string(), body.map(Value::to_string));
        executor.spawn(async move { native::request(&method, &url, pins.as_deref(), body.as_deref()) }).await?
    };
    let answer: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "error": text.trim() }));
    match status {
        200..=299 => Ok(answer),
        _ => Err(format!("{method} {route}: {}", answer.get("error").and_then(Value::as_str).unwrap_or("the router refused"))),
    }
}

#[cfg(target_family = "wasm")]
mod web {
    use serde_json::Value;

    /// One request through the browser's fetch: the session cookie goes
    /// with it to the page's own router.
    pub async fn request(method: &str, url: &str, body: Option<&Value>) -> Result<(u16, String), String> {
        let client = reqwest::Client::new();
        let builder = match method {
            "POST" => client.post(url).header("content-type", "application/json").body(body.map(Value::to_string).unwrap_or_default()),
            _ => client.get(url),
        };
        let response = builder.fetch_credentials_same_origin().send().await.map_err(|e| format!("{url}: {e}"))?;
        let status = response.status().as_u16();
        let text = response.text().await.map_err(|e| format!("{url}: {e}"))?;
        Ok((status, text))
    }
}

#[cfg(not(target_family = "wasm"))]
pub mod native;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_zone_is_read_from_how_date_prints_it() {
        assert_eq!(minutes_from_utc("+0130"), Some(90));
        assert_eq!(minutes_from_utc("-0500"), Some(-300));
        assert_eq!(minutes_from_utc("+0000"), Some(0));
        assert_eq!(minutes_from_utc("UTC"), None);
        assert_eq!(minutes_from_utc(""), None);
    }
}
