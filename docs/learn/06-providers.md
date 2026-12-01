# Step 6: the provider monitor (25 min)

**Idea:** T3 Code shows a card per agent CLI: installed? which version? ready?
Each probe is **side-effect free**: it runs `--version` and nothing else.
It never logs in and never starts a session, because a health check that
changes things is no longer a check.

**The streaming trick again:** a CLI can take seconds to answer. So the
server probes all providers **in parallel**, caches the result for 30 s, and
the page reads the cache. The page never waits on a slow CLI, and the CLIs
are not hammered.

Checked 2026-11-19 on this Mac:
```
claude    ok       2.1.328 (Claude Code) (110 ms)
codex     ok       codex-cli 0.159.1 (162 ms)
opencode  missing  not on PATH
ollama    missing  not on PATH
```
A second check within 30 s came from the cache (one `probed 4 providers` in the log).

## Type

1. Create `apps/server/src/providers.rs`:

```rust
//! Step 6: the provider monitor. For each agent CLI: is it installed, which
//! version, does it answer in time? Every probe is side-effect free: it runs
//! `--version` only. It never logs in and never starts a session.
//!
//! The streaming trick again: probing is slow (a CLI can take seconds), so
//! results are cached and the page reads the cache. A probe runs only when
//! the cache is older than `FRESH`, and all providers are probed in parallel.

use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

pub const PROVIDERS: &[&str] = &["claude", "codex", "opencode", "ollama"];
const TIMEOUT: Duration = Duration::from_secs(5);
const FRESH: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct Status {
    pub name: String,
    /// "ok", "missing", "slow" or "error"
    pub state: &'static str,
    pub detail: String,
}

static CACHE: LazyLock<Mutex<Option<(Instant, Vec<Status>)>>> = LazyLock::new(Default::default);

fn probe(name: &str) -> Status {
    let st = |state, detail: String| Status { name: name.to_string(), state, detail };
    let mut child = match Command::new(name).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return st("missing", "not on PATH".into()),
        Err(e) => return st("error", e.to_string()),
    };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return st("slow", format!("no answer in {}s", TIMEOUT.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return st("error", e.to_string()),
        }
    }
    let out = child.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let first = out.lines().next().unwrap_or("").to_string();
    st("ok", format!("{first} ({} ms)", started.elapsed().as_millis()))
}

/// Every provider's status: from the cache if fresh, else probed in parallel.
pub fn all() -> (Vec<Status>, u64) {
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, list)) = cache.as_ref() {
        if at.elapsed() < FRESH {
            return (list.clone(), at.elapsed().as_secs());
        }
    }
    let handles: Vec<_> = PROVIDERS.iter().map(|p| std::thread::spawn(move || probe(p))).collect();
    let list: Vec<Status> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    println!("server: probed {} providers", list.len());
    *cache = Some((Instant::now(), list.clone()));
    (list, 0)
}
```

2. At the bottom of `main.rs`:

```rust
// ---- Step 6: the provider monitor ----

#[cfg(feature = "server")]
mod providers;

#[post("/api/providers")]
async fn providers() -> Result<String, ServerFnError> {
    let (list, age) = providers::all();
    let rows: Vec<String> = list.iter().map(|s| format!("{:<9} {:<8} {}", s.name, s.state, s.detail)).collect();
    Ok(format!("providers (checked {age}s ago)\n{}", rows.join("\n")))
}
```

## Run, and what you should see

Click "Check providers": one row per CLI with state and version. Click again
within 30 s: same rows, "checked Ns ago", and no new `probed` line in the log.

## Try next (your own trick)

- Add `"gemini"` to `PROVIDERS`, or a provider that hangs, to see `slow` after 5 s.
- Probe in the background every 30 s instead of on demand (a thread with a
  loop), so even the first click is instant: preload before it is asked for.

## The final `main.rs` after steps 2 to 6

```rust
use dioxus::prelude::*;

fn main() {
    // One call, two programs: in the server build it opens a port and serves
    // the page; in the browser build it draws the page and calls the server.
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut reply = use_signal(String::new);
    let mut job = use_signal(|| None::<u32>);
    rsx! {
        skeleton_dioxus::Root {}
        div { style: "position:fixed;bottom:24px;left:0;right:0;text-align:center;",
            button {
                onclick: move |_| async move {
                    match ping("browser".to_string()).await {
                        Ok(r) => reply.set(r),
                        Err(e) => reply.set(format!("error: {e}")),
                    }
                },
                "Ask the server"
            }
            pre { style: "text-align:left;display:inline-block;max-width:90vw;white-space:pre-wrap;", "{reply}" }
            button {
                onclick: move |_| async move {
                    match count().await {
                        Ok(r) => reply.set(r),
                        Err(e) => reply.set(format!("error: {e}")),
                    }
                },
                "Count on the server"
            }
            div {
                button { onclick: move |_| async move { match shell_start("ping".into()).await { Ok(pid) => { job.set(Some(pid)); reply.set(format!("started pid {pid}")) } Err(e) => reply.set(format!("error: {e}")) } }, "Start ping" }
                button { onclick: move |_| async move { if let Some(pid) = job() { match shell_read(pid).await { Ok(t) => reply.set(t), Err(e) => reply.set(format!("error: {e}")) } } }, "Read output" }
                button { onclick: move |_| async move { if let Some(pid) = job() { let _ = shell_stop(pid).await; reply.set(format!("stopped pid {pid}")) } }, "Stop" }
                button { onclick: move |_| async move { match providers().await { Ok(t) => reply.set(t), Err(e) => reply.set(format!("error: {e}")) } }, "Check providers" }
            }
        }
    }
}

/// A server function: the body runs only in the server program. The browser
/// gets a stub that sends an HTTP POST to /api/ping.
#[post("/api/ping")]
async fn ping(from: String) -> Result<String, ServerFnError> {
    println!("server: got a click from {from}");
    Ok(format!("pong from server process {}", std::process::id()))
}

// ---- Steps 3 and 4: a session, in its own namespace ----

/// Only the server program has this module (and its files on disk).
#[cfg(feature = "server")]
mod session;

/// The route prefix `/api/session/` is the URL namespace for session things.
#[post("/api/session/count")]
async fn count() -> Result<String, ServerFnError> {
    use dioxus::fullstack::{http::header, FullstackContext, HeaderValue};
    let ctx = FullstackContext::current().ok_or_else(|| ServerFnError::new("no request"))?;
    // Who is calling? Read `sid=` from the Cookie header; refuse a bad one.
    let sent = ctx.parts_mut().headers.get(header::COOKIE).and_then(|v| v.to_str().ok()).and_then(|c| {
        c.split(';').find_map(|kv| kv.trim().strip_prefix("sid=").map(str::to_string))
    });
    let sid = match sent.filter(|id| session::valid(id)) {
        Some(id) => id,
        None => {
            // A new caller (or a forged id): make an id, ask the browser to keep it.
            let id = session::new_id();
            let cookie = format!("sid={id}; Path=/; HttpOnly; SameSite=Lax");
            ctx.add_response_header(header::SET_COOKIE, HeaderValue::from_str(&cookie).map_err(|e| ServerFnError::new(e.to_string()))?);
            id
        }
    };
    let n = session::count(&sid).map_err(|e| ServerFnError::new(e.to_string()))?;
    Ok(format!("session {sid}: count {n}"))
}

// ---- Step 5: the shell ----

#[cfg(feature = "server")]
mod shell;

#[post("/api/shell/start")]
async fn shell_start(name: String) -> Result<u32, ServerFnError> {
    shell::start(&name).map_err(ServerFnError::new)
}

#[post("/api/shell/read")]
async fn shell_read(pid: u32) -> Result<String, ServerFnError> {
    let (lines, running) = shell::read(pid).map_err(ServerFnError::new)?;
    Ok(format!("pid {pid} {}\n{}", if running { "running" } else { "finished" }, lines.join("\n")))
}

#[post("/api/shell/stop")]
async fn shell_stop(pid: u32) -> Result<(), ServerFnError> {
    shell::stop(pid).map_err(ServerFnError::new)
}

// ---- Step 6: the provider monitor ----

#[cfg(feature = "server")]
mod providers;

#[post("/api/providers")]
async fn providers() -> Result<String, ServerFnError> {
    let (list, age) = providers::all();
    let rows: Vec<String> = list.iter().map(|s| format!("{:<9} {:<8} {}", s.name, s.state, s.detail)).collect();
    Ok(format!("providers (checked {age}s ago)\n{}", rows.join("\n")))
}
```
