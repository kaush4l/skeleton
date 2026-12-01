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
//!    another site (`Sec-Fetch-Site: cross-site`) is refused too, and so is
//!    one with no Origin whose `Referer` is another site's page.
//! 3. **Who is asking.** Public: the login page, the stylesheet and the
//!    countdown script. `/mcp`: a bearer token in the `Authorization`
//!    header only (never in the address or a cookie), compared through its
//!    Argon2 hash. Each token has a name and a scope (docs/standard.md
//!    D-03); its first characters pick the one hash to check, so a wrong
//!    token costs one hash, not one per token. The right token is hashed
//!    once: later calls are checked against a keyed proof of it kept in
//!    memory ([`secrets::proof`]), dropped when the token is revoked, so an
//!    agent's calls do not each take 19 MiB (black-box H1). `/api/...`: a login or a
//!    token. Everything else: a login (a session cookie). With `--dev`
//!    (simulated machine only) the login and the token are skipped, and
//!    every page says so.
//!
//! **Logins** remember where they came from and are good only from there
//! ([`place`]: a browser hands its cookie to every port of the router's
//! name, ARCH-23), and when the password was last
//! given ([`Guard::fresh`]): applying a high-impact change from a page asks
//! for it again after the `reauth_window_minutes` parameter
//! (docs/standard.md C-12). The password and the tokens can change while
//! wickd runs (the Admin access page, `account.rs`).
//!
//! Then every response, refusals included, gets the browser-hardening
//! headers ([`harden`]).
//!
//! **Over TLS** (`tls.rs`; wickd serves over TLS or not at all, decided
//! once at start, [`serve_over_tls`]): the Origin must be `https://`, the
//! session cookie is `__Host-wick_session` and the login cookie
//! `__Secure-wick_login`, both `Secure` (a browser then never sends them
//! over plain HTTP, and no page on another name can set them), and every
//! answer carries `Strict-Transport-Security`.
//!
//! **How often** (docs/standard.md C-06, D-13, L-02). One device must never
//! be able to lock out the owner or the owner's agent:
//!
//! - **Who may connect at all** ([`Peers`], docs/judging WB2-02): only
//!   loopback, the home networks wickd listens on, and Tailscale's
//!   addresses when wickd listens on Tailscale. Linux accepts a packet for
//!   a home address on any interface, so a host on the uplink could route
//!   one to the admin page; its connection is closed as it opens (the
//!   gatekeeper's firewall table is the first lock, this is the second).
//! - **Connections**: each address may hold a few connections at once
//!   ([`Slots`]); more are closed as they open, so one device cannot use up
//!   every connection. A connection that does not send its first line and
//!   headers quickly is closed by the server (the
//!   `request_timeout_seconds` parameter), and a request whose body does
//!   not arrive whole within `body_timeout_seconds` is refused with 408
//!   (docs/judging WB2-08), so a slow sender cannot hold a slot for long.
//! - **Passwords** ([`Guard::login`]): each attempt is counted *before* its
//!   password is hashed, under one lock, so many attempts at once cannot slip
//!   past the count. After a few wrong ones an address pauses (an IPv6
//!   address counts as its whole /64, which one device can fill), doubling up
//!   to the longest pause; on top, all addresses together get a few attempts
//!   a minute: one bucket for addresses that guessed wrong, another for
//!   addresses with no wrong guess, and none for an address the right
//!   password came from before (black-box BB-2: a guesser who spends the
//!   first bucket cannot keep the owner out, standard C-06). A paused address is never forgotten while it is paused, and
//!   when too many addresses are being remembered a new one waits instead.
//!   Only one Argon2 hash runs at a time, so a crowd cannot fill the memory.
//!   The right password from another address still works once its pause or
//!   the minute is over, so nobody locks the owner out for good.
//! - **The agent's token** ([`Guard::check_token`]): every request to
//!   `/mcp` or the API counts against its own address; only requests that
//!   carry the right token count against that token's own budget (one
//!   budget per token), so a stranger's flood cannot use up an agent's
//!   calls. A token that does not even look like one is refused without
//!   hashing, and an address that sends wrong tokens pauses like a password
//!   guesser; while it pauses, a token that starts with a known token's
//!   first characters is still checked, so an agent sharing the address
//!   with a guesser keeps working (the other 224 bits cannot be guessed).
//!   The token is checked off the web server's thread.
//! - **`localhost`** is a name only this machine should use: a request
//!   naming it is accepted only from a loopback address.
//!
//! A pause or a flood is written to the journal once, not once per request,
//! whatever started it (a wrong token, or one not shaped like a token).

use std::any::Any;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use actix_web::body::{EitherBody, MessageBody};
use actix_web::dev::{Extensions, ServiceRequest, ServiceResponse};
use actix_web::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use actix_web::http::{Method, StatusCode};
use actix_web::middleware::Next;
use actix_web::{web, Error, HttpMessage, HttpResponse};
use wick_router::journal::{Journal, NO_PLAN};

use crate::config::{Scope, TokenEntry};
use crate::secrets;
use crate::Wick;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

pub const SESSION_COOKIE: &str = "wick_session";
pub const LOGIN_COOKIE: &str = "wick_login";

/// wickd serves over TLS (set once at start, before any request).
static OVER_TLS: AtomicBool = AtomicBool::new(false);

/// From now on every listener speaks TLS: cookies become `Secure` with the
/// `__Host-` or `__Secure-` prefix, Origins are `https://`, and HSTS is
/// sent. Called once at start, before the web server runs.
pub fn serve_over_tls() {
    OVER_TLS.store(true, Ordering::SeqCst);
}

fn over_tls() -> bool {
    OVER_TLS.load(Ordering::SeqCst)
}

/// How long a browser remembers to use HTTPS only (HSTS), in seconds: one
/// year, the usual value.
const HSTS_SECONDS: u32 = 31_536_000;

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
    /// An agent with an MCP token: the token's name and what it may do.
    Agent { token: String, scope: Scope },
    /// Nobody yet (the login page, the stylesheet).
    Public,
}

/// The name the one unnamed token of older versions is listed under.
pub const FIRST_TOKEN: &str = "first-token";

/// How many of a token's first characters tell it apart (not secret: the
/// other 224 random bits stay unknown).
pub const TOKEN_ID_LENGTH: usize = 8;

/// One token the guard accepts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub name: String,
    /// The token's first characters; empty for the unnamed older token.
    pub id: String,
    pub hash: String,
    pub scope: Scope,
    pub created: String,
}

impl Token {
    pub fn from_entry(entry: &TokenEntry) -> Token {
        Token {
            name: entry.name.clone(),
            id: entry.id.clone(),
            hash: entry.hash.clone(),
            scope: entry.scope,
            created: entry.created.clone(),
        }
    }

    /// As `wickd.json` keeps it.
    pub fn entry(&self) -> TokenEntry {
        TokenEntry {
            name: self.name.clone(),
            id: self.id.clone(),
            hash: self.hash.clone(),
            scope: self.scope,
            created: self.created.clone(),
        }
    }
}

/// One login, as the Admin access page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenLogin {
    pub from: IpAddr,
    pub age: Duration,
    pub idle: Duration,
    pub this_one: bool,
    pub fresh: bool,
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
    /// A session cookie sent from another place than the login's (ARCH-23):
    /// a page that says why, with the way to log in again. `first` is true
    /// the first time for this session, when the journal gets its line.
    Elsewhere { made_from: IpAddr, first: bool },
}

impl Refusal {
    pub fn status(&self) -> StatusCode {
        match self {
            Refusal::Plain(status, _) => *status,
            Refusal::ToLogin => StatusCode::SEE_OTHER,
            Refusal::Unauthorised(_) => StatusCode::UNAUTHORIZED,
            Refusal::Elsewhere { .. } => StatusCode::FORBIDDEN,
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
            Refusal::Elsewhere { .. } => response.content_type("text/plain; charset=utf-8").body(ELSEWHERE_SAYS),
        }
    }

    /// The response for a request to `path`, in the asker's shape (BB-L4):
    /// an agent at `/mcp` gets every refusal as a JSON-RPC error (its client
    /// reads JSON), the API `{"error"}`, a person a page; and a 429 says
    /// when to try again (`Retry-After`, the rate window's minute), as the
    /// black-box research found missing.
    pub fn response_to(&self, path: &str) -> HttpResponse {
        let mut response = match self {
            Refusal::Plain(status, says) => plain_for(Asker::of(path), *status, says),
            Refusal::ToLogin => HttpResponse::SeeOther().insert_header((header::LOCATION, login_then(path))).finish(),
            Refusal::Unauthorised(_) => self.response(),
            Refusal::Elsewhere { .. } => match Asker::of(path) {
                Asker::Person => elsewhere_page(path),
                asker => plain_for(asker, StatusCode::FORBIDDEN, ELSEWHERE_SAYS),
            },
        };
        if self.status() == StatusCode::TOO_MANY_REQUESTS {
            response.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        }
        response
    }
}

/// Who asks, told by the path alone, so every refusal can be answered in
/// the shape its asker reads (A174).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// An agent at `/mcp`: a JSON-RPC error.
    Agent,
    /// A program under `/api/`: `{"error": …}`.
    Program,
    /// A person in a browser: a page.
    Person,
}

impl Asker {
    pub fn of(path: &str) -> Asker {
        match path {
            "/mcp" => Asker::Agent,
            "/api" => Asker::Program,
            _ if path.starts_with("/api/") => Asker::Program,
            _ => Asker::Person,
        }
    }
}

/// A refusal in plain words, in the asker's shape (A174): what the guard
/// refuses, and what the web layer refuses for its own reasons
/// (`steady.rs`).
pub fn plain_for(asker: Asker, status: StatusCode, says: &str) -> HttpResponse {
    match asker {
        Asker::Agent => {
            HttpResponse::build(status).json(serde_json::json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32000, "message": says}}))
        }
        Asker::Program => HttpResponse::build(status).json(serde_json::json!({ "error": says })),
        Asker::Person => crate::pages::bare_refusal(status, says),
    }
}

/// The query word that carries the page asked for to the login page
/// (UI-11); the login handler goes there after a good login, after
/// checking it with [`own_page`] again.
pub const NEXT: &str = "next";

/// Is this one of wickd's own pages to go back to after logging in: a
/// path that starts with one `/`, made only of letters, digits and
/// `/ - _ .`, with no `..`, and not the login page itself? Anything else
/// (another site, `//evil`, `/\evil`, an encoded character) is refused,
/// so the login page can never send the browser elsewhere.
pub fn own_page(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && path != "/"
        && path.len() <= LONGEST_TOKEN
        && !path.contains("..")
        && path != "/login"
        && path.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
}

/// Where a logged-out request for `asked` is sent: the login page, with
/// the page asked for when it is one of wickd's own.
pub fn login_then(asked: &str) -> String {
    if own_page(asked) {
        format!("/login?{NEXT}={asked}")
    } else {
        "/login".to_string()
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
const BODY_TOO_SLOW: Refusal =
    Refusal::Plain(StatusCode::REQUEST_TIMEOUT, "The request's body did not arrive in time (body_timeout_seconds).");
const BODY_TOO_BIG: Refusal = Refusal::Plain(StatusCode::PAYLOAD_TOO_LARGE, "The request is larger than wickd reads (request_limit_kib).");
/// What a DD-WRT import over its limit is told: the importer's own limit,
/// which is not `request_limit_kib` (BB-15).
pub const IMPORT_TOO_BIG_SAYS: &str =
    "A DD-WRT settings file is read up to 1 MiB, with room for the form around it; this one is larger. Nothing was done.";
const IMPORT_TOO_BIG: Refusal = Refusal::Plain(StatusCode::PAYLOAD_TOO_LARGE, IMPORT_TOO_BIG_SAYS);
const BODY_BROKEN: Refusal = Refusal::Plain(StatusCode::BAD_REQUEST, "The request's body could not be read.");

/// The guard's limits, from the server parameters.
#[derive(Clone, Debug)]
pub struct Limits {
    pub idle: Duration,
    pub longest: Duration,
    /// How long the password counts as just given (re-authentication).
    pub fresh: Duration,
    pub most_sessions: usize,
    pub tries: u32,
    pub pause: Duration,
    pub longest_pause: Duration,
    pub attempts_per_minute: u32,
    pub mcp_per_minute: u32,
    /// How long a request's body may take to arrive, once its head has.
    pub body_time: Duration,
    /// The most bytes a request's body may hold.
    pub body_most: usize,
}

struct Session {
    csrf: String,
    created: Instant,
    last: Instant,
    /// Where the login came from, as the Admin access page lists it; the
    /// session is good only from the same [`place`] (ARCH-23).
    source: IpAddr,
    /// When the password was last given (the login, or a confirmation).
    confirmed: Instant,
    /// Whether a use from another place was journaled: one line a session,
    /// however often it is tried.
    told_elsewhere: bool,
}

/// What a request's session cookie comes to.
enum Cookie {
    /// No cookie, or no live session by that id.
    Absent,
    Owner(Visitor),
    /// A live session, sent from another place than its login's.
    Elsewhere {
        id: String,
        made_from: IpAddr,
    },
}

/// What a session refused for its place is told (ARCH-23).
pub const ELSEWHERE_SAYS: &str =
    "This login was made from another address, and a login is good only from the address it was made from. Log in again from here.";

/// The place a session is tied to (ARCH-23, P-42). A cookie is no proof of
/// where it is sent from: a browser hands it to every door of the router's
/// name, so a service answering there could replay it. Tying the session
/// to where its login came from stops that. The same place is:
/// - an IPv4 address, itself (an IPv4 address carried in IPv6 counts as
///   that address);
/// - an IPv6 address, by its /64: a phone makes new privacy addresses
///   inside its /64 through the day, and must not be logged out for that;
/// - every loopback address, one place: 127.0.0.1 and ::1 are one machine.
///
/// Many devices behind one address (a relay, a mesh node that translates)
/// are one place; there the cookie alone tells them apart, as before. A
/// browser that moves between IPv4 and IPv6, or to another network, logs
/// in again, and its first session lives on until it ends.
fn place(address: IpAddr) -> IpAddr {
    let key = source_key(address);
    if address.is_loopback() || key.is_loopback() {
        IpAddr::from([127, 0, 0, 1])
    } else {
        key
    }
}

/// The page a person sees when the session is refused for its place: why,
/// and the login form one click away, coming back to the page asked for.
fn elsewhere_page(path: &str) -> HttpResponse {
    let head = crate::html::bare_page_start("Log in again", None, "");
    let login = login_then(path);
    let body = format!("{head}<div class=\"frame simple login\"><main id=\"main\"><section class=\"card\"><h1>Log in again</h1><p role=\"alert\">{ELSEWHERE_SAYS}</p><p><a class=\"button primary\" href=\"{login}\">Log in</a></p></section></main></div></body></html>");
    HttpResponse::Forbidden().content_type("text/html; charset=utf-8").body(body)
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
    /// Attempts this minute from addresses that already guessed wrong.
    all: Window,
    /// Attempts this minute from addresses with no wrong guess remembered:
    /// a bucket of their own, so a guesser who spent `all` cannot keep the
    /// owner out from a clean address (black-box BB-2, standard C-06).
    clean: Window,
    /// Addresses the right secret came from, and when: held by neither
    /// bucket (their own pause still holds). At most
    /// [`REMEMBERED_SOURCES`]; the oldest is forgotten first.
    known: HashMap<IpAddr, Instant>,
}

pub struct Guard {
    hosts: Vec<String>,
    /// Requests come over TLS: Origins are `https://`.
    tls: bool,
    password_hash: Mutex<Option<String>>,
    tokens: Mutex<Vec<Token>>,
    dev: bool,
    dev_csrf: String,
    limits: Limits,
    sessions: Mutex<HashMap<String, Session>>,
    passwords: Mutex<Guesses>,
    wrong_tokens: Mutex<Guesses>,
    /// Agent requests per address this minute.
    per_address: Mutex<HashMap<IpAddr, Window>>,
    /// Requests with the right token this minute, per token name.
    per_token: Mutex<HashMap<String, Window>>,
    /// Held while an Argon2 hash runs: one at a time (each takes 19 MiB).
    hashing: Mutex<()>,
    /// Tokens already checked against their Argon2 hash, by that hash: a
    /// keyed proof of each ([`secrets::proof`], black-box H1). At most one
    /// per token the guard accepts; a revoked or remade token's goes.
    proven: Mutex<HashMap<String, [u8; secrets::PROOF_BYTES]>>,
    /// The key of those proofs: random, made at start, never written.
    proof_key: [u8; secrets::PROOF_BYTES],
    /// Argon2 runs for tokens since start (the tests count them).
    token_hashes: std::sync::atomic::AtomicUsize,
    /// Where pauses are written (none in tests).
    journal: Option<Journal>,
}

/// Which addresses may connect at all (docs/judging WB2-02): loopback,
/// the networks of the home addresses wickd listens on, and Tailscale's
/// ranges when wickd listens on a Tailscale address.
#[derive(Clone, Debug, Default)]
pub struct Peers {
    /// Each home listen address with its prefix length (`10.77.0.1/24`).
    home: Vec<(IpAddr, u8)>,
    tailscale: bool,
}

/// Tailscale's IPv4 range (RFC 6598 shared space, 100.64.0.0/10) and its
/// IPv6 range (fd7a:115c:a1e0::/48).
const TAILSCALE_V4: (IpAddr, u8) = (IpAddr::V4(std::net::Ipv4Addr::new(100, 64, 0, 0)), 10);
const TAILSCALE_V6: (IpAddr, u8) = (IpAddr::V6(Ipv6Addr::new(0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 0)), 48);

impl Peers {
    /// `home`: the home listen addresses with their prefix lengths;
    /// `tailscale`: wickd listens on a Tailscale address.
    pub fn new(home: Vec<(IpAddr, u8)>, tailscale: bool) -> Peers {
        Peers { home, tailscale }
    }

    /// May this address connect?
    pub fn allows(&self, peer: IpAddr) -> bool {
        let peer = match peer {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(peer, IpAddr::V4),
            v4 => v4,
        };
        peer.is_loopback()
            || self.home.iter().any(|&(network, length)| inside(peer, network, length))
            || (self.tailscale && is_tailscale(peer))
    }
}

/// Is this one of Tailscale's addresses (100.64.0.0/10 or
/// fd7a:115c:a1e0::/48)?
pub fn is_tailscale(address: IpAddr) -> bool {
    [TAILSCALE_V4, TAILSCALE_V6].iter().any(|&(network, length)| inside(address, network, length))
}

/// Is `address` inside `network/length`? (Both of one family.)
fn inside(address: IpAddr, network: IpAddr, length: u8) -> bool {
    match (address, network) {
        (IpAddr::V4(a), IpAddr::V4(n)) => {
            let mask = u32::MAX.checked_shl(32 - u32::from(length.min(32))).unwrap_or(0);
            u32::from(a) & mask == u32::from(n) & mask
        }
        (IpAddr::V6(a), IpAddr::V6(n)) => {
            let mask = u128::MAX.checked_shl(128 - u32::from(length.min(128))).unwrap_or(0);
            u128::from(a) & mask == u128::from(n) & mask
        }
        _ => false,
    }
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
        tokens: Vec<Token>,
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
        let guesses = || Mutex::new(Guesses { by_source: HashMap::new(), all: Window::new(), clean: Window::new(), known: HashMap::new() });
        Ok(Guard {
            hosts,
            tls: false,
            password_hash: Mutex::new(password_hash),
            tokens: Mutex::new(tokens),
            dev,
            dev_csrf: secrets::token()?,
            limits,
            sessions: Mutex::new(HashMap::new()),
            passwords: guesses(),
            wrong_tokens: guesses(),
            per_address: Mutex::new(HashMap::new()),
            per_token: Mutex::new(HashMap::new()),
            hashing: Mutex::new(()),
            proven: Mutex::new(HashMap::new()),
            proof_key: secrets::proof_key()?,
            token_hashes: std::sync::atomic::AtomicUsize::new(0),
            journal: None,
        })
    }

    /// Requests come over TLS (an Origin must then be `https://`).
    pub fn over_tls(mut self, tls: bool) -> Guard {
        self.tls = tls;
        self
    }

    /// Write pauses to this journal.
    pub fn with_journal(mut self, journal: Journal) -> Guard {
        self.journal = Some(journal);
        self
    }

    /// Write one line about a pause or a flood.
    fn tell(&self, what: &str) {
        if let Some(journal) = &self.journal {
            let _ = journal.note(NO_PLAN, what);
        }
    }

    pub fn dev(&self) -> bool {
        self.dev
    }

    /// How long a body may take, and how big it may be.
    pub fn body_limits(&self) -> (Duration, usize) {
        (self.limits.body_time, self.limits.body_most)
    }

    pub fn has_password(&self) -> bool {
        lock(&self.password_hash).is_some()
    }

    /// Use a new password hash from now on (the old one stops working).
    pub fn set_password_hash(&self, hash: String) {
        *lock(&self.password_hash) = Some(hash);
    }

    /// Every token the guard accepts, as the page lists them (no hash
    /// leaves `wickd.json` and memory except through [`Token::entry`]).
    pub fn tokens(&self) -> Vec<Token> {
        lock(&self.tokens).clone()
    }

    /// Accept one more token, from now on.
    pub fn add_token(&self, token: Token) {
        lock(&self.tokens).push(token);
    }

    /// Stop accepting a token, from the next request on. False when there
    /// was none by that name.
    pub fn revoke_token(&self, name: &str) -> bool {
        let mut tokens = lock(&self.tokens);
        let before = tokens.len();
        tokens.retain(|t| t.name != name);
        lock(&self.proven).retain(|hash, _| tokens.iter().any(|t| t.hash == *hash));
        tokens.len() != before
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
        if host.starts_with("localhost:") && !source.is_loopback() {
            return Err(FOREIGN_HOST);
        }
        let scheme = if self.tls { "https" } else { "http" };
        let own = format!("{scheme}://{host}");
        if let Some(origin) = headers.get(header::ORIGIN) {
            let origin = origin.to_str().unwrap_or_default().to_lowercase();
            if origin != own {
                return Err(FOREIGN_SITE);
            }
        } else if method != Method::GET && method != Method::HEAD {
            // No Origin: a changing request's Referer, when it has one,
            // must be this router's own page (standard C-02; black-box
            // BB-9). With neither, it is a script like curl: the CSRF token
            // or the bearer token still decides.
            if let Some(referer) = headers.get(header::REFERER) {
                let referer = referer.to_str().unwrap_or_default().to_lowercase();
                let same = referer.strip_prefix(&own).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']));
                if !same {
                    return Err(FOREIGN_SITE);
                }
            }
        }
        let cross_site = headers.get("sec-fetch-site").is_some_and(|v| v.as_bytes() == b"cross-site");
        if cross_site && method != Method::GET {
            return Err(FOREIGN_SITE);
        }
        let cookie = self.owner_from_cookie(headers, source);
        if matches!(path, "/login" | "/style.css" | "/keep.js") {
            // A session from another place gets the login form here, so
            // its refusal never sends the browser round in a loop.
            return Ok(Admit::Visitor(if let Cookie::Owner(owner) = cookie { owner } else { Visitor::Public }));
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
        if path.starts_with("/api/") {
            if let Cookie::Owner(owner) = cookie {
                return Ok(Admit::Visitor(owner));
            }
            return self.agent(headers, source);
        }
        match cookie {
            Cookie::Owner(owner) => return Ok(Admit::Visitor(owner)),
            Cookie::Elsewhere { id, made_from } => return Err(self.refuse_elsewhere(&id, made_from)),
            Cookie::Absent => {}
        }
        if method == Method::GET {
            return Err(Refusal::ToLogin);
        }
        Err(Refusal::Plain(StatusCode::UNAUTHORIZED, "Log in first."))
    }

    fn owner_from_cookie(&self, headers: &HeaderMap, source: IpAddr) -> Cookie {
        if self.dev {
            return Cookie::Owner(Visitor::Owner { session: "dev".into(), csrf: self.dev_csrf.clone() });
        }
        let Some(id) = cookie_for(self.tls, headers, SESSION_COOKIE) else { return Cookie::Absent };
        let mut sessions = lock(&self.sessions);
        let Some(session) = sessions.get_mut(&id) else { return Cookie::Absent };
        let now = Instant::now();
        if now.duration_since(session.last) > self.limits.idle || now.duration_since(session.created) > self.limits.longest {
            sessions.remove(&id);
            return Cookie::Absent;
        }
        if place(session.source) != place(source) {
            // Not a use: the session's idle time is not renewed from here.
            return Cookie::Elsewhere { id, made_from: session.source };
        }
        session.last = now;
        Cookie::Owner(Visitor::Owner { session: id, csrf: session.csrf.clone() })
    }

    /// The refusal for session `id` used from another place, journaled the
    /// first time only (the line is written off the web server's thread).
    fn refuse_elsewhere(&self, id: &str, made_from: IpAddr) -> Refusal {
        let first = lock(&self.sessions).get_mut(id).is_some_and(|s| !std::mem::replace(&mut s.told_elsewhere, true));
        Refusal::Elsewhere { made_from, first }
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
            return Ok(Admit::Visitor(Visitor::Agent { token: "dev".into(), scope: Scope::Apply }));
        }
        let given = bearer(headers)?;
        if self.paused(&self.wrong_tokens, key).is_some() && !self.names_a_known_token(given.unwrap_or_default()) {
            return Err(WRONG_TOKENS);
        }
        if lock(&self.tokens).is_empty() {
            return Err(Refusal::Unauthorised(
                "No MCP token is set on this router. Make one on the Admin access page, or run `wickd token` on the router.",
            ));
        }
        match given {
            Some(token) if secrets::looks_like_token(token) => Ok(Admit::Token(token.to_string())),
            _ => {
                if self.count_wrong(&self.wrong_tokens, key) {
                    self.tell(&format!("wrong MCP tokens from {source}: it pauses before trying again"));
                }
                Err(Refusal::Unauthorised("The MCP token is missing or wrong."))
            }
        }
    }

    /// Does this start with a known token's first characters? Such a token
    /// is checked even while its address pauses (see the file header).
    fn names_a_known_token(&self, token: &str) -> bool {
        secrets::looks_like_token(token) && lock(&self.tokens).iter().any(|t| !t.id.is_empty() && token.starts_with(&t.id))
    }

    /// The slow part of an agent's check, off the web server's thread: the
    /// token against its hash (one hash at a time), then the token's own
    /// budget. Returns whether a pause began, for the journal.
    pub fn check_token(&self, source: IpAddr, token: &str) -> (Result<Visitor, Refusal>, bool) {
        let key = source_key(source);
        // The token's first characters pick its entry; the older unnamed
        // token has no id and is tried when no named one matches.
        let candidates: Vec<Token> = {
            let tokens = lock(&self.tokens);
            let named: Vec<Token> = tokens.iter().filter(|t| !t.id.is_empty() && token.starts_with(&t.id)).cloned().collect();
            if named.is_empty() {
                tokens.iter().filter(|t| t.id.is_empty()).cloned().collect()
            } else {
                named
            }
        };
        let proof = secrets::proof(&self.proof_key, token);
        let found = candidates.into_iter().find(|candidate| {
            let proven = lock(&self.proven).get(&candidate.hash).is_some_and(|known| secrets::same(known, &proof));
            if proven {
                return true;
            }
            let right = {
                let _one_at_a_time = lock(&self.hashing);
                self.token_hashes.fetch_add(1, Ordering::Relaxed);
                secrets::verify(token, &candidate.hash)
            };
            if right {
                let current = lock(&self.tokens);
                // Only a token still accepted keeps its proof (one revoked
                // while its hash ran is not remembered).
                if current.iter().any(|t| t.hash == candidate.hash) {
                    lock(&self.proven).insert(candidate.hash.clone(), proof);
                }
            }
            right
        });
        let Some(found) = found else {
            let began = self.count_wrong(&self.wrong_tokens, key);
            return (Err(Refusal::Unauthorised("The MCP token is missing or wrong.")), began);
        };
        lock(&self.wrong_tokens).by_source.remove(&key);
        let within = lock(&self.per_token).entry(found.name.clone()).or_insert_with(Window::new).take(self.limits.mcp_per_minute);
        if !within {
            return (Err(TOO_MANY_FOR_TOKEN), false);
        }
        (Ok(Visitor::Agent { token: found.name, scope: found.scope }), false)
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
            if !guesses.known.contains_key(&key) {
                let failing = guesses.by_source.get(&key).is_some_and(|f| f.count > 0);
                let bucket = if failing { &mut guesses.all } else { &mut guesses.clean };
                if !bucket.take(self.limits.attempts_per_minute) {
                    let tell = !bucket.told;
                    bucket.told = true;
                    return Login::Busy { seconds: bucket.seconds_left(), tell };
                }
            }
            let failures = guesses.by_source.entry(key).or_insert(Failures { count: 0, last: Instant::now(), told: false });
            failures.count = failures.count.saturating_add(1);
            failures.last = Instant::now();
            failures.told = false;
        }
        let hash = lock(&self.password_hash).clone();
        let right = {
            let _one_at_a_time = lock(&self.hashing);
            hash.as_deref().is_some_and(|hash| secrets::verify(password, hash))
        };
        if right {
            let mut guesses = lock(&self.passwords);
            guesses.by_source.remove(&key);
            if guesses.known.len() >= REMEMBERED_SOURCES && !guesses.known.contains_key(&key) {
                if let Some(oldest) = guesses.known.iter().min_by_key(|(_, at)| **at).map(|(k, _)| *k) {
                    guesses.known.remove(&oldest);
                }
            }
            guesses.known.insert(key, Instant::now());
            Login::Right
        } else {
            Login::Wrong
        }
    }

    /// Start a fresh session (a new id: an old cookie is never reused) for
    /// a login from `source`.
    pub fn start_session(&self, source: IpAddr) -> Result<String, String> {
        let id = secrets::token()?;
        let csrf = secrets::token()?;
        let mut sessions = lock(&self.sessions);
        let now = Instant::now();
        sessions.retain(|_, s| now.duration_since(s.last) <= self.limits.idle && now.duration_since(s.created) <= self.limits.longest);
        while sessions.len() >= self.limits.most_sessions.max(1) {
            let Some(oldest) = sessions.iter().min_by_key(|(_, s)| s.created).map(|(k, _)| k.clone()) else { break };
            sessions.remove(&oldest);
        }
        sessions.insert(id.clone(), Session { csrf, created: now, last: now, source, confirmed: now, told_elsewhere: false });
        Ok(id)
    }

    pub fn end_session(&self, id: &str) {
        lock(&self.sessions).remove(id);
    }

    /// End every login (sign out everywhere). Returns how many ended.
    pub fn end_all_sessions(&self) -> usize {
        let mut sessions = lock(&self.sessions);
        let count = sessions.len();
        sessions.clear();
        count
    }

    /// End every login but `keep` (after a password change). Returns how
    /// many ended.
    pub fn end_other_sessions(&self, keep: &str) -> usize {
        let mut sessions = lock(&self.sessions);
        let before = sessions.len();
        sessions.retain(|id, _| id == keep);
        before - sessions.len()
    }

    /// Was the password given (login or confirmation) within the
    /// re-authentication window? Always true with `--dev`, which has no
    /// password at all.
    pub fn fresh(&self, session: &str) -> bool {
        if self.dev {
            return true;
        }
        lock(&self.sessions).get(session).is_some_and(|s| s.confirmed.elapsed() <= self.limits.fresh)
    }

    /// Make a session's password as old as `age`, as if it was typed then.
    #[cfg(test)]
    pub fn confirmed_ago(&self, session: &str, age: Duration) {
        if let Some(s) = lock(&self.sessions).get_mut(session) {
            s.confirmed = Instant::now().checked_sub(age).unwrap_or(s.confirmed);
        }
    }

    /// Check the password again for a logged-in session, counted exactly
    /// like a login attempt (same pauses, same limits). When right, the
    /// session counts as just confirmed.
    pub fn confirm(&self, session: &str, source: IpAddr, password: &str) -> Login {
        let tried = self.login(source, password);
        if tried == Login::Right {
            if let Some(found) = lock(&self.sessions).get_mut(session) {
                found.confirmed = Instant::now();
            }
        }
        tried
    }

    /// The CSRF token of a login (the handler tests fill forms with it).
    #[cfg(test)]
    pub fn csrf_of(&self, session: &str) -> Option<String> {
        lock(&self.sessions).get(session).map(|s| s.csrf.clone())
    }

    /// Every open login, newest first, for the Admin access page.
    pub fn logins(&self, current: &str) -> Vec<OpenLogin> {
        let now = Instant::now();
        let sessions = lock(&self.sessions);
        let mut found: Vec<OpenLogin> = sessions
            .iter()
            .filter(|(_, s)| now.duration_since(s.last) <= self.limits.idle && now.duration_since(s.created) <= self.limits.longest)
            .map(|(id, s)| OpenLogin {
                from: s.source,
                age: now.duration_since(s.created),
                idle: now.duration_since(s.last),
                this_one: id == current,
                fresh: now.duration_since(s.confirmed) <= self.limits.fresh,
            })
            .collect();
        found.sort_by_key(|l| l.age);
        found
    }
}

/// Connections held open, per address. Each connection takes a [`Slot`]
/// when it opens and gives it back when it closes.
pub struct Slots {
    per_address: usize,
    /// Once this many connections are open, an address that already holds
    /// one gets no more: the places left are kept for addresses that hold
    /// none (`most_connections` less `connections_kept_free`, BB-14).
    full_for_holders: usize,
    held: Mutex<HashMap<IpAddr, usize>>,
    /// Who may connect at all.
    peers: Peers,
}

/// One connection's place; dropped (and given back) when the connection
/// ends.
pub struct Slot {
    slots: Arc<Slots>,
    key: IpAddr,
}

impl Slots {
    #[cfg(test)]
    pub fn new(per_address: usize, peers: Peers) -> Arc<Slots> {
        Slots::keeping_free(per_address, peers, usize::MAX, 0)
    }

    /// The same, keeping the last `free` of `most` places for addresses
    /// that hold no connection yet: a device that reopens connections it
    /// never reads, each time one is cut, cannot keep every other address
    /// out (BB-14). `most` is one worker's `most_connections`, so with more
    /// workers the rule holds earlier than the server is full, never later.
    pub fn keeping_free(per_address: usize, peers: Peers, most: usize, free: usize) -> Arc<Slots> {
        let full_for_holders = most.saturating_sub(free).max(1);
        Arc::new(Slots { per_address: per_address.max(1), full_for_holders, held: Mutex::new(HashMap::new()), peers })
    }

    /// A place for one more connection from `source`, if it may connect at
    /// all and has a place left.
    pub fn take(self: &Arc<Self>, source: IpAddr) -> Option<Slot> {
        if !self.peers.allows(source) {
            return None;
        }
        let key = source_key(source);
        let mut held = lock(&self.held);
        let open: usize = held.values().sum();
        let count = held.entry(key).or_insert(0);
        if *count >= self.per_address || (*count > 0 && open >= self.full_for_holders) {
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

    /// Called by the web server for every new connection (plain, or after
    /// its TLS handshake): take a slot, or close the connection at once (it
    /// has sent no request yet). A connection whose peer cannot be read is
    /// closed too.
    pub fn on_connect(self: &Arc<Self>, io: &dyn Any, extensions: &mut Extensions) {
        let stream = match io.downcast_ref::<actix_web::rt::net::TcpStream>() {
            Some(plain) => plain,
            None => match io.downcast_ref::<actix_tls::accept::rustls_0_23::TlsStream<actix_web::rt::net::TcpStream>>() {
                Some(tls) => (**tls).get_ref().0,
                None => return,
            },
        };
        let Ok(peer) = stream.peer_addr() else {
            close_now(stream);
            return;
        };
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
pub async fn gate(mut req: ServiceRequest, next: Next<impl MessageBody>) -> Result<ServiceResponse<EitherBody<impl MessageBody>>, Error> {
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
                    // The token's hash and the journal line, if any, on a
                    // blocking thread (the line too: research RQ-M4).
                    let checking = wick.clone();
                    let checked = web::block(move || {
                        let (result, began) = checking.guard.check_token(source, &token);
                        if began {
                            checking.note(&format!("wrong MCP tokens from {source}: it pauses before trying again"));
                        }
                        result
                    })
                    .await;
                    match checked {
                        Ok(result) => result,
                        Err(_) => Err(Refusal::Plain(StatusCode::INTERNAL_SERVER_ERROR, "wickd could not check the token.")),
                    }
                }
                Err(refusal) => Err(refusal),
            }
        }
        None => Err(Refusal::Plain(StatusCode::INTERNAL_SERVER_ERROR, "wickd is not set up.")),
    };
    if let (Err(Refusal::Elsewhere { made_from, first: true }), Some(wick)) = (&verdict, req.app_data::<web::Data<Wick>>().cloned()) {
        let line = format!(
            "a login made from {made_from} was sent from {source}: refused, as a login is good only from the address it was made from"
        );
        let _ = web::block(move || wick.note(&line)).await;
    }
    let verdict = match (verdict, req.app_data::<web::Data<Wick>>().map(|w| w.guard.body_limits())) {
        (Ok(visitor), Some((time, most))) => {
            let allowed = body_most_for(&visitor, req.method(), req.path(), most);
            let importing = allowed > most;
            let read = whole_body_in_time(&mut req, time, allowed).await;
            read.map(|()| visitor).map_err(|refusal| if importing && refusal == BODY_TOO_BIG { IMPORT_TOO_BIG } else { refusal })
        }
        (verdict, _) => verdict,
    };
    match verdict {
        Ok(visitor) => {
            req.extensions_mut().insert(visitor);
            let kept_for_back = kept_for_back(req.method(), req.path());
            let mut response = next.call(req).await?;
            harden(response.headers_mut());
            if kept_for_back {
                response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
            }
            Ok(response.map_into_left_body())
        }
        Err(refusal) => {
            let answer = refusal.response_to(req.path());
            let mut response = req.into_response(answer);
            harden(response.headers_mut());
            Ok(response.map_into_right_body())
        }
    }
}

/// Room for the form around an imported settings file: the multipart
/// boundaries, headers, the CSRF token and an empty text box.
const IMPORT_FORM_ROOM: usize = 64 * 1024;

/// The most a DD-WRT import posted by the owner may be (K-27): the
/// importer's own limit on the settings ([`LARGEST_INPUT`], 1 MiB), with
/// room for the form around them. A full `nvram show` or `nvrambak.bin`
/// can pass `request_limit_kib` (64 KiB by default).
///
/// [`LARGEST_INPUT`]: wick_router::dropin::nvram::LARGEST_INPUT
pub const IMPORT_MOST: usize = wick_router::dropin::nvram::LARGEST_INPUT + IMPORT_FORM_ROOM;

/// How large this request's body may be: `most` (`request_limit_kib`),
/// except a logged-in owner's DD-WRT import, which may be [`IMPORT_MOST`].
/// Only after the guard knows who asks, so a stranger never gets more.
fn body_most_for(visitor: &Visitor, method: &Method, path: &str, most: usize) -> usize {
    match visitor {
        Visitor::Owner { .. } if method == Method::POST && path == crate::dropin::PATH => most.max(IMPORT_MOST),
        _ => most,
    }
}

/// May this answer be kept by the browser for Back (`private, no-cache`)
/// instead of `no-store`? Only the DD-WRT import form's own page (UI-12):
/// with `no-store`, Back after a refused import loses the pasted settings.
/// The page holds nothing secret until it is posted (its form token is
/// tied to the owner's session, which this browser holds anyway); it is
/// kept by this browser only (`private`) and asked for again each time
/// (`no-cache`).
fn kept_for_back(method: &Method, path: &str) -> bool {
    method == Method::GET && path == crate::dropin::PATH
}

/// Read the request's whole body before any handler sees it: within
/// `time` (else 408) and at most `most` bytes (else 413). The handler then
/// reads it from memory, so a sender that trickles its body one byte a
/// second holds its connection for `time` at most (docs/judging WB2-08).
async fn whole_body_in_time(req: &mut ServiceRequest, time: Duration, most: usize) -> Result<(), Refusal> {
    let stream = actix_web::body::BodyStream::new(req.take_payload());
    let read = actix_web::rt::time::timeout(time, actix_web::body::to_bytes_limited(stream, most)).await;
    match read {
        Err(_) => Err(BODY_TOO_SLOW),
        Ok(Err(_)) => Err(BODY_TOO_BIG),
        Ok(Ok(Err(_))) => Err(BODY_BROKEN),
        Ok(Ok(Ok(body))) => {
            req.set_payload(actix_web::dev::Payload::from(body));
            req.extensions_mut().insert(BodyRead);
            Ok(())
        }
    }
}

/// Marks a request whose body was read to its end (by
/// [`whole_body_in_time`]): the web layer closes the connection after
/// answering any other request that sent a body (BB-13).
#[derive(Clone, Copy, Debug)]
pub struct BodyRead;

/// The bearer token in the one `Authorization` header, if there is one
/// (`None` when there is no header or another scheme). The scheme's name is
/// case-insensitive (RFC 9110, section 11.1).
fn bearer(headers: &HeaderMap) -> Result<Option<&str>, Refusal> {
    let values: Vec<&HeaderValue> = headers.get_all(header::AUTHORIZATION).collect();
    let given = match values.as_slice() {
        [one] => one.to_str().unwrap_or_default(),
        [] => "",
        _ => return Err(Refusal::Plain(StatusCode::BAD_REQUEST, "Send one Authorization header, not several.")),
    };
    Ok(given.split_once(' ').filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer")).map(|(_, t)| t.trim()))
}

/// Browser-hardening headers for every response (docs/standard.md C-08),
/// and HSTS over TLS.
pub fn harden(headers: &mut HeaderMap) {
    harden_for(over_tls(), headers);
}

fn harden_for(tls: bool, headers: &mut HeaderMap) {
    let set = [
        ("content-security-policy", "default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'"),
        ("x-content-type-options", "nosniff"),
        // Not "no-referrer": under it a browser sends `Origin: null` even on a
        // form post to this site, which the Origin check refuses (see the test
        // the_referrer_policy_lets_our_own_forms_say_where_they_come_from).
        ("referrer-policy", "same-origin"),
        ("x-frame-options", "DENY"),
        ("cache-control", "no-store"),
        ("cross-origin-opener-policy", "same-origin"),
        ("cross-origin-resource-policy", "same-origin"),
    ];
    for (name, value) in set {
        headers.insert(HeaderName::from_static(name), HeaderValue::from_static(value));
    }
    if tls {
        if let Ok(value) = HeaderValue::from_str(&format!("max-age={HSTS_SECONDS}")) {
            headers.insert(HeaderName::from_static("strict-transport-security"), value);
        }
    }
}

/// A cookie's name as the browser holds it: over TLS, `__Host-<name>` for a
/// cookie of the whole site (`Path=/`), `__Secure-<name>` for one path.
fn cookie_name(tls: bool, name: &str, path: &str) -> String {
    match (tls, path) {
        (false, _) => name.to_string(),
        (true, "/") => format!("__Host-{name}"),
        (true, _) => format!("__Secure-{name}"),
    }
}

/// One cookie's value from the Cookie header(s). Over TLS only its
/// prefixed name counts (a plain-named one could have been set over plain
/// HTTP).
pub fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    cookie_for(over_tls(), headers, name)
}

fn cookie_for(tls: bool, headers: &HeaderMap, name: &str) -> Option<String> {
    let wanted: Vec<String> =
        if tls { vec![cookie_name(true, name, "/"), cookie_name(true, name, "/one")] } else { vec![name.to_string()] };
    headers
        .get_all(header::COOKIE)
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| wanted.iter().any(|w| w == key))
        .map(|(_, value)| value.to_string())
        .filter(|value| value.len() <= LONGEST_TOKEN)
}

/// A `Set-Cookie` value: HttpOnly, SameSite=Strict, for `path`; over TLS
/// also `Secure`, with its prefixed name.
pub fn set_cookie(name: &str, value: &str, path: &str) -> String {
    set_cookie_for(over_tls(), name, value, path)
}

fn set_cookie_for(tls: bool, name: &str, value: &str, path: &str) -> String {
    let secure = if tls { "; Secure" } else { "" };
    format!("{}={value}; HttpOnly; SameSite=Strict; Path={path}{secure}", cookie_name(tls, name, path))
}

pub fn clear_cookie(name: &str, path: &str) -> String {
    format!("{}; Max-Age=0", set_cookie_for(over_tls(), name, "", path))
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
            fresh: Duration::from_secs(300),
            most_sessions: 2,
            tries: 3,
            pause: Duration::from_secs(60),
            longest_pause: Duration::from_secs(3600),
            attempts_per_minute: 1000,
            mcp_per_minute: 1000,
            body_time: Duration::from_secs(5),
            body_most: 64 * 1024,
        }
    }

    fn guard_with(dev: bool, limits: Limits) -> Guard {
        let listen: Vec<SocketAddr> = vec!["127.0.0.1:8088".parse().unwrap_or_else(|_| SocketAddr::from(([127, 0, 0, 1], 8088)))];
        let hash = secrets::hash("copper kettle river lamp").ok();
        let token = Token {
            name: "desk-agent".into(),
            id: TOKEN[..TOKEN_ID_LENGTH].into(),
            hash: secrets::hash(TOKEN).unwrap_or_default(),
            scope: Scope::Plan,
            created: "x".into(),
        };
        Guard::new(&listen, &["router.lan".into()], hash, vec![token], dev, limits).unwrap_or_else(|e| panic!("{e}"))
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

    /// Under `Referrer-Policy: no-referrer` a browser sends `Origin: null` on
    /// a form post even to the page's own site (Fetch standard, "serializing
    /// a request origin"; seen in Chromium: `Origin: null` with
    /// `Sec-Fetch-Site: same-origin`), and the null origin is refused above,
    /// so no form would work. `same-origin` still sends nothing to other
    /// sites, and our own forms carry our own origin.
    #[test]
    fn the_referrer_policy_lets_our_own_forms_say_where_they_come_from() {
        let mut headers = HeaderMap::new();
        harden_for(false, &mut headers);
        let policy = headers.get("referrer-policy").and_then(|v| v.to_str().ok());
        assert_eq!(policy, Some("same-origin"));
    }

    /// Black-box BB-9 (standard C-02): with no `Origin`, a `Referer` from
    /// another site was let through; only the CSRF token stopped it.
    #[test]
    fn with_no_origin_a_foreign_referer_on_a_post_is_refused() {
        let g = guard(true);
        let with = |referer: &str| headers(&[("host", "127.0.0.1:8088"), ("referer", referer)]);
        assert_eq!(status(decide(&g, &Method::POST, "/keep", "", &with("http://evil.example/x"), None)), 403);
        assert_eq!(status(decide(&g, &Method::POST, "/keep", "", &with("http://127.0.0.1:8088.evil.example/"), None)), 403);
        assert_eq!(status(decide(&g, &Method::POST, "/keep", "", &with("not a url"), None)), 403);
        assert_eq!(status(decide(&g, &Method::POST, "/keep", "", &with("http://127.0.0.1:8088/c/system?x=1"), None)), 200);
        assert_eq!(
            status(decide(&g, &Method::POST, "/keep", "", &headers(&[("host", "127.0.0.1:8088")]), None)),
            200,
            "no Origin, no Referer: curl"
        );
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &with("http://evil.example/x"), None)), 200, "a link from elsewhere");
    }

    /// UI-11: the page asked for while logged out goes along to the login
    /// page, and only when it is one of wickd's own.
    #[test]
    fn the_login_redirect_carries_only_wickds_own_page() {
        let location = |path: &str| {
            Refusal::ToLogin.response_to(path).headers().get(header::LOCATION).and_then(|v| v.to_str().ok()).map(str::to_string)
        };
        assert_eq!(location("/c/wireless-network").as_deref(), Some("/login?next=/c/wireless-network"));
        for elsewhere in ["/", "//evil.example", "/\\evil", "/c/%2e%2e", "/c/../x", "/login", "https://evil.example", "/c/a?b=c"] {
            assert_eq!(location(elsewhere).as_deref(), Some("/login"), "{elsewhere}");
        }
        assert!(!own_page(&format!("/{}", "a".repeat(200))), "a long path is not carried");
    }

    /// K-27: a full DD-WRT settings file can pass the 64 KiB request
    /// limit; the owner's import gets the importer's own limit, nobody else.
    #[test]
    fn only_the_owners_import_may_be_larger_than_the_request_limit() {
        let owner = Visitor::Owner { session: "s".into(), csrf: "c".into() };
        let agent = Visitor::Agent { token: "t".into(), scope: Scope::Apply };
        let most = 64 * 1024;
        assert_eq!(body_most_for(&owner, &Method::POST, crate::dropin::PATH, most), IMPORT_MOST);
        const { assert!(IMPORT_MOST > 1024 * 1024, "a 1 MiB nvram with its form") };
        assert_eq!(body_most_for(&Visitor::Public, &Method::POST, crate::dropin::PATH, most), most, "not before a login");
        assert_eq!(body_most_for(&agent, &Method::POST, crate::dropin::PATH, most), most);
        assert_eq!(body_most_for(&owner, &Method::POST, "/c/system", most), most);
    }

    #[test]
    fn only_the_import_form_is_kept_for_back() {
        assert!(kept_for_back(&Method::GET, crate::dropin::PATH));
        assert!(!kept_for_back(&Method::POST, crate::dropin::PATH), "the answer with the plans is not");
        assert!(!kept_for_back(&Method::GET, "/c/system") && !kept_for_back(&Method::GET, "/login"));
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
        let id = g.start_session(HERE).unwrap_or_default();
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
        assert_eq!(g.admit(&Method::POST, "/mcp", "", &h, None, HERE), Err(Refusal::Unauthorised("The MCP token is missing or wrong.")));
        // Counted, not timed: a clock bound failed on a busy machine.
        assert_eq!(g.token_hashes.load(Ordering::Relaxed), 0, "no Argon2 hash ran");
    }

    #[test]
    fn wrong_tokens_from_one_address_pause_it_before_any_hash() {
        let g = guard(false);
        let wrong = "f".repeat(64);
        for _ in 0..3 {
            let _ = g.check_token(HERE, &wrong);
        }
        let guess = format!("Bearer {}", "a".repeat(64));
        let h = headers(&[("host", "127.0.0.1:8088"), ("authorization", &guess)]);
        assert_eq!(g.admit(&Method::POST, "/mcp", "", &h, None, HERE), Err(WRONG_TOKENS));
    }

    #[test]
    fn a_token_is_known_by_its_name_and_carries_its_own_scope() {
        let g = guard(false);
        assert_eq!(g.check_token(HERE, TOKEN).0, Ok(Visitor::Agent { token: "desk-agent".into(), scope: Scope::Plan }));
        let second = "f".repeat(8) + &"0".repeat(56);
        g.add_token(Token {
            name: "second".into(),
            id: "ffffffff".into(),
            hash: secrets::hash(&second).unwrap_or_default(),
            scope: Scope::Read,
            created: "x".into(),
        });
        assert_eq!(g.check_token(HERE, &second).0, Ok(Visitor::Agent { token: "second".into(), scope: Scope::Read }));
    }

    #[test]
    fn a_revoked_token_is_refused_from_the_next_request() {
        let g = guard(false);
        assert!(g.revoke_token("desk-agent"));
        assert!(g.check_token(HERE, TOKEN).0.is_err());
        let h = headers(&[("host", "127.0.0.1:8088"), ("authorization", &format!("Bearer {TOKEN}"))]);
        assert!(matches!(g.admit(&Method::POST, "/mcp", "", &h, None, HERE), Err(Refusal::Unauthorised(_))));
    }

    #[test]
    fn the_older_unnamed_token_still_works_until_it_is_revoked() {
        let listen = vec![SocketAddr::from(([127, 0, 0, 1], 8088))];
        let older = Token {
            name: FIRST_TOKEN.into(),
            id: String::new(),
            hash: secrets::hash(TOKEN).unwrap_or_default(),
            scope: Scope::Read,
            created: String::new(),
        };
        let g = Guard::new(&listen, &[], None, vec![older], false, limits()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(g.check_token(HERE, TOKEN).0, Ok(Visitor::Agent { token: FIRST_TOKEN.into(), scope: Scope::Read }));
    }

    #[test]
    fn a_login_is_fresh_until_the_window_passes_and_a_confirmation_counts_like_a_login() {
        let g = guard_with(false, Limits { fresh: Duration::ZERO, ..limits() });
        let id = g.start_session(HERE).unwrap_or_default();
        std::thread::sleep(Duration::from_millis(5));
        assert!(!g.fresh(&id), "a zero window is never fresh");
        assert_eq!(g.confirm(&id, HERE, "wrong wrong wrong wrong"), Login::Wrong);
        assert_eq!(g.confirm(&id, HERE, "copper kettle river lamp"), Login::Right);
        let fresh = guard(false);
        let id = fresh.start_session(HERE).unwrap_or_default();
        assert!(fresh.fresh(&id));
        assert!(fresh.logins(&id).first().is_some_and(|l| l.this_one && l.fresh && l.from == HERE));
    }

    #[test]
    fn a_new_password_works_at_once_and_signing_out_everywhere_ends_every_login() {
        let g = guard(false);
        let one = g.start_session(HERE).unwrap_or_default();
        let _two = g.start_session(HERE).unwrap_or_default();
        g.set_password_hash(secrets::hash("a brand new long passphrase").unwrap_or_default());
        assert_eq!(g.login(HERE, "copper kettle river lamp"), Login::Wrong);
        assert_eq!(g.login(HERE, "a brand new long passphrase"), Login::Right);
        assert_eq!(g.end_other_sessions(&one), 1);
        assert_eq!(g.end_all_sessions(), 1);
        assert!(g.logins(&one).is_empty());
    }

    /// ARCH-23 (P-42): a session is good only from the place it was made:
    /// the same IPv4 address, the same IPv6 /64 (a phone's privacy address
    /// changes inside it), and every loopback address as one.
    #[test]
    fn a_login_is_good_only_from_the_place_it_was_made() {
        let g = guard(false);
        let phone: IpAddr = "2001:db8:1:2:aaaa::1".parse().unwrap_or(HERE);
        let id = g.start_session(phone).unwrap_or_default();
        let h = headers(&[("host", "127.0.0.1:8088"), ("cookie", &format!("wick_session={id}"))]);
        let from = |method: &Method, path: &str, source: &str| {
            let source: IpAddr = source.parse().unwrap_or(HERE);
            match g.admit(method, path, "", &h, None, source) {
                Ok(Admit::Visitor(visitor)) => Ok(visitor),
                Ok(Admit::Token(_)) => Err(Refusal::Plain(StatusCode::IM_A_TEAPOT, "a token")),
                Err(refusal) => Err(refusal),
            }
        };
        assert!(
            matches!(from(&Method::GET, "/c/devices", "2001:db8:1:2:bbbb::9"), Ok(Visitor::Owner { .. })),
            "a new privacy address of the same /64"
        );
        assert_eq!(status(from(&Method::GET, "/c/devices", "10.0.0.9")), 403, "the same cookie from another address");
        assert_eq!(status(from(&Method::POST, "/keep", "2001:db8:9:9::1")), 403, "another /64");
        assert_eq!(from(&Method::GET, "/login", "10.0.0.9"), Ok(Visitor::Public), "the login form, never a loop back to the page");
        assert!(
            matches!(from(&Method::GET, "/c/devices", "2001:db8:1:2:aaaa::1"), Ok(Visitor::Owner { .. })),
            "the owner's own session is unharmed"
        );
        assert!(g.logins(&id).first().is_some_and(|l| l.from == phone), "the list still shows where it came from");

        let here = g.start_session(HERE).unwrap_or_default();
        let h = headers(&[("host", "127.0.0.1:8088"), ("cookie", &format!("wick_session={here}"))]);
        let looped = g.admit(&Method::GET, "/", "", &h, None, "::1".parse().unwrap_or(HERE));
        assert!(matches!(looped, Ok(Admit::Visitor(Visitor::Owner { .. }))), "127.0.0.1 and ::1 are one machine");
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

    /// Black-box BB-2 (standard C-06, "without owner lockout"): a stranger
    /// spent the one bucket for all addresses, and the owner's right
    /// password from an address that never guessed wrong was refused.
    #[test]
    fn a_stranger_spending_the_shared_bucket_cannot_keep_the_owner_out() {
        let g = guard_with(false, Limits { attempts_per_minute: 4, tries: 100, ..limits() });
        let stranger: IpAddr = "::1".parse().unwrap_or(HERE);
        let mut refused = 0;
        for _ in 0..20 {
            refused += usize::from(matches!(g.login(stranger, "guess guess guess guess"), Login::Busy { .. }));
        }
        assert!(refused >= 15, "the stranger is still held to the bucket: {refused} refused");
        assert_eq!(g.login(HERE, "copper kettle river lamp"), Login::Right, "the owner from a clean address");

        // Fresh addresses can spend the bucket for clean ones too; an
        // address that logged in before is not held by either.
        for n in 0..10u8 {
            let _ = g.login([10, 77, 3, n].into(), "guess guess guess guess");
        }
        assert!(matches!(g.login([10, 77, 4, 1].into(), "copper kettle river lamp"), Login::Busy { .. }));
        assert_eq!(g.login(HERE, "copper kettle river lamp"), Login::Right, "the owner's known address");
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
        let first = g.start_session(HERE).unwrap_or_default();
        let _ = g.start_session(HERE);
        let _ = g.start_session(HERE);
        let h = headers(&[("host", "127.0.0.1:8088"), ("cookie", &format!("wick_session={first}"))]);
        assert_eq!(status(decide(&g, &Method::GET, "/", "", &h, None)), 303, "the oldest session ended");
    }

    #[test]
    fn one_address_holds_only_a_few_connections() {
        let slots = Slots::new(2, Peers::new(vec![(IpAddr::from([10, 77, 0, 1]), 24)], false));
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

    #[test]
    fn over_tls_cookies_are_secure_and_prefixed_and_origins_https() {
        assert_eq!(set_cookie_for(false, SESSION_COOKIE, "x", "/"), "wick_session=x; HttpOnly; SameSite=Strict; Path=/");
        assert_eq!(set_cookie_for(true, SESSION_COOKIE, "x", "/"), "__Host-wick_session=x; HttpOnly; SameSite=Strict; Path=/; Secure");
        assert!(set_cookie_for(true, LOGIN_COOKIE, "x", "/login").starts_with("__Secure-wick_login=x;"));
        let sent = headers(&[("cookie", "wick_session=plain; __Host-wick_session=secure")]);
        assert_eq!(cookie_for(true, &sent, SESSION_COOKIE).as_deref(), Some("secure"), "over TLS only the prefixed one counts");
        assert_eq!(cookie_for(false, &sent, SESSION_COOKIE).as_deref(), Some("plain"));
        let plain_only = headers(&[("cookie", "wick_session=plain")]);
        assert_eq!(cookie_for(true, &plain_only, SESSION_COOKIE), None);
        let g = guard(false).over_tls(true);
        let https = headers(&[("host", "127.0.0.1:8088"), ("origin", "https://127.0.0.1:8088")]);
        let http = headers(&[("host", "127.0.0.1:8088"), ("origin", "http://127.0.0.1:8088")]);
        assert!(g.admit(&Method::GET, "/login", "", &https, None, HERE).is_ok());
        assert_eq!(g.admit(&Method::GET, "/login", "", &http, None, HERE), Err(FOREIGN_SITE));
        let mut answer = HeaderMap::new();
        harden_for(true, &mut answer);
        assert!(answer.get("strict-transport-security").is_some());
        let mut plain = HeaderMap::new();
        harden_for(false, &mut plain);
        assert!(plain.get("strict-transport-security").is_none(), "no HSTS over plain HTTP");
    }

    #[test]
    fn only_loopback_the_home_networks_and_tailscale_may_connect() {
        let home = Peers::new(vec![("10.77.0.1".parse().unwrap_or(HERE), 24)], false);
        let ip = |text: &str| text.parse::<IpAddr>().unwrap_or(IpAddr::from([0, 0, 0, 0]));
        assert!(home.allows(HERE) && home.allows(ip("::1")) && home.allows(ip("10.77.0.42")));
        assert!(!home.allows(ip("192.168.10.7")), "a host on the uplink's network");
        assert!(!home.allows(ip("10.77.1.5")) && !home.allows(ip("8.8.8.8")));
        assert!(!home.allows(ip("100.101.102.103")), "Tailscale only when wickd listens on it");
        let both = Peers::new(vec![("10.77.0.1".parse().unwrap_or(HERE), 24)], true);
        assert!(both.allows(ip("100.101.102.103")) && both.allows(ip("fd7a:115c:a1e0::5")));
        assert!(!both.allows(ip("100.128.0.1")), "outside 100.64.0.0/10");
        assert!(home.allows(ip("::ffff:10.77.0.9")), "an IPv4 address written as IPv6 counts as itself");
        let slots = Slots::new(8, home);
        assert!(slots.take(ip("192.168.10.7")).is_none(), "the uplink host gets no connection");
    }

    /// BB-14: an address that keeps reopening connections it never reads
    /// cannot keep a fresh address out: the last `connections_kept_free`
    /// places are only for addresses that hold none.
    #[test]
    fn the_last_places_are_kept_for_an_address_that_holds_none() {
        let everyone = Peers::new(vec![(HERE, 8)], false);
        let slots = Slots::keeping_free(8, everyone, 8, 2);
        let busy = IpAddr::from([127, 0, 0, 1]);
        let fresh = IpAddr::from([127, 0, 0, 2]);
        let held: Vec<Slot> = (0..8).filter_map(|_| slots.take(busy)).collect();
        assert_eq!(held.len(), 6, "one address fills all but the places kept free");
        let first = slots.take(fresh);
        assert!(first.is_some(), "a fresh address still gets a place");
        assert!(slots.take(fresh).is_none(), "but no second one while the server is that full");
        drop(held);
        assert!(slots.take(busy).is_some(), "places come back as connections end");
    }

    #[test]
    fn localhost_is_a_name_only_this_machine_may_use() {
        let g = guard(false);
        let h = headers(&[("host", "localhost:8088")]);
        assert!(g.admit(&Method::GET, "/login", "", &h, None, HERE).is_ok());
        assert_eq!(g.admit(&Method::GET, "/login", "", &h, None, [10, 77, 0, 5].into()), Err(FOREIGN_HOST));
    }

    /// Round-3 judging BB3-01: `localhost` is a name only for a wickd that
    /// listens on loopback; one that listens only on a home address
    /// refuses it, even from this machine.
    #[test]
    fn localhost_is_refused_when_wickd_listens_only_beyond_loopback() {
        let home: Vec<SocketAddr> = vec![SocketAddr::from(([10, 77, 0, 1], 8088))];
        let g = Guard::new(&home, &[], None, Vec::new(), false, limits()).unwrap_or_else(|e| panic!("{e}"));
        let local = headers(&[("host", "localhost:8088")]);
        assert_eq!(g.admit(&Method::GET, "/login", "", &local, None, HERE), Err(FOREIGN_HOST));
        let own = headers(&[("host", "10.77.0.1:8088")]);
        assert!(g.admit(&Method::GET, "/login", "", &own, None, [10, 77, 0, 5].into()).is_ok());
    }

    #[test]
    fn a_known_token_still_works_from_an_address_paused_by_wrong_ones() {
        let g = guard(false);
        let wrong = "f".repeat(64);
        for _ in 0..3 {
            let _ = g.check_token(HERE, &wrong);
        }
        let h = headers(&[("host", "127.0.0.1:8088"), ("authorization", &format!("Bearer {TOKEN}"))]);
        let admitted = g.admit(&Method::POST, "/mcp", "", &h, None, HERE);
        assert!(matches!(admitted, Ok(Admit::Token(_))), "the token names a known token, so it is checked");
        assert!(g.check_token(HERE, TOKEN).0.is_ok());
    }

    #[test]
    fn a_pause_started_by_tokens_not_shaped_like_one_is_journaled() {
        let journal = Journal::in_memory();
        let g = guard(false).with_journal(journal.clone());
        let h = headers(&[("host", "127.0.0.1:8088"), ("authorization", "Bearer short")]);
        for _ in 0..5 {
            let _ = g.admit(&Method::POST, "/mcp", "", &h, None, HERE);
        }
        let lines = journal.recent(10);
        assert_eq!(lines.iter().filter(|l| l.contains("wrong MCP tokens from 127.0.0.1")).count(), 1, "{lines:?}");
    }

    /// Black-box H1: every agent call ran Argon2id (19 MiB, about 20 MB of
    /// memory that the allocator kept). Now a token is hashed once; after
    /// that its keyed proof answers, and a revoked token's proof is gone.
    #[test]
    fn a_token_is_hashed_once_then_known_by_its_proof_until_revoked() {
        let g = guard(false);
        for _ in 0..5 {
            assert!(g.check_token(HERE, TOKEN).0.is_ok());
        }
        assert_eq!(g.token_hashes.load(Ordering::Relaxed), 1, "one Argon2 run for five calls");
        let wrong = format!("{}{}", &TOKEN[..TOKEN_ID_LENGTH], "f".repeat(56));
        assert!(g.check_token([10, 77, 0, 9].into(), &wrong).0.is_err(), "the proof is of the whole token");
        assert!(g.revoke_token("desk-agent"));
        assert!(lock(&g.proven).is_empty(), "the revoked token's proof is gone");
        g.add_token(Token {
            name: "desk-agent".into(),
            id: TOKEN[..TOKEN_ID_LENGTH].into(),
            hash: secrets::hash(&wrong).unwrap_or_default(),
            scope: Scope::Plan,
            created: "x".into(),
        });
        assert!(g.check_token(HERE, TOKEN).0.is_err(), "a remade token is not taken on the old one's proof");
        assert!(g.check_token(HERE, &wrong).0.is_ok());
    }

    #[test]
    fn each_token_has_its_own_budget() {
        let g = guard_with(false, Limits { mcp_per_minute: 2, ..limits() });
        let second = "e".repeat(8) + &"1".repeat(56);
        g.add_token(Token {
            name: "second".into(),
            id: "eeeeeeee".into(),
            hash: secrets::hash(&second).unwrap_or_default(),
            scope: Scope::Read,
            created: "x".into(),
        });
        let one: IpAddr = [10, 77, 0, 2].into();
        let two: IpAddr = [10, 77, 0, 3].into();
        assert!(g.check_token(one, TOKEN).0.is_ok() && g.check_token(one, TOKEN).0.is_ok());
        assert_eq!(g.check_token(one, TOKEN).0, Err(TOO_MANY_FOR_TOKEN));
        assert!(g.check_token(two, &second).0.is_ok(), "the other token's calls are its own");
    }
}
