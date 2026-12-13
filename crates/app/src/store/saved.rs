//! The browser's store. The browser keeps bytes, not folders, so the
//! database lives in memory and its bytes are kept as one file. `Saved`
//! remembers whether anything changed since the bytes were last taken;
//! the caller takes them after each change and writes the file. Reading
//! that file at the start, and what to do when it is missing or broken,
//! is `restore`'s: plain data in, a decision out, so desktop tests check it.

use std::cell::{Cell, RefCell};

use serde_json::Value;

use super::{Found, Sqlite, Store};

/// A database in memory, and whether it changed since its bytes were last
/// taken. Both sit in cells because a `Store` is used through `&self`
/// (Java: a mutable field behind a read-only view): `RefCell` lends the
/// database out, checked while running; `Cell` holds the one flag.
pub struct Saved {
    database: RefCell<Sqlite>,
    changed: Cell<bool>,
}

impl Saved {
    pub fn new(database: Sqlite) -> Saved {
        Saved { database: RefCell::new(database), changed: Cell::new(false) }
    }

    /// The whole database's bytes when something changed since they were
    /// last taken, else `None`. The mark is cleared only once the bytes are
    /// in hand: a failure leaves it, so the next take tries again. Bytes
    /// taken that then cannot be kept are marked again with `mark_unsaved`.
    pub fn take_unsaved(&self) -> Result<Option<Vec<u8>>, String> {
        if !self.changed.get() {
            return Ok(None);
        }
        let mut database = self.database.try_borrow_mut().map_err(|e| e.to_string())?;
        let bytes = database.bytes()?;
        self.changed.set(false);
        Ok(Some(bytes))
    }

    /// Marks the database changed again, after the bytes taken could not be
    /// kept: the next take gives them again, so the change is not lost.
    pub fn mark_unsaved(&self) {
        self.changed.set(true);
    }
}

// The borrows below cannot fail: the only other borrow is the one in
// `take_unsaved`, which calls nothing back while it holds it.
impl Store for Saved {
    fn read(&self, name: &str) -> Option<Found> {
        self.database.borrow().read(name)
    }

    /// Marks a change only when the write succeeded: a failed write left
    /// the database as it was, so there is nothing new to keep.
    fn write(&self, name: &str, format: Option<&str>, tree: &Value, defaults: &Value) -> Result<(), String> {
        self.database.borrow().write(name, format, tree, defaults)?;
        self.changed.set(true);
        Ok(())
    }

    fn names(&self, folder: &str) -> Vec<String> {
        self.database.borrow().names(folder)
    }

    fn read_bytes(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        self.database.borrow().read_bytes(name)
    }

    /// Marks a change only when it succeeded, as `write` does.
    fn write_bytes(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.database.borrow().write_bytes(name, bytes)?;
        self.changed.set(true);
        Ok(())
    }

    /// Marks a change only when it succeeded, as `write` does.
    fn remove_bytes(&self, name: &str) -> Result<(), String> {
        self.database.borrow().remove_bytes(name)?;
        self.changed.set(true);
        Ok(())
    }

    fn files(&self, folder: &str) -> Vec<String> {
        self.database.borrow().files(folder)
    }
}

/// What a start does with the bytes it read for `state.db`.
pub enum Restore {
    /// No file: a first visit. The app runs on its defaults.
    Fresh,
    /// The file was a database: the state of the last visit.
    Restored(Sqlite),
    /// The file is there but is not a database. Its bytes are handed back
    /// so the caller can keep a copy before anything writes over it.
    Unreadable { bytes: Vec<u8>, problem: String },
    /// The browser's storage could not be reached (a private window, a
    /// blocked site). The app runs on its defaults and keeps nothing.
    Unreachable(String),
}

/// Decides, from what reading `state.db` gave, what the start does.
pub fn restore(read: Result<Option<Vec<u8>>, String>) -> Restore {
    match read {
        Err(problem) => Restore::Unreachable(problem),
        Ok(None) => Restore::Fresh,
        Ok(Some(bytes)) => match Sqlite::from_bytes(&bytes) {
            Ok(database) => Restore::Restored(database),
            Err(problem) => Restore::Unreadable { bytes, problem },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_write_gives_its_bytes_once() {
        let saved = Saved::new(Sqlite::in_memory());
        assert_eq!(saved.take_unsaved().unwrap(), None);
        saved.write("page", None, &json!({ "name": { "component": "input" } }), &Value::Null).unwrap();
        let bytes = saved.take_unsaved().unwrap().expect("bytes after a write");
        assert!(Sqlite::from_bytes(&bytes).unwrap().read("page").is_some());
        assert_eq!(saved.take_unsaved().unwrap(), None);
    }

    #[test]
    fn a_written_file_marks_the_database_unsaved() {
        let saved = Saved::new(Sqlite::in_memory());
        saved.write_bytes("themes/cat/sea.jpg", b"pixels").unwrap();
        let bytes = saved.take_unsaved().unwrap().expect("bytes after a file is written");
        assert!(Sqlite::from_bytes(&bytes).unwrap().read_bytes("themes/cat/sea.jpg").unwrap().is_some());
        assert_eq!(saved.take_unsaved().unwrap(), None);
        saved.remove_bytes("themes/cat/sea.jpg").unwrap();
        assert!(saved.take_unsaved().unwrap().is_some());
        assert_eq!(saved.read_bytes("themes/cat/sea.jpg"), Ok(None));
    }

    #[test]
    fn bytes_not_kept_are_given_again() {
        let saved = Saved::new(Sqlite::in_memory());
        saved.write("page", None, &json!({ "name": { "component": "input" } }), &Value::Null).unwrap();
        saved.take_unsaved().unwrap().expect("bytes after a write");
        saved.mark_unsaved();
        assert!(saved.take_unsaved().unwrap().is_some());
    }

    #[test]
    fn a_read_gives_no_bytes() {
        let saved = Saved::new(Sqlite::in_memory());
        let _ = saved.read("page");
        let _ = saved.names("themes");
        assert_eq!(saved.take_unsaved().unwrap(), None);
    }

    #[test]
    fn the_start_restores_what_it_can_and_never_loses_a_file() {
        let mut kept = Sqlite::in_memory();
        kept.write("page", None, &json!({ "name": { "component": "input" } }), &Value::Null).unwrap();
        let database = kept.bytes().unwrap();
        assert!(matches!(restore(Ok(None)), Restore::Fresh));
        assert!(matches!(restore(Ok(Some(database))), Restore::Restored(again) if again.read("page").is_some()));
        assert!(
            matches!(restore(Ok(Some(b"junk".to_vec()))), Restore::Unreadable { bytes, problem } if bytes == b"junk" && !problem.is_empty())
        );
        assert!(matches!(restore(Err("blocked".into())), Restore::Unreachable(why) if why == "blocked"));
    }
}
