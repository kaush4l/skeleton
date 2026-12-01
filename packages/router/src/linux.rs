//! The real machine: runs programs and reads and writes files on the router
//! board.
//!
//! How it keeps the board safe:
//!
//! - **Only what the way declared.** Every look and command is checked
//!   against the asking way's declaration first (see `machine.rs`).
//! - **Never a shell.** A program is started with its exact argument list
//!   (`std::process::Command`), so a value typed on a page stays one
//!   argument and can never become a second command.
//! - **A clean environment.** Programs start with only `PATH` (system folders
//!   only) and `LC_ALL=C`, so they are found in the same place every time
//!   and print in the same language our parsers read.
//! - **A time limit** ([`crate::machine::TIME_LIMIT`]). A program that runs
//!   too long is stopped, so one stuck command cannot hang the server.
//! - **A size limit** ([`crate::machine::ANSWER_LIMIT`]). Larger output is
//!   refused, not read.
//! - **Least privilege.** Looks run as the user wickd runs as. Changes may run
//!   behind a fixed privilege prefix from `wickd.json` (for example
//!   `["sudo", "-n"]`; `-n` makes sudo fail instead of asking for a
//!   password). A file only root may read is read with `<prefix> cat`.
//!
//! The only programs wickd starts on its own, rather than for a way's
//! declared command, are `cat`, `install` and `rm`, behind the privilege
//! prefix, to read, write or remove a file the way declared.
//!
//! Files are written so a reader never sees half a file: without a prefix,
//! to a new file next to the old one, then renamed over it; with a prefix,
//! to a private scratch folder (mode 0700), then put in place with
//! `install`. A file holding a secret gets mode 0600 (owner only), any other
//! 0644.

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use wick_core::{Answer, Command, Look, Thing, WayAbout};

use crate::machine::{admit_command, admit_look, Machine};

/// How many lines of a failed program's error output a failure sentence
/// quotes.
const ERROR_LINES_SHOWN: usize = 3;

/// How often a running program is checked on while wickd waits for it
/// (only while a command runs; nothing polls when idle).
const WAIT_STEP: Duration = Duration::from_millis(10);

/// The only folders programs are looked up in.
const SYSTEM_FOLDERS: [&str; 4] = ["/usr/sbin", "/usr/bin", "/sbin", "/bin"];

/// The real router board.
pub struct Linux {
    /// Put before every changing command, e.g. `["sudo", "-n"]`. Empty: run
    /// as wickd's own user (wickd itself has the powers it needs).
    privilege: Vec<String>,
    /// The longest one program may run before it is stopped.
    time_limit: Duration,
    /// The most bytes read from one program or one file.
    answer_limit: usize,
    /// A private folder for files on their way into place.
    scratch: PathBuf,
    staged: AtomicU64,
}

impl Linux {
    pub fn new(privilege: Vec<String>, time_limit: Duration, answer_limit: usize, scratch: PathBuf) -> Result<Linux, String> {
        if let Some(first) = privilege.first() {
            if first.is_empty() || first.contains('\0') || first.starts_with('-') {
                return Err("The privilege prefix in wickd.json must start with a program name, like [\"sudo\", \"-n\"].".into());
            }
        }
        if !privilege.is_empty() {
            make_private_folder(&scratch)?;
        }
        Ok(Linux { privilege, time_limit, answer_limit, scratch, staged: AtomicU64::new(0) })
    }

    fn privileged(&self) -> bool {
        !self.privilege.is_empty()
    }

    /// Start a program and wait for it, within the time limit.
    fn execute(&self, program: &str, args: &[String], with_privilege: bool) -> Result<String, String> {
        let mut argv: Vec<String> = Vec::new();
        if with_privilege {
            argv.extend(self.privilege.iter().cloned());
        }
        argv.push(program.to_string());
        argv.extend(args.iter().cloned());
        let shown = argv.join(" ");

        let mut process = Process::new(&argv[0]);
        process.args(&argv[1..]).env_clear().env("PATH", SYSTEM_FOLDERS.join(":")).env("LC_ALL", "C");
        process.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = process.spawn().map_err(|e| format!("Could not start {}: {e}.", argv[0]))?;
        let stdout = read_in_background(child.stdout.take(), self.answer_limit);
        let stderr = read_in_background(child.stderr.take(), self.answer_limit);

        let status = wait_within(&mut child, self.time_limit)
            .ok_or_else(|| format!("`{shown}` ran longer than {} s and was stopped.", self.time_limit.as_secs()))?;
        let (out, out_too_long) = stdout.join().unwrap_or_default();
        let (err, _) = stderr.join().unwrap_or_default();
        if out_too_long {
            return Err(format!("`{shown}` printed more than wickd reads ({} KiB).", self.answer_limit / 1024));
        }
        if !status.success() {
            let why = String::from_utf8_lossy(&err).lines().take(ERROR_LINES_SHOWN).collect::<Vec<_>>().join(" ");
            let code = status.code().map_or("a signal".to_string(), |c| format!("exit {c}"));
            return Err(format!("`{shown}` failed ({code}): {}", if why.is_empty() { "it said nothing" } else { &why }));
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    fn read_file(&self, path: &str) -> Answer {
        match fs::File::open(path) {
            Ok(file) => match read_bounded(file, self.answer_limit) {
                Ok((bytes, false)) => Answer::Text(String::from_utf8_lossy(&bytes).into_owned()),
                Ok((_, true)) => Answer::Failed(format!("{path} is larger than wickd reads.")),
                Err(e) => Answer::Failed(format!("Could not read {path}: {e}.")),
            },
            Err(e) if e.kind() == ErrorKind::NotFound => Answer::NoSuchFile,
            Err(e) if e.kind() == ErrorKind::PermissionDenied && self.privileged() => {
                match self.execute("cat", &["--".into(), path.into()], true) {
                    Ok(text) => Answer::Text(text),
                    Err(why) if why.contains("No such file") => Answer::NoSuchFile,
                    Err(why) => Answer::Failed(why),
                }
            }
            Err(e) => Answer::Failed(format!("Could not read {path}: {e}.")),
        }
    }

    fn write_file(&self, path: &str, content: &str, private: bool) -> Result<String, String> {
        let mode = if private { 0o600 } else { 0o644 };
        if !self.privileged() {
            return write_in_place(Path::new(path), content.as_bytes(), mode);
        }
        let number = self.staged.fetch_add(1, Ordering::Relaxed);
        let staging = self.scratch.join(format!("staged-{}-{number}", std::process::id()));
        write_new(&staging, content.as_bytes(), 0o600)?;
        let staging_text = staging.to_string_lossy().into_owned();
        let args = ["-D".to_string(), "-m".into(), format!("{mode:o}"), "--".into(), staging_text, path.into()];
        let installed = self.execute("install", &args, true);
        let _ = fs::remove_file(&staging);
        installed
    }

    fn remove_file(&self, path: &str) -> Result<String, String> {
        if self.privileged() {
            return self.execute("rm", &["-f".into(), "--".into(), path.into()], true);
        }
        match fs::remove_file(path) {
            Ok(()) => Ok(String::new()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("Could not remove {path}: {e}.")),
        }
    }
}

impl Machine for Linux {
    fn name(&self) -> &'static str {
        "linux"
    }

    fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
        if let Err(refused) = admit_look(asking, look) {
            return Answer::Failed(refused);
        }
        match look {
            Look::Command { program, args } => match self.execute(program, args, false) {
                Ok(text) => Answer::Text(text),
                Err(why) => Answer::Failed(why),
            },
            Look::File { path } => self.read_file(path),
            Look::Probe(probe) => crate::probe::run(probe),
        }
    }

    fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
        admit_command(asking, command, self.answer_limit)?;
        match command {
            Command::Run { program, args, .. } => self.execute(program, args, self.privileged()),
            Command::WriteFile { path, content, .. } => self.write_file(path, content, command.holds_a_secret()),
            Command::RemoveFile { path } => self.remove_file(path),
        }
    }

    fn has(&self, thing: &Thing) -> bool {
        match thing {
            Thing::Program(name) => !name.contains('/') && SYSTEM_FOLDERS.iter().any(|folder| is_executable(&Path::new(folder).join(name))),
            Thing::File(path) => Path::new(path).exists(),
        }
    }

    fn is_private(&self, asking: &WayAbout, path: &str) -> Option<bool> {
        admit_look(asking, &Look::file(path)).ok()?;
        fs::metadata(path).ok().map(|m| m.permissions().mode() & 0o077 == 0)
    }
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Read a pipe on its own thread, keeping at most `limit` bytes and draining
/// the rest, so the program never blocks on a full pipe.
fn read_in_background(pipe: Option<impl Read + Send + 'static>, limit: usize) -> thread::JoinHandle<(Vec<u8>, bool)> {
    thread::spawn(move || match pipe {
        Some(pipe) => read_bounded(pipe, limit).unwrap_or_default(),
        None => (Vec::new(), false),
    })
}

/// Read up to the limit; the flag says there was more.
fn read_bounded(mut source: impl Read, limit: usize) -> std::io::Result<(Vec<u8>, bool)> {
    let mut kept = Vec::new();
    source.by_ref().take(limit as u64).read_to_end(&mut kept)?;
    let more = std::io::copy(&mut source, &mut std::io::sink())? > 0;
    Ok((kept, more))
}

/// Wait for a program to finish; stop it if it runs past the limit.
fn wait_within(child: &mut Child, limit: Duration) -> Option<std::process::ExitStatus> {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if started.elapsed() < limit => thread::sleep(WAIT_STEP),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// Write to `<path>.wick-new`, then rename it over `path`: readers see the
/// old file or the new one, never half of one.
fn write_in_place(path: &Path, content: &[u8], mode: u32) -> Result<String, String> {
    let folder = path.parent().ok_or_else(|| format!("{} has no folder.", path.display()))?;
    fs::create_dir_all(folder).map_err(|e| format!("Could not make {}: {e}.", folder.display()))?;
    let mut fresh = path.as_os_str().to_owned();
    fresh.push(".wick-new");
    let fresh = PathBuf::from(fresh);
    write_new(&fresh, content, mode)?;
    fs::rename(&fresh, path).map_err(|e| format!("Could not put {} in place: {e}.", path.display()))?;
    Ok(String::new())
}

/// Create (or replace) a file with exactly this content and mode.
fn write_new(path: &Path, content: &[u8], mode: u32) -> Result<(), String> {
    let _ = fs::remove_file(path);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .map_err(|e| format!("Could not create {}: {e}.", path.display()))?;
    file.write_all(content).and_then(|()| file.sync_all()).map_err(|e| format!("Could not write {}: {e}.", path.display()))?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|e| format!("Could not set the mode of {}: {e}.", path.display()))
}

fn make_private_folder(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| format!("Could not make the scratch folder {}: {e}.", folder.display()))?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).map_err(|e| format!("Could not make {} private: {e}.", folder.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::{Allow, Change};

    const TEST: WayAbout = WayAbout {
        job: "test",
        id: "test",
        title: "test",
        trade_off: "",
        needs: &[],
        source: "",
        reads: &[Allow::Program { program: "ls", args: &["…"] }, Allow::File { path: "/nonexistent/*" }],
        changes: &[Change::high(Allow::File { path: "/etc/hostapd/*.conf" }, "sets the radio")],
    };

    fn linux(limit: Duration) -> Linux {
        Linux::new(Vec::new(), limit, 1024 * 1024, PathBuf::new()).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn an_undeclared_program_is_refused_before_it_starts() {
        let answer = linux(Duration::from_secs(5)).look(&TEST, &Look::command("sh", &["-c", "echo hi"]));
        assert!(matches!(answer, Answer::Failed(why) if why.starts_with("Refused")));
    }

    #[test]
    fn a_missing_file_is_an_answer_not_a_failure() {
        assert_eq!(linux(Duration::from_secs(5)).look(&TEST, &Look::file("/nonexistent/wick-test-file")), Answer::NoSuchFile);
    }

    #[test]
    fn an_undeclared_write_is_refused() {
        assert!(linux(Duration::from_secs(5)).run(&TEST, &Command::write_file("/tmp/wick-test", "x")).is_err());
    }

    #[test]
    fn a_program_that_runs_too_long_is_stopped() {
        let started = Instant::now();
        let result = linux(Duration::from_millis(200)).execute("sleep", &["5".into()], false);
        assert!(result.is_err_and(|why| why.contains("was stopped")));
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn a_failing_program_says_how_it_failed() {
        let result = linux(Duration::from_secs(5)).execute("ls", &["/nonexistent-wick-folder".into()], false);
        assert!(result.is_err_and(|why| why.contains("failed (exit")));
    }

    #[test]
    fn output_larger_than_the_limit_is_refused() {
        let tiny = Linux::new(Vec::new(), Duration::from_secs(5), 16, PathBuf::new()).unwrap_or_else(|e| panic!("{e}"));
        let result = tiny.execute("ls", &["-la".into(), "/".into()], false);
        assert!(result.is_err_and(|why| why.contains("printed more than wickd reads")));
    }

    #[test]
    fn a_secret_file_is_written_owner_only() {
        let folder = std::env::temp_dir().join(format!("wick-linux-test-{}", std::process::id()));
        let path = folder.join("secret.conf");
        assert!(write_in_place(&path, b"wpa_passphrase=x\n", 0o600).is_ok());
        let mode = fs::metadata(&path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        assert_eq!(mode, 0o600);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn it_tells_an_owner_only_file_from_one_everyone_may_read() {
        const PRIVATE: WayAbout = WayAbout { reads: &[Allow::File { path: "/tmp/wick-linux-private-test/*" }], ..TEST };
        let folder = Path::new("/tmp/wick-linux-private-test");
        let _ = fs::remove_dir_all(folder);
        assert!(write_in_place(&folder.join("key"), b"k", 0o600).is_ok() && write_in_place(&folder.join("list"), b"l", 0o644).is_ok());
        let board = linux(Duration::from_secs(5));
        assert_eq!(board.is_private(&PRIVATE, "/tmp/wick-linux-private-test/key"), Some(true));
        assert_eq!(board.is_private(&PRIVATE, "/tmp/wick-linux-private-test/list"), Some(false));
        assert_eq!(board.is_private(&PRIVATE, "/tmp/wick-linux-private-test/none"), None, "no such file: cannot tell");
        assert_eq!(board.is_private(&TEST, "/tmp/wick-linux-private-test/key"), None, "not declared: not even its mode is read");
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn it_finds_installed_programs_only_in_system_folders() {
        let board = linux(Duration::from_secs(5));
        assert!(board.has(&Thing::Program("ls")));
        assert!(!board.has(&Thing::Program("no-such-program-wick")));
        assert!(!board.has(&Thing::Program("../bin/ls")), "a name with a path is never found");
    }
}
