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
//! 3. A file whose content could make root run a program (a systemd unit, a
//!    dnsmasq or sysctl file) must hold nothing that runs anything except
//!    what wick itself writes there ([`content_problem`]).
//! 4. It runs the program with its argument list (never a shell) or writes
//!    the file, through the real machine (`wick_router::linux`, with every
//!    one of its limits), and journals every change and every refusal in its
//!    own journal (`/var/lib/wick-helper/journal.log`, chained with a key
//!    only root can read).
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

use wick_core::{Answer, Command, Parameter, WayAbout};
use wick_router::journal::{Journal, JOURNAL_KEEP_DAYS, JOURNAL_KEPT, JOURNAL_MOST};
use wick_router::linux::{read_line, HelperAnswer, HelperAsk, HelperRequest, Linux, Powers};
use wick_router::machine::{admit_command, admit_look, bytes_from_kib, Machine, ANSWER_LIMIT, TIME_LIMIT};
use wick_router::registry;

use crate::config::{Config, REQUEST_TIMEOUT};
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

/// Where the helper listens, which group may talk to it, and where it
/// keeps its journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub settings: PathBuf,
    pub socket: PathBuf,
    pub group: String,
    pub state: PathBuf,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            settings: PathBuf::from("/etc/wick"),
            socket: PathBuf::from("/run/wick/helper.sock"),
            group: "wick".into(),
            state: PathBuf::from("/var/lib/wick-helper"),
        }
    }
}

/// Every way the helper will act for: every built job's ways, and wickd's
/// own reads (the listen check). Worked out from the code, never sent in.
pub fn known_ways() -> Vec<WayAbout> {
    let mut ways: Vec<WayAbout> = registry::built().iter().flat_map(|c| c.ways()).map(|w| w.about).collect();
    ways.push(listen::LOOK);
    ways.push(listen::PUBLISH);
    ways
}

/// Answer one request. `ways` is [`known_ways`]; `machine` does the work
/// (the real board, or a simulated one in tests).
pub fn answer(request: &HelperRequest, ways: &[WayAbout], machine: &dyn Machine, journal: &Journal) -> HelperAnswer {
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
            Answer::Failed(why) => HelperAnswer::Failed(why),
        };
    }
    let Some(command) = request.ask.command() else { return HelperAnswer::Failed("The root helper was asked nothing.".into()) };
    if let Err(refused) = admit_command(about, &command, usize::MAX) {
        return refuse(journal, &who, &refused);
    }
    if let Command::WriteFile { path, content, .. } = &command {
        if let Some(problem) = content_problem(about, path, content) {
            return refuse(journal, &who, &problem);
        }
    }
    let _ = journal.note("-", &format!("{who} ran: {}", command.short()));
    match machine.run(about, &command) {
        Ok(printed) => HelperAnswer::Text(printed),
        Err(why) => {
            let _ = journal.note("-", &format!("{who} failed: {why}"));
            HelperAnswer::Failed(why)
        }
    }
}

fn refuse(journal: &Journal, who: &str, why: &str) -> HelperAnswer {
    let _ = journal.note("-", &format!("{who} refused: {why}"));
    HelperAnswer::Failed(why.to_string())
}

/// A job or way id as the journal shows it: plain characters only, short.
fn one_word(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect()
}

/// dnsmasq options that run a program or read more settings from a file of
/// someone's choosing; wick never writes them.
const DNSMASQ_RUNS: &[&str] = &["dhcp-script", "dhcp-luascript", "dhcp-scriptuser", "conf-file", "conf-dir", "conf-script", "servers-file"];

/// Why this file's content may not be written by root, if it may not: a
/// file whose content could make root (or a program started as root) run
/// something must hold only what wick itself writes there.
///
/// - systemd units (`/etc/systemd/system/`): only the schedules way writes
///   them; every line must be one of the keys it writes, and the one
///   program line must be `ExecStart=/usr/bin/install -D -m 600 /dev/null
///   <a file the way declared>`. No `%` (systemd's specifier sign) anywhere.
/// - dnsmasq files: none of the options that run a program or read another
///   settings file ([`DNSMASQ_RUNS`]).
/// - sysctl files: network keys (`net.`) only; `kernel.` keys such as
///   `core_pattern` can name a program to run.
pub fn content_problem(about: &WayAbout, path: &str, content: &str) -> Option<String> {
    if path.starts_with("/etc/systemd/system/") {
        return unit_problem(about, content).map(|why| format!("Refused: {path}: {why}"));
    }
    if path.contains("dnsmasq") {
        let runs = content.lines().map(str::trim).find(|line| DNSMASQ_RUNS.iter().any(|key| line.split('=').next() == Some(*key)));
        return runs.map(|line| {
            format!("Refused: {path} may not hold \"{}\": dnsmasq would run or read something wick never writes.", key_of(line))
        });
    }
    if let Some(why) = services_problem(path, content) {
        return Some(format!("Refused: {path}: {why}"));
    }
    if path.starts_with("/etc/sysctl") {
        let other = content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(';'))
            .find(|l| !l.starts_with("net."));
        return other.map(|line| format!("Refused: {path} may set network keys (net.) only, not \"{}\".", key_of(line)));
    }
    None
}

/// SSH's and rsyslog's files (rows 94, 100): each may hold only what the
/// admin access and system jobs write, because sshd and rsyslog run as root
/// and both can be told to run a program (`AuthorizedKeysCommand`,
/// `ForceCommand`, a key's `command=` option; rsyslog's `omprog` and
/// modules).
fn services_problem(path: &str, content: &str) -> Option<String> {
    let mut lines = content.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    if path.starts_with("/etc/ssh/sshd_config.d/") {
        const SSHD_KEYS: [&str; 3] = ["AuthorizedKeysFile", "PasswordAuthentication", "KbdInteractiveAuthentication"];
        let other =
            lines.find(|l| !SSHD_KEYS.contains(&l.split_whitespace().next().unwrap_or_default()) || l.replace("%u", "").contains('%'));
        return other.map(|l| format!("an SSH rule file may set only {}, not \"{}\".", SSHD_KEYS.join(", "), key_of(l)));
    }
    if path.starts_with("/etc/ssh/wick-keys/") {
        let key_types = ["ssh-", "ecdsa-sha2-", "sk-"];
        let other = lines.find(|l| !key_types.iter().any(|t| l.starts_with(t)));
        return other.map(|_| "a key file may hold only plain public keys, never options such as command=.".into());
    }
    if path.starts_with("/etc/rsyslog.d/") {
        let forward =
            |l: &str| l.starts_with("*.* action(type=\"omfwd\" ") && l.ends_with(')') && l.matches(['(', ')', '$', '`']).count() == 2;
        let other = lines.find(|l| !forward(l));
        return other
            .map(|_| "an rsyslog file may only forward the log (one omfwd action a line), never load a module or run a program.".into());
    }
    None
}

/// The key of a `key=value` line, for a refusal sentence.
fn key_of(line: &str) -> String {
    line.split('=').next().unwrap_or_default().trim().chars().take(40).collect()
}

/// The keys a schedules unit file may hold (`systemd_timers.rs` writes
/// exactly these).
const UNIT_KEYS: &[&str] = &["Description", "OnCalendar", "AccuracySec", "Persistent", "Unit", "WantedBy", "Type", "ExecStart"];

/// The only program a unit may run: leave an empty note file.
const UNIT_PROGRAM: &str = "/usr/bin/install -D -m 600 /dev/null ";

fn unit_problem(about: &WayAbout, content: &str) -> Option<String> {
    if content.contains('%') {
        return Some("a unit file may not hold %, systemd's specifier sign.".into());
    }
    for line in content.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if matches!(line, "[Unit]" | "[Timer]" | "[Service]" | "[Install]") {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { return Some(format!("\"{}\" is not a key=value line.", key_of(line))) };
        if !UNIT_KEYS.contains(&key) {
            return Some(format!("wick never writes the key {}.", key_of(line)));
        }
        if key == "Type" && value != "oneshot" {
            return Some("a schedule's service is Type=oneshot.".into());
        }
        if key == "ExecStart" {
            let note = value.strip_prefix(UNIT_PROGRAM).unwrap_or_default();
            let declared = admit_command(about, &Command::remove_file(note), usize::MAX).is_ok();
            if note.is_empty() || note.contains(char::is_whitespace) || !declared {
                return Some("its program may only leave a note file the way declared.".into());
            }
        }
    }
    None
}

/// The folders root may write in (`ReadWritePaths=` in the helper's unit):
/// the folder of every file any way declares under `changes`, plus the
/// helper's own state folder. Worked out from the declarations; a test
/// checks the unit file lists exactly these.
#[cfg(test)]
pub fn writable_folders() -> Vec<String> {
    let mut folders: Vec<String> = known_ways()
        .iter()
        .flat_map(|w| w.changes.iter())
        .filter_map(|change| match change.allow {
            wick_core::Allow::File { path } => Some(path),
            _ => None,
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

/// `wickd helper`: listen on the socket and answer requests, forever.
pub fn serve(options: &Options) -> Result<(), String> {
    let config = Config::load(&options.settings)?;
    let get = |p: &Parameter| config.get(p);
    let answer_limit = bytes_from_kib(get(&ANSWER_LIMIT));
    let machine: Arc<dyn Machine> = Arc::new(Linux::new(Powers::Own, Duration::from_secs(get(&TIME_LIMIT).unsigned_abs()), answer_limit));
    let line_limit = Linux::new(Powers::Own, Duration::ZERO, answer_limit).line_limit();
    let journal = open_journal(&options.state, &get)?;
    let listener = bind(&options.socket, &options.group)?;
    let wait = Duration::from_secs(get(&REQUEST_TIMEOUT).unsigned_abs());
    let most = usize::try_from(get(&AT_ONCE)).unwrap_or(1);
    let busy = Arc::new(AtomicUsize::new(0));
    let ways: Arc<Vec<WayAbout>> = Arc::new(known_ways());
    let _ = journal.note("-", &format!("the root helper started on {} ({} ways known)", options.socket.display(), ways.len()));
    eprintln!("wickd helper: listening on {} for the group {}", options.socket.display(), options.group);
    tell_systemd_ready();
    for connection in listener.incoming() {
        let Ok(stream) = connection else { continue };
        if busy.fetch_add(1, Ordering::SeqCst) >= most {
            busy.fetch_sub(1, Ordering::SeqCst);
            reply(stream, &HelperAnswer::Failed("The root helper is busy; try again.".into()), wait);
            continue;
        }
        let (machine, journal, ways, busy) = (Arc::clone(&machine), journal.clone(), Arc::clone(&ways), Arc::clone(&busy));
        std::thread::spawn(move || {
            serve_one(stream, &ways, machine.as_ref(), &journal, line_limit, wait);
            busy.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(())
}

/// One connection: one request line, one answer line.
fn serve_one(mut stream: UnixStream, ways: &[WayAbout], machine: &dyn Machine, journal: &Journal, line_limit: usize, wait: Duration) {
    let _ = stream.set_read_timeout(Some(wait));
    let request =
        read_line(&mut stream, line_limit).and_then(|line| serde_json::from_str::<HelperRequest>(&line).map_err(|e| e.to_string()));
    let said = match request {
        Ok(request) => answer(&request, ways, machine, journal),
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
    use wick_router::jobs::schedules::systemd_timers;
    use wick_router::jobs::wireless_network::hostapd;
    use wick_router::simulated::Simulated;

    fn ask(job: &str, way: &str, ask: HelperAsk) -> HelperRequest {
        HelperRequest { job: job.into(), way: way.into(), ask }
    }

    fn run(request: &HelperRequest) -> (HelperAnswer, Vec<String>, Simulated) {
        let board = Simulated::new();
        let journal = Journal::in_memory();
        let said = answer(request, &known_ways(), &board, &journal);
        (said, journal.recent(20), board)
    }

    fn refused(said: &HelperAnswer) -> bool {
        matches!(said, HelperAnswer::Failed(why) if why.starts_with("Refused"))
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
    fn a_unit_file_may_only_leave_a_note_file() {
        let way = systemd_timers::WAY;
        let ours = "[Unit]\nDescription=wick-router schedule night (start): tell wickd it is time\n\n[Service]\nType=oneshot\nExecStart=/usr/bin/install -D -m 600 /dev/null /var/lib/wick/schedules/due/night-start\n";
        assert_eq!(content_problem(&way, "/etc/systemd/system/wick-schedule-night-start.service", ours), None);
        let shell = ours.replace("/usr/bin/install -D -m 600 /dev/null /var/lib/wick/schedules/due/night-start", "/bin/sh -c id");
        assert!(content_problem(&way, "/etc/systemd/system/wick-schedule-night-start.service", &shell).is_some());
        let pre = format!("{ours}ExecStartPre=/bin/sh -c id\n");
        assert!(content_problem(&way, "/etc/systemd/system/wick-schedule-night-start.service", &pre).is_some());
        let elsewhere = ours.replace("/var/lib/wick/schedules/due/night-start", "/etc/cron.d/x");
        assert!(content_problem(&way, "/etc/systemd/system/wick-schedule-night-start.service", &elsewhere).is_some());
        assert!(content_problem(&way, "/etc/systemd/system/wick-schedule-x.timer", "[Timer]\nOnCalendar=%h\n").is_some());
    }

    #[test]
    fn a_dnsmasq_or_sysctl_file_cannot_make_root_run_something() {
        let way = hostapd::WAY;
        assert!(content_problem(&way, "/etc/NetworkManager/dnsmasq-shared.d/wick.conf", "hostsdir=/etc/wick/dnsmasq/hosts.d\n").is_none());
        assert!(content_problem(&way, "/etc/NetworkManager/dnsmasq-shared.d/wick.conf", "dhcp-script=/tmp/x\n").is_some());
        assert!(content_problem(&way, "/etc/wick-dnsmasq/br-wick.conf", " conf-dir=/tmp\n").is_some());
        assert!(content_problem(&way, "/etc/sysctl.d/90-wick.conf", "net.ipv4.ip_forward=1\n").is_none());
        assert!(content_problem(&way, "/etc/sysctl.d/90-wick.conf", "kernel.core_pattern=|/tmp/x\n").is_some());
    }

    #[test]
    fn ssh_and_rsyslog_files_cannot_make_root_run_something() {
        let way = hostapd::WAY;
        let drop_in = "/etc/ssh/sshd_config.d/01-wick.conf";
        assert!(content_problem(
            &way,
            drop_in,
            "# keys for: ubuntu\nAuthorizedKeysFile .ssh/authorized_keys /etc/ssh/wick-keys/%u\nPasswordAuthentication no\n"
        )
        .is_none());
        assert!(content_problem(&way, drop_in, "AuthorizedKeysCommand /bin/sh -c x\n").is_some());
        assert!(content_problem(&way, drop_in, "AuthorizedKeysFile /tmp/%h\n").is_some());
        assert!(content_problem(&way, "/etc/ssh/wick-keys/ubuntu", "ssh-ed25519 AAAAC3Nz you@laptop\n").is_none());
        assert!(content_problem(&way, "/etc/ssh/wick-keys/ubuntu", "command=\"/bin/sh\" ssh-ed25519 AAAA\n").is_some());
        let forward = "*.* action(type=\"omfwd\" target=\"192.0.2.10\" port=\"514\" protocol=\"udp\")\n";
        assert!(content_problem(&way, "/etc/rsyslog.d/60-wick-remote.conf", forward).is_none());
        assert!(content_problem(&way, "/etc/rsyslog.d/60-wick-remote.conf", "module(load=\"omprog\")\n").is_some());
        assert!(content_problem(
            &way,
            "/etc/rsyslog.d/60-wick-remote.conf",
            "*.* action(type=\"omfwd\" target=\"x\") action(type=\"omprog\")\n"
        )
        .is_some());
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
