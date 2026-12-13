//! A document: what the app keeps (a theme, the preferences, the page). It
//! is kept as a tree, JSON's shape, whatever keeps it: a source gives the
//! tree and a destination takes it (a Markdown or TOML file, a row in a
//! database). A document only maps the tree onto itself and back; it never
//! knows where the tree came from. Reading is lenient: what cannot be used
//! becomes a note, and the rest still reads.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::format;

/// What every kind of document does (Java: an interface). Its `Default`
/// is the empty document: what a source that holds nothing usable gives.
pub trait Document: Default {
    /// Read from a tree, as a source gives it. Anything that cannot be used
    /// is noted, and the rest still reads.
    fn from_tree(tree: Value) -> Self;

    /// The tree to keep: only what the document sets itself; what it leaves
    /// as built in is left out. Notes are not kept.
    fn to_tree(&self) -> Value;

    /// Everything the document could set, at its built-in value, the same
    /// shape as `to_tree`. A file shows each one it leaves unset as a
    /// comment; a database keeps none. Nothing, unless a document says.
    fn defaults(&self) -> Value {
        Value::Null
    }

    /// What its source held that could not be used, one line each.
    fn notes(&mut self) -> &mut Vec<String>;

    /// Read from the text of a file named `file_name`, in that file's
    /// format. Fails only for a file name no format has.
    fn from_file(file_name: &str, text: &str) -> Result<Self, String> {
        let (tree, problems) = format::from_text(file_name, text)?;
        let mut document = Self::from_tree(tree);
        // What the format could not read comes first, as it came first.
        document.notes().splice(0..0, problems);
        Ok(document)
    }

    /// The text of a file named `file_name`, in that file's format.
    fn to_file(&self, file_name: &str) -> Result<String, String> {
        format::to_text(file_name, &self.to_tree(), &self.defaults())
    }
}

/// A document that is a plain struct, read from a tree by serde (Java:
/// Jackson's `treeToValue`): the struct's fields are the tree's keys.
/// Whatever the tree holds that the struct does not take is noted, one line
/// each. A tree it cannot take at all (a list where it takes text) gives
/// the struct's default, with a note saying why.
pub fn read_struct<T: Serialize + DeserializeOwned + Default>(tree: Value) -> (T, Vec<String>) {
    // Nothing kept: nothing set.
    if tree.is_null() {
        return (T::default(), Vec::new());
    }
    match serde_json::from_value::<T>(tree.clone()) {
        Ok(read) => {
            // What was taken, written back as a tree: any key the source has
            // and this lacks was not used.
            let taken = serde_json::to_value(&read).unwrap_or(Value::Null);
            let mut notes = Vec::new();
            note_unused(&tree, &taken, None, &mut notes);
            (read, notes)
        }
        Err(e) => (T::default(), vec![e.to_string()]),
    }
}

/// Note each key of `tree` that `taken` lacks, in a section or at the top.
fn note_unused(tree: &Value, taken: &Value, section: Option<&str>, notes: &mut Vec<String>) {
    let (Value::Object(tree), Value::Object(taken)) = (tree, taken) else { return };
    for (key, value) in tree {
        match (taken.get(key), section) {
            (Some(inner), None) => note_unused(value, inner, Some(key), notes),
            (Some(_), Some(_)) => {}
            (None, Some(section)) => notes.push(format!("[{section}] {key}: not used")),
            (None, None) if value.is_object() => notes.push(format!("[{key}]: not used")),
            (None, None) => notes.push(format!("{key}: not used")),
        }
    }
}
