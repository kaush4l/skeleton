//! The guard: one check in front of every request, before any page or tool
//! runs. Every rule about who may ask what is in this file.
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
//! Sessions: a 256-bit random id in a cookie (`HttpOnly`, `SameSite=Strict`,
//! `Path=/`), a separate random CSRF token that every form posts back, an
//! idle limit and an absolute limit, a cap on how many exist. Logins: after
//! a few wrong passwords from one address, that address pauses, doubling up
//! to an hour; the pause is checked before any password is hashed, and the
//! right password from another address still works, so nobody can lock the
//! owner out for good. Every login, failure and pause goes in the journal.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use actix_web::body::{EitherBody, MessageBody};
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use actix_web::http::{Method, StatusCode};
use actix_web::middleware::Next;
use actix_web::{web, Error, HttpMessage, HttpResponse};

use crate::secrets;
use crate::Wick;

pub const SESSION_COOKIE: &str = "wick_session";
pub const LOGIN_COOKIE: &str = "wick_login";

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

/// The guard's limits, from the server parameters.
#[derive(Clone, Debug)]
pub struct Limits {
    pub idle: Duration,
    pub longest: Duration,
    pub most_sessions: usize,
    pub tries: u32,
    pub pause: Duration,
    pub mcp_per_minute: u32,
}

struct Session {
    csrf: String,
    created: Instant,
    last: Instant,
}

struct Failures {
    count: u32,
    last: Instant,
}

pub struct Guard {
    hosts: Vec<String>,
    password_hash: Option<String>,
    token_hash: Option<String>,
    dev: bool,
    dev_csrf: String,
    limits: Limits,
    sessions: Mutex<HashMap<String, Session>>,
    failures: Mutex<HashMap<IpAddr, Failures>>,
    mcp_window: Mutex<(Instant, u32)>,
}

/// The most addresses whose wrong passwords are remembered.
const REMEMBERED_SOURCES: usize = 256;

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
        Ok(Guard {
            hosts,
            password_hash,
            token_hash,
            dev,
            dev_csrf: secrets::token()?,
            limits,
            sessions: Mutex::new(HashMap::new()),
            failures: Mutex::new(HashMap::new()),
            mcp_window: Mutex::new((Instant::now(), 0)),
        })
    }

    pub fn dev(&self) -> bool {
        self.dev
    }

    pub fn has_password(&self) -> bool {
        self.password_hash.is_some()
    }

    /// Decide who is asking, or refuse.
    pub fn admit(
        &self,
        method: &Method,
        path: &str,
        query: &str,
        headers: &HeaderMap,
        authority: Option<&str>,
    ) -> Result<Visitor, Refusal> {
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
            return Ok(self.owner_from_cookie(headers).unwrap_or(Visitor::Public));
        }
        if path == "/mcp" {
            if query.contains("token") || query.contains("access") {
                return Err(Refusal::Plain(
                    StatusCode::BAD_REQUEST,
                    "The MCP token goes in the Authorization header, never in the address.",
                ));
            }
            return self.agent(headers);
        }
        if let Some(owner) = self.owner_from_cookie(headers) {
            return Ok(owner);
        }
        if path.starts_with("/api/") {
            return self.agent(headers);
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

    fn agent(&self, headers: &HeaderMap) -> Result<Visitor, Refusal> {
        if !self.within_rate() {
            return Err(Refusal::Plain(StatusCode::TOO_MANY_REQUESTS, "Too many agent requests this minute; wait and try again."));
        }
        if self.dev {
            return Ok(Visitor::Agent);
        }
        let Some(stored) = &self.token_hash else {
            return Err(Refusal::Unauthorised("No MCP token is set on this router. Run `wickd token` on the router to make one."));
        };
        let given =
            headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or_default();
        if given.is_empty() || given.len() > 256 || !secrets::verify(given, stored) {
            return Err(Refusal::Unauthorised("The MCP token is missing or wrong."));
        }
        Ok(Visitor::Agent)
    }

    fn within_rate(&self) -> bool {
        let mut window = lock(&self.mcp_window);
        if window.0.elapsed() > Duration::from_secs(60) {
            *window = (Instant::now(), 0);
        }
        window.1 = window.1.saturating_add(1);
        window.1 <= self.limits.mcp_per_minute
    }

    /// Does the form's CSRF token match the visitor's? Constant time.
    pub fn csrf_ok(visitor: &Visitor, form: &[(String, String)]) -> bool {
        let given = form.iter().rev().find(|(k, _)| k == "csrf").map(|(_, v)| v.as_str()).unwrap_or_default();
        let expected = visitor.csrf();
        !expected.is_empty() && secrets::same(expected.as_bytes(), given.as_bytes())
    }

    /// Seconds this address must still wait before another try, if any.
    pub fn paused(&self, source: IpAddr) -> Option<u64> {
        let failures = lock(&self.failures);
        let f = failures.get(&source)?;
        if f.count < self.limits.tries {
            return None;
        }
        let doublings = (f.count - self.limits.tries).min(8);
        let pause = self.limits.pause.saturating_mul(1 << doublings).min(Duration::from_secs(3600));
        let left = pause.saturating_sub(f.last.elapsed());
        (!left.is_zero()).then(|| left.as_secs().max(1))
    }

    /// Check a password. Counts failures per address.
    pub fn check_password(&self, source: IpAddr, password: &str) -> bool {
        let right = self.password_hash.as_deref().is_some_and(|hash| secrets::verify(password, hash));
        let mut failures = lock(&self.failures);
        if right {
            failures.remove(&source);
        } else {
            if failures.len() >= REMEMBERED_SOURCES && !failures.contains_key(&source) {
                if let Some(oldest) = failures.iter().min_by_key(|(_, f)| f.last).map(|(ip, _)| *ip) {
                    failures.remove(&oldest);
                }
            }
            let entry = failures.entry(source).or_insert(Failures { count: 0, last: Instant::now() });
            entry.count = entry.count.saturating_add(1);
            entry.last = Instant::now();
        }
        right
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

/// The middleware: admit or refuse, then harden every response.
pub async fn gate(req: ServiceRequest, next: Next<impl MessageBody>) -> Result<ServiceResponse<EitherBody<impl MessageBody>>, Error> {
    let verdict = match req.app_data::<web::Data<Wick>>() {
        Some(wick) => {
            wick.guard.admit(req.method(), req.path(), req.query_string(), req.headers(), req.uri().authority().map(|a| a.as_str()))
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
        .filter(|value| value.len() <= 128)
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

    fn limits() -> Limits {
        Limits {
            idle: Duration::from_secs(60),
            longest: Duration::from_secs(3600),
            most_sessions: 2,
            tries: 3,
            pause: Duration::from_secs(60),
            mcp_per_minute: 1000,
        }
    }

    fn guard(dev: bool) -> Guard {
        let listen: Vec<SocketAddr> = vec!["127.0.0.1:8088".parse().unwrap_or_else(|_| SocketAddr::from(([127, 0, 0, 1], 8088)))];
        let hash = secrets::hash("copper kettle river lamp").ok();
        let token = secrets::hash("agent-token-0123456789").ok();
        Guard::new(&listen, &["router.lan".into()], hash, token, dev, limits()).unwrap_or_else(|e| panic!("{e}"))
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

    fn status(result: Result<Visitor, Refusal>) -> u16 {
        match result {
            Ok(_) => 200,
            Err(response) => response.status().as_u16(),
        }
    }

    #[test]
    fn a_foreign_host_is_refused_before_anything_else() {
        let g = guard(true);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &headers(&[("host", "evil.example")]), None)), 421);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &headers(&[("host", "evil.example:8088")]), None)), 421);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &headers(&[]), None)), 421);
        let two = headers(&[("host", "127.0.0.1:8088"), ("host", "evil.example")]);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &two, None)), 421);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &headers(&[("host", "127.0.0.1:8088")]), Some("evil.example"))), 421);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &headers(&[("host", "router.lan:8088")]), None)), 200);
    }

    #[test]
    fn a_foreign_or_null_origin_is_refused_for_pages_and_mcp() {
        let g = guard(true);
        for path in ["/", "/mcp"] {
            for origin in ["http://evil.example", "null"] {
                let h = headers(&[("host", "127.0.0.1:8088"), ("origin", origin)]);
                assert_eq!(status(g.admit(&Method::POST, path, "", &h, None)), 403, "{path} {origin}");
            }
        }
        let own = headers(&[("host", "127.0.0.1:8088"), ("origin", "http://127.0.0.1:8088")]);
        assert_eq!(status(g.admit(&Method::POST, "/keep", "", &own, None)), 200);
    }

    #[test]
    fn a_cross_site_post_is_refused() {
        let h = headers(&[("host", "127.0.0.1:8088"), ("sec-fetch-site", "cross-site")]);
        assert_eq!(status(guard(true).admit(&Method::POST, "/keep", "", &h, None)), 403);
    }

    #[test]
    fn pages_need_a_login_and_get_sent_to_it() {
        let g = guard(false);
        let h = headers(&[("host", "127.0.0.1:8088")]);
        assert_eq!(status(g.admit(&Method::GET, "/c/devices", "", &h, None)), 303);
        assert_eq!(status(g.admit(&Method::POST, "/keep", "", &h, None)), 401);
        assert_eq!(status(g.admit(&Method::GET, "/login", "", &h, None)), 200);
        let forged = headers(&[("host", "127.0.0.1:8088"), ("cookie", "wick_session=0123")]);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &forged, None)), 303);
    }

    #[test]
    fn a_session_lets_its_owner_in_until_it_ends() {
        let g = guard(false);
        let id = g.start_session().unwrap_or_default();
        let h = headers(&[("host", "127.0.0.1:8088"), ("cookie", &format!("theme=dark; wick_session={id}"))]);
        assert!(matches!(g.admit(&Method::GET, "/", "", &h, None), Ok(Visitor::Owner { .. })));
        g.end_session(&id);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &h, None)), 303);
    }

    #[test]
    fn mcp_needs_the_bearer_token_in_the_header() {
        let g = guard(false);
        let call = |extra: &[(&'static str, &str)], query: &str| {
            let mut pairs = vec![("host", "127.0.0.1:8088")];
            pairs.extend_from_slice(extra);
            status(g.admit(&Method::POST, "/mcp", query, &headers(&pairs), None))
        };
        assert_eq!(call(&[], ""), 401);
        assert_eq!(call(&[("authorization", "Bearer wrong")], ""), 401);
        assert_eq!(call(&[("authorization", "bearer agent-token-0123456789")], ""), 401);
        assert_eq!(call(&[("authorization", "Bearer agent-token-0123456789")], ""), 200);
        assert_eq!(call(&[], "access_token=agent-token-0123456789"), 400);
        assert_eq!(call(&[("cookie", "token=agent-token-0123456789")], ""), 401);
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
            assert!(!g.check_password(attacker, "guess guess guess guess"));
        }
        assert!(g.paused(attacker).is_some_and(|s| s > 50));
        assert!(g.paused(owner).is_none());
        assert!(g.check_password(owner, "copper kettle river lamp"));
    }

    #[test]
    fn sessions_are_capped() {
        let g = guard(false);
        let first = g.start_session().unwrap_or_default();
        let _ = g.start_session();
        let _ = g.start_session();
        let h = headers(&[("host", "127.0.0.1:8088"), ("cookie", &format!("wick_session={first}"))]);
        assert_eq!(status(g.admit(&Method::GET, "/", "", &h, None)), 303, "the oldest session ended");
    }
}
