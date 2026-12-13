//! Runs before the app is compiled (Java: a Maven plugin that generates
//! sources). It reads the component library's own list of what it has:
//! every `pub mod` in gpui-component's `src/lib.rs`, the version this app is
//! built with, and each module's first `//!` line. So the library page lists
//! every component the library has, by name, and no Rust file lists them by
//! hand: a new library version brings its new components.
//!
//! It also checks that none is forgotten: each is an element of ours
//! (`ui/elements/`), or `ui/library.md` says why not.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

// The core's own reader of Markdown, shared by source: the list needs only
// some of what it reads.
#[allow(dead_code)]
#[path = "../core/src/ui/outline.rs"]
mod outline;

fn main() {
    let lib = library_source().unwrap_or_else(|problem| panic!("gpui-component's source not found: {problem}"));
    println!("cargo::rerun-if-changed={}", lib.display());
    println!("cargo::rerun-if-changed=../../Cargo.lock");
    let text = std::fs::read_to_string(&lib).unwrap_or_else(|e| panic!("{}: {e}", lib.display()));
    let source = lib.parent().expect("lib.rs is in src/");

    let mut code = String::from("// Written by crates/app/build.rs from gpui-component's src/lib.rs.\n\n");
    code.push_str("/// Every module the component library has, by name, with its first `//!` line.\n");
    code.push_str("pub const MODULES: &[(&str, &str)] = &[\n");
    let modules: Vec<&str> = text.lines().filter_map(|line| line.trim().strip_prefix("pub mod ")?.strip_suffix(';')).collect();
    let forgotten = forgotten(&modules);
    if !forgotten.is_empty() {
        panic!("{}", forgotten.join("\n"));
    }
    for name in modules {
        writeln!(code, "    ({name:?}, {:?}),", about(source, name)).unwrap();
    }
    code.push_str("];\n");

    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("library.rs");
    std::fs::write(out, code).expect("write the library's list");
    book();
}

/// The book's folder, from this crate's folder: the router's course and
/// textbook, Markdown files linked to each other.
const BOOK: &str = "../../router/docs/learn";

/// Compile the book in, as `BOOK` in `book.rs`: each Markdown file's path
/// from the book's folder, and its words. Its README first (the way in),
/// then the folder's own files, then each folder's, in name order.
fn book() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(BOOK);
    println!("cargo::rerun-if-changed={}", root.display());
    let mut paths = Vec::new();
    markdown_files(&root, &root, &mut paths);
    paths.sort_by_key(|path| (path != "README.md", path.contains('/'), path.clone()));
    let mut code = String::from("// Written by crates/app/build.rs from router/docs/learn.\n\n");
    code.push_str("/// Every file of the book, in its order: its path from the book's folder, and its words.\n");
    code.push_str("pub const BOOK: &[(&str, &str)] = &[\n");
    for path in &paths {
        let file = root.join(path);
        println!("cargo::rerun-if-changed={}", file.display());
        writeln!(code, "    ({path:?}, include_str!({:?})),", file.display().to_string()).unwrap();
    }
    code.push_str("];\n");
    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("book.rs");
    std::fs::write(out, code).expect("write the book's list");
}

/// Every `.md` file under `folder`, as a path from `root`, `/` between.
fn markdown_files(root: &Path, folder: &Path, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { panic!("{}: the book's folder is not there", folder.display()) };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            println!("cargo::rerun-if-changed={}", path.display());
            markdown_files(root, &path, found);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            let relative = path.strip_prefix(root).expect("a file under the folder");
            found.push(relative.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
        }
    }
}

/// What is wrong with how our elements cover the library's components
/// (`modules`): one that is neither an element nor in `ui/library.md`, or
/// both; a line there that names no component. One line each.
fn forgotten(modules: &[&str]) -> Vec<String> {
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui");
    println!("cargo::rerun-if-changed={}", ui.join("elements").display());
    println!("cargo::rerun-if-changed={}", ui.join("library.md").display());
    let text = match std::fs::read_to_string(ui.join("library.md")) {
        Ok(text) => text,
        Err(e) => return vec![format!("ui/library.md: cannot read it: {e}")],
    };
    let list = outline::read(&text);
    let mut problems: Vec<String> =
        list.problems.iter().map(|(number, problem)| format!("ui/library.md, line {number}: {problem}")).collect();
    let lines: Vec<&outline::Line> = list.sections.iter().flat_map(|section| &section.lines).collect();
    // The library writes a name with `_`; our files, with `-`.
    let modules: Vec<String> = modules.iter().map(|module| module.replace('_', "-")).collect();

    for module in &modules {
        let element = ui.join("elements").join(format!("{module}.md")).is_file();
        let said = lines.iter().filter(|line| line.key == *module).count();
        match (element, said) {
            (true, 0) | (false, 1) => {}
            (true, _) => problems.push(format!("ui/library.md: {module} is an element now, so it goes from the list")),
            (false, 0) => problems.push(format!("the library's {module}: add ui/elements/{module}.md, or say why not in ui/library.md")),
            (false, _) => problems.push(format!("ui/library.md: {module} is there twice")),
        }
    }
    for line in lines {
        if !modules.contains(&line.key) {
            problems.push(format!("ui/library.md, line {}: the library has no {}", line.number, line.key));
        }
        if line.value.is_none() {
            problems.push(format!("ui/library.md, line {}: say why {} is not an element", line.number, line.key));
        }
    }
    problems
}

/// gpui-component's `src/lib.rs`, where cargo keeps the version this app is
/// built with: asked of cargo itself, offline, from the lock file.
fn library_source() -> Result<PathBuf, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    // Only what the platform being built needs: others' packages may not be downloaded.
    let target = std::env::var("TARGET").expect("cargo sets TARGET");
    let output = std::process::Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline", "--locked", "--filter-platform", &target, "--manifest-path"])
        .arg(&manifest)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let packages = metadata["packages"].as_array().ok_or("no packages in cargo metadata")?;
    let library = packages.iter().find(|package| package["name"] == "gpui-component").ok_or("no gpui-component")?;
    let manifest_path = library["manifest_path"].as_str().ok_or("no manifest_path")?;
    Ok(Path::new(manifest_path).parent().ok_or("a manifest is in a folder")?.join("src/lib.rs"))
}

/// What a module says it is: its first `//!` paragraph, else the `///`
/// paragraph over its first `pub struct`, else nothing.
fn about(source: &Path, name: &str) -> String {
    let file = [source.join(format!("{name}.rs")), source.join(name).join("mod.rs")].into_iter().find(|file| file.is_file());
    let text = file.and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let module = paragraph(lines.iter().copied().skip_while(|line| !line.starts_with("//!")), "//!");
    if !module.is_empty() {
        return module;
    }
    // The doc lines right over the first `pub struct`, read upwards.
    let Some(at) = lines.iter().position(|line| line.starts_with("pub struct ")) else { return String::new() };
    let over: Vec<&str> =
        lines[..at].iter().rev().copied().skip_while(|line| line.starts_with("#[")).take_while(|line| line.starts_with("///")).collect();
    paragraph(over.into_iter().rev(), "///")
}

/// The first paragraph of doc lines that start with `marker`, as one line.
fn paragraph<'a>(lines: impl Iterator<Item = &'a str>, marker: &str) -> String {
    let words: Vec<&str> = lines.map_while(|line| line.strip_prefix(marker)).map(str::trim).take_while(|line| !line.is_empty()).collect();
    words.join(" ")
}
