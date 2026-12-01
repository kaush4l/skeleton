# Step 5: the shell (25 min)

**Idea:** like T3 Code, the server owns the machine. It starts a program,
keeps it, and reports its output. The process belongs to the server, not to
the page: close the tab and it keeps running, and a new tab can read it again.

**The rule that comes with it:** a server that runs commands is the most
dangerous thing you can build. Anyone who can reach the port could run
anything. So there is no free command line, only an allowlist of names.

Checked 2026-11-19: `ping` started as pid 11568 and its lines came in while it
ran. `rm` was refused ("not on the allowlist"). Stop killed it, and a read
afterwards said `finished`.

## Type

1. Create `apps/server/src/shell.rs`:

```rust
//! Step 5: the shell. The server starts a program, keeps it, and reports
//! its output. The process belongs to the server, not to the page: close
//! the tab and it keeps running; open a new tab and you can read it again.
//!
//! A server that runs commands is the most dangerous thing you can build:
//! anyone who can reach the port could run anything. So there is no free
//! command line here, only an allowlist of named programs.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex};

/// The only things this server will start, by name.
pub fn allowed(name: &str) -> Option<Command> {
    let mut c = match name {
        "ping" => {
            let mut c = Command::new("ping");
            c.args(["-c", "8", "127.0.0.1"]);
            c
        }
        "date" => Command::new("date"),
        _ => return None,
    };
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    Some(c)
}

struct Job {
    child: Child,
    lines: Arc<Mutex<Vec<String>>>,
}

static JOBS: LazyLock<Mutex<HashMap<u32, Job>>> = LazyLock::new(Default::default);

/// Start an allowed program. Returns its pid, which is also its job id.
pub fn start(name: &str) -> Result<u32, String> {
    let mut cmd = allowed(name).ok_or_else(|| format!("`{name}` is not on the allowlist"))?;
    let mut child = cmd.spawn().map_err(|e| format!("{name}: {e}"))?;
    let pid = child.id();
    let lines = Arc::new(Mutex::new(Vec::new()));
    // A thread per pipe reads lines as they come, so the program never
    // blocks on a full pipe, and nobody waits for it to finish.
    for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        let lines = lines.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                lines.lock().unwrap().push(line);
            }
        });
    }
    println!("server: started {name} as pid {pid}");
    JOBS.lock().unwrap().insert(pid, Job { child, lines });
    Ok(pid)
}

/// What a job has printed so far, and whether it is still running.
pub fn read(pid: u32) -> Result<(Vec<String>, bool), String> {
    let mut jobs = JOBS.lock().unwrap();
    let job = jobs.get_mut(&pid).ok_or("no such job")?;
    let running = matches!(job.child.try_wait(), Ok(None));
    // Name the copy first: a temporary lock guard in the last expression
    // would outlive `jobs` (Rust 2021), and the borrow checker refuses that.
    let lines = job.lines.lock().unwrap().clone();
    Ok((lines, running))
}

/// Stop a job: kill it, then wait, so it does not linger as a zombie.
pub fn stop(pid: u32) -> Result<(), String> {
    let mut jobs = JOBS.lock().unwrap();
    let job = jobs.get_mut(&pid).ok_or("no such job")?;
    let _ = job.child.kill();
    let _ = job.child.wait();
    println!("server: stopped pid {pid}");
    Ok(())
}
```

2. In `main.rs`, under `let mut reply = use_signal(String::new);` add:

```rust
    let mut job = use_signal(|| None::<u32>);
```

3. In `main.rs`, change `p { "{reply}" }` to a `pre` (output has many lines),
   and add the buttons after "Count on the server" (copy them from the final
   file at the end of this page).

4. At the bottom of `main.rs`:

```rust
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

```

## Run, and what you should see

```sh
SKELETON_STATE=/tmp/skel-state dx serve --package skeleton-server --platform web --port 8186
```

- Start ping, then Read output a few times: new lines each time,
  `running`, then `finished` after 8 pings.
- Start it again, **close the tab**, open a new one: the job is still on the
  server. (The page forgets the pid, so read it with curl:
  `curl -s -X POST http://127.0.0.1:8186/api/shell/read -H 'content-type: application/json' -d '{"pid":<pid>}'`.)
- Try a name that is not allowed:
  `curl -s -X POST http://127.0.0.1:8186/api/shell/start -H 'content-type: application/json' -d '{"name":"rm"}'`
  → refused.

## The compile error you will probably hit

```
error[E0597]: `jobs` does not live long enough
```

In `read`, `Ok((job.lines.lock().unwrap().clone(), running))` makes a
temporary lock guard in the function's last expression, and in Rust 2021
that temporary lives longer than the local `jobs`. Name the copy first:
`let lines = ...clone(); Ok((lines, running))`.

## Why it matters

This is T3 Code's core: one server owns processes, and every client
(web, desktop, phone) only sends commands and reads results. dry's engines that
run `claude` are the same thing, with the allowlist being dry's approvals.
