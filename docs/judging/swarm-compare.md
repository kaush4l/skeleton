# Swarm: the compare member's record

Member: compare (wick against a DD-WRT full build: efficiency, parity, stability; C libraries,
A144). Worktree `wick-router-s8`, branch `dev/swarm-compare`, from `aaf6faf`. Port 8309; settings
and scratch files under the session's scratchpad (`swarm-compare/`). Rules: the swarm rules
(no installs, no board, no ssh, server only with `--machine simulated` on 127.0.0.1, stopped by
PID). No firmware image was downloaded. Date 2026-12-01.

## 1. What was built

| File | What |
|---|---|
| `docs/comparison/dd-wrt.md` | The comparison and the plan: which DD-WRT (x86-64 full, r66850) and why; the three layers; efficiency; page-level parity by DD-WRT tab; stability (release model, reported problems, every NVD CVE naming DD-WRT, the shared services' CVEs, wick's answer to each class); every program wick runs with its C library, licence, Rust alternative and a recommendation (A144); the head-to-head plan and the images to approve; drop-in readiness (A146, links to `docs/dropin/dd-wrt.md`); a scorecard; sources |
| `README.md` | Two lines added to the docs list (nothing else changed) |
| this record | |

No code changed. No test added (docs only).

## 2. What was measured, and how

| What | How | Result |
|---|---|---|
| Gates | `scripts/check.sh`, rustc 1.100.0 | exit 0; tests 98 + 1,138 + 243 = **1,479**, all pass; board binary **6,949,808 bytes** (budget 8,000,000); supply chain NOT CHECKED (cargo-deny, cargo-audit not installed) |
| Start and memory, Mac | `cargo build --release -p wickd` (host, 6,553,616 bytes), `wickd --machine simulated --dev --listen 127.0.0.1:8309 --settings <fresh folder>`, `curl` until 200, `ps -o rss` 2 s later | first start: first 200 after 0.289 s and 0.118 s (two fresh folders), 13.7 MB; later start: 0.129 s, 9.9 MB |
| Page answers and idle memory, Mac | 28 job pages (`/c/<job>`) three times (84 requests, all 200), then 20 s idle | p50 1.2 ms, p95 4.0 ms, max 6.1 ms; 16.8 MB idle |
| Plans, simulated board | MCP `propose`: Wi-Fi name; a fixed address | Wi-Fi: 1 file write + `systemctl restart hostapd@wlp3s0.service`. Fixed address (first time, NetworkManager's shared way): 4 writes, 1 removal, `nmcli connection up wick-lan`, a hostapd restart. A DHCP range change is refused on NetworkManager 1.46 (it chooses the range itself before 1.52) |
| Program start cost, Mac | the bench, `rustc -O`: four runs of the scratch file, then a fifth of the appendix's code exactly | section 5.1 of the comparison: plain start of `true` 1.0 to 2.9 ms (median), wick's loop 12.7 to 13.0 ms, waiter thread 1.1 to 2.4 ms, growing sleep 2.1 ms, `getifaddrs()` 0.03 to 0.05 ms. The runs while other members built were noisier, mostly for `ifconfig -a` |
| DD-WRT, counted in source | GitHub mirror at `817daa0` (svn r66870): config flags, `eval()` call sites, apply handlers' start/stop/restart call sites, nvram path, httpd model, dnsmasq version | in the comparison, sections 0, 2, 3.4 |
| DD-WRT, listings | download tree (builds per year, the stable folder's date, the r66850 x86-64 files and sizes, device folders: 524) | sections 0, 4.1, 6.3 |
| CVEs | NVD API (keyword `dd-wrt`: 10; CPE: 4; `dnsmasq`, `hostapd`) | section 4.1 |
| Ubuntu | package pages (dependencies), copyright files (licences), Launchpad (published versions), cloud image listing, system requirements, release cycle | sections 1, 4.1, 5.2, 6.3 |

Not reachable: DD-WRT's wiki and its mirrors at TechInfoDepot refuse automated readers (a
bot check); nothing was done to get around it. Its pages are cited through a search engine's
summaries and say so. The Ubuntu CVE tracker timed out; Launchpad's publishing history was used
instead.

All servers were stopped by PID; port 8309 is free.

## 3. Findings

1. *(Fixed since: PC-1, `0eba93c`, the machine lane; `true` now 2.0 ms, record
   `docs/judging/b2-machine.md`.)*
   **About 10 ms of every program wick runs is its own wait loop** (`wait_within` in
   `packages/router/src/linux.rs`: `try_wait`, then `thread::sleep(WAIT_STEP)` with
   `WAIT_STEP = 10 ms`). The first `try_wait` comes at once, so a program that ends in 1 to 3 ms
   is still waited on for 10. Measured on the Mac: 12.7 to 13.0 ms against 1 to 3 ms. Estimated
   on the board: up to about 3.6 s of the 5.9 s first start (359 looks).
2. **The brief's "board idle RSS 17.9 MB" is the Mac's.** `docs/judging/round3-integration.md`
   measured 17.9 MB on macOS after 508 pages. The board's numbers on record are 5.5 MB listening
   and 6.6 MB after 27 looks (`round2-board.md`, an older binary). The 6.95 MB binary size is the
   board target, built on the Mac.
3. **DD-WRT cannot run on wick's board**: there is no generic arm64 DD-WRT build; the only
   generic builds are x86 and x86-64. A head-to-head needs an x86-64 guest (emulated on this
   Mac) or an x86-64 PC.
4. **The DD-WRT x86-64 full image needs registration** for full use (System Key; the wiki, via
   a 2016 mirror); the free "public" image has no Wi-Fi at all (`CONFIG_NOWIFI`, measured in
   source). The owner chooses.
5. **Linking any C library moves the board build off static musl** (a static musl binary cannot
   load glibc's libraries), so A144's condition (4) is a real cost. Pure-Rust crates and `std`
   reach the measured gain without it for every program but `nft` (GPL, stays a program) and
   possibly `iw` (libnl-genl-3, if the nl80211 crates fall short).
6. **The workspace forbids `unsafe`** (`unsafe_code = "forbid"` in `Cargo.toml`), so A144's
   `wick-sys` crate needs its own lint exception.

## 4. Decisions to propose (not written into architecture.md)

| # | Proposal | Why |
|---|---|---|
| PC-1 | `wait_within` waits without a fixed poll: a waiter thread blocks in `wait()` and the caller waits on a channel with the time limit, keeping the pid to kill a program that runs too long. (A smaller change, a sleep of 0.5 ms that doubles up to 10 ms, removes most of the cost but overshoots by up to the last sleep) | Finding 1; measured per `true`: waiter 1.1 to 1.2 ms, growing sleep 2.1 ms, today 12.8 to 13.0 ms; per `ifconfig -a` in a busy run: waiter 6.6 ms, growing sleep 10.5 ms, today 13.2 ms. Safe Rust, no crate |
| PC-2 | A144's order: (1) PC-1; (2) `std` for `sysctl` (`/proc/sys`), `hostapd_cli` (its control socket), `od`, `ls`, `stat`, `cp`, `install`; (3) the rust-netlink crates (MIT) for the `ip` reads; (4) D-Bus with `zbus` (MIT) for `nmcli` and `systemctl` only if one `nmcli -t` call on the board costs well over 20 ms; keep `nft`, the services' own checks, `gpg`, `apt` | Section 5.2 of the comparison |
| PC-3 | A C library is linked only where no pure-Rust path covers what the planner needs; today's one candidate is libnl-genl-3 (LGPL-2.1) for nl80211 | Keeps the static musl build (A12) until a gain is shown |
| PC-4 | A change made without a program still shows a readable line in the plan (the `ip`- or `sysctl`-like words), and its undo stays exact | "Every command shown before it runs" is a promise; the flow changes, the plan text must not get worse |
| PC-5 | The head-to-head runs both as x86-64 guests in UTM (ratios and memory) and, for absolute times, on an x86-64 PC if the owner has one | Section 6.1 |

## 5. Glossary rows proposed (not added to GLOSSARY.md)

| Word | Meaning |
|---|---|
| **program start** | Running one program for one look or command (expert: process spawn: fork/exec or posix_spawn, then wait). What A144 weighs a library call against. |
| **revision build** | A DD-WRT firmware named by its Subversion revision (r66850), published as a beta; DD-WRT has no newer "stable" release than 2008. |
| **head-to-head** | wick and another firmware run on the same machine shape with the same workload (`docs/comparison/dd-wrt.md` 6). |

## 6. Needs from others

- **Whoever owns `packages/router/src/linux.rs` (lead):** PC-1.
- **The lead:** ask the owner to approve the downloads in the comparison's 6.3 (two DD-WRT images,
  the Ubuntu cloud image, a Rust target, packages inside the guest), and whether to register the
  DD-WRT full image.
- **Research team:** a fuzzer that can also be pointed at DD-WRT's `apply.cgi` forms (W6), with
  the same request budget per form.
- **Web member (A147):** the soak tool, usable against any HTTP server (W5, W7).
- **Drop-in member (A146):** `docs/dropin/dd-wrt.md`, which section 7 links to.

## 7. Gates

`scripts/check.sh`: exit 0 twice (after the first commit, and again with this record in the tree, before the last commit): tests 1,479 all pass, board binary 6,949,808 bytes, supply chain not checked (cargo-deny and cargo-audit not installed).
Board binary: 6,949,808 bytes before and after (no code changed).

## Appendix: the program-start bench (scratch, not in the build)

Built with `rustc -O --edition 2021 spawn.rs`, run as `./spawn 1000`. The `getifaddrs` part is
the only `unsafe`, and lives only here.

```rust
// Spawn-cost bench for docs/comparison/dd-wrt.md (macOS host, not the board).
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn stats(name: &str, mut v: Vec<f64>) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    let mean = v.iter().sum::<f64>() / n as f64;
    println!("{name:44} n={n:5} median={:8.3} ms  p90={:8.3} ms  mean={:8.3} ms  min={:8.3} ms", v[n / 2], v[n * 9 / 10], mean, v[0]);
}

fn command(prog: &str, args: &[&str]) -> Command {
    let mut c = Command::new(prog);
    c.args(args).env_clear().env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin").env("LC_ALL", "C").stdin(Stdio::null());
    c
}

// Like std's output(): spawn, read both pipes, wait.
fn plain(prog: &str, args: &[&str]) -> usize {
    command(prog, args).output().unwrap().stdout.len()
}

// Like wick's linux.rs execute(): two reader threads, then try_wait with a sleep between tries.
// `first` is the first sleep; it doubles up to 10 ms. wick today: first = 10 ms.
fn polled(prog: &str, args: &[&str], first: Duration) -> usize {
    let mut child = command(prog, args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let a = thread::spawn(move || { let mut b = Vec::new(); so.read_to_end(&mut b).ok(); b });
    let e = thread::spawn(move || { let mut b = Vec::new(); se.read_to_end(&mut b).ok(); b });
    let mut step = first;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => { thread::sleep(step); step = (step * 2).min(Duration::from_millis(10)); }
            Err(_) => break,
        }
    }
    let out = a.join().unwrap();
    let _ = e.join();
    out.len()
}

// A waiter thread blocks in wait(); the caller waits on a channel with the time limit.
fn waiter(prog: &str, args: &[&str]) -> usize {
    let mut child = command(prog, args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let a = thread::spawn(move || { let mut b = Vec::new(); so.read_to_end(&mut b).ok(); b });
    let e = thread::spawn(move || { let mut b = Vec::new(); se.read_to_end(&mut b).ok(); b });
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || { let _ = tx.send(child.wait()); });
    let _ = rx.recv_timeout(Duration::from_secs(20));
    let out = a.join().unwrap();
    let _ = e.join();
    out.len()
}

#[repr(C)]
struct IfAddrs { next: *mut IfAddrs, name: *const i8, flags: u32, addr: *mut u8, netmask: *mut u8, dst: *mut u8, data: *mut u8 }
extern "C" { fn getifaddrs(out: *mut *mut IfAddrs) -> i32; fn freeifaddrs(p: *mut IfAddrs); }

// One library call answering "which interfaces and addresses" (what `ifconfig -a` prints).
fn library() -> usize {
    let mut head: *mut IfAddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills `head` with a list we free with freeifaddrs; we only count entries.
    unsafe {
        assert_eq!(getifaddrs(&mut head), 0);
        let mut n = 0;
        let mut p = head;
        while !p.is_null() { n += 1; p = (*p).next; }
        freeifaddrs(head);
        n
    }
}

fn time<F: FnMut() -> usize>(n: usize, mut f: F) -> Vec<f64> {
    for _ in 0..5 { f(); }
    (0..n).map(|_| { let t = Instant::now(); std::hint::black_box(f()); t.elapsed().as_secs_f64() * 1000.0 }).collect()
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(500);
    let ten = Duration::from_millis(10);
    let half = Duration::from_micros(500);
    stats("true, output()", time(n, || plain("/usr/bin/true", &[])));
    stats("true, wick's loop (10 ms)", time(n, || polled("/usr/bin/true", &[], ten)));
    stats("true, waiter thread", time(n, || waiter("/usr/bin/true", &[])));
    stats("true, 0.5 ms doubling to 10 ms", time(n, || polled("/usr/bin/true", &[], half)));
    stats("ifconfig -a, output()", time(n, || plain("/sbin/ifconfig", &["-a"])));
    stats("ifconfig -a, wick's loop (10 ms)", time(n, || polled("/sbin/ifconfig", &["-a"], ten)));
    stats("ifconfig -a, waiter thread", time(n, || waiter("/sbin/ifconfig", &["-a"])));
    stats("ifconfig -a, 0.5 ms doubling to 10 ms", time(n, || polled("/sbin/ifconfig", &["-a"], half)));
    stats("getifaddrs()", time(n, library));
}
```

(Tidied from the scratch file that produced the numbers: the same four ways of waiting, folded
into one `polled` function with its first sleep as a parameter.)
