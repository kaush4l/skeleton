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
//! - a body over the limit is refused;
//! - the web server's thread never waits for the lifecycle (WB2-07);
//! - in apply mode every page says when wick's gatekeeper is not running.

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
use crate::lifecycle::{Actor, Lifecycle, Rules};
use crate::wick::Wick;
use crate::{app, health, html, schedule, secrets};

const HOST: &str = "127.0.0.1:8088";
const HERE: &str = "127.0.0.1:50000";
/// A read-scoped agent token, for MCP.
const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const REQUEST_LIMIT: usize = 64 * 1024;

/// A wickd on the simulated machine, in its own folder, with one agent
/// token (scope read).
pub(crate) fn wick(name: &str) -> (web::Data<Wick>, PathBuf) {
    wick_in(name, true)
}

/// The same, saying whether `wickd.json` has `without_wicks_firewall`.
fn wick_in(name: &str, without_wicks_firewall: bool) -> (web::Data<Wick>, PathBuf) {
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
        without_wicks_firewall,
        answers_kept_most: crate::lifecycle::ANSWERS_KEPT_MOST,
        survey_kept: crate::lifecycle::SURVEY_KEPT,
    };
    let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
    let pending = Pending::in_file(folder.join("state/pending-apply.json"), 4 << 20);
    let mut life = Lifecycle::start(Box::new(Simulated::new()), folder.join("settings"), Journal::in_memory(), pending, layouts, rules)
        .unwrap_or_else(|why| panic!("{why}"));
    // As wickd does in the background once it listens (BD-06).
    while life.adopt_one() {}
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
    let machine = life.machine();
    let (layouts, pages) = (life.layouts().to_vec(), life.concepts().iter().map(|c| c.about()).collect());
    let guard = Guard::new(&listen, &[], secrets::hash("copper kettle river lamp").ok(), vec![token], false, limits)
        .unwrap_or_else(|why| panic!("{why}"))
        .with_journal(journal.clone());
    let wick = Wick {
        life: Mutex::new(life),
        guard: std::sync::Arc::new(guard),
        started: Instant::now(),
        css: html::stylesheet(),
        default_layout: "tabs".into(),
        tuning: wick_core::Tuning::default(),
        settings: folder.join("settings"),
        app_folder: folder.join("app"),
        listening: Vec::new(),
        health: health::new_monitor(),
        checks: Mutex::new(Default::default()),
        clock: Mutex::new(schedule::Runner::default()),
        journal,
        looking: Mutex::new(Default::default()),
        look_done: Condvar::new(),
        layouts,
        pages,
        wrong_passwords: Mutex::new(Default::default()),
        warnings: Vec::new(),
        graphs: Mutex::new(Default::default()),
        machine,
        steady: std::sync::Arc::new(crate::steady::Steady::new(&wick_core::Tuning::default())),
        cards: crate::cards(),
    };
    (web::Data::new(wick), folder)
}

/// A logged-in owner: the session cookie, and the CSRF token its forms carry.
pub(crate) fn owner(wick: &Wick) -> (String, String) {
    let session = wick.guard.start_session([127, 0, 0, 1].into()).unwrap_or_default();
    let csrf = wick.guard.csrf_of(&session).unwrap_or_default();
    (format!("{SESSION_COOKIE}={session}"), csrf)
}

pub(crate) fn get(path: &str) -> TestRequest {
    TestRequest::get()
        .uri(path)
        .peer_addr(HERE.parse().unwrap_or_else(|_| SocketAddr::from(([127, 0, 0, 1], 1))))
        .insert_header(("host", HOST))
}

pub(crate) fn post(path: &str) -> TestRequest {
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
        assert_eq!(answer.headers().get("location").and_then(|v| v.to_str().ok()), Some("/login?next=/c/system"));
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
            ("/admin/auto-check", ""),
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
        assert!(!journal.contains("auto check"), "the auto check did not run: {journal}");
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
        assert_eq!(jobs["jobs"].as_array().map(Vec::len), Some(wick_router::registry::built().len()), "every built job");
        let missing = call_service(&app, get("/c/no-such-job").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// The four views: the admin's login sees and opens all four from one top
/// nav; a household login only Home, a developer's the Dashboard and the
/// Developer console; neither sends a settings form (`roles.rs`).
#[cfg(all(feature = "learn", feature = "household", feature = "developer"))]
#[test]
fn each_role_sees_only_its_views() {
    let (wick, folder) = wick("views");
    let (cookie, _) = owner(&wick);
    let household = wick.guard.start_session([127, 0, 0, 1].into()).unwrap_or_default();
    wick.guard.give_role(&household, crate::roles::Role::Household);
    let developer = wick.guard.start_session([127, 0, 0, 1].into()).unwrap_or_default();
    wick.guard.give_role(&developer, crate::roles::Role::Developer);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let status = |path: &'static str, cookie: String| {
            let request = get(path).insert_header(("cookie", cookie)).to_request();
            let app = &app;
            async move {
                let answer = call_service(app, request).await;
                (answer.status(), String::from_utf8_lossy(&read_body(answer).await).into_owned())
            }
        };
        for path in ["/live", "/control", "/learn", "/household", "/dev", "/"] {
            let (code, html) = status(path, cookie.clone()).await;
            assert_eq!(code, StatusCode::OK, "{path}");
            let nav = html.split("aria-label=\"Views\">").nth(1).and_then(|n| n.split("</nav>").next()).unwrap_or_default().to_string();
            let mut at = 0;
            for view in ["/live", "/control", "/learn", "/household", "/dev"] {
                let here = nav.find(&format!("href=\"{view}\"")).unwrap_or_else(|| panic!("{path}: {view} in {nav}"));
                assert!(here >= at, "Dashboard · Control · Learn · Home · Developer: {nav}");
                at = here;
            }
        }
        let (_, control) = status("/control", cookie.clone()).await;
        for area in ["Internet", "Home network", "Privacy &amp; ad block", "Devices", "System"] {
            assert!(control.contains(area), "Control has the area {area}");
        }
        assert!(control.contains("<summary") && control.contains("Advanced"), "the advanced part is folded");
        assert!(control.contains("href=\"/c/blocklist\"") && control.contains("href=\"/learn#section-control\""), "{control}");
        for (old, new) in [("/admin", "/control"), ("/guide", "/learn")] {
            let answer = call_service(&app, get(old).insert_header(("cookie", cookie.clone())).to_request()).await;
            assert_eq!(answer.status(), StatusCode::PERMANENT_REDIRECT, "{old}");
            assert_eq!(answer.headers().get("location").and_then(|l| l.to_str().ok()), Some(new));
        }
        let (_, learn) = status("/learn", cookie.clone()).await;
        assert!(learn.contains("Best setup") && learn.contains("Tailscale") && learn.contains("href=\"/concepts\""), "{learn}");
        let household = format!("{SESSION_COOKIE}={household}");
        let (code, html) = status("/household", household.clone()).await;
        assert_eq!(code, StatusCode::OK);
        assert!(
            html.contains("Is the internet OK?") && !html.contains("href=\"/dev\"") && !html.contains("popovertarget=\"menu\""),
            "{html}"
        );
        for path in ["/live", "/dev", "/state", "/", "/control", "/c/blocklist", "/api/jobs"] {
            assert_eq!(status(path, household.clone()).await.0, StatusCode::FORBIDDEN, "household: {path}");
        }
        for path in ["/learn", "/learn/glossary", "/concepts"] {
            assert_eq!(status(path, household.clone()).await.0, StatusCode::OK, "household: {path}");
        }
        let developer = format!("{SESSION_COOKIE}={developer}");
        for path in ["/live", "/dev", "/state", "/concepts", "/learn"] {
            assert_eq!(status(path, developer.clone()).await.0, StatusCode::OK, "developer: {path}");
        }
        for path in ["/household", "/", "/c/blocklist", "/control"] {
            assert_eq!(status(path, developer.clone()).await.0, StatusCode::FORBIDDEN, "developer: {path}");
        }
        let form = post("/c/blocklist").insert_header(("cookie", developer.as_str())).to_request();
        assert_eq!(call_service(&app, form).await.status(), StatusCode::FORBIDDEN, "no settings form but an admin's");
    });
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(feature = "mcp")]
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
        assert_eq!(names, ["look", "check"], "a read token sees the tools that only look");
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

/// Poll two requests side by side on the one test thread: `slow` (which
/// needs the lifecycle) first, then `quick`. Returns how long `quick` took.
/// If `slow` waited for the lifecycle on this thread, `quick` would wait
/// with it.
async fn quick_beside_slow<A: std::future::Future, B: std::future::Future>(slow: A, quick: B) -> Duration {
    let started = Instant::now();
    let (mut slow, mut quick) = (std::pin::pin!(slow), std::pin::pin!(quick));
    let (mut slow_done, mut quick_took) = (false, None);
    std::future::poll_fn(|cx| {
        if !slow_done {
            slow_done = slow.as_mut().poll(cx).is_ready();
        }
        if quick_took.is_none() && quick.as_mut().poll(cx).is_ready() {
            quick_took = Some(started.elapsed());
        }
        match (slow_done, quick_took) {
            (true, Some(_)) => std::task::Poll::Ready(()),
            _ => std::task::Poll::Pending,
        }
    })
    .await;
    quick_took.unwrap_or_default()
}

#[test]
fn the_web_servers_thread_never_waits_for_the_lifecycle() {
    let (wick, folder) = wick("no-wait");
    let (cookie, _) = owner(&wick);
    let held = wick.clone();
    let (holding, held_now) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        let _life = held.life();
        let _ = holding.send(());
        std::thread::sleep(Duration::from_millis(1500));
    });
    let _ = held_now.recv();
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let status_page = call_service(&app, get("/").insert_header(("cookie", cookie.as_str())).to_request());
        let stylesheet = call_service(&app, get("/style.css").to_request());
        let took = quick_beside_slow(status_page, stylesheet).await;
        assert!(took < Duration::from_millis(1000), "the stylesheet waited {took:?} for a lifecycle it never needs");
    });
    let _ = holder.join();
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn in_apply_mode_every_page_says_while_wicks_gatekeeper_is_not_running() {
    for (without, shown) in [(false, true), (true, false)] {
        let (wick, folder) = wick_in(&format!("guard-banner-{without}"), without);
        let (cookie, _) = owner(&wick);
        run(async move {
            let app = init_service(app(wick, REQUEST_LIMIT)).await;
            for path in ["/", "/c/devices", "/learn"] {
                let page = call_service(&app, get(path).insert_header(("cookie", cookie.as_str())).to_request()).await;
                let html = String::from_utf8_lossy(&read_body(page).await).into_owned();
                assert_eq!(html.contains("no firewall of wick&#39;s"), shown, "{path}, without_wicks_firewall {without}");
            }
        });
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[test]
fn a_backup_file_comes_back_only_with_the_owners_token_and_only_as_a_plan() {
    let (wick, folder) = wick("backup-files");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let plain = r#"{"format": "wick-backup", "version": 1, "made": "unknown", "files": {}}"#;
        let body = |csrf: &str| {
            format!(
                "--b\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\n{csrf}\r\n--b\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nfrom-laptop\r\n--b\r\nContent-Disposition: form-data; name=\"backup\"; filename=\"x.json\"\r\n\r\n{plain}\r\n--b--\r\n"
            )
        };
        let send = |csrf: &str| {
            post("/backups")
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "multipart/form-data; boundary=b"))
                .set_payload(body(csrf))
                .to_request()
        };
        assert_eq!(call_service(&app, send("0000")).await.status(), StatusCode::FORBIDDEN, "without its CSRF token");
        let answer = call_service(&app, send(&csrf)).await;
        assert_eq!(answer.status(), StatusCode::SEE_OTHER);
        let plan = answer.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        assert!(plan.starts_with("/plans/p-"), "a plan to read and apply, nothing more: {plan}");
        let form = call_service(&app, get("/backups").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(form.status(), StatusCode::OK);
        let missing = call_service(&app, get("/backups/nightly").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let nobody = call_service(&app, get("/backups/nightly").to_request()).await;
        assert_eq!(nobody.status(), StatusCode::SEE_OTHER, "to the login page");
        let agent =
            call_service(&app, get("/backups/nightly").insert_header(("authorization", format!("Bearer {TOKEN}"))).to_request()).await;
        assert_eq!(agent.status(), StatusCode::SEE_OTHER, "an agent's token never reaches the owner's files");
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// DD-WRT's settings come across only as plans the owner reads (A146):
/// owner-only, with the CSRF token; the Wi-Fi password is in the plan but
/// never on a page; the admin password is listed as left out, never read;
/// nothing runs. The settings are made up here (no real backup).
#[cfg(feature = "ddwrt-import")]
#[test]
fn dd_wrt_settings_come_across_only_as_plans_with_the_password_hidden_on_every_page() {
    let (wick, folder) = wick("dd-wrt");
    let (cookie, csrf) = owner(&wick);
    let shared = wick.clone();
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let nvram = "router_name=attic\nntp_enable=1\nwlan0_ssid=Upstairs\nwlan0_channel=5180\nwlan0_channelbw=80\nwlan0_akm=psk2 psk3\nwlan0_wpa_psk=made-up-pass-phrase\nhttp_passwd=$1$abcdefgh$notarealhash000000000\nsize: 300 bytes (100 left)\n";
        let body = |csrf: &str| {
            format!(
                "--b\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\n{csrf}\r\n--b\r\nContent-Disposition: form-data; name=\"pasted\"\r\n\r\n{nvram}\r\n--b--\r\n"
            )
        };
        let send = |csrf: &str| {
            post("/import/dd-wrt")
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "multipart/form-data; boundary=b"))
                .set_payload(body(csrf))
                .to_request()
        };
        assert_eq!(call_service(&app, send("0000")).await.status(), StatusCode::FORBIDDEN, "without its CSRF token");
        let nobody = call_service(&app, post("/import/dd-wrt").set_payload(body(&csrf)).to_request()).await;
        assert!(nobody.status().is_client_error(), "nobody without a login: {}", nobody.status());
        let answer = call_service(&app, send(&csrf)).await;
        assert_eq!(answer.status(), StatusCode::OK);
        let page = String::from_utf8_lossy(&read_body(answer).await).into_owned();
        assert!(page.contains("/plans/p-"), "a plan to open");
        assert!(page.contains("(hidden)") && !page.contains("made-up-pass-phrase"), "the Wi-Fi password is never shown");
        assert!(page.contains("http_passwd") && !page.contains("notarealhash"), "the admin login is listed, never read");
        let plans: Vec<String> = page.split("/plans/").skip(1).filter_map(|rest| rest.split('"').next()).map(str::to_string).collect();
        assert_eq!(plans.len(), 2, "the system's plan and the wireless network's: {plans:?}");
        for plan in plans {
            let shown = call_service(&app, get(&format!("/plans/{plan}")).insert_header(("cookie", cookie.as_str())).to_request()).await;
            assert_eq!(shown.status(), StatusCode::OK);
            let shown = String::from_utf8_lossy(&read_body(shown).await).into_owned();
            assert!(!shown.contains("made-up-pass-phrase"), "nor on a plan page");
        }
        let form = call_service(&app, get("/import/dd-wrt").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(form.status(), StatusCode::OK);
    });
    assert!(shared.life().concept("system").is_some_and(|c| !c.settings().contains("attic")), "nothing was applied or saved");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_new_tunnel_ends_config_is_shown_once_to_the_owner_with_its_qr_code_and_then_removed() {
    use wick_router::jobs::tunnel::{new_end, wireguard_nm};
    let (wick, folder) = wick("new-end");
    let (cookie, csrf) = owner(&wick);
    let config = "# new end: phone\n[Interface]\nPrivateKey = c2VjcmV0LWtleS1mb3ItdGhlLXRlc3Qtb25seS0xMjM=\nAddress = 10.8.0.2/32\n";
    let wrote = wick.life().machine().run(&wireguard_nm::WAY, &wick_core::Command::write_file(new_end::FILE, config).hiding("c2VjcmV0"));
    assert!(wrote.is_ok(), "{wrote:?}");
    run(async move {
        let app = init_service(app(wick.clone(), REQUEST_LIMIT)).await;
        let nobody = call_service(&app, post("/tunnel/new-end").set_form([("csrf", csrf.as_str())]).to_request()).await;
        assert_eq!(nobody.status(), StatusCode::UNAUTHORIZED, "nobody logged in");
        let agent =
            call_service(&app, get("/tunnel/new-end").insert_header(("authorization", format!("Bearer {TOKEN}"))).to_request()).await;
        assert_eq!(agent.status(), StatusCode::SEE_OTHER, "an agent's token never reaches it");
        let with_cookie = |request: TestRequest| request.insert_header(("cookie", cookie.as_str()));
        let page = read_body(call_service(&app, with_cookie(get("/c/tunnel")).to_request()).await).await;
        let page = String::from_utf8_lossy(&page).to_string();
        assert!(
            page.contains("The new end <strong>phone</strong> has a config waiting") && !page.contains("c2VjcmV0"),
            "the page names it, never shows it"
        );
        let forged = call_service(&app, with_cookie(post("/tunnel/new-end")).set_form([("csrf", "0000")]).to_request()).await;
        assert_eq!(forged.status(), StatusCode::FORBIDDEN, "without its CSRF token");
        let shown = call_service(&app, with_cookie(post("/tunnel/new-end")).set_form([("csrf", csrf.as_str())]).to_request()).await;
        assert_eq!(shown.headers().get("cache-control").and_then(|v| v.to_str().ok()), Some("no-store"));
        let shown = String::from_utf8_lossy(&read_body(shown).await).to_string();
        assert!(shown.contains("<svg") && shown.contains("PrivateKey = c2VjcmV0"), "{shown}");
        assert!(shown.contains("the router has removed it"));
        assert!(matches!(
            wick.life().machine().look(&wireguard_nm::WAY, &wick_core::Look::file(new_end::FILE)),
            wick_core::Answer::NoSuchFile
        ));
        let again = call_service(&app, with_cookie(post("/tunnel/new-end")).set_form([("csrf", csrf.as_str())]).to_request()).await;
        let again = String::from_utf8_lossy(&read_body(again).await).to_string();
        assert!(again.contains("No new end") && !again.contains("c2VjcmV0"), "shown once only: {again}");
        assert!(wick.journal.recent(50).join("\n").contains("was shown the new tunnel end phone's config once"));
    });
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_live_graphs_are_the_owners_and_reload_themselves() {
    let (wick, folder) = wick("graphs");
    let (cookie, _) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        for _ in 0..2 {
            let answer = call_service(&app, get("/graphs").insert_header(("cookie", cookie.as_str())).to_request()).await;
            assert_eq!(answer.status(), StatusCode::OK);
        }
        let answer = call_service(&app, get("/graphs").insert_header(("cookie", cookie.as_str())).to_request()).await;
        let body = String::from_utf8(actix_web::test::read_body(answer).await.to_vec()).unwrap_or_default();
        assert!(body.contains("http-equiv=\"refresh\"") && body.contains("wlx020000000a90"), "the uplink graph: {body}");
        let nobody = call_service(&app, get("/graphs").to_request()).await;
        assert_eq!(nobody.status(), StatusCode::SEE_OTHER, "to the login page");
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// A145: each layout draws its own skin (a class, its stylesheet) and the
/// frame pieces that look needs; the Simple layout keeps wick's own look.
#[cfg(feature = "skins")]
#[test]
fn each_layout_draws_its_skin_and_the_frame_pieces_it_needs() {
    let (wick, folder) = wick("skins");
    let (cookie, _) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let mut pages = Vec::new();
        for layout in ["tabs", "sidebar", "simple"] {
            let request = get("/c/wireless-network").insert_header(("cookie", format!("{cookie}; wick_layout={layout}"))).to_request();
            let answer = call_service(&app, request).await;
            assert_eq!(answer.status(), StatusCode::OK, "{layout}");
            pages.push(String::from_utf8_lossy(&read_body(answer).await).to_string());
        }
        let (tabs, side, simple) = (&pages[0], &pages[1], &pages[2]);
        assert!(tabs.starts_with("<!doctype html><html lang=\"en\" class=\"skin-blue-tabs\""), "{tabs}");
        // Linked by the static files' version, so a browser keeps it (steady.rs).
        assert!(tabs.contains(&format!("<link rel=\"stylesheet\" href=\"/skins/blue-tabs.css?v={}\">", crate::assets::asset_version())));
        assert!(tabs.contains("<dl class=\"glance\" aria-label=\"This router now\">") && tabs.contains("<dt>Router name</dt>"));
        assert!(!tabs.contains("<dd>unknown</dd>"), "the simulated board answers every line of the glance");
        assert!(tabs.contains("<aside class=\"help-column\" aria-label=\"Help\">"), "the help column beside the form");
        assert!(tabs.contains("<div class=\"actions\"><button class=\"primary\" type=\"submit\">"), "the button bar");
        assert!(side.starts_with("<!doctype html><html lang=\"en\" class=\"skin-dark-bar\""), "{side}");
        let (menu, header_end) = (side.find("<nav class=\"menu sidebar\"").unwrap_or(usize::MAX), side.find("</header>").unwrap_or(0));
        assert!(menu < header_end, "the menu is drawn in the top bar");
        assert!(!side.contains("<details open><summary>"), "no section starts open over the page");
        assert!(!side.contains("help-column"));
        for drawn in [tabs, side] {
            assert_eq!(drawn.matches("<nav class=\"menu").count(), 1, "one menu");
        }
        assert!(simple.contains("<nav class=\"dash-nav\"") && !simple.contains("<nav class=\"menu"), "Simple is the shell: {simple}");
        assert!(!simple.contains("skin-") && !simple.contains("class=\"glance\"") && !simple.contains("/skins/"), "{simple}");
        let css = call_service(&app, get("/skins/dark-bar.css").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(css.status(), StatusCode::OK);
        assert_eq!(css.headers().get("content-type").and_then(|v| v.to_str().ok()), Some("text/css; charset=utf-8"));
        let none = call_service(&app, get("/skins/../style.css").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_ne!(none.status(), StatusCode::OK);
        let unknown = call_service(&app, get("/skins/glitter.css").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// Where a redirect sends the browser.
fn location<B>(answer: &actix_web::dev::ServiceResponse<B>) -> String {
    answer.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
}

/// UI-2, BB-10: Apply, Keep and Undo answer with 303 to the change's own
/// page (post, redirect, get), so a reload, a double click or the keep
/// timer's reload never sends the form again; that page reads the state of
/// the change; a refusal is 409, not 200.
#[test]
fn apply_keep_and_undo_answer_with_the_changes_own_page_and_a_refusal_is_409() {
    let (wick, folder) = wick("post-redirect-get");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let form = |path: &str, body: String| {
            post(path)
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "application/x-www-form-urlencoded"))
                .set_payload(body)
                .to_request()
        };
        let proposed = call_service(&app, form("/c/wireless-network", format!("channel=36&csrf={csrf}"))).await;
        let plan_page = location(&proposed);
        assert!(plan_page.starts_with("/plans/p-"), "{plan_page}");
        let apply = format!("{plan_page}/apply");
        let applied = call_service(&app, form(&apply, format!("csrf={csrf}"))).await;
        assert_eq!(applied.status(), StatusCode::SEE_OTHER, "Apply answers with a redirect");
        assert_eq!(location(&applied), plan_page, "to the change's own page");
        let shown = call_service(&app, get(&plan_page).insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(shown.status(), StatusCode::OK);
        let shown = String::from_utf8_lossy(&read_body(shown).await).into_owned();
        assert!(shown.contains("<title>Applied: waiting for Keep"), "not titled Done: {shown}");
        assert!(shown.contains("keep.js"), "the countdown runs on the page read by GET");
        assert!(
            !shown.contains("press Keep within") && shown.matches("every step is undone").count() == 1,
            "the card does not repeat the Keep banner (UX-39): {shown}"
        );
        let again = call_service(&app, form(&apply, format!("csrf={csrf}"))).await;
        assert_eq!((again.status(), location(&again)), (StatusCode::SEE_OTHER, plan_page.clone()), "a second Apply shows the same change");
        let kept = call_service(&app, form("/keep", format!("csrf={csrf}"))).await;
        assert_eq!((kept.status(), location(&kept)), (StatusCode::SEE_OTHER, plan_page.clone()));
        let shown = call_service(&app, get(&plan_page).insert_header(("cookie", cookie.as_str())).to_request()).await;
        let shown = String::from_utf8_lossy(&read_body(shown).await).into_owned();
        assert!(shown.contains("<title>Kept") && !shown.contains("Keep the change to"), "{shown}");
        let late = call_service(&app, form(&apply, format!("csrf={csrf}"))).await;
        assert_eq!(late.status(), StatusCode::SEE_OTHER, "Back and Apply again after Keep only shows that it was kept");
        let second_keep = call_service(&app, form("/keep", format!("csrf={csrf}"))).await;
        assert_eq!(second_keep.status(), StatusCode::CONFLICT, "nothing to keep: refused");
        let undo = call_service(&app, form("/undo", format!("csrf={csrf}"))).await;
        assert_eq!(undo.status(), StatusCode::CONFLICT, "nothing to undo: refused");
        let unknown = call_service(&app, form("/plans/p-00/apply", format!("csrf={csrf}"))).await;
        assert_eq!(unknown.status(), StatusCode::CONFLICT, "no such plan: refused");
        let body = String::from_utf8_lossy(&read_body(unknown).await).into_owned();
        assert!(!body.contains("keep.js"), "a form's answer never runs the countdown");
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// UI-11, BB-8: a good login goes back to the page asked for, only when it
/// is one of wickd's own paths; logging out says so; a login form's token
/// logs in once.
#[test]
fn a_login_goes_back_to_the_page_asked_for_once_and_logging_out_says_so() {
    let (wick, folder) = wick("login-next");
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        for (next, lands) in [
            ("/c/wireless-network", "/c/wireless-network"),
            ("/c/uplink?at=3", "/c/uplink?at=3"),
            ("//evil.example/x", "/live"),
            ("https://evil.example", "/live"),
            ("/\\evil.example", "/live"),
            ("/login", "/live"),
        ] {
            let form = call_service(&app, get(&format!("/login?next={}", html::query_value(next))).to_request()).await;
            let cookie = form.headers().get("set-cookie").and_then(|v| v.to_str().ok()).unwrap_or_default();
            let cookie = cookie.split(';').next().unwrap_or_default().to_string();
            let page = String::from_utf8_lossy(&read_body(form).await).into_owned();
            let csrf = page.split("name=\"csrf\" value=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or_default().to_string();
            let login = |csrf: &str| {
                post("/login")
                    .insert_header(("cookie", cookie.as_str()))
                    .insert_header(("content-type", "application/x-www-form-urlencoded"))
                    .set_payload(format!("csrf={csrf}&next={}&password=copper+kettle+river+lamp", html::query_value(next)))
                    .to_request()
            };
            let answer = call_service(&app, login(&csrf)).await;
            assert_eq!((answer.status(), location(&answer)), (StatusCode::SEE_OTHER, lands.to_string()), "next={next}");
            let again = call_service(&app, login(&csrf)).await;
            assert_eq!(again.status(), StatusCode::OK, "the same login form a second time: no second session");
            let again = String::from_utf8_lossy(&read_body(again).await).into_owned();
            assert!(again.contains("The login form had expired"), "{again}");
        }
        let out = call_service(&app, get("/login?out=1").to_request()).await;
        let out = String::from_utf8_lossy(&read_body(out).await).into_owned();
        assert!(out.contains("You are logged out."));
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// UI-5, BB-11: a file that is not a backup is answered on the upload form,
/// the problem under the file field in the words of what was done, the
/// name kept; a post that is not multipart names the form it came from.
#[test]
fn a_file_that_is_not_a_backup_is_answered_on_the_upload_form() {
    let (wick, folder) = wick("backup-wrong-file");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let body = format!(
            "--b\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\n{csrf}\r\n--b\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nold-one\r\n--b\r\nContent-Disposition: form-data; name=\"backup\"; filename=\"old.json\"\r\n\r\n{{\"made\":\"up\"}}\r\n--b--\r\n"
        );
        let request = post("/backups")
            .insert_header(("cookie", cookie.as_str()))
            .insert_header(("content-type", "multipart/form-data; boundary=b"))
            .set_payload(body)
            .to_request();
        let answer = call_service(&app, request).await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let page = String::from_utf8_lossy(&read_body(answer).await).into_owned();
        assert!(page.contains("id=\"file\" name=\"backup\"") && page.contains("aria-describedby=\"file-problem\""), "{page}");
        assert!(page.contains("This file is not a wick-router backup") && !page.contains("line 1 column"), "{page}");
        assert!(page.contains("value=\"old-one\""), "the name is kept");
        for form in ["/backups", "/import/dd-wrt"].into_iter().filter(|f| *f == "/backups" || crate::addons::has("ddwrt-import")) {
            let plain = post(form)
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "application/x-www-form-urlencoded"))
                .set_payload(format!("csrf={csrf}&pasted=a=b"))
                .to_request();
            let answer = call_service(&app, plain).await;
            assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
            let says = String::from_utf8_lossy(&read_body(answer).await).into_owned();
            assert!(says.contains(&format!("the form on {form} ")), "{form}: {says}");
        }
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// UI-6: every control the Backup page names in quotes is on the page (a
/// label, a choice, a link or a heading), and the file upload is named.
/// Quoted examples (with a colon or a number) and words of a file (in small
/// letters) are not names of controls.
#[test]
fn every_control_the_backup_page_names_is_on_it() {
    let (wick, folder) = wick("backup-names");
    let (cookie, _) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let page = call_service(&app, get("/c/backup").insert_header(("cookie", cookie.as_str())).to_request()).await;
        let page = String::from_utf8_lossy(&read_body(page).await).into_owned();
        let quoted: Vec<&str> = page
            .split("&quot;")
            .skip(1)
            .step_by(2)
            .filter(|q| q.starts_with(|c: char| c.is_ascii_uppercase()))
            .filter(|q| q.len() < 60 && !q.contains(['<', ':']) && !q.chars().any(|c| c.is_ascii_digit()))
            .collect();
        assert!(!quoted.is_empty());
        // wickd's own setting (wickd.json), named where the paste box's size is said.
        let elsewhere = ["Largest request"];
        for name in quoted.into_iter().filter(|q| !elsewhere.contains(q)) {
            assert!(page.contains(&format!(">{name}")), "\"{name}\" is named on the Backup page but is no control on it");
        }
        assert!(page.contains("href=\"/backups\""), "the file upload is linked");
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// UI-9, the page's part: a changed password is a row of "What changes",
/// hidden on both sides.
#[test]
fn a_changed_password_is_a_row_of_what_changes_hidden_on_both_sides() {
    let (wick, folder) = wick("password-row");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let proposed = post("/c/wireless-network")
            .insert_header(("cookie", cookie.as_str()))
            .insert_header(("content-type", "application/x-www-form-urlencoded"))
            .set_payload(format!("password=a-made-up-new-one&csrf={csrf}"))
            .to_request();
        let plan = location(&call_service(&app, proposed).await);
        assert!(plan.starts_with("/plans/p-"), "{plan}");
        let page = call_service(&app, get(&plan).insert_header(("cookie", cookie.as_str())).to_request()).await;
        let page = String::from_utf8_lossy(&read_body(page).await).into_owned();
        let changes = page.split("What changes").nth(1).unwrap_or_default();
        assert!(changes.contains("Password") && changes.contains("(hidden)"), "{page}");
        assert!(!page.contains("a-made-up-new-one"));
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// P-L1, K-9: the Guide links the course and "Moving from DD-WRT", and no
/// link on them points at a file the program does not serve.
#[cfg(feature = "learn")]
#[test]
fn the_guide_links_the_course_and_moving_from_dd_wrt_with_no_link_to_an_unserved_file() {
    let (wick, folder) = wick("guide-course");
    let (cookie, _) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let page = |path: &'static str| get(path).insert_header(("cookie", cookie.as_str())).to_request();
        let guide = String::from_utf8_lossy(&read_body(call_service(&app, page("/learn")).await).await).into_owned();
        for path in ["/guide/course", "/guide/moving-from-dd-wrt"] {
            assert!(guide.contains(&format!("href=\"{path}\"")), "the Guide links {path}");
        }
        // The course is served lesson by lesson under /learn/course; its old
        // address sends there.
        assert_eq!(call_service(&app, page("/guide/course")).await.status(), StatusCode::PERMANENT_REDIRECT);
        for path in ["/learn/course", "/learn/course/01-what-is-a-network", "/guide/moving-from-dd-wrt"] {
            let answer = call_service(&app, page(path)).await;
            assert_eq!(answer.status(), StatusCode::OK, "{path}");
            let html = String::from_utf8_lossy(&read_body(answer).await).into_owned();
            let hrefs: Vec<&str> = html.split("href=\"").skip(1).filter_map(|r| r.split('"').next()).collect();
            assert!(hrefs.iter().all(|h| !h.contains(".md")), "{path}: {hrefs:?}");
        }
        let course = String::from_utf8_lossy(&read_body(call_service(&app, page("/learn/course")).await).await).into_owned();
        assert!(course.contains("href=\"/learn/course/01-what-is-a-network\"") && course.contains("href=\"/learn/glossary\""), "{course}");
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// K-1: a token the owner lets see who is at home says so on its row of
/// Admin access, and one made without that word does not.
#[test]
fn a_tokens_row_says_whether_it_may_see_who_is_at_home() {
    let (wick, folder) = wick("people-row");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        for (name, people) in [("family-helper", "&people=on"), ("plain-helper", "")] {
            let made = post("/admin/token")
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "application/x-www-form-urlencoded"))
                .set_payload(format!("name={name}&scope=read&password=copper+kettle+river+lamp{people}&csrf={csrf}"))
                .to_request();
            assert_eq!(call_service(&app, made).await.status(), StatusCode::OK, "{name} is made");
        }
        let page = call_service(&app, get("/c/admin-access").insert_header(("cookie", cookie.as_str())).to_request()).await;
        let page = String::from_utf8_lossy(&read_body(page).await).into_owned();
        let row =
            |name: &str| page.split("<tr").find(|r| r.contains(name)).and_then(|r| r.split("</tr>").next()).unwrap_or_default().to_string();
        assert!(row("family-helper").contains("who is at home"), "{}", row("family-helper"));
        assert!(!row("plain-helper").is_empty() && !row("plain-helper").contains("who is at home"), "{}", row("plain-helper"));
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// K-1: the make-token form asks whether the token may see who is at home;
/// a token made with the box ticked reads Devices, one made without is
/// refused.
#[test]
fn a_token_made_with_the_people_box_reads_devices_and_one_without_is_refused() {
    let (wick, folder) = wick("people-form");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let page = call_service(&app, get("/c/admin-access").insert_header(("cookie", cookie.as_str())).to_request()).await;
        let page = String::from_utf8_lossy(&read_body(page).await).into_owned();
        assert!(page.contains("name=\"people\"") && page.contains("May see who is at home"), "the form asks");
        for (name, people, status) in [("family-helper", "&people=on", StatusCode::OK), ("plain-helper", "", StatusCode::FORBIDDEN)] {
            let made = post("/admin/token")
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "application/x-www-form-urlencoded"))
                .set_payload(format!("name={name}&scope=read&password=copper+kettle+river+lamp{people}&csrf={csrf}"))
                .to_request();
            let made = String::from_utf8_lossy(&read_body(call_service(&app, made).await).await).into_owned();
            let secret = made.split("<pre><code>").nth(1).and_then(|r| r.split("</code>").next()).unwrap_or_default().to_string();
            assert!(!secret.is_empty(), "{name}: the token is shown once");
            let read = get("/api/jobs/devices").insert_header(("authorization", format!("Bearer {secret}"))).to_request();
            assert_eq!(call_service(&app, read).await.status(), status, "{name}");
        }
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// BB-L4: errors come in two shapes, and the status code says the kind. A
/// person's address that names nothing gets a page; the API's and the
/// agents' door's get JSON (as `api.rs` and `mcp.rs` answer); never an
/// empty body or the web framework's own words.
#[test]
fn an_address_that_names_nothing_is_a_page_for_a_person_and_json_for_an_agent() {
    let (wick, folder) = wick("two-shapes");
    let (cookie, _) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        for path in ["/nothing-here", "/old/tabs/abc", "/old/tabs/99999", "/c/no-such-job"] {
            let answer = call_service(&app, get(path).insert_header(("cookie", cookie.as_str())).to_request()).await;
            assert_eq!(answer.status(), StatusCode::NOT_FOUND, "{path}");
            let kind = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            let body = String::from_utf8_lossy(&read_body(answer).await).into_owned();
            assert!(kind.starts_with("text/html") && body.contains("Not found"), "{path}: {kind} {body}");
        }
        for path in ["/api/nothing-here", "/api/jobs/no-such-job"] {
            let answer = call_service(&app, get(path).insert_header(("authorization", format!("Bearer {TOKEN}"))).to_request()).await;
            assert_eq!(answer.status(), StatusCode::NOT_FOUND, "{path}");
            let body: Value = serde_json::from_slice(&read_body(answer).await).unwrap_or_default();
            assert!(body["error"].as_str().is_some_and(|e| !e.is_empty()), "{path}: {body}");
        }
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// K-27: a whole DD-WRT settings file (here 200 KB) passes the request
/// limit on the import's own route, for the logged-in owner, and is read.
#[cfg(feature = "ddwrt-import")]
#[test]
fn a_large_dd_wrt_settings_file_is_read_by_the_import() {
    let (wick, folder) = wick("dd-wrt-large");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let mut nvram = String::from("router_name=attic\n");
        let mut n = 0;
        while nvram.len() < 200 * 1024 {
            nvram.push_str(&format!("filler_setting_{n}=some value nobody reads here\n"));
            n += 1;
        }
        let body = format!(
            "--b\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\n{csrf}\r\n--b\r\nContent-Disposition: form-data; name=\"pasted\"\r\n\r\n{nvram}\r\n--b--\r\n"
        );
        let mut sent = post("/import/dd-wrt")
            .insert_header(("cookie", cookie.as_str()))
            .insert_header(("content-type", "multipart/form-data; boundary=b"))
            .set_payload(body)
            .to_request();
        // Sent in chunks, as with no Content-Length: the route's own limit
        // is what is tested (with a Content-Length: the test below).
        sent.headers_mut().remove("content-length");
        let answer = call_service(&app, sent).await;
        let status = answer.status();
        let page = String::from_utf8_lossy(&read_body(answer).await).into_owned();
        assert_eq!(status, StatusCode::OK, "{}", page.get(..400).unwrap_or_default());
        assert!(page.contains("Settings from DD-WRT"), "{}", page.get(..400).unwrap_or_default());
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// K-27: a settings file that says its length in the head (as a browser's
/// form does) is taken by the import up to its own limit; the same length
/// to any other address, or more than the import's limit, is still 413.
#[cfg(feature = "ddwrt-import")]
#[test]
fn a_dd_wrt_file_that_says_its_length_is_taken_by_the_import_only() {
    let (wick, folder) = wick("dd-wrt-length");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let form = |size: usize| {
            let mut nvram = String::from("router_name=attic\n");
            let mut n = 0;
            while nvram.len() < size {
                nvram.push_str(&format!("filler_setting_{n}=some value nobody reads here\n"));
                n += 1;
            }
            format!("--b\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\n{csrf}\r\n--b\r\nContent-Disposition: form-data; name=\"pasted\"\r\n\r\n{nvram}\r\n--b--\r\n")
        };
        let over = crate::gate::IMPORT_MOST + 1;
        let (login, agent) = (("cookie", cookie.clone()), ("authorization", format!("Bearer {TOKEN}")));
        // A stranger and an agent (whose door is /mcp and /api/) are refused
        // before a byte of the body is read: the larger limit is the owner's.
        for (path, size, status, (name, value)) in [
            (crate::dropin::PATH, 200 * 1024, StatusCode::OK, login.clone()),
            ("/c/system", 200 * 1024, StatusCode::PAYLOAD_TOO_LARGE, login.clone()),
            (crate::dropin::PATH, over, StatusCode::PAYLOAD_TOO_LARGE, login),
            (crate::dropin::PATH, 200 * 1024, StatusCode::UNAUTHORIZED, ("cookie", String::new())),
            (crate::dropin::PATH, 200 * 1024, StatusCode::UNAUTHORIZED, agent),
        ] {
            let body = form(size);
            let length = body.len().to_string();
            let sent = post(path)
                .insert_header((name, value))
                .insert_header(("content-type", "multipart/form-data; boundary=b"))
                .insert_header(("content-length", length.as_str()))
                .set_payload(body)
                .to_request();
            let answer = call_service(&app, sent).await;
            let said = answer.status();
            let page = String::from_utf8_lossy(&read_body(answer).await).into_owned();
            assert_eq!(said, status, "{path} with {size} bytes: {}", page.get(..300).unwrap_or_default());
        }
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// BB-L7 and BB-L4: a form sent with a security token that is not this
/// login's is told so (not only "missing"), on a page, with 403: a job's
/// form, the owner's account forms and the DD-WRT import alike.
#[test]
fn a_form_with_another_logins_security_token_is_told_so_on_a_page() {
    let (wick, folder) = wick("wrong-csrf");
    let (cookie, _) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let forms = [
            ("/c/system", "application/x-www-form-urlencoded", "hostname=attic&csrf=not-this-logins".to_string()),
            ("/admin/token", "application/x-www-form-urlencoded", "name=x&scope=read&csrf=not-this-logins".to_string()),
            (
                "/import/dd-wrt",
                "multipart/form-data; boundary=b",
                "--b\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\nnot-this-logins\r\n--b--\r\n".to_string(),
            ),
            (
                "/backups",
                "multipart/form-data; boundary=b",
                "--b\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\nnot-this-logins\r\n--b--\r\n".to_string(),
            ),
            ("/admin/auto-check", "application/x-www-form-urlencoded", "csrf=not-this-logins".to_string()),
        ];
        for (path, kind, body) in forms.into_iter().filter(|(p, _, _)| *p != "/import/dd-wrt" || crate::addons::has("ddwrt-import")) {
            let sent =
                post(path).insert_header(("cookie", cookie.as_str())).insert_header(("content-type", kind)).set_payload(body).to_request();
            let answer = call_service(&app, sent).await;
            assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{path}");
            let html = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|v| v.starts_with("text/html"));
            let page = String::from_utf8_lossy(&read_body(answer).await).into_owned();
            assert!(html && page.contains("is not this login"), "{path}: {page}");
        }
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// An answer's content type and its body as text.
async fn kind_and_body<B: actix_web::body::MessageBody>(answer: actix_web::dev::ServiceResponse<B>) -> (String, String) {
    let kind = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    (kind, String::from_utf8_lossy(&read_body(answer).await).into_owned())
}

/// BB-L4: the guard's refusals come in the asker's shape: a page for a
/// person, `{"error"}` under `/api/`, JSON-RPC at `/mcp`; a backup that is
/// not there is a page too. Never a bare line of text.
#[test]
fn a_refusal_is_a_page_for_a_person_and_json_for_the_api_and_an_agent() {
    let (wick, folder) = wick("refusal-shapes");
    let (cookie, _) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        for path in ["/c/system", "/api/jobs", "/mcp"] {
            let sent = post(path).insert_header(("origin", "https://elsewhere.example")).set_payload("{}").to_request();
            let answer = call_service(&app, sent).await;
            assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{path}");
            let (kind, body) = kind_and_body(answer).await;
            let json: Value = serde_json::from_str(&body).unwrap_or_default();
            match path {
                "/mcp" => assert!(json["error"]["message"].as_str().is_some_and(|m| m.contains("other sites")), "{body}"),
                "/api/jobs" => assert!(json["error"].as_str().is_some_and(|m| m.contains("other sites")), "{body}"),
                _ => assert!(
                    kind.starts_with("text/html") && body.contains("<h1>Refused</h1>") && body.contains("other sites"),
                    "{kind} {body}"
                ),
            }
        }
        let gone = call_service(&app, get("/backups/no-such-copy").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(gone.status(), StatusCode::NOT_FOUND);
        let (kind, body) = kind_and_body(gone).await;
        assert!(kind.starts_with("text/html") && body.contains("no kept copy"), "{kind} {body}");
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// BB-L5: the import tool tells an agent each plan's impact in the MCP
/// tools' one word, `low` or `high`.
#[test]
fn an_agents_import_says_each_plans_impact_as_low_or_high() {
    let (wick, folder) = wick("import-impact");
    run(async move {
        let agent = crate::lifecycle::Actor::Agent(Scope::Plan, crate::lifecycle::TokenName::new("reader"));
        let nvram = "router_name=attic\nwlan0_channel=5180\n".to_string();
        let (_, data, refused) = crate::dropin::for_agent(&wick, nvram, agent).await;
        assert!(!refused, "{data}");
        let impacts: Vec<&str> = data["plans"].as_array().into_iter().flatten().filter_map(|p| p["impact"].as_str()).collect();
        assert!(!impacts.is_empty() && impacts.iter().all(|i| *i == "low" || *i == "high"), "{data}");
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// UI-4: on the showcase board wickd runs with `--machine simulated`, in
/// apply mode, the walk a person takes works: keep the gatekeeper, and a
/// Wi-Fi plan then offers Apply (it does not wait for the gatekeeper); with
/// wickd's own settings folder handed in, Backup's "Make a backup now"
/// finds the job files and makes a plan.
#[test]
fn on_the_showcase_board_the_gatekeeper_then_wi_fi_and_a_backup_can_be_planned() {
    let folder = std::env::temp_dir().join(format!("wickd-handlers-showcase-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let settings = folder.join("settings");
    let rules = Rules {
        mode: Mode::Apply,
        keep_window: Duration::from_secs(90),
        plan_lifetime: Duration::from_secs(900),
        most_plans: 8,
        look_cache: Duration::ZERO,
        agent_autonomy: Autonomy::Low,
        agent_pause: Duration::from_secs(300),
        without_wicks_firewall: false,
        answers_kept_most: crate::lifecycle::ANSWERS_KEPT_MOST,
        survey_kept: crate::lifecycle::SURVEY_KEPT,
    };
    let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
    let board = Simulated::showcase().with_settings(&settings);
    let life = Lifecycle::start(Box::new(board), settings.clone(), Journal::in_memory(), Pending::nowhere(), layouts, rules);
    let Ok(mut life) = life else { panic!("the showcase starts") };
    while life.adopt_one() {}
    let at = Duration::from_secs;
    let typed = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    let on = life.propose("gatekeeper", &typed(&[("on", "on")]), Actor::Owner, at(1)).unwrap_or_default();
    assert!(life.apply(&on, Actor::Owner, at(2)).is_ok(), "the gatekeeper goes on");
    assert!(life.keep(Actor::Owner, at(3)).is_ok(), "and is kept");
    let wifi = life.propose("wireless-network", &typed(&[("channel", "36")]), Actor::Owner, at(4)).unwrap_or_default();
    let page = format!("{:?}", life.plan_screen(&wifi, at(5)));
    assert!(!page.contains(crate::lifecycle::NO_GUARD) && page.contains("Apply"), "{page}");
    let backup = life
        .propose(
            "backup",
            &typed(&[
                ("task", "save"),
                ("name", "first-copy"),
                ("passphrase", "copper kettle river lamp"),
                ("passphrase_again", "copper kettle river lamp"),
            ]),
            Actor::Owner,
            at(6),
        )
        .unwrap_or_default();
    let planned = life.plan(&backup).map(|p| (p.proposal.problems().to_vec(), p.proposal.plan().is_empty()));
    assert!(planned.as_ref().is_some_and(|(problems, empty)| problems.is_empty() && !empty), "{planned:?}");
    let _ = std::fs::remove_dir_all(folder);
}

/// The health lane's words (b2-health, need 2): a slowdown is also a link
/// that loses many tests, and the Status page's card says so.
#[test]
fn how_the_network_has_been_says_a_slowdown_may_be_lost_tests() {
    let (wick, folder) = wick("lossy-words");
    let cards = format!("{:?}", crate::monitor::status_cards(&wick));
    assert!(cards.contains("slowdowns (answers took much longer than usual, or many tests got no answer)"), "{cards}");
    let _ = std::fs::remove_dir_all(folder);
}

/// UI-26: the page that asks for the password again names the change it
/// confirms (the job, in its title too) and leads back to the plan.
#[test]
fn the_password_again_page_names_the_change_and_leads_back_to_the_plan() {
    let (wick, folder) = wick("confirm-names");
    let (cookie, csrf) = owner(&wick);
    let session = cookie.split_once('=').map(|(_, s)| s.to_string()).unwrap_or_default();
    wick.guard.confirmed_ago(&session, Duration::from_secs(3600));
    let typed = vec![("on".to_string(), "on".to_string())];
    let plan = wick.life().propose("gatekeeper", &typed, Actor::Owner, wick.now()).unwrap_or_default();
    let title = wick.about("gatekeeper").map(|a| a.title.to_string()).unwrap_or_default();
    run(async move {
        let app = init_service(app(wick.clone(), REQUEST_LIMIT)).await;
        let asked = post(&format!("/plans/{plan}/apply"))
            .insert_header(("cookie", cookie.as_str()))
            .insert_header(("content-type", "application/x-www-form-urlencoded"))
            .set_payload(format!("csrf={csrf}"))
            .to_request();
        let answer = call_service(&app, asked).await;
        // UI-38: post, redirect, get: the page that asks is read by GET, so a
        // reload never sends the form again.
        assert_eq!(answer.status(), StatusCode::SEE_OTHER);
        assert_eq!(location(&answer), format!("/plans/{plan}/confirm?as=apply"));
        let shown = get(&format!("/plans/{plan}/confirm?as=apply")).insert_header(("cookie", cookie.as_str())).to_request();
        let answer = call_service(&app, shown).await;
        assert_eq!(answer.status(), StatusCode::OK);
        let page = String::from_utf8_lossy(&read_body(answer).await).into_owned();
        assert!(page.contains("Is it you?"), "the password is asked again: {page}");
        assert!(page.contains(&format!("action=\"/plans/{plan}/apply\"")), "the password goes to Apply: {page}");
        // A199: the card says why this change is high impact, in its own words.
        assert!(!page.contains("could cut someone off or open the router up. Type"), "{page}");
        let wrong = post(&format!("/plans/{plan}/apply"))
            .insert_header(("cookie", cookie.as_str()))
            .insert_header(("content-type", "application/x-www-form-urlencoded"))
            .set_payload(format!("csrf={csrf}&password=not-the-password-at-all"))
            .to_request();
        let wrong = call_service(&app, wrong).await;
        assert_eq!(wrong.status(), StatusCode::SEE_OTHER, "a wrong password is told on the GET page too");
        assert_eq!(location(&wrong), format!("/plans/{plan}/confirm?as=apply&said=wrong"));
        assert!(page.contains(&format!("<title>Confirm: {title}")), "the title names the job: {page}");
        assert!(page.contains(&format!("href=\"/plans/{plan}\"")), "a way back to the plan: {page}");
        assert!(page.contains(" autofocus"), "the password field takes the focus");
        let _ = std::fs::remove_dir_all(folder);
    });
}

/// ARCH-23: the owner's cookie replayed from another address gets a page
/// that says why with the way to log in, one journal line however often
/// it is tried, and the login form itself (never a loop); the owner's own
/// session goes on.
#[test]
fn a_session_cookie_from_another_address_is_told_to_log_in_again_and_journaled_once() {
    let (wick, folder) = wick("elsewhere");
    let shared = wick.clone();
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let (cookie, _) = owner(&shared);
        let stranger =
            |path: &str| get(path).peer_addr(SocketAddr::from(([10, 0, 0, 9], 40000))).insert_header(("cookie", cookie.as_str()));
        for _ in 0..3 {
            let answer = call_service(&app, stranger("/c/system").to_request()).await;
            assert_eq!(answer.status(), StatusCode::FORBIDDEN);
            let body = String::from_utf8_lossy(&read_body(answer).await).to_string();
            assert!(body.contains(crate::guard::ELSEWHERE_SAYS) && body.contains("href=\"/login?next=/c/system\""), "{body}");
        }
        let form = call_service(&app, stranger("/login").to_request()).await;
        assert_eq!(form.status(), StatusCode::OK, "the login form, not a redirect back");
        let lines = shared.journal.recent(100).into_iter().filter(|l| l.contains("was sent from 10.0.0.9")).count();
        assert_eq!(lines, 1, "{:?}", shared.journal.recent(100));
        let own = call_service(&app, get("/c/system").insert_header(("cookie", cookie.as_str())).to_request()).await;
        assert_eq!(own.status(), StatusCode::OK);
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// UX-36: glass is the visitor's choice in Control's Appearance: on or off,
/// kept in a cookie as the theme is; an unknown value is refused with a
/// word; off, the page says so on <html> and Appearance shows it chosen.
#[test]
fn glass_is_chosen_on_or_off_and_an_unknown_value_is_refused() {
    let (wick, folder) = wick("glass");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let choose = |value: &str| {
            post("/prefs")
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "application/x-www-form-urlencoded"))
                .set_payload(format!("glass={value}&back=/&csrf={csrf}"))
                .to_request()
        };
        let odd = call_service(&app, choose("frosted")).await;
        assert_eq!(odd.status(), StatusCode::BAD_REQUEST);
        let said =
            actix_web::body::to_bytes(odd.into_body()).await.map(|b| String::from_utf8_lossy(b.as_ref()).into_owned()).unwrap_or_default();
        assert!(said.contains("Glass is on or off, not frosted."), "{said}");
        let off = call_service(&app, choose("off")).await;
        assert_eq!(off.status(), StatusCode::SEE_OTHER);
        let set: Vec<String> = off.headers().get_all("set-cookie").filter_map(|v| v.to_str().ok()).map(str::to_string).collect();
        assert!(set.iter().any(|c| c.starts_with("wick_glass=off;")), "{set:?}");
        let page = call_service(
            &app,
            get("/control").insert_header(("cookie", format!("{cookie}; wick_glass=off; wick_layout=simple"))).to_request(),
        )
        .await;
        let html =
            actix_web::body::to_bytes(page.into_body()).await.map(|b| String::from_utf8_lossy(b.as_ref()).into_owned()).unwrap_or_default();
        assert!(html.contains(" data-glass=\"off\""), "the page is solid");
        assert!(html.contains("<input type=\"radio\" name=\"glass\" value=\"off\" checked>"), "and Appearance shows it chosen");
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// K-37, the jobs' side: a secret field whose help says "Leave empty to
/// keep" keeps the secret it has when it is sent empty beside another
/// change: "What changes" has no row for it (the server's own rows, as
/// `setting_changes` makes them, form and secrets both), the secret is still
/// in the settings, and its value is on no line the owner sees.
#[test]
fn a_secret_left_empty_keeps_the_one_it_has_and_shows_no_change() {
    type Typed = &'static [(&'static str, &'static str)];
    let enterprise: Typed =
        &[("security", "enterprise"), ("radius_server", "192.168.1.10"), ("radius_secret", "kept-K37-radius-secret-0123")];
    let hosting: Typed = &[("provider", "duckdns"), ("public_name", "myhome.duckdns.org"), ("token", "kept-K37-0123-4567-89ef-0123abcdef")];
    // (job, what makes the secret kept, the secret's field, another change).
    // The guest password and the PPPoE password are checked in their ways'
    // tests: the simulated board has no guest bridge and no PPPoE login.
    let cases: [(&str, Typed, &str, (&str, &str)); 4] = [
        ("wireless-network", &[("password", "kept-K37-home-pass")], "password", ("name", "wick-other")),
        ("wireless-network", enterprise, "radius_secret", ("radius_server", "192.168.1.11")),
        ("uplink", &[("wifi_password", "kept-K37-uplink-pass")], "wifi_password", ("check_internet", "on")),
        ("hosting", hosting, "token", ("public_name", "other.duckdns.org")),
    ];
    let typed = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    for (job, first, key, other) in cases {
        let (wick, folder) = wick(&format!("empty-keeps-{job}-{key}"));
        let mut life = wick.life.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let kept = first.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or_default();
        let made = life.propose(job, &typed(first), Actor::Owner, Duration::ZERO).unwrap_or_else(|why| panic!("{job}: {why}"));
        let problems = life.plan(&made).map(|p| format!("{:?}", p.proposal.problems())).unwrap_or_default();
        life.apply(&made, Actor::Owner, Duration::ZERO).unwrap_or_else(|why| panic!("{job} {key}: {why} {problems}"));
        // A change that needs no keep-or-undo is kept as it is applied.
        if let Err(why) = life.keep(Actor::Owner, Duration::ZERO) {
            assert!(why.contains("no change waiting"), "{job}: {why}");
        }
        let plan =
            life.propose(job, &typed(&[(key, ""), other]), Actor::Owner, Duration::ZERO).unwrap_or_else(|why| panic!("{job}: {why}"));
        let ready = life.plan(&plan).map(|p| p.proposal.problems().to_vec()).unwrap_or_default();
        assert!(ready.is_empty(), "{job} {key}: {ready:?}");
        let rows = life.setting_changes(&plan);
        let field = life.concept(job).and_then(|c| c.fields().into_iter().find(|f| f.key == key)).unwrap_or_else(|| panic!("{key}"));
        assert!(!rows.is_empty() && rows.iter().all(|r| r.label != field.label), "{job} {key}: {rows:?}");
        let proposed = life.plan(&plan).map(|p| p.proposal.settings().to_string()).unwrap_or_default();
        assert!(proposed.contains(kept), "{job} {key}: the secret is kept");
        let shown = format!("{rows:?} {:?}", life.plan_screen(&plan, Duration::ZERO).map(|page| page.labels().join("\n")));
        assert!(!shown.contains(kept), "{job} {key}: the kept secret is shown: {shown}");
        drop(life);
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// UI-5: an address that exists but takes another method answers 405 with
/// `Allow` (a page for a person, JSON under `/api/`), not a 404 that says
/// nothing is there; an address that is nowhere stays 404.
#[test]
fn a_wrong_method_at_a_real_address_is_405_with_allow() {
    let (wick, folder) = wick("wrong-method");
    let (cookie, csrf) = owner(&wick);
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let asked = |request: TestRequest| request.insert_header(("cookie", cookie.clone())).insert_header(("x-csrf", csrf.clone()));
        for (request, allow) in
            [(post("/live"), "GET"), (post("/api/live"), "GET"), (get("/keep"), "POST"), (get("/plans/p1/apply"), "POST")]
        {
            let request = asked(request).to_request();
            let (method, uri) = (request.method().clone(), request.uri().to_string());
            let answer = call_service(&app, request).await;
            assert_eq!(answer.status(), StatusCode::METHOD_NOT_ALLOWED, "{method} {uri}");
            assert_eq!(answer.headers().get("allow").and_then(|v| v.to_str().ok()), Some(allow));
            assert!(answer.headers().get("content-security-policy").is_some(), "hardened");
        }
        let nowhere = call_service(&app, asked(get("/no/such/place")).to_request()).await;
        assert_eq!(nowhere.status(), StatusCode::NOT_FOUND);
        assert!(nowhere.headers().get("allow").is_none());
    });
    let _ = std::fs::remove_dir_all(folder);
}

/// What `allowed_methods` says must be what the routes are: every
/// `.route("<path>", web::post()` in the files that register the pages'
/// posts is a path it names as taking POST, and every `web::get()` one a
/// path that takes GET.
#[test]
fn every_route_is_named_in_allowed_methods() {
    let files = [
        include_str!("pages.rs"),
        include_str!("account.rs"),
        include_str!("backups.rs"),
        include_str!("monitor.rs"),
        include_str!("new_end.rs"),
        include_str!("live.rs"),
        include_str!("views.rs"),
        include_str!("graphs.rs"),
    ];
    let mut seen = 0;
    for source in files {
        for part in source.split(".route(\"").skip(1) {
            let Some((path, rest)) = part.split_once('"') else { continue };
            let (path, takes) = (path.replace("{job}", "x").replace("{plan}", "p1"), rest.trim_start_matches([',', ' ']));
            let allow = crate::pages::allowed_methods(&path);
            if takes.starts_with("web::post()") {
                assert!(allow.contains("POST"), "{path} takes POST but allowed_methods says {allow}");
                seen += 1;
            } else if takes.starts_with("web::get()") && !path.starts_with("/test/") {
                assert!(allow.contains("GET"), "{path} takes GET but allowed_methods says {allow}");
                seen += 1;
            }
        }
    }
    assert!(seen > 30, "the scan found only {seen} routes");
}

/// UI-5: a wrong password is a 401 (and a refusal a log reader or a script
/// sees as one), logins that pause are a 429 with `Retry-After`; each draws
/// the form again with the reason, with every hardening header.
#[test]
fn a_wrong_password_is_401_and_a_paused_login_is_429_with_retry_after() {
    let (wick, folder) = wick("login-statuses");
    run(async move {
        let app = init_service(app(wick, REQUEST_LIMIT)).await;
        let mut statuses = Vec::new();
        for _ in 0..12 {
            let form = call_service(&app, get("/login").to_request()).await;
            assert_eq!(form.status(), StatusCode::OK, "the form itself");
            let cookie = form.headers().get("set-cookie").and_then(|v| v.to_str().ok()).unwrap_or_default();
            let cookie = cookie.split(';').next().unwrap_or_default().to_string();
            let page = String::from_utf8_lossy(&read_body(form).await).into_owned();
            let csrf = page.split("name=\"csrf\" value=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or_default().to_string();
            let tried = post("/login")
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "application/x-www-form-urlencoded"))
                .set_payload(format!("csrf={csrf}&password=guess+guess+guess+guess"))
                .to_request();
            let answer = call_service(&app, tried).await;
            assert!(answer.headers().get("content-security-policy").is_some(), "hardened");
            statuses.push((
                answer.status(),
                answer.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string),
                answer.headers().contains_key("www-authenticate"),
            ));
            let page = String::from_utf8_lossy(&read_body(answer).await).into_owned();
            assert!(page.contains("name=\"password\""), "the form is drawn again: {page}");
        }
        assert_eq!(statuses[0], (StatusCode::UNAUTHORIZED, None, true), "{statuses:?}");
        let paused = statuses.iter().find(|s| s.0 == StatusCode::TOO_MANY_REQUESTS).cloned();
        let paused = paused.unwrap_or_else(|| panic!("no pause after 12 wrong passwords: {statuses:?}"));
        assert!(
            paused.1.and_then(|s| s.parse::<u64>().ok()).is_some_and(|s| (1..=3600).contains(&s)),
            "Retry-After in seconds: {statuses:?}"
        );
    });
    let _ = std::fs::remove_dir_all(folder);
}
