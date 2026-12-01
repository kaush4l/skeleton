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
//! Writes and removals go through the real machine (`wick_router::linux`,
//! which writes a new file beside the old and renames it over, so a link
//! at the file's own name is replaced, never followed) only after the same
//! look at every folder on the way. A folder swapped for a link in the
//! moment between that look and the write is not caught here; closing that
//! needs the write itself to refuse links (`openat2` with
//! `RESOLVE_NO_SYMLINKS`), which the round-3 fixes record lists.
//!
//! Expert terms: symlink and hard-link attacks on privileged file access
//! (CWE-59), `O_NOFOLLOW`, trusted-path checks, `/proc/self/fd` magic links.

use std::fs;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

use wick_core::{Answer, Command, Look, Thing, WayAbout};
use wick_router::machine::{admit_look, Machine};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// root's user id.
const ROOT: u32 = 0;

/// The mode bits that let the group or everyone else change a folder.
const WRITABLE_BY_OTHERS: u32 = 0o022;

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
        read_without_links(Path::new(path), self.answer_limit)
    }

    fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
        if let Command::WriteFile { path, .. } | Command::RemoveFile { path } = command {
            if let Some(folder) = Path::new(path).parent() {
                if let Err(Walk::Refused(why)) = untrusted_link_on_the_way(folder) {
                    return Err(why);
                }
            }
        }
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

/// Read a file as root, refusing links someone else could have made (see
/// the file header). At most `limit` bytes.
pub fn read_without_links(path: &Path, limit: usize) -> Answer {
    let followed = match untrusted_link_on_the_way(path) {
        Ok(followed) => followed,
        Err(Walk::Missing) => return Answer::NoSuchFile,
        Err(Walk::Refused(why)) => return Answer::Failed(why),
    };
    let mut options = fs::OpenOptions::new();
    options.read(true);
    let mut flags = libc::O_NONBLOCK;
    if !followed.last_is_a_link {
        flags |= libc::O_NOFOLLOW;
    }
    options.custom_flags(flags);
    let file = match options.open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Answer::NoSuchFile,
        Err(e) => return Answer::Failed(format!("Refused: {} could not be opened without following a link ({e}).", path.display())),
    };
    if let Err(refused) = plain_file_with_one_name(&file, path) {
        return Answer::Failed(refused);
    }
    if !followed.any {
        if let Err(refused) = opened_what_was_asked(&file, path) {
            return Answer::Failed(refused);
        }
    }
    let mut bytes = Vec::new();
    let most = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    match file.take(most).read_to_end(&mut bytes) {
        Ok(read) if read > limit => Answer::Failed(format!("{} is larger than wickd reads.", path.display())),
        Ok(_) => Answer::Text(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) => Answer::Failed(format!("Could not read {}: {e}.", path.display())),
    }
}

/// What the walk along a path found: whether any part was a (trusted)
/// link, and whether the last part is one.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Followed {
    pub any: bool,
    pub last_is_a_link: bool,
}

/// Why a walk along a path stopped.
#[derive(Debug, PartialEq, Eq)]
pub enum Walk {
    /// A part of the path does not exist (the file, or a folder on the way).
    Missing,
    /// A part may not be followed, or could not be looked at: why.
    Refused(String),
}

/// Look at every part of an absolute path, from `/` down, without following
/// it. A link is allowed only when root made it in a folder only root can
/// change; any other link is refused with a sentence.
pub fn untrusted_link_on_the_way(path: &Path) -> Result<Followed, Walk> {
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return Err(Walk::Refused(format!("Refused: {} is not a plain absolute path.", path.display())));
    }
    let mut so_far = PathBuf::from("/");
    let mut followed = Followed::default();
    for part in path.components().skip(1) {
        let folder = so_far.clone();
        so_far.push(part);
        let meta = match fs::symlink_metadata(&so_far) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Walk::Missing),
            Err(e) => return Err(Walk::Refused(format!("Refused: {} could not be looked at ({e}).", so_far.display()))),
        };
        let is_link = meta.file_type().is_symlink();
        if is_link && !(meta.uid() == ROOT && only_root_changes(&folder)) {
            return Err(Walk::Refused(format!(
                "Refused: {} is a link that root did not make in a folder only root can change, so the root helper will not follow it.",
                so_far.display()
            )));
        }
        followed.any |= is_link;
        followed.last_is_a_link = is_link;
    }
    Ok(followed)
}

/// Is this folder root's, and closed to everyone else's changes?
fn only_root_changes(folder: &Path) -> bool {
    fs::metadata(folder).is_ok_and(|m| m.uid() == ROOT && m.mode() & WRITABLE_BY_OTHERS == 0)
}

/// The opened file must be a plain file with one name: not a pipe that
/// would hold the helper, not a device, not a second name (a hard link)
/// for a file kept elsewhere.
fn plain_file_with_one_name(file: &fs::File, path: &Path) -> Result<(), String> {
    let meta = file.metadata().map_err(|e| format!("Could not look at {}: {e}.", path.display()))?;
    if !meta.file_type().is_file() {
        return Err(format!("Refused: {} is not a plain file.", path.display()));
    }
    if meta.nlink() > 1 {
        return Err(format!("Refused: {} has more than one name (a hard link), so it may be another file.", path.display()));
    }
    Ok(())
}

/// On Linux, the kernel's own name for the opened file must be the path
/// asked for: a folder swapped for a link after the walk shows here.
#[cfg(target_os = "linux")]
fn opened_what_was_asked(file: &fs::File, path: &Path) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let opened = fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
        .map_err(|e| format!("Refused: what was opened for {} could not be checked ({e}).", path.display()))?;
    if opened != path {
        return Err(format!("Refused: {} led somewhere else ({}), so it was not read.", path.display(), opened.display()));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn opened_what_was_asked(_file: &fs::File, _path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("wick-root-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let _ = fs::create_dir_all(&folder);
        // macOS keeps the temporary folder behind a link (/var -> private/var).
        fs::canonicalize(&folder).unwrap_or(folder)
    }

    #[test]
    fn a_plain_file_is_read() {
        let folder = folder("plain");
        let file = folder.join("usage.json");
        let _ = fs::write(&file, "{}\n");
        assert_eq!(read_without_links(&file, 1024), Answer::Text("{}\n".into()));
        assert_eq!(read_without_links(&folder.join("missing.json"), 1024), Answer::NoSuchFile);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_link_someone_else_made_to_a_secret_file_is_never_followed() {
        let folder = folder("link");
        let secret = folder.join("shadow");
        let _ = fs::write(&secret, "root:$6$secret:...\n");
        let planted = folder.join("usage.json");
        let _ = std::os::unix::fs::symlink(&secret, &planted);
        let read = read_without_links(&planted, 1024);
        assert!(matches!(&read, Answer::Failed(why) if why.starts_with("Refused") && why.contains("link")), "{read:?}");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_folder_swapped_for_a_link_is_refused_for_reads_and_writes() {
        let folder = folder("swapped");
        let elsewhere = folder.join("elsewhere");
        let _ = fs::create_dir_all(&elsewhere);
        let _ = fs::write(elsewhere.join("wick_gatekeeper.nft"), "secret\n");
        let nftables = folder.join("nftables");
        let _ = std::os::unix::fs::symlink(&elsewhere, &nftables);
        let read = read_without_links(&nftables.join("wick_gatekeeper.nft"), 1024);
        assert!(matches!(&read, Answer::Failed(why) if why.starts_with("Refused")), "{read:?}");
        assert!(matches!(untrusted_link_on_the_way(&nftables), Err(Walk::Refused(_))), "a write into it is refused too");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_second_name_for_a_file_or_a_pipe_is_refused() {
        let folder = folder("hard");
        let original = folder.join("original");
        let _ = fs::write(&original, "x\n");
        let second = folder.join("second.json");
        let _ = fs::hard_link(&original, &second);
        let read = read_without_links(&second, 1024);
        assert!(matches!(&read, Answer::Failed(why) if why.contains("more than one name")), "{read:?}");
        let read = read_without_links(&folder, 1024);
        assert!(matches!(&read, Answer::Failed(why) if why.contains("not a plain file")), "{read:?}");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_relative_path_or_one_that_climbs_is_refused() {
        assert!(untrusted_link_on_the_way(Path::new("etc/wick/usage.json")).is_err());
        assert!(untrusted_link_on_the_way(Path::new("/etc/wick/../shadow")).is_err());
    }

    #[test]
    fn a_file_larger_than_the_limit_is_not_read() {
        let folder = folder("large");
        let file = folder.join("big");
        let _ = fs::write(&file, "0123456789");
        assert!(matches!(read_without_links(&file, 4), Answer::Failed(why) if why.contains("larger")));
        let _ = fs::remove_dir_all(&folder);
    }
}
