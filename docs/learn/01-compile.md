# Step 1: compile what is there (15 min)

**Idea:** the logic lives once, in `crates/core`. Each front end only
translates `view()` into its own drawing. One brain, many faces.

```sh
cd ~/Downloads/Dev/skeleton
cargo test
cargo run -p skeleton                                    # terminal: Tab moves, Enter presses, q quits
dx serve --package skeleton --platform web --port 8186   # browser: http://localhost:8186
```

**What you should see:** the same Greeting card (a title, a counter, two
buttons) in the terminal and in the browser.

**Read while it builds:** `crates/core/src/greeting.rs` (a state struct, a `Msg`
enum, `update`, `view`), then `crates/core/src/node.rs` (five element kinds:
the whole contract).

**The limitation to notice:** reload the browser tab and the count resets.
Open two tabs and each has its own count. Everything lives inside the page:
the whole world ships in the box. Step 2 moves it out.
