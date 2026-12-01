//! A load generator for wickd's own web server: many clients asking at
//! once, slow clients, oversized requests, and the server's memory over
//! time (A147). Plain `std` only (threads and TCP), so it needs nothing
//! installed; it speaks just enough HTTP/1.1 to time each answer.
//!
//! It is used two ways: by the tests (`web_tests.rs`, a few seconds, so
//! `scripts/check.sh` keeps the promise honest) and by the example binary
//! `cargo run --release -p wickd --example load -- --help` for the long
//! runs (minutes; their numbers go in docs/judging/swarm-web.md). Point it
//! only at a wickd of your own on this machine.
//!
//! Expert terms: closed-loop load (each client sends its next request when
//! the last answer arrived), HTTP/1.1 keep-alive, Slowloris (holding
//! connections by sending a request one byte at a time), resident set size
//! (RSS, the memory a process really uses).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use wick_core::Summary;

/// Where to send requests, and as whom.
#[derive(Clone, Debug)]
pub struct Target {
    /// The server's address (`127.0.0.1:8322`).
    pub address: SocketAddr,
    /// The Host header (wickd refuses a name it does not answer to).
    pub host: String,
    /// A `Cookie` header's value (a login), if any.
    pub cookie: Option<String>,
}

/// What one run of many clients found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub clients: usize,
    /// Answers read whole.
    pub answered: u64,
    /// Requests that got no whole answer (the connection broke or closed).
    pub broken: u64,
    /// Answers by status code.
    pub statuses: BTreeMap<u16, u64>,
    /// How long the run took.
    pub took: Duration,
    /// Answer times, in microseconds (request sent to answer read whole).
    pub times: Summary,
}

impl Report {
    /// Whole answers per second.
    pub fn per_second(&self) -> u64 {
        let millis = u64::try_from(self.took.as_millis()).unwrap_or(u64::MAX).max(1);
        self.answered * 1000 / millis
    }

    /// One line for a person: clients, answers per second, p50/p95/p99.
    pub fn line(&self) -> String {
        let ms = |v: Option<u64>| v.map_or_else(|| "-".into(), |us| format!("{}.{:02}", us / 1000, (us % 1000) / 10));
        format!(
            "{:>4} clients: {:>6} answers/s, p50 {} ms, p95 {} ms, p99 {} ms, max {} ms; {} answered, {} broken, statuses {:?}",
            self.clients,
            self.per_second(),
            ms(self.times.p50),
            ms(self.times.p95),
            ms(self.times.p99),
            ms(self.times.highest),
            self.answered,
            self.broken,
            self.statuses
        )
    }
}

/// One whole answer: its status, and whether the server closes the
/// connection after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub closes: bool,
}

/// A GET request for `path`, as bytes.
pub fn get(target: &Target, path: &str) -> Vec<u8> {
    let cookie = target.cookie.as_ref().map(|c| format!("Cookie: {c}\r\n")).unwrap_or_default();
    format!("GET {path} HTTP/1.1\r\nHost: {}\r\n{cookie}\r\n", target.host).into_bytes()
}

/// Read one answer from `reader`: the head, then a body by its
/// Content-Length or in chunks. `None` when the connection ended first.
/// The reader is buffered and kept for the connection's life (RUN-10:
/// reading a byte per call made the client slower than the server).
pub fn read_answer(reader: &mut impl BufRead) -> Option<Answer> {
    let mut head = Vec::with_capacity(1024);
    while !head.ends_with(b"\r\n\r\n") {
        if reader.read_until(b'\n', &mut head).ok()? == 0 || head.len() > 256 * 1024 {
            return None;
        }
    }
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    let status = head.split(' ').nth(1)?.parse().ok()?;
    let header = |name: &str| head.lines().find_map(|l| l.strip_prefix(name).map(|v| v.trim().to_string()));
    let closes = header("connection:").is_some_and(|v| v == "close");
    if let Some(length) = header("content-length:") {
        skip(reader, length.parse().ok()?)?;
    } else if header("transfer-encoding:").is_some_and(|v| v.contains("chunked")) {
        read_chunks(reader)?;
    }
    Some(Answer { status, closes })
}

/// Read and throw away `length` bytes.
fn skip(reader: &mut impl BufRead, length: u64) -> Option<()> {
    let skipped = std::io::copy(&mut reader.take(length), &mut std::io::sink()).ok()?;
    (skipped == length).then_some(())
}

fn read_chunks(reader: &mut impl BufRead) -> Option<()> {
    loop {
        let mut line = Vec::new();
        if reader.read_until(b'\n', &mut line).ok()? == 0 {
            return None;
        }
        let size = u64::from_str_radix(String::from_utf8_lossy(&line).trim(), 16).ok()?;
        skip(reader, size + 2)?;
        if size == 0 {
            return Some(());
        }
    }
}

fn connect(address: SocketAddr) -> Option<TcpStream> {
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(5)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_nodelay(true);
    Some(stream)
}

/// `clients` clients, each on its own keep-alive connection, asking for
/// `paths` in turn as fast as answers come, for `how_long`.
pub fn hammer(target: &Target, paths: &[String], clients: usize, how_long: Duration) -> Report {
    let started = Instant::now();
    let threads: Vec<_> = (0..clients)
        .map(|client| {
            let (target, paths) = (target.clone(), paths.to_vec());
            std::thread::spawn(move || one_client(&target, &paths, client, started + how_long))
        })
        .collect();
    let mut report = Report { clients, ..Report::default() };
    let mut times = Vec::new();
    for thread in threads {
        let Ok((answered, broken, statuses, mut took)) = thread.join() else { continue };
        report.answered += answered;
        report.broken += broken;
        for (status, n) in statuses {
            *report.statuses.entry(status).or_insert(0) += n;
        }
        times.append(&mut took);
    }
    report.took = started.elapsed();
    report.times = Summary::of(times.into_iter().map(Some));
    report
}

type ClientResult = (u64, u64, BTreeMap<u16, u64>, Vec<u64>);

fn one_client(target: &Target, paths: &[String], client: usize, until: Instant) -> ClientResult {
    let (mut answered, mut broken, mut statuses, mut times) = (0, 0, BTreeMap::new(), Vec::new());
    let mut stream: Option<(TcpStream, BufReader<TcpStream>)> = None;
    let mut turn = client;
    while Instant::now() < until {
        let Some(path) = paths.get(turn % paths.len().max(1)) else { break };
        turn += 1;
        if stream.is_none() {
            stream = connect(target.address).and_then(|s| Some((s.try_clone().ok()?, BufReader::new(s))));
        }
        let Some((open, reader)) = stream.as_mut() else {
            broken += 1;
            std::thread::sleep(Duration::from_millis(10));
            continue;
        };
        let sent = Instant::now();
        let answer = open.write_all(&get(target, path)).ok().and_then(|()| read_answer(reader));
        match answer {
            Some(a) => {
                times.push(u64::try_from(sent.elapsed().as_micros()).unwrap_or(u64::MAX));
                answered += 1;
                *statuses.entry(a.status).or_insert(0) += 1;
                if a.closes {
                    stream = None;
                }
            }
            None => {
                // Closed without an answer (refused as it opened, or cut):
                // wait a moment before the next try, as a browser would.
                broken += 1;
                stream = None;
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
    (answered, broken, statuses, times)
}

/// What a crowd of slow clients found.
#[derive(Clone, Debug, Default)]
pub struct Trickled {
    /// Connections opened.
    pub opened: usize,
    /// Connections the server closed before the request was whole.
    pub closed_by_server: usize,
    /// The longest any connection was held open, from its first byte.
    pub longest_held: Duration,
}

/// `connections` slow clients, each sending a request's head one byte every
/// `every`, for `how_long` (Slowloris). When the server closes one, it
/// opens another, as an attacker would.
pub fn trickle(address: SocketAddr, host: &str, connections: usize, every: Duration, how_long: Duration) -> Trickled {
    let stop = Arc::new(AtomicBool::new(false));
    let threads: Vec<_> = (0..connections)
        .map(|_| {
            let (stop, host) = (Arc::clone(&stop), host.to_string());
            std::thread::spawn(move || slow_client(address, &host, every, &stop))
        })
        .collect();
    std::thread::sleep(how_long);
    stop.store(true, Ordering::SeqCst);
    let mut found = Trickled::default();
    for thread in threads {
        if let Ok((opened, closed, longest)) = thread.join() {
            found.opened += opened;
            found.closed_by_server += closed;
            found.longest_held = found.longest_held.max(longest);
        }
    }
    found
}

fn slow_client(address: SocketAddr, host: &str, every: Duration, stop: &AtomicBool) -> (usize, usize, Duration) {
    let head = format!("GET /login HTTP/1.1\r\nHost: {host}\r\nX-Slow: {}\r\n", "a".repeat(4000)).into_bytes();
    let (mut opened, mut closed, mut longest) = (0, 0, Duration::ZERO);
    while !stop.load(Ordering::SeqCst) {
        let Some(mut stream) = connect(address) else {
            std::thread::sleep(every);
            continue;
        };
        opened += 1;
        let began = Instant::now();
        for byte in head.iter().cycle() {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            if stream.write_all(&[*byte]).is_err() {
                closed += 1;
                std::thread::sleep(every);
                break;
            }
            std::thread::sleep(every);
        }
        longest = longest.max(began.elapsed());
    }
    (opened, closed, longest)
}

/// `connections` clients that each ask for `path` `pipelined` times at once
/// and never read an answer (BB-1, RUN-3). They are handed back open, so
/// the caller decides how long they stay; [`closed_by_server`] says which
/// the server closed meanwhile.
pub fn never_read(target: &Target, path: &str, connections: usize, pipelined: usize) -> Vec<TcpStream> {
    let asks: Vec<u8> = (0..pipelined).flat_map(|_| get(target, path)).collect();
    (0..connections)
        .filter_map(|_| {
            let mut stream = connect(target.address)?;
            stream.write_all(&asks).ok()?;
            Some(stream)
        })
        .collect()
}

/// How many of `streams` the server has closed: each is read to its end,
/// quickly, now (what it was sent meanwhile is thrown away).
pub fn closed_by_server(streams: &mut [TcpStream]) -> usize {
    let mut buffer = vec![0u8; 64 * 1024];
    streams
        .iter_mut()
        .map(|stream| {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
            loop {
                match stream.read(&mut buffer) {
                    Ok(0) => return true,
                    Ok(_) => continue,
                    Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return false,
                    Err(_) => return true,
                }
            }
        })
        .filter(|closed| *closed)
        .count()
}

/// Send `bytes` on a new connection and read one answer's status: `None`
/// when the server closed the connection without one.
pub fn send_raw(address: SocketAddr, bytes: &[u8]) -> Option<u16> {
    let mut stream = connect(address)?;
    // The server may answer (413, 431) before it has read everything sent:
    // a failed write is fine, the answer is what counts.
    let _ = stream.write_all(bytes);
    read_answer(&mut BufReader::new(stream)).map(|a| a.status)
}

/// A process's resident memory in KiB, as `ps` says (macOS and Linux).
pub fn rss_kib(pid: u32) -> Option<u64> {
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &pid.to_string()]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader that counts how often it is asked for bytes.
    struct Counting<R>(R, usize);

    impl<R: Read> Read for Counting<R> {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            self.1 += 1;
            self.0.read(into)
        }
    }

    /// RUN-10: reading an answer must cost the client a few reads, not one
    /// a byte, or the tables measure the client instead of wickd.
    #[test]
    fn an_answer_is_read_in_a_few_reads_not_one_a_byte() {
        let body = "x".repeat(3000);
        let chunked = "5\r\nhello\r\n0\r\n\r\n";
        let answers = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\n\r\n{body}HTTP/1.1 303 See Other\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n{chunked}",
            body.len()
        );
        let mut reader = std::io::BufReader::new(Counting(std::io::Cursor::new(answers.into_bytes()), 0));
        assert_eq!(read_answer(&mut reader), Some(Answer { status: 200, closes: false }));
        assert_eq!(read_answer(&mut reader), Some(Answer { status: 303, closes: true }));
        assert_eq!(read_answer(&mut reader), None, "the stream ended");
        let reads = reader.get_ref().1;
        assert!(reads <= 4, "{reads} reads for two answers");
    }
}
