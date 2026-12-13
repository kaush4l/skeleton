//! skeleton: the app. One window showing the main page: the skeleton that `ui/`
//! lays out, built in, then what the page file places on it.
//!
//! The app keeps its own state in `state/`, in the folder it starts from:
//! the themes it makes in `state/themes/`, in `state/preferences.md`
//! which theme and variation it shows, and in `state/page.md` what the
//! page shows (Markdown, so a person reads them as they are). The themes
//! in `themes/` (the default and the others) are built in. State is what
//! survives a restart: the app reads it at start and when refreshed
//! (cmd-R; ctrl-R off macOS; either in the browser), and does not watch it.
//!
//! The app runs on the desktop and in a browser, one `run` for both; only
//! where state comes from differs (`StateSource`). In a browser there is no
//! folder: state is one database the browser keeps, `state.db`, and the
//! page starts the app (`web::start`). A browser has no terminal, so the
//! page gets one function instead of the flags below, `skeleton.call(tool,
//! json)`: the same tools, on the kept store, saved once each change is
//! made. The terminal flags are the desktop's only.
//!
//! The page list in the frame opens a page of `ui/pages/`, and the choice is
//! kept; `skeleton --page gallery` (in a browser, `?page=gallery`) opens on
//! one at the start. The gallery has every element, in every look.
//! `skeleton --check` lays every page out in every theme and variation at
//! five widths, says any element that leaves the window, and quits.
//! `skeleton --tools` prints the tools, described as MCP lists them, and quits.
//! `skeleton --call <tool> '<json arguments>'` calls one on `state/`, the way an
//! agent will, prints what it says, and quits.
//! `skeleton --copy-to sqlite` copies every document from the files in `state/`
//! into the database `state/state.db`, which the app then keeps state in;
//! `skeleton --copy-to files` copies them back (delete the database to use them).
//!
//! What the window shows is read from `state/` by one step, `state::load`:
//! at start and on a refresh (`reload`). A `--call` runs in a process of
//! its own, so an open window shows what it changed at the next refresh.
//!
//! The modules, each one job: `state` reads and writes the state folder;
//! `bridge` takes our look to GPUI and the library; `background` is the
//! picture behind the page, and its frosted copy; `view` draws the page;
//! `elements` are what the skeleton in `ui/` is made of; `components` are
//! what state places on the page; `tools` are what an agent may do;
//! `describe` describes both the way MCP describes a tool; `store` keeps
//! documents (files, a database); `fonts` are what the text is drawn in.

mod background;
mod book;
mod bridge;
mod components;
mod describe;
mod elements;
mod fonts;
mod frame;
mod glass;
mod live;
mod motion;
mod refresher;
mod state;
mod store;
mod tools;
mod view;
// The browser's own: its storage, and later its start.
#[cfg(target_family = "wasm")]
mod web;

#[cfg(not(target_family = "wasm"))]
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{App, AppContext, Bounds, Global, KeyBinding, TitlebarOptions, Window, WindowBounds, WindowOptions, actions, point, px, size};
use gpui_component::input::InputState;
use gpui_component::notification::Notification;
use gpui_component::{Root, WindowExt};
use serde_json::Value;
#[cfg(not(target_family = "wasm"))]
use serde_json::json;
use skeleton_core::ui::{Call, Given, Source};

use crate::components::Kept;
#[cfg(target_family = "wasm")]
use crate::store::Saved;

// The app's own actions (Java: command objects a key or a menu triggers).
actions!(
    skeleton,
    [
        /// Read the state, the themes and the installed fonts again, and show them.
        Refresh
    ]
);

/// The keys that refresh: the platform's command key with R. In a browser
/// both: the page may be on any OS, and which keys GPUI calls `cmd` is set
/// when the app is built, not by the machine the page runs on.
const REFRESH_KEYS: &[&str] = if cfg!(target_family = "wasm") {
    &["cmd-r", "ctrl-r"]
} else if cfg!(target_os = "macos") {
    &["cmd-r"]
} else {
    &["ctrl-r"]
};

/// Where the app's state comes from, set once at the start (Java: a sealed
/// interface with one record per target). Each target builds only its own.
pub enum StateSource {
    /// The desktop's: a folder, opened again at each refresh, so what a
    /// `--call` changed there shows.
    #[cfg(not(target_family = "wasm"))]
    Folder(PathBuf),
    /// The browser's: the store read at the start and kept in memory; its
    /// changes are written to the browser's storage as they happen.
    #[cfg(target_family = "wasm")]
    Kept(Rc<Saved>),
}

impl Global for StateSource {}

#[cfg(not(target_family = "wasm"))]
fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.first().map(String::as_str) {
        Some("--tools") => {
            let list = json!({ "tools": tools::list() });
            println!("{}", serde_json::to_string_pretty(&list).expect("a description is JSON"));
            return;
        }
        Some("--call") => std::process::exit(call_from_terminal(&arguments[1..])),
        Some("--copy-to") => std::process::exit(copy_from_terminal(&arguments[1..])),
        _ => {}
    }

    let check = arguments == ["--check"];
    // No page named: the one the preferences pick, as a click left them.
    let named = match arguments.iter().map(String::as_str).collect::<Vec<&str>>()[..] {
        [] => None,
        ["--check"] => Some("gallery"),
        ["--page", name] => Some(name),
        _ => {
            eprintln!("usage: skeleton [--page <name> | --check | --tools | --call ... | --copy-to ...]");
            std::process::exit(2);
        }
    };
    let page = named.map(|named| {
        Source::named(named).unwrap_or_else(|problem| {
            eprintln!("{problem}");
            std::process::exit(2);
        })
    });
    run(StateSource::Folder(PathBuf::from(state::FOLDER)), page, move |cx| {
        if check {
            // Once the window is open: that is the next thing the app does.
            cx.spawn(async |cx| cx.update(draw_in_every_theme)).detach();
        }
    });
}

/// The widths `--check` lays every page out at: a wide desktop window, a
/// laptop's, a tablet's, a narrow window, a phone's.
#[cfg(not(target_family = "wasm"))]
const CHECK_WIDTHS: [f32; 5] = [1280., 1024., 768., 600., 375.];

/// Draw every page in every theme and every variation, at each of
/// `CHECK_WIDTHS`, then quit. An element that cannot be drawn panics; one
/// whose box leaves the work canvas across is said, with its page, theme,
/// variation and width; either way the exit code says so. It only looks:
/// nothing is kept.
#[cfg(not(target_family = "wasm"))]
fn draw_in_every_theme(cx: &mut App) {
    let Some(window) = cx.windows().first().copied() else {
        eprintln!("no window opened, so nothing was drawn");
        std::process::exit(1);
    };
    let store = match cx.global::<StateSource>() {
        StateSource::Folder(folder) => state::open(folder),
    };
    let store = store.unwrap_or_else(|problem| {
        eprintln!("state not opened: {problem}");
        std::process::exit(1);
    });
    let page = cx.global::<view::CurrentPage>().0.clone();
    let mut outside: Vec<String> = Vec::new();
    let (mut drawn, mut measured) = (0, 0);
    for source in skeleton_core::ui::SOURCES {
        cx.set_global(view::CurrentSource(source));
        cx.set_global(view::CurrentPage(if source.name == "home" { page.clone() } else { skeleton_core::Page::default() }));
        let themes = cx.global::<bridge::CurrentLook>().0.themes.len();
        for theme in 0..themes {
            let variations = cx.global::<bridge::CurrentLook>().0.themes[theme].variations().len();
            for variation in 0..variations {
                let look = &mut cx.global_mut::<bridge::CurrentLook>().0;
                (look.theme, look.variation) = (theme, variation);
                let shown = format!("{}, {}, {}", source.name, look.current().name, look.variation_name());
                let data = state::shown_data(store.as_ref(), look, &mut Vec::new());
                cx.set_global(view::CurrentSkeleton(Rc::new(source.fill(&data))));
                bridge::apply(cx);
                let margin = cx.global::<bridge::CurrentLook>().0.size(skeleton_core::id::SPACE_MARGIN);
                for width in CHECK_WIDTHS {
                    cx.set_global(view::Probe { width, boxes: Vec::new(), holders: Vec::new() });
                    let result = window.update(cx, |_, window, cx| {
                        window.refresh();
                        window.draw(cx).clear(cx);
                    });
                    if let Err(problem) = result {
                        eprintln!("{shown}, {width}: not drawn: {problem}");
                        std::process::exit(1);
                    }
                    let probe = cx.remove_global::<view::Probe>();
                    measured += probe.boxes.len();
                    outside.extend(
                        leaving(&probe.boxes, margin, width).into_iter().map(|id| format!("{shown}, {width} px: {id} leaves the canvas")),
                    );
                    outside.extend(
                        unheld(&probe.boxes, &probe.holders).into_iter().map(|id| format!("{shown}, {width} px: {id} leaves its column")),
                    );
                    drawn += 1;
                }
            }
            println!(
                "drawn: {}, {} at {} widths",
                source.name,
                cx.global::<bridge::CurrentLook>().0.themes[theme].name,
                CHECK_WIDTHS.len()
            );
        }
    }
    for line in &outside {
        eprintln!("{line}");
    }
    println!("{drawn} layouts drawn, {measured} element boxes measured; {} left the canvas", outside.len());
    if measured == 0 {
        eprintln!("no element box was measured, so nothing was checked");
        std::process::exit(1);
    }
    std::process::exit(if outside.is_empty() { 0 } else { 1 });
}

/// The ids of the boxes that reach past the work canvas across: it runs
/// from `margin` to `width - margin`. Half a pixel either way is rounding.
/// Each id once, in the order first found.
/// The ids of the boxes that lie inside none of `holders` across (the
/// columns and rows): one that reaches past its column into the next, or
/// is cut off at its edge. Half a pixel either way is rounding. Each id
/// once, in the order first found.
#[cfg(not(target_family = "wasm"))]
fn unheld(boxes: &[(String, gpui::Bounds<gpui::Pixels>)], holders: &[gpui::Bounds<gpui::Pixels>]) -> Vec<String> {
    let inside = |bounds: &gpui::Bounds<gpui::Pixels>, holder: &gpui::Bounds<gpui::Pixels>| {
        f32::from(bounds.left()) >= f32::from(holder.left()) - 0.5 && f32::from(bounds.right()) <= f32::from(holder.right()) + 0.5
    };
    let mut ids: Vec<String> = Vec::new();
    for (id, bounds) in boxes {
        if !holders.iter().any(|holder| inside(bounds, holder)) && !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    ids
}

#[cfg(not(target_family = "wasm"))]
fn leaving(boxes: &[(String, gpui::Bounds<gpui::Pixels>)], margin: f32, width: f32) -> Vec<String> {
    let (left, right) = (margin - 0.5, width - margin + 0.5);
    let mut ids: Vec<String> = Vec::new();
    for (id, bounds) in boxes {
        let (from, to) = (f32::from(bounds.left()), f32::from(bounds.right()));
        if (from < left || to > right) && !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    ids
}

/// In a browser the page starts the app, through `web`; loading the
/// program alone does nothing.
#[cfg(target_family = "wasm")]
fn main() {}

/// Start the app with its state from `source`: one start for the desktop
/// and the browser. `page` is the one it opens on, when one is asked for;
/// otherwise the preferences pick it, and a click changes it. `on_ready` runs once state
/// is shown and the keys are bound, just before the window opens.
pub fn run(source: StateSource, page: Option<&'static Source>, on_ready: impl FnOnce(&mut App) + 'static) {
    // Start GPUI for this platform; `run` takes over the main thread until the app quits.
    gpui_platform::application().with_assets(elements::Icons).run(move |cx: &mut App| {
        // gpui-component must be set up once before any of its components.
        gpui_component::init(cx);
        // The font the app carries, before anything is drawn in it.
        fonts::load(cx);
        // Where state comes from, before anything reads it.
        cx.set_global(source);
        cx.set_global(view::Asked(page));
        // Reduced motion, if the system asks for it, before anything moves.
        motion::follow_system(cx);

        // The router's cache, and what keeps it filled, before state is read.
        refresher::start(cx);
        // Read state and show it, as a refresh does. State that cannot be
        // opened at all stops the start: there would be nothing to show.
        if let Err(problem) = reload(cx) {
            eprintln!("state not opened: {problem}");
            std::process::exit(1);
        }
        cx.bind_keys(REFRESH_KEYS.iter().map(|keys| KeyBinding::new(keys, Refresh, None)));
        cx.on_action(|_: &Refresh, cx: &mut App| {
            if let Err(problem) = reload(cx) {
                report(&format!("state not read again, so nothing changes: {problem}"));
            }
        });
        on_ready(cx);

        // The window's buttons sit in the work canvas's header, 14 px in
        // from its corner. Placed once, as the window opens: a theme that
        // changes the margin later moves the canvas, and the buttons only
        // at the next start (the platform takes their place at opening).
        let buttons = cx.global::<bridge::CurrentLook>().0.size(skeleton_core::id::SPACE_MARGIN) + 14.;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1120.), px(860.)), cx))),
            // The page draws under the title bar; the window's buttons stay.
            titlebar: Some(TitlebarOptions {
                title: Some("skeleton".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(buttons), px(buttons))),
            }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let view = cx.new(|_| view::Main::default());
            // gpui-component's components need its `Root` as the window's top view, wrapping ours.
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("open the window");

        // Closing the window quits the app.
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        // Bring the app to the front.
        cx.activate(true);
    });
}

/// Call one tool on `state/` from the terminal: `<tool> '<json arguments>'`,
/// the arguments `{}` when left out. Prints what it says; the exit code is 0
/// when it did it, 1 when it refused, 2 when it was not called right.
#[cfg(not(target_family = "wasm"))]
fn call_from_terminal(arguments: &[String]) -> i32 {
    let (name, json) = match arguments {
        [name] => (name, "{}"),
        [name, json] => (name, json.as_str()),
        _ => {
            eprintln!("usage: skeleton --call <tool> '<json arguments>'");
            return 2;
        }
    };
    let arguments: Value = match serde_json::from_str(json) {
        Ok(arguments) => arguments,
        Err(e) => {
            eprintln!("{name}: the arguments are not JSON: {e}");
            return 2;
        }
    };
    let store = match state::open(Path::new(state::FOLDER)) {
        Ok(store) => store,
        Err(problem) => {
            eprintln!("{problem}");
            return 1;
        }
    };
    match tools::call(store.as_ref(), name, arguments) {
        Ok(said) => {
            println!("{said}");
            0
        }
        Err(problem) => {
            eprintln!("{problem}");
            1
        }
    }
}

/// Copy every document between the files in `state/` and the database
/// `state/state.db`: `sqlite` (files into the database, made if it is not
/// there) or `files` (the database into files). Prints how many; the exit
/// code is as for `--call`.
#[cfg(not(target_family = "wasm"))]
fn copy_from_terminal(arguments: &[String]) -> i32 {
    let root = Path::new(state::FOLDER);
    let database = root.join(state::DATABASE);
    let files = store::Files::new(root);
    let copied = match arguments {
        [to] if to == "sqlite" => store::Sqlite::open(&database).and_then(|to| state::copy(&files, &to)),
        [to] if to == "files" && database.is_file() => store::Sqlite::open(&database).and_then(|from| state::copy(&from, &files)),
        [to] if to == "files" => Err(format!("{}: no database to copy from", database.display())),
        _ => {
            eprintln!("usage: skeleton --copy-to sqlite|files");
            return 2;
        }
    };
    match copied {
        Ok(count) => {
            println!("{count} documents and pictures copied to {}", arguments[0]);
            0
        }
        Err(problem) => {
            eprintln!("{problem}");
            1
        }
    }
}

/// What a press does: the tool is called on the kept state, as an agent's
/// call is, and the window shows what changed. A refusal changes nothing, and the window
/// says why. `kept` has what is typed, for a call that sends it.
pub fn press(call: Call, kept: &Kept, window: &mut Window, cx: &mut App) {
    let arguments = arguments(&call.with, &|id| typed(id, kept, cx));
    #[cfg(not(target_family = "wasm"))]
    match call_and_show(call.tool, arguments, cx) {
        Ok(()) => sent(&call, kept, window, cx),
        Err(problem) => refused(&problem, window, cx),
    }
    // In a browser a call waits for the one before, and is saved.
    #[cfg(target_family = "wasm")]
    web::press(call, kept.clone(), arguments, window, cx);
}

/// What is typed in the input with this id; nothing, before it is drawn.
fn typed(id: &str, kept: &Kept, cx: &App) -> String {
    kept.find::<InputState>(id).map(|input| input.read(cx).value().to_string()).unwrap_or_default()
}

/// A press was taken: the inputs it sent are empty again, and the dialog
/// it was in, if any, closes.
fn sent(call: &Call, kept: &Kept, window: &mut Window, cx: &mut App) {
    for input in inputs(&call.with).into_iter().filter_map(|id| kept.find::<InputState>(id)) {
        input.update(cx, |input, cx| input.set_value("", window, cx));
    }
    if window.has_active_dialog(cx) {
        window.close_dialog(cx);
    }
}

/// The inputs whose words are sent.
fn inputs<'a>(with: &'a [(&'static str, Given)]) -> Vec<&'a str> {
    with.iter()
        .flat_map(|(_, given)| match given {
            Given::Words(_) => Vec::new(),
            Given::Typed(id) => vec![&**id],
            Given::Lines(lines) => inputs(lines),
        })
        .collect()
}

/// Say in the window why a press did nothing.
fn refused(problem: &str, window: &mut Window, cx: &mut App) {
    report(problem);
    window.push_notification(Notification::error(problem.to_string()), cx);
}

/// What a call on a page is called with, as a tool takes it. `typed` gives
/// the words in an input.
fn arguments(with: &[(&str, Given)], typed: &dyn Fn(&str) -> String) -> Value {
    let value = |given: &Given| match given {
        Given::Words(words) => Value::from(&**words),
        Given::Typed(id) => Value::from(typed(id)),
        Given::Lines(lines) => arguments(lines, typed),
    };
    with.iter().map(|(name, given)| (name.to_string(), value(given))).collect()
}

/// Call a tool on the state folder, and show what changed.
#[cfg(not(target_family = "wasm"))]
fn call_and_show(tool: &str, arguments: Value, cx: &mut App) -> Result<(), String> {
    with_store(cx, |store| tools::call(store, tool, arguments))??;
    reload(cx)
}

/// Read state again and show it: take the store from the state's source
/// (on the desktop, open the folder: its database, if one is there now),
/// read every document and the fonts installed now, swap the look and the
/// page every view reads from, make the background the look asks for (only
/// when its picture or blur changed), then copy the look into the
/// library's theme, which redraws every window. At start and on a refresh. Fails,
/// changing nothing, only when the store cannot be opened.
pub fn reload(cx: &mut App) -> Result<(), String> {
    let system = bridge::system_variation(cx);
    let loaded = with_store(cx, |store| state::load_as(store, &fonts::installed(), system))?;
    // Each note once: a reload (a theme picked, a file changed) reads the
    // same state again, and saying the same note again only buries new ones.
    let said = cx.try_global::<Said>().map(|said| said.0.clone()).unwrap_or_default();
    for note in loaded.notes.iter().filter(|note| !said.contains(note)) {
        report(&format!("state: {note}"));
    }
    cx.set_global(Said(loaded.notes.clone()));
    cx.set_global(bridge::CurrentLook(loaded.look));
    // The page asked for at the start, once; then the one the preferences
    // pick (a click on the page list picks it); else home.
    let asked = cx.try_global::<view::Asked>().and_then(|asked| asked.0);
    cx.set_global(view::Asked(None));
    let home = Source::named(state::HOME).expect("the build makes sure home is a page");
    let source = asked.or(loaded.shown).unwrap_or(home);
    cx.set_global(view::CurrentSource(source));
    // What state places goes on the main page; another page shows as it is.
    cx.set_global(view::CurrentSkeleton(Rc::new(source.fill(&loaded.data))));
    let home = source.name == "home";
    cx.set_global(view::CurrentPage(if home { loaded.page } else { skeleton_core::Page::default() }));
    // The background first: copying the look into the library redraws every
    // window, and the redraw then shows the new picture too.
    background::apply(cx, loaded.background);
    bridge::apply(cx);
    Ok(())
}

/// Run `work` on the app's own store: on the desktop the state folder,
/// opened now (its database, if one is there now); in a browser the store
/// kept in memory.
pub fn with_own_store<T>(cx: &App, work: impl FnOnce(&dyn store::Store) -> T) -> Result<T, String> {
    match cx.try_global::<StateSource>().ok_or("the app was started with no state source")? {
        #[cfg(not(target_family = "wasm"))]
        StateSource::Folder(folder) => Ok(work(state::open(folder)?.as_ref())),
        #[cfg(target_family = "wasm")]
        StateSource::Kept(store) => Ok(work(store.as_ref())),
    }
}

/// Run `work` on the store everything reads and every tool writes: the
/// app's own, with the router's places over it (store/remote.rs).
pub fn with_store<T>(cx: &App, work: impl FnOnce(&dyn store::Store) -> T) -> Result<T, String> {
    let router = cx.try_global::<refresher::Router>().map(|router| router.0.clone()).unwrap_or_default();
    with_own_store(cx, |own| work(&store::Remote { own, router: &router }))
}

/// The notes the last reload said, so the next says only new ones.
struct Said(Vec<String>);

impl Global for Said {}

/// A line for the person running the app: the terminal on the desktop;
/// the browser's console in a browser, where nothing reads stderr.
pub fn report(line: &str) {
    #[cfg(not(target_family = "wasm"))]
    eprintln!("{line}");
    #[cfg(target_family = "wasm")]
    web_sys::console::warn_1(&line.into());
}

// They use the disk or the OS, so they run on the desktop only.
#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use crate::state::Loaded;
    use crate::store::Files;

    fn load(store: &Files) -> Loaded {
        state::load(store, &fonts::installed())
    }

    /// The check says a box that reaches past the canvas on either side,
    /// once, and lets rounding pass.
    #[test]
    fn a_box_past_the_canvas_is_said_once() {
        let at = |id: &str, left: f32, width: f32| {
            (id.to_string(), gpui::Bounds::new(gpui::point(gpui::px(left), gpui::px(0.)), gpui::size(gpui::px(width), gpui::px(10.))))
        };
        let boxes =
            [at("inside", 12., 351.), at("rounded", 11.6, 351.8), at("wide", 12., 400.), at("left", 4., 20.), at("wide", 12., 401.)];
        assert_eq!(leaving(&boxes, 12., 375.), ["wide", "left"]);
        // Inside the canvas, but past the column it is drawn in.
        let column = gpui::Bounds::new(gpui::point(gpui::px(12.), gpui::px(0.)), gpui::size(gpui::px(200.), gpui::px(10.)));
        assert_eq!(unheld(&[at("in", 20., 100.), at("across", 150., 100.)], &[column]), ["across"]);
    }

    /// What a click (or an agent) does through the file: set_preferences
    /// keeps the choice in preferences.toml, and load shows it. A refused
    /// call leaves the file as it was.
    #[test]
    fn set_preferences_keeps_the_choice_and_load_shows_it() {
        let root = std::env::temp_dir().join(format!("skeleton-preferences-{}", std::process::id()));
        let store = Files::new(&root);
        let set = |arguments: Value| tools::call(&store, "set_preferences", arguments);
        let shown = |loaded: Loaded| (loaded.look.current().name.clone(), loaded.look.variation_name().to_string(), loaded.notes);

        // Nothing kept yet: built in, and asking writes nothing.
        let built_in = (set(json!({})), shown(load(&store)), root.join("preferences.md").exists());
        let picked = set(json!({ "theme": "Terminal", "variation": "dark" }));
        let kept = std::fs::read_to_string(root.join("preferences.md")).unwrap();
        let after_pick = shown(load(&store));
        // Only what is given changes.
        let lighter = (set(json!({ "variation": "light" })), shown(load(&store)));
        let before_refusal = std::fs::read_to_string(root.join("preferences.md")).unwrap();
        let refused = set(json!({ "theme": "Nowhere", "variation": "dark" }));
        let after_refusal = std::fs::read_to_string(root.join("preferences.md")).unwrap();
        std::fs::remove_dir_all(&root).unwrap();

        assert_eq!(built_in, (Ok("showing home in Default, light, in Amarante".into()), ("Default".into(), "light".into(), vec![]), false));
        assert_eq!(picked, Ok("showing home in Terminal, dark, in Amarante".into()));
        assert!(kept.ends_with("\n## look\n- theme: Terminal\n- variation: dark\n<!-- - font: Amarante -->\n"), "{kept}");
        assert_eq!(after_pick, ("Terminal".into(), "dark".into(), vec![]));
        assert_eq!(lighter, (Ok("showing home in Terminal, light, in Amarante".into()), ("Terminal".into(), "light".into(), vec![])));
        assert_eq!(refused, Err("Nowhere: no theme by that name (Default, Abyss, Admin, Bolt, Cat, Corporate, Cosmic, Terminal)".into()));
        assert_eq!(after_refusal, before_refusal);
    }

    /// Every button on every page: what its press calls is a tool the app
    /// has, given what that tool takes. Each is called, on a state of its own.
    #[test]
    fn every_call_a_page_makes_is_one_a_tool_takes() {
        let root = std::env::temp_dir().join(format!("skeleton-press-{}", std::process::id()));
        let store = Files::new(&root);
        // A component's are made for a record, so one is there: a saved one,
        // the first of each place that ships records (a tile's button names
        // its page), and the first of each live place, as the app fills it. A call
        // passes when it passes for one of them: each component is given
        // only the records of its own object.
        let saved = skeleton_core::Record { id: "one".to_string(), values: vec![("title".to_string(), "One".to_string())] };
        let look = skeleton_core::Look::new(skeleton_core::Theme::built_in());
        let data = skeleton_core::ui::Data::default();
        let live = skeleton_core::ui::PLACES
            .iter()
            .filter(|place| place.live)
            .filter_map(|place| live::records(place, &look, &data, &store).into_iter().next());
        let shipped_data = skeleton_core::ui::Data::new(|_| Vec::new());
        let shipped: Vec<skeleton_core::Record> = skeleton_core::ui::PLACES
            .iter()
            .filter(|place| !place.live)
            .filter_map(|place| shipped_data.records(place.name).first().cloned())
            .collect();
        let live = shipped.into_iter().chain(live);
        let mut refused: Vec<(String, Vec<String>)> = Vec::new();
        // A router is connected, so what a press asks of it waits to be sent.
        let router = std::sync::Mutex::new(store::RouterCache { address: Some("http://127.0.0.1:8088".to_string()), ..Default::default() });
        let remote = store::Remote { own: &store, router: &router };
        for record in std::iter::once(saved).chain(live) {
            for (id, made) in skeleton_core::ui::calls("in a component", &record) {
                // Live places are the app's to fill: nothing is saved there.
                // A record whose id is a path (a file of the book) is not saved.
                let places = skeleton_core::ui::PLACES.iter().filter(|place| !place.live && record.id == skeleton_core::plain(&record.id));
                for place in places {
                    let values: Value = place.values.iter().map(|(name, _)| (name.to_string(), Value::from("a"))).collect();
                    tools::call(&store, "save_data", json!({ "place": place.name, "id": record.id, "values": values })).unwrap();
                }
                let problem = tools::call(&remote, made.tool, arguments(&made.with, &|_| "typed".to_string())).err();
                match refused.iter_mut().find(|(seen, _)| *seen == id) {
                    // Passed once: it passes.
                    Some((_, problems)) if problem.is_none() => problems.clear(),
                    Some((_, problems)) if !problems.is_empty() => problems.extend(problem),
                    Some(_) => {}
                    None => refused.push((id, problem.into_iter().collect())),
                }
            }
        }
        let refused: Vec<String> = refused
            .into_iter()
            .filter(|(_, problems)| !problems.is_empty())
            .map(|(id, problems)| format!("{id}: {}", problems.join("; ")))
            .collect();
        // A tool that only reads makes no folder to remove.
        let _ = std::fs::remove_dir_all(&root);
        assert!(refused.is_empty(), "{}", refused.join("\n"));
    }

    /// What a click in the list does, through the file: place_component
    /// adds one more, with the next free id, and load shows them in order.
    #[test]
    fn placed_components_are_kept_in_order_and_load_shows_them() {
        let root = std::env::temp_dir().join(format!("skeleton-page-{}", std::process::id()));
        let store = Files::new(&root);
        let place = |arguments: Value| tools::call(&store, "place_component", arguments);
        let said = [
            place(json!({ "component": "input", "data": { "placeholder": "Type here" } })),
            place(json!({ "component": "tag", "data": { "text": "New" } })),
            place(json!({ "component": "input" })),
            place(json!({ "component": "input", "id": "input-1", "data": { "placeholder": "Your name" } })),
        ];
        let loaded = load(&store);
        std::fs::remove_dir_all(&root).unwrap();

        assert_eq!(
            said.map(Result::unwrap),
            ["input-1: input placed", "tag-1: tag placed", "input-2: input placed", "input-1: input changed"]
        );
        let shown: Vec<(&str, &str)> =
            loaded.page.components.iter().map(|placed| (placed.id.as_str(), placed.component.as_str())).collect();
        assert_eq!(shown, [("input-1", "input"), ("tag-1", "tag"), ("input-2", "input")]);
        assert_eq!(loaded.page.components[0].data("placeholder"), "Your name");
        assert!(loaded.notes.is_empty(), "{:?}", loaded.notes);
    }
}
