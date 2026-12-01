# Step 2: a server (25 min)

**Idea:** a server is one program, listening on one port, that sends each URL
path to a function. Step 1's page carried the whole world in the box. Now the
world lives on the server, and the page asks for the piece it needs.

Checked 2026-11-19 with dx 0.7.10 / dioxus 0.7.10: both builds compile with no
warnings, `curl` gets an answer, and the server logs the click.

## 1. Tell the workspace about a new app

In the root `Cargo.toml`, add one line to `members`, under `"apps/skeleton",`:

```toml
    "apps/server",
```

## 2. `apps/server/Cargo.toml`

```toml
[package]
name = "skeleton-server"
version.workspace = true
edition.workspace = true

[dependencies]
skeleton-dioxus = { workspace = true }
# `fullstack` is what makes dx build two programs: the wasm page and the server.
dioxus = { workspace = true, features = ["fullstack"] }

[features]
# dx turns on `web` for the browser build and `server` for the server build.
web = ["dioxus/web", "skeleton-dioxus/web"]
server = ["dioxus/server"]
```

## 3. `apps/server/src/main.rs`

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
            p { "{reply}" }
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
```

## 4. Run it

```sh
dx serve --package skeleton-server --platform web --port 8186
```

dx sees `fullstack` and builds **two programs** from this one file:
- the browser program (`--features web`, wasm): it draws the page, and `ping`
  inside it is only a stub that sends a POST;
- the server program (`--features server`, native): it runs `ping`'s body.

## What you should see

1. Open http://localhost:8186. You get the Greeting card, and below it an
   "Ask the server" button.
2. Click it. The page shows `pong from server process <pid>`, and the dx
   terminal prints `server: got a click from browser`.
3. In another terminal:
   ```sh
   curl -X POST http://127.0.0.1:8186/api/ping -H 'content-type: application/json' -d '{"from":"curl"}'
   ```
   You get the same pong, from the same pid, with no browser involved.
   The function is just a URL.

## Why it matters

The pid is the server process. Every tab and every curl talks to that one
process. That is why step 3 is needed: right now it cannot tell callers apart.

## Still true after this step

- `cargo run -p skeleton` and the other three commands are untouched, because
  this is a new crate.
- `skeleton-core` still has no dependencies.
