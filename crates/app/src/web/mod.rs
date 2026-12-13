//! The browser's own part of the app: its start, where its state is kept,
//! and the one function the page gets, `skeleton.call`. A browser gives a page
//! no folder, so the state is one SQLite database kept whole as one file,
//! `state.db`, in the browser's storage for this site (OPFS). It is read
//! once at the start; after each change its bytes are written.
//!
//! In run order: the page's loader fetches the `.wasm`, then calls `start`:
//! it opens `state.db`, starts the app with that store (`run`, as on the
//! desktop), and gives the page a `Skeleton`, kept as `window.skeleton`. Each
//! `skeleton.call` runs a tool on the store, shows the change, and saves it.

mod opfs;

use std::rc::Rc;

use gpui::{App, AsyncApp, Global, Window};
use serde_json::Value;
use skeleton_core::ui::{Call, Source};
use wasm_bindgen::convert::TryFromJsValue;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::js_sys::Promise;
use wasm_bindgen_futures::{JsFuture, future_to_promise, spawn_local};
use web_sys::console;

use crate::components::Kept;
use crate::store::{Restore, Saved, Sqlite, restore};
use crate::{StateSource, refused, reload, run, sent, tools};

/// The file the app's state is kept in.
pub const STATE_FILE: &str = "state.db";

/// What a `skeleton.call` adds to its answer when nothing is saved this visit.
const NOT_KEPT: &str = "not kept: nothing is saved this visit (the console says why)";

/// The page's way in, called once the `.wasm` has loaded: opens the state,
/// starts the app on it, and gives the page what `skeleton.call` goes through,
/// once the app runs. `page` is the page to show, `home` when left out.
#[wasm_bindgen]
pub async fn start(page: Option<String>) -> Result<Skeleton, JsValue> {
    // Panics and logs go to the browser's console.
    gpui_platform::web_init();
    ask_to_keep_storage();
    let opened = open_state(STATE_FILE).await;
    for note in &opened.notes {
        console::warn_1(&JsValue::from_str(note));
    }
    // GPUI starts the app later, once the GPU is set up, and calls
    // `on_ready` then: this promise carries the `Skeleton` made there back here.
    let ready = Promise::with_resolvers::<JsValue, JsValue>();
    let resolve = ready.resolve();
    let keep = opened.keep;
    let page = page.as_deref().map(Source::named).transpose().map_err(|problem| JsValue::from_str(&problem))?;
    run(StateSource::Kept(Rc::new(opened.store)), page, move |cx: &mut App| {
        cx.set_global(Calls { keep, last: Promise::resolve(&JsValue::UNDEFINED) });
        let skeleton = Skeleton { app: cx.to_async() };
        if let Err(problem) = resolve.call1(&JsValue::UNDEFINED, &JsValue::from(skeleton)) {
            console::error_2(&JsValue::from_str("the page was not given skeleton:"), &problem);
        }
    });
    let skeleton = JsFuture::from(ready.promise()).await?;
    Skeleton::try_from_js_value(skeleton)
}

/// Asks the browser to keep this site's storage when the disk runs short.
/// The answer is not waited for: Chrome and Safari decide by themselves,
/// Firefox asks the user.
fn ask_to_keep_storage() {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Err(problem) = window.navigator().storage().persist() {
        console::warn_2(&JsValue::from_str("the browser was not asked to keep storage:"), &problem);
    }
}

/// What the page holds once the app runs, as `window.skeleton`.
#[wasm_bindgen]
pub struct Skeleton {
    /// The running app, reached from outside GPUI's own calls.
    app: AsyncApp,
}

/// The calls made, by the page or by a press: one line for both.
struct Calls {
    /// Whether changes are saved to `state.db` (`Opened::keep`).
    keep: bool,
    /// The last call's promise. Each call waits for it, so calls run, and
    /// saves are written, one at a time in the order they came: the newest
    /// bytes are written last.
    last: Promise,
}

impl Global for Calls {}

#[wasm_bindgen]
impl Skeleton {
    /// Calls one tool with its arguments as JSON text, as `--call` does on
    /// the desktop, and shows the change. The promise gives the tool's text
    /// once the change is saved in `state.db`; it fails with the tool's
    /// refusal, or with why the save failed.
    pub fn call(&self, tool: &str, arguments: &str) -> Promise {
        let arguments = match serde_json::from_str(arguments) {
            Ok(arguments) => arguments,
            Err(e) => return Promise::reject(&JsValue::from_str(&format!("{tool}: the arguments are not JSON: {e}"))),
        };
        self.app.update(|cx| queue(tool, arguments, cx))
    }
}

/// A press's call. Its answer comes later, so this asks for the window again
/// then: to empty what was typed when it was taken, or to say why not.
pub fn press(call: Call, kept: Kept, arguments: Value, window: &Window, cx: &mut App) {
    let answer = queue(call.tool, arguments, cx);
    let (window, app) = (window.window_handle(), cx.to_async());
    spawn_local(async move {
        let answer = JsFuture::from(answer).await;
        // The window is gone only when the page is.
        let _ = app.update(|cx| {
            window.update(cx, |_, window, cx| match answer {
                Ok(_) => sent(&call, &kept, window, cx),
                Err(why) => refused(&why.as_string().unwrap_or_else(|| format!("{why:?}")), window, cx),
            })
        });
    });
}

/// Puts a call last in the line. Its promise gives what the tool says.
fn queue(tool: &str, arguments: Value, cx: &mut App) -> Promise {
    let app = cx.to_async();
    let calls = cx.global_mut::<Calls>();
    let call = future_to_promise(call_after(calls.last.clone(), app, calls.keep, tool.to_owned(), arguments));
    calls.last = call.clone();
    call
}

/// Waits for the call before, whatever it gave, then makes this one.
async fn call_after(before: Promise, app: AsyncApp, keep: bool, tool: String, arguments: Value) -> Result<JsValue, JsValue> {
    let _ = JsFuture::from(before).await;
    match call_one(&app, keep, &tool, arguments).await {
        Ok(said) => Ok(JsValue::from_str(&said)),
        Err(why) => Err(JsValue::from_str(&why)),
    }
}

/// One call: change the state and show it, then save it.
async fn call_one(app: &AsyncApp, keep: bool, tool: &str, arguments: Value) -> Result<String, String> {
    let (said, store) = app.update(|cx| change(cx, tool, arguments))?;
    if !keep {
        return Ok(format!("{said}\n{NOT_KEPT}"));
    }
    if let Err(why) = save(&store, STATE_FILE).await {
        let not_kept = format!("not kept: {why}");
        console::error_1(&JsValue::from_str(&format!("{tool}: {not_kept}")));
        return Err(not_kept);
    }
    Ok(said)
}

/// Runs the tool on the kept store and shows what it changed. Gives the
/// tool's text, and the store for the caller to save.
fn change(cx: &mut App, tool: &str, arguments: Value) -> Result<(String, Rc<Saved>), String> {
    let StateSource::Kept(store) = cx.try_global::<StateSource>().ok_or("the app runs with no state")?;
    let store = store.clone();
    let said = crate::with_store(cx, |store| tools::call(store, tool, arguments))??;
    if let Err(problem) = reload(cx) {
        console::warn_1(&JsValue::from_str(&format!("the change is not shown: {problem}")));
    }
    Ok((said, store))
}

/// Writes the store's bytes as `file` when anything changed since they were
/// last taken. A failed write marks them again, so the next save tries
/// again: a later call never says done while the file lacks a change.
async fn save(store: &Saved, file: &str) -> Result<(), String> {
    let Some(bytes) = store.take_unsaved()? else {
        return Ok(());
    };
    if let Err(why) = opfs::write(file, &bytes).await {
        store.mark_unsaved();
        return Err(why);
    }
    console::log_1(&JsValue::from_str(&format!("{file} saved: {} bytes", bytes.len())));
    Ok(())
}

/// The state a start opened, and how to treat it.
pub struct Opened {
    /// The documents, in memory.
    pub store: Saved,
    /// Whether changes are written back to the file. `false` when the
    /// storage could not be reached, or when a broken file could not be
    /// copied aside, since writing would then lose it.
    pub keep: bool,
    /// What went wrong, one line each, for the page to show.
    pub notes: Vec<String>,
}

/// Opens the state kept in `file`. It never fails: whatever happens, the app
/// gets a store and runs, on its defaults when nothing could be read.
pub async fn open_state(file: &str) -> Opened {
    match restore(opfs::read(file).await) {
        Restore::Fresh => Opened { store: fresh(), keep: true, notes: Vec::new() },
        Restore::Restored(database) => Opened { store: Saved::new(database), keep: true, notes: Vec::new() },
        Restore::Unreadable { bytes, problem } => set_aside(file, &bytes, &problem).await,
        Restore::Unreachable(problem) => Opened {
            store: fresh(),
            keep: false,
            notes: vec![format!("{file} could not be reached, so nothing is kept this visit: {problem}")],
        },
    }
}

/// A file that is not a database is copied to `{file}.unreadable` before
/// anything can write over it. The new state is kept only if the copy was
/// made, so the old file is never lost.
async fn set_aside(file: &str, bytes: &[u8], problem: &str) -> Opened {
    let copy = format!("{file}.unreadable");
    match opfs::write(&copy, bytes).await {
        Ok(()) => Opened {
            store: fresh(),
            keep: true,
            notes: vec![format!("{file} is not a database ({problem}); it was copied to {copy}, and the app starts from its defaults")],
        },
        Err(why) => Opened {
            store: fresh(),
            keep: false,
            notes: vec![format!(
                "{file} is not a database ({problem}) and could not be copied aside ({why}), so nothing is kept this visit"
            )],
        },
    }
}

/// An empty store: the app's defaults, nothing chosen yet.
fn fresh() -> Saved {
    Saved::new(Sqlite::in_memory())
}

// Tests in a real browser (headless Chrome, `cargo test-browser`). All share
// the test page's storage, so each uses a file name of its own.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use serde_json::{Value, json};
    use wasm_bindgen_futures::js_sys::{Object, Reflect, global};
    use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

    wasm_bindgen_test_configure!(run_in_browser);

    #[wasm_bindgen_test]
    async fn bytes_written_read_back() {
        opfs::write("t-bytes", &[1, 2, 3]).await.unwrap();
        assert_eq!(opfs::read("t-bytes").await.unwrap(), Some(vec![1, 2, 3]));
    }

    #[wasm_bindgen_test]
    async fn a_missing_file_is_nothing_not_a_failure() {
        assert_eq!(opfs::read("t-never").await.unwrap(), None);
    }

    #[wasm_bindgen_test]
    async fn a_file_that_is_not_a_database_is_set_aside_and_kept() {
        opfs::write("t-junk.db", b"junk").await.unwrap();
        let opened = open_state("t-junk.db").await;
        assert!(opened.keep && opened.store.read("preferences").is_none() && !opened.notes.is_empty());
        assert_eq!(opfs::read("t-junk.db.unreadable").await.unwrap(), Some(b"junk".to_vec()));
        assert_eq!(opfs::read("t-junk.db").await.unwrap(), Some(b"junk".to_vec()));
    }

    #[wasm_bindgen_test]
    async fn a_saved_change_is_there_when_opened_again() {
        let tree = json!({ "look": { "theme": "Cat" } });
        let opened = open_state("t-keep.db").await;
        opened.store.write("preferences", None, &tree, &Value::Null).unwrap();
        opfs::write("t-keep.db", &opened.store.take_unsaved().unwrap().unwrap()).await.unwrap();
        assert_eq!(open_state("t-keep.db").await.store.read("preferences").unwrap().tree, tree);
    }

    #[wasm_bindgen_test]
    async fn a_page_without_storage_starts_on_defaults_and_keeps_nothing() {
        // A page on plain http to another machine's address has no
        // `navigator.storage`. It is hidden here, and put back after.
        let navigator: Object = web_sys::window().unwrap().navigator().unchecked_into();
        let hidden = Object::new();
        Reflect::set(&hidden, &"value".into(), &JsValue::UNDEFINED).unwrap();
        Reflect::set(&hidden, &"configurable".into(), &JsValue::TRUE).unwrap();
        Object::define_property(&navigator, &"storage".into(), &hidden);
        let opened = open_state("t-nostorage.db").await;
        Reflect::delete_property(&navigator, &"storage".into()).unwrap();
        assert!(!opened.keep && opened.store.read("preferences").is_none() && !opened.notes.is_empty());
    }

    #[wasm_bindgen_test]
    async fn a_browser_that_cannot_write_files_says_so() {
        // Safari before 26 has no `createWritable`. It is hidden here, and
        // put back after.
        let class = Reflect::get(&global(), &"FileSystemFileHandle".into()).unwrap();
        let prototype: Object = Reflect::get(&class, &"prototype".into()).unwrap().unchecked_into();
        let writer = Reflect::get(&prototype, &"createWritable".into()).unwrap();
        Reflect::delete_property(&prototype, &"createWritable".into()).unwrap();
        let wrote = opfs::write("t-nowriter", &[1]).await;
        Reflect::set(&prototype, &"createWritable".into(), &writer).unwrap();
        assert!(wrote.is_err_and(|why| why.contains("cannot write")));
    }

    #[wasm_bindgen_test]
    async fn a_failed_save_is_tried_again_by_the_next_save() {
        let opened = open_state("t-retry.db").await;
        opened.store.write("preferences", None, &json!({ "look": { "theme": "Cat" } }), &Value::Null).unwrap();
        // The browser refuses a file name with "/", so this save fails.
        assert!(save(&opened.store, "t-retry/refused").await.is_err());
        save(&opened.store, "t-retry.db").await.unwrap();
        assert!(open_state("t-retry.db").await.store.read("preferences").is_some());
    }
}
