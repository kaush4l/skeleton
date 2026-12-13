//! The SQLite store: each document one row of one table, its tree kept as
//! JSON text. The database is one file (for the app, `state/state.db`);
//! each write is one statement, so SQLite takes it whole or not at all.

#[cfg(not(target_family = "wasm"))]
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use super::{Found, Store};

/// The one table: a document's name and its tree.
const TABLE: &str = "CREATE TABLE IF NOT EXISTS documents (name TEXT PRIMARY KEY, tree TEXT NOT NULL) STRICT";

/// The second table: the bytes of a file (a theme's picture) by its path
/// with its extension. A document's tree cannot hold them.
const FILES_TABLE: &str = "CREATE TABLE IF NOT EXISTS files (name TEXT PRIMARY KEY, bytes BLOB NOT NULL) STRICT";

pub struct Sqlite {
    connection: Connection,
}

impl Sqlite {
    /// The database at `path`, made with its table if it is not there yet.
    /// The desktop's: in a browser the database comes from bytes.
    #[cfg(not(target_family = "wasm"))]
    pub fn open(path: &Path) -> Result<Sqlite, String> {
        let connection = Connection::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Sqlite::with(connection).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// A database in memory, gone when dropped: a test's, and the
    /// browser's on a first visit.
    #[cfg(any(test, target_family = "wasm"))]
    pub fn in_memory() -> Sqlite {
        Sqlite::with(Connection::open_in_memory().expect("memory")).expect("the table")
    }

    /// A database in memory made from the bytes of a database file, as
    /// `bytes` gives them. Bytes that are not a database are refused.
    #[cfg(any(test, target_family = "wasm"))]
    pub fn from_bytes(bytes: &[u8]) -> Result<Sqlite, String> {
        let mut connection = Connection::open_in_memory().map_err(|e| e.to_string())?;
        // A byte slice is a reader (Java: an InputStream over an array).
        // `false`: the database stays writable.
        connection.deserialize_read_exact(rusqlite::MAIN_DB, bytes, bytes.len(), false).map_err(|e| e.to_string())?;
        // SQLite looks at the bytes only when first used: making the table
        // is that first use, so it is where bytes that are not a database fail.
        Sqlite::with(connection)
    }

    /// The whole database, as the bytes of its file. `&mut`: SQLite may
    /// lend its own memory rather than copy it, so nothing may change the
    /// database while the bytes are read; they are copied out here.
    #[cfg(any(test, target_family = "wasm"))]
    pub fn bytes(&mut self) -> Result<Vec<u8>, String> {
        let data = self.connection.serialize(rusqlite::MAIN_DB).map_err(|e| e.to_string())?;
        Ok(data.to_vec())
    }

    fn with(connection: Connection) -> Result<Sqlite, String> {
        connection.execute(TABLE, []).map_err(|e| e.to_string())?;
        // Made here too, so a database kept before files existed gains it.
        connection.execute(FILES_TABLE, []).map_err(|e| e.to_string())?;
        Ok(Sqlite { connection })
    }
}

impl Store for Sqlite {
    fn read(&self, name: &str) -> Option<Found> {
        let row = self
            .connection
            .query_row("SELECT tree FROM documents WHERE name = ?1", [name], |row| row.get::<_, String>(0))
            .optional();
        let (tree, notes) = match row {
            Ok(None) => return None,
            Ok(Some(json)) => match serde_json::from_str(&json) {
                Ok(tree) => (tree, Vec::new()),
                Err(e) => (Value::Null, vec![format!("{name}: {e}")]),
            },
            Err(e) => (Value::Null, vec![format!("{name}: {e}")]),
        };
        Some(Found { tree, notes, format: None })
    }

    /// The row is made, or its tree replaced. A database keeps no defaults
    /// and has no formats.
    fn write(&self, name: &str, _format: Option<&str>, tree: &Value, _defaults: &Value) -> Result<(), String> {
        self.connection
            .execute(
                "INSERT INTO documents (name, tree) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET tree = excluded.tree",
                params![name, tree.to_string()],
            )
            .map(|_| ())
            .map_err(|e| format!("{name}: {e}"))
    }

    /// The next part of every name under `folder/`, once each.
    fn names(&self, folder: &str) -> Vec<String> {
        let prefix = format!("{folder}/");
        let Ok(mut statement) = self.connection.prepare("SELECT name FROM documents ORDER BY name") else { return Vec::new() };
        let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(0)) else { return Vec::new() };
        let mut names: Vec<String> = rows
            .flatten()
            .filter_map(|name| Some(name.strip_prefix(&prefix)?.split('/').next()?.to_string()))
            .collect();
        names.dedup();
        names
    }

    fn read_bytes(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        self.connection
            .query_row("SELECT bytes FROM files WHERE name = ?1", [name], |row| row.get::<_, Vec<u8>>(0))
            .optional()
            .map_err(|e| format!("{name}: {e}"))
    }

    /// The row is made, or its bytes replaced, in one statement.
    fn write_bytes(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.connection
            .execute(
                "INSERT INTO files (name, bytes) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET bytes = excluded.bytes",
                params![name, bytes],
            )
            .map(|_| ())
            .map_err(|e| format!("{name}: {e}"))
    }

    /// Deleting a row that is not there changes nothing, and is fine.
    fn remove_bytes(&self, name: &str) -> Result<(), String> {
        self.connection.execute("DELETE FROM files WHERE name = ?1", [name]).map(|_| ()).map_err(|e| format!("{name}: {e}"))
    }

    /// The last part of every name directly under `folder/`. Only files are
    /// in this table, so no document or folder is listed.
    fn files(&self, folder: &str) -> Vec<String> {
        let prefix = format!("{folder}/");
        let Ok(mut statement) = self.connection.prepare("SELECT name FROM files ORDER BY name") else { return Vec::new() };
        let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(0)) else { return Vec::new() };
        rows.flatten()
            .filter_map(|name| name.strip_prefix(&prefix).filter(|rest| !rest.contains('/') && !rest.starts_with('.')).map(str::to_string))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_database_as_bytes_reads_back_the_same_documents() {
        let tree = json!({ "look": { "theme": "Cat" } });
        let mut first = Sqlite::in_memory();
        first.write("preferences", None, &tree, &Value::Null).unwrap();
        let again = Sqlite::from_bytes(&first.bytes().unwrap()).unwrap();
        assert_eq!(again.read("preferences").unwrap().tree, tree);
    }

    #[test]
    fn a_database_as_bytes_keeps_its_files() {
        let mut first = Sqlite::in_memory();
        first.write_bytes("themes/cat/sea.jpg", b"pixels").unwrap();
        let again = Sqlite::from_bytes(&first.bytes().unwrap()).unwrap();
        assert_eq!(again.read_bytes("themes/cat/sea.jpg"), Ok(Some(b"pixels".to_vec())));
    }

    #[test]
    fn bytes_that_are_not_a_database_are_refused() {
        assert!(Sqlite::from_bytes(b"not a database").is_err());
    }
}
