//! The root helper: the only part of wick-router that runs as root on the
//! board (`wickd helper`, its own service, `server/systemd/wick-helper.service`).
//!
//! Why it exists (docs/judging WB2-04, architecture O15): the part that faces
//! the network (the pages, the API, MCP) should not have root's powers, so a
//! bug there cannot become root. wickd itself runs as the user `wick` and
//! asks this helper, over a Unix socket only root and the group `wick` may
//! open (`/run/wick/helper.sock`, mode 0660), to run each program and change
//! each file a plan needs.
//!
//! What the helper does with each request ([`answer`]):
//!
//! 1. It finds the asking way in **its own compiled-in list** of ways
//!    ([`known_ways`]): the same declarations the applier uses. A way it
//!    does not know is refused; a declaration is never taken from wickd.
//! 2. It checks the request against that way's declaration (the program and
//!    the shape of its arguments, or the file's path), as both machines do.
//! 3. A file whose content could make root (or a program started as root)
//!    run something, read a file of someone's choosing, or let someone log
//!    in as root must hold only what wick itself writes there, read the way
//!    that program reads it; an upgrade names packages, never a file
//!    (`helper_content.rs`, round-3 judging WB3-05).
//! 4. It journals the change first, in its own journal
//!    (`/var/lib/wick-helper/journal.log`, chained with a key only root can
//!    read): a change line is never dropped, even when refusals fill the
//!    journal, and if the line cannot be written nothing runs (WB3-07,
//!    CD3-10). Refusals are journaled too.
//! 5. It runs the program with its argument list (never a shell) or writes
//!    the file, through the real machine (`wick_router::linux`, with every
//!    one of its limits); files are read and written without following a
//!    link someone else could have made (`helper_files.rs`, WB3-06).
//!
//! The helper reads no file of wick's to start (WB3-02, WB3-07): its limits
//! ([`PARAMETERS`]) come from its own command line, in its root-owned unit
//! (`--set key=value`), so a typo in `wickd.json` cannot stop it and a
//! compromised wickd cannot loosen them.
//!
//! The wire format is one JSON line each way, then the connection closes
//! (`wick_router::linux::HelperRequest`, `HelperAnswer`). The helper serves
//! a few requests at once (`helper_requests_at_once`) and refuses more.
//! What the helper cannot check is a file's content beyond step 3: a way
//! may write any Wi-Fi or firewall settings it declared, so a compromised
//! wickd can still change what the owner could change, but it cannot run
//! a program of its choosing as root.

use std::io::Write;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use wick_core::{Answer, Command, Parameter, Tuning, WayAbout};
use wick_router::journal::{Journal, JOURNAL_KEEP_DAYS, JOURNAL_KEPT, JOURNAL_MOST};
use wick_router::linux::{read_line, HelperAnswer, HelperAsk, HelperRequest, Linux, Powers};
use wick_router::machine::{admit_command, admit_look, bytes_from_kib, Machine, ANSWER_LIMIT, TIME_LIMIT};
use wick_router::registry;

use crate::config::REQUEST_TIMEOUT;
use crate::helper_content::{command_problem, content_problem, Accounts};
use crate::helper_files::RootFiles;
use crate::{listen, secrets};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// How many requests the helper serves at the same time.
pub const AT_ONCE: Parameter = Parameter {
    key: "helper_requests_at_once",
    label: "Root helper requests at once",
    help: "How many requests the root helper serves at the same time; more are refused until one ends. Looks of different jobs may run side by side.",
    unit: "requests",
    default: 8,
    min: 1,
    max: 64,
};

/// The helper's own limits, set only on its command line (`--set
/// key=value`, in its root-owned unit), never in `wickd.json`.
pub const PARAMETERS: &[Parameter] = &[TIME_LIMIT, ANSWER_LIMIT, REQUEST_TIMEOUT, AT_ONCE, JOURNAL_MOST, JOURNAL_KEPT, JOURNAL_KEEP_DAYS];

/// Where the helper listens, which group may talk to it, where it keeps
/// its journal, and its limits that differ from their defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub socket: PathBuf,
    pub group: String,
    pub state: PathBuf,
    pub tuning: Tuning,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            socket: PathBuf::from("/run/wick/helper.sock"),
            group: "wick".into(),
            state: PathBuf::from("/var/lib/wick-helper"),
            tuning: Tuning::default(),
        }
    }
}

impl Options {
    /// Take one `--set key=value`: a parameter of [`PARAMETERS`] with a
    /// whole number in its range.
    pub fn set(&mut self, pair: &str) -> Result<(), String> {
        let (key, value) = pair.split_once('=').ok_or_else(|| format!("--set takes key=value, not \"{pair}\"."))?;
        let parameter = PARAMETERS.iter().find(|p| p.key == key).ok_or_else(|| {
            let keys: Vec<&str> = PARAMETERS.iter().map(|p| p.key).collect();
            format!("The root helper has no limit called \"{key}\"; it has {}.", keys.join(", "))
        })?;
        let number: i64 = value.parse().map_err(|_| format!("{key} takes a whole number, not \"{value}\"."))?;
        if !self.tuning.set(parameter, number) {
            return Err(format!(
                "{} must be {}.",
                parameter.key,
                wick_core::field::range_words(parameter.min, parameter.max, parameter.unit)
            ));
        }
        Ok(())
    }
}

/// The journal's plan word for a line that records a change root made
/// (or tried to): a change line, never dropped when the journal is full,
/// where a refusal's "-" is a door line, written into half the reserve
/// (round-3 judging WB3-07; journal `Kind`).
const CHANGE: &str = "root";

/// Every way the helper will act for: every built job's ways, and wickd's
/// own reads (the listen check). Worked out from the code, never sent in.
pub fn known_ways() -> Vec<WayAbout> {
    let mut ways: Vec<WayAbout> = registry::built().iter().flat_map(|c| c.ways()).map(|w| w.about).collect();
    ways.push(listen::LOOK);
    ways.push(listen::PUBLISH);
    ways
}

/// Answer one request. `ways` is [`known_ways`]; `machine` does the work
/// (the real board, or a simulated one in tests); `accounts` are this
/// machine's (who may have an SSH key kept).
pub fn answer(request: &HelperRequest, ways: &[WayAbout], machine: &dyn Machine, journal: &Journal, accounts: &Accounts) -> HelperAnswer {
    let who = format!("{} ({} way)", one_word(&request.job), one_word(&request.way));
    let Some(about) = ways.iter().find(|w| w.job == request.job && w.id == request.way) else {
        return refuse(journal, &who, "Refused: the root helper knows no such way.");
    };
    if let Some(look) = request.ask.look() {
        if let Err(refused) = admit_look(about, &look) {
            return refuse(journal, &who, &refused);
        }
        if let HelperAsk::IsPrivate { path } = &request.ask {
            return HelperAnswer::Private(machine.is_private(about, path));
        }
        return match machine.look(about, &look) {
            Answer::Text(text) => HelperAnswer::Text(text),
            Answer::NoSuchFile => HelperAnswer::NoSuchFile,
            Answer::Failed(why) if why.starts_with("Refused") => refuse(journal, &who, &why),
            Answer::Failed(why) => HelperAnswer::Failed(why),
        };
    }
    let Some(command) = request.ask.command() else { return HelperAnswer::Failed("The root helper was asked nothing.".into()) };
    if let Err(refused) = admit_command(about, &command, usize::MAX) {
        return refuse(journal, &who, &refused);
    }
    let problem: Option<String> = match &command {
        Command::WriteFile { path, content, .. } => content_problem(about, path, content, accounts),
        _ => command_problem(&command),
    };
    if let Some(problem) = problem {
        return refuse(journal, &who, &problem);
    }
    if let Err(why) = journal.note(CHANGE, &format!("{who} ran: {}", command.short())) {
        let says = format!(
            "Refused: the root helper's journal could not be written ({why}), so nothing runs: a change nobody can trace is not made."
        );
        return HelperAnswer::Failed(says);
    }
    match machine.run(about, &command) {
        Ok(printed) => HelperAnswer::Text(printed),
        Err(why) => {
            let _ = journal.note(CHANGE, &format!("{who} failed: {why}"));
            HelperAnswer::Failed(why)
        }
    }
}

/// Journal a refusal (a line that records no change) and say it.
fn refuse(journal: &Journal, who: &str, why: &str) -> HelperAnswer {
    let _ = journal.note("-", &format!("{who} refused: {why}"));
    HelperAnswer::Failed(why.to_string())
}

/// A job or way id as the journal shows it: plain characters only, short.
fn one_word(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect()
}

/// The folders root may write in (`ReadWritePaths=` in the helper's unit):
/// the folder of every file any way declares under `changes`, and of every
/// file a declared program writes (its `--output`, round-5 SEC-11), plus
/// the helper's own state folder. Worked out from the declarations; a test
/// checks the unit file lists exactly these.
#[cfg(test)]
pub fn writable_folders() -> Vec<String> {
    let mut folders: Vec<String> = known_ways()
        .iter()
        .flat_map(|w| w.changes.iter())
        .flat_map(|change| match change.allow {
            wick_core::Allow::File { path } => vec![path],
            wick_core::Allow::Program { args, .. } => {
                args.windows(2).filter(|pair| matches!(pair[0], "--output" | "-o")).map(|pair| pair[1]).collect()
            }
            _ => vec![],
        })
        .filter_map(|pattern| {
            let fixed = pattern.split('*').next().unwrap_or(pattern);
            fixed.rsplit_once('/').map(|(folder, _)| folder.to_string())
        })
        .filter(|folder| !folder.is_empty())
        .collect();
    folders.sort();
    folders.dedup();
    // A folder inside another listed one adds nothing.
    let all = folders.clone();
    folders.retain(|f| !all.iter().any(|other| other != f && f.starts_with(&format!("{other}/"))));
    folders
}

/// The numeric id of a group, from `/etc/group` (`name:x:id:members`).
fn group_id(name: &str) -> Result<u32, String> {
    let text = std::fs::read_to_string("/etc/group").map_err(|e| format!("Could not read /etc/group: {e}."))?;
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split(':');
            let found = parts.next()?;
            let id = parts.nth(1)?;
            (found == name).then(|| id.parse().ok()).flatten()
        })
        .next()
        .ok_or_else(|| format!("There is no group called {name}; make it first (groupadd --system {name})."))
}

/// `wickd helper`: listen on the socket and answer requests, forever. It
/// reads no file of wick's: its limits are `options.tuning`.
pub fn serve(options: &Options) -> Result<(), String> {
    let get = |p: &Parameter| options.tuning.get(p);
    let answer_limit = bytes_from_kib(get(&ANSWER_LIMIT));
    let linux = Linux::new(Powers::Own, Duration::from_secs(get(&TIME_LIMIT).unsigned_abs()), answer_limit);
    let machine: Arc<dyn Machine> = Arc::new(RootFiles::new(Box::new(linux), answer_limit));
    let line_limit = Linux::new(Powers::Own, Duration::ZERO, answer_limit).line_limit();
    let journal = open_journal(&options.state, &get)?;
    let listener = bind(&options.socket, &options.group)?;
    let wait = Duration::from_secs(get(&REQUEST_TIMEOUT).unsigned_abs());
    let most = usize::try_from(get(&AT_ONCE)).unwrap_or(1);
    let ways: Arc<Vec<WayAbout>> = Arc::new(known_ways());
    journal.note(CHANGE, &format!("the root helper started on {} ({} ways known)", options.socket.display(), ways.len()))?;
    eprintln!("wickd helper: listening on {} for the group {}", options.socket.display(), options.group);
    crate::steady::watch_panics(None);
    tell_systemd_ready();
    let served = Served { machine, journal, ways, line_limit, wait, most, busy: Arc::new(AtomicUsize::new(0)) };
    serve_on(listener.incoming(), &served);
    Ok(())
}

/// What every connection's thread shares.
#[derive(Clone)]
struct Served {
    machine: Arc<dyn Machine>,
    journal: Journal,
    ways: Arc<Vec<WayAbout>>,
    line_limit: usize,
    wait: Duration,
    /// Requests served at once, at most.
    most: usize,
    /// Requests being served now.
    busy: Arc<AtomicUsize>,
}

/// One request's place among the few served at once; given back when
/// dropped, also when its thread panics (A147: a bug in one request never
/// leaves the helper "busy" for good).
struct Turn(Arc<AtomicUsize>);

impl Turn {
    fn take(busy: &Arc<AtomicUsize>, most: usize) -> Option<Turn> {
        if busy.fetch_add(1, Ordering::SeqCst) >= most {
            busy.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Turn(Arc::clone(busy)))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The socket loop: each connection on its own thread, a few at once; more
/// are told the helper is busy. A thread that cannot be started is
/// journaled and its connection closed; the loop goes on.
fn serve_on(connections: impl Iterator<Item = std::io::Result<UnixStream>>, served: &Served) {
    for connection in connections {
        let Ok(stream) = connection else { continue };
        let Some(turn) = Turn::take(&served.busy, served.most) else {
            reply(stream, &HelperAnswer::Failed("The root helper is busy; try again.".into()), served.wait);
            continue;
        };
        let mine = served.clone();
        let started = std::thread::Builder::new().name("wick-helper-request".into()).spawn(move || {
            let _turn = turn;
            serve_one_caught(stream, &mine);
        });
        if let Err(e) = started {
            let _ = served
                .journal
                .note("-", &format!("the root helper could not start a thread for a request ({e}); it was closed unanswered"));
        }
    }
}

/// [`serve_one`], with a panic caught: the asker is told the helper hit a
/// bug, the place (file and line, never the panic's message, which could
/// hold a secret) is journaled, and the helper goes on.
fn serve_one_caught(stream: UnixStream, served: &Served) {
    let spare = stream.try_clone().ok();
    let caught =
        crate::steady::catch(|| serve_one(stream, &served.ways, served.machine.as_ref(), &served.journal, served.line_limit, served.wait));
    if let Err(place) = caught {
        let _ = served.journal.note(
            "-",
            &format!("the root helper hit a bug (a panic at {place}) answering a request; it answered that it failed and goes on"),
        );
        if let Some(spare) = spare {
            reply(spare, &HelperAnswer::Failed("The root helper hit a bug answering this; its journal says where.".into()), served.wait);
        }
    }
}

/// One connection: one request line, one answer line.
fn serve_one(mut stream: UnixStream, ways: &[WayAbout], machine: &dyn Machine, journal: &Journal, line_limit: usize, wait: Duration) {
    let _ = stream.set_read_timeout(Some(wait));
    let request =
        read_line(&mut stream, line_limit).and_then(|line| serde_json::from_str::<HelperRequest>(&line).map_err(|e| e.to_string()));
    let said = match request {
        Ok(request) => answer(&request, ways, machine, journal, &Accounts::of_this_machine()),
        Err(why) => refuse(journal, "a request", &format!("Refused: it could not be read ({why})")),
    };
    reply(stream, &said, wait);
}

fn reply(mut stream: UnixStream, said: &HelperAnswer, wait: Duration) {
    let _ = stream.set_write_timeout(Some(wait));
    let line = serde_json::to_string(said).unwrap_or_else(|_| "{\"Failed\":\"The answer could not be written.\"}".into());
    let _ = stream.write_all(line.as_bytes()).and_then(|()| stream.write_all(b"\n"));
}

/// Listen on `socket`: only root and `group` may connect (mode 0660). An
/// old socket left by a stop is replaced; any other file there is not.
fn bind(socket: &Path, group: &str) -> Result<UnixListener, String> {
    let gid = group_id(group)?;
    if let Ok(meta) = std::fs::symlink_metadata(socket) {
        if !meta.file_type().is_socket() {
            return Err(format!("{} exists and is not a socket; wickd helper will not replace it.", socket.display()));
        }
        std::fs::remove_file(socket).map_err(|e| format!("Could not remove the old socket {}: {e}.", socket.display()))?;
    }
    if let Some(folder) = socket.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("Could not make {}: {e}.", folder.display()))?;
    }
    let listener = UnixListener::bind(socket).map_err(|e| format!("Could not listen on {}: {e}.", socket.display()))?;
    std::os::unix::fs::chown(socket, None, Some(gid))
        .map_err(|e| format!("Could not give {} to the group {group}: {e}.", socket.display()))?;
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o660))
        .map_err(|e| format!("Could not set the mode of {}: {e}.", socket.display()))?;
    Ok(listener)
}

/// Tell systemd the helper is ready, once its socket listens, when it runs
/// as a `Type=notify` service: one datagram, `READY=1`, to the socket
/// systemd names in `NOTIFY_SOCKET` (the sd_notify protocol). The boot
/// stage ordered after the helper then never finds the socket missing.
/// Not started by systemd: nothing to tell.
fn tell_systemd_ready() {
    let Some(target) = std::env::var_os("NOTIFY_SOCKET") else { return };
    let Ok(socket) = std::os::unix::net::UnixDatagram::unbound() else { return };
    let target = target.to_string_lossy().into_owned();
    let sent = match target.strip_prefix('@') {
        Some(name) => send_to_abstract(&socket, name),
        None => socket.send_to(b"READY=1", &target).map(|_| ()),
    };
    if let Err(e) = sent {
        eprintln!("wickd helper: could not tell systemd it is ready ({e}).");
    }
}

/// A `NOTIFY_SOCKET` that starts with `@` names a socket in Linux's
/// abstract namespace, which has no file.
#[cfg(target_os = "linux")]
fn send_to_abstract(socket: &std::os::unix::net::UnixDatagram, name: &str) -> std::io::Result<()> {
    use std::os::linux::net::SocketAddrExt;
    let address = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes())?;
    socket.send_to_addr(b"READY=1", &address).map(|_| ())
}

#[cfg(not(target_os = "linux"))]
fn send_to_abstract(_socket: &std::os::unix::net::UnixDatagram, _name: &str) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "abstract sockets exist only on Linux"))
}

/// The helper's own journal, in its own state folder (root only), chained
/// with its own key.
fn open_journal(state: &Path, get: &dyn Fn(&Parameter) -> i64) -> Result<Journal, String> {
    wick_router::files::writable_folder(state)?;
    std::fs::set_permissions(state, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("Could not make {} private: {e}.", state.display()))?;
    let (key, _) = secrets::journal_key(state)?;
    let most = u64::try_from(bytes_from_kib(get(&JOURNAL_MOST))).unwrap_or(u64::MAX);
    let kept = u32::try_from(get(&JOURNAL_KEPT)).unwrap_or(1);
    Ok(Journal::in_file(state.join("journal.log"), most, kept)
        .keeping_files_for(get(&JOURNAL_KEEP_DAYS).unsigned_abs())
        .with_chain(secrets::keyed_chain(key)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_router::jobs::wireless_network::hostapd;
    use wick_router::simulated::Simulated;

    fn ask(job: &str, way: &str, ask: HelperAsk) -> HelperRequest {
        HelperRequest { job: job.into(), way: way.into(), ask }
    }

    fn run(request: &HelperRequest) -> (HelperAnswer, Vec<String>, Simulated) {
        let board = Simulated::new();
        let journal = Journal::in_memory();
        let said = answer(request, &known_ways(), &board, &journal, &Accounts::default());
        (said, journal.recent(20), board)
    }

    fn refused(said: &HelperAnswer) -> bool {
        matches!(said, HelperAnswer::Failed(why) if why.starts_with("Refused"))
    }

    /// A machine whose every change panics: a bug in a way's code.
    struct Panics;

    const SECRET: &str = "pebble-secret-in-a-helper-panic";

    impl Machine for Panics {
        fn name(&self) -> &'static str {
            "panics"
        }
        fn look(&self, _: &WayAbout, _: &wick_core::Look) -> Answer {
            Answer::Failed("not here".into())
        }
        fn run(&self, _: &WayAbout, _: &Command) -> Result<String, String> {
            panic!("a bug in a way, holding {SECRET}");
        }
        fn has(&self, _: &wick_core::Thing) -> bool {
            true
        }
    }

    /// A147 for the root helper: a panic answering one request is caught,
    /// answered, journaled without its message, and gives its place back,
    /// so with room for one request at a time the next is still served.
    #[test]
    fn a_panic_answering_one_request_never_leaves_the_helper_busy_or_stopped() {
        crate::steady::watch_panics(None);
        let journal = Journal::in_memory();
        let served = Served {
            machine: Arc::new(Panics),
            journal: journal.clone(),
            ways: Arc::new(known_ways()),
            line_limit: 1 << 20,
            wait: Duration::from_secs(5),
            most: 1,
            busy: Arc::new(AtomicUsize::new(0)),
        };
        let write = ask(
            hostapd::WAY.job,
            hostapd::WAY.id,
            HelperAsk::WriteFile { path: "/etc/hostapd/wlp3s0.conf".into(), content: "ssid=Home\n".into(), secrets: vec![] },
        );
        let line = serde_json::to_string(&write).unwrap_or_default() + "\n";
        for round in 0..3 {
            let (theirs, mut ours) = UnixStream::pair().unwrap_or_else(|e| panic!("{e}"));
            let _ = ours.set_read_timeout(Some(Duration::from_secs(5)));
            assert!(ours.write_all(line.as_bytes()).is_ok());
            serve_on(std::iter::once(Ok(theirs)), &served);
            let said = read_line(&mut ours, 1 << 20).and_then(|l| serde_json::from_str::<HelperAnswer>(&l).map_err(|e| e.to_string()));
            assert!(
                matches!(&said, Ok(HelperAnswer::Failed(why)) if why.contains("hit a bug")),
                "round {round}: the asker is told, not left waiting or told it is busy: {said:?}"
            );
            let waited = std::time::Instant::now();
            while served.busy.load(Ordering::SeqCst) != 0 && waited.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(served.busy.load(Ordering::SeqCst), 0, "round {round}: its place was given back");
        }
        let lines = journal.recent(50);
        let bugs: Vec<&String> = lines.iter().filter(|l| l.contains("hit a bug")).collect();
        assert_eq!(bugs.len(), 3, "each panic journaled once: {lines:?}");
        assert!(bugs[0].contains("helper.rs"), "the place, by file and line: {}", bugs[0]);
        assert!(!lines.join("\n").contains(SECRET), "never the panic's message");
    }

    #[test]
    fn a_way_the_helper_does_not_know_is_refused_whatever_it_asks() {
        let (said, journal, board) = run(&ask(
            "wireless-network",
            "made-up",
            HelperAsk::Run { program: "sh".into(), args: vec!["-c".into(), "id".into()], secrets: vec![] },
        ));
        assert!(refused(&said), "{said:?}");
        assert!(board.ran().is_empty());
        assert!(journal.join("\n").contains("refused: Refused: the root helper knows no such way"));
    }

    #[test]
    fn a_program_no_way_declared_is_refused_and_journaled() {
        let (said, journal, board) = run(&ask(
            "wireless-network",
            "hostapd",
            HelperAsk::Run { program: "sh".into(), args: vec!["-c".into(), "id".into()], secrets: vec![] },
        ));
        assert!(refused(&said), "{said:?}");
        assert!(board.ran().is_empty(), "nothing ran");
        assert!(journal.join("\n").contains("wireless-network (hostapd way) refused"));
    }

    #[test]
    fn a_file_no_way_declared_is_neither_written_nor_read() {
        let write = HelperAsk::WriteFile { path: "/etc/shadow".into(), content: "root::0:0:::::\n".into(), secrets: vec![] };
        let (said, _, board) = run(&ask("wireless-network", "hostapd", write));
        assert!(refused(&said) && board.ran().is_empty());
        let (read, _, _) = run(&ask("wireless-network", "hostapd", HelperAsk::ReadFile { path: "/etc/shadow".into() }));
        assert!(refused(&read), "{read:?}");
        let (escape, _, _) = run(&ask("wireless-network", "hostapd", HelperAsk::ReadFile { path: "/etc/hostapd/../shadow".into() }));
        assert!(refused(&escape), "{escape:?}");
    }

    #[test]
    fn a_declared_change_runs_and_is_journaled_without_its_secret() {
        let write = HelperAsk::WriteFile {
            path: "/etc/hostapd/wlp3s0.conf".into(),
            content: "ssid=Home\nwpa_passphrase=very-secret-words\n".into(),
            secrets: vec!["very-secret-words".into()],
        };
        let (said, journal, board) = run(&ask(hostapd::WAY.job, hostapd::WAY.id, write));
        assert_eq!(said, HelperAnswer::Text(String::new()));
        assert!(board.file("/etc/hostapd/wlp3s0.conf").is_some_and(|t| t.starts_with("ssid=Home")));
        let journal = journal.join("\n");
        assert!(journal.contains("ran: write /etc/hostapd/wlp3s0.conf"), "{journal}");
        assert!(!journal.contains("very-secret-words"));
    }

    #[test]
    fn the_helper_answers_a_request_through_its_socket() {
        let folder = std::env::temp_dir().join(format!("wick-helper-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::create_dir_all(&folder);
        let socket = folder.join("helper.sock");
        let Ok(listener) = UnixListener::bind(&socket) else { return };
        let board: Arc<dyn Machine> = Arc::new(Simulated::new());
        let journal = Journal::in_memory();
        let served = {
            let (board, journal) = (Arc::clone(&board), journal.clone());
            std::thread::spawn(move || {
                for _ in 0..2 {
                    if let Ok((stream, _)) = listener.accept() {
                        serve_one(stream, &known_ways(), board.as_ref(), &journal, 1 << 20, Duration::from_secs(5));
                    }
                }
            })
        };
        let wickd = Linux::new(Powers::Helper(socket.clone()), Duration::from_secs(5), 1 << 20);
        let write = Command::write_file("/etc/hostapd/wlp3s0.conf", "ssid=Through the socket\n");
        assert_eq!(wickd.run(&hostapd::WAY, &write), Ok(String::new()));
        let restart = Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"]);
        assert!(wickd.run(&hostapd::WAY, &restart).is_ok());
        let _ = served.join();
        assert!(
            board.look(&hostapd::WAY, &wick_core::Look::file("/etc/hostapd/wlp3s0.conf"))
                == Answer::Text("ssid=Through the socket\n".into())
        );
        assert_eq!(journal.recent(10).iter().filter(|l| l.contains(" ran: ")).count(), 2);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_helpers_limits_come_from_its_own_command_line_never_from_wickd_json() {
        let mut options = Options::default();
        assert!(options.set("command_time_limit_seconds=30").is_ok());
        assert_eq!(options.tuning.get(&TIME_LIMIT), 30);
        let range = wick_core::field::range_words(AT_ONCE.min, AT_ONCE.max, AT_ONCE.unit);
        assert_eq!(options.set("helper_requests_at_once=0"), Err(format!("helper_requests_at_once must be {range}.")), "out of range");
        assert!(options.set("login_tries=3").is_err(), "not one of the helper's");
        assert!(options.set("journal_keep_days").is_err(), "key=value");
        assert!(!crate::config::PARAMETERS.iter().any(|p| p.key == AT_ONCE.key), "wickd.json does not hold the helper's own limit");
        let unit = include_str!("../systemd/wick-helper.service");
        assert!(!unit.contains("--settings"), "the helper's unit gives it no settings folder to read");
    }

    #[test]
    fn a_change_is_journaled_as_a_change_and_nothing_runs_when_the_journal_cannot_be_written() {
        let board = Simulated::new();
        let write = HelperAsk::WriteFile { path: "/etc/hostapd/wlp3s0.conf".into(), content: "ssid=Home\n".into(), secrets: vec![] };
        let request = ask(hostapd::WAY.job, hostapd::WAY.id, write);
        let journal = Journal::in_memory();
        assert_eq!(answer(&request, &known_ways(), &board, &journal, &Accounts::default()), HelperAnswer::Text(String::new()));
        assert!(
            journal.recent(5).iter().any(|l| l.contains(" root ") && l.contains("ran: write /etc/hostapd/wlp3s0.conf")),
            "{:?}",
            journal.recent(5)
        );
        let folder = std::env::temp_dir().join(format!("wick-helper-unwritable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::create_dir_all(&folder);
        let _ = std::fs::write(folder.join("a-file"), "");
        let unwritable = Journal::in_file(folder.join("a-file/journal.log"), 1 << 20, 1);
        let board = Simulated::new();
        let said = answer(&request, &known_ways(), &board, &unwritable, &Accounts::default());
        assert!(matches!(&said, HelperAnswer::Failed(why) if why.contains("journal could not be written")), "{said:?}");
        assert!(board.ran().is_empty(), "a change nobody can trace is not made");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn content_root_would_run_is_refused_through_the_whole_request() {
        let dnsmasq =
            wick_router::registry::find_way("address-pool", "dnsmasq").unwrap_or_else(|| panic!("the address pool's dnsmasq way"));
        let write = HelperAsk::WriteFile {
            path: "/etc/wick-dnsmasq/br-wick.conf".into(),
            content: "interface=br-wick\ndhcp-script =/var/lib/wick/x\n".into(),
            secrets: vec![],
        };
        let (said, journal, board) = run(&ask(dnsmasq.job, dnsmasq.id, write));
        assert!(refused(&said), "{said:?}");
        assert!(board.ran().is_empty());
        assert!(journal.join("\n").contains("dhcp-script"));
    }

    /// The words after `key=` on the unit's line for that key.
    fn unit_words<'a>(unit: &'a str, key: &str) -> Vec<&'a str> {
        let line = unit.lines().find(|l| l.starts_with(&format!("{key}="))).unwrap_or_default();
        let mut words: Vec<&str> = line.split_once('=').map(|(_, v)| v).unwrap_or_default().split_whitespace().collect();
        words.sort_unstable();
        words
    }

    #[test]
    fn the_helpers_unit_lets_root_write_exactly_the_declared_folders() {
        let unit = include_str!("../systemd/wick-helper.service");
        let listed: Vec<&str> = unit_words(unit, "ReadWritePaths").into_iter().map(|p| p.trim_start_matches('-')).collect();
        let mut wanted = writable_folders();
        wanted.push("/var/lib/wick-helper".into());
        wanted.sort();
        assert_eq!(listed, wanted, "update ReadWritePaths= in server/systemd/wick-helper.service");
        let made: Vec<&str> =
            unit_words(unit, "ExecStartPre").into_iter().filter(|w| w.starts_with('/') && !w.ends_with("mkdir")).collect();
        let declared: Vec<String> = writable_folders();
        assert_eq!(made, declared, "the folders made before the sandbox are the declared ones (ExecStartPre= in the helper's unit)");
    }

    /// The words of a unit line as written, in order.
    fn written_words<'a>(unit: &'a str, key: &str) -> Vec<&'a str> {
        let line = unit.lines().find(|l| l.starts_with(&format!("{key}="))).unwrap_or_default();
        line.split_once('=').map(|(_, v)| v).unwrap_or_default().split_whitespace().collect()
    }

    #[test]
    fn the_helpers_unit_is_one_sorted_list_per_line_so_merges_stay_readable() {
        let unit = include_str!("../systemd/wick-helper.service");
        let writable: Vec<&str> = written_words(unit, "ReadWritePaths");
        let made: Vec<&str> =
            written_words(unit, "ExecStartPre").into_iter().filter(|w| w.starts_with('/') && !w.ends_with("mkdir")).collect();
        for (name, list) in [("ReadWritePaths", &writable), ("mkdir", &made)] {
            let mut sorted = list.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(list, &sorted, "{name}: sorted, each folder once");
        }
        assert!(writable.iter().all(|w| w.starts_with("-/")), "a missing folder is skipped, never fatal");
        let bare: Vec<&str> = writable.iter().map(|w| w.trim_start_matches('-')).collect();
        assert!(made.iter().all(|m| bare.contains(m)), "every folder made is writable");
        let extra: Vec<&&str> = bare.iter().filter(|w| !made.contains(w)).collect();
        assert_eq!(extra, [&"/var/lib/wick-helper"], "the helper's own journal is the only folder no way declares");
        for folder in
            ["/etc/chrony/conf.d", "/etc/dnssec-trust-anchors.d", "/var/lib/wick-dnsmasq", "/var/lib/wick-gatekeeper", "/run/wick-tunnel"]
        {
            assert!(bare.contains(&folder), "batch 5's {folder} is writable");
        }
        for never in ["/etc", "/etc/ssh", "/root", "/home", "/usr", "/var/lib"] {
            assert!(!bare.contains(&never), "{never} as a whole is never writable");
        }
    }
}
