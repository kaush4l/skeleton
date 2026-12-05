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
use crate::wick::Wick;
use crate::{web_server, WebLimits};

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
    load::read_answer(&mut std::io::BufReader::new(&*stream)).map(|a| a.status)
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

/// BB-1, RUN-3: clients that ask for answers and never read them. Each
/// holds its connection only until its answer has waited `answer_send` to
/// be taken; then the connection is closed and counted, so a crowd of them
/// filling `most_connections` cannot keep a new client from being answered.
#[test]
fn a_client_that_never_reads_its_answers_is_closed_at_the_send_limit_and_others_are_answered() {
    let mut steady = Steady::new(&wick_core::Tuning::default());
    steady.answer_send = Duration::from_secs(1);
    let (wick, folder) = wick_with("web-unread", steady);
    let crowd = 8;
    let running = start(&wick, WebLimits { most_connections: crowd, ..limits() }, 64);
    let target = target(running.address, &wick);
    // Each asks for 64 answers of 256 KiB at once (16 MiB, more than the
    // kernel's buffers on both sides hold) and reads nothing.
    let mut never_reading = load::never_read(&target, "/test/big?kib=256", crowd, 64);
    assert_eq!(never_reading.len(), crowd);
    std::thread::sleep(Duration::from_millis(500));
    // Every connection is taken: a new client waits in the kernel's queue
    // until the send limit frees one.
    let began = Instant::now();
    let mut late = connect(running.address);
    assert_eq!(ask(&mut late, &target, "/login"), Some(303), "a new client is answered");
    let waited = began.elapsed();
    assert!(waited < Duration::from_secs(1) + Duration::from_secs(1), "within the send limit and a second: {waited:?}");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(wick.steady.not_taken(), u64::try_from(crowd).unwrap_or(0), "each never-reading connection was closed and counted");
    let metrics = wick.steady.metrics();
    assert!(metrics.iter().any(|m| m.id == "answers_not_taken"), "and the count is a metric");
    assert_eq!(load::closed_by_server(&mut never_reading), crowd, "their clients see the end");
    drop(never_reading);
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// RUN-6: a request that waits for a busy worker waits before this layer
/// sees it, so its answer time cannot show the wait; the worker's own
/// lateness, sampled, does, and is a metric beside the answer times.
#[test]
fn the_wait_for_a_busy_worker_is_measured_and_shown() {
    let mut steady = Steady::new(&wick_core::Tuning::default());
    steady.wait_every = Duration::from_millis(20);
    let (wick, folder) = wick_with("web-wait", steady);
    let running = start(&wick, limits(), 64);
    let target = target(running.address, &wick);
    std::thread::sleep(Duration::from_millis(200));
    assert!(wick.steady.waits().highest.is_some_and(|us| us < 50_000), "an idle worker is on time: {:?}", wick.steady.waits());
    assert_eq!(ask(&mut connect(running.address), &target, "/test/busy?ms=300"), Some(200));
    std::thread::sleep(Duration::from_millis(100));
    assert!(wick.steady.waits().highest.is_some_and(|us| us >= 250_000), "a worker held 300 ms was late: {:?}", wick.steady.waits());
    let metrics = wick.steady.metrics();
    assert!(metrics.iter().any(|m| m.id == "answer_wait_p99"), "the wait is a metric");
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

/// One answer's status and head (lower case) and body length, from a raw
/// request on a new connection.
fn exchange(address: SocketAddr, request: &str) -> (u16, String, usize) {
    let mut stream = connect(address);
    assert!(stream.write_all(request.as_bytes()).is_ok());
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    let status = head.split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let length = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    (status, head, length)
}

/// One answer's body, read by its Content-Length.
fn body_of(address: SocketAddr, request: &str) -> Vec<u8> {
    let mut stream = connect(address);
    assert!(stream.write_all(request.as_bytes()).is_ok());
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    let length = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    let mut body = vec![0u8; length];
    assert!(stream.read_exact(&mut body).is_ok());
    body
}

#[test]
fn static_files_are_cached_by_their_version_gzipped_and_pages_never_cached() {
    let (wick, folder) = test_wick("web-cache");
    let running = start(&wick, limits(), 64);
    let (cookie, _) = owner(&wick);
    let version = crate::assets::asset_version();
    let get = |path: &str, extra: &str| format!("GET {path} HTTP/1.1\r\nHost: {HOST}\r\nCookie: {cookie}\r\n{extra}\r\n");
    let (status, head, length) = exchange(running.address, &get(&format!("/style.css?v={version}"), ""));
    assert_eq!(status, 200);
    assert!(
        head.contains("cache-control: public, max-age=31536000, immutable") && head.contains(&format!("etag: \"{version}\"")),
        "{head}"
    );
    assert!(length > 1000, "the stylesheet itself");
    let (status, head, _) = exchange(running.address, &get("/style.css", ""));
    assert!(
        status == 200 && head.contains("cache-control: no-cache") && head.contains("etag:"),
        "unversioned: ask again each time: {head}"
    );
    let (status, head, _) = exchange(running.address, &get("/keep.js?v=an-old-one", ""));
    assert!(status == 200 && head.contains("cache-control: no-cache"), "an old version is never kept: {head}");
    let (status, head, length) = exchange(running.address, &get("/style.css", &format!("If-None-Match: \"{version}\"\r\n")));
    assert_eq!((status, length), (304, 0), "the browser holds it: no body");
    assert!(head.contains("content-security-policy") && head.contains("x-content-type-options"), "hardened as every answer: {head}");
    // Gzipped for a browser that accepts it, the same bytes once unpacked.
    let plain = body_of(running.address, &get("/style.css", ""));
    let zipped = body_of(running.address, &get(&format!("/style.css?v={version}"), "Accept-Encoding: br, gzip;q=0.9\r\n"));
    assert!(zipped.len() * 3 < plain.len(), "{} gzipped bytes for {} plain", zipped.len(), plain.len());
    assert_eq!(zipped.get(..3), Some(&[0x1f, 0x8b, 8][..]), "the gzip header");
    let unpacked = zipped.get(10..zipped.len().saturating_sub(8)).and_then(|d| miniz_oxide::inflate::decompress_to_vec(d).ok());
    assert_eq!(unpacked.as_deref(), Some(&plain[..]));
    let (_, head, _) = exchange(running.address, &get("/style.css", "Accept-Encoding: gzip;q=0\r\n"));
    assert!(!head.contains("content-encoding"), "q=0 means not gzip: {head}");
    let (_, head, _) = exchange(running.address, &get("/style.css", "Accept-Encoding: gzip\r\n"));
    assert!(head.contains("content-encoding: gzip") && head.contains("vary: accept-encoding") && head.contains("-gz\""), "{head}");
    let mut page = connect(running.address);
    assert!(page.write_all(get("/c/system", "").as_bytes()).is_ok());
    let mut text = Vec::new();
    let mut byte = [0u8; 1];
    while !text.ends_with(b"</html>") && page.read(&mut byte).is_ok_and(|n| n == 1) {
        text.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&text).to_ascii_lowercase();
    assert!(text.contains("cache-control: no-store"), "a page is never kept");
    assert!(text.contains(&format!("href=\"/style.css?v={version}\"")), "pages link the versioned stylesheet");
    let status = body_of(running.address, &get("/", "Connection: close\r\n"));
    let status = String::from_utf8_lossy(&status).to_ascii_lowercase();
    assert!(status.contains("how fast wickd answers"), "the status page shows wickd's own answer times");
    assert!(
        status.contains("section-picture-wickd-answers\"></span><figure class=\"history\"><svg"),
        "drawn with the monitor's picture of a history"
    );
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// BB-4: RFC 9110 9.1, a server supports GET and HEAD. Every page, file
/// and API path answers HEAD with GET's status and headers, and no body.
#[test]
fn every_get_path_answers_head_with_its_status_and_headers_and_no_body() {
    let (wick, folder) = test_wick("web-head");
    let running = start(&wick, limits(), 64);
    let (cookie, _) = owner(&wick);
    let ask = |method: &str, path: &str| {
        exchange(running.address, &format!("{method} {path} HTTP/1.1\r\nHost: {HOST}\r\nCookie: {cookie}\r\nConnection: close\r\n\r\n"))
    };
    let skin = crate::look::SKINS[0].href();
    for path in ["/", "/login", "/style.css", "/keep.js", skin.as_str(), "/api/jobs", "/api/wickd", "/c/system", "/graphs", "/nowhere"] {
        let (got, got_head, got_length) = ask("GET", path);
        let (head_status, head_head, _) = ask("HEAD", path);
        assert_eq!(head_status, got, "{path}: HEAD answers as GET does");
        assert_ne!(head_status, 405, "{path}");
        let header = |head: &str, name: &str| head.lines().find(|l| l.starts_with(name)).map(str::to_string);
        for name in ["content-type:", "cache-control:", "content-security-policy:"] {
            assert_eq!(header(&head_head, name), header(&got_head, name), "{path}: {name}");
        }
        // Pages are drawn afresh each time; a file's length is the same.
        if got == 200 && (path.ends_with(".css") || path.ends_with(".js")) {
            assert_eq!(header(&head_head, "content-length:"), Some(format!("content-length: {got_length}")), "{path}: GET's length");
        }
    }
    // The body is not sent: the next bytes on the connection are nothing.
    let mut stream = connect(running.address);
    assert!(stream.write_all(format!("HEAD /style.css HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\n\r\n").as_bytes()).is_ok());
    let mut all = Vec::new();
    let _ = stream.read_to_end(&mut all);
    assert!(all.ends_with(b"\r\n\r\n"), "a head and nothing after it: {} bytes", all.len());
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// BB-5, BB-6: an address too long is 414 (a header too long stays 431);
/// a GET that asks to upgrade the connection (wickd serves no WebSocket) is
/// answered at once instead of waiting for a body that is not coming.
#[test]
fn a_long_address_is_414_and_an_upgrade_is_ignored_at_once() {
    let (wick, folder) = test_wick("web-heads");
    let running = start(&wick, limits(), 64);
    let long = "a".repeat(20_000);
    let (status, _, _) = exchange(running.address, &format!("GET /style.css?v={long} HTTP/1.1\r\nHost: {HOST}\r\n\r\n"));
    assert_eq!(status, 414, "an address over header_limit_kib");
    let (status, _, _) = exchange(running.address, &format!("GET /style.css HTTP/1.1\r\nHost: {HOST}\r\nX-Long: {long}\r\n\r\n"));
    assert_eq!(status, 431, "a header over it");
    let began = Instant::now();
    let (status, _, _) = exchange(
        running.address,
        &format!("GET /login HTTP/1.1\r\nHost: {HOST}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"),
    );
    assert_eq!(status, 200, "answered as a GET");
    assert!(began.elapsed() < Duration::from_millis(1000), "at once, not after body_timeout_seconds: {:?}", began.elapsed());
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// A real browser's form post to wickd's own page passes, and one whose
/// Origin is `null` stays refused, through the whole server (the guard's
/// own tests check the rule; the headless browser cannot post).
#[test]
fn a_form_post_from_our_own_page_passes_and_origin_null_stays_refused() {
    let (wick, folder) = test_wick("web-form");
    let running = start(&wick, limits(), 64);
    let (cookie, csrf) = owner(&wick);
    let body = format!("theme=dark&csrf={csrf}");
    let post = |origin: &str| {
        format!(
            "POST /prefs HTTP/1.1\r\nHost: {HOST}\r\nCookie: {cookie}\r\nOrigin: {origin}\r\nSec-Fetch-Site: same-origin\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
    };
    assert_eq!(exchange(running.address, &post(&format!("http://{HOST}"))).0, 303, "our own origin");
    assert_eq!(exchange(running.address, &post("null")).0, 403, "Origin: null stays refused");
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// What the web layer itself answers at `slow` (a route that takes `?ms=`)
/// and `panics`: the five refusals it makes before or around a page (413,
/// 414, 431, 503, 500), each with its status, Content-Type and body. `/mcp`
/// has no slow or panicking route, so there only the three refused at the
/// head are asked; `steady.rs`'s own test shapes the other two (BB-L4, A174).
fn web_layers_own_refusals(name: &str, slow: &str, panics: Option<&str>) -> Vec<(u16, String, String)> {
    steady::watch_panics(None);
    let mut layer = Steady::new(&wick_core::Tuning::default());
    layer.answer_time = Duration::from_millis(200);
    let (wick, folder) = wick_with(name, layer);
    let (cookie, _) = owner(&wick);
    let long = "a".repeat(20_000);
    let mut asks = vec![
        TestRequest::post().uri(slow).insert_header(("content-length", "999999999")),
        TestRequest::get().uri(&format!("{slow}?v={long}")),
        TestRequest::get().uri(slow).insert_header(("x-long", long.as_str())),
    ];
    if let Some(panics) = panics {
        asks.push(TestRequest::get().uri(&format!("{slow}?ms=3000")));
        asks.push(TestRequest::get().uri(panics));
    }
    let answers = actix_web::rt::System::new().block_on(async move {
        let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
        let mut answers = Vec::new();
        for ask in asks {
            let asked = ask
                .peer_addr(SocketAddr::from(([127, 0, 0, 1], 50000)))
                .insert_header(("host", HOST))
                .insert_header(("cookie", cookie.as_str()))
                .to_request();
            let answer = match try_call_service(&app, asked).await {
                Ok(response) => response.into_parts().1.map_into_boxed_body(),
                Err(error) => error.error_response(),
            };
            let status = answer.status().as_u16();
            let shape = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            assert!(answer.headers().get("x-content-type-options").is_some(), "{status} at {slow} is hardened");
            if status == 503 {
                assert!(answer.headers().get("retry-after").is_some(), "503 says when to try again");
            }
            let body = actix_web::body::to_bytes(answer.into_body()).await.map(|b| String::from_utf8_lossy(b.as_ref()).into_owned());
            let body = body.unwrap_or_default();
            answers.push((status, shape, body));
        }
        answers
    });
    let _ = std::fs::remove_dir_all(folder);
    answers
}

#[test]
fn the_web_layers_own_refusals_are_a_page_for_a_person() {
    let answers = web_layers_own_refusals("web-refusals-person", "/test/slow", Some("/test/panic"));
    let statuses: Vec<u16> = answers.iter().map(|(s, _, _)| *s).collect();
    assert_eq!(statuses, [413, 414, 431, 503, 500]);
    for (status, shape, body) in answers {
        assert!(shape.starts_with("text/html"), "{status}: {shape}");
        assert!(body.contains("<h1>") && body.contains("wickd") && body.contains("href=\"/\""), "{status}: {body}");
    }
}

#[test]
fn the_web_layers_own_refusals_are_json_under_api() {
    let answers = web_layers_own_refusals("web-refusals-api", "/api/test/slow", Some("/api/test/panic"));
    let statuses: Vec<u16> = answers.iter().map(|(s, _, _)| *s).collect();
    assert_eq!(statuses, [413, 414, 431, 503, 500]);
    for (status, shape, body) in answers {
        assert_eq!(shape, "application/json", "{status}");
        let said: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        assert!(said["error"].as_str().is_some_and(|e| e.contains("wickd")), "{status}: {body}");
    }
}

#[test]
fn the_web_layers_own_refusals_are_json_rpc_at_mcp() {
    let answers = web_layers_own_refusals("web-refusals-mcp", "/mcp", None);
    let statuses: Vec<u16> = answers.iter().map(|(s, _, _)| *s).collect();
    assert_eq!(statuses, [413, 414, 431]);
    for (status, shape, body) in answers {
        assert_eq!(shape, "application/json", "{status}");
        let said: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        assert_eq!(said["jsonrpc"], "2.0", "{status}: {body}");
        assert!(said["error"]["message"].as_str().is_some_and(|m| m.contains("wickd")), "{status}: {body}");
    }
}

/// BB-13: a request whose chunked body never ends is answered (408, or
/// 401 at once), and then its connection is closed within
/// `disconnect_timeout_seconds`, so a few one-line requests cannot keep
/// every place: with `most_connections` full of them, another client is
/// answered. (The test server listens on 127.0.0.1 only, so the other
/// client comes from the same address; `connections_per_address` is set
/// high so only `most_connections` counts.)
#[test]
fn a_request_whose_chunked_body_never_ends_has_its_connection_closed_after_its_answer() {
    let (wick, folder) = test_wick("web-chunked");
    let mut tight = limits();
    tight.most_connections = 8;
    tight.request_timeout = Duration::from_secs(5);
    let running = start(&wick, tight, 64);
    let head = |path: &str| format!("POST {path} HTTP/1.1\r\nHost: {HOST}\r\nTransfer-Encoding: chunked\r\n\r\nfffffff\r\n");
    let began = Instant::now();
    let unfinished: Vec<TcpStream> = (0..8)
        .map(|n| {
            let mut stream = connect(running.address);
            let path = if n % 2 == 0 { "/login" } else { "/mcp" };
            assert!(stream.write_all(head(path).as_bytes()).is_ok());
            stream
        })
        .collect();
    for mut stream in unfinished {
        let mut answer = Vec::new();
        let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
        let ended = stream.read_to_end(&mut answer).is_ok();
        let text = String::from_utf8_lossy(&answer);
        assert!(text.starts_with("HTTP/1.1 4"), "answered first: {text}");
        assert!(ended, "then closed, not kept: {text}");
    }
    assert!(began.elapsed() < Duration::from_secs(12), "each within the body time and the disconnect time: {:?}", began.elapsed());
    let target = target(running.address, &wick);
    assert_eq!(ask(&mut connect(running.address), &target, "/login"), Some(303), "another client is answered");
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// BB-15: the refusals the black-box department still found in plain
/// text, an empty body or 200 each come in the asker's shape (A174): a
/// page for a person, JSON-RPC at `/mcp`; none is empty, none is 200.
#[test]
fn the_last_plain_refusals_have_the_askers_shape() {
    let (wick, folder) = test_wick("web-last-plain");
    let (cookie, csrf) = owner(&wick);
    let big = "a".repeat(70 * 1024);
    let file = "a".repeat(1_048_577);
    let import = format!(
        "--b\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\n{csrf}\r\n--b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"nvrambak.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n{file}\r\n--b--\r\n"
    );
    let asks = vec![
        ("a page form over the limit", TestRequest::post().uri("/c/system").set_payload(big.clone()), "text/html"),
        ("an agent's call over the limit", TestRequest::post().uri("/mcp").set_payload(big), "application/json"),
        ("a form from another site", TestRequest::post().uri("/prefs").insert_header(("origin", "http://evil.example")), "text/html"),
        ("a backup that is not there", TestRequest::get().uri("/backups/nope"), "text/html"),
        (
            "a backup sent as a plain form",
            TestRequest::post()
                .uri("/backups")
                .insert_header(("content-type", "application/x-www-form-urlencoded"))
                .set_payload(format!("csrf={csrf}")),
            "text/html",
        ),
        (
            "a DD-WRT file one byte too large",
            TestRequest::post()
                .uri("/import/dd-wrt")
                .insert_header(("content-type", "multipart/form-data; boundary=b"))
                .set_payload(import),
            "text/html",
        ),
    ];
    let answers = actix_web::rt::System::new().block_on(async move {
        let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
        let mut answers = Vec::new();
        for (what, ask, wanted) in asks {
            let asked = ask
                .peer_addr(SocketAddr::from(([127, 0, 0, 1], 50000)))
                .insert_header(("host", HOST))
                .insert_header(("cookie", cookie.as_str()))
                .to_request();
            let answer = match try_call_service(&app, asked).await {
                Ok(response) => response.into_parts().1.map_into_boxed_body(),
                Err(error) => error.error_response(),
            };
            let status = answer.status().as_u16();
            let shape = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            let body = actix_web::body::to_bytes(answer.into_body()).await.map(|b| b.len()).unwrap_or(0);
            answers.push((what, wanted, status, shape, body));
        }
        answers
    });
    let wrong: Vec<String> = answers
        .iter()
        .filter(|(_, wanted, status, shape, body)| !shape.starts_with(*wanted) || *status < 400 || *body == 0)
        .map(|(what, wanted, status, shape, body)| format!("{what}: {status} {shape} ({body} bytes), wanted {wanted}"))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(folder);
}

/// BB-15 (6): a DD-WRT import over its limit is told the importer's limit
/// (1 MiB of settings), not `request_limit_kib`, which does not apply to it:
/// when its length says so at once, and when a chunked body runs over.
#[test]
fn an_import_over_its_limit_is_told_the_imports_limit() {
    let (wick, folder) = test_wick("web-import-limit");
    let running = start(&wick, limits(), 64);
    let (cookie, _) = owner(&wick);
    let head = format!("POST /import/dd-wrt HTTP/1.1\r\nHost: {HOST}\r\nCookie: {cookie}\r\nOrigin: http://{HOST}\r\nContent-Type: multipart/form-data; boundary=b\r\n");
    let said = body_of(running.address, &format!("{head}Content-Length: 5242880\r\n\r\n"));
    let said = String::from_utf8_lossy(&said).into_owned();
    assert!(said.contains("1 MiB") && !said.contains("request_limit_kib"), "{said}");
    let mut stream = connect(running.address);
    assert!(stream.write_all(format!("{head}Transfer-Encoding: chunked\r\n\r\n").as_bytes()).is_ok());
    let chunk = "a".repeat(64 * 1024);
    for _ in 0..40 {
        if stream.write_all(format!("{:x}\r\n{chunk}\r\n", chunk.len()).as_bytes()).is_err() {
            break;
        }
    }
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer).into_owned();
    assert!(answer.starts_with("HTTP/1.1 413") && answer.contains("1 MiB"), "{answer}");
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// UX-24: the pages without the frame put their title on the air, above
/// the card, as the live graphs do; not inside the card.
#[cfg(feature = "ddwrt-import")]
#[test]
fn the_backup_upload_and_the_dd_wrt_import_put_their_title_above_the_card() {
    let (wick, folder) = test_wick("web-titles");
    let (cookie, _) = owner(&wick);
    let pages = actix_web::rt::System::new().block_on(async move {
        let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
        let mut pages = Vec::new();
        for path in ["/backups", "/import/dd-wrt"] {
            let asked = TestRequest::get()
                .uri(path)
                .peer_addr(SocketAddr::from(([127, 0, 0, 1], 50000)))
                .insert_header(("host", HOST))
                .insert_header(("cookie", cookie.as_str()))
                .to_request();
            let body = match try_call_service(&app, asked).await {
                Ok(response) => {
                    actix_web::body::to_bytes(response.into_body()).await.map(|b| String::from_utf8_lossy(b.as_ref()).into_owned())
                }
                Err(_) => Ok(String::new()),
            };
            pages.push((path, body.unwrap_or_default()));
        }
        pages
    });
    for (path, page) in pages {
        assert!(page.contains("<main id=\"main\"><div class=\"column\"><h1>"), "{path}: {page}");
        assert!(!page.contains("<section class=\"card\"><h1>"), "{path}");
    }
    let _ = std::fs::remove_dir_all(folder);
}

/// K-37: an unknown layout or theme sent to the picker is refused with a
/// word naming the ones there are, not ignored; an empty one keeps what
/// was chosen.
#[test]
fn an_unknown_layout_or_theme_is_refused_with_a_word() {
    let (wick, folder) = test_wick("web-prefs");
    let (cookie, csrf) = owner(&wick);
    let answers = actix_web::rt::System::new().block_on(async move {
        let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
        let mut answers = Vec::new();
        for form in [format!("layout=bogus&csrf={csrf}"), format!("theme=neon&csrf={csrf}"), format!("theme=dark&layout=&csrf={csrf}")] {
            let asked = TestRequest::post()
                .uri("/prefs")
                .peer_addr(SocketAddr::from(([127, 0, 0, 1], 50000)))
                .insert_header(("host", HOST))
                .insert_header(("origin", format!("http://{HOST}")))
                .insert_header(("cookie", cookie.as_str()))
                .insert_header(("content-type", "application/x-www-form-urlencoded"))
                .set_payload(form)
                .to_request();
            let (status, body) = match try_call_service(&app, asked).await {
                Ok(response) => {
                    let status = response.status().as_u16();
                    (
                        status,
                        actix_web::body::to_bytes(response.into_body())
                            .await
                            .map(|b| String::from_utf8_lossy(b.as_ref()).into_owned())
                            .unwrap_or_default(),
                    )
                }
                Err(error) => (error.as_response_error().status_code().as_u16(), String::new()),
            };
            answers.push((status, body));
        }
        answers
    });
    assert_eq!(answers[0].0, 400, "{}", answers[0].1);
    assert!(answers[0].1.contains("bogus") && answers[0].1.contains("tabs"), "names what there is: {}", answers[0].1);
    assert_eq!(answers[1].0, 400);
    assert!(answers[1].1.contains("auto, light or dark"), "{}", answers[1].1);
    assert_eq!(answers[2].0, 303, "an empty layout keeps the one chosen");
    let _ = std::fs::remove_dir_all(folder);
}

/// RUN-12: while clients that never read hold nearly every place, an
/// answer they leave untaken is cut at the shorter limit, not the send
/// limit, so a reading client is answered while their answers are still
/// within `answer_send_seconds`: what it waits is counted in cuts, not in
/// the send limit's 30 s.
#[test]
fn a_reading_client_is_answered_while_clients_that_never_read_hold_nearly_every_place() {
    let mut steady = Steady::new(&wick_core::Tuning::default());
    steady.answer_send = Duration::from_secs(60);
    steady.answer_send_crowded = Duration::from_secs(1);
    let crowd = 8;
    steady.crowded_at = crowd - 2;
    let (wick, folder) = wick_with("web-crowded", steady);
    let running = start(&wick, WebLimits { most_connections: crowd, ..limits() }, 64);
    let target = target(running.address, &wick);
    let mut never_reading = load::never_read(&target, "/test/big?kib=256", crowd, 64);
    assert_eq!(never_reading.len(), crowd);
    std::thread::sleep(Duration::from_millis(300));
    let mut reading = connect(running.address);
    let _ = reading.set_read_timeout(Some(Duration::from_secs(20)));
    assert_eq!(ask(&mut reading, &target, "/login"), Some(303), "the reading client is answered");
    let cut = wick.steady.not_taken();
    assert!(cut >= 1, "by cutting never-taken answers, not by waiting for them");
    assert!(cut <= u64::try_from(crowd).unwrap_or(0));
    drop(never_reading.drain(..));
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// RUN-12 and RUN-16: while answers not taken hold more than
/// `answers_held_most_mib`, the stalled ones are cut when a page is asked
/// for, and the page is made: the bytes held come back under the limit,
/// and no reading client is refused.
#[test]
fn while_answers_not_taken_hold_too_much_the_stalled_ones_are_let_go() {
    let mut steady = Steady::new(&wick_core::Tuning::default());
    steady.held_most = 1024 * 1024;
    let (wick, folder) = wick_with("web-held", steady);
    let running = start(&wick, limits(), 64);
    let target = target(running.address, &wick);
    let never_reading = load::never_read(&target, "/test/big?kib=4096", 8, 2);
    let patient = Duration::from_secs(30);
    let over = || wick.steady.held_bytes() > 1024 * 1024;
    assert!(wait_until(patient, over), "the never-taken answers are counted: {}", wick.steady.held_bytes());
    // Every answer let through before the limit was passed has been counted.
    let held = settled(|| wick.steady.held_bytes(), patient);
    let mut asking = connect(running.address);
    // Stalled: no piece of theirs has gone for longer than a reading
    // client ever waits between pieces.
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(ask(&mut asking, &target, "/c/system"), Some(200), "the page is made");
    let under = || wick.steady.held_bytes() <= 1024 * 1024;
    assert!(wait_until(patient, under), "the stalled answers are let go: {}", wick.steady.held_bytes());
    assert!(held <= 2 * 1024 * 1024 || wick.steady.not_taken() >= 1, "by cutting them: {held}");
    drop(never_reading);
    let let_go = || wick.steady.held_bytes() == 0;
    assert!(wait_until(patient, let_go), "a closed connection's answer is let go: {}", wick.steady.held_bytes());
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// Wait, for at most `most`, until `holds` says yes. A test waits for the
/// thing itself, never for a length of time: the gate runs beside other
/// builds, and half a second was once too short for a megabyte to be
/// counted.
fn wait_until(most: Duration, holds: impl Fn() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed() < most {
        if holds() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    holds()
}

/// A count once it has stopped changing (four looks 50 ms apart that
/// agree), or its last look when `most` runs out.
fn settled(count: impl Fn() -> usize, most: Duration) -> usize {
    let began = Instant::now();
    let (mut last, mut same) = (count(), 0);
    while same < 4 && began.elapsed() < most {
        std::thread::sleep(Duration::from_millis(50));
        let now = count();
        same = if now == last { same + 1 } else { 0 };
        last = now;
    }
    last
}

/// UI-27: the DD-WRT import's text box lets the browser keep what was
/// pasted, so Back after reading the plans shows it again (with the page's
/// `private, no-cache`, UI-12).
#[cfg(feature = "ddwrt-import")]
#[test]
fn the_dd_wrt_import_box_keeps_its_text_for_back() {
    let (wick, folder) = test_wick("web-import-back");
    let (cookie, _) = owner(&wick);
    let page = actix_web::rt::System::new().block_on(async move {
        let app = init_service(crate::app(wick.clone(), 64 * 1024)).await;
        let asked = TestRequest::get()
            .uri("/import/dd-wrt")
            .peer_addr(SocketAddr::from(([127, 0, 0, 1], 50000)))
            .insert_header(("host", HOST))
            .insert_header(("cookie", cookie.as_str()))
            .to_request();
        match try_call_service(&app, asked).await {
            Ok(response) => actix_web::body::to_bytes(response.into_body())
                .await
                .map(|b| String::from_utf8_lossy(b.as_ref()).into_owned())
                .unwrap_or_default(),
            Err(_) => String::new(),
        }
    });
    let _ = std::fs::remove_dir_all(folder);
    let textarea = page.split("<textarea").nth(1).and_then(|rest| rest.split('>').next()).unwrap_or_default();
    assert!(textarea.contains("id=\"pasted\""), "{page}");
    assert!(!textarea.contains("autocomplete=\"off\""), "Back keeps the pasted text: {textarea}");
}

/// The real web server on 127.0.0.1 and on [::1] at the same port, with
/// `slots` (the places per address and those kept for newcomers): two
/// addresses on one machine (K-40).
fn start_on_both(wick: &web::Data<Wick>, limits: WebLimits, slots: std::sync::Arc<Slots>) -> Option<(Running, SocketAddr)> {
    let four = TcpListener::bind("127.0.0.1:0").ok()?;
    let address = four.local_addr().ok()?;
    let six = TcpListener::bind(SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, address.port()))).ok()?;
    let other = six.local_addr().ok()?;
    let (tell, told) = std::sync::mpsc::channel();
    let shared = wick.clone();
    let thread = std::thread::spawn(move || {
        actix_web::rt::System::new().block_on(async move {
            match web_server(shared, &limits, slots, vec![(address, four), (other, six)], None) {
                Ok(server) => {
                    let _ = tell.send(Some(server.handle()));
                    let _ = server.await;
                }
                Err(_) => {
                    let _ = tell.send(None);
                }
            }
        });
    });
    let handle = told.recv().ok().flatten()?;
    Some((Running { handle, address, thread }, other))
}

/// K-40 (and BB's round 5): with the connections held by each slow shape
/// from one address (answers never read; never-readers that reopen as each
/// is cut; chunked bodies that never end), a client from another address
/// is answered.
#[test]
fn with_each_slow_shape_holding_the_connections_another_address_is_answered() {
    let crowd = 8;
    for shape in ["never reading", "reopening", "unfinished chunked bodies"] {
        let mut layer = Steady::new(&wick_core::Tuning::default());
        layer.answer_send_crowded = Duration::from_secs(1);
        layer.crowded_at = crowd - 2;
        let (wick, folder) = wick_with(&format!("web-shapes-{}", shape.len()), layer);
        let slots = Slots::keeping_free(64, Peers::new(Vec::new(), false), crowd, 2);
        let Some((running, other)) = start_on_both(&wick, WebLimits { most_connections: crowd, ..limits() }, slots) else {
            eprintln!("no [::1] on this machine: the shapes are held from one address only by the other tests");
            let _ = std::fs::remove_dir_all(folder);
            return;
        };
        let target = target(running.address, &wick);
        let stop_reopening = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut held: Vec<TcpStream> = Vec::new();
        let mut reopener = None;
        match shape {
            "never reading" => held = load::never_read(&target, "/test/big?kib=256", crowd, 64),
            "reopening" => {
                let (target, stop) = (target.clone(), std::sync::Arc::clone(&stop_reopening));
                reopener = Some(std::thread::spawn(move || {
                    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                        let streams = load::never_read(&target, "/test/big?kib=256", crowd, 64);
                        std::thread::sleep(Duration::from_millis(200));
                        drop(streams);
                    }
                }));
            }
            _ => {
                let head = format!("POST /login HTTP/1.1\r\nHost: {HOST}\r\nTransfer-Encoding: chunked\r\n\r\nfffffff\r\n");
                for _ in 0..crowd {
                    let mut stream = connect(running.address);
                    let _ = stream.write_all(head.as_bytes());
                    held.push(stream);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(400));
        let mut newcomer = connect(other);
        let _ = newcomer.set_read_timeout(Some(Duration::from_secs(10)));
        let answered = ask(&mut newcomer, &Target { address: other, ..target.clone() }, "/login");
        stop_reopening.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = reopener {
            let _ = thread.join();
        }
        drop(held);
        stop(running);
        let _ = std::fs::remove_dir_all(folder);
        assert_eq!(answered, Some(303), "{shape}: a client from another address is answered");
    }
}

/// K-40: the soak the gate runs (`--ignored`, release build): mixed pages
/// from 8 clients for `WICK_SOAK_SECONDS` (default 60): no answer broken,
/// none a 5xx, no bug caught; on Linux, wickd's resident memory grows by
/// less than `SOAK_GROWTH_KB` from the first minute's end to the last.
#[test]
#[ignore = "a soak: run by the gate with --ignored in a release build"]
fn soak_mixed_clients_break_nothing_and_memory_settles() {
    const SOAK_GROWTH_KB: u64 = 16 * 1024;
    let seconds = std::env::var("WICK_SOAK_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60_u64);
    let (wick, folder) = test_wick("web-soak");
    let running = start(&wick, limits(), 64);
    let target = target(running.address, &wick);
    let paths: Vec<String> =
        ["/style.css", "/login", "/", "/c/system", "/c/time-server", "/api/wickd", "/concepts"].map(String::from).to_vec();
    let warm = load::hammer(&target, &paths, 8, Duration::from_secs(seconds.min(60) / 4));
    let settled = crate::auto_check::own_memory_kb();
    let report = load::hammer(&target, &paths, 8, Duration::from_secs(seconds));
    let after = crate::auto_check::own_memory_kb();
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
    eprintln!("soak: {} then {}; memory {settled:?} kB, then {after:?} kB", warm.line(), report.line());
    assert_eq!(report.broken, 0, "no answer broken");
    assert!(report.statuses.keys().all(|status| *status < 500), "no 5xx: {:?}", report.statuses);
    assert_eq!(wick.steady.troubles().2, 0, "no bug caught");
    if let (Some(settled), Some(after)) = (settled, after) {
        assert!(after.saturating_sub(settled) < SOAK_GROWTH_KB, "memory settles: {settled} kB, then {after} kB");
    }
}

/// What wickd holds just after start, before any table fills (the
/// architect's ledger, `swarm-architect-2.md` 2.7: 8 MB measured).
const LEDGER_AT_START: usize = 8 * 1024 * 1024;

/// One password check: Argon2id's memory (`argon2::Params::DEFAULT_M_COST`,
/// 19 MiB), held while a login or a token's first use is checked.
const LEDGER_PASSWORD_CHECK: usize = argon2::Params::DEFAULT_M_COST as usize * 1024;

/// The most today's caps may add up to (MS-7, P-28): the ledger with every
/// memory table at its cap. 48 MiB is the owner's worst-case budget for a
/// small router (Q2; 320 MB for a roomy one waits for the profile, MS-1).
/// Today's sum is 45.2 MiB (`docs/memory-caps.md`), so the bound sits just
/// above it: a cap that grows by accident fails here, not at 72 MiB.
const LEDGER_TODAY_MOST: usize = 48 * 1024 * 1024;

/// MS-7, the ledger (P-28): every memory table's bytes at its cap (each
/// part's own count, ST-4), plus the answers ready and not taken
/// (`answers_held_most_mib`), plus one password check, plus wickd at start,
/// stay under today's sum; and every table either names its bytes at the
/// cap or is listed as bounded by its rows or its time.
#[test]
fn the_ledger_of_wickds_memory_at_its_caps_holds() {
    let (wick, folder) = test_wick("web-ledger");
    let tables = crate::state::memory(&wick, 0);
    let _ = std::fs::remove_dir_all(folder);
    let mut rows = Vec::new();
    let mut not_in_bytes = Vec::new();
    for (counted, _) in &tables {
        match counted.fullest {
            Some(bytes) => rows.push((counted.table.id, bytes)),
            None => not_in_bytes.push(counted.table.id),
        }
    }
    rows.push(("answers not taken (answers_held_most_mib)", wick.steady.held_most));
    rows.push(("one password check (Argon2id)", LEDGER_PASSWORD_CHECK));
    rows.push(("wickd at start", LEDGER_AT_START));
    let sum: usize = rows.iter().map(|(_, bytes)| bytes).sum();
    let ledger: Vec<String> = rows.iter().map(|(what, bytes)| format!("{what}: {} KiB", bytes / 1024)).collect();
    eprintln!("ledger: {}; sum {} KiB; bounded by rows or time, not bytes: {not_in_bytes:?}", ledger.join(", "), sum / 1024);
    let bounded_otherwise = ["plans", "auto-check-reports", "graph-readings", "wrong-passwords"];
    assert!(not_in_bytes.iter().all(|id| bounded_otherwise.contains(id)), "a table without its bytes at the cap: {not_in_bytes:?}");
    assert!(sum < LEDGER_TODAY_MOST, "the ledger at today's caps: {} KiB", sum / 1024);
}

/// RUN-16: a crowd that never reads, well under `crowded_at`, whose
/// untaken answers pass `answers_held_most_mib`, does not make a reading
/// client's page 503: the oldest stalled answers are cut instead, and the
/// page is made.
#[test]
fn a_crowd_holding_answers_over_the_limit_is_cut_and_a_reading_client_gets_its_page() {
    let mut steady = Steady::new(&wick_core::Tuning::default());
    steady.held_most = 1024 * 1024;
    let (wick, folder) = wick_with("web-held-cut", steady);
    let running = start(&wick, limits(), 64);
    let target = target(running.address, &wick);
    let crowd = load::never_read(&target, "/test/big?kib=512", 24, 8);
    // The moment the crowd's answers pass the limit, not a guessed time.
    let passed = || wick.steady.held_bytes() > 1024 * 1024 || wick.steady.not_taken() > 0;
    assert!(wait_until(Duration::from_secs(10), passed), "the crowd's answers passed the limit");
    let mut statuses = Vec::new();
    for _ in 0..5 {
        let mut reading = connect(running.address);
        statuses.push(ask(&mut reading, &target, "/c/system"));
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(statuses.iter().all(|s| *s == Some(200)), "every page is made: {statuses:?}");
    assert!(wick.steady.not_taken() >= 1, "by cutting stalled answers");
    drop(crowd);
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// What one connection is answered when `pieces` are sent with `pause`
/// between them (head first): the status of its answer.
fn status_of_pieces(address: SocketAddr, pieces: &[&[u8]], pause: Duration) -> u16 {
    let mut stream = connect(address);
    for (at, piece) in pieces.iter().enumerate() {
        if at > 0 {
            std::thread::sleep(pause);
        }
        assert!(stream.write_all(piece).is_ok());
        let _ = stream.flush();
    }
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        head.push(byte[0]);
    }
    String::from_utf8_lossy(&head).split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// B6: a phone sends a form's head and its body in separate packets. The
/// body that arrives after the head (a pause, several pieces) is read and
/// the form answered; it is not refused 408 (RUN-21's pacer).
#[test]
fn a_body_sent_after_its_head_is_read_and_answered() {
    let (wick, folder) = test_wick("web-late-body");
    let running = start(&wick, limits(), 64);
    let head =
        format!("POST /login HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 3\r\n\r\n");
    let whole = status_of_pieces(running.address, &[format!("{head}a=1").as_bytes()], Duration::ZERO);
    assert_ne!(whole, 408, "in one packet");
    let late = status_of_pieces(running.address, &[head.as_bytes(), b"a=1"], Duration::from_millis(1000));
    assert_eq!(late, whole, "the body a second after its head");
    let pieces = status_of_pieces(running.address, &[head.as_bytes(), b"a", b"=", b"1"], Duration::from_millis(200));
    assert_eq!(pieces, whole, "the body in several delayed pieces");
    let trickle =
        format!("POST /login HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 30\r\n\r\n");
    let began = Instant::now();
    assert_eq!(
        status_of_pieces(running.address, &[trickle.as_bytes(), b"a", b"="], Duration::from_millis(300)),
        408,
        "a body not whole in time"
    );
    assert!(began.elapsed() < Duration::from_secs(8), "at body_timeout_seconds: {:?}", began.elapsed());
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// A test client's verifier that takes any certificate: the test server's
/// own is self-signed, and what is tested is the reading, not the trust.
#[derive(Debug)]
struct AnyCertificate(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &rustls::pki_types::CertificateDer<'_>,
        signature: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, certificate, signature, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &rustls::pki_types::CertificateDer<'_>,
        signature: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, certificate, signature, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// The real web server over TLS (wickd's own self-signed certificate made
/// in `folder`), like `start`.
fn start_tls(wick: &web::Data<Wick>, folder: &std::path::Path) -> Running {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
    let address = listener.local_addr().unwrap_or_else(|e| panic!("{e}"));
    let served = crate::tls::served(folder, None, &[address], &[]).unwrap_or_else(|e| panic!("{e}"));
    let slots = Slots::new(64, Peers::new(Vec::new(), false));
    let (tell, told) = std::sync::mpsc::channel();
    let shared = wick.clone();
    let thread = std::thread::spawn(move || {
        actix_web::rt::System::new().block_on(async move {
            match web_server(shared, &limits(), slots, vec![(address, listener)], Some(served.config)) {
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

/// What one TLS connection is answered when `pieces` are sent, each its
/// own TLS record and packet, with `pause` between them.
fn status_of_tls_pieces(address: SocketAddr, pieces: &[&[u8]], pause: Duration) -> u16 {
    let provider = Arc::new(rustls_graviola::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .unwrap_or_else(|e| panic!("{e}"))
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from("127.0.0.1").unwrap_or_else(|e| panic!("{e}"));
    let connection = rustls::ClientConnection::new(Arc::new(config), name).unwrap_or_else(|e| panic!("{e}"));
    let mut stream = rustls::StreamOwned::new(connection, connect(address));
    for (at, piece) in pieces.iter().enumerate() {
        if at > 0 {
            std::thread::sleep(pause);
        }
        assert!(stream.write_all(piece).is_ok());
        assert!(stream.flush().is_ok());
    }
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        head.push(byte[0]);
    }
    String::from_utf8_lossy(&head).split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// B6 over TLS, as the owner's phone met it: the body in records of its
/// own after the head's is read, not refused 408. A body that trickles
/// past `body_timeout_seconds` is still 408.
#[test]
fn over_tls_a_body_sent_after_its_head_is_read_and_answered() {
    let (wick, folder) = test_wick("web-late-body-tls");
    let running = start_tls(&wick, &folder);
    let head =
        format!("POST /login HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 3\r\n\r\n");
    let whole = status_of_tls_pieces(running.address, &[format!("{head}a=1").as_bytes()], Duration::ZERO);
    assert_ne!(whole, 408, "in one record");
    assert_ne!(whole, 0, "answered");
    let late = status_of_tls_pieces(running.address, &[head.as_bytes(), b"a=1"], Duration::from_millis(1000));
    assert_eq!(late, whole, "the body a second after its head");
    let pieces = status_of_tls_pieces(running.address, &[head.as_bytes(), b"a", b"=", b"1"], Duration::from_millis(200));
    assert_eq!(pieces, whole, "the body in several delayed records");
    let trickle =
        format!("POST /login HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 30\r\n\r\n");
    let began = Instant::now();
    assert_eq!(
        status_of_tls_pieces(running.address, &[trickle.as_bytes(), b"a", b"="], Duration::from_millis(300)),
        408,
        "a body not whole in time"
    );
    assert!(began.elapsed() < Duration::from_secs(8), "at body_timeout_seconds: {:?}", began.elapsed());
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// B6: `Expect: 100-continue` (curl with a body over 1 KiB): wickd says
/// 100 Continue, the client then sends its body, and the request is
/// answered, plain and over TLS.
#[test]
fn a_client_that_waits_for_100_continue_sends_its_body_and_is_answered() {
    let body = format!("a={}", "x".repeat(6 * 1024));
    let head = format!(
        "POST /login HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/x-www-form-urlencoded\r\nExpect: 100-continue\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    // Send the head, read the interim 100, then the body; the final status.
    fn after_continue<S: Read + Write>(stream: &mut S, head: &str, body: &str) -> (bool, u16) {
        let read_head = |stream: &mut S| {
            let mut got = Vec::new();
            let mut byte = [0u8; 1];
            while !got.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
                got.push(byte[0]);
            }
            String::from_utf8_lossy(&got).split(' ').nth(1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0)
        };
        assert!(stream.write_all(head.as_bytes()).is_ok() && stream.flush().is_ok());
        let first = read_head(stream);
        assert!(stream.write_all(body.as_bytes()).is_ok() && stream.flush().is_ok());
        let last = if first == 100 { read_head(stream) } else { first };
        (first == 100, last)
    }
    let (wick, folder) = test_wick("web-continue");
    let running = start(&wick, limits(), 64);
    let (continued, status) = after_continue(&mut connect(running.address), &head, &body);
    assert!(continued, "100 Continue is sent on a plain connection");
    assert!(status != 408 && status != 0, "answered: {status}");
    stop(running);
    let running = start_tls(&wick, &folder);
    let provider = Arc::new(rustls_graviola::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .unwrap_or_else(|e| panic!("{e}"))
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from("127.0.0.1").unwrap_or_else(|e| panic!("{e}"));
    let connection = rustls::ClientConnection::new(Arc::new(config), name).unwrap_or_else(|e| panic!("{e}"));
    let mut stream = rustls::StreamOwned::new(connection, connect(running.address));
    let (continued, status) = after_continue(&mut stream, &head, &body);
    assert!(continued, "100 Continue is sent over TLS");
    assert!(status != 408 && status != 0, "answered over TLS: {status}");
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}

/// UI-5: the answers a person's browser meets for a request that is too big
/// (413) or cannot be read (400) carry the same content security policy and
/// hardening headers as every page: the ones made before a page by the
/// gate. (A request that is not HTTP at all gets a bare, empty 400 from the
/// HTTP library's own parser before the app sees it; with no body there is
/// nothing for a policy to protect, and it cannot be changed without
/// replacing that parser.)
#[test]
fn the_413_and_the_400_are_hardened_like_every_answer() {
    let (wick, folder) = test_wick("web-hardened-errors");
    let running = start(&wick, limits(), 64);
    let asks = [
        ("413 by its length", format!("POST /login HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 999999999\r\n\r\n")),
        ("400 for two Authorization headers", format!("GET /api/jobs HTTP/1.1\r\nHost: {HOST}\r\nAuthorization: Bearer a\r\nAuthorization: Bearer b\r\n\r\n")),
    ];
    for (what, request) in asks {
        let (status, head, _) = exchange(running.address, &request);
        assert!(status == 413 || status == 400, "{what}: {status}");
        for header in ["content-security-policy", "x-content-type-options", "x-frame-options", "permissions-policy"] {
            assert!(head.contains(&format!("{header}:")), "{what} ({status}) has no {header}: {head}");
        }
    }
    stop(running);
    let _ = std::fs::remove_dir_all(folder);
}
