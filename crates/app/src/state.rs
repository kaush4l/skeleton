//! The app's state: what it keeps between runs, in `state/`, in the folder
//! the app starts from. It lives in a store (store/): the database
//! `state/state.db` while there is one, else one file per document in
//! `state/`. Every document the app reads is read here, every one it writes
//! is written here, and `load` is the one step that reads everything shown.
//! No GPUI here: what is read goes to the window through `main`'s `reload`.
//! The folder (`FOLDER`, `DATABASE`, `open`, `copy`) is the desktop's; in a
//! browser the store comes from `web`, and the rest reads it the same way.
//!
//! The documents: `preferences` (which theme, variation and font are
//! shown), `page` (what the page shows), `data/<place>` (the records shown
//! there) and `themes/<folder>/theme` (each
//! theme made). Each is a `Document`, read and written the same way.

#[cfg(not(target_family = "wasm"))]
use std::path::Path;

use std::borrow::Cow;

#[cfg(not(target_family = "wasm"))]
use skeleton_core::ui::PLACES;
use skeleton_core::ui::{Data, Place, Source};
use skeleton_core::{Document, Look, Page, PictureName, Preferences, Records, Theme, id, plain};

use crate::components;
use crate::store::Store;
#[cfg(not(target_family = "wasm"))]
use crate::store::{Files, Sqlite};

/// The state folder, in the folder the app starts from.
#[cfg(not(target_family = "wasm"))]
pub const FOLDER: &str = "state";

/// The database in the state folder: while it is there, the app keeps
/// everything in it, and the files are not read.
#[cfg(not(target_family = "wasm"))]
pub const DATABASE: &str = "state.db";

/// The names documents are kept as.
pub const PREFERENCES: &str = "preferences";
pub const PAGE: &str = "page";
pub const THEMES: &str = "themes";
pub const THEME: &str = "theme";

/// The page shown when the preferences pick none.
pub const HOME: &str = "home";

/// The store the state in `root` is kept in: its database, while there is
/// one, else its files.
#[cfg(not(target_family = "wasm"))]
pub fn open(root: &Path) -> Result<Box<dyn Store>, String> {
    let database = root.join(DATABASE);
    match database.is_file() {
        true => Ok(Box::new(Sqlite::open(&database)?)),
        false => Ok(Box::new(Files::new(root))),
    }
}

/// Everything the app read from state, before anything is drawn.
pub struct Loaded {
    pub look: Look,
    pub page: Page,
    /// The records the pages show.
    pub data: Data,
    /// The page the preferences pick; `None` when they pick none, or one
    /// the app does not have (a note says why).
    pub shown: Option<&'static Source>,
    /// The picture the look shows now; `None` when it shows none, or when
    /// the one it names cannot be read (a note says why).
    pub background: Option<Picture>,
    /// What could not be used, and why, one line each.
    pub notes: Vec<String>,
}

/// Read everything the app shows: the values first (the built-in theme,
/// then every theme made), then the preferences on top (which theme,
/// variation and font, of `fonts`), then the page (what it shows). No
/// window is needed, and nothing is written.
pub fn load(store: &dyn Store, fonts: &[String]) -> Loaded {
    load_as(store, fonts, None)
}

/// `load`, in the system's variation (`light` or `dark`) when the
/// preferences pick none: the app follows the system until the person
/// picks one, and nothing is written for it.
pub fn load_as(store: &dyn Store, fonts: &[String], system: Option<&str>) -> Loaded {
    let (themes, mut notes) = read_themes(store);
    let mut preferences: Preferences = read_or_new(store, PREFERENCES);
    if preferences.look.variation.is_none() {
        preferences.look.variation = system.map(str::to_string);
    }
    let (look, problems) = themes.with_preferences(&preferences, fonts);
    let page: Page = read_or_new(store, PAGE);
    notes.extend(preferences.notes);
    notes.extend(problems);
    notes.extend(page.notes.iter().cloned());
    notes.extend(components::problems(&page));
    let data = shown_data(store, &look, &mut notes);
    let shown = preferences.view.page.as_deref().and_then(|name| Source::named(name).map_err(|problem| notes.push(problem)).ok());
    let background = match look.picture(id::PICTURE_BACKGROUND) {
        None => None,
        Some(name) => picture(store, &look.current().name, name).map_err(|problem| notes.push(problem)).ok(),
    };
    Loaded { look, page, data, shown, background, notes }
}

/// The records the pages show with `look`: each place's own (those it
/// ships, then those kept), then the shown theme's, then the live places,
/// which read the look and the rest. What cannot be used goes in `notes`.
pub fn shown_data(store: &dyn Store, look: &Look, notes: &mut Vec<String>) -> Data {
    let mut data = Data::new(|place| {
        let mut kept: Records = read_or_new(store, &data_name(place));
        notes.append(&mut kept.notes);
        // One that does not fit is said, and left out.
        kept.records.retain(|record| match place.check(&record.values) {
            // A shipped one that was removed.
            Err(_) if record.values.is_empty() => true,
            Ok(()) => true,
            Err(problem) => {
                notes.push(format!("[{}] {problem}", record.id));
                false
            }
        });
        kept.records
    });
    // The shown theme's own records, after each place's: shown, never kept.
    data.add_theme(&look.current().name);
    data.fill_live(|place, data| crate::live::records(place, look, data, store));
    data
}

/// The name the records of `place` are kept as.
pub fn data_name(place: &Place) -> String {
    format!("data/{}", place.name)
}

/// A picture of a theme, with the bytes to decode.
pub struct Picture {
    pub theme: String,
    pub name: PictureName,
    pub bytes: Cow<'static, [u8]>,
}

/// The picture `name` of the theme `theme`, from that theme's own folder: a
/// theme the app ships carries its pictures compiled in (borrowed); one it
/// does not is kept, so they are read from the store, in `themes/<folder>`.
/// A picture that is not there, or cannot be read, is an error saying so.
pub fn picture(store: &dyn Store, theme: &str, name: PictureName) -> Result<Picture, String> {
    let shipped = skeleton_core::SHIPPED.iter().any(|shipped| plain(shipped.name) == plain(theme));
    let bytes = match shipped {
        true => skeleton_core::shipped_pictures(theme)
            .iter()
            .find(|&&(file, _)| PictureName::from_file(file) == Ok(name))
            .map(|&(_, bytes)| Cow::Borrowed(bytes)),
        false => {
            let folder = format!("{THEMES}/{}", plain(theme));
            // The store lists leftovers too (`x.jpg.next`): only a file named
            // as a picture counts.
            let file = store.files(&folder).into_iter().find(|file| PictureName::from_file(file) == Ok(name));
            match file {
                None => None,
                Some(file) => {
                    store.read_bytes(&format!("{folder}/{file}")).map_err(|problem| format!("{theme}: {name}: {problem}"))?.map(Cow::Owned)
                }
            }
        }
    };
    let bytes = bytes.ok_or_else(|| format!("{theme}: {name}: not in the theme's folder"))?;
    Ok(Picture { theme: theme.to_string(), name, bytes })
}

/// The document kept as `name`, read as a `D`, with what could not be read
/// in its notes, and the format it is kept in (a file's); `None` when no
/// such document is kept.
pub fn read<D: Document>(store: &dyn Store, name: &str) -> Option<(D, Option<String>)> {
    let found = store.read(name)?;
    let mut document = D::from_tree(found.tree);
    // What the store could not read comes first, as it came first.
    document.notes().splice(0..0, found.notes);
    Some((document, found.format))
}

/// As `read`, or a new, empty `D` when none is kept.
pub fn read_or_new<D: Document>(store: &dyn Store, name: &str) -> D {
    read(store, name).map(|(document, _)| document).unwrap_or_default()
}

/// A document read to be changed and kept again: refused when it has
/// anything this app cannot read, so keeping it again loses nothing.
pub fn changeable<D: Document>(mut document: D) -> Result<D, String> {
    match document.notes().is_empty() {
        true => Ok(document),
        false => Err(document.notes().join("\n")),
    }
}

/// Keep a document as `name`, whole. `format`: a new file's, when the store
/// is files.
pub fn write<D: Document>(store: &dyn Store, name: &str, format: Option<&str>, document: &D) -> Result<(), String> {
    store.write(name, format, &document.to_tree(), &document.defaults())
}

/// The name the theme in `folder` is kept as: `themes/<folder>/theme`.
pub fn theme_name(folder: &str) -> String {
    format!("{THEMES}/{folder}/{THEME}")
}

/// Every theme the app knows, shown as built in: those it ships (the
/// default first), then each theme kept, in folder order. A kept theme
/// whose name is one already known is not shown (the first keeps the
/// name), and says so.
pub fn read_themes(store: &dyn Store) -> (Look, Vec<String>) {
    let mut themes = Theme::built_in();
    let mut notes = Vec::new();
    for folder in store.names(THEMES) {
        let Some((theme, _)) = read_theme(store, &folder) else { continue };
        match themes.iter().any(|known| plain(&known.name) == plain(&theme.name)) {
            true => {
                notes.push(format!("{}: {}: a theme by that name is already shown, so this one is not", theme_name(&folder), theme.name))
            }
            false => themes.push(theme),
        }
    }
    (Look::new(themes), notes)
}

/// The theme in `folder`, named after the folder when it gives no name,
/// and the format it is kept in; `None` when there is none.
pub fn read_theme(store: &dyn Store, folder: &str) -> Option<(Theme, Option<String>)> {
    let (mut theme, format) = read::<Theme>(store, &theme_name(folder))?;
    if theme.name.is_empty() {
        theme.name = folder.to_string();
    }
    Some((theme, format))
}

/// Copy every document from one store into another: the preferences, the
/// page, the records, then each theme and its pictures. Stops at the first document holding anything this
/// app cannot read, so a copy never loses part of one; those before it are
/// copied. Says how many were. The desktop's `--copy-to`.
#[cfg(not(target_family = "wasm"))]
pub fn copy(from: &dyn Store, to: &dyn Store) -> Result<usize, String> {
    let mut copied = copy_one::<Preferences>(from, to, PREFERENCES)? + copy_one::<Page>(from, to, PAGE)?;
    for place in PLACES {
        copied += copy_one::<Records>(from, to, &data_name(place))?;
    }
    for folder in from.names(THEMES) {
        copied += copy_one::<Theme>(from, to, &theme_name(&folder))?;
        copied += copy_pictures(from, to, &format!("{THEMES}/{folder}"))?;
    }
    Ok(copied)
}

/// Copy a theme folder's pictures, whole. Only files named as a picture
/// are taken: a leftover temp file is not one. Says how many were.
#[cfg(not(target_family = "wasm"))]
fn copy_pictures(from: &dyn Store, to: &dyn Store, folder: &str) -> Result<usize, String> {
    let mut copied = 0;
    for file in from.files(folder).iter().filter(|file| skeleton_core::PictureName::from_file(file).is_ok()) {
        let name = format!("{folder}/{file}");
        let Some(bytes) = from.read_bytes(&name)? else { continue };
        to.write_bytes(&name, &bytes)?;
        copied += 1;
    }
    Ok(copied)
}

/// Copy one document, read as a `D` so it is kept the way a `D` is (in a
/// file, with its defaults as comments). 1 when it was there, else 0.
#[cfg(not(target_family = "wasm"))]
fn copy_one<D: Document>(from: &dyn Store, to: &dyn Store, name: &str) -> Result<usize, String> {
    let Some((document, format)) = read::<D>(from, name) else { return Ok(0) };
    let document = changeable(document).map_err(|problem| format!("{name}: {problem}"))?;
    write(to, name, format.as_deref(), &document)?;
    Ok(1)
}

// They use the disk or the OS, so they run on the desktop only.
#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use crate::tools;
    use serde_json::{Value, json};
    use skeleton_core::{Change, Picks, Placed, Region};

    /// What the tools would keep: a theme, the preferences and a page.
    fn fill(store: &dyn Store) {
        let mut theme = Theme::new("Ocean");
        theme.set_values(&[Change::new("dark", "color-accent", "#409CFF")]).unwrap();
        write(store, &theme_name("ocean"), Some("toml"), &theme).unwrap();
        let look = Picks { theme: Some("Ocean".to_string()), font: Some("Menlo".to_string()), ..Picks::default() };
        write(store, PREFERENCES, None, &Preferences { look, ..Preferences::default() }).unwrap();
        let tag = Placed {
            id: "hello".to_string(),
            component: "tag".to_string(),
            data: vec![("text".to_string(), "Hi".to_string())],
            region: Region::Content,
        };
        write(store, PAGE, None, &Page { components: vec![tag], notes: Vec::new() }).unwrap();
        store.write_bytes("themes/ocean/sea.jpg", b"pixels").unwrap();
    }

    /// What `load` reads, as one line, the same whatever keeps it.
    fn shown(store: &dyn Store) -> String {
        let loaded = load(store, &["Menlo".to_string()]);
        let look = &loaded.look;
        let page: Vec<&str> = loaded.page.components.iter().map(|placed| placed.data("text")).collect();
        format!("{} {} {} {page:?} {:?}", look.current().name, look.variation_name(), look.font, loaded.notes)
    }

    #[test]
    fn a_shipped_themes_picture_is_the_compiled_in_bytes_borrowed() {
        let store = Sqlite::in_memory();
        let name = PictureName::new("pebbles-dark").unwrap();
        let found = picture(&store, "Cat", name).unwrap();
        let (_, shipped) = skeleton_core::shipped_pictures("Cat").iter().find(|&&(file, _)| file == "pebbles-dark.jpg").unwrap();
        assert!(matches!(found.bytes, Cow::Borrowed(_)));
        assert_eq!(&*found.bytes, *shipped);
    }

    #[test]
    fn a_database_keeps_what_files_keep_and_both_copy_into_the_other() {
        let root = std::env::temp_dir().join(format!("skeleton-stores-{}", std::process::id()));
        let files = Files::new(&root);
        fill(&files);
        let expected = "Ocean light Menlo [\"Hi\"] []";
        assert_eq!(shown(&files), expected);

        let database = Sqlite::in_memory();
        assert_eq!(copy(&files, &database).unwrap(), 4);
        assert_eq!(shown(&database), expected);
        assert_eq!(database.read_bytes("themes/ocean/sea.jpg"), Ok(Some(b"pixels".to_vec())));

        // Back to files from nothing: the same, and written as a person reads it.
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(copy(&database, &files).unwrap(), 4);
        let shown_again = shown(&files);
        let picture = files.read_bytes("themes/ocean/sea.jpg");
        let theme_file = std::fs::read_to_string(root.join("themes/ocean/theme.md")).unwrap_or_default();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(shown_again, expected);
        assert_eq!(picture, Ok(Some(b"pixels".to_vec())));
        assert!(theme_file.contains("- color-accent: #409CFF"), "{theme_file}");
    }

    /// The shipped themes come first and keep their names: a kept theme
    /// named as one of them is not shown, and the notes say so.
    #[test]
    fn a_kept_theme_named_as_a_shipped_one_is_noted_not_shown() {
        let store = Sqlite::in_memory();
        let mut copy = Theme::new("terminal");
        copy.set_values(&[Change::new("dark", "color-accent", "#FF0000")]).unwrap();
        write(&store, &theme_name("old-terminal"), None, &copy).unwrap();
        write(&store, &theme_name("mine"), None, &Theme::new("Mine")).unwrap();

        let (look, notes) = read_themes(&store);
        let names: Vec<&str> = look.themes.iter().map(|theme| theme.name.as_str()).collect();
        assert_eq!(names, ["Default", "Abyss", "Admin", "Bolt", "Cat", "Corporate", "Cosmic", "Terminal", "Mine"]);
        assert_eq!(notes, ["themes/old-terminal/theme: terminal: a theme by that name is already shown, so this one is not"]);
        assert_eq!(look.themes[4], Theme::built_in()[4], "the shipped one is shown");
    }

    #[test]
    fn a_document_with_anything_unreadable_is_not_copied() {
        let database = Sqlite::in_memory();
        database.write(PREFERENCES, None, &serde_json::json!({ "look": { "size": "big" } }), &serde_json::Value::Null).unwrap();
        let root = std::env::temp_dir().join(format!("skeleton-stores-refused-{}", std::process::id()));
        let refused = copy(&database, &Files::new(&root)).unwrap_err();
        let left = root.exists();
        assert_eq!(refused, "preferences: [look] size: not used");
        assert!(!left, "nothing written");
    }

    #[test]
    fn the_shown_picture_comes_from_its_theme_folder() {
        let root = std::env::temp_dir().join(format!("skeleton-picture-{}", std::process::id()));
        let store = Files::new(&root);
        let mut cat: Value = serde_json::from_str(&tools::call(&store, "share_theme", json!({ "theme": "Cat" })).unwrap()).unwrap();
        cat["name"] = json!("My Cat");
        tools::call(&store, "save_theme", cat).unwrap();
        tools::call(&store, "set_preferences", json!({ "theme": "My Cat", "variation": "dark" })).unwrap();
        let shipped = skeleton_core::shipped_pictures("Cat").iter().find(|(file, _)| *file == "pebbles-dark.jpg").unwrap().1;

        let shown = load(&store, &[]).background.unwrap();
        assert_eq!((shown.theme.as_str(), shown.name.as_str(), &*shown.bytes), ("My Cat", "pebbles-dark", shipped));

        store.remove_bytes("themes/my-cat/pebbles-dark.jpg").unwrap();
        let loaded = load(&store, &[]);
        assert!(loaded.background.is_none());
        assert!(loaded.notes.contains(&"My Cat: pebbles-dark: not in the theme's folder".to_string()), "{:?}", loaded.notes);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
