//! The guard: one check in front of every request, before any page or tool
//! runs: who may ask, from where, and how often. (What an agent may do once
//! in is decided in `mcp.rs`, per tool, and `lifecycle.rs`, per plan.)
//!
//! In this order (docs/standard.md C-01, C-02, C-09, D-01, D-02):
//!
//! 1. **The Host header must name this router** (one of its listen
//!    addresses, or a name in `hostnames`). Anything else, a missing Host or
//!    two of them, is refused with 421. This stops DNS rebinding: a hostile
//!    web page whose name points at the router still sends its own name.
//! 2. **An Origin header must be this router's own**, and `Origin: null` is
//!    refused, with 403, for the pages and for MCP. A changing request from
//!    another site (`Sec-Fetch-Site: cross-site`) is refused too.
//! 3. **Who is asking.** Public: the login page, the stylesheet and the
//!    countdown script. `/mcp`: the bearer token in the `Authorization`
//!    header only (never in the address or a cookie), compared through its
//!    Argon2 hash. `/api/...`: a login or the token. Everything else: a
//!    login (a session cookie). With `--dev` (simulated machine only) the
//!    login and the token are skipped, and every page says so.
//!
//! Then every response, refusals included, gets the browser-hardening
//! headers ([`harden`]).
//!
//! **How often** (docs/standard.md C-06, D-13, L-02). One device must never
//! be able to lock out the owner or the owner's agent:
//!
//! - **Connections**: each address may hold a few connections at once
//!   ([`Slots`]); more are closed as they open, so one device cannot use up
//!   every connection. A connection that does not send a whole request
//!   quickly is closed by the server (the `request_timeout_seconds`
//!   parameter).
//! - **Passwords** ([`Guard::login`]): each attempt is counted *before* its
//!   password is hashed, under one lock, so many attempts at once cannot slip
//!   past the count. After a few wrong ones an address pauses (an IPv6
//!   address counts as its whole /64, which one device can fill), doubling up
//!   to the longest pause; on top, all addresses together get a few attempts
//!   a minute. A paused address is never forgotten while it is paused, and
//!   when too many addresses are being remembered a new one waits instead.
//!   Only one Argon2 hash runs at a time, so a crowd cannot fill the memory.
//!   The right password from another address still works once its pause or
//!   the minute is over, so nobody locks the owner out for good.
//! - **The agent's token** ([`Guard::check_token`]): every request to
//!   `/mcp` or the API counts against its own address; only requests that
//!   carry the right token count against the token's own budget, so a
//!   stranger's flood cannot use up the agent's calls. A token that does not
//!   even look like one is refused without hashing, and an address that
//!   sends wrong tokens pauses like a password guesser. The token is checked
//!   off the web server's thread.
//!
//! A pause or a flood is written to the journal once, not once per request.

use std::any::Any;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use actix_web::body::{EitherBody, MessageBody};
use actix_web::dev::{Extensions, ServiceRequest, ServiceResponse};
use actix_web::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use actix_web::http::{Method, StatusCode};
use actix_web::middleware::Next;
use actix_web::{web, Error, HttpMessage, HttpResponse};

use crate::secrets;
use crate::Wick;

pub const SESSION_COOKIE: &str = "wick_session";
pub const LOGIN_COOKIE: &str = "wick_login";

/// The longest a session cookie, a CSRF token or a bearer token may be.
const LONGEST_TOKEN: usize = 128;

/// How many addresses' wrong passwords (or wrong tokens) are remembered.
const REMEMBERED_SOURCES: usize = 1024;

/// The window every "per minute" limit counts in.
const RATE_WINDOW: Duration = Duration::from_secs(60);

/// After this many doublings the login pause stops growing (the longest
/// pause parameter caps it anyway).
const MOST_DOUBLINGS: u32 = 8;

/// Who is asking, as the guard decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Visitor {
    /// A logged-in person (or anyone, with `--dev`), and the CSRF token
    /// their forms must carry.
    Owner { session: String, csrf: String },
    /// An agent with the MCP token.
    Agent,
    /// Nobody yet (the login page, the stylesheet).
    Public,
}

impl Visitor {
    pub fn csrf(&self) -> &str {
        match self {
            Visitor::Owner { csrf, .. } => csrf,
            _ => "",
        }
    }
}

/// What the first, quick part of the guard decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admit {
    /// Decided: this visitor.
    Visitor(Visitor),
    /// It carries a bearer token that must be checked (slowly, off the web
    /// server's thread) with [`Guard::check_token`].
    Token(String),
}

/// Why a request was turned away; becomes a response at the edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A plain-text refusal with this status.
    Plain(StatusCode, &'static str),
    /// Not logged in, asking for a page: go to the login page.
    ToLogin,
    /// No or wrong MCP token: 401 with a JSON-RPC error body.
    Unauthorised(&'static str),
}

impl Refusal {
    pub fn status(&self) -> StatusCode {
        match self {
            Refusal::Plain(status, _) => *status,
            Refusal::ToLogin => StatusCode::SEE_OTHER,
            Refusal::Unauthorised(_) => StatusCode::UNAUTHORIZED,
        }
    }

    pub fn response(&self) -> HttpResponse {
        let mut response = HttpResponse::build(self.status());
        match self {
            Refusal::Plain(_, says) => response.content_type("text/plain; charset=utf-8").body(*says),
            Refusal::ToLogin => response.insert_header((header::LOCATION, "/login")).finish(),
            Refusal::Unauthorised(says) => {
                let body = serde_json::json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32001, "message": says}});
                response.insert_header((header::WWW_AUTHENTICATE, "Bearer")).json(body)
            }
        }
    }
}

const FOREIGN_HOST: Refusal = Refusal::Plain(StatusCode::MISDIRECTED_REQUEST, "This router answers only to its own addresses.");
const FOREIGN_SITE: Refusal = Refusal::Plain(StatusCode::FORBIDDEN, "Requests from other sites are refused.");
const TOO_MANY_FROM_HERE: Refusal =
    Refusal::Plain(StatusCode::TOO_MANY_REQUESTS, "Too many agent requests from this address this minute; wait and try again.");
const TOO_MANY_FOR_TOKEN: Refusal =
    Refusal::Plain(StatusCode::TOO_MANY_REQUESTS, "Too many requests with this token this minute; wait and try again.");
const WRONG_TOKENS: Refusal =
    Refusal::Plain(StatusCode::TOO_MANY_REQUESTS, "Too many wrong tokens from this address; it pauses before trying again.");

/// The guard's limits, from the server parameters.
#[derive(Clone, Debug)]
pub struct Limits {
    pub idle: Duration,
    pub longest: Duration,
    pub most_sessions: usize,
    pub tries: u32,
    pub pause: Duration,
    pub longest_pause: Duration,
    pub attempts_per_minute: u32,
    pub mcp_per_minute: u32,
}

struct Session {
    csrf: String,
    created: Instant,
    last: Instant,
}

/// Wrong guesses from one source, and whether its pause was journaled.
struct Failures {
    count: u32,
    last: Instant,
    told: bool,
}

/// A count in the current minute.
#[derive(Clone, Copy)]
struct Window {
    started: Instant,
    count: u32,
    told: bool,
}

impl Window {
    fn new() -> Window {
        Window { started: Instant::now(), count: 0, told: false }
    }

    /// Count one more; false when that is over `most` this minute.
    fn take(&mut self, most: u32) -> bool {
        if self.started.elapsed() >= RATE_WINDOW {
            *self = Window::new();
        }
        self.count = self.count.saturating_add(1);
        self.count <= most
    }

    fn seconds_left(&self) -> u64 {
        RATE_WINDOW.saturating_sub(self.started.elapsed()).as_secs().max(1)
    }
}

/// The result of one login attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    Right,
    Wrong,
    /// This address is paused for so many seconds. `tell`: the first
    /// refusal of this pause, so the caller journals it once.
    Paused {
        seconds: u64,
        tell: bool,
    },
    /// Too many attempts from everywhere this minute (or too many addresses
    /// remembered at once); try again in so many seconds.
    Busy {
        seconds: u64,
        tell: bool,
    },
}

/// Wrong guesses, by source, for one kind of secret.
struct Guesses {
    by_source: HashMap<IpAddr, Failures>,
    all: Window,
}

pub struct Guard {
    hosts: Vec<String>,
    password_hash: Option<String>,
    token_hash: Option<String>,
    dev: bool,
    dev_csrf: String,
    limits: Limits,
    sessions: Mutex<HashMap<String, Session>>,
    passwords: Mutex<Guesses>,
    tokens: Mutex<Guesses>,
    /// Agent requests per address this minute.
    per_address: Mutex<HashMap<IpAddr, Window>>,
    /// Requests with the right token this minute.
    per_token: Mutex<Window>,
    /// Held while an Argon2 hash runs: one at a time (each takes 19 MiB).
    hashing: Mutex<()>,
}

/// An address as the limits count it: IPv4 as itself, IPv6 by its /64 (one
/// device may use any address of its /64).
pub fn source_key(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & !u128::from(u64::MAX))),
        },
        v4 => v4,
    }
}

impl Guard {
    pub fn new(
        listen: &[SocketAddr],
        hostnames: &[String],
        password_hash: Option<String>,
        token_hash: Option<String>,
        dev: bool,
        limits: Limits,
    ) -> Result<Guard, String> {
        let mut hosts = Vec::new();
        for address in listen {
            let port = address.port();
            hosts.push(address.to_string().to_lowercase());
            if address.ip().is_loopback() {
                hosts.push(format!("localhost:{port}"));
            }
            for name in hostnames {
                hosts.push(format!("{}:{port}", name.to_lowercase()));
                if port == 80 {
                    hosts.push(name.to_lowercase());
                }
            }
        }
        let guesses = || Mutex::new(Guesses { by_source: HashMap::new(), all: Window::new() });
        Ok(Guard {
            hosts,
            password_hash,
            token_hash,
            dev,
            dev_csrf: secrets::token()?,
            limits,
            sessions: Mutex::new(HashMap::new()),
            passwords: guesses(),
            tokens: guesses(),
            per_address: Mutex::new(HashMap::new()),
            per_token: Mutex::new(Window::new()),
            hashing: Mutex::new(()),
        })
    }

    pub fn dev(&self) -> bool {
        self.dev
    }

    pub fn has_password(&self) -> bool {
        self.password_hash.is_some()
    }

    /// Decide who is asking, or refuse; a bearer token is handed back to be
    /// checked with [`Guard::check_token`].
    pub fn admit(
        &self,
        method: &Method,
        path: &str,
        query: &str,
        headers: &HeaderMap,
        authority: Option<&str>,
        source: IpAddr,
    ) -> Result<Admit, Refusal> {
        let hosts: Vec<&HeaderValue> = headers.get_all(header::HOST).collect();
        let host = match hosts.as_slice() {
            [one] => one.to_str().unwrap_or_default().to_lowercase(),
            _ => return Err(FOREIGN_HOST),
        };
        if !self.hosts.contains(&host) || authority.is_some_and(|a| !self.hosts.contains(&a.to_lowercase())) {
            return Err(FOREIGN_HOST);
        }
        if let Some(origin) = headers.get(header::ORIGIN) {
            let origin = origin.to_str().unwrap_or_default().to_lowercase();
            if origin != format!("http://{host}") {
                return Err(FOREIGN_SITE);
            }
        }
        let cross_site = headers.get("sec-fetch-site").is_some_and(|v| v.as_bytes() == b"cross-site");
        if cross_site && method != Method::GET {
            return Err(FOREIGN_SITE);
        }
        if matches!(path, "/login" | "/style.css" | "/keep.js") {
            return Ok(Admit::Visitor(self.owner_from_cookie(headers).unwrap_or(Visitor::Public)));
        }
        if path == "/mcp" {
            if query.contains("token") || query.contains("access") {
                return Err(Refusal::Plain(
                    StatusCode::BAD_REQUEST,
                    "The MCP token goes in the Authorization header, never in the address.",
                ));
            }
            return self.agent(headers, source);
        }
        if let Some(owner) = self.owner_from_cookie(headers) {
            return Ok(Admit::Visitor(owner));
        }
        if path.starts_with("/api/") {
            return self.agent(headers, source);
        }
        if method == Method::GET {
            return Err(Refusal::ToLogin);
        }
        Err(Refusal::Plain(StatusCode::UNAUTHORIZED, "Log in first."))
    }

    fn owner_from_cookie(&self, headers: &HeaderMap) -> Option<Visitor> {
        if self.dev {
            return Some(Visitor::Owner { session: "dev".into(), csrf: self.dev_csrf.clone() });
        }
        let id = cookie(headers, SESSION_COOKIE)?;
        let mut sessions = lock(&self.sessions);
        let session = sessions.get_mut(&id)?;
        let now = Instant::now();
        if now.duration_since(session.last) > self.limits.idle || now.duration_since(session.created) > self.limits.longest {
            sessions.remove(&id);
            return None;
        }
        session.last = now;
        Some(Visitor::Owner { session: id, csrf: session.csrf.clone() })
    }

    /// The quick part of an agent's check: its address's budget, its
    /// address's wrong-token pause, and the shape of the token.
    fn agent(&self, headers: &HeaderMap, source: IpAddr) -> Result<Admit, Refusal> {
        let key = source_key(source);
        {
            let mut per_address = lock(&self.per_address);
            if per_address.len() >= REMEMBERED_SOURCES && !per_address.contains_key(&key) {
                per_address.retain(|_, w| w.started.elapsed() < RATE_WINDOW);
            }
            if per_address.len() >= REMEMBERED_SOURCES && !per_address.contains_key(&key) {
                return Err(TOO_MANY_FROM_HERE);
            }
            if !per_address.entry(key).or_insert_with(Window::new).take(self.limits.mcp_per_minute) {
                return Err(TOO_MANY_FROM_HERE);
            }
        }
        if self.dev {
            return Ok(Admit::Visitor(Visitor::Agent));
        }
        if self.paused(&self.tokens, key).is_some() {
            return Err(WRONG_TOKENS);
        }
        let Some(_) = &self.token_hash else {
            return Err(Refusal::Unauthorised("No MCP token is set on this router. Run `wickd token` on the router to make one."));
        };
        let values: Vec<&HeaderValue> = headers.get_all(header::AUTHORIZATION).collect();
        let given = match values.as_slice() {
            [one] => one.to_str().unwrap_or_default(),
            [] => "",
            _ => return Err(Refusal::Plain(StatusCode::BAD_REQUEST, "Send one Authorization header, not several.")),
        };
        // The scheme's name is case-insensitive (RFC 9110, section 11.1).
        let token = given.split_once(' ').filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer")).map(|(_, t)| t.trim());
        match token {
            Some(token) if secrets::looks_like_token(token) => Ok(Admit::Token(token.to_string())),
            _ => {
                let _ = self.count_wrong(&self.tokens, key);
                Err(Refusal::Unauthorised("The MCP token is missing or wrong."))
            }
        }
    }

    /// The slow part of an agent's check, off the web server's thread: the
    /// token against its hash (one hash at a time), then the token's own
    /// budget. Returns whether a pause began, for the journal.
    pub fn check_token(&self, source: IpAddr, token: &str) -> (Result<Visitor, Refusal>, bool) {
        let key = source_key(source);
        let Some(stored) = &self.token_hash else { return (Err(Refusal::Unauthorised("No MCP token is set on this router.")), false) };
        let right = {
            let _one_at_a_time = lock(&self.hashing);
            secrets::verify(token, stored)
        };
        if !right {
            let began = self.count_wrong(&self.tokens, key);
            return (Err(Refusal::Unauthorised("The MCP token is missing or wrong.")), began);
        }
        lock(&self.tokens).by_source.remove(&key);
        if !lock(&self.per_token).take(self.limits.mcp_per_minute) {
            return (Err(TOO_MANY_FOR_TOKEN), false);
        }
        (Ok(Visitor::Agent), false)
    }

    /// Count one wrong guess from `key`; true when that starts a pause.
    fn count_wrong(&self, guesses: &Mutex<Guesses>, key: IpAddr) -> bool {
        let mut guesses = lock(guesses);
        let failures = guesses.by_source.entry(key).or_insert(Failures { count: 0, last: Instant::now(), told: false });
        failures.count = failures.count.saturating_add(1);
        failures.last = Instant::now();
        failures.count == self.limits.tries
    }

    /// Seconds this source must still wait, if it is paused.
    fn paused(&self, guesses: &Mutex<Guesses>, key: IpAddr) -> Option<u64> {
        lock(guesses).by_source.get(&key).and_then(|f| self.pause_left(f))
    }

    fn pause_left(&self, f: &Failures) -> Option<u64> {
        if f.count < self.limits.tries {
            return None;
        }
        let doublings = (f.count - self.limits.tries).min(MOST_DOUBLINGS);
        let pause = self.limits.pause.saturating_mul(1 << doublings).min(self.limits.longest_pause);
        let left = pause.saturating_sub(f.last.elapsed());
        (!left.is_zero()).then(|| left.as_secs().max(1))
    }

    /// Does the form's CSRF token match the visitor's? Constant time.
    pub fn csrf_ok(visitor: &Visitor, form: &[(String, String)]) -> bool {
        let given = form.iter().rev().find(|(k, _)| k == "csrf").map(|(_, v)| v.as_str()).unwrap_or_default();
        let expected = visitor.csrf();
        !expected.is_empty() && secrets::same(expected.as_bytes(), given.as_bytes())
    }

    /// One login attempt from `source`. The attempt is counted (against the
    /// address and against everyone) before the password is hashed, under
    /// one lock, so attempts made at the same moment cannot slip past.
    pub fn login(&self, source: IpAddr, password: &str) -> Login {
        let key = source_key(source);
        {
            let mut guesses = lock(&self.passwords);
            if let Some(failures) = guesses.by_source.get_mut(&key) {
                if let Some(seconds) = self.pause_left(failures) {
                    let tell = !failures.told;
                    failures.told = true;
                    return Login::Paused { seconds, tell };
                }
            }
            if guesses.by_source.len() >= REMEMBERED_SOURCES && !guesses.by_source.contains_key(&key) {
                // Forget only sources that are not paused: a paused one is
                // never forgotten while it waits.
                let paused: Vec<IpAddr> = guesses.by_source.iter().filter(|(_, f)| self.pause_left(f).is_some()).map(|(k, _)| *k).collect();
                guesses.by_source.retain(|k, _| paused.contains(k));
                if guesses.by_source.len() >= REMEMBERED_SOURCES {
                    let tell = !guesses.all.told;
                    guesses.all.told = true;
                    return Login::Busy { seconds: RATE_WINDOW.as_secs(), tell };
                }
            }
            if !guesses.all.take(self.limits.attempts_per_minute) {
                let tell = !guesses.all.told;
                guesses.all.told = true;
                return Login::Busy { seconds: guesses.all.seconds_left(), tell };
            }
            let failures = guesses.by_source.entry(key).or_insert(Failures { count: 0, last: Instant::now(), told: false });
            failures.count = failures.count.saturating_add(1);
            failures.last = Instant::now();
            failures.told = false;
        }
        let right = {
            let _one_at_a_time = lock(&self.hashing);
            self.password_hash.as_deref().is_some_and(|hash| secrets::verify(password, hash))
        };
        if right {
            lock(&self.passwords).by_source.remove(&key);
            Login::Right
        } else {
            Login::Wrong
        }
    }

    /// Start a fresh session (a new id: an old cookie is never reused).
    pub fn start_session(&self) -> Result<String, String> {
        let id = secrets::token()?;
        let csrf = secrets::token()?;
        let mut sessions = lock(&self.sessions);
        let now = Instant::now();
        sessions.retain(|_, s| now.duration_since(s.last) <= self.limits.idle && now.duration_since(s.created) <= self.limits.longest);
        while sessions.len() >= self.limits.most_sessions.max(1) {
            let Some(oldest) = sessions.iter().min_by_key(|(_, s)| s.created).map(|(k, _)| k.clone()) else { break };
            sessions.remove(&oldest);
        }
        sessions.insert(id.clone(), Session { csrf, created: now, last: now });
        Ok(id)
    }

    pub fn end_session(&self, id: &str) {
        lock(&self.sessions).remove(id);
    }
}

/// Connections held open, per address. Each connection takes a [`Slot`]
/// when it opens and gives it back when it closes.
pub struct Slots {
    per_address: usize,
    held: Mutex<HashMap<IpAddr, usize>>,
}

/// One connection's place; dropped (and given back) when the connection
/// ends.
pub struct Slot {
    slots: Arc<Slots>,
    key: IpAddr,
}

impl Slots {
    pub fn new(per_address: usize) -> Arc<Slots> {
        Arc::new(Slots { per_address: per_address.max(1), held: Mutex::new(HashMap::new()) })
    }

    /// A place for one more connection from `source`, if it has one left.
    pub fn take(self: &Arc<Self>, source: IpAddr) -> Option<Slot> {
        let key = source_key(source);
        let mut held = lock(&self.held);
        let count = held.entry(key).or_insert(0);
        if *count >= self.per_address {
            return None;
        }
        *count += 1;
        Some(Slot { slots: Arc::clone(self), key })
    }

    /// Connections open now from `source`.
    #[cfg(test)]
    pub fn open(&self, source: IpAddr) -> usize {
        lock(&self.held).get(&source_key(source)).copied().unwrap_or(0)
    }

    /// Called by the web server for every new connection: take a slot, or
    /// close the connection at once (it has sent nothing yet).
    pub fn on_connect(self: &Arc<Self>, io: &dyn Any, extensions: &mut Extensions) {
        let Some(stream) = io.downcast_ref::<actix_web::rt::net::TcpStream>() else { return };
        let Ok(peer) = stream.peer_addr() else { return };
        match self.take(peer.ip()) {
            Some(slot) => {
                extensions.insert(slot);
            }
            None => close_now(stream),
        }
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut held = lock(&self.slots.held);
        if let Some(count) = held.get_mut(&self.key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                held.remove(&self.key);
            }
        }
    }
}

/// Shut a just-opened connection down both ways, through a copy of its
/// socket handle (plain `std`, no unsafe code): the web server then sees it
/// end and drops it.
fn close_now(stream: &impl std::os::fd::AsFd) {
    if let Ok(owned) = stream.as_fd().try_clone_to_owned() {
        let _ = std::net::TcpStream::from(owned).shutdown(std::net::Shutdown::Both);
    }
}

/// The middleware: admit or refuse, then harden every response.
pub async fn gate(req: ServiceRequest, next: Next<impl MessageBody>) -> Result<ServiceResponse<EitherBody<impl MessageBody>>, Error> {
    let source = req.peer_addr().map_or(IpAddr::from([0, 0, 0, 0]), |a| a.ip());
    let verdict = match req.app_data::<web::Data<Wick>>().cloned() {
        Some(wick) => {
            let first = wick.guard.admit(
                req.method(),
                req.path(),
                req.query_string(),
                req.headers(),
                req.uri().authority().map(|a| a.as_str()),
                source,
            );
            match first {
                Ok(Admit::Visitor(visitor)) => Ok(visitor),
                Ok(Admit::Token(token)) => {
                    let checking = wick.clone();
                    let checked = web::block(move || checking.guard.check_token(source, &token)).await;
                    match checked {
                        Ok((result, began)) => {
                            if began {
                                wick.life().note(&format!("wrong MCP tokens from {source}: it pauses before trying again"));
                            }
                            result
                        }
                        Err(_) => Err(Refusal::Plain(StatusCode::INTERNAL_SERVER_ERROR, "wickd could not check the token.")),
                    }
                }
                Err(refusal) => Err(refusal),
            }
        }
        None => Err(Refusal::Plain(StatusCode::INTERNAL_SERVER_ERROR, "wickd is not set up.")),
    };
    match verdict {
        Ok(visitor) => {
            req.extensions_mut().insert(visitor);
            let mut response = next.call(req).await?;
            harden(response.headers_mut());
            Ok(response.map_into_left_body())
        }
        Err(refusal) => {
            let mut response = req.into_response(refusal.response());
            harden(response.headers_mut());
            Ok(response.map_into_right_body())
        }
    }
}

/// Browser-hardening headers for every response (docs/standard.md C-08).
pub fn harden(headers: &mut HeaderMap) {
    let set = [
        ("content-security-policy", "default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("x-frame-options", "DENY"),
        ("cache-control", "no-store"),
        ("cross-origin-opener-policy", "same-origin"),
        ("cross-origin-resource-policy", "same-origin"),
    ];
    for (name, value) in set {
        headers.insert(HeaderName::from_static(name), HeaderValue::from_static(value));
    }
}

/// One cookie's value from the Cookie header(s).
pub fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_string())
        .filter(|value| value.len() <= LONGEST_TOKEN)
}

/// A `Set-Cookie` value: HttpOnly, SameSite=Strict, for the whole site.
pub fn set_cookie(name: &str, value: &str, path: &str) -> String {
    format!("{name}={value}; HttpOnly; SameSite=Strict; Path={path}")
}

pub fn clear_cookie(name: &str, path: &str) -> String {
    format!("{name}=; HttpOnly; SameSite=Strict; Path={path}; Max-Age=0")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const HERE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1));

    fn limits() -> Limits {
        Limits {
            idle: Duration::from_secs(60),
            longest: Duration::from_secs(3600),
            most_sessions: 2,
            tries: 3,
            pause: Duration::from_secs(60),
            longest_pause: Duration::from_secs(3600),
            attempts_per_minute: 1000,
            mcp_per_minute: 1000,
        }
    }

    fn guard_with(dev: bool, limits: Limits) -> Guard {
        let listen: Vec<SocketAddr> = vec!["127.0.0.1:8088".parse().unwrap_or_else(|_| SocketAddr::from(([127, 0, 0, 1], 8088)))];
        let hash = secrets::hash("copper kettle river lamp").ok();
        let token = secrets::hash(TOKEN).ok();
        Guard::new(&listen, &["router.lan".into()], hash, token, dev, limits).unwrap_or_else(|e| panic!("{e}"))
    }

    fn guard(dev: bool) -> Guard {
        guard_with(dev, limits())
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            if let Ok(value) = HeaderValue::from_str(value) {
                map.append(HeaderName::from_static(name), value);
            }
        }
        map
    }

    /// The whole guard, as the middleware runs it, from 127.0.0.1.
    fn decide(g: &Guard, method: &Method, path: &str, query: &str, h: &HeaderMap, authority: Option<&str>) -> Result<Visitor, Refusal> {
        match g.admit(method, path, query, h, authority, HERE)? {
            Admit::Visitor(visitor) => Ok(visitor),
            Admit::Token(token) => g.check_token(HERE, &token).0,
        }
    }

    fn status(result: Result<Visitor, Refusal>) -> u16 {
        match result {
            Ok(_) => 200,
            Err(response) => response.status().as_u16(),
        }
    }

    #[test]
    fn a_foreign_host_is_refused_before_anything_else() {
        let g = guard(true);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &headers(&[("host", "evil.example")]), None)), 421);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &headers(&[("host", "evil.example:8088")]), None)), 421);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &headers(&[]), None)), 421);
        let two = headers(&[("host", "127.0.0.1:8088"), ("host", "evil.example")]);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &two, None)), 421);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &headers(&[("host", "127.0.0.1:8088")]), Some("evil.example"))), 421);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &headers(&[("host", "router.lan:8088")]), None)), 200);
    }

    #[test]
    fn a_foreign_or_null_origin_is_refused_for_pages_and_mcp() {
        let g = guard(true);
        for path in ["/", "/mcp"] {
            for origin in ["http://evil.example", "null"] {
                let h = headers(&[("host", "127.0.0.1:8088"), ("origin", origin)]);
                assert_eq!(status(decide(&g, &Method::POST, path, "", &h, None)), 403, "{path} {origin}");
            }
        }
        let own = headers(&[("host", "127.0.0.1:8088"), ("origin", "http://127.0.0.1:8088")]);
        assert_eq!(status(decide(&g, &Method::POST, "/keep", "", &own, None)), 200);
    }

    #[test]
    fn a_cross_site_post_is_refused() {
        let h = headers(&[("host", "127.0.0.1:8088"), ("sec-fetch-site", "cross-site")]);
        assert_eq!(status(decide(&guard(true), &Method::POST, "/keep", "", &h, None)), 403);
    }

    #[test]
    fn pages_need_a_login_and_get_sent_to_it() {
        let g = guard(false);
        let h = headers(&[("host", "127.0.0.1:8088")]);
        assert_eq!(status(decide(&g, &Method::GET, "/c/devices", "", &h, None)), 303);
        assert_eq!(status(decide(&g, &Method::POST, "/keep", "", &h, None)), 401);
        assert_eq!(status(decide(&g, &Method::GET, "/login", "", &h, None)), 200);
        let forged = headers(&[("host", "127.0.0.1:8088"), ("cookie", "wick_session=0123")]);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &forged, None)), 303);
    }

    #[test]
    fn a_session_lets_its_owner_in_until_it_ends() {
        let g = guard(false);
        let id = g.start_session().unwrap_or_default();
        let h = headers(&[("host", "127.0.0.1:8088"), ("cookie", &format!("theme=dark; wick_session={id}"))]);
        assert!(matches!(decide(&g, &Method::GET, "/", "", &h, None), Ok(Visitor::Owner { .. })));
        g.end_session(&id);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &h, None)), 303);
    }

    #[test]
    fn mcp_needs_the_bearer_token_in_the_header() {
        let g = guard(false);
        let call = |extra: &[(&'static str, &str)], query: &str| {
            let mut pairs = vec![("host", "127.0.0.1:8088")];
            pairs.extend_from_slice(extra);
            status(decide(&g, &Method::POST, "/mcp", query, &headers(&pairs), None))
        };
        let right = format!("Bearer {TOKEN}");
        assert_eq!(call(&[], ""), 401);
        assert_eq!(call(&[("authorization", "Bearer wrong")], ""), 401);
        assert_eq!(call(&[("authorization", &right)], ""), 200);
        assert_eq!(call(&[("authorization", &format!("bearer {TOKEN}"))], ""), 200, "the scheme's name is case-insensitive");
        assert_eq!(call(&[("authorization", &right), ("authorization", &right)], ""), 400, "two Authorization headers");
        assert_eq!(call(&[], &format!("access_token={TOKEN}")), 400);
        assert_eq!(call(&[("cookie", &format!("token={TOKEN}"))], ""), 401);
    }

    #[test]
    fn a_stranger_flooding_mcp_cannot_use_up_the_agents_calls() {
        let g = guard_with(false, Limits { mcp_per_minute: 5, ..limits() });
        let stranger: IpAddr = [10, 77, 0, 66].into();
        let agent: IpAddr = [10, 77, 0, 2].into();
        let h = headers(&[("host", "127.0.0.1:8088")]);
        for _ in 0..20 {
            let _ = g.admit(&Method::POST, "/mcp", "", &h, None, stranger);
        }
        assert_eq!(g.admit(&Method::POST, "/mcp", "", &h, None, stranger), Err(TOO_MANY_FROM_HERE));
        let with_token = headers(&[("host", "127.0.0.1:8088"), ("authorization", &format!("Bearer {TOKEN}"))]);
        let admitted = g.admit(&Method::POST, "/mcp", "", &with_token, None, agent);
        assert!(matches!(admitted, Ok(Admit::Token(_))), "the agent's own address still has its calls");
        assert!(g.check_token(agent, TOKEN).0.is_ok(), "and the token its budget");
    }

    #[test]
    fn a_token_that_is_not_shaped_like_one_is_refused_without_hashing() {
        let g = guard(false);
        let h = headers(&[("host", "127.0.0.1:8088"), ("authorization", "Bearer short")]);
        let started = Instant::now();
        assert_eq!(g.admit(&Method::POST, "/mcp", "", &h, None, HERE), Err(Refusal::Unauthorised("The MCP token is missing or wrong.")));
        assert!(started.elapsed() < Duration::from_millis(5), "no Argon2 hash ran");
    }

    #[test]
    fn wrong_tokens_from_one_address_pause_it_before_any_hash() {
        let g = guard(false);
        let wrong = "f".repeat(64);
        for _ in 0..3 {
            let _ = g.check_token(HERE, &wrong);
        }
        let h = headers(&[("host", "127.0.0.1:8088"), ("authorization", &format!("Bearer {TOKEN}"))]);
        assert_eq!(g.admit(&Method::POST, "/mcp", "", &h, None, HERE), Err(WRONG_TOKENS));
    }

    #[test]
    fn csrf_tokens_must_match_exactly() {
        let owner = Visitor::Owner { session: "s".into(), csrf: "abc".into() };
        let form = |v: &str| vec![("csrf".to_string(), v.to_string())];
        assert!(Guard::csrf_ok(&owner, &form("abc")));
        assert!(!Guard::csrf_ok(&owner, &form("abd")));
        assert!(!Guard::csrf_ok(&owner, &[]));
        assert!(!Guard::csrf_ok(&Visitor::Public, &form("")));
    }

    #[test]
    fn wrong_passwords_pause_that_address_only() {
        let g = guard(false);
        let attacker: IpAddr = [10, 77, 0, 66].into();
        let owner: IpAddr = [10, 77, 0, 2].into();
        for _ in 0..3 {
            assert_eq!(g.login(attacker, "guess guess guess guess"), Login::Wrong);
        }
        assert!(matches!(g.login(attacker, "copper kettle river lamp"), Login::Paused { seconds, tell: true } if seconds > 50));
        assert!(matches!(g.login(attacker, "x"), Login::Paused { tell: false, .. }), "the pause is told once");
        assert_eq!(g.login(owner, "copper kettle river lamp"), Login::Right);
    }

    #[test]
    fn attempts_at_the_same_moment_cannot_slip_past_the_count() {
        let g = Arc::new(guard(false));
        let workers: Vec<_> = (0..12)
            .map(|_| {
                let g = Arc::clone(&g);
                std::thread::spawn(move || g.login([10, 77, 0, 66].into(), "guess guess guess guess"))
            })
            .collect();
        let results: Vec<Login> = workers.into_iter().filter_map(|w| w.join().ok()).collect();
        assert_eq!(results.iter().filter(|r| **r == Login::Wrong).count(), 3, "exactly login_tries passwords were hashed");
    }

    #[test]
    fn all_addresses_together_get_only_a_few_attempts_a_minute() {
        let g = guard_with(false, Limits { attempts_per_minute: 4, ..limits() });
        for n in 0..4u8 {
            assert_eq!(g.login([10, 77, 1, n].into(), "guess guess guess guess"), Login::Wrong);
        }
        assert!(matches!(g.login([10, 77, 2, 9].into(), "copper kettle river lamp"), Login::Busy { tell: true, .. }));
    }

    #[test]
    fn an_ipv6_device_counts_as_its_whole_64() {
        let a: IpAddr = "fd00:1:2:3::1".parse().unwrap_or(HERE);
        let b: IpAddr = "fd00:1:2:3:ffff::9".parse().unwrap_or(HERE);
        assert_eq!(source_key(a), source_key(b));
        let g = guard(false);
        for _ in 0..3 {
            let _ = g.login(a, "guess guess guess guess");
        }
        assert!(matches!(g.login(b, "guess"), Login::Paused { .. }));
    }

    #[test]
    fn sessions_are_capped() {
        let g = guard(false);
        let first = g.start_session().unwrap_or_default();
        let _ = g.start_session();
        let _ = g.start_session();
        let h = headers(&[("host", "127.0.0.1:8088"), ("cookie", &format!("wick_session={first}"))]);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &h, None)), 303, "the oldest session ended");
    }

    #[test]
    fn one_address_holds_only_a_few_connections() {
        let slots = Slots::new(2);
        let one = slots.take(HERE);
        let two = slots.take(HERE);
        assert!(one.is_some() && two.is_some() && slots.take(HERE).is_none());
        assert!(slots.take([10, 77, 0, 2].into()).is_some(), "another address is not affected");
        drop(one);
        assert_eq!(slots.open(HERE), 1);
        assert!(slots.take(HERE).is_some(), "a closed connection gives its place back");
    }

    #[test]
    fn a_connection_over_the_limit_is_closed_before_it_sends_anything() {
        use std::io::Read;
        let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else { return };
        let Ok(address) = listener.local_addr() else { return };
        let Ok(mut client) = std::net::TcpStream::connect(address) else { return };
        let Ok((server_side, _)) = listener.accept() else { return };
        close_now(&server_side);
        let _ = client.set_read_timeout(Some(Duration::from_secs(2)));
        let mut buffer = [0u8; 1];
        assert!(matches!(client.read(&mut buffer), Ok(0)), "the client sees the connection end");
    }
}
