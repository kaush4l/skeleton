//! Handler tests: the real app (`main.rs`'s `app`: the guard, every page,
//! the API, MCP), called through actix-web's test service, against the
//! simulated machine (docs/judging CD-12). They prove, through the routes
//! a browser and an agent use:
//!
//! - nobody reaches a page without a login, and a foreign Host is refused
//!   before any handler;
//! - **every form that changes something is refused without its CSRF
//!   token** (docs/judging CD-11: the rule is enforced here, not only by
//!   care), and the change does not happen;
//! - a logged-in owner gets job pages and the API; an agent gets only the
//!   tools its token's scope allows and never the owner's forms;
//! - a body over the limit is refused.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use actix_web::http::StatusCode;
use actix_web::test::{call_service, init_service, read_body, TestRequest};
use actix_web::web;
use serde_json::{json, Value};
use wick_router::applier::Pending;
use wick_router::journal::Journal;
use wick_router::simulated::Simulated;

use crate::config::{Autonomy, Mode, Scope};
use crate::guard::{Guard, Limits, Token, SESSION_COOKIE, TOKEN_ID_LENGTH};
use crate::lifecycle::{Lifecycle, Rules};
use crate::{app, health, html, schedule, secrets, Wick};

const HOST: &str = "127.0.0.1:8088";
const HERE: &str = "127.0.0.1:50000";
/// A read-scoped agent token, for MCP.
const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const REQUEST_LIMIT: usize = 64 * 1024;

/// A wickd on the simulated machine, in its own folder, with one agent
/// token (scope read).
fn wick(name: &str) -> (web::Data<Wick>, PathBuf) {
    let folder = std::env::temp_dir().join(format!("wickd-handlers-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let rules = Rules {
        mode: Mode::Apply,
        keep_window: Duration::from_secs(90),
        plan_lifetime: Duration::from_secs(900),
        most_plans: 8,
        look_cache: Duration::ZERO,
        agent_autonomy: Autonomy::Low,
        agent_pause: Duration::from_secs(300),
        // Most tests are not about the guard; its own tests set this false.
        without_wicks_firewall: true,
    };
    let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
    let pending = Pending::in_file(folder.join("state/pending-apply.json"), 4 << 20);
    let life = Lifecycle::start(Box::new(Simulated::new()), folder.join("settings"), Journal::in_memory(), pending, layouts, rules)
        .unwrap_or_else(|why| panic!("{why}"));
    let limits = Limits {
        idle: Duration::from_secs(600),
        longest: Duration::from_secs(3600),
        fresh: Duration::from_secs(300),
        most_sessions: 4,
        tries: 5,
        pause: Duration::from_secs(60),
        longest_pause: Duration::from_secs(3600),
        attempts_per_minute: 100,
        mcp_per_minute: 100,
        body_time: Duration::from_secs(5),
        body_most: REQUEST_LIMIT,
    };
    let token = Token {
        name: "reader".into(),
        id: TOKEN[..TOKEN_ID_LENGTH].into(),
        hash: secrets::hash(TOKEN).unwrap_or_default(),
        scope: Scope::Read,
        created: "x".into(),
    };
    let listen: Vec<SocketAddr> = HOST.parse().into_iter().collect();
    let journal = life.journal();
    let guard = Guard::new(&listen, &[], secrets::hash("copper kettle river lamp").ok(), vec![token], false, limits)
        .unwrap_or_else(|why| panic!("{why}"))
        .with_journal(journal.clone());
    let wick = Wick {
        life: Mutex::new(life),
        guard,
        started: Instant::now(),
        css: html::stylesheet(),
        default_layout: "tabs".into(),
        tuning: wick_core::Tuning::default(),
        settings: folder.join("settings"),
        listening: Vec::new(),
        health: health::new_monitor(),
        clock: Mutex::new(schedule::Runner::default()),
        journal,
        looking: Mutex::new(Default::default()),
        look_done: Condvar::new(),
    };
    (web::Data::new(wick), folder)
}

/// A logged-in owner: the session cookie, and the CSRF token its forms carry.
fn owner(wick: &Wick) -> (String, String) {
    let session = wick.guard.start_session([127, 0, 0, 1].into()).unwrap_or_default();
    let csrf = wick.guard.csrf_of(&session).unwrap_or_default();
    (format!("{SESSION_COOKIE}={session}"), csrf)
}

fn get(path: &str) -> TestRequest {
    TestRequest::get()
        .uri(path)
        .peer_addr(HERE.parse().unwrap_or_else(|_| SocketAddr::from(([127, 0, 0, 1], 1))))
        .insert_header(("host", HOST))
}

fn post(path: &str) -> TestRequest {
    TestRequest::post()
        .uri(path)
        .peer_addr(HERE.parse().unwrap_or_else(|_| SocketAddr::from(([127, 0, 0, 1], 1))))
        .insert_header(("host", HOST))
        .insert_header(("origin", format!("http://{HOST}")))
}

/// Run a test body on actix's runtime (no macros crate).
fn run<F: std::future::Future<Output = ()>>(test: F) {
    actix_web::rt::System::new().block_on(test);
}

#[test]
fn a_page_without_a_login_goes_to_the_login_page_with_every_hardening_header() {
    let (wick, folder) = wick("no-login");
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let answer = call_service(&app, get("/c/system").to_request()).await;
        assert_eq!(answer.status(), StatusCode::SEE_OTHER);
        assert_eq!(answer.headers().get("location").and_then(|v| v.to_str().ok()), Some("/login"));
        for header in ["content-security-policy", "x-frame-options", "x-content-type-options", "cache-control"] {
            assert!(answer.headers().get(header).is_some(), "{header}");
        }
        let foreign = call_service(&app, get("/login").insert_header(("host", "evil.example:8088")).to_request()).await;
        assert_eq!(foreign.status(), StatusCode::MISDIRECTED_REQUEST);
    });
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn every_form_that_changes_something_is_refused_without_its_csrf_token() {
    let (wick, folder) = wick("csrf");
    let (cookie, csrf) = owner(&wick);
    let shared = wick.clone();
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let forms = [
            ("/c/wireless-network", "channel=36"),
            ("/plans/p-0/apply", ""),
            ("/plans/p-0/approve", ""),
            ("/keep", ""),
            ("/undo", ""),
            ("/logout", ""),
            ("/prefs", "theme=dark"),
            ("/admin/password", "current=x&new=y&again=y"),
            ("/admin/token", "name=sneaky&scope=apply&password=x"),
            ("/admin/revoke", "name=reader"),
            ("/admin/sign-out-everywhere", ""),
        ];
        for (path, body) in forms {
            for form in [body.to_string(), format!("{body}&csrf=0000")] {
                let request = post(path)
                    .insert_header(("cookie", cookie.as_str()))
                    .insert_header(("content-type", "application/x-www-form-urlencoded"))
                    .set_payload(form.clone())
                    .to_request();
                let answer = call_service(&app, request).await;
                assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{path} with {form:?}");
            }
        }
        let journal = shared.journal.recent(100).join("\n");
        assert!(!journal.contains("proposed a change"), "nothing was proposed: {journal}");
        assert!(shared.guard.tokens().iter().any(|t| t.name == "reader"), "no token was revoked");
        assert!(shared.guard.csrf_of(cookie.trim_start_matches("wick_session=")).is_some(), "nobody was logged out");
        let with_token = post("/c/wireless-network")
            .insert_header(("cookie", cookie.as_str()))
            .insert_header(("content-type", "application/x-www-form-urlencoded"))
            .set_payload(format!("channel=36&csrf={csrf}"))
            .to_request();
        assert_eq!(call_service(&app, with_token).await.status(), StatusCode::SEE_OTHER, "with its token the same form works");
    });
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_logged_in_owner_gets_job_pages_and_the_api() {
    let (wick, folder) = wick("owner");
    let (cookie, _) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let page = call_service(&app, get("/c/wireless-network").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(page.status(), StatusCode::OK);
        let html = String::from_utf8_lossy(&read_body(page).await).into_owned();
        assert!(html.contains("<html") && html.contains("hostapd"), "the job's page, drawn from a look");
        let api = call_service(&app, get("/api/jobs").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(api.status(), StatusCode::OK);
        let jobs: Value = serde_json::from_slice(&read_body(api).await).unwrap_or_default();
        assert_eq!(jobs["jobs"].as_array().map(Vec::len), Some(27));
        let missing = call_service(&app, get("/c/no-such-job").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    });
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn an_agent_gets_only_the_tools_its_scope_allows_and_never_the_owners_forms() {
    let (wick, folder) = wick("agent");
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
        let bearer = format!("Bearer {TOKEN}");
        let without = post("/mcp").insert_header(("content-type", "application/json")).set_payload(list.to_string()).to_request();
        assert_eq!(call_service(&app, without).await.status(), StatusCode::UNAUTHORIZED);
        let with = post("/mcp")
            .insert_header(("content-type", "application/json"))
            .insert_header(("authorization", bearer.as_str()))
            .set_payload(list.to_string())
            .to_request();
        let answer = call_service(&app, with).await;
        assert_eq!(answer.status(), StatusCode::OK);
        let body: Value = serde_json::from_slice(&read_body(answer).await).unwrap_or_default();
        let names: Vec<&str> =
            body["result"]["tools"].as_array().map(|t| t.iter().filter_map(|t| t["name"].as_str()).collect()).unwrap_or_default();
        assert_eq!(names, ["look"], "a read token sees look only");
        let form = post("/admin/token")
            .insert_header(("authorization", bearer.as_str()))
            .insert_header(("content-type", "application/x-www-form-urlencoded"))
            .set_payload("name=mine&scope=apply")
            .to_request();
        let refused = call_service(&app, form).await;
        assert!(refused.status().is_client_error(), "an agent's token never reaches the owner's forms: {}", refused.status());
    });
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_body_larger_than_the_limit_is_refused_before_any_handler() {
    let (wick, folder) = wick("big");
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let big = format!("password={}", "x".repeat(REQUEST_LIMIT + 1));
        let request = post("/login").insert_header(("content-type", "application/x-www-form-urlencoded")).set_payload(big).to_request();
        assert_eq!(call_service(&app, request).await.status(), StatusCode::PAYLOAD_TOO_LARGE);
    });
    let _ = std::fs::remove_dir_all(folder);
}
