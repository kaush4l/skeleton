//! Reads a build folder and its part library from disk into a `Bench`.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use bench_core::bench::{Bench, resolve};
use bench_core::build::parse_build;
use bench_core::library::Library;
use bench_core::part::{Part, parse_part};

/// A file or folder that could not be read, and why.
#[derive(Debug)]
pub struct LoadError {
  pub path: PathBuf,
  pub what: String,
}

impl LoadError {
  fn new(path: &Path, what: impl fmt::Display) -> LoadError {
    LoadError { path: path.to_path_buf(), what: what.to_string() }
  }
}

// Java: like overriding `toString()`; `{}` on a LoadError prints this text.
impl fmt::Display for LoadError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "ERROR {}: {}", self.path.display(), self.what)
  }
}

pub fn load_bench(build_dir: &Path) -> Result<Bench, LoadError> {
  let build_path = build_dir.join("build.toml");
  // `map_err` turns the io error into our LoadError; `?` returns early if it failed.
  let text = fs::read_to_string(&build_path).map_err(|e| LoadError::new(&build_path, e))?;
  let build = parse_build(&text).map_err(|e| LoadError::new(&build_path, e))?;
  let library_dir = build_dir.join(&build.library);
  let library = load_library(&library_dir)?;
  resolve(&build, &library).map_err(|e| LoadError::new(&build_path, e))
}

fn load_library(library_dir: &Path) -> Result<Library, LoadError> {
  let mut parts = Vec::new();
  for folder in sorted_folders(library_dir)? {
    parts.push(load_part(&folder)?);
  }
  Library::new(parts).map_err(|e| LoadError::new(library_dir, e))
}

/// The sub-folders of `dir` in name order; plain files such as `.DS_Store` are skipped.
fn sorted_folders(dir: &Path) -> Result<Vec<PathBuf>, LoadError> {
  let entries = fs::read_dir(dir).map_err(|e| LoadError::new(dir, e))?;
  let mut folders = Vec::new();
  for entry in entries {
    let path = entry.map_err(|e| LoadError::new(dir, e))?.path();
    if path.is_dir() {
      folders.push(path);
    }
  }
  folders.sort();
  Ok(folders)
}

fn load_part(folder: &Path) -> Result<Part, LoadError> {
  let part_path = folder.join("part.toml");
  if !part_path.is_file() {
    return Err(LoadError::new(folder, "no part.toml in this folder"));
  }
  let text = fs::read_to_string(&part_path).map_err(|e| LoadError::new(&part_path, e))?;
  let part = parse_part(&text).map_err(|e| LoadError::new(&part_path, e))?;
  // `let ... else`: take the folder name or return the error at once.
  let Some(name) = folder.file_name().and_then(|n| n.to_str()) else {
    return Err(LoadError::new(folder, "folder name is not valid text"));
  };
  if part.id != name {
    let what = format!("id \"{}\" does not match its folder \"{}\"", part.id, name);
    return Err(LoadError::new(&part_path, what));
  }
  Ok(part)
}
