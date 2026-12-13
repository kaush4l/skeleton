//! The blocklist build's own memory while it joins lists (owner, 12-02:
//! "every bucket joins"). Two exact lists of 300,000 synthetic names each,
//! sharing 100,000, are joined to 500,000 unique names by
//! `wickd blocklist-build exact`. The crate forbids unsafe code, so no
//! counting allocator: the build's peak is read as the process's peak
//! resident memory with and without the build (`WICK_JOIN_SKIP=1`), in
//! release: `/usr/bin/time -l <test binary> --nocapture`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use wick_router::jobs::blocklist::build::{self, fingerprint, Files, Mode, Part, Recipe, Source, HOSTS_FILE, RECIPE_FILE};

#[derive(Default)]
struct Memory(RefCell<BTreeMap<String, String>>);

impl Files for Memory {
    fn read(&self, path: &str) -> Result<Option<String>, String> {
        Ok(self.0.borrow().get(path).cloned())
    }
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.0.borrow_mut().insert(path.to_string(), text.to_string());
        Ok(())
    }
    fn remove(&self, path: &str) -> Result<(), String> {
        self.0.borrow_mut().remove(path);
        Ok(())
    }
}

/// One plain-domain list: names `from..to`, about 22 bytes each.
fn list(from: usize, to: usize) -> String {
    (from..to).map(|i| format!("n{i}.ads{}.example\n", i % 997)).collect()
}

const UNIQUE: usize = 500_000;

#[test]
fn joining_half_a_million_names_stays_bounded() -> Result<(), String> {
    let files = Memory::default();
    let (a, b) = (list(0, 300_000), list(200_000, UNIQUE));
    let source = |id: &str, text: &str| Source { id: id.into(), hash: Some(fingerprint(text).1) };
    let recipe = Recipe {
        exact: Part { lists: vec![source("stevenblack", &a), source("phishing-army", &b)], most_names: 2_000_000, ..Part::default() },
        wildcard: Part::default(),
    };
    let lists_bytes = a.len() + b.len();
    files.write("/var/lib/wick-blocklist/stevenblack.download", &a)?;
    files.write("/var/lib/wick-blocklist/phishing-army.download", &b)?;
    files.write(RECIPE_FILE, &serde_json::to_string(&recipe).map_err(|e| e.to_string())?)?;
    drop((a, b));
    if std::env::var_os("WICK_JOIN_SKIP").is_some() {
        return Ok(());
    }
    let started = std::time::Instant::now();
    let said = build::build(Mode::Exact, &files)?;
    let took = started.elapsed();
    let written = files.read(HOSTS_FILE)?.unwrap_or_default();
    println!("{said} in {took:?}; the two downloads {lists_bytes} bytes, each file written {} bytes", written.len());
    assert!(said.starts_with(&format!("{UNIQUE} names written")), "{said}");
    assert_eq!(written.lines().filter(|l| !l.starts_with('#')).map(|l| l.split_whitespace().count() - 1).sum::<usize>(), UNIQUE);
    Ok(())
}
