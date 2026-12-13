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
//! - **Least privilege** ([`Powers`], docs/judging WB2-04). On the board,
//!   wickd (the part that faces the network) runs as its own unprivileged
//!   user and does nothing as root itself: it asks the **root helper**
//!   (`wickd helper`, its own small service) over a Unix socket to run a
//!   program, read a file only root may read, or change a file. Each
//!   request names the way asking; the helper looks that way up in its own
//!   compiled-in list (never trusting a declaration sent to it), checks the
//!   request against it again, runs argv only, and journals every change.
//!   Probes, files anyone may read and the "is it installed" checks wickd
//!   does itself. With [`Powers::Own`] (tests, a laptop, the helper itself)
//!   everything is done here.
//!
//! - **No link someone else made** ([`crate::no_links`], round-3 WB3-06).
//!   Every file read, write and removal looks along its path first and
//!   follows a link only when root made it in a folder only root can
//!   change; a write holds its folder open, so a folder swapped for a link
//!   in the middle cannot send it anywhere else.
//!
//! Files are written so a reader never sees half a file: to a new file next
//! to the old one, then renamed over it. A file holding a secret gets mode
//! 0600 (owner only), and so does every file in a folder whose program
//! reads only owner-only files ([`OWNER_ONLY_FOLDERS`]); any other 0644.
//!
//! The helper's wire format is one JSON line each way ([`HelperRequest`],
//! [`HelperAnswer`]), then the connection closes.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use wick_core::{Answer, Command, Look, Thing, WayAbout};

use crate::machine::{admit_command, admit_look, Machine};
use crate::no_links::{self, Read as Found};

/// Folders whose program reads a file only when it is its owner's alone:
/// every file wick writes there gets mode 0600, secret or not.
/// NetworkManager ignores a keyfile in `system-connections` that others may
/// read (nm-settings-keyfile(5)), so a keyfile with no secret in it (the
/// provider's VLAN, an open Wi-Fi uplink) is written owner-only too
/// (round-3 judging NW3-04, WB3-17).
pub const OWNER_ONLY_FOLDERS: [&str; 1] = ["/etc/NetworkManager/system-connections/"];

/// The mode a file wick writes gets: owner-only (0600) when it holds a
/// secret or sits in one of the [`OWNER_ONLY_FOLDERS`], else 0644.
pub fn mode_for(path: &str, holds_a_secret: bool) -> u32 {
    if holds_a_secret || OWNER_ONLY_FOLDERS.iter().any(|folder| path.starts_with(folder)) {
        0o600
    } else {
        0o644
    }
}

/// How many lines of a failed program's error output a failure sentence
/// quotes.
const ERROR_LINES_SHOWN: usize = 3;

/// The longest wickd waits between two checks on a running program (only
/// while a command runs; nothing polls when idle). The first check after
/// its output closes is at once; then the wait starts at
/// [`FIRST_WAIT_STEP`] and doubles up to this (round-4 PC-1: a fixed 10 ms
/// step cost every program start about 10 ms).
const WAIT_STEP: Duration = Duration::from_millis(10);

/// The first wait between two checks on a program whose output has not
/// closed yet.
const FIRST_WAIT_STEP: Duration = Duration::from_micros(500);

/// After a program past its time is sent the stop signal, the longest
/// wickd waits for it to go. A program the kernel holds (a read from a dead
/// drive) cannot go until that read returns; it is then left to a thread of
/// its own that waits for it, so it never holds the caller, nor one of the
/// root helper's places (round-5 ARCH-22).
const STOP_GRACE: Duration = Duration::from_secs(2);

/// The most stopped programs that may still be there, not gone. While this
/// many are, no new program starts: each holds a thread and a process, and
/// more would only pile up behind the same stuck drive. The root helper
/// serves this many requests at once by default, so it still answers.
const MOST_NOT_GONE: usize = 8;

/// How many stopped programs are not gone yet (each one's waiting thread
/// counts itself out when it goes).
static NOT_GONE: AtomicUsize = AtomicUsize::new(0);

/// The only folders programs are looked up in.
const SYSTEM_FOLDERS: [&str; 4] = ["/usr/sbin", "/usr/bin", "/sbin", "/bin"];

/// Who does what needs root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Powers {
    /// wickd runs every program and touches every file itself: it runs as
    /// root, or it is a test, a laptop, or the root helper itself.
    Own,
    /// wickd runs as its own unprivileged user and asks the root helper at
    /// this Unix socket (`/run/wick/helper.sock` on the board).
    Helper(PathBuf),
}

/// One request to the root helper: which way asks, and what for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelperRequest {
    /// The asking way's job and id; the helper finds its declaration itself.
    pub job: String,
    pub way: String,
    pub ask: HelperAsk,
}

/// What the helper is asked to do. Each is a plain value; there is no
/// shell, no free text that becomes a command.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum HelperAsk {
    /// Run a read-only program the way declared under `reads`.
    Look { program: String, args: Vec<String> },
    /// Read a file the way declared (one wickd's own user may not read).
    ReadFile { path: String },
    /// Run a program the way declared under `changes`. `secrets` are the
    /// values to hide when the helper journals it.
    Run { program: String, args: Vec<String>, secrets: Vec<String> },
    /// Write a file the way declared; owner-only when it holds a secret.
    WriteFile { path: String, content: String, secrets: Vec<String> },
    /// Remove a file the way declared.
    RemoveFile { path: String },
    /// Is this declared file readable by its owner only?
    IsPrivate { path: String },
}

/// File contents may hold secrets: `{:?}` shows only what is asked.
impl std::fmt::Debug for HelperAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HelperAsk::Look { program, .. } => write!(f, "Look({program})"),
            HelperAsk::ReadFile { path } => write!(f, "ReadFile({path})"),
            HelperAsk::Run { program, .. } => write!(f, "Run({program})"),
            HelperAsk::WriteFile { path, .. } => write!(f, "WriteFile({path})"),
            HelperAsk::RemoveFile { path } => write!(f, "RemoveFile({path})"),
            HelperAsk::IsPrivate { path } => write!(f, "IsPrivate({path})"),
        }
    }
}

impl HelperAsk {
    /// The look this asks for, if it is one.
    pub fn look(&self) -> Option<Look> {
        match self {
            HelperAsk::Look { program, args } => Some(Look::Command { program: program.clone(), args: args.clone() }),
            HelperAsk::ReadFile { path } | HelperAsk::IsPrivate { path } => Some(Look::file(path)),
            _ => None,
        }
    }

    /// The command this asks for, if it is one.
    pub fn command(&self) -> Option<Command> {
        match self {
            HelperAsk::Run { program, args, secrets } => {
                Some(Command::Run { program: program.clone(), args: args.clone(), secrets: secrets.clone() })
            }
            HelperAsk::WriteFile { path, content, secrets } => {
                Some(Command::WriteFile { path: path.clone(), content: content.clone(), secrets: secrets.clone() })
            }
            HelperAsk::RemoveFile { path } => Some(Command::remove_file(path)),
            _ => None,
        }
    }
}

/// What the helper answers.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum HelperAnswer {
    /// A program's output, a file's content, or what a change printed.
    Text(String),
    NoSuchFile,
    /// It was refused or it failed, and why.
    Failed(String),
    /// The answer to [`HelperAsk::IsPrivate`].
    Private(Option<bool>),
}

impl std::fmt::Debug for HelperAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HelperAnswer::Text(text) => write!(f, "Text({} bytes)", text.len()),
            HelperAnswer::NoSuchFile => write!(f, "NoSuchFile"),
            HelperAnswer::Failed(why) => write!(f, "Failed({why})"),
            HelperAnswer::Private(private) => write!(f, "Private({private:?})"),
        }
    }
}

/// How much bigger than the answer limit one line on the helper's socket
/// may be (the JSON quoting of a file's content, and the other fields).
pub const HELPER_LINE_ROOM: usize = 64 * 1024;

/// The real router board.
pub struct Linux {
    /// Who does what needs root.
    powers: Powers,
    /// The longest one program may run before it is stopped.
    time_limit: Duration,
    /// The most bytes read from one program or one file.
    answer_limit: usize,
}

/// Which init system the machine under `root` has (`/` on the router; a
/// made-up folder in a test): the files the probe looks for are looked for
/// inside it.
pub fn service_manager(root: &Path) -> crate::programs::service_manager::Manager {
    crate::programs::service_manager::probe(|path| root.join(path.trim_start_matches('/')).exists())
}

impl Linux {
    pub fn new(powers: Powers, time_limit: Duration, answer_limit: usize) -> Linux {
        Linux { powers, time_limit, answer_limit }
    }

    /// The most one line on the helper's socket may be.
    pub fn line_limit(&self) -> usize {
        self.answer_limit.saturating_mul(2).saturating_add(HELPER_LINE_ROOM)
    }

    /// Ask the root helper, and wait for its answer within the time limit.
    fn ask_helper(&self, socket: &Path, asking: &WayAbout, ask: HelperAsk) -> HelperAnswer {
        let request = HelperRequest { job: asking.job.to_string(), way: asking.id.to_string(), ask };
        match self.exchange(socket, &request) {
            Ok(answer) => answer,
            Err(why) => HelperAnswer::Failed(format!("The root helper at {} could not be asked: {why}", socket.display())),
        }
    }

    fn exchange(&self, socket: &Path, request: &HelperRequest) -> Result<HelperAnswer, String> {
        let mut stream = UnixStream::connect(socket).map_err(|e| e.to_string())?;
        let wait = self.time_limit.saturating_add(HELPER_SLACK);
        stream.set_read_timeout(Some(wait)).and_then(|()| stream.set_write_timeout(Some(wait))).map_err(|e| e.to_string())?;
        let line = serde_json::to_string(request).map_err(|e| e.to_string())?;
        stream.write_all(line.as_bytes()).and_then(|()| stream.write_all(b"\n")).map_err(|e| e.to_string())?;
        let reply = read_line(&mut stream, self.line_limit())?;
        serde_json::from_str(&reply).map_err(|e| format!("its answer could not be read ({e})"))
    }

    /// Start a program and wait for it, within the time limit.
    fn execute(&self, program: &str, args: &[String]) -> Result<String, String> {
        let shown = std::iter::once(program).chain(args.iter().map(String::as_str)).collect::<Vec<_>>().join(" ");
        room_for_another(NOT_GONE.load(Ordering::SeqCst))?;
        let mut process = Process::new(program);
        process.args(args).env_clear().env("PATH", SYSTEM_FOLDERS.join(":")).env("LC_ALL", "C");
        process.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = process.spawn().map_err(|e| format!("Could not start {program}: {e}."))?;
        let (closed, output_closed) = mpsc::channel();
        let stdout = read_in_background(child.stdout.take(), self.answer_limit, Some(closed));
        let stderr = read_in_background(child.stderr.take(), self.answer_limit, None);

        let status = wait_within(child, self.time_limit, STOP_GRACE, &output_closed)
            .status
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
        Ok(no_links::text_from(out))
    }

    /// Read a file here; one wickd's own user may not read goes to the
    /// helper, when there is one.
    fn read_file(&self, asking: &WayAbout, path: &str) -> Answer {
        match no_links::read_without_links(Path::new(path), self.answer_limit) {
            Found::Answer(answer) => answer,
            Found::NotAllowed(why) => match &self.powers {
                Powers::Helper(socket) => self.ask_helper(socket, asking, HelperAsk::ReadFile { path: path.into() }).into_answer(),
                Powers::Own => Answer::Failed(why),
            },
        }
    }

    fn write_file(&self, path: &str, content: &str, holds_a_secret: bool) -> Result<String, String> {
        no_links::write_without_links(Path::new(path), content.as_bytes(), mode_for(path, holds_a_secret)).map(|()| String::new())
    }

    fn remove_file(&self, path: &str) -> Result<String, String> {
        no_links::remove_without_links(Path::new(path)).map(|()| String::new())
    }
}

impl HelperAnswer {
    fn into_answer(self) -> Answer {
        match self {
            HelperAnswer::Text(text) => Answer::Text(text),
            HelperAnswer::NoSuchFile => Answer::NoSuchFile,
            HelperAnswer::Failed(why) => Answer::Failed(why),
            HelperAnswer::Private(_) => Answer::Failed("The root helper answered something else.".into()),
        }
    }

    fn into_result(self) -> Result<String, String> {
        match self {
            HelperAnswer::Text(text) => Ok(text),
            HelperAnswer::Failed(why) => Err(why),
            HelperAnswer::NoSuchFile | HelperAnswer::Private(_) => Err("The root helper answered something else.".into()),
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
        match (look, &self.powers) {
            (Look::Command { program, args }, Powers::Helper(socket)) => {
                self.ask_helper(socket, asking, HelperAsk::Look { program: program.clone(), args: args.clone() }).into_answer()
            }
            (Look::Command { program, args }, Powers::Own) => match self.execute(program, args) {
                Ok(text) => Answer::Text(text),
                Err(why) => Answer::Failed(why),
            },
            (Look::File { path }, _) => self.read_file(asking, path),
            (Look::Probe(probe), _) => crate::probe::run(probe),
        }
    }

    fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
        admit_command(asking, command, self.answer_limit)?;
        if let Powers::Helper(socket) = &self.powers {
            let ask = match command {
                Command::Run { program, args, secrets } => {
                    HelperAsk::Run { program: program.clone(), args: args.clone(), secrets: secrets.clone() }
                }
                Command::WriteFile { path, content, secrets } => {
                    HelperAsk::WriteFile { path: path.clone(), content: content.clone(), secrets: secrets.clone() }
                }
                Command::RemoveFile { path } => HelperAsk::RemoveFile { path: path.clone() },
            };
            return self.ask_helper(socket, asking, ask).into_result();
        }
        match command {
            Command::Run { program, args, .. } => self.execute(program, args),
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
        match (no_links::untrusted_link_on_the_way(Path::new(path)), &self.powers) {
            (Ok(_), _) => no_links::owner_only_now(Path::new(path)),
            (Err(no_links::Walk::NotAllowed(_)), Powers::Helper(socket)) => {
                match self.ask_helper(socket, asking, HelperAsk::IsPrivate { path: path.into() }) {
                    HelperAnswer::Private(private) => private,
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// How much longer than the command time limit wickd waits for the helper
/// (the helper's own start, the socket, the journal line).
const HELPER_SLACK: Duration = Duration::from_secs(5);

/// Read one line (up to `limit` bytes) from a stream, without the line
/// break. A longer line is refused, not read.
pub fn read_line(stream: &mut impl Read, limit: usize) -> Result<String, String> {
    let mut line = String::new();
    let mut reader = BufReader::new(stream.take(u64::try_from(limit).unwrap_or(u64::MAX)));
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    if !line.ends_with('\n') {
        return Err(if line.len() >= limit { "the line was longer than allowed".into() } else { "the line ended early".into() });
    }
    line.pop();
    Ok(line)
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Read a pipe on its own thread, keeping at most `limit` bytes and draining
/// the rest, so the program never blocks on a full pipe. When it is done,
/// it says so on `closed`: a program has nearly always ended by then.
fn read_in_background(
    pipe: Option<impl Read + Send + 'static>,
    limit: usize,
    closed: Option<mpsc::Sender<()>>,
) -> thread::JoinHandle<(Vec<u8>, bool)> {
    thread::spawn(move || {
        let read = match pipe {
            Some(pipe) => read_bounded(pipe, limit).unwrap_or_default(),
            None => (Vec::new(), false),
        };
        if let Some(closed) = closed {
            // Nobody listening any more only means the wait is over.
            let _ = closed.send(());
        }
        read
    })
}

/// Read up to the limit; the flag says there was more.
fn read_bounded(mut source: impl Read, limit: usize) -> std::io::Result<(Vec<u8>, bool)> {
    let mut kept = Vec::new();
    source.by_ref().take(limit as u64).read_to_end(&mut kept)?;
    let more = std::io::copy(&mut source, &mut std::io::sink())? > 0;
    Ok((kept, more))
}

/// A new program may start only while fewer than [`MOST_NOT_GONE`]
/// stopped ones are still there.
fn room_for_another(not_gone: usize) -> Result<(), String> {
    if not_gone < MOST_NOT_GONE {
        return Ok(());
    }
    Err(format!(
        "{not_gone} programs wickd stopped for running too long have not ended yet (the kernel holds them, as it holds a read from a drive that stopped answering), so no new program starts until one ends."
    ))
}

/// What waiting needs of a running program: std's [`Child`], or a test's
/// stand-in for one that will not go.
trait Running: Send + 'static {
    fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>>;
    /// The stop signal (SIGKILL for a [`Child`]).
    fn kill(&mut self) -> std::io::Result<()>;
    /// Wait for it to go, however long that takes; this also reaps it, so
    /// no zombie is left.
    fn wait(&mut self) -> std::io::Result<ExitStatus>;
}

impl Running for Child {
    fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
        Child::try_wait(self)
    }
    fn kill(&mut self) -> std::io::Result<()> {
        Child::kill(self)
    }
    fn wait(&mut self) -> std::io::Result<ExitStatus> {
        Child::wait(self)
    }
}

/// How a wait ended: the program's status, `None` when it was stopped for
/// running too long; and how many times a wait step ran out before it
/// ended (round-5 RUN-15: a test counts these instead of timing them).
struct Waited {
    status: Option<ExitStatus>,
    #[cfg_attr(not(test), expect(dead_code, reason = "only PC-1's test counts the steps (RUN-15)"))]
    steps_run_out: u32,
}

/// Wait for a program to finish; stop it if it runs past the limit.
/// Between checks it waits for the program's output to close (the reader
/// says so on `output_closed`), so a program that ends is checked on at
/// once, not a fixed step later; a program that keeps running, or ends
/// without closing its output (a daemon it started holds it), is checked
/// on at a growing step, [`FIRST_WAIT_STEP`] up to [`WAIT_STEP`].
fn wait_within(mut child: impl Running, limit: Duration, grace: Duration, output_closed: &mpsc::Receiver<()>) -> Waited {
    let started = Instant::now();
    let mut step = FIRST_WAIT_STEP;
    let mut steps_run_out = 0;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Waited { status: Some(status), steps_run_out },
            Ok(None) if started.elapsed() < limit => {
                match output_closed.recv_timeout(step) {
                    // The output just closed: check again at once.
                    Ok(()) => continue,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    // Closed earlier and the program still runs: only sleep.
                    Err(mpsc::RecvTimeoutError::Disconnected) => thread::sleep(step),
                }
                steps_run_out += 1;
                step = (step * 2).min(WAIT_STEP);
            }
            _ => {
                stop(child, grace);
                return Waited { status: None, steps_run_out };
            }
        }
    }
}

/// Stop a program that ran too long: the stop signal, then up to `grace`
/// for it to go. One still there is handed to a thread of its own that
/// waits for it (and so reaps it: no zombie is left once it goes), and is
/// counted in [`NOT_GONE`] until then. Its output is read on by its two
/// reader threads and dropped.
fn stop(mut child: impl Running, grace: Duration) {
    let _ = child.kill();
    let asked = Instant::now();
    loop {
        match child.try_wait() {
            Ok(None) if asked.elapsed() < grace => thread::sleep(WAIT_STEP.min(grace)),
            Ok(None) => break,
            // Gone, or it can no longer be asked about: nothing to wait for.
            _ => return,
        }
    }
    NOT_GONE.fetch_add(1, Ordering::SeqCst);
    thread::spawn(move || {
        let _ = child.wait();
        NOT_GONE.fetch_sub(1, Ordering::SeqCst);
    });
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

    #[test]
    fn the_init_system_is_found_under_the_root_it_is_given() {
        use crate::programs::service_manager::Manager;
        let root = std::env::temp_dir().join(format!("wick-service-manager-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(service_manager(&root), Manager::Systemd, "an empty root is the board");
        std::fs::create_dir_all(root.join("etc")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(root.join("etc/openwrt_release"), "DISTRIB_ID='OpenWrt'\n").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(service_manager(&root), Manager::Procd);
        std::fs::remove_file(root.join("etc/openwrt_release")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::create_dir_all(root.join("usr/sbin")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(root.join("usr/sbin/nvram"), "").unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(root.join("etc/dd-wrt_version"), "r1\n").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(service_manager(&root), Manager::DdWrt);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn linux(limit: Duration) -> Linux {
        Linux::new(Powers::Own, limit, 1024 * 1024)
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

    /// A stand-in for a running program: it has ended once `ends_after`
    /// checks found it running (`None`: never), and the stop signal does
    /// nothing to it, as to a program the kernel holds. Its `wait` waits for
    /// the test to let it go, then says so on `reaped`.
    struct Stand {
        checks_running: u32,
        ends_after: Option<u32>,
        killed: mpsc::Sender<()>,
        let_go: mpsc::Receiver<()>,
        reaped: mpsc::Sender<()>,
    }

    impl Running for Stand {
        fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
            use std::os::unix::process::ExitStatusExt;
            if self.ends_after.is_some_and(|after| self.checks_running >= after) {
                return Ok(Some(ExitStatus::from_raw(0)));
            }
            self.checks_running += 1;
            Ok(None)
        }
        fn kill(&mut self) -> std::io::Result<()> {
            let _ = self.killed.send(());
            Ok(())
        }
        fn wait(&mut self) -> std::io::Result<ExitStatus> {
            use std::os::unix::process::ExitStatusExt;
            let _ = self.let_go.recv();
            let _ = self.reaped.send(());
            Ok(ExitStatus::from_raw(9))
        }
    }

    /// A stand-in and the test's ends of its three channels: killed, let
    /// go, reaped.
    fn stand(ends_after: Option<u32>) -> (Stand, mpsc::Receiver<()>, mpsc::Sender<()>, mpsc::Receiver<()>) {
        let ((killed, was_killed), (let_go, letting), (reaped, was_reaped)) = (mpsc::channel(), mpsc::channel(), mpsc::channel());
        (Stand { checks_running: 0, ends_after, killed, let_go: letting, reaped }, was_killed, let_go, was_reaped)
    }

    /// PC-1, counted (round-5 RUN-15): a program whose output closes as it
    /// ends is checked on again at once, so no wait step runs out. The
    /// steps are counted, not timed, so a busy machine cannot decide it.
    #[test]
    fn a_program_that_ends_at_once_is_answered_without_a_fixed_wait() {
        let (program, ..) = stand(Some(1));
        let (closed, output_closed) = mpsc::channel();
        assert!(closed.send(()).is_ok());
        let waited = wait_within(program, Duration::from_secs(5), STOP_GRACE, &output_closed);
        assert!(waited.status.is_some_and(|s| s.success()));
        assert_eq!(waited.steps_run_out, 0, "no wait step ran out");
        assert!(linux(Duration::from_secs(5)).execute("true", &[]).is_ok(), "a real program that ends at once");
    }

    /// ARCH-22: a program the stop signal does not end (the stand-in, as a
    /// read from a dead drive holds one in the kernel) does not hold the
    /// caller: the wait returns "stopped" while the program is still there,
    /// after the named grace. The program is counted as not gone and given
    /// to a thread that waits for it; when it finally goes, that thread
    /// reaps it (no zombie) and counts it out.
    #[test]
    fn a_program_the_stop_signal_does_not_end_is_left_to_a_reaper() {
        let (program, was_killed, let_go, was_reaped) = stand(None);
        let (_closed, output_closed) = mpsc::channel::<()>();
        let waited = wait_within(program, Duration::ZERO, Duration::ZERO, &output_closed);
        assert!(waited.status.is_none(), "it counts as stopped");
        assert!(was_killed.try_recv().is_ok(), "the stop signal was sent");
        assert!(was_reaped.try_recv().is_err(), "the wait returned while the program was still there");
        assert!(NOT_GONE.load(Ordering::SeqCst) >= 1, "it is counted while it is there");
        assert!(let_go.send(()).is_ok());
        assert!(was_reaped.recv().is_ok(), "once it goes, its thread reaps it");
    }

    /// ARCH-22: while [`MOST_NOT_GONE`] stopped programs are still there,
    /// no new one starts, and the refusal says why.
    #[test]
    fn no_program_starts_while_too_many_stopped_ones_are_still_there() {
        assert!(room_for_another(MOST_NOT_GONE - 1).is_ok());
        assert!(room_for_another(MOST_NOT_GONE).is_err_and(|why| why.contains("have not ended yet")));
    }

    /// ARCH-22, a real program: one that ignores the polite signal
    /// (SIGTERM) is still stopped, because the stop signal is SIGKILL, which
    /// no program can ignore; it goes within the grace and is not left
    /// counted.
    #[test]
    fn a_program_that_ignores_sigterm_is_still_stopped() {
        let result = linux(Duration::from_millis(100)).execute("sh", &["-c".into(), "trap '' TERM; sleep 30".into()]);
        assert!(result.is_err_and(|why| why.contains("was stopped")));
    }

    #[test]
    fn a_program_that_closes_its_output_and_runs_on_is_still_waited_for() {
        let started = Instant::now();
        let result = linux(Duration::from_secs(5)).execute("sh", &["-c".into(), "exec >&-; sleep 0.2; echo done >&2".into()]);
        assert!(result.is_ok(), "{result:?}");
        assert!(started.elapsed() >= Duration::from_millis(200));
    }

    #[test]
    fn a_program_that_runs_too_long_is_stopped() {
        let result = linux(Duration::from_millis(200)).execute("sleep", &["5".into()]);
        assert!(result.is_err_and(|why| why.contains("was stopped")));
    }

    #[test]
    fn a_failing_program_says_how_it_failed() {
        let result = linux(Duration::from_secs(5)).execute("ls", &["/nonexistent-wick-folder".into()]);
        assert!(result.is_err_and(|why| why.contains("failed (exit")));
    }

    #[test]
    fn output_larger_than_the_limit_is_refused() {
        let tiny = Linux::new(Powers::Own, Duration::from_secs(5), 16);
        let result = tiny.execute("ls", &["-la".into(), "/".into()]);
        assert!(result.is_err_and(|why| why.contains("printed more than wickd reads")));
    }

    #[test]
    fn a_secret_file_is_written_owner_only() {
        let folder = std::env::temp_dir().join(format!("wick-linux-test-{}", std::process::id()));
        let path = folder.join("secret.conf");
        let board = Linux::new(Powers::Own, Duration::from_secs(1), 1024);
        assert!(board.write_file(&path.display().to_string(), "wpa_passphrase=x\n", true).is_ok());
        let mode = fs::metadata(&path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        assert_eq!(mode, 0o600);
        let _ = fs::remove_dir_all(&folder);
    }

    /// NW3-04, WB3-17: NetworkManager ignores a keyfile others may read, so
    /// every keyfile is owner-only, even one with no secret in it (the
    /// provider's VLAN, an open Wi-Fi uplink); other files only when they
    /// hold a secret.
    #[test]
    fn every_networkmanager_keyfile_is_owner_only_even_without_a_secret() {
        assert_eq!(mode_for("/etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection", false), 0o600);
        assert_eq!(mode_for("/etc/NetworkManager/system-connections/wick-uplink-wifi.nmconnection", true), 0o600);
        assert_eq!(mode_for("/etc/hostapd/wlp3s0.conf", true), 0o600);
        assert_eq!(mode_for("/etc/hostapd/wlp3s0.conf", false), 0o644);
        assert_eq!(mode_for("/etc/NetworkManager/dnsmasq-shared.d/wick.conf", false), 0o644);
    }

    #[test]
    fn it_tells_an_owner_only_file_from_one_everyone_may_read() {
        const PRIVATE: WayAbout = WayAbout { reads: &[Allow::File { path: "/tmp/wick-linux-private-test/*" }], ..TEST };
        let folder = Path::new("/tmp/wick-linux-private-test");
        // The folder's name is fixed (the declaration above must name it), so
        // two test runs at once (two worktrees) take turns: the lock is let
        // go when this test ends or its process stops.
        let turn = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open("/tmp/wick-linux-private-test.lock")
            .and_then(|f| f.lock().map(|()| f));
        assert!(turn.is_ok(), "the test's turn: {turn:?}");
        let _ = fs::remove_dir_all(folder);
        let write = |name: &str, mode| no_links::write_without_links(&folder.join(name), b"k", mode).is_ok();
        assert!(write("key", 0o600) && write("list", 0o644));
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
