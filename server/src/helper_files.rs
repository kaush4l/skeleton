//! How the root helper touches files: never through a link someone else
//! could have made.
//!
//! In plain words: the root helper reads and writes only the files the ways
//! declared, but a path is only a name. If wick (the user wickd runs as) put
//! a link at `/etc/wick/usage.json` pointing to `/etc/shadow`, a root that
//! followed it would read the password file for wick (round-3 judging
//! WB3-06). So, before root opens a file, every part of its path is looked
//! at without following it (`lstat`):
//!
//! - a link is followed only when **root made it, in a folder only root can
//!   change** (Ubuntu's own links, such as `/etc/resolv.conf`, or the
//!   kernel's in `/proc` and `/sys`); any other link is refused;
//! - the file itself must be a plain file (not a pipe or a device) with one
//!   name only (a second name, a hard link, could be one wick made to a
//!   file of root's);
//! - it is opened with `O_NOFOLLOW` and `O_NONBLOCK`, and, on Linux, when no
//!   link was followed, the kernel's own name for what was opened
//!   (`/proc/self/fd/<n>`) must be the path asked for, so a folder swapped
//!   for a link between the look and the open is caught too.
//!
//! Writes and removals go through the real machine (`wick_router::linux`),
//! which does the same look and holds the file's folder open while it
//! writes a new file beside the old and renames it over, so a link at the
//! file's own name is replaced, never followed, and a folder swapped for a
//! link in the middle cannot send the write anywhere else. The rules
//! themselves live in `wick_router::no_links`, so wickd and the helper
//! follow one set.
//!
//! Expert terms: symlink and hard-link attacks on privileged file access
//! (CWE-59), `O_NOFOLLOW`, trusted-path checks, `/proc/self/fd` magic links.

use std::path::Path;

use wick_core::{Answer, Command, Look, Thing, WayAbout};
use wick_router::machine::{admit_look, Machine};
use wick_router::no_links::{read_without_links, untrusted_link_on_the_way, Read};

/// The real machine, with the root helper's own way of touching files.
pub struct RootFiles {
    machine: Box<dyn Machine>,
    answer_limit: usize,
}

impl RootFiles {
    pub fn new(machine: Box<dyn Machine>, answer_limit: usize) -> RootFiles {
        RootFiles { machine, answer_limit }
    }
}

impl Machine for RootFiles {
    fn name(&self) -> &'static str {
        self.machine.name()
    }

    fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
        let Look::File { path } = look else { return self.machine.look(asking, look) };
        if let Err(refused) = admit_look(asking, look) {
            return Answer::Failed(refused);
        }
        match read_without_links(Path::new(path), self.answer_limit) {
            Read::Answer(answer) => answer,
            Read::NotAllowed(why) => Answer::Failed(why),
        }
    }

    /// Writes and removals: the real machine refuses links itself
    /// (`wick_router::no_links`).
    fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
        self.machine.run(asking, command)
    }

    fn has(&self, thing: &Thing) -> bool {
        self.machine.has(thing)
    }

    fn is_private(&self, asking: &WayAbout, path: &str) -> Option<bool> {
        untrusted_link_on_the_way(Path::new(path)).ok()?;
        self.machine.is_private(asking, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;
    use wick_core::{Allow, Change};
    use wick_router::linux::{Linux, Powers};

    const FOLDER: &str = "/tmp/wick-root-files-test";

    const WAY: WayAbout = WayAbout {
        job: "test",
        id: "test",
        title: "test",
        trade_off: "",
        needs: &[],
        source: "",
        reads: &[Allow::File { path: "/tmp/wick-root-files-test/*" }],
        changes: &[Change::high(Allow::File { path: "/tmp/wick-root-files-test/*" }, "writes a test file")],
    };

    fn root_files() -> RootFiles {
        RootFiles::new(Box::new(Linux::new(Powers::Own, Duration::from_secs(5), 1024)), 1024)
    }

    /// WB3-06 through the helper's own machine: a link someone else made
    /// is never followed, for a read or a write, and a plain file is.
    #[test]
    fn the_helper_reads_and_writes_only_through_links_root_made() {
        // FOLDER is fixed (WAY must name it), so two test runs at once (two
        // worktrees) take turns: the lock is let go when this test ends or
        // its process stops.
        let turn = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(format!("{FOLDER}.lock"))
            .and_then(|f| f.lock().map(|()| f));
        assert!(turn.is_ok(), "the test's turn: {turn:?}");
        let _ = fs::remove_dir_all(FOLDER);
        let _ = fs::create_dir_all(format!("{FOLDER}/elsewhere"));
        let _ = fs::write(format!("{FOLDER}/elsewhere/shadow"), "root:$6$secret:...\n");
        let _ = std::os::unix::fs::symlink(format!("{FOLDER}/elsewhere/shadow"), format!("{FOLDER}/usage.json"));
        let _ = std::os::unix::fs::symlink(format!("{FOLDER}/elsewhere"), format!("{FOLDER}/nftables"));
        let helper = root_files();
        let read = helper.look(&WAY, &Look::file(&format!("{FOLDER}/usage.json")));
        assert!(matches!(&read, Answer::Failed(why) if why.starts_with("Refused")), "{read:?}");
        let write = Command::write_file(&format!("{FOLDER}/nftables/shadow"), "changed\n");
        assert!(helper.run(&WAY, &write).is_err_and(|why| why.starts_with("Refused")));
        assert_eq!(fs::read_to_string(format!("{FOLDER}/elsewhere/shadow")).unwrap_or_default(), "root:$6$secret:...\n");
        let plain = Command::write_file(&format!("{FOLDER}/plain.json"), "{}\n");
        assert_eq!(helper.run(&WAY, &plain), Ok(String::new()));
        assert_eq!(helper.look(&WAY, &Look::file(&format!("{FOLDER}/plain.json"))), Answer::Text("{}\n".into()));
        assert_eq!(helper.is_private(&WAY, &format!("{FOLDER}/nftables/shadow")), None, "not even a mode through a link");
        let _ = fs::remove_dir_all(FOLDER);
    }
}
