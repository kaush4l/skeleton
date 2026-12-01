//! The web server's stability promise (A147), tested on the real server:
//! `main.rs`'s `web_server` with every limit, on a port of its own on
//! 127.0.0.1, against the simulated machine. Short runs (seconds), so
//! `scripts/check.sh` keeps the promise honest; the long runs (minutes, a
//! 30-minute soak) are made with `cargo run --release -p wickd --example
//! load` and their numbers are in docs/judging/swarm-web.md. They prove:
//!
//! - a page that panics is answered 500 with every hardening header, is
//!   journaled once without its message, and the connection, the worker and
//!   every other request go on; a panic while a body is sent ends only that
//!   connection;
//! - 1, 8 and 32 clients at once are all answered, none broken;
//! - slow clients that send a byte at a time are cut at the time to send a
//!   request, while a normal client keeps getting answers within a bound;
//! - an oversized body or head is refused, an address with too many
//!   connections has the rest closed as they open, and both are counted;
//! - an answer that takes too long is cut with 503 and the server goes on;
//! - a graceful stop lets an answer in flight finish within the stop wait;
//! - the unit restarts wickd after a crash and waits longer than the stop
//!   wait before it kills it.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use actix_web::dev::ServerHandle;
use actix_web::http::StatusCode;
use actix_web::test::{init_service, try_call_service, TestRequest};
use actix_web::web;

use crate::guard::{Peers, Slots};
use crate::handler_tests::{owner, wick as test_wick};
use crate::load::{self, Target};
use crate::steady::{self, Kind, Steady};
use crate::{web_server, WebLimits, Wick};

/// The Host the test wickd answers to (`handler_tests.rs`).
const HOST: &str = "127.0.0.1:8088";

/// A normal client's slowest answer (p99) while slow clients attack, in a
/// debug build on a laptop. The release build's numbers are far lower
/// (docs/judging/swarm-web.md); this bound only catches a server that
/// stops answering.
const NORMAL_CLIENT_P99_DURING_ATTACK: Duration = Duration::from_secs(1);

/// The test server's limits: the defaults, with a shorter time to send a
/// request's head (1 s) and stop wait (3 s), so the tests take seconds.
fn limits() -> WebLimits {
    WebLimits {
        request_limit: 64 * 1024,
        workers: 1,
        most_connections: 256,
        request_timeout: Duration::from_secs(1),
        disconnect_timeout: Duration::from_secs(1),
        keep_alive: Duration::from_secs(5),
        stop_wait: Duration::from_secs(3),
        blocking_threads: 8,
    }
}

/// A test wickd with this `Steady` (its limits and numbers).
fn wick_with(name: &str, steady: Steady) -> (web::Data<Wick>, PathBuf) {
    let (wick, folder) = test_wick(name);
    let mut wick = wick.into_inner();
    if let Some(own) = Arc::get_mut(&mut wick) {
        own.steady = Arc::new(steady);
    }
    (web::Data::from(wick), folder)
}

struct Running {
    handle: ServerHandle,
    address: SocketAddr,
    thread: std::thread::JoinHandle<()>,
}

/// The real web server, on its own thread and runtime, on 127.0.0.1 at a
/// port of its own; `per_address`: connections one address may hold.
fn start(wick: &web::Data<Wick>, limits: WebLimits, per_address: usize) -> Running {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
    let address = listener.local_addr().unwrap_or_else(|e| panic!("{e}"));
    let slots = Slots::new(per_address, Peers::new(Vec::new(), false));
    let (tell, told) = std::sync::mpsc::channel();
    let shared = wick.clone();
    let thread = std::thread::spawn(move || {
        actix_web::rt::System::new().block_on(async move {
            match web_server(shared, &limits, slots, vec![(address, listener)], None) {
                Ok(server) => {
                    let _ = tell.send(Some(server.handle()));
                    let _ = server.await;
                }
                Err(why) => {
                    eprintln!("{why}");
                    let _ = tell.send(None);
                }
            }
        });
    });
    let handle = told.recv().ok().flatten().unwrap_or_else(|| panic!("the web server did not start"));
    Running { handle, address, thread }
}

/// Stop gracefully; how long the stop took.
fn stop(running: Running) -> Duration {
    let began = Instant::now();
    actix_web::rt::System::new().block_on(running.handle.stop(true));
    let _ = running.thread.join();
    began.elapsed()
}

fn target(address: SocketAddr, wick: &Wick) -> Target {
    Target { address, host: HOST.into(), cookie: Some(owner(wick).0) }
}

/// Ask once on an open connection; the answer's status.
fn ask(stream: &mut TcpStream, target: &Target, path: &str) -> Option<u16> {
    stream.write_all(&load::get(target, path)).ok()?;
    load::read_answer(stream).map(|a| a.status)
}

fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap_or_else(|e| panic!("{e}"));
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    stream
}

#[test]
fn a_panic_is_answered_500_journaled_once_without_its_secret_and_the_server_goes_on() {
    steady::watch_panics(None);
    let (wick, folder) = test_wick("web-panic");
    // The very answer a browser gets: 500, plain words, every hardening
    // header (the in-process app, which the real server serves).
    let shared = wick.clone();
    actix_web::rt::System::new().block_on(async move {
        let app = init_service(crate::app(shared.clone(), 64 * 1024)).await;
        let (cookie, _) = owner(&shared);
        let asked = TestRequest::get()
            .uri("/test/panic")
            .peer_addr(SocketAddr::from(([127, 0, 0, 1], 50000)))
            .insert_header(("host", HOST))
            .insert_header(("cookie", cookie))
            .to_request();
        // The layer answers with an error; the server sends its response.
        let answer = match try_call_service(&app, asked).await {
            Ok(response) => panic!("a panicking page was answered {}", response.status()),
            Err(error) => error.error_response(),
        };
        assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
        for header in ["content-security-policy", "x-frame-options", "x-content-type-options", "cache-control"] {
            assert!(answer.headers().get(header).is_some(), "{header}");
        }
    });
    let running = start(&wick, limits(), 64);
    let target = target(running.address, &wick);
    let mut kept = connect(running.address);
    assert_eq!(ask(&mut kept, &target, "/test/panic?token=never-shown"), Some(500));
    assert_eq!(ask(&mut kept, &target, "/style.css"), Some(200), "the same connection goes on after a panic");
    assert_eq!(ask(&mut kept, &target, "/test/panic"), Some(500));
    assert_eq!(ask(&mut kept, &target, "/c/system"), Some(200), "pages still answer");
    // A panic after the answer's head was sent, while its body is: only
    // that connection ends (the runtime catches it); the worker answers on.
    let mut broken = connect(running.address);
    let half = ask(&mut broken, &target, "/test/panic-in-body");
    assert_ne!(half, Some(500), "nothing caught it in a handler: {half:?}");
    let mut buffer = [0u8; 64];
    assert!(matches!(broken.read(&mut buffer), Ok(0) | Err(_)), "that connection was closed");
    assert_eq!(ask(&mut connect(running.address), &target, "/login"), Some(303), "a new connection is answered: the worker is back");
    let journal = wick.journal.recent(200);
    let lines: Vec<&String> = journal.iter().filter(|l| l.contains("panicked at")).collect();
    assert_eq!(lines.len(), 1, "one place, journaled once a minute: {lines:?}");
    assert!(lines[0].contains("GET /test/panic (pages)") && lines[0].contains("steady.rs"), "{}", lines[0]);
    let all = journal.join("\n");
    assert!(!all.contains(steady::tests::SECRET) && !all.contains("never-shown"), "no message, no query: {all}");
    let (_, _, panics) = wick.steady.troubles();
    assert_eq!(panics, 3, "every panic in a page was counted (the in-process one and both on the server)");
    assert!(wick.steady.counts(Kind::Pages).2 >= 2, "and their 500s");
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn many_clients_slow_clients_and_oversized_requests_never_stop_the_answers() {
    let (wick, folder) = test_wick("web-load");
    let running = start(&wick, limits(), 64);
    let target = target(running.address, &wick);
    let paths: Vec<String> = ["/style.css", "/login", "/c/system", "/"].iter().map(|p| p.to_string()).collect();
    let memory = || load::rss_kib(std::process::id()).map_or_else(|| "-".into(), |k| format!("{k} KiB"));
    for clients in [1, 8, 32] {
        let report = load::hammer(&target, &paths, clients, Duration::from_millis(800));
        eprintln!("debug build, {} (the test process's RSS {})", report.line(), memory());
        assert_eq!(report.broken, 0, "{}", report.line());
        assert!(report.answered > 0 && report.statuses.keys().all(|s| *s < 400), "{}", report.line());
    }
    // Slow clients: 16 connections, each sending a byte every 50 ms, while
    // one normal client asks. Each slow one is cut at the time to send a
    // request (1 s here); the normal client is answered throughout.
    let attack = {
        let address = running.address;
        std::thread::spawn(move || load::trickle(address, HOST, 16, Duration::from_millis(50), Duration::from_millis(2500)))
    };
    std::thread::sleep(Duration::from_millis(300));
    let normal = load::hammer(&target, &paths, 1, Duration::from_millis(1500));
    let found = attack.join().unwrap_or_default();
    eprintln!("during 16 slow clients: {}; slow clients {found:?}", normal.line());
    assert_eq!(normal.broken, 0, "{}", normal.line());
    assert!(normal.times.p99.is_some_and(|p99| Duration::from_micros(p99) < NORMAL_CLIENT_P99_DURING_ATTACK), "{}", normal.line());
    assert!(found.closed_by_server > 0, "the server cut the slow clients: {found:?}");
    assert!(found.longest_held < limits().request_timeout + Duration::from_millis(1500), "{found:?}");
    // Too big: a body, too many header lines, one header too long.
    let body = vec![b'a'; 128 * 1024];
    let mut post = format!(
        "POST /login HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    post.extend_from_slice(&body);
    assert_eq!(load::send_raw(running.address, &post), Some(413));
    let many: String = (0..60).map(|n| format!("X-Line-{n}: x\r\n")).collect();
    assert_eq!(load::send_raw(running.address, format!("GET /login HTTP/1.1\r\nHost: {HOST}\r\n{many}\r\n").as_bytes()), Some(431));
    let long = "b".repeat(20 * 1024);
    assert_eq!(
        load::send_raw(running.address, format!("GET /login HTTP/1.1\r\nHost: {HOST}\r\nX-Long: {long}\r\n\r\n").as_bytes()),
        Some(431)
    );
    let too_many: String = (0..120).map(|n| format!("X-Line-{n}: x\r\n")).collect();
    assert_eq!(load::send_raw(running.address, format!("GET /login HTTP/1.1\r\nHost: {HOST}\r\n{too_many}\r\n").as_bytes()), Some(431));
    assert_eq!(ask(&mut connect(running.address), &target, "/style.css"), Some(200), "and the server still answers");
    assert_eq!(ask(&mut connect(running.address), &target, "/api/wickd"), Some(200), "its own numbers, as metrics");
    assert!(wick.steady.counts(Kind::Login).1 >= 3, "the refusals were counted: {:?}", wick.steady.counts(Kind::Login));
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn an_address_with_too_many_connections_has_the_rest_closed_and_counted() {
    let (wick, folder) = test_wick("web-slots");
    let running = start(&wick, limits(), 2);
    let target = target(running.address, &wick);
    let mut first = connect(running.address);
    let mut second = connect(running.address);
    assert_eq!(ask(&mut first, &target, "/style.css"), Some(200));
    assert_eq!(ask(&mut second, &target, "/style.css"), Some(200));
    let mut third = connect(running.address);
    assert_eq!(ask(&mut third, &target, "/style.css"), None, "a third connection from one address is closed as it opens");
    assert_eq!(wick.steady.troubles().0, 1);
    drop((first, second));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(ask(&mut connect(running.address), &target, "/style.css"), Some(200), "a slot given back is used again");
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn an_answer_that_takes_too_long_is_cut_with_503_and_the_server_goes_on() {
    let mut steady = Steady::new(&wick_core::Tuning::default());
    steady.answer_time = Duration::from_millis(300);
    let (wick, folder) = wick_with("web-cut", steady);
    let running = start(&wick, limits(), 64);
    let target = target(running.address, &wick);
    let mut kept = connect(running.address);
    let began = Instant::now();
    assert_eq!(ask(&mut kept, &target, "/test/slow?ms=3000"), Some(503));
    assert!(began.elapsed() < Duration::from_secs(2), "cut at the limit, not after the work: {:?}", began.elapsed());
    assert_eq!(ask(&mut kept, &target, "/test/slow?ms=10"), Some(200), "the same connection goes on");
    assert_eq!(wick.steady.troubles().1, 1);
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_graceful_stop_lets_an_answer_in_flight_finish_within_the_stop_wait() {
    let (wick, folder) = test_wick("web-stop");
    let running = start(&wick, limits(), 64);
    let target = target(running.address, &wick);
    let address = running.address;
    let in_flight = std::thread::spawn(move || ask(&mut connect(address), &target, "/test/slow?ms=1000"));
    std::thread::sleep(Duration::from_millis(300));
    let took = stop(running);
    assert_eq!(in_flight.join().ok().flatten(), Some(200), "the answer in flight finished");
    assert!(took < limits().stop_wait + Duration::from_secs(1), "the stop took {took:?}");
    assert!(TcpStream::connect_timeout(&address, Duration::from_millis(500)).is_err(), "no new connection after the stop");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_unit_restarts_wickd_after_a_crash_and_waits_longer_than_the_stop_wait() {
    let unit = include_str!("../systemd/wickd.service");
    let value = |key: &str| unit.lines().find_map(|l| l.strip_prefix(key).map(str::trim));
    assert_eq!(value("Restart="), Some("on-failure"), "a crash (a signal, an abort, the out-of-memory killer) starts it again");
    let restart_after: u64 = value("RestartSec=").and_then(|v| v.parse().ok()).unwrap_or(u64::MAX);
    assert!(restart_after <= 10, "soon after: {restart_after} s");
    let stop_timeout: i64 = value("TimeoutStopSec=").and_then(|v| v.parse().ok()).unwrap_or(0);
    assert!(stop_timeout > crate::config::STOP_WAIT.max, "systemd waits longer than the longest stop wait before it kills wickd");
}
