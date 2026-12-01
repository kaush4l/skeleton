# Step 4: namespaces, and the streaming trick (25 min)

**Idea:** a namespace is "where a name lives, so it cannot collide with
another". This step gives each session three of them:

| Namespace | Here |
|---|---|
| Code | `mod session` (file `session.rs`), compiled into the server program only |
| URL | the `/api/session/` route prefix |
| Disk | one folder per session: `state/<id>/count` |

**The GTA trick:** memory holds only the sessions that are near, meaning
those seen in the last 20 s. A quiet one is unloaded, and its folder stays.
When that caller comes back, it is loaded from the folder again. Memory
stays flat however many callers have ever come, and the world still feels
endless.

Checked 2026-11-19. Server log:
```
server: new session 141b…            server: 141b… counted 1, 2
server: unloaded 141b… (idle), its folder stays
server: new session f30f…            server: loaded 141b… from disk (count 2)
server: 141b… counted 3
```
A forged cookie `sid=../../etc` was refused and got a fresh id instead.

## Type

1. Create `apps/server/src/session.rs`:

```rust
//! Step 4: each caller's things live in their own namespace, and memory only
//! holds the callers who are near.
//!
//! - The namespace on disk is one folder per session: `state/<id>/count`.
//! - The namespace in code is this module: only the server program has it.
//! - The namespace in URLs is the `/api/session/` prefix.
//!
//! The streaming trick: a session idle for longer than `IDLE` is unloaded
//! from memory (its folder stays). When that caller comes back, its state is
//! loaded from the folder again. Memory stays flat however many callers have
//! ever visited, and the world still feels endless.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// How long a quiet session stays in memory. Short, so you can watch it go.
pub const IDLE: Duration = Duration::from_secs(20);

struct Live {
    count: u32,
    last_seen: Instant,
}

static LIVE: LazyLock<Mutex<HashMap<String, Live>>> = LazyLock::new(Default::default);

/// Where every session's folder lives: `$SKELETON_STATE`, else `./state`.
pub fn root() -> PathBuf {
    std::env::var_os("SKELETON_STATE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("state"))
}

/// The id came from a cookie, which anyone can type. It becomes a folder
/// name, so only accept exactly what `new_id` makes: 16 hex digits. Anything
/// else (`../../etc`, say) is refused instead of leaving the namespace.
pub fn valid(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Count one more for `id`, and return the new count.
pub fn count(id: &str) -> std::io::Result<u32> {
    let now = Instant::now();
    let mut live = LIVE.lock().unwrap();

    // Unload: drop every session that went quiet. Its folder stays on disk.
    live.retain(|sid, s| {
        let keep = now.duration_since(s.last_seen) < IDLE;
        if !keep {
            println!("server: unloaded {sid} (idle), its folder stays");
        }
        keep
    });

    // Load: a caller not in memory is read back from its folder, if it has one.
    if !live.contains_key(id) {
        let saved = std::fs::read_to_string(root().join(id).join("count")).ok().and_then(|s| s.trim().parse().ok());
        match saved {
            Some(n) => println!("server: loaded {id} from disk (count {n})"),
            None => println!("server: new session {id}"),
        }
        live.insert(id.to_string(), Live { count: saved.unwrap_or(0), last_seen: now });
    }

    let in_memory = live.len();
    let s = live.get_mut(id).expect("just inserted");
    s.count += 1;
    s.last_seen = now;
    let dir = root().join(id);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("count"), s.count.to_string())?;
    println!("server: {id} counted {} ({in_memory} in memory)", s.count);
    Ok(s.count)
}

/// A hard-to-guess id from the standard library only. Good enough to learn
/// with; a real app uses a crypto random source (the `rand` crate).
pub fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    format!("{:016x}", h.finish())
}
```

2. In `main.rs`, replace everything from `// ---- Step 3` to the end with:

```rust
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
```

## Run

```sh
SKELETON_STATE=/tmp/skel-state dx serve --package skeleton-server --platform web --port 8186
```

## What you should see

- Click a few times, then `ls /tmp/skel-state`: one folder per session, each
  holding a `count` file.
- Wait 20 s, then click from a **private window**. The log says
  `unloaded <your id> (idle)`.
- Click in your normal window again: `loaded <id> from disk (count N)`, and
  the count carries on.
- Stop and restart the server: counts survive, because they come from disk.
- The forged id from a terminal:
  ```sh
  curl -s -H 'Cookie: sid=../../etc' -X POST http://127.0.0.1:8186/api/session/count -H 'content-type: application/json' -d '{}'
  ```
  You get a new session, not a folder outside `state/`.

## Why `valid()` matters

The cookie is typed by the caller, and it becomes a folder name. Without
the check, `../` walks out of the namespace. dry does the same thing at
large scale: every engine is `state/<name>/`, and names are checked before
they become paths.

## You built dry's spine

| skeleton | dry |
|---|---|
| `crates/core` Greeting | `packages/core` Engine (owns the messages) |
| `ping` server fn | `packages/api` server functions on 8080 |
| cookie, then per-session state | `Session` (an instruction plus an `Engine`) per engine |
| `state/<id>/count`, idle unload | `state/<engine>/convo/messages.md`, and refocus dropping old turns |
