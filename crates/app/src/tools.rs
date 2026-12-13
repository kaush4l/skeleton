//! The tools: what an agent may do to themes, the preferences, the page and
//! the records it shows.
//! Each is
//! described the way the MCP standard describes a tool, a name, a
//! description and a JSON Schema of its arguments, and called the same way:
//! a name and JSON arguments in, text out, or a refusal. An MCP server later carries `list` and `call`
//! over its wire; nothing here changes for it.
//!
//! A tool is written once, as a function inside `tool!`: the function's
//! name is the tool's name, its `///` doc the description, and its
//! parameters after `store` the arguments, each with its own `///` doc. The
//! macro turns that into what MCP needs, at build time, and adds the tool
//! to the one list `list` and `call` read. Nothing else names a tool.
//!
//! `store` is where the app keeps its state (state.rs, store/): the themes
//! made, the preferences and the page, as files or in a database. A theme
//! is named, never given a folder, and no argument names a path.

use std::collections::BTreeMap;

use base64::Engine;
use schemars::{JsonSchema, Schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use skeleton_core::ui::{Data, Place};
use skeleton_core::{
    Change, Document, MOST_PICTURE_BYTES, Page, PictureName, Placed, Preferences, Record, Records, Region, Theme, plain, readable,
};

use crate::describe::{self, Description};
use crate::store::Store;
use crate::{background, components, fonts, state};

/// Every tool, described, in name order. The desktop's `--tools`: a page
/// gets one function, `skeleton.call`.
#[cfg(not(target_family = "wasm"))]
pub fn list() -> Vec<Description> {
    let mut tools: Vec<Description> =
        inventory::iter::<Entry>.into_iter().map(|entry| describe::describe(entry.name, (entry.schema)())).collect();
    tools.sort_by_key(|tool| tool.name);
    tools
}

/// Call a tool by its name with its JSON arguments (MCP `tools/call`), on
/// the state kept in `store`.
pub fn call(store: &dyn Store, name: &str, arguments: Value) -> Result<String, String> {
    match inventory::iter::<Entry>.into_iter().find(|entry| entry.name == name) {
        Some(entry) => (entry.run)(store, arguments),
        None => Err(format!("{name}: no tool by that name")),
    }
}

/// One tool in the list. `tool!` makes one for each tool it is given.
struct Entry {
    name: &'static str,
    /// The JSON Schema of the tool's arguments, their docs included. Only
    /// `list` reads it, and a browser lists no tools; the field stays so a
    /// tool is written once for every target.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    schema: fn() -> Schema,
    /// Read the arguments from JSON, then run the tool.
    run: fn(&dyn Store, Value) -> Result<String, String>,
}

// The one list of tools (Java: a ServiceLoader, filled by the compiler
// instead of by a file). Each `inventory::submit!` below adds its entry as
// the program starts, before `main` runs.
inventory::collect!(Entry);

/// Write a tool once, as a function, and it describes and registers itself.
/// From the function, the macro writes:
///
/// - a struct named after it holding its arguments, with their `///` docs,
///   which serde reads from JSON and schemars describes (both with code
///   they write at build time);
/// - `run`: read that struct from JSON, take the arguments out of it, then
///   the function's body;
/// - the tool's `Entry`, added to the list.
///
/// Every tool takes `store: &dyn Store` first and returns `Result<String, String>`;
/// a function shaped any other way does not compile.
macro_rules! tool {
    (
        $(#[$doc:meta])*
        fn $name:ident(
            $store:ident: &dyn Store,
            $( $(#[$arg_doc:meta])* $arg:ident: $ty:ty ),* $(,)?
        ) -> Result<String, String> $body:block
    ) => {
        $(#[$doc])*
        #[derive(Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields)]
        #[allow(non_camel_case_types)]
        struct $name {
            $( $(#[$arg_doc])* $arg: $ty, )*
        }

        impl $name {
            fn run($store: &dyn Store, arguments: Value) -> Result<String, String> {
                // A wrong argument is refused here, before the tool runs.
                let $name { $($arg),* } =
                    describe::read_json(arguments).map_err(|e| format!("{}: {e}", stringify!($name)))?;
                $body
            }
        }

        inventory::submit! {
            Entry { name: stringify!($name), schema: describe::schema::<$name>, run: $name::run }
        }
    };
}

tool! {
    /// Make a theme, or change a kept one, with its pictures, all of it or
    /// none: if any one thing cannot be saved, nothing is, and every problem
    /// is listed. The values given are set over the theme's own. The theme
    /// keeps the pictures its values name and no other.
    fn save_theme(
        store: &dyn Store,
        /// The theme's name as people see it, e.g. "Deep Ocean". Two names
        /// are the same theme when their letters a-z and digits are the same.
        /// A theme the app ships cannot be saved under its name.
        name: String,
        /// The format a new theme is kept in when state is kept in files:
        /// "md" (the default) or "toml". A kept theme stays in its own.
        format: Option<String>,
        /// The values to set. Left out, none change.
        values: Option<Vec<TokenValue>>,
        /// The pictures to keep, by file name (a name of lower-case letters,
        /// digits and dashes, then .jpg, .jpeg or .png), each file's bytes
        /// in base64, at most 1 MB. A value names a picture without its
        /// extension; each picture given must be named by a value.
        pictures: Option<BTreeMap<String, String>>,
    ) -> Result<String, String> {
        let folder = folder_for(&name)?;
        // An unknown format is refused whatever keeps state, before anything is kept.
        if let Some(format) = &format {
            readable(&format!("{}.{format}", state::THEME))?;
        }
        let (mut theme, kept_format, made) = match state::read_theme(store, &folder) {
            Some((kept, kept_format)) => (state::changeable(kept)?, kept_format, false),
            None => (Theme::new(&name), None, true),
        };
        if let (Some(given), Some(kept)) = (&format, &kept_format)
            && given != kept
        {
            return Err(format!("{name}: kept as {kept}; a theme's format is set when it is made"));
        }

        // Every problem is collected, so one refusal says them all.
        let mut problems = Vec::new();
        let changes: Vec<Change> = values
            .unwrap_or_default()
            .into_iter()
            .map(|value| Change { variation: value.variation, token: value.token, value: value.value })
            .collect();
        let values_set = match theme.set_values(&changes) {
            Ok(()) => true,
            Err(found) => {
                problems.extend(found);
                false
            }
        };
        // Each picture given: (its file name, its name, its bytes when good).
        let mut given: Vec<(String, PictureName, Option<Vec<u8>>)> = Vec::new();
        for (file, text) in pictures.unwrap_or_default() {
            let picture = match PictureName::from_file(&file) {
                Ok(picture) => picture,
                Err(problem) => {
                    problems.push(problem);
                    continue;
                }
            };
            if given.iter().any(|(_, other, _)| *other == picture) {
                problems.push(format!("{file}: the same picture as another file given"));
            }
            let bytes = match picture_bytes(&file, &text) {
                Ok(bytes) => Some(bytes),
                Err(problem) => {
                    problems.push(problem);
                    None
                }
            };
            given.push((file, picture, bytes));
        }
        let folder_name = format!("{}/{folder}", state::THEMES);
        let in_folder = pictures_in(store, &folder_name);
        // With the values refused, what the theme names is not known: no more to say.
        let named = theme.pictures();
        if values_set {
            for (file, picture, _) in &given {
                if !named.contains(picture) {
                    problems.push(format!("{file}: no value in the theme names this picture"));
                }
            }
            for picture in &named {
                if !given.iter().any(|(_, other, _)| other == picture) && !in_folder.iter().any(|(_, other)| other == picture) {
                    problems.push(format!("{picture}: named by a value, but not in the theme's folder"));
                }
            }
        }
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }

        // The pictures first, then the values that name them, then what is
        // no longer named: a failure part-way never leaves values naming a
        // picture that is gone.
        for (file, _, bytes) in &given {
            store.write_bytes(&format!("{folder_name}/{file}"), bytes.as_deref().unwrap_or_default())?;
        }
        state::write(store, &state::theme_name(&folder), format.as_deref(), &theme)?;
        for (file, picture) in &in_folder {
            let replaced = given.iter().any(|(given_file, other, _)| other == picture && given_file != file);
            if !named.contains(picture) || replaced {
                store.remove_bytes(&format!("{folder_name}/{file}"))?;
            }
        }
        // A kept theme keeps its own name: preferences find a theme by its exact name.
        Ok(format!("{}: {}", theme.name, if made { "made" } else { "saved" }))
    }
}

// An argument's type, not a tool, so a plain struct. Its `///` docs, like a
// tool's, are what a model reads. A share holds the same values.
/// One value of one token in one variation.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TokenValue {
    /// The variation, e.g. "dark": "light", "dark", or one of the theme's
    /// own, e.g. "midnight".
    variation: String,
    /// The token, e.g. "color-accent" or "radius-md"; or "from", with the
    /// value "light" or "dark", to make a variation of the theme's own that
    /// starts from that one.
    token: String,
    /// The value, of the token's kind: a colour "#RRGGBB", or "#RRGGBBAA"
    /// with alpha; a size, a number 0 or more; or a picture's name, or
    /// "none".
    value: String,
}

/// A theme's whole folder as one JSON value: what `save_theme` takes back.
#[derive(Serialize)]
struct Share {
    name: String,
    /// Left out when the theme is not kept in a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<String>,
    values: Vec<TokenValue>,
    /// Each picture's file name, and its bytes in base64.
    pictures: BTreeMap<String, String>,
}

tool! {
    /// The whole theme as one JSON value: its name, its format, the values
    /// it sets, and its pictures in base64. Give it to save_theme, under
    /// another name, to copy the theme or send it to someone else.
    fn share_theme(
        store: &dyn Store,
        /// The theme's name, as given to save_theme, or one the app ships.
        theme: String,
    ) -> Result<String, String> {
        let wanted = plain(&theme);
        let shipped = Theme::built_in().into_iter().enumerate().find(|(_, shipped)| plain(&shipped.name) == wanted);
        let (stored, format, pictures) = match shipped {
            // The default theme is built, not a file: no format, no pictures.
            Some((0, shipped)) => (shipped, None, BTreeMap::new()),
            Some((_, shipped)) => {
                // The format is the extension of the file the theme ships as.
                let format = skeleton_core::SHIPPED
                    .iter()
                    .find(|entry| plain(entry.name) == wanted)
                    .and_then(|entry| entry.file_name.rsplit_once('.'))
                    .map(|(_, extension)| extension.to_string());
                let pictures = skeleton_core::shipped_pictures(&shipped.name)
                    .iter()
                    .map(|&(file, bytes)| (file.to_string(), base64::engine::general_purpose::STANDARD.encode(bytes)))
                    .collect();
                (shipped, format, pictures)
            }
            None => {
                let folder = folder_for(&theme)?;
                let Some((kept, format)) = state::read_theme(store, &folder) else {
                    return Err(format!("{theme}: no theme by that name"));
                };
                let kept = state::changeable(kept)?;
                let named = kept.pictures();
                let mut pictures = BTreeMap::new();
                for (file, picture) in pictures_in(store, &format!("{}/{folder}", state::THEMES)) {
                    if !named.contains(&picture) {
                        continue;
                    }
                    if let Some(bytes) = store.read_bytes(&format!("{}/{folder}/{file}", state::THEMES))? {
                        pictures.insert(file, base64::engine::general_purpose::STANDARD.encode(bytes));
                    }
                }
                (kept, format, pictures)
            }
        };
        let mut values = Vec::new();
        for (variation, set) in values_of(&stored).as_object().into_iter().flatten() {
            for (token, value) in set.as_object().into_iter().flatten() {
                values.push(TokenValue {
                    variation: variation.clone(),
                    token: token.clone(),
                    value: value.as_str().unwrap_or_default().to_string(),
                });
            }
        }
        let share = Share { name: stored.name, format, values, pictures };
        serde_json::to_string_pretty(&share).map_err(|e| e.to_string())
    }
}

tool! {
    /// Pick the page, the theme, the variation and the font the app shows,
    /// now and at every start. Only what is given changes, and nothing
    /// changes if any of it cannot be shown. Give none to see what the app
    /// shows.
    fn set_preferences(
        store: &dyn Store,
        /// A page's name, e.g. "home", "gallery" or "showcase".
        page: Option<String>,
        /// A theme's name: one the app ships, e.g. "Default" or "Terminal",
        /// or one given to save_theme.
        theme: Option<String>,
        /// The variation, e.g. "dark": "light", "dark", or one of the
        /// theme's own.
        variation: Option<String>,
        /// A font's family name: one installed on this machine, or
        /// "Amarante", which the app carries.
        font: Option<String>,
    ) -> Result<String, String> {
        // None kept yet: everything as built in.
        let mut preferences: Preferences = state::changeable(state::read_or_new(store, state::PREFERENCES))?;
        let changes = page.is_some() || theme.is_some() || variation.is_some() || font.is_some();
        if let Some(name) = &page {
            skeleton_core::ui::Source::named(name)?;
        }
        preferences.view.page = page.or(preferences.view.page.take());
        let picks = &mut preferences.look;
        picks.theme = theme.or(picks.theme.take());
        picks.variation = variation.or(picks.variation.take());
        picks.font = font.or(picks.font.take());
        // The check the app makes when it reads them: refuse what it would skip.
        let (shown, problems) = state::read_themes(store).0.with_preferences(&preferences, &fonts::installed());
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        if changes {
            state::write(store, state::PREFERENCES, None, &preferences)?;
        }
        let page = preferences.view.page.as_deref().unwrap_or(state::HOME);
        Ok(format!("showing {page} in {}, {}, in {}", shown.current().name, shown.variation_name(), shown.font))
    }
}

tool! {
    /// Every component a page can show: its name, what it is, and the data
    /// it takes, described the way a tool's arguments are. Place one with
    /// place_component.
    fn list_components(
        _store: &dyn Store,
    ) -> Result<String, String> {
        let list: Vec<Description> = components::all().iter().map(|entry| entry.describe()).collect();
        serde_json::to_string_pretty(&serde_json::json!({ "components": list })).map_err(|e| e.to_string())
    }
}

tool! {
    /// Put a component on the main page, last in its region, or change the
    /// one with that id. Nothing changes if the component is unknown, the
    /// data is not what it takes, or the region is not one the page has.
    fn place_component(
        store: &dyn Store,
        /// Which component, e.g. "input": one of those list_components lists.
        component: String,
        /// Its id on the page: letters a-z, digits and dashes. Left out, the
        /// next free one, e.g. "input-2". Placing an id again changes it.
        id: Option<String>,
        /// Its data, as list_components describes it, e.g.
        /// { "placeholder": "Your name" }.
        data: Option<BTreeMap<String, String>>,
        /// Where on the page it sits: header, start, content, end or footer.
        /// Left out: where it already is, or content for a new one.
        region: Option<String>,
    ) -> Result<String, String> {
        let entry = components::find(&component)?;
        let data: Vec<(String, String)> = data.unwrap_or_default().into_iter().collect();
        entry.check(&data)?;
        let region = region.as_deref().map(Region::from_name).transpose()?;
        // None kept yet: an empty page.
        let mut page: Page = state::changeable(state::read_or_new(store, state::PAGE))?;
        let id = match id {
            Some(id) if !id.is_empty() && id == plain(&id) => id,
            Some(id) => return Err(format!("{id:?}: an id is letters a-z, digits and dashes")),
            None => (1..).map(|n| format!("{component}-{n}")).find(|id| !page.has(id)).expect("some number is free"),
        };
        let region = region.unwrap_or_else(|| page.components.iter().find(|placed| placed.id == id).map_or(Region::Content, |placed| placed.region));
        let changed = page.place(Placed { id: id.clone(), component: component.clone(), data, region });
        state::write(store, state::PAGE, None, &page)?;
        Ok(format!("{id}: {component} {}", if changed { "changed" } else { "placed" }))
    }
}

tool! {
    /// Keep a record the pages show, e.g. a project, or change the one with
    /// that id: give all its values again. With an id and no values, the
    /// record is removed.
    fn save_data(
        store: &dyn Store,
        /// Where it shows, e.g. "projects". A wrong one is answered with
        /// those there are.
        place: String,
        /// What it says, e.g. { "title": "My project" }; a list has commas
        /// between.
        values: Option<BTreeMap<String, String>>,
        /// Its id: letters a-z, digits and dashes. Left out, the next free
        /// one, e.g. "projects-2".
        id: Option<String>,
    ) -> Result<String, String> {
        let place = Place::named(&place)?;
        if place.live {
            return Err(format!("{}: the app fills it while it runs; nothing is saved there", place.name));
        }
        let name = state::data_name(place);
        let mut kept: Records = state::changeable(state::read_or_new(store, &name))?;
        if let Some(id) = id.as_deref().filter(|id| id.is_empty() || *id != plain(id)) {
            return Err(format!("{id:?}: an id is letters a-z, digits and dashes"));
        }
        let Some(values) = values else {
            let id = id.ok_or("say which record to remove, or what a new one says")?;
            let shown = Data::new(|_| kept.records.clone());
            if !shown.records(place.name).iter().any(|record| record.id == id) {
                return Err(format!("{id}: no such record in {}", place.name));
            }
            // One the app ships is in the app: that it was removed is kept.
            match place.ships(&id) {
                true => kept.keep(Record { id: id.clone(), values: Vec::new() }),
                false => kept.remove(&id),
            };
            state::write(store, &name, None, &kept)?;
            return Ok(format!("{id}: removed"));
        };
        // A box left blank is a value not given.
        let values: Vec<(String, String)> = values.into_iter().map(|(name, words)| (name, words.trim().to_string())).filter(|(_, words)| !words.is_empty()).collect();
        place.check(&values)?;
        let id = id.unwrap_or_else(|| {
            let taken = |id: &str| place.ships(id) || kept.records.iter().any(|record| record.id == id);
            (1..).map(|n| format!("{}-{n}", place.name)).find(|id| !taken(id)).expect("some number is free")
        });
        let changed = kept.keep(Record { id: id.clone(), values });
        state::write(store, &name, None, &kept)?;
        Ok(format!("{id}: {}", if changed { "changed" } else { "kept" }))
    }
}

tool! {
    /// Open a file of the book on the Learn page: a link's address, read
    /// from the file open now (or from the book's folder when it starts
    /// with "/"). Left out, the book's first file. Only the book's own
    /// Markdown files open.
    fn open_document(
        store: &dyn Store,
        /// E.g. "06-dhcp.md", "../05-addresses.md" or "/book/07-dns.md".
        path: Option<String>,
    ) -> Result<String, String> {
        let now = crate::live::reading(store);
        let file = match path.as_deref() {
            None => crate::book::BOOK.first().map(|(file, _)| file.to_string()).unwrap_or_default(),
            Some(path) => skeleton_core::book::resolve(&now, path).ok_or_else(|| format!("{path}: not a file of the book"))?,
        };
        if !crate::book::BOOK.iter().any(|(known, _)| *known == file) {
            return Err(format!("{file}: not a file of the book"));
        }
        store.write(crate::live::READING, None, &serde_json::json!({ "book": { "path": file } }), &Value::Null)?;
        Ok(format!("reading {file}"))
    }
}

tool! {
    /// Pick the router the pages show and act on, by the address its server
    /// answers at; give none (or "") to show the demo. An address with no
    /// scheme is read over TLS (https://). The pages read it every two
    /// seconds.
    fn connect_router(
        store: &dyn Store,
        /// E.g. "https://192.168.1.1:8443", or "http://127.0.0.1:8088" for
        /// a router run on this machine.
        address: Option<String>,
    ) -> Result<String, String> {
        let address = address.map(|address| address.trim().trim_end_matches('/').to_string()).filter(|address| !address.is_empty());
        let address = address.map(|address| match address.contains("://") {
            true => address,
            false => format!("https://{address}"),
        });
        if let Some(address) = address.as_deref().filter(|address| !address.starts_with("http://") && !address.starts_with("https://")) {
            return Err(format!("{address}: a router's address starts with http:// or https://"));
        }
        let mut preferences: Preferences = state::changeable(state::read_or_new(store, state::PREFERENCES))?;
        preferences.router.address = address.clone();
        state::write(store, state::PREFERENCES, None, &preferences)?;
        Ok(address.map_or("showing the demo".to_string(), |address| format!("reading {address}")))
    }
}

/// Ask the router to do one thing: the refresher sends it (store/remote.rs).
fn ask_router(store: &dyn Store, route: String, what: &str) -> Result<String, String> {
    if store.read(crate::store::remote::LINK).is_none() {
        return Err("No router is connected here, so nothing is asked of one.".to_string());
    }
    let ask = serde_json::json!({ "route": route, "body": {} });
    store.write(crate::store::remote::ASK, None, &ask, &Value::Null)?;
    Ok(format!("asked the router to {what}"))
}

/// A plan's id as part of a route: letters, digits and dashes only.
fn plan_route(plan: &str, step: &str) -> Result<String, String> {
    match !plan.is_empty() && plan.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        true => Ok(format!("/api/plans/{plan}/{step}")),
        false => Err(format!("{plan:?}: a plan's id is letters, digits and dashes")),
    }
}

tool! {
    /// Apply a change the router worked out and waits on. It runs now; then
    /// it waits to be kept, and the router undoes it by itself when nobody
    /// keeps it. A high-impact change asks for the password on the router's
    /// own page first.
    fn apply_plan(
        store: &dyn Store,
        /// The plan's id, as the router lists it, e.g. "p1".
        plan: String,
    ) -> Result<String, String> {
        ask_router(store, plan_route(&plan, "apply")?, "apply the change")
    }
}

tool! {
    /// Turn down a change the router worked out: nothing runs.
    fn decline_plan(
        store: &dyn Store,
        /// The plan's id, as the router lists it, e.g. "p1".
        plan: String,
    ) -> Result<String, String> {
        ask_router(store, plan_route(&plan, "decline")?, "turn the change down")
    }
}

tool! {
    /// Keep the change applied last: its new settings are saved, and the
    /// router stops waiting to undo it.
    fn keep_change(
        store: &dyn Store,
    ) -> Result<String, String> {
        ask_router(store, "/api/keep".to_string(), "keep the change")
    }
}

tool! {
    /// Undo the change applied last, now: the router is put back as it was.
    fn undo_change(
        store: &dyn Store,
    ) -> Result<String, String> {
        ask_router(store, "/api/undo".to_string(), "undo the change")
    }
}

/// The folder a theme's name gives: its letters a-z and digits in lower
/// case, one `-` for each run of anything else ("Deep Ocean" → `deep-ocean`).
/// So no name can point outside `themes`. The name of a theme the app ships
/// is refused: a theme is saved under its own name only.
pub fn folder_for(name: &str) -> Result<String, String> {
    let folder = plain(name);
    if folder.is_empty() {
        return Err(format!("{name:?}: a theme name needs a letter a-z or a digit"));
    }
    if Theme::built_in().iter().any(|theme| plain(&theme.name) == folder) {
        return Err(format!("{name}: a theme the app ships; save it under another name"));
    }
    Ok(folder)
}

/// One picture's bytes from its base64 text, or the problem with it, a line
/// that starts with its file name: not base64, over 1 MB, or not a picture
/// this app can draw (background.rs says which).
fn picture_bytes(file: &str, text: &str) -> Result<Vec<u8>, String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(text).map_err(|error| format!("{file}: not base64 ({error})"))?;
    if bytes.len() as u64 > MOST_PICTURE_BYTES {
        return Err(format!("{file}: {} bytes; a picture is at most 1 MB", bytes.len()));
    }
    background::check(&bytes).map_err(|problem| format!("{file}: {problem}"))?;
    Ok(bytes)
}

/// A theme's tree without its name: its values, a section for each variation.
fn values_of(theme: &Theme) -> Value {
    let mut tree = theme.to_tree();
    if let Some(object) = tree.as_object_mut() {
        object.remove("name");
    }
    tree
}

/// The pictures in a theme's folder: each file's name and its picture's
/// name, in file name order. A file that is no picture (a store may list a
/// leftover) is not one.
fn pictures_in(store: &dyn Store, folder: &str) -> Vec<(String, PictureName)> {
    store.files(folder).into_iter().filter_map(|file| PictureName::from_file(&file).ok().map(|picture| (file, picture))).collect()
}

// They use the disk or the OS, so they run on the desktop only.
#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use crate::store::{Files, Found, Sqlite};
    use base64::Engine;
    use serde_json::json;
    use std::path::Path;

    /// Files that refuse to keep a document, to see a save fail part-way.
    struct RefusesDocuments(Files);

    impl Store for RefusesDocuments {
        fn read(&self, name: &str) -> Option<Found> {
            self.0.read(name)
        }
        fn write(&self, name: &str, _: Option<&str>, _: &Value, _: &Value) -> Result<(), String> {
            Err(format!("{name}: the disk refused"))
        }
        fn names(&self, folder: &str) -> Vec<String> {
            self.0.names(folder)
        }
        fn read_bytes(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
            self.0.read_bytes(name)
        }
        fn write_bytes(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
            self.0.write_bytes(name, bytes)
        }
        fn remove_bytes(&self, name: &str) -> Result<(), String> {
            self.0.remove_bytes(name)
        }
        fn files(&self, folder: &str) -> Vec<String> {
            self.0.files(folder)
        }
    }

    /// A real picture's bytes, `width` × `height`, in base64, as a save takes them.
    fn png_in_base64(width: u32, height: u32) -> String {
        let mut bytes = Vec::new();
        image::RgbaImage::new(width, height).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    #[test]
    fn every_tool_is_described_and_called_by_its_name() {
        let tools = list();
        let names: Vec<_> = tools.iter().map(|tool| tool.name).collect();
        assert_eq!(
            names,
            [
                "apply_plan",
                "connect_router",
                "decline_plan",
                "keep_change",
                "list_components",
                "open_document",
                "place_component",
                "save_data",
                "save_theme",
                "set_preferences",
                "share_theme",
                "undo_change"
            ]
        );
        for tool in &tools {
            assert!(!tool.description.is_empty(), "{}: no description", tool.name);
            assert!(!tool.description.contains('\n'), "{}: a line break inside a sentence", tool.name);
            assert_eq!(tool.input_schema["type"], "object", "{}", tool.name);
            for (argument, schema) in tool.input_schema["properties"].as_object().into_iter().flatten() {
                assert!(schema["description"].is_string(), "{}: {argument} has no description", tool.name);
            }
            // Called with an argument it does not take, a tool refuses it: it was found.
            let refusal = call(&Files::new(Path::new("unused")), tool.name, json!({ "nope": 0 })).unwrap_err();
            assert!(refusal.starts_with(&format!("{}: unknown field `nope`", tool.name)), "{refusal}");
        }
    }

    /// A record kept is shown beside those that ship, changed by its id,
    /// and gone when removed; a wrong one changes nothing.
    #[test]
    fn a_record_kept_is_shown_until_it_is_removed() {
        let store = Sqlite::in_memory();
        let titles =
            || state::load(&store, &[]).data.records("projects").iter().map(|record| record.words("title").to_string()).collect::<Vec<_>>();
        let save = |arguments: Value| call(&store, "save_data", arguments);
        let shipped = titles();
        assert_eq!(save(json!({ "place": "projects", "values": { "title": " Mine ", "about": "" } })), Ok("projects-1: kept".into()));
        assert_eq!(titles(), [shipped.clone(), vec!["Mine".to_string()]].concat());
        assert_eq!(
            save(json!({ "place": "projects", "id": "projects-1", "values": { "title": "Ours" } })),
            Ok("projects-1: changed".into())
        );
        assert_eq!(save(json!({ "place": "projects", "values": { "title": "" } })), Err("projects: the title is missing".into()));
        assert_eq!(save(json!({ "place": "nowhere", "values": {} })), Err("nowhere: not a place this app has (app, blocklist, devices, book, incidents, jobs, link, mode, reading, plans, projects, readings, themes, tiles, variations, verdict-parts, verdict)".into()));
        assert_eq!(
            save(json!({ "place": "app", "values": { "theme": "Mine" } })),
            Err("app: the app fills it while it runs; nothing is saved there".into())
        );
        assert_eq!(titles().last().unwrap(), "Ours");
        assert_eq!(save(json!({ "place": "projects", "id": "projects-1" })), Ok("projects-1: removed".into()));
        assert_eq!(titles(), shipped);

        // One that ships goes too, and stays gone when read from a file.
        let root = std::env::temp_dir().join(format!("skeleton-removed-{}", std::process::id()));
        let files = Files::new(&root);
        for store in [&files as &dyn Store, &store] {
            let remove = || call(store, "save_data", json!({ "place": "projects", "id": "skeleton" }));
            let before = state::load(store, &[]).data.records("projects").len();
            let said = (remove(), state::load(store, &[]), remove());
            assert_eq!(said.0, Ok("skeleton: removed".into()));
            assert_eq!((said.1.data.records("projects").len(), said.1.notes), (before - 1, Vec::new()));
            assert_eq!(said.2, Err("skeleton: no such record in projects".into()));
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Every theme the app ships, shared and saved again under another name,
    /// in files and in a database, reads back the same values and pictures,
    /// and shares the same again. A database's share, saved into files, is
    /// kept as theme.md.
    #[test]
    fn every_shipped_theme_shared_and_saved_again_reads_back_the_same() {
        let root = std::env::temp_dir().join(format!("skeleton-again-{}", std::process::id()));
        let files = Files::new(&root);
        let database = Sqlite::in_memory();
        let without_format = |mut share: Value| {
            share.as_object_mut().expect("a share is an object").remove("format");
            share
        };
        for shipped in Theme::built_in() {
            let mut share: Value = serde_json::from_str(&call(&files, "share_theme", json!({ "theme": shipped.name })).unwrap()).unwrap();
            let name = format!("{} again", shipped.name);
            share["name"] = json!(name);
            for store in [&files as &dyn Store, &database] {
                assert_eq!(call(store, "save_theme", share.clone()).unwrap(), format!("{name}: made"));
                let folder = folder_for(&name).unwrap();
                let (made, _) = state::read_theme(store, &folder).unwrap();
                assert_eq!((made.name.as_str(), made.notes.len()), (name.as_str(), 0));
                assert_eq!(values_of(&made), values_of(&shipped), "{name}");
                for &(file, bytes) in skeleton_core::shipped_pictures(&shipped.name) {
                    assert_eq!(store.read_bytes(&format!("themes/{folder}/{file}")).unwrap().as_deref(), Some(bytes), "{name}: {file}");
                }
                let again: Value = serde_json::from_str(&call(store, "share_theme", json!({ "theme": name })).unwrap()).unwrap();
                assert_eq!(without_format(again), without_format(share.clone()), "{name}");
            }
        }
        let mut moved: Value = serde_json::from_str(&call(&database, "share_theme", json!({ "theme": "Cat again" })).unwrap()).unwrap();
        assert!(moved.get("format").is_none());
        moved["name"] = json!("Cat moved");
        call(&files, "save_theme", moved).unwrap();
        assert!(root.join("themes/cat-moved/theme.md").is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_name_gives_its_folder() {
        assert_eq!(folder_for("Deep Ocean").unwrap(), "deep-ocean");
        assert_eq!(folder_for("  Hi -- there! 2 ").unwrap(), "hi-there-2");
        assert_eq!(folder_for("../../etc").unwrap(), "etc");
        assert_eq!(folder_for("Café").unwrap(), "caf");
    }

    #[test]
    fn save_theme_makes_then_changes_and_keeps_only_named_pictures() {
        let root = std::env::temp_dir().join(format!("skeleton-save-{}", std::process::id()));
        let store = Files::new(&root);
        let save = |arguments: Value| call(&store, "save_theme", arguments);
        let sea = png_in_base64(2, 2);
        let accent = json!({ "variation": "dark", "token": "color-accent", "value": "#112233" });
        let picture = |value: &str| json!({ "variation": "dark", "token": "picture-background", "value": value });

        assert_eq!(save(json!({ "name": "Ocean", "format": "toml", "values": [accent] })), Ok("Ocean: made".to_string()));
        assert_eq!(
            save(json!({ "name": "Ocean", "values": [picture("sea")], "pictures": { "sea.png": sea } })),
            Ok("Ocean: saved".to_string())
        );
        assert_eq!(store.files("themes/ocean"), ["sea.png"]);
        save(json!({ "name": "Ocean", "pictures": { "sea.jpg": sea } })).unwrap();
        assert_eq!(store.files("themes/ocean"), ["sea.jpg"]);
        save(json!({ "name": "Ocean", "values": [picture("none")] })).unwrap();
        assert!(store.files("themes/ocean").is_empty());
        let (ocean, format) = state::read_theme(&store, "ocean").unwrap();
        assert_eq!(format.as_deref(), Some("toml"));
        assert_eq!(ocean.value(skeleton_core::id::COLOR_ACCENT.0, 1).setting.to_text(), "#112233");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_save_that_fails_part_way_leaves_the_old_theme_whole() {
        let root = std::env::temp_dir().join(format!("skeleton-part-way-{}", std::process::id()));
        let files = Files::new(&root);
        let sea = png_in_base64(2, 2);
        let reef = png_in_base64(3, 3);
        let picture = |value: &str| json!({ "variation": "dark", "token": "picture-background", "value": value });
        call(
            &files,
            "save_theme",
            json!({ "name": "Ocean", "format": "toml", "values": [picture("sea")], "pictures": { "sea.png": sea } }),
        )
        .unwrap();

        let refusing = RefusesDocuments(Files::new(&root));
        let refusal =
            call(&refusing, "save_theme", json!({ "name": "Ocean", "values": [picture("reef")], "pictures": { "reef.png": reef } }));
        let values_file = std::fs::read_to_string(root.join("themes/ocean/theme.toml")).unwrap();
        let sea_kept = files.files("themes/ocean").contains(&"sea.png".to_string());
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(refusal, Err("themes/ocean/theme: the disk refused".to_string()));
        assert!(values_file.contains("sea") && !values_file.contains("reef"), "{values_file}");
        assert!(sea_kept, "the picture the old values name is still there");
    }

    #[test]
    fn the_tools_refuse_what_they_cannot_do() {
        let root = std::env::temp_dir().join(format!("skeleton-refuse-{}", std::process::id()));
        let store = Files::new(&root);
        let call = |name: &str, arguments: Value| call(&store, name, arguments);
        call("save_theme", json!({ "name": "Ocean", "format": "toml" })).unwrap();
        call("save_theme", json!({ "name": "Twice", "format": "toml" })).unwrap();
        std::fs::write(root.join("themes/twice/theme.md"), "# Twice\n").unwrap();
        let glow = json!({ "variation": "dark", "token": "color-glow", "value": "#FFFFFF" });
        let picture = |value: &str| json!({ "variation": "dark", "token": "picture-background", "value": value });
        let encode = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
        let not_base64 = base64::engine::general_purpose::STANDARD.decode("!!").unwrap_err();
        let refusals = [
            call("save_theme", json!({ "name": "!!!" })),
            call("save_theme", json!({ "name": "Default" })),
            call("save_theme", json!({ "name": "terminal" })),
            call("save_theme", json!({ "name": "Yaml", "format": "yaml" })),
            call("save_theme", json!({ "folder": "ocean" })),
            call("save_theme", json!({ "name": "Ocean", "values": [glow] })),
            call("save_theme", json!({ "name": "Twice" })),
            call("save_theme", json!({ "name": "Ocean", "format": "md" })),
            call("save_theme", json!({ "name": "Ocean", "pictures": { "../x.jpg": encode(b"x") } })),
            call("save_theme", json!({ "name": "Ocean", "pictures": { "Sea.PNG": encode(b"x") } })),
            call("save_theme", json!({ "name": "Ocean", "pictures": { "notes.txt": encode(b"x") } })),
            call("save_theme", json!({ "name": "Ocean", "values": [picture("sea")], "pictures": { "sea.jpg": "!!" } })),
            call("save_theme", json!({ "name": "Ocean", "values": [picture("sea")], "pictures": { "sea.jpg": encode(&[0; 1_000_001]) } })),
            call("save_theme", json!({ "name": "Ocean", "pictures": { "sea.jpg": png_in_base64(1, 1) } })),
            call("save_theme", json!({ "name": "Junk", "values": [picture("sea")], "pictures": { "sea.png": encode(b"hello") } })),
            call("save_theme", json!({ "name": "Junk", "values": [picture("sea")], "pictures": { "sea.png": png_in_base64(8193, 1) } })),
            call("save_theme", json!({ "name": "Fresh", "values": [picture("reef")] })),
            call("share_theme", json!({ "theme": "Nowhere" })),
            call("set_preferences", json!({ "theme": "Nowhere" })),
            call("set_preferences", json!({ "theme": "Ocean", "variation": "dim" })),
            call("set_preferences", json!({ "font": "No Such Font" })),
            call("place_component", json!({ "component": "slider" })),
            call("place_component", json!({ "component": "input", "data": { "label": "Name" } })),
            call("place_component", json!({ "component": "tag" })),
            call("place_component", json!({ "component": "input", "id": "My Name" })),
            call("place_component", json!({ "component": "input", "region": "middle" })),
            call("paint", json!({})),
        ]
        .map(Result::unwrap_err);
        let left: Vec<bool> = ["yaml", "fresh", "junk"].iter().map(|folder| root.join("themes").join(folder).exists()).collect();
        let ocean_files = store.files("themes/ocean");
        let preferences_left = root.join("preferences.md").exists();
        let page_left = root.join("page.md").exists();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(left, [false, false, false], "a refused save leaves no folder behind");
        assert!(ocean_files.is_empty(), "a refused save keeps no picture");
        assert!(!preferences_left, "refused preferences write nothing");
        assert!(!page_left, "a refused component writes nothing");
        assert_eq!(
            refusals,
            [
                "\"!!!\": a theme name needs a letter a-z or a digit".to_string(),
                "Default: a theme the app ships; save it under another name".to_string(),
                "terminal: a theme the app ships; save it under another name".to_string(),
                "theme.yaml: not a file this app reads (.toml, .md)".to_string(),
                "save_theme: unknown field `folder`, expected one of `name`, `format`, `values`, `pictures`".to_string(),
                "[dark] color-glow: not a token this app supports".to_string(),
                "theme.md: not read, the folder also has theme.toml".to_string(),
                "Ocean: kept as toml; a theme's format is set when it is made".to_string(),
                "../x.jpg: not a picture's name (lower-case letters, digits and dashes, at most 32)".to_string(),
                "Sea.PNG: not a picture (.jpg, .jpeg or .png)".to_string(),
                "notes.txt: not a picture (.jpg, .jpeg or .png)".to_string(),
                format!("sea.jpg: not base64 ({not_base64})"),
                "sea.jpg: 1000001 bytes; a picture is at most 1 MB".to_string(),
                "sea.jpg: no value in the theme names this picture".to_string(),
                "sea.png: not a picture this app can read (.jpg or .png)".to_string(),
                "sea.png: 8193 × 1; a picture is at most 8192 on each side".to_string(),
                "reef: named by a value, but not in the theme's folder".to_string(),
                "Nowhere: no theme by that name".to_string(),
                "Nowhere: no theme by that name (Default, Abyss, Admin, Bolt, Cat, Corporate, Cosmic, Terminal, Ocean, Twice)".to_string(),
                "dim: not a variation Ocean has (light, dark)".to_string(),
                "No Such Font: no font by that name here (one installed, or Amarante)".to_string(),
                "slider: not a component this app has (button, card, input, library, tag)".to_string(),
                "input: unknown field `label`, expected `placeholder`".to_string(),
                "tag: missing field `text`".to_string(),
                "\"My Name\": an id is letters a-z, digits and dashes".to_string(),
                "middle: not a region (header, start, content, end, footer)".to_string(),
                "paint: no tool by that name".to_string(),
            ]
        );
    }

    /// Two problems in one save are both said, in order, one line each.
    #[test]
    fn a_refusal_with_two_problems_says_both() {
        let store = Sqlite::in_memory();
        let picture = |value: &str| json!({ "variation": "dark", "token": "picture-background", "value": value });
        let junk = base64::engine::general_purpose::STANDARD.encode(b"hello");
        let refusal =
            call(&store, "save_theme", json!({ "name": "Two", "values": [picture("a")], "pictures": { "a.png": junk, "b.jpg": junk } }))
                .unwrap_err();
        assert_eq!(
            refusal,
            "a.png: not a picture this app can read (.jpg or .png)\nb.jpg: not a picture this app can read (.jpg or .png)\nb.jpg: no value in the theme names this picture"
        );
    }

    /// A kept theme keeps its own name: preferences find a theme by its exact name.
    #[test]
    fn a_save_under_another_spelling_keeps_the_kept_theme_name() {
        let root = std::env::temp_dir().join(format!("skeleton-spelling-{}", std::process::id()));
        let store = Files::new(&root);
        let accent = json!({ "variation": "dark", "token": "color-accent", "value": "#112233" });
        call(&store, "save_theme", json!({ "name": "Ocean", "format": "toml" })).unwrap();
        call(&store, "set_preferences", json!({ "theme": "Ocean" })).unwrap();
        let said = call(&store, "save_theme", json!({ "name": "ocean", "values": [accent] }));
        let kept = state::read_theme(&store, "ocean").unwrap().0.name;
        let loaded = state::load(&store, &[]);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(said, Ok("Ocean: saved".to_string()));
        assert_eq!(kept, "Ocean");
        assert_eq!(loaded.look.current().name, "Ocean");
        assert!(!loaded.notes.iter().any(|note| note.contains("no theme by that name")), "{:?}", loaded.notes);
    }

    /// A real small picture is kept.
    #[test]
    fn a_real_picture_is_saved() {
        let store = Sqlite::in_memory();
        let picture = json!({ "variation": "dark", "token": "picture-background", "value": "sea" });
        let said =
            call(&store, "save_theme", json!({ "name": "Real", "values": [picture], "pictures": { "sea.png": png_in_base64(2, 2) } }));
        assert_eq!(said, Ok("Real: made".to_string()));
    }

    /// A component sits where it was put until a place says otherwise.
    #[test]
    fn a_component_keeps_its_region_until_one_is_given() {
        let store = Sqlite::in_memory();
        let call = |arguments: Value| call(&store, "place_component", arguments).unwrap();
        call(json!({ "component": "library", "id": "shelf", "region": "start" }));
        call(json!({ "component": "tag", "id": "shelf", "data": { "text": "Hi" } }));
        call(json!({ "component": "tag", "id": "hello", "data": { "text": "Hi" } }));
        call(json!({ "component": "tag", "id": "status", "data": { "text": "Ok" }, "region": "footer" }));
        call(json!({ "component": "tag", "id": "status", "data": { "text": "Ok" }, "region": "content" }));
        let page: Page = state::read(&store, state::PAGE).unwrap().0;
        let regions: Vec<(&str, Region)> = page.components.iter().map(|placed| (placed.id.as_str(), placed.region)).collect();
        assert_eq!(regions, [("shelf", Region::Start), ("hello", Region::Content), ("status", Region::Content)]);
    }

    #[test]
    fn the_tools_work_the_same_on_a_database() {
        let store = Sqlite::in_memory();
        let call = |name: &str, arguments: Value| call(&store, name, arguments);
        let accent = json!({ "variation": "dark", "token": "color-accent", "value": "#409CFF" });
        call("save_theme", json!({ "name": "Ocean", "format": "toml", "values": [accent] })).unwrap();
        let said = call("set_preferences", json!({ "theme": "Ocean", "variation": "dark", "font": "Amarante" })).unwrap();
        call("place_component", json!({ "component": "tag", "data": { "text": "Hi" } })).unwrap();
        let shared: Value = serde_json::from_str(&call("share_theme", json!({ "theme": "Ocean" })).unwrap()).unwrap();
        assert_eq!(said, "showing home in Ocean, dark, in Amarante");
        assert_eq!(shared, json!({ "name": "Ocean", "values": [accent], "pictures": {} }));
        assert_eq!(
            call("save_theme", json!({ "name": "Yaml", "format": "yaml" })).unwrap_err(),
            "theme.yaml: not a file this app reads (.toml, .md)"
        );
    }
}
