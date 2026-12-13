//! Stores: where the app keeps its documents, a source it reads them from
//! and a destination it writes them to. Two kinds today: `Files`, a folder
//! with each document in a Markdown or TOML file, and `Sqlite`, a database
//! with each document a row. Every store keeps the same thing, a tree
//! (JSON's shape), so a document never knows which store it came from.
//! (Java: an interface, `Store`, with two implementations.)
//!
//! A document is named by a path: `preferences`, `page`,
//! `themes/ocean/theme`. How a name is kept is the store's: a file
//! `themes/ocean/theme.md`, or a row named `themes/ocean/theme`.

// A folder of files: the desktop's; a browser gives a page no folder.
#[cfg(not(target_family = "wasm"))]
mod files;
// The browser's store: it keeps the database in memory and hands out its
// bytes to keep as one file. Desktop tests check it; the desktop app has
// no use for it, so it is not built there.
#[cfg(any(test, target_family = "wasm"))]
mod saved;
// The router's places, over the app's own store (remote.rs says how).
pub mod remote;
mod sqlite;

#[cfg(not(target_family = "wasm"))]
pub use files::Files;
// Only the browser's code uses these from outside; the tests sit in `saved`.
pub use remote::{Remote, RouterCache};
#[cfg(target_family = "wasm")]
pub use saved::{Restore, Saved, restore};
pub use sqlite::Sqlite;

use serde_json::Value;

/// A document as a store gives it.
pub struct Found {
    /// What is kept: `Null` when nothing could be read.
    pub tree: Value,
    /// What could not be read, one line each.
    pub notes: Vec<String>,
    /// The format it is kept in, for a file: `md` or `toml`.
    pub format: Option<String>,
}

/// What every store does.
pub trait Store {
    /// The document kept as `name`, or `None` when none is.
    fn read(&self, name: &str) -> Option<Found>;

    /// Keep `tree` as `name`, whole: a failure part-way leaves what was kept
    /// before. `defaults` are what the document leaves as built in, for a
    /// store that shows them (a file, as comments). `format`: for a file
    /// store, the format of a new file, Markdown when `None`; a file already
    /// kept stays in its own.
    fn write(&self, name: &str, format: Option<&str>, tree: &Value, defaults: &Value) -> Result<(), String>;

    /// The names one step under `folder`, in name order: `themes` gives
    /// `ocean`, `terminal`.
    fn names(&self, folder: &str) -> Vec<String>;

    /// The bytes kept as `name`, a path with its extension
    /// (`themes/cat/sea.jpg`), or `None` when none are. A picture is kept
    /// as bytes because no tree can hold it.
    fn read_bytes(&self, name: &str) -> Result<Option<Vec<u8>>, String>;

    /// Keep `bytes` as `name`, whole: a failure part-way leaves what was
    /// kept before.
    fn write_bytes(&self, name: &str, bytes: &[u8]) -> Result<(), String>;

    /// Forget the bytes kept as `name`. Fine when none are: the aim is that
    /// none are kept.
    fn remove_bytes(&self, name: &str) -> Result<(), String>;

    /// The file name of every file of bytes in `folder`, in name order:
    /// `themes/cat` gives `sea.jpg`. Never a document, a folder or a hidden
    /// file.
    fn files(&self, folder: &str) -> Vec<String>;
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn both_stores_keep_bytes_beside_documents() {
        let root = std::env::temp_dir().join(format!("skeleton-bytes-{}", std::process::id()));
        let files = Files::new(&root);
        let database = Sqlite::in_memory();
        for store in [&files as &dyn Store, &database] {
            store.write("themes/cat/theme", None, &serde_json::json!({ "name": "Cat" }), &Value::Null).unwrap();
            assert_eq!(store.read_bytes("themes/cat/sea.jpg"), Ok(None));
            store.write_bytes("themes/cat/sea.jpg", b"one").unwrap();
            store.write_bytes("themes/cat/sea.jpg", b"two").unwrap();
            assert_eq!(store.read_bytes("themes/cat/sea.jpg"), Ok(Some(b"two".to_vec())));
            assert_eq!(store.files("themes/cat"), ["sea.jpg"]);
            store.remove_bytes("themes/cat/sea.jpg").unwrap();
            store.remove_bytes("themes/cat/sea.jpg").unwrap();
            assert_eq!(store.read_bytes("themes/cat/sea.jpg"), Ok(None));
            assert!(store.files("themes/cat").is_empty());
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
