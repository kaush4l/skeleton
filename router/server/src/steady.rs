//! Steady answers: the web server's promise to keep answering (A147).
//!
//! In plain words: wickd's pages and its agents' door (MCP) must keep
//! answering when many ask at once, when someone asks very slowly or sends
//! far too much, and when a page has a bug. This file is the outermost layer
//! around every request ([`steady`]), and it does these things:
//!
//! 1. **Too big a head.** An address longer than `header_limit_kib` is
//!    refused (414); a request with more header lines than
//!    `most_headers`, or whose first line and headers together are longer
//!    than `header_limit_kib`, is refused (431) before the guard or any page
//!    runs; one whose Content-Length is above `request_limit_kib` is refused
//!    (413) at once, without waiting for a body it may never send (the
//!    guard still counts what really arrives).
//! 2. **Too long an answer.** An answer not ready `answer_time_seconds`
//!    after its request arrived is cut with 503 ("try again"). Work already
//!    handed to a blocking thread (a change being applied) goes on; the
//!    journal says how it ended.
//! 3. **A bug.** A panic while a page or a tool answers becomes a 500
//!    answer, with the same hardening headers as every other answer; the
//!    connection, the worker and every other request go on. Each place in
//!    the code that panicked is journaled once a minute, by its file and
//!    line and what was asked (method and path), never with the panic's own
//!    message, the address's query or the body, which could hold a secret. A
//!    panic anywhere else (a connection's own task, a blocking thread, a
//!    background tick) ends only that task: the runtime catches it, and
//!    [`watch_panics`] journals it the same way.
//! 4. **How fast.** Each answer's time, from the moment its request reached
//!    this layer to the moment its answer was ready, is kept by kind (pages,
//!    API, MCP, files, logging in); a request that waits for a busy worker
//!    waits before it reaches this layer, so each worker's lateness is
//!    sampled too ([`watch_worker`]) and shown beside them. Each is kept in
//!    a bounded [`History`] of the newest
//!    `answer_times_kept`, with counts of refused (4xx) and failed (5xx)
//!    answers and of connections closed as they opened. The Status page
//!    shows the usual and the slow ones beside the monitor's cards
//!    ([`card`], drawn with the monitor's picture of a history);
//!    `GET /api/wickd` gives the same numbers as [`Metric`]s.
//! 5. **Static files** (the stylesheet, the skins, the countdown script)
//!    are cached by their version and gzipped when the browser accepts it
//!    (`assets::asset_url`, `cached`); pages stay `no-store`.
//! 6. **An answer nobody takes.** An answer is handed to the connection a
//!    piece at a time ([`Sent`]), and only as the client takes the pieces
//!    before it; one not wholly taken `answer_send_seconds` after it was
//!    ready has its connection closed and counted ([`Connection`]). So a
//!    client that stops reading holds one answer, for a bounded time, and a
//!    crowd of them cannot keep every connection. While wickd is nearly
//!    full (all but `connections_kept_free` places taken), the limit is
//!    `answer_send_crowded_seconds` instead, so a reading client does not
//!    wait out the never-reading ones; and while answers not taken hold
//!    more than `answers_held_most_mib`, the connections whose answers
//!    have stalled longest are cut (RUN-16) and the page is made; beyond
//!    twice the limit the oldest untaken are cut however lately they
//!    moved, and a page is refused (503) only if that is not enough.
//!    An answer is held as pieces that own their bytes, so a stalled one
//!    holds what is left of it, counted (RUN-12).
//! 7. **A body never read.** A request that sent a body the guard did not
//!    read to its end (refused before it, or a chunked body that never
//!    ends) has its connection shut `disconnect_timeout_seconds` after its
//!    answer was handed over (`Connection: close`, then [`Sent`] shuts it):
//!    the web server would otherwise wait for the rest of that body for
//!    good, and eight such one-line requests filled every place (BB-13).
//!
//! The other limits (connections at once and per address, keep-alive, the
//! time to send a request's head and body, the largest body, agent calls
//! per minute, threads for slow work, the time to finish when stopping)
//! are set on the server in `main.rs` (`web_server`) and checked by the
//! guard (`guard.rs`); every one is a named parameter in `config.rs`.
//!
//! Expert terms: middleware (a layer around the request handlers); a write
//! (send) timeout against slow readers, the other half of Slowloris; 431
//! Request Header Fields Too Large (RFC 6585); 503 Service Unavailable with
//! Retry-After; unwinding and `catch_unwind` (a panic travels up the stack,
//! dropping what it passes, until something catches it); a panic hook;
//! server-side latency (time to the response head: the network's own time
//! is not in it); nearest-rank percentiles (`wick_core::history`, the one
//! percentile path).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::pin::Pin;
use std::rc::{Rc, Weak};
#[cfg(target_has_atomic = "64")]
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use actix_web::body::{BodySize, EitherBody, MessageBody};
use actix_web::dev::{Extensions, ServiceRequest, ServiceResponse};
use actix_web::http::header::{self, HeaderValue};
use actix_web::http::{Method, StatusCode};
use actix_web::middleware::Next;
use actix_web::{web, Error, HttpMessage, HttpResponse, ResponseError};
use wick_core::state::{At, Cap, Column, Counted, Held, Row as StateRow, Shown, Table, Touch};
use wick_core::{Action, ColumnName, History, Metric, Node, Reading, Status, Summary, Tuning};
use wick_router::journal::{Journal, NO_PLAN};
use wick_router::machine::bytes_from_kib;

use crate::config::{
    ANSWERS_HELD_MOST, ANSWER_SEND_CROWDED, ANSWER_TIME, ANSWER_TIMES_KEPT, CONNECTIONS_KEPT_FREE, DISCONNECT_TIMEOUT, HEADER_LIMIT,
    MOST_CONNECTIONS, MOST_HEADERS, REQUEST_LIMIT,
};
use crate::refused::Asker;

/// How often each worker's lateness is sampled: once a second costs one
/// wakeup a second, and a crowd that keeps the worker busy keeps it late
/// for far longer than that.
const WAIT_SAMPLE_EVERY: Duration = Duration::from_secs(1);

/// The longest piece of a path written into the journal.
const LONGEST_PATH_SHOWN: usize = 80;

/// How long a 503 asks the browser or agent to wait before trying again.
const TRY_AGAIN_SECONDS: &str = "5";

/// The kinds of answer wickd times apart: a page drawn from the jobs is
/// slower than a stylesheet, so one number for both would hide both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The HTML pages (every path not named below).
    Pages,
    /// The JSON API for scripts (`/api/...`).
    Api,
    /// The agents' endpoint (`/mcp`).
    Mcp,
    /// The stylesheet and the countdown script, the same for everyone.
    Files,
    /// Logging in and out (a password hash is slow on purpose).
    Login,
}

/// A 64-bit counter where the processor has no 64-bit atomics (MIPS32,
/// the MT7621 and MT7628 routers): the same two calls as `AtomicU64`,
/// behind a lock. A count is never lost; it is only a little slower.
#[cfg(not(target_has_atomic = "64"))]
#[derive(Default)]
struct AtomicU64(Mutex<u64>);

#[cfg(not(target_has_atomic = "64"))]
impl AtomicU64 {
    const fn new(value: u64) -> AtomicU64 {
        AtomicU64(Mutex::new(value))
    }

    /// Adds `more` and gives the count before, as `AtomicU64::fetch_add`.
    fn fetch_add(&self, more: u64, _: Ordering) -> u64 {
        let mut count = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = *count;
        *count = before.wrapping_add(more);
        before
    }

    fn load(&self, _: Ordering) -> u64 {
        *self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Every kind, in the order the card lists them.
pub const KINDS: [Kind; 5] = [Kind::Pages, Kind::Api, Kind::Mcp, Kind::Files, Kind::Login];

impl Kind {
    /// The kind of a request, by its path.
    pub fn of(path: &str) -> Kind {
        match path {
            "/mcp" => Kind::Mcp,
            "/login" | "/logout" => Kind::Login,
            "/style.css" | "/dash.css" | "/keep.js" | "/live.js" => Kind::Files,
            _ if path.starts_with("/skins/") => Kind::Files,
            _ if path.starts_with("/api/") => Kind::Api,
            _ => Kind::Pages,
        }
    }

    fn index(self) -> usize {
        match self {
            Kind::Pages => 0,
            Kind::Api => 1,
            Kind::Mcp => 2,
            Kind::Files => 3,
            Kind::Login => 4,
        }
    }

    /// A stable key, in metric ids (`answer_p99_pages`).
    pub fn key(self) -> &'static str {
        match self {
            Kind::Pages => "pages",
            Kind::Api => "api",
            Kind::Mcp => "mcp",
            Kind::Files => "files",
            Kind::Login => "login",
        }
    }

    /// Its name for people.
    pub fn plain(self) -> &'static str {
        match self {
            Kind::Pages => "Pages",
            Kind::Api => "API (scripts)",
            Kind::Mcp => "MCP (agents)",
            Kind::Files => "Style and script files",
            Kind::Login => "Logging in",
        }
    }
}

/// One kind's counts since wickd started.
#[derive(Default)]
struct Counts {
    answered: AtomicU64,
    /// 4xx: refused (not logged in, not found, too many, too big).
    refused: AtomicU64,
    /// 5xx: wickd could not answer (a bug, too slow, an internal error).
    failed: AtomicU64,
}

/// The web server's limits on one request, and what it remembers about its
/// own answers. One for the whole server, shared by every worker.
pub struct Steady {
    /// Most header lines in a request (`most_headers`).
    pub most_headers: usize,
    /// Most bytes in a request's first line and headers (`header_limit_kib`).
    pub head_most: usize,
    /// Longest time for one answer (`answer_time_seconds`).
    pub answer_time: Duration,
    /// The largest body (`request_limit_kib`): a request that says in its
    /// head it is larger is refused at once (413), without waiting for a
    /// body it may never send.
    pub body_most: usize,
    /// How long an answer may wait to be taken (`answer_send_seconds`).
    pub answer_send: Duration,
    /// How long after an answer a connection whose request body was not
    /// read is shut (`disconnect_timeout_seconds`): time for the answer to
    /// leave (BB-13).
    pub goodbye: Duration,
    /// The send limit while wickd is nearly full (`answer_send_crowded_seconds`).
    pub answer_send_crowded: Duration,
    /// Nearly full: this many connections open (`most_connections` less
    /// `connections_kept_free`; one worker's, so it holds early, never late).
    pub crowded_at: usize,
    /// Connections open now, across workers.
    open: AtomicUsize,
    /// Bytes of answers ready and not yet handed to their connections.
    held: Arc<AtomicUsize>,
    /// Above this, a new page is refused 503 before it is made
    /// (`answers_held_most_mib`).
    pub held_most: usize,
    /// How many answer times each kind keeps (`answer_times_kept`).
    pub kept: usize,
    /// Each kind's newest answer times, in microseconds.
    times: Mutex<Vec<History>>,
    counts: [Counts; 5],
    /// Connections closed as they opened (an address with too many, or one
    /// that may not connect at all).
    closed_at_once: AtomicU64,
    /// Answers cut at `answer_time`.
    cut: AtomicU64,
    /// Panics caught, in requests and outside them.
    panics: AtomicU64,
    /// Connections closed because an answer was not taken in time.
    not_taken: AtomicU64,
    /// How often a worker's lateness is sampled ([`watch_worker`]).
    pub wait_every: Duration,
    /// How late each worker turned to its work, newest first, in
    /// microseconds: a request arriving then waited that long before this
    /// layer saw it, a wait its answer time does not hold (RUN-6).
    waits: Mutex<History>,
    /// Each place that panicked, and the minute it was last journaled.
    journaled: Mutex<HashMap<String, u64>>,
}

/// The most panic places remembered for "once a minute" (a bound on memory:
/// past it the list starts again, which at worst journals one more line).
const PLACES_REMEMBERED: usize = 64;

impl Steady {
    /// The limits from wickd's parameters, with nothing answered yet.
    pub fn new(tuning: &Tuning) -> Steady {
        let kept = usize::try_from(tuning.get(&ANSWER_TIMES_KEPT)).unwrap_or(1);
        Steady {
            most_headers: usize::try_from(tuning.get(&MOST_HEADERS)).unwrap_or(usize::MAX),
            head_most: bytes_from_kib(tuning.get(&HEADER_LIMIT)),
            answer_time: Duration::from_secs(tuning.get(&ANSWER_TIME).unsigned_abs()),
            body_most: bytes_from_kib(tuning.get(&REQUEST_LIMIT)),
            answer_send: Duration::from_secs(tuning.get(&crate::config::ANSWER_SEND).unsigned_abs()),
            goodbye: Duration::from_secs(tuning.get(&DISCONNECT_TIMEOUT).unsigned_abs()),
            answer_send_crowded: Duration::from_secs(tuning.get(&ANSWER_SEND_CROWDED).unsigned_abs()),
            crowded_at: usize::try_from(tuning.get(&MOST_CONNECTIONS).saturating_sub(tuning.get(&CONNECTIONS_KEPT_FREE)))
                .unwrap_or(1)
                .max(1),
            open: AtomicUsize::new(0),
            held: Arc::new(AtomicUsize::new(0)),
            held_most: bytes_from_kib(tuning.get(&ANSWERS_HELD_MOST).saturating_mul(1024)),
            kept,
            times: Mutex::new(KINDS.iter().map(|_| History::new(kept)).collect()),
            counts: Default::default(),
            closed_at_once: AtomicU64::new(0),
            cut: AtomicU64::new(0),
            panics: AtomicU64::new(0),
            not_taken: AtomicU64::new(0),
            wait_every: WAIT_SAMPLE_EVERY,
            waits: Mutex::new(History::new(kept)),
            journaled: Mutex::new(HashMap::new()),
        }
    }

    /// Why this request's head is refused, if it is: too many header lines,
    /// a first line and headers too long, or a body it says is too large.
    fn head_problem(&self, req: &ServiceRequest) -> Option<Refused> {
        let headers = req.headers();
        if headers.len() > self.most_headers {
            return Some(Refused::HeadTooBig);
        }
        let says = headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
        // The DD-WRT import takes a whole settings file (K-27); who may send
        // that much is the guard's to say, after it knows who asks.
        let importing = req.method() == Method::POST && req.path() == crate::gate::IMPORT_PATH;
        let most = if importing { self.body_most.max(crate::gate::IMPORT_MOST) } else { self.body_most };
        if says.is_some_and(|length| length > u64::try_from(most).unwrap_or(u64::MAX)) {
            return Some(if importing { Refused::ImportTooBig } else { Refused::BodyTooBig });
        }
        // "METHOD /path?query HTTP/1.1\r\n", then "name: value\r\n" each.
        let first_line = req.method().as_str().len() + req.uri().path_and_query().map_or(1, |p| p.as_str().len()) + 12;
        if first_line > self.head_most {
            return Some(Refused::AddressTooLong);
        }
        let size = headers.iter().fold(first_line, |sum, (name, value)| sum + name.as_str().len() + value.len() + 4);
        (size > self.head_most).then_some(Refused::HeadTooBig)
    }

    /// Keep one answer's time and count its status.
    pub fn record(&self, kind: Kind, took: Duration, status: StatusCode, at: u64) {
        let micros = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
        if let Some(history) = lock(&self.times).get_mut(kind.index()) {
            history.push(at, Some(micros));
        }
        let counts = &self.counts[kind.index()];
        counts.answered.fetch_add(1, Ordering::Relaxed);
        if status.is_client_error() {
            counts.refused.fetch_add(1, Ordering::Relaxed);
        } else if status.is_server_error() {
            counts.failed.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A connection was closed as it opened (`guard::Slots`).
    pub fn closed_at_once(&self) {
        self.closed_at_once.fetch_add(1, Ordering::Relaxed);
    }

    /// How this kind's kept answers went, in microseconds.
    pub fn summary(&self, kind: Kind) -> Summary {
        lock(&self.times).get(kind.index()).map(|h| h.summary(0)).unwrap_or_default()
    }

    /// A copy of one kind's kept answer times (microseconds), for its picture.
    pub fn history(&self, kind: Kind) -> History {
        lock(&self.times).get(kind.index()).cloned().unwrap_or_else(|| History::new(1))
    }

    /// (answered, refused 4xx, failed 5xx) for one kind since start.
    pub fn counts(&self, kind: Kind) -> (u64, u64, u64) {
        let c = &self.counts[kind.index()];
        (c.answered.load(Ordering::Relaxed), c.refused.load(Ordering::Relaxed), c.failed.load(Ordering::Relaxed))
    }

    /// (connections closed as they opened, answers cut for time, panics).
    pub fn troubles(&self) -> (u64, u64, u64) {
        (self.closed_at_once.load(Ordering::Relaxed), self.cut.load(Ordering::Relaxed), self.panics.load(Ordering::Relaxed))
    }

    /// How late the workers turned to their work (microseconds).
    pub fn waits(&self) -> Summary {
        lock(&self.waits).summary(0)
    }

    /// Connections closed because an answer was not taken in time.
    /// Nearly full: all but `connections_kept_free` of `most_connections`
    /// are open (RUN-12), or untaken answers hold more than
    /// `answers_held_most_mib` (RUN-16), so an answer not taken gets the
    /// shorter limit.
    pub fn is_crowded(&self) -> bool {
        self.open.load(Ordering::Relaxed) >= self.crowded_at || self.held_bytes() > self.held_most
    }

    /// Bytes of answers ready and not yet handed to their connections.
    pub fn held_bytes(&self) -> usize {
        self.held.load(Ordering::Relaxed)
    }

    pub fn not_taken(&self) -> u64 {
        self.not_taken.load(Ordering::Relaxed)
    }

    /// Write `line` unless a line for `place` was written this minute.
    /// Returns whether it was written. Blocking (it writes the journal).
    fn journal_once(&self, journal: &Journal, place: &str, line: &str) -> bool {
        let minute = unix_seconds() / 60;
        {
            let mut journaled = lock(&self.journaled);
            if journaled.get(place) == Some(&minute) {
                return false;
            }
            if journaled.len() >= PLACES_REMEMBERED {
                journaled.clear();
            }
            journaled.insert(place.to_string(), minute);
        }
        let _ = journal.note(NO_PLAN, line);
        true
    }

    /// The numbers as metrics: each kind's p50, p95 and p99 (in
    /// microseconds, so an answer under 1 ms reads as it was, RUN-6), and
    /// the counts.
    pub fn metrics(&self) -> Vec<Metric> {
        let mut metrics = Vec::new();
        for kind in KINDS {
            let s = self.summary(kind);
            for (which, value, words) in [("p50", s.p50, "usual"), ("p95", s.p95, "slow (1 in 20)"), ("p99", s.p99, "slowest (1 in 100)")] {
                let reading = match value {
                    Some(micros) => Reading::Microseconds(micros),
                    None => Reading::Unknown("no answers of this kind yet".into()),
                };
                metrics.push(Metric::new(
                    &format!("answer_{which}_{}", kind.key()),
                    &format!("{}: {words} answer time", kind.plain()),
                    &format!("{which} server-side latency, {}", kind.key()),
                    reading,
                ));
            }
        }
        let waits = self.waits();
        for (which, value, words) in
            [("p50", waits.p50, "usual"), ("p95", waits.p95, "long (1 in 20)"), ("p99", waits.p99, "longest (1 in 100)")]
        {
            let reading = match value {
                Some(micros) => Reading::Microseconds(micros),
                None => Reading::Unknown("not sampled yet".into()),
            };
            metrics.push(Metric::new(
                &format!("answer_wait_{which}"),
                &format!("Waiting before wickd turns to a request: {words}"),
                &format!("{which} event-loop lag (worker scheduling delay)"),
                reading,
            ));
        }
        let total = |pick: fn((u64, u64, u64)) -> u64| KINDS.iter().map(|k| pick(self.counts(*k))).sum::<u64>();
        let (closed, cut, panics) = self.troubles();
        metrics.push(Metric::new("answers", "Answers since wickd started", "HTTP responses", Reading::Count(total(|c| c.0))));
        metrics.push(Metric::new("answers_refused", "Answers that refused", "4xx responses", Reading::Count(total(|c| c.1))));
        metrics.push(Metric::new("answers_failed", "Answers that failed", "5xx responses", Reading::Count(total(|c| c.2))));
        metrics.push(Metric::new(
            "connections_closed_at_once",
            "Connections closed as they opened",
            "connections refused (per-address slots, peer filter)",
            Reading::Count(closed),
        ));
        metrics.push(Metric::new("answers_cut", "Answers cut for taking too long", "503 at answer_time_seconds", Reading::Count(cut)));
        metrics.push(Metric::new(
            "answers_not_taken",
            "Connections closed because their answer was not taken in time",
            "write timeout (answer_send_seconds)",
            Reading::Count(self.not_taken()),
        ));
        metrics.push(Metric::new("panics_caught", "Bugs caught without stopping wickd", "panics caught (unwound)", Reading::Count(panics)));
        let held = u64::try_from(self.held_bytes()).unwrap_or(u64::MAX);
        metrics.push(Metric::new("answers_held", "Answers ready and not yet taken", "unsent response bytes", Reading::Bytes(held)));
        let open = u64::try_from(self.open.load(Ordering::Relaxed)).unwrap_or(u64::MAX);
        metrics.push(Metric::new("connections_open", "Connections open now", "open connections", Reading::Count(open)));
        metrics
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn unix_seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Why this layer answered itself instead of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refused {
    AddressTooLong,
    HeadTooBig,
    BodyTooBig,
    /// A DD-WRT import longer than the importer reads (BB-15).
    ImportTooBig,
    /// Answers not taken hold more than `answers_held_most_mib` (RUN-12).
    TooBusy,
    TooSlow,
    Bug,
}

impl Refused {
    fn says(self) -> &'static str {
        match self {
            Refused::AddressTooLong => "This request's address is longer than wickd reads (header_limit_kib). Nothing was done.",
            Refused::HeadTooBig => "This request has too many header lines, or they are too long, for wickd (most_headers, header_limit_kib). Nothing was done.",
            Refused::BodyTooBig => "This request says it is larger than wickd reads (request_limit_kib). Nothing was done.",
            Refused::ImportTooBig => crate::gate::IMPORT_TOO_BIG_SAYS,
            Refused::TooBusy => "wickd holds many answers that their clients have not taken yet (answers_held_most_mib), so it makes no new page now. Nothing was done; try again in a moment.",
            Refused::TooSlow => "wickd did not finish this answer in time (answer_time_seconds). Work it had started, such as a change being applied, goes on; the journal and the page say how it ended. Try again in a moment.",
            Refused::Bug => "wickd hit a bug while answering this. The journal says where; other pages keep working.",
        }
    }

    /// The title a person's page has.
    fn title(self) -> &'static str {
        match self {
            Refused::TooSlow | Refused::TooBusy => "Try again in a moment",
            Refused::Bug => "A bug in wickd",
            _ => "Refused",
        }
    }

    fn status(self) -> StatusCode {
        match self {
            Refused::AddressTooLong => StatusCode::URI_TOO_LONG,
            Refused::HeadTooBig => StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE,
            Refused::BodyTooBig | Refused::ImportTooBig => StatusCode::PAYLOAD_TOO_LARGE,
            Refused::TooSlow | Refused::TooBusy => StatusCode::SERVICE_UNAVAILABLE,
            Refused::Bug => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The answer in the asker's shape (A174): a page for a person, `{"error"}`
    /// under `/api/`, JSON-RPC at `/mcp`; with every hardening header
    /// (`guard::harden`), as every other answer has.
    fn answer_to(self, asker: Asker) -> HttpResponse {
        let mut response = match asker {
            Asker::Person => crate::refused::bare_message(self.status(), self.title(), self.says()),
            other => crate::refused::plain_for(other, self.status(), self.says()),
        };
        if matches!(self, Refused::TooSlow | Refused::TooBusy) {
            response.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static(TRY_AGAIN_SECONDS));
        }
        crate::guard::harden(response.headers_mut());
        response
    }
}

/// A refusal made after the request went on to its page (too slow, a bug):
/// the server sends it as an error's answer, so it carries who asked.
#[derive(Debug)]
struct RefusedTo {
    refused: Refused,
    asker: Asker,
}

impl std::fmt::Display for RefusedTo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.refused.says())
    }
}

impl ResponseError for RefusedTo {
    fn status_code(&self) -> StatusCode {
        self.refused.status()
    }

    fn error_response(&self) -> HttpResponse {
        self.refused.answer_to(self.asker)
    }
}

/// How a request's answer ended, seen from this layer.
enum Ended<T> {
    Answered(Result<T, Error>),
    TooSlow,
    /// A panic, and where it happened ([`catch`]).
    Panicked(String),
}

thread_local! {
    /// This thread is inside [`answer_within`]'s poll of a request: a panic
    /// here is caught and journaled by the request's own layer.
    static IN_REQUEST: Cell<bool> = const { Cell::new(false) };
    /// Where the newest panic on this thread happened (set by the hook).
    static LAST_PLACE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Marks this thread as polling a request until dropped (also when a panic
/// unwinds through it).
struct InRequest;

impl InRequest {
    fn enter() -> InRequest {
        let _ = IN_REQUEST.try_with(|inside| inside.set(true));
        InRequest
    }
}

impl Drop for InRequest {
    fn drop(&mut self) {
        let _ = IN_REQUEST.try_with(|inside| inside.set(false));
    }
}

/// Run `work`, catching a panic: `Err` holds the place it happened
/// (`file:line`, when [`watch_panics`] installed the hook), never the
/// panic's message. Used for each poll of a request here, and for each
/// request of the root helper (`helper.rs`).
pub fn catch<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    let _inside = InRequest::enter();
    catch_unwind(AssertUnwindSafe(work))
        .map_err(|_payload| LAST_PLACE.try_with(|p| p.borrow_mut().take()).ok().flatten().unwrap_or_else(|| "an unknown place".into()))
}

/// Run the rest of the request within `limit`, catching a panic.
async fn answer_within<T>(limit: Duration, call: impl Future<Output = Result<T, Error>>) -> Ended<T> {
    let mut timed = std::pin::pin!(actix_web::rt::time::timeout(limit, call));
    std::future::poll_fn(move |cx| match catch(|| timed.as_mut().poll(cx)) {
        Ok(Poll::Pending) => Poll::Pending,
        Ok(Poll::Ready(Ok(answered))) => Poll::Ready(Ended::Answered(answered)),
        Ok(Poll::Ready(Err(_elapsed))) => Poll::Ready(Ended::TooSlow),
        Err(place) => Poll::Ready(Ended::Panicked(place)),
    })
    .await
}

/// A path as the journal may show it: letters, digits and `/ . _ -` only,
/// at most [`LONGEST_PATH_SHOWN`] of them (no query: it is never shown).
fn path_shown(path: &str) -> String {
    path.chars().take(LONGEST_PATH_SHOWN).map(|c| if c.is_ascii_alphanumeric() || "/._-".contains(c) { c } else { '?' }).collect()
}

/// The middleware, outermost around every route (`main.rs`'s `app`): the
/// head's limits, the answer's time limit, a panic caught, the time kept.
pub async fn steady(
    mut req: ServiceRequest,
    next: Next<impl MessageBody + 'static>,
) -> Result<ServiceResponse<Sent<EitherBody<impl MessageBody>>>, Error> {
    let arrived = Instant::now();
    let Some(steady) = req.app_data::<web::Data<Steady>>().cloned() else {
        let answer = next.call(req).await.map(ServiceResponse::map_into_left_body);
        return answer.map(|response| response.map_body(|_, body| Sent::new(body, None, Duration::ZERO)));
    };
    let journal = req.app_data::<web::Data<Journal>>().map(|j| Journal::clone(j));
    let kind = Kind::of(req.path());
    let method = req.method().clone();
    // HEAD is GET without the body (RFC 9110 9.3.2): routed as GET, and the
    // server, which read the request as HEAD, sends GET's head only.
    if method == Method::HEAD {
        req.head_mut().method = Method::GET;
    }
    // wickd takes no upgrade (RFC 9110 7.8 lets it ignore the header), but
    // the HTTP reader gives such a request the connection's rest as its
    // body, which never ends: it has none.
    if req.headers().contains_key(header::UPGRADE) {
        req.set_payload(actix_web::dev::Payload::None);
    }
    let asset = (kind == Kind::Files).then(|| AssetAsk::of(&req));
    // A request has begun: nothing more is read from its connection until it
    // is answered and the answer taken, but its body (RUN-21).
    let pace = req.conn_data::<Rc<Connection>>().map(|connection| Rc::clone(&connection.pace));
    if let Some(pace) = &pace {
        pace.request_started();
    }
    let asker = Asker::of(req.path());
    let sends_a_body = sends_a_body(req.headers());
    // Answers not taken hold too much: make no new page until they are
    // taken or cut (RUN-12). Static files are small and refusals need them.
    let too_busy = (kind != Kind::Files).then(|| over_the_held_limit(&steady)).flatten();
    let answer = match steady.head_problem(&req).or(too_busy) {
        // Refused before anything else ran: an ordinary answer.
        Some(refused) => Ok(req.into_response(refused.answer_to(asker)).map_into_right_body()),
        None => {
            let asked = format!("{method} {}", path_shown(req.path()));
            // The request is the rest of the chain's now: what this layer
            // answers after it is an error, which the server sends as the
            // error's own response (`RefusedTo::error_response`).
            match answer_within(steady.answer_time, next.call(req)).await {
                Ended::Answered(answer) => answer.map(ServiceResponse::map_into_left_body),
                Ended::TooSlow => {
                    steady.cut.fetch_add(1, Ordering::Relaxed);
                    Err(RefusedTo { refused: Refused::TooSlow, asker }.into())
                }
                Ended::Panicked(place) => {
                    steady.panics.fetch_add(1, Ordering::Relaxed);
                    let line = format!("a bug: answering {asked} ({}) panicked at {place}; it was answered 500 and wickd went on (more there this minute are only counted)", kind.key());
                    if let Some(journal) = journal {
                        let shared = steady.clone();
                        let _ = web::block(move || shared.journal_once(&journal, &place, &line)).await;
                    }
                    Err(RefusedTo { refused: Refused::Bug, asker }.into())
                }
            }
        }
    };
    let mut answer = match (answer, asset) {
        (Ok(response), Some(asked)) if response.status() == StatusCode::OK => Ok(cached(response, asked)),
        (answer, _) => answer,
    };
    // A body not read to its end (refused before it was read, or never
    // finished) would leave the rest of it in the connection: the next
    // request cannot be told from it, and a chunked one may never end. The
    // connection ends with this answer (RFC 9112 9.6; BB-13).
    let unread = match &mut answer {
        Ok(response) if sends_a_body && response.request().extensions().get::<crate::gate::BodyRead>().is_none() => {
            response.response_mut().head_mut().set_connection_type(actix_web::http::ConnectionType::Close);
            true
        }
        _ => false,
    };
    let status = match &answer {
        Ok(response) => response.status(),
        Err(error) => error.as_response_error().status_code(),
    };
    // An error is answered by the web server itself, not through `Sent`:
    // the request is over, and its connection may read its next one.
    if let (Err(_), Some(pace)) = (&answer, &pace) {
        pace.request_ended();
    }
    steady.record(kind, arrived.elapsed(), status, unix_seconds());
    let connection = answer.as_ref().ok().and_then(|r| r.request().conn_data::<Rc<Connection>>().cloned());
    let end = unread.then_some(steady.goodbye);
    answer.map(|response| response.map_body(|_, body| Sent::new(body, connection, steady.answer_send).then_end(end).holding(&steady.held)))
}

/// Does this request say it sends a body: chunked, or a length above 0?
fn sends_a_body(headers: &header::HeaderMap) -> bool {
    let length = headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
    headers.contains_key(header::TRANSFER_ENCODING) || length.is_some_and(|n| n > 0)
}

/// Untaken answers hold too much: the stalled ones are cut first (RUN-16),
/// then, beyond twice the limit, the oldest untaken however lately they
/// moved; a page is refused only when nothing could be cut, since what a
/// cut lets go is gone as soon as the web server sees its connection end.
fn over_the_held_limit(steady: &Steady) -> Option<Refused> {
    let ceiling = steady.held_most.saturating_mul(2);
    let mut freed = cut_the_stalled(steady, STALLED_AT_LEAST);
    if answers_in_hand(Duration::ZERO) > ceiling {
        freed += cut_the_stalled(steady, Duration::ZERO);
    }
    (freed == 0 && answers_in_hand(Duration::ZERO) > ceiling).then_some(Refused::TooBusy)
}

/// Sample how late this worker turns to its work, every `wait_every`, for
/// as long as the worker runs. Called as each worker builds its app
/// (`main.rs`'s `web_server`); a thread starts one sampler only.
pub fn watch_worker(steady: &Arc<Steady>) {
    thread_local! {
        static SAMPLING: Cell<bool> = const { Cell::new(false) };
    }
    if SAMPLING.try_with(|on| on.replace(true)).unwrap_or(true) {
        return;
    }
    let steady = Arc::clone(steady);
    actix_web::rt::spawn(async move {
        loop {
            let due = Instant::now() + steady.wait_every;
            actix_web::rt::time::sleep_until(due.into()).await;
            let late = u64::try_from(Instant::now().saturating_duration_since(due).as_micros()).unwrap_or(u64::MAX);
            lock(&steady.waits).push(unix_seconds(), Some(late));
        }
    });
}

/// The piece of an answer handed to the connection at a time: actix's own
/// write buffer (32 KiB), so a piece is sent as it is, never copied, and
/// the next is asked for only once the one before has gone to the client.
const PIECE: usize = 32 * 1024;

/// One connection, as the send limit sees it: a copy of its socket handle
/// (plain `std`, no unsafe code, as `guard::Slots` closes one), the moment
/// by which its answer in hand must be taken, and its watch ([`watch`]).
/// Kept in the connection's own data; dropped when the connection ends.
pub struct Connection {
    socket: std::net::TcpStream,
    steady: Arc<Steady>,
    /// The answer in hand must be wholly taken by then.
    due: Cell<Option<Instant>>,
    /// When the answer in hand was ready: while wickd is nearly full it must
    /// be taken within `answer_send_crowded` of it (RUN-12).
    ready: Cell<Option<Instant>>,
    /// Which answer `due` is for (each new answer counts one up).
    answer: Cell<u64>,
    /// The watch has been started.
    watched: Cell<bool>,
    /// The watch, waiting for an answer to be handed over.
    idle_watch: RefCell<Option<Waker>>,
    /// Bytes of the answer in hand not yet handed over (RUN-16).
    holding: Cell<usize>,
    /// When a piece of the answer in hand last went (or it was ready).
    moved: Cell<Option<Instant>>,
    /// Listed among this worker's connections with an answer in hand.
    listed: Cell<bool>,
    /// How much of what the client sent may be read now (RUN-21).
    pace: Rc<crate::reading::Pace>,
}

thread_local! {
    /// This worker's connections that have had an answer in hand: where
    /// the stalled ones are found when untaken answers hold too much
    /// (RUN-16). A connection is a worker's own, so the list is too.
    static IN_HAND: RefCell<Vec<Weak<Connection>>> = const { RefCell::new(Vec::new()) };
}

/// How long an answer must have stalled (no piece taken) before it may be
/// cut for holding too much: a client reading at any pace takes a piece
/// sooner than this (RUN-16).
const STALLED_AT_LEAST: Duration = Duration::from_millis(250);

/// This worker's answers in hand (not cut), of those stalled at least
/// `stalled_at_least`, oldest first.
fn in_hand_stalled(stalled_at_least: Duration) -> Vec<(Instant, Rc<Connection>)> {
    let now = Instant::now();
    let mut stalled: Vec<(Instant, Rc<Connection>)> = IN_HAND.with(|list| {
        let mut list = list.borrow_mut();
        list.retain(|c| c.strong_count() > 0);
        list.iter()
            .filter_map(Weak::upgrade)
            .filter(|c| c.due.get().is_some() && c.holding.get() > 0)
            .filter_map(|c| c.moved.get().filter(|moved| now.saturating_duration_since(*moved) >= stalled_at_least).map(|moved| (moved, c)))
            .collect()
    });
    stalled.sort_by_key(|(moved, _)| *moved);
    stalled
}

/// The bytes this worker's answers in hand hold, cut ones left out.
fn answers_in_hand(stalled_at_least: Duration) -> usize {
    in_hand_stalled(stalled_at_least).iter().map(|(_, c)| c.holding.get()).sum()
}

/// While untaken answers hold more than `held_most`, cut this worker's
/// connections whose answers have stalled longest (at least `stalled_at_least`), until what they hold is
/// let go: a never-reading crowd loses its answers instead of every other
/// client being refused (RUN-16). The bytes the cuts let go, counted now;
/// the web server drops them as it sees each connection end.
fn cut_the_stalled(steady: &Steady, stalled_at_least: Duration) -> usize {
    let over = answers_in_hand(Duration::ZERO).saturating_sub(steady.held_most);
    let mut freed = 0;
    for (_, connection) in in_hand_stalled(stalled_at_least) {
        if freed >= over {
            break;
        }
        freed += connection.holding.replace(0);
        connection.close();
    }
    freed
}

/// Called by the web server for every new connection (`main.rs`), after
/// `guard::Slots` let it in: its [`Connection`], in its own data.
pub fn on_connect(io: &dyn Any, extensions: &mut Extensions, steady: &Arc<Steady>) {
    let Some((stream, pace)) = crate::reading::stream_of(io) else { return };
    use std::os::fd::AsFd;
    if let Ok(copy) = stream.as_fd().try_clone_to_owned() {
        steady.open.fetch_add(1, Ordering::Relaxed);
        // The gate reaches the pace to let a request's body be read (RUN-21).
        extensions.insert(Rc::clone(&pace));
        extensions.insert(Rc::new(Connection {
            pace,
            socket: std::net::TcpStream::from(copy),
            steady: Arc::clone(steady),
            due: Cell::new(None),
            ready: Cell::new(None),
            answer: Cell::new(0),
            watched: Cell::new(false),
            idle_watch: RefCell::new(None),
            holding: Cell::new(0),
            moved: Cell::new(None),
            listed: Cell::new(false),
        }));
    }
}

impl Connection {
    /// An answer is ready: it must be taken by `due`. Its number.
    fn answer_ready(self: &Rc<Self>, due: Instant) -> u64 {
        let answer = self.answer.get().wrapping_add(1);
        self.answer.set(answer);
        self.ready.set(Some(Instant::now()));
        self.moved.set(Some(Instant::now()));
        self.due.set(Some(due));
        self.pace.answer_ready();
        if !self.listed.replace(true) {
            IN_HAND.with(|list| list.borrow_mut().push(Rc::downgrade(self)));
        }
        if !self.watched.replace(true) {
            actix_web::rt::spawn(watch(Rc::downgrade(self)));
        } else if let Some(waker) = self.idle_watch.borrow_mut().take() {
            waker.wake();
        }
        answer
    }

    /// Answer `answer` was wholly taken (or its connection ended).
    fn answer_done(&self, answer: u64) {
        if self.answer.get() == answer {
            self.due.set(None);
            self.holding.set(0);
            self.pace.answer_taken();
        }
    }

    /// Shut the connection `after` this long: its answer is handed over, but
    /// the rest of its request's body was never read, and the web server
    /// would wait for it for good (a chunked body that never ends, BB-13).
    fn end_after(self: &Rc<Self>, after: Duration) {
        let connection = Rc::downgrade(self);
        actix_web::rt::spawn(async move {
            actix_web::rt::time::sleep(after).await;
            if let Some(connection) = connection.upgrade() {
                let _ = connection.socket.shutdown(std::net::Shutdown::Both);
            }
        });
    }

    /// Close the connection both ways: the web server sees it end at its
    /// next write and drops it, with the answer it held.
    fn close(&self) {
        // Its answer is let go: it is no longer one in hand to cut or count.
        self.due.set(None);
        let _ = self.socket.shutdown(std::net::Shutdown::Both);
        self.steady.not_taken.fetch_add(1, Ordering::Relaxed);
    }
}

impl Drop for Connection {
    /// Let the watch see the connection is gone, and end; and count it gone.
    fn drop(&mut self) {
        self.steady.open.fetch_sub(1, Ordering::Relaxed);
        if let Some(waker) = self.idle_watch.get_mut().take() {
            waker.wake();
        }
    }
}

/// One connection's watch, while the connection lives: wait for an answer
/// to be handed over, sleep until it is due, and close the connection if it
/// is still not taken. One timer per connection, not one per answer.
async fn watch(connection: Weak<Connection>) {
    loop {
        let due = std::future::poll_fn(|cx| match connection.upgrade() {
            None => Poll::Ready(None),
            Some(held) => match held.due.get() {
                Some(due) => Poll::Ready(Some(due)),
                None => {
                    held.idle_watch.replace(Some(cx.waker().clone()));
                    Poll::Pending
                }
            },
        })
        .await;
        let Some(due) = due else { return };
        // Wake at the send limit, or sooner to see whether wickd is nearly
        // full, when an answer not taken has a shorter limit (RUN-12).
        let Some(crowded) = connection.upgrade().map(|held| held.steady.answer_send_crowded) else { return };
        actix_web::rt::time::sleep_until(due.min(Instant::now() + crowded).into()).await;
        let Some(held) = connection.upgrade() else { return };
        let now = Instant::now();
        let late = held.due.get().is_some_and(|due| due <= now);
        let late_while_crowded =
            held.steady.is_crowded() && held.due.get().is_some() && held.ready.get().is_some_and(|ready| ready + crowded <= now);
        if late || late_while_crowded {
            held.close();
            return;
        }
    }
}

/// An answer's body, handed to the connection in pieces of at most
/// [`PIECE`]: actix asks for the next piece only once the one before has
/// gone to the client, so the answer is "taken" when its last piece is
/// asked for. Until then its [`Connection`] watches the time; and the next
/// answer on the connection is not made, so a client that stops reading
/// holds one answer at most.
pub struct Sent<B> {
    body: B,
    /// The rest of the newest chunk, not yet handed over, as pieces that
    /// each own their bytes: a piece handed over lets its bytes go, so an
    /// answer stalled half-way holds only what is left (RUN-12; a slice
    /// of one large chunk would keep the whole chunk until the end).
    rest: std::collections::VecDeque<web::Bytes>,
    connection: Option<(Rc<Connection>, u64)>,
    /// Shut the connection this long after the answer was handed over: its
    /// request's body was not read (BB-13).
    end_after: Option<Duration>,
    /// The web layer's count of bytes ready and not handed over, and this
    /// answer's part of it (RUN-12).
    held: Option<(Arc<AtomicUsize>, usize)>,
}

impl<B> Sent<B> {
    fn new(body: B, connection: Option<Rc<Connection>>, limit: Duration) -> Sent<B> {
        let connection = connection.map(|c| {
            let answer = c.answer_ready(Instant::now() + limit);
            (c, answer)
        });
        Sent { body, rest: std::collections::VecDeque::new(), connection, end_after: None, held: None }
    }

    /// Count this answer's bytes in `held` until they are handed over.
    fn holding(mut self, held: &Arc<AtomicUsize>) -> Sent<B>
    where
        B: MessageBody,
    {
        if let BodySize::Sized(size) = self.body.size() {
            let size = usize::try_from(size).unwrap_or(usize::MAX);
            held.fetch_add(size, Ordering::Relaxed);
            self.held = Some((Arc::clone(held), size));
            if let Some((connection, _)) = &self.connection {
                connection.holding.set(size);
            }
        }
        self
    }

    /// `bytes` more of the answer were handed over (or it was let go).
    fn handed(&mut self, bytes: usize) {
        if let Some((held, left)) = &mut self.held {
            let gone = bytes.min(*left);
            *left -= gone;
            held.fetch_sub(gone, Ordering::Relaxed);
            if let Some((connection, _)) = &self.connection {
                connection.holding.set(connection.holding.get().saturating_sub(gone));
                connection.moved.set(Some(Instant::now()));
            }
        }
    }

    fn then_end(mut self, after: Option<Duration>) -> Sent<B> {
        self.end_after = after;
        self
    }

    fn taken(&mut self) {
        if let Some((connection, answer)) = self.connection.take() {
            connection.answer_done(answer);
            if let Some(after) = self.end_after {
                connection.end_after(after);
            }
        }
    }
}

impl<B> Drop for Sent<B> {
    fn drop(&mut self) {
        self.taken();
        self.handed(usize::MAX);
    }
}

impl<B: MessageBody + Unpin> MessageBody for Sent<B> {
    type Error = B::Error;

    fn size(&self) -> BodySize {
        self.body.size()
    }

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<web::Bytes, Self::Error>>> {
        let this = self.get_mut();
        if this.rest.is_empty() {
            match Pin::new(&mut this.body).poll_next(cx) {
                Poll::Ready(Some(Ok(chunk))) if chunk.len() <= PIECE => this.rest.push_back(chunk),
                Poll::Ready(Some(Ok(chunk))) => this.rest.extend(chunk.chunks(PIECE).map(web::Bytes::copy_from_slice)),
                Poll::Ready(None) => {
                    this.taken();
                    return Poll::Ready(None);
                }
                other => return other,
            }
        }
        let piece = this.rest.pop_front().unwrap_or_default();
        this.handed(piece.len());
        Poll::Ready(Some(Ok(piece)))
    }
}

/// How long a browser may keep a static file asked for by its versioned
/// address: a year, never asking again (`immutable`). A new version has a
/// new address, so nothing stale is ever kept.
const KEPT_FOR_A_YEAR: &str = "public, max-age=31536000, immutable";

/// The static files' version: a hash of everything they hold (the
/// stylesheet, the layouts' skins, the countdown script) and of the
/// program's version. Worked out once, at start (`main.rs`'s `app`), and
/// kept by `assets.rs`, which the page drawing reads below this layer. A
/// new static file (a skin) adds its bytes here.
pub fn files_version() -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    crate::html::stylesheet().hash(&mut hasher);
    crate::html::dash_stylesheet().hash(&mut hasher);
    crate::html::KEEP_SCRIPT.hash(&mut hasher);
    // The Dashboard's script, read here by file, not through `live`, which
    // sits above this layer (ARCH-13).
    include_str!("live.js").hash(&mut hasher);
    // Only a build with the skins add-on serves them; without it their
    // stylesheets are not in the binary at all.
    if cfg!(feature = "skins") {
        for skin in crate::look::SKINS {
            skin.css().hash(&mut hasher);
        }
    }
    wick_router::programs::wickd::version().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// What a request for a static file asked about caching and compression.
#[derive(Clone, Copy)]
struct AssetAsk {
    /// It named the current version (`?v=`).
    versioned: bool,
    /// The browser holds the current version already (`If-None-Match`).
    holds_it: bool,
    /// The browser accepts gzip (`Accept-Encoding`).
    gzip: bool,
}

impl AssetAsk {
    fn of(req: &ServiceRequest) -> AssetAsk {
        let version = crate::assets::asset_version();
        let versioned = req.query_string().split('&').any(|pair| pair.strip_prefix("v=") == Some(version));
        let tags = [format!("\"{version}\""), format!("\"{version}-gz\""), "*".to_string()];
        let values = |name| req.headers().get_all(name).filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).map(str::trim);
        // A weak tag ("W/") matches too: If-None-Match compares weakly.
        let holds_it =
            values(header::IF_NONE_MATCH).map(|tag| tag.strip_prefix("W/").unwrap_or(tag)).any(|tag| tags.iter().any(|t| t == tag));
        // "gzip" in any case, unless its weight is 0 however written
        // ("q=0", "Q=0.000"): weight 0 means "not acceptable".
        let gzip = values(header::ACCEPT_ENCODING).any(|coding| {
            let mut parts = coding.split(';').map(str::trim);
            let weight_zero = |p: &str| {
                let (name, value) = p.split_once('=').unwrap_or((p, ""));
                name.trim().eq_ignore_ascii_case("q") && value.trim().parse::<f32>() == Ok(0.0)
            };
            parts.next().is_some_and(|name| name.eq_ignore_ascii_case("gzip")) && !parts.any(weight_zero)
        });
        AssetAsk { versioned, holds_it, gzip }
    }
}

/// A file smaller than this is sent as it is: gzip would save too little.
const GZIP_FROM_BYTES: usize = 1024;

/// Gzipped copies of the static files, by path: compressed once (about
/// 5 ms for the stylesheet), then reused. The files are built into wickd,
/// so a path's bytes never change while it runs; their length is checked
/// anyway (cheap), and a copy made again if it differs. Nothing here reads
/// the file's bytes on a request: hashing 79 KB each time halved gzip's
/// speed (RUN-9). One entry per static file, about 12 KB for the
/// stylesheet.
fn gzipped(path: &str, plain: &[u8]) -> web::Bytes {
    static STORE: OnceLock<Mutex<HashMap<String, (usize, web::Bytes)>>> = OnceLock::new();
    let store = STORE.get_or_init(Default::default);
    if let Some((length, kept)) = lock(store).get(path) {
        if *length == plain.len() {
            return kept.clone();
        }
    }
    let made = web::Bytes::from(gzip(plain));
    lock(store).insert(path.to_string(), (plain.len(), made.clone()));
    made
}

/// `data` in the gzip format (RFC 1952): a 10-byte header, the deflated
/// bytes (RFC 1951, miniz_oxide at its best compression), the CRC-32 of the
/// data and its length.
pub fn gzip(data: &[u8]) -> Vec<u8> {
    let deflated = miniz_oxide::deflate::compress_to_vec(data, 9);
    let mut out = Vec::with_capacity(deflated.len() + 18);
    // Magic number, deflate, no flags, no time, best compression, OS unknown.
    out.extend_from_slice(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 2, 255]);
    out.extend_from_slice(&deflated);
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(&u32::try_from(u64::try_from(data.len()).unwrap_or(0) % (1 << 32)).unwrap_or(0).to_le_bytes());
    out
}

/// CRC-32 (IEEE 802.3, the one gzip uses), a bit at a time: it runs once
/// per static file, so a table would only cost size.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A static file's answer, made cacheable (pages stay `no-store`): its
/// version as an ETag; kept a year when asked by its versioned address,
/// else asked again each time (`no-cache`); 304 with no body when the
/// browser holds this version already; gzipped when the browser accepts it
/// (the 71 KB stylesheet is about 12 KB). The guard ran first, as always.
fn cached<B: MessageBody + 'static>(mut response: ServiceResponse<EitherBody<B>>, asked: AssetAsk) -> ServiceResponse<EitherBody<B>> {
    let tag = |suffix: &str| HeaderValue::from_str(&format!("\"{}{suffix}\"", crate::assets::asset_version())).ok();
    let policy = HeaderValue::from_static(if asked.versioned { KEPT_FOR_A_YEAR } else { "no-cache" });
    let mark = |headers: &mut header::HeaderMap, etag: Option<HeaderValue>| {
        if let Some(etag) = etag {
            headers.insert(header::ETAG, etag);
        }
        headers.insert(header::CACHE_CONTROL, policy.clone());
        headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    };
    if asked.holds_it {
        let mut not_modified = HttpResponse::NotModified().finish();
        crate::guard::harden(not_modified.headers_mut());
        mark(not_modified.headers_mut(), tag(if asked.gzip { "-gz" } else { "" }));
        return response.into_response(not_modified).map_into_right_body();
    }
    if !asked.gzip {
        mark(response.headers_mut(), tag(""));
        return response;
    }
    let (request, answer) = response.into_parts();
    let (head, body) = answer.into_parts();
    match body.try_into_bytes() {
        Ok(plain) if plain.len() >= GZIP_FROM_BYTES => {
            let mut zipped = head.set_body(gzipped(request.path(), &plain)).map_into_boxed_body();
            zipped.headers_mut().insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
            mark(zipped.headers_mut(), tag("-gz"));
            ServiceResponse::new(request, zipped).map_into_right_body()
        }
        Ok(plain) => {
            let mut plain = head.set_body(plain).map_into_boxed_body();
            mark(plain.headers_mut(), tag(""));
            ServiceResponse::new(request, plain).map_into_right_body()
        }
        Err(body) => {
            let mut as_it_was = ServiceResponse::new(request, head.set_body(body));
            mark(as_it_was.headers_mut(), tag(""));
            as_it_was
        }
    }
}

static HOOK: Once = Once::new();
/// The journal and the numbers a panic outside a request is written to
/// (set once at start; tests leave it unset).
static OUTSIDE: OnceLock<(Journal, Arc<Steady>)> = OnceLock::new();

/// Install wickd's panic hook (once per process). It notes where each panic
/// happened for the request layer above, and journals a panic outside a
/// request (once a minute per place) when `outside` was given. In a release
/// build it prints only the place, never the panic's message, which could
/// hold a secret; a debug build (tests) prints what Rust always prints.
pub fn watch_panics(outside: Option<(Journal, Arc<Steady>)>) {
    if let Some(outside) = outside {
        let _ = OUTSIDE.set(outside);
    }
    HOOK.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let place = info.location().map_or_else(|| "an unknown place".to_string(), |l| format!("{}:{}", l.file(), l.line()));
            if cfg!(debug_assertions) {
                before(info);
            } else {
                let thread = std::thread::current();
                eprintln!(
                    "wickd: a bug: a panic at {place} (thread {}); its message is left out, as it may hold a secret",
                    thread.name().unwrap_or("unnamed")
                );
            }
            if IN_REQUEST.try_with(Cell::get).unwrap_or(false) {
                let _ = LAST_PLACE.try_with(|p| p.replace(Some(place)));
            } else if let Some((journal, steady)) = OUTSIDE.get() {
                steady.panics.fetch_add(1, Ordering::Relaxed);
                let line = format!("a bug: a panic at {place} outside a page's own work (a connection, a slow-work thread or a tick); that task ended and wickd went on");
                steady.journal_once(journal, &place, &line);
            }
        }));
    });
}

/// A time in microseconds as people read it: "0.42 ms", "8.7 ms", "153 ms".
pub fn ms(micros: Option<u64>) -> String {
    match micros {
        None => "–".into(),
        Some(us) if us < 10_000 => format!("{}.{:02} ms", us / 1000, (us % 1000) / 10),
        Some(us) if us < 100_000 => format!("{}.{} ms", us / 1000, (us % 1000) / 100),
        Some(us) => format!("{} ms", us / 1000),
    }
}

/// Where the card asks for its pictures (`html.rs` draws an anchor `x` as
/// `<span id="section-x"></span>`; `pictures::on_the_page` draws after it).
pub const PICTURES: &str = "picture-wickd-answers";

/// wickd's own answers, for the Status page beside the monitor's cards:
/// each kind's usual and slow answer times, and what went wrong, as
/// numbers and, after the anchor, as pictures ([`with_pictures`]).
pub fn card(steady: &Steady) -> Node<Action> {
    let columns = vec![
        ColumnName::new("Kind", "route group"),
        ColumnName::new("Answers", "since start"),
        ColumnName::new("Usual", "p50"),
        ColumnName::new("Slow, 1 in 20", "p95"),
        ColumnName::new("Slowest, 1 in 100", "p99"),
        ColumnName::new("Slowest kept", "max"),
        ColumnName::new("Refused", "4xx"),
        ColumnName::new("Failed", "5xx"),
    ];
    let rows = KINDS
        .iter()
        .map(|kind| {
            let s = steady.summary(*kind);
            let (answered, refused, failed) = steady.counts(*kind);
            vec![
                Node::body(kind.plain()),
                Node::body(answered.to_string()),
                Node::body(ms(s.p50)),
                Node::body(ms(s.p95)),
                Node::body(ms(s.p99)),
                Node::body(ms(s.highest)),
                Node::body(refused.to_string()),
                Node::body(failed.to_string()),
            ]
        })
        .collect::<Vec<_>>();
    let waits = steady.waits();
    let mut rows = rows;
    rows.push(vec![
        Node::body("Waiting before wickd turns to a request"),
        Node::body(waits.read.to_string()),
        Node::body(ms(waits.p50)),
        Node::body(ms(waits.p95)),
        Node::body(ms(waits.p99)),
        Node::body(ms(waits.highest)),
        Node::body("–"),
        Node::body("–"),
    ]);
    let (closed, cut, panics) = steady.troubles();
    let failed: u64 = KINDS.iter().map(|k| steady.counts(*k).2).sum();
    let verdict =
        if panics > 0 || failed > 0 { Node::badge("look at the journal", Status::Warning) } else { Node::badge("steady", Status::Ok) };
    Node::card(vec![
        Node::heading("How fast wickd answers"),
        Node::body(format!(
            "The newest {} answers of each kind, timed inside wickd from the moment it turned to a request to the moment its answer was ready. Neither the network's time nor a wait for a busy wickd is in them: the last row is that wait, sampled every {} s (how late wickd turned to its work), and a request arriving then waits that long on top of its answer time.",
            steady.kept,
            steady.wait_every.as_secs_f32()
        )),
        Node::Table { columns, rows },
        Node::anchor(PICTURES),
        Node::row(vec![
            verdict,
            Node::body(format!(
                "{closed} connection(s) closed as they opened (an address holding too many, or one that may not connect at all); {cut} answer(s) cut for taking too long; {panics} bug(s) caught, each answered 500 while wickd went on."
            )),
        ]),
        Node::muted("Expert terms: server-side latency to the response head, excluding queueing before the handler; event-loop lag, sampled; nearest-rank percentiles over a ring buffer per route group (core::history); 4xx and 5xx status counts; connections refused by the per-address slots. The same numbers, as metrics: GET /api/wickd."),
    ])
}

/// `GET /api/wickd`: wickd's own numbers as metrics (a login or a token, as
/// for every `/api/` path).
pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/api/wickd", web::get().to(own_numbers));
    #[cfg(test)]
    tests::routes(config);
}

async fn own_numbers(steady: web::Data<Steady>) -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "metrics": steady.metrics(), "answer_times_kept": steady.kept }))
}

// ------------------------------------------------- the state view (ST-4)

/// The answer-times table's row for the waits for a busy worker (BB-23).
const WAITS_ROW: &str = "Waiting for a worker";

/// wickd's own answer times, by kind, and each worker's lateness.
pub static ANSWER_TIMES: Table = Table {
    id: "answer-times",
    plain: "How fast wickd answered",
    expert: "answer times by route group",
    row: "one kind of answer, with its newest times",
    columns: &[
        Column { key: "kind", plain: "Kind", expert: "route group", shown: Shown::Open },
        Column { key: "kept", plain: "Times kept", expert: "samples", shown: Shown::Open },
        Column { key: "usual", plain: "Usual", expert: "p50", shown: Shown::Open },
    ],
    held: Held::Memory,
    cap: Cap::Parameter(&crate::config::ANSWER_TIMES_KEPT),
    steps: &[Touch { at: At::Request, writes: true, function: "Steady::record" }],
    source: file!(),
};

impl Steady {
    /// The answer-times table, each history counted under its lock, with
    /// at most `rows` rows.
    pub fn answer_times_state(&self, rows: usize) -> (Counted, Vec<StateRow>) {
        let sample = std::mem::size_of::<wick_core::history::Sample>();
        let mut held: Vec<(&str, usize, Summary)> =
            KINDS.iter().map(|k| (k.plain(), self.history(*k).samples().count(), self.summary(*k))).collect();
        // The waits for a busy worker are kept, and counted, as one more
        // row, so they are drawn as one too (BB-23).
        // Count first, under its own lock: `self.waits()` locks again, and a
        // guard held to the end of one statement would wait on itself.
        let waits_kept = lock(&self.waits).samples().count();
        held.push((WAITS_ROW, waits_kept, self.waits()));
        let samples: usize = held.iter().map(|(_, n, _)| n).sum();
        let mut counted = Counted::new(&ANSWER_TIMES, held.len(), samples * sample);
        counted.fullest = Some(held.len() * self.kept * sample);
        counted.cap_in_use = i64::try_from(self.kept).ok();
        let shown = held
            .into_iter()
            .take(rows)
            .map(|(kind, n, s)| StateRow::new().cell("kind", kind).cell("kept", n.to_string()).cell("usual", ms(s.p50)));
        (counted, shown.collect())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use actix_web::body::BodySize;
    use std::pin::Pin;
    use std::task::Context;

    /// A test-only secret, which must never reach the journal.
    pub const SECRET: &str = "copper-secret-in-a-panic";

    /// Routes only the tests have: a page that panics, a body that panics
    /// while it is being sent, and a page that takes `?ms=` to answer; the
    /// last and the first also under `/api/`, where a program asks.
    pub fn routes(config: &mut web::ServiceConfig) {
        config
            .route("/test/panic", web::get().to(panics))
            .route("/test/panic-in-body", web::get().to(panics_in_body))
            .route("/test/slow", web::get().to(slow))
            .route("/test/big", web::get().to(big))
            .route("/test/busy", web::get().to(busy))
            .route("/api/test/slow", web::get().to(slow))
            .route("/api/test/panic", web::get().to(panics));
    }

    /// Holds the worker itself for `?ms=` (a page that wrongly blocks it,
    /// or a crowd it cannot keep up with): nothing else on it runs.
    async fn busy(query: web::Query<HashMap<String, u64>>) -> HttpResponse {
        let hold = query.get("ms").copied().unwrap_or(100);
        std::thread::sleep(Duration::from_millis(hold));
        HttpResponse::Ok().body(format!("held the worker {hold} ms"))
    }

    /// An answer of `?kib=` KiB (default 256), as large as the largest pages.
    async fn big(query: web::Query<HashMap<String, usize>>) -> HttpResponse {
        let kib = query.get("kib").copied().unwrap_or(256);
        HttpResponse::Ok().content_type("text/plain").body("w".repeat(kib * 1024))
    }

    async fn panics() -> HttpResponse {
        panic!("a test bug that holds {SECRET}");
    }

    struct Boom;

    impl MessageBody for Boom {
        type Error = std::convert::Infallible;
        fn size(&self) -> BodySize {
            BodySize::Stream
        }
        fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<web::Bytes, Self::Error>>> {
            panic!("a test bug in a body, holding {SECRET}");
        }
    }

    async fn panics_in_body() -> HttpResponse {
        HttpResponse::Ok().body(Boom)
    }

    async fn slow(query: web::Query<HashMap<String, u64>>) -> HttpResponse {
        let wait = query.get("ms").copied().unwrap_or(100);
        actix_web::rt::time::sleep(Duration::from_millis(wait)).await;
        HttpResponse::Ok().body(format!("waited {wait} ms"))
    }

    fn steady() -> Steady {
        Steady::new(&Tuning::default())
    }

    /// BB-L4 (A174): the two refusals made after a page began (503, 500)
    /// are JSON-RPC at `/mcp`; the web tests ask the other shapes through
    /// the server, but `/mcp` has no slow or panicking route.
    #[test]
    fn the_refusals_made_after_a_page_began_are_json_rpc_for_an_agent() {
        for refused in [Refused::TooSlow, Refused::Bug] {
            let answer = RefusedTo { refused, asker: Asker::of("/mcp") }.error_response();
            assert_eq!(answer.status(), refused.status());
            let shape = answer.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            assert_eq!(shape, "application/json", "{refused:?}");
            assert!(answer.headers().get("x-content-type-options").is_some(), "hardened");
        }
    }

    #[test]
    fn each_path_has_its_kind() {
        assert_eq!(Kind::of("/"), Kind::Pages);
        assert_eq!(Kind::of("/c/system"), Kind::Pages);
        assert_eq!(Kind::of("/api/jobs"), Kind::Api);
        assert_eq!(Kind::of("/api/wickd"), Kind::Api);
        assert_eq!(Kind::of("/mcp"), Kind::Mcp);
        assert_eq!(Kind::of("/style.css"), Kind::Files);
        assert_eq!(Kind::of("/live.js"), Kind::Files, "cached and gzipped like the other scripts");
        assert_eq!(Kind::of("/login"), Kind::Login);
        assert_eq!(KINDS.iter().map(|k| k.index()).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn answer_times_are_kept_by_kind_bounded_and_summarised_by_the_one_percentile_path() {
        let mut tuning = Tuning::default();
        assert!(tuning.set(&ANSWER_TIMES_KEPT, 100));
        let s = Steady::new(&tuning);
        for n in 0..150u64 {
            s.record(Kind::Pages, Duration::from_micros(1000 + n), StatusCode::OK, n);
        }
        s.record(Kind::Mcp, Duration::from_millis(7), StatusCode::TOO_MANY_REQUESTS, 1);
        s.record(Kind::Api, Duration::from_millis(9), StatusCode::INTERNAL_SERVER_ERROR, 1);
        let pages = s.summary(Kind::Pages);
        assert_eq!(pages.read, 100, "only the newest 100 are kept");
        assert_eq!(pages.p50, wick_core::history::percentile(&(1050..1150).collect::<Vec<u64>>(), 50));
        assert_eq!(s.counts(Kind::Pages), (150, 0, 0), "counts are since start, not only what is kept");
        assert_eq!(s.counts(Kind::Mcp), (1, 1, 0));
        assert_eq!(s.counts(Kind::Api), (1, 0, 1));
        assert_eq!(s.summary(Kind::Login).read, 0);
    }

    #[test]
    fn the_numbers_are_metrics_with_both_names_and_times_to_the_microsecond() {
        let s = steady();
        s.record(Kind::Files, Duration::from_micros(310), StatusCode::OK, 1);
        s.closed_at_once();
        let metrics = s.metrics();
        let find = |id: &str| metrics.iter().find(|m| m.id == id).map(|m| m.reading.clone());
        assert_eq!(find("answer_p99_files"), Some(Reading::Microseconds(310)), "0.31 ms, not rounded up to 1 ms (RUN-6)");
        assert!(matches!(find("answer_p50_pages"), Some(Reading::Unknown(_))), "no answers yet is not a zero");
        assert_eq!(find("answers"), Some(Reading::Count(1)));
        assert_eq!(find("connections_closed_at_once"), Some(Reading::Count(1)));
        assert_eq!(metrics.len(), KINDS.len() * 3 + 3 + 9);
        assert_eq!(find("answers_held"), Some(Reading::Bytes(0)));
        assert_eq!(find("connections_open"), Some(Reading::Count(0)));
        assert!(metrics.iter().all(|m| !m.plain.is_empty() && !m.term.is_empty()));
    }

    #[test]
    fn times_read_the_way_a_person_says_them() {
        assert_eq!(ms(Some(420)), "0.42 ms");
        assert_eq!(ms(Some(8_700)), "8.70 ms");
        assert_eq!(ms(Some(15_900)), "15.9 ms");
        assert_eq!(ms(Some(512_000)), "512 ms");
        assert_eq!(ms(None), "–");
    }

    #[test]
    fn one_place_is_journaled_once_a_minute() {
        let s = steady();
        let journal = Journal::in_memory();
        assert!(s.journal_once(&journal, "x.rs:1", "first"));
        assert!(!s.journal_once(&journal, "x.rs:1", "again"));
        assert!(s.journal_once(&journal, "y.rs:2", "elsewhere"));
        assert_eq!(journal.recent(10).len(), 2);
    }

    #[test]
    fn the_card_says_every_kind_and_the_troubles_in_plain_words() {
        let s = steady();
        s.record(Kind::Pages, Duration::from_millis(3), StatusCode::OK, 1);
        let text = crate::text::render(&card(&s));
        for words in ["How fast wickd answers", "Pages", "MCP (agents)", "Logging in", "3.00 ms", "steady", "p99"] {
            assert!(text.contains(words), "{words}: {text}");
        }
        s.record(Kind::Pages, Duration::from_millis(3), StatusCode::INTERNAL_SERVER_ERROR, 1);
        assert!(crate::text::render(&card(&s)).contains("look at the journal"));
    }

    #[test]
    fn gzip_is_the_standard_format() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926, "the CRC-32 check value");
        let text = "body { color: red }\n".repeat(200);
        let zipped = gzip(text.as_bytes());
        assert_eq!(zipped.get(..4), Some(&[0x1f, 0x8b, 8, 0][..]));
        let tail = zipped.get(zipped.len() - 8..).unwrap_or_default();
        assert_eq!(tail.get(..4), Some(&crc32(text.as_bytes()).to_le_bytes()[..]));
        assert_eq!(tail.get(4..), Some(&u32::try_from(text.len()).unwrap_or(0).to_le_bytes()[..]));
        let inner = zipped.get(10..zipped.len() - 8).and_then(|d| miniz_oxide::inflate::decompress_to_vec(d).ok());
        assert_eq!(inner.as_deref(), Some(text.as_bytes()));
    }

    /// RUN-8: RFC 9110 12.4.2 (a qvalue of 0, however written, is "not
    /// acceptable"), 8.4.1 (codings ignore case), 13.1.2 (If-None-Match
    /// compares weakly).
    #[test]
    fn gzip_and_etag_asks_are_read_as_rfc_9110_says() {
        let ask =
            |name: &str, value: &str| AssetAsk::of(&actix_web::test::TestRequest::get().insert_header((name, value)).to_srv_request());
        for refused in ["gzip;q=0", "gzip; q=0.0", "gzip;q=0.000", "GZIP;Q=0", "br, gzip;q=0.00"] {
            assert!(!ask("accept-encoding", refused).gzip, "{refused}");
        }
        for accepted in ["gzip", "GZIP", "Gzip;q=0.5", "br, gzip;q=1.0", "gzip;q=0.001"] {
            assert!(ask("accept-encoding", accepted).gzip, "{accepted}");
        }
        let version = crate::assets::asset_version();
        for held in [format!("\"{version}\""), format!("W/\"{version}\""), format!("\"x\", W/\"{version}-gz\""), "*".into()] {
            assert!(ask("if-none-match", &held).holds_it, "{held}");
        }
        assert!(!ask("if-none-match", "W/\"0be9b260562e647c\"").holds_it, "another version");
    }

    /// RUN-9: a gzip answer reuses its copy without reading the file's
    /// bytes again (hashing 79 KB on each request halved gzip's speed).
    #[test]
    fn a_gzipped_copy_is_reused_without_reading_the_file_again() {
        let css = crate::html::stylesheet();
        let first = gzipped("/style.css", css.as_bytes());
        let began = Instant::now();
        for _ in 0..2000 {
            assert_eq!(gzipped("/style.css", css.as_bytes()).as_ptr(), first.as_ptr(), "the same copy");
        }
        let each = began.elapsed() / 2000;
        assert!(each < Duration::from_micros(25), "{each:?} a request: nothing proportional to the file's size");
    }

    #[test]
    fn a_path_in_the_journal_keeps_no_query_and_no_strange_characters() {
        assert_eq!(path_shown("/c/system"), "/c/system");
        assert_eq!(path_shown("/c/a b\u{1b}[31m"), "/c/a?b??31m");
        assert_eq!(path_shown(&"/x".repeat(100)).len(), LONGEST_PATH_SHOWN);
    }
}
