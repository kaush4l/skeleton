# Step 3: a session (25 min)

**Idea:** the server is one process for every caller (step 2's pid). A
session is how it tells them apart. On the first call it hands the caller an
id in a cookie, and the browser sends that cookie back on every later call.
The state lives on the server, in a map from each id to that caller's own
state.

Checked 2026-11-19: two cookie jars counted A 1, A 2, B 1, A 3.

## Type

In `apps/server/src/main.rs`, add a second button under `p { "{reply}" }`:

```rust
            button {
                onclick: move |_| async move {
                    match count().await {
                        Ok(r) => reply.set(r),
                        Err(e) => reply.set(format!("error: {e}")),
                    }
                },
                "Count on the server"
            }
```

Then at the bottom of the file:

```rust
// ---- Step 3: a session ----
//
// The server is one process for every caller. A session is how it tells them
// apart: on the first call it hands the caller an id in a cookie, and the
// browser sends that cookie back on every later call. The state lives on the
// server, in a map from each session's id to that caller's own state.

/// Every caller's state, keyed by session id. Only in the server program.
#[cfg(feature = "server")]
static SESSIONS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, u32>>> =
    std::sync::LazyLock::new(Default::default);

#[post("/api/count")]
async fn count() -> Result<String, ServerFnError> {
    use dioxus::fullstack::{http::header, FullstackContext, HeaderValue};
    let ctx = FullstackContext::current().ok_or_else(|| ServerFnError::new("no request"))?;
    // Who is calling? Read `sid=` from the Cookie header, if there is one.
    let sent = ctx.parts_mut().headers.get(header::COOKIE).and_then(|v| v.to_str().ok()).and_then(|c| {
        c.split(';').find_map(|kv| kv.trim().strip_prefix("sid=").map(str::to_string))
    });
    let sid = match sent {
        Some(id) => id,
        None => {
            // A new caller: make an id and ask the browser to keep it.
            let id = new_id();
            let cookie = format!("sid={id}; Path=/; HttpOnly; SameSite=Lax");
            ctx.add_response_header(header::SET_COOKIE, HeaderValue::from_str(&cookie).map_err(|e| ServerFnError::new(e.to_string()))?);
            id
        }
    };
    let mut all = SESSIONS.lock().unwrap();
    let n = {
        let n = all.entry(sid.clone()).or_insert(0);
        *n += 1;
        *n // copy the number out, so the borrow of `all` ends here
    };
    println!("server: session {sid} counted {n} ({} sessions in memory)", all.len());
    Ok(format!("session {sid}: count {n}"))
}

/// A hard-to-guess id from the standard library only. Good enough to learn
/// with; a real app uses a crypto random source (the `rand` crate).
#[cfg(feature = "server")]
fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    format!("{:016x}", h.finish())
}
```

## Run

```sh
dx serve --package skeleton-server --platform web --port 8186
```

## What you should see

- Click "Count on the server" a few times: `session <id>: count 1, 2, 3…`.
- Open a **private window** on the same URL. It has no cookie, so it gets a
  new id and its own count, starting at 1.
- Reload the normal window. The cookie comes back, and so does your count.
- Two callers from the command line, each with its own cookie jar:
  ```sh
  c(){ curl -s -b /tmp/$1 -c /tmp/$1 -X POST http://127.0.0.1:8186/api/count -H 'content-type: application/json' -d '{}'; echo; }
  c jarA; c jarA; c jarB; c jarA
  ```

## The compile error you will probably hit

```
error[E0502]: cannot borrow `all` as immutable because it is also borrowed as mutable
```

`entry(..).or_insert(0)` hands back a `&mut` into the map, and it lives
until its last use. Calling `all.len()` while it is still alive is two
borrows at once. The fix is in the code above: copy the number out inside
a block, so the `&mut` ends before you read the map again. This is Rust
enforcing what a game engine does by discipline: one writer at a time.

## The new limitation

Restart the server and every count is gone: they lived only in memory.
Memory also grows with every caller who ever visited. Step 4 fixes both.
