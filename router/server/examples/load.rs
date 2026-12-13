//! Load, slow clients, oversized requests and a soak, against a wickd of
//! your own on this machine (A147). The client is `server/src/load.rs`,
//! the same one the tests use. Start wickd first, for example:
//!
//! ```text
//! wickd --machine simulated --dev --listen 127.0.0.1:8322 --listen '[::1]:8322' --settings /tmp/wick-load
//! cargo run --release -p wickd --example load -- --address 127.0.0.1:8322 --clients 1,8,32,128 --seconds 10
//! ```
//!
//! `--help` lists every option. The numbers in docs/judging/swarm-web.md
//! were made with it.

#[path = "../src/load.rs"]
mod load;

use std::net::SocketAddr;
use std::time::{Duration, Instant};

const HELP: &str = "load: drive a wickd of your own on this machine.

  --address ADDR:PORT   the server (default 127.0.0.1:8322)
  --host NAME           the Host header (default: the address)
  --cookie TEXT         a Cookie header value (a login), if the pages need one
  --paths /a,/b         paths asked in turn (default /style.css,/login,/,/c/system)
  --clients 1,8,32,128  clients at once, one run each (default 1,8,32,128)
  --seconds N           each run's length (default 10)
  --slow N              N slow clients (one byte every 200 ms) from --slow-address
                        while one normal client asks; the normal client's times are shown
  --slow-address A:P    where the slow clients connect (default [::1]:PORT, another address)
  --never-read N        N clients that each ask for the first path 60 times at once and
                        never read; every second, RSS of --pid and what a normal client
                        asking --probe got (its statuses and its wait), for --seconds,
                        then again after they leave
  --probe PATH          the normal client's page during --never-read (default /c/system:
                        a page wickd may refuse, so an outage shows; RUN-19)
  --big                 send an oversized body and oversized headers, show the answers
  --soak-minutes N      ask with --clients' first number for N minutes; RSS of --pid each minute
  --pid N               wickd's process id, for its memory (RSS)
";

struct Options {
    address: SocketAddr,
    host: Option<String>,
    cookie: Option<String>,
    paths: Vec<String>,
    clients: Vec<usize>,
    seconds: u64,
    slow: usize,
    slow_address: Option<SocketAddr>,
    big: bool,
    never_read: usize,
    soak_minutes: u64,
    pid: Option<u32>,
    probe: String,
}

fn parse() -> Result<Options, String> {
    let mut o = Options {
        address: SocketAddr::from(([127, 0, 0, 1], 8322)),
        host: None,
        cookie: None,
        paths: ["/style.css", "/login", "/", "/c/system"].iter().map(|p| p.to_string()).collect(),
        clients: vec![1, 8, 32, 128],
        seconds: 10,
        probe: "/c/system".to_string(),
        slow: 0,
        slow_address: None,
        big: false,
        never_read: 0,
        soak_minutes: 0,
        pid: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or(format!("{flag} needs a value"));
        let number = |v: String| v.parse::<u64>().map_err(|e| format!("{v}: {e}"));
        match flag.as_str() {
            "--help" => return Err(HELP.into()),
            "--address" => o.address = value()?.parse().map_err(|e| format!("--address: {e}"))?,
            "--host" => o.host = Some(value()?),
            "--cookie" => o.cookie = Some(value()?),
            "--paths" => o.paths = value()?.split(',').map(str::to_string).collect(),
            "--clients" => o.clients = value()?.split(',').map(|c| c.parse().map_err(|e| format!("{c}: {e}"))).collect::<Result<_, _>>()?,
            "--seconds" => o.seconds = number(value()?)?,
            "--slow" => o.slow = usize::try_from(number(value()?)?).map_err(|e| e.to_string())?,
            "--slow-address" => o.slow_address = Some(value()?.parse().map_err(|e| format!("--slow-address: {e}"))?),
            "--big" => o.big = true,
            "--probe" => o.probe = value()?,
            "--never-read" => o.never_read = usize::try_from(number(value()?)?).map_err(|e| e.to_string())?,
            "--soak-minutes" => o.soak_minutes = number(value()?)?,
            "--pid" => o.pid = Some(u32::try_from(number(value()?)?).map_err(|e| e.to_string())?),
            other => return Err(format!("I do not know {other}.\n\n{HELP}")),
        }
    }
    if !o.address.ip().is_loopback() {
        return Err("Point it only at a wickd on this machine (a loopback address).".into());
    }
    Ok(o)
}

fn main() {
    let o = match parse() {
        Ok(o) => o,
        Err(said) => {
            eprintln!("{said}");
            std::process::exit(2);
        }
    };
    let target =
        load::Target { address: o.address, host: o.host.clone().unwrap_or_else(|| o.address.to_string()), cookie: o.cookie.clone() };
    let rss = || o.pid.and_then(load::rss_kib).map_or_else(|| "-".into(), |k| format!("{k} KiB"));
    let how_long = Duration::from_secs(o.seconds);
    println!("wickd at {} (RSS {}), paths {:?}", o.address, rss(), o.paths);
    if o.big {
        big(&target);
        return;
    }
    if o.slow > 0 {
        slow(&o, &target, how_long);
        return;
    }
    if o.never_read > 0 {
        never_read(&o, &target, how_long);
        return;
    }
    if o.soak_minutes > 0 {
        let clients = o.clients.first().copied().unwrap_or(8);
        let start = Instant::now();
        let first = rss();
        println!("soak: {clients} clients for {} minutes; RSS at start {first}", o.soak_minutes);
        for minute in 1..=o.soak_minutes {
            let report = load::hammer(&target, &o.paths, clients, Duration::from_secs(60));
            println!("minute {minute:>3}: RSS {}; {}", rss(), report.line());
        }
        println!("soak done in {:?}; RSS at start {first}, at end {}", start.elapsed(), rss());
        return;
    }
    for clients in &o.clients {
        let report = load::hammer(&target, &o.paths, *clients, how_long);
        println!("{} (RSS {})", report.line(), rss());
    }
}

fn big(target: &load::Target) {
    let host = &target.host;
    let body = vec![b'a'; 2 * 1024 * 1024];
    let mut post = format!(
        "POST /login HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    post.extend_from_slice(&body);
    println!("2 MiB body: {:?}", load::send_raw(target.address, &post));
    let many: String = (0..60).map(|n| format!("X-Many-{n}: x\r\n")).collect();
    println!(
        "60 header lines: {:?}",
        load::send_raw(target.address, format!("GET /login HTTP/1.1\r\nHost: {host}\r\n{many}\r\n").as_bytes())
    );
    let too_many: String = (0..120).map(|n| format!("X-Many-{n}: x\r\n")).collect();
    println!(
        "120 header lines: {:?}",
        load::send_raw(target.address, format!("GET /login HTTP/1.1\r\nHost: {host}\r\n{too_many}\r\n").as_bytes())
    );
    let long = "b".repeat(20 * 1024);
    println!(
        "a 20 KiB header: {:?}",
        load::send_raw(target.address, format!("GET /login HTTP/1.1\r\nHost: {host}\r\nX-Long: {long}\r\n\r\n").as_bytes())
    );
    let huge = "c".repeat(200 * 1024);
    println!(
        "a 200 KiB header: {:?}",
        load::send_raw(target.address, format!("GET /login HTTP/1.1\r\nHost: {host}\r\nX-Huge: {huge}\r\n\r\n").as_bytes())
    );
}

fn slow(o: &Options, target: &load::Target, how_long: Duration) {
    let slow_address = o.slow_address.unwrap_or_else(|| SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, o.address.port())));
    let host = target.host.clone();
    let n = o.slow;
    let attack =
        std::thread::spawn(move || load::trickle(slow_address, &host, n, Duration::from_millis(200), how_long + Duration::from_secs(2)));
    std::thread::sleep(Duration::from_secs(1));
    let report = load::hammer(target, &o.paths, 1, how_long);
    println!("during {n} slow clients from {slow_address}: {}", report.line());
    if let Ok(found) = attack.join() {
        println!(
            "slow clients: {} opened, {} closed by the server, longest held {:?}",
            found.opened, found.closed_by_server, found.longest_held
        );
    }
}

/// A crowd that never reads (BB-1, RUN-3, RUN-12, RUN-16): wickd's memory,
/// and what a normal client asking `--probe` (a page wickd may refuse) got
/// and how long it waited, once a second while they stay and after they
/// leave (RUN-19: `/login` is never refused, so it hid an outage).
fn never_read(o: &Options, target: &load::Target, how_long: Duration) {
    let rss = || o.pid.and_then(load::rss_kib).map_or_else(|| "-".into(), |k| format!("{k} KiB"));
    let path = o.paths.first().cloned().unwrap_or_else(|| "/".into());
    let normal = || {
        let began = Instant::now();
        let report = load::hammer(target, std::slice::from_ref(&o.probe), 1, Duration::from_millis(1));
        format!("normal client {}: {:?} in {:?}", o.probe, report.statuses, began.elapsed())
    };
    println!("before: RSS {}; {}", rss(), normal());
    let began = Instant::now();
    let mut crowd = load::never_read(target, &path, o.never_read, 60);
    println!("{} never-reading clients opened, each asking for {path} 60 times", crowd.len());
    while began.elapsed() < how_long {
        std::thread::sleep(Duration::from_secs(1));
        println!("{:>4} s: RSS {}; {}", began.elapsed().as_secs(), rss(), normal());
    }
    let closed = load::closed_by_server(&mut crowd);
    println!("closed by wickd: {closed} of {}", crowd.len());
    drop(crowd);
    std::thread::sleep(Duration::from_secs(5));
    println!("5 s after they left: RSS {}; {}", rss(), normal());
}
