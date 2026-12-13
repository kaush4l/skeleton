//! The files store: each document a file in one folder (for the app,
//! `state/`). A name is a path: `themes/ocean/theme` is the file
//! `themes/ocean/theme.md`, or `.toml`. A file's text becomes a tree by its
//! format, and a tree becomes text the same way (the core's `from_text` and
//! `to_text`), so a person can read and edit every document as it is.

use std::path::{Path, PathBuf};

use skeleton_core::{file_names, from_text, readable, to_text};
use serde_json::Value;

use super::{Found, Store};

pub struct Files {
    root: PathBuf,
}

impl Files {
    pub fn new(root: &Path) -> Files {
        Files { root: root.to_path_buf() }
    }

    /// The folder a name's file is in, and the file's name before its
    /// extension: `themes/ocean/theme` gives `root/themes/ocean` and `theme`.
    fn place<'a>(&self, name: &'a str) -> (PathBuf, &'a str) {
        match name.rsplit_once('/') {
            Some((folder, stem)) => (self.root.join(folder), stem),
            None => (self.root.clone(), name),
        }
    }
}

impl Store for Files {
    /// The first file for `name`, in the order formats are searched. Each
    /// other file for it there is noted and not read.
    fn read(&self, name: &str) -> Option<Found> {
        let (folder, stem) = self.place(name);
        let present: Vec<String> = file_names(stem).filter(|file| folder.join(file).is_file()).collect();
        let file_name = present.first()?;
        let format = file_name.rsplit_once('.').map(|(_, extension)| extension.to_string());
        let (tree, mut notes) = match std::fs::read_to_string(folder.join(file_name)) {
            Ok(text) => from_text(file_name, &text).unwrap_or_else(|problem| (Value::Null, vec![problem])),
            Err(e) => (Value::Null, vec![format!("{file_name}: {e}")]),
        };
        for other in &present[1..] {
            notes.push(format!("{other}: not read, the folder also has {file_name}"));
        }
        Some(Found { tree, notes, format })
    }

    /// The text first, so a format no file has writes nothing; then the
    /// folder, made if it is not there; then a new file, moved over the old
    /// one, so a crash part-way never leaves half a file.
    fn write(&self, name: &str, format: Option<&str>, tree: &Value, defaults: &Value) -> Result<(), String> {
        let (folder, stem) = self.place(name);
        let kept = file_names(stem).find(|file| folder.join(file).is_file());
        let file_name = kept.unwrap_or_else(|| format!("{stem}.{}", format.unwrap_or("md")));
        let text = to_text(&file_name, tree, defaults)?;
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let next = folder.join(format!("{file_name}.next"));
        std::fs::write(&next, text).map_err(|e| format!("{}: {e}", next.display()))?;
        let file = folder.join(&file_name);
        std::fs::rename(&next, &file).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Every folder in `folder`; none when it is not there.
    fn names(&self, folder: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.root.join(folder)) else { return Vec::new() };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The file as it is: no format, no text. A missing file is none kept.
    fn read_bytes(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let path = self.root.join(name);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// As `write` does: the folder made if it is not there, a new file
    /// beside the old, then moved over it, so a crash part-way never leaves
    /// half a picture.
    fn write_bytes(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let file = self.root.join(name);
        let folder = file.parent().unwrap_or(&self.root);
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let next = PathBuf::from(format!("{}.next", file.display()));
        std::fs::write(&next, bytes).map_err(|e| format!("{}: {e}", next.display()))?;
        std::fs::rename(&next, &file).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// A file that is not there is already as asked.
    fn remove_bytes(&self, name: &str) -> Result<(), String> {
        let path = self.root.join(name);
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
            _ => Ok(()),
        }
    }

    /// Every plain file in `folder` that is not a document the app reads
    /// and not hidden; none when the folder is not there. A leftover
    /// `.next` file is listed: it is not a document, so callers choose by
    /// name what they take.
    fn files(&self, folder: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.root.join(folder)) else { return Vec::new() };
        let mut files: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|file| !file.starts_with('.') && readable(file).is_err())
            .collect();
        files.sort();
        files
    }
}
