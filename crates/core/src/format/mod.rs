//! File formats. A format turns a file's text into a `File`, and a `File`
//! back into text. None knows what a file holds (a theme, the preferences, the page), and
//! none is special: whoever reads or writes a file gives its name, and
//! `for_file` picks the format by the name's extension. The build reads the
//! default theme the same way; it is a `theme.toml` only because the build
//! is where a mistake must stop everything, and it checks that file
//! strictly itself.
//!
//! Outside this module a file is a tree, JSON's shape, the same tree a
//! database keeps: `from_text` and `to_text` turn text into a tree and back.
//! A file's tree is an object: `name` (text, when the file gives one) and
//! one object per section, its values text.

mod markdown;
mod toml;

use serde_json::{Map, Value};

/// A file's content, whatever its format.
pub struct File {
    /// The theme's name, if the file gives one.
    pub name: Option<String>,
    /// Every section (`[light]`, `## look`, ...), in file order.
    pub sections: Vec<Section>,
    /// What the reader could not make sense of, one line each, ready to show.
    pub problems: Vec<String>,
}

/// One section and its pairs, in file order.
pub struct Section {
    pub name: String,
    pub pairs: Vec<Pair>,
}

/// One `key, value` pair, the value kept as text, as written.
pub struct Pair {
    pub key: String,
    pub value: String,
    /// Only when writing: a value shown for reference but not set (a
    /// default), written as a comment. Readers skip comments, so a pair
    /// they give is never one.
    pub is_default: bool,
}

/// What every file format does. (Java: an interface; `Toml` and
/// `Markdown` are its two implementations.)
pub trait Format {
    /// The extension of a file in this format, without the dot: `toml`.
    fn extension(&self) -> &'static str;

    /// Read a file's text. Never fails: whatever cannot be read becomes a
    /// problem in the `File`, and the rest still reads.
    fn read(&self, text: &str) -> File;

    /// Write a `File` as this format's text.
    fn write(&self, file: &File) -> String;
}

/// Every format, in the order a folder is searched. A new format is one
/// more file here and one more entry in this list.
const FORMATS: [&dyn Format; 2] = [&toml::Toml, &markdown::Markdown];

/// The format of the file named `file_name`, by its extension, or why there
/// is none.
pub fn for_file(file_name: &str) -> Result<&'static dyn Format, String> {
    let extension = file_name.rsplit_once('.').map(|(_, extension)| extension);
    FORMATS.into_iter().find(|format| Some(format.extension()) == extension).ok_or_else(|| {
        let known: Vec<String> = FORMATS.into_iter().map(|format| format!(".{}", format.extension())).collect();
        format!("{file_name}: not a file this app reads ({})", known.join(", "))
    })
}

/// Whether a file named `file_name` is one this app reads, or why not.
pub fn readable(file_name: &str) -> Result<(), String> {
    for_file(file_name).map(|_| ())
}

/// Every name a file called `stem` can have, one per format, in the order
/// a folder is searched: `theme` gives `theme.toml`, then `theme.md`.
pub fn file_names(stem: &str) -> impl Iterator<Item = String> {
    FORMATS.into_iter().map(move |format| format!("{stem}.{}", format.extension()))
}

/// The tree a file named `file_name` holds, read from its text, and what
/// could not be read, one line each. Fails only for a file name no format
/// has: whatever else cannot be read is a problem, and the rest still reads.
pub fn from_text(file_name: &str, text: &str) -> Result<(Value, Vec<String>), String> {
    let file = for_file(file_name)?.read(text);
    let mut problems = file.problems;
    let mut tree = Map::new();
    if let Some(name) = file.name {
        tree.insert("name".to_string(), Value::String(name));
    }
    for section in file.sections {
        if tree.contains_key(&section.name) {
            problems.push(format!("[{}]: twice; the first is kept", section.name));
            continue;
        }
        let pairs = section.pairs.into_iter().map(|pair| (pair.key, Value::String(pair.value)));
        tree.insert(section.name, Value::Object(pairs.collect()));
    }
    Ok((Value::Object(tree), problems))
}

/// The text of a file named `file_name` holding `tree`. `defaults`, the
/// same shape, hold what the document leaves as built in: each is written
/// as a comment where it belongs, so the file shows every choice and sets
/// only its own. A tree a file cannot hold (anything but a name and
/// sections of text) is refused.
pub fn to_text(file_name: &str, tree: &Value, defaults: &Value) -> Result<String, String> {
    let format = for_file(file_name)?;
    let empty = Map::new();
    let (tree, defaults) = (tree.as_object().unwrap_or(&empty), defaults.as_object().unwrap_or(&empty));
    let mut file = File { name: None, sections: Vec::new(), problems: Vec::new() };
    for key in in_order(defaults, tree) {
        if let ("name", Some(Value::String(name))) = (key.as_str(), tree.get(key)) {
            file.name = Some(name.clone());
            continue;
        }
        let (set, built_in) = (section(key, tree.get(key), &empty)?, section(key, defaults.get(key), &empty)?);
        let mut pairs = Vec::new();
        for pair_key in in_order(built_in, set) {
            let (value, is_default) = match set.get(pair_key) {
                Some(value) => (value, false),
                None => (&built_in[pair_key], true),
            };
            pairs.push(Pair { key: pair_key.clone(), value: text(key, pair_key, value)?, is_default });
        }
        file.sections.push(Section { name: key.clone(), pairs });
    }
    Ok(format.write(&file))
}

/// The keys of `first`, then those only `second` has.
fn in_order<'a>(first: &'a Map<String, Value>, second: &'a Map<String, Value>) -> impl Iterator<Item = &'a String> {
    first.keys().chain(second.keys().filter(|key| !first.contains_key(*key)))
}

/// A section of a tree: an object, or `empty` when there is none.
fn section<'a>(key: &str, value: Option<&'a Value>, empty: &'a Map<String, Value>) -> Result<&'a Map<String, Value>, String> {
    match value {
        None => Ok(empty),
        Some(Value::Object(pairs)) => Ok(pairs),
        Some(other) => Err(format!("{key}: a file holds a name and sections, not {other}")),
    }
}

/// A value as a file writes it: text as it is, a number or yes/no as text.
fn text(section: &str, key: &str, value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        Value::Number(_) | Value::Bool(_) => Ok(value.to_string()),
        other => Err(format!("[{section}] {key}: a file holds text, not {other}")),
    }
}
