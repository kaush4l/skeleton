//! `wickd install`: put wick on this machine in one step (F-55).
//!
//! In plain words: the README's dozen commands ("Run it on the board"), done
//! by the program itself. `wickd install` alone looks at the machine and
//! shows the steps it would take, and changes nothing. `wickd install
//! --apply`, as root, takes them in order and stops at the first that fails.
//! It can be run again: a step that is already true is said so and skipped,
//! so a second run after a good one has nothing to do, and a run with a
//! newer wickd writes only what changed and starts again only the services
//! that changed (that is the upgrade).
//!
//! It never locks the owner out (DOC-2): the first guard lets in only
//! loopback, the home bridge `br-wick` and Tailscale. On a machine with no
//! `br-wick` its files are put in place but it is not enabled, and the words
//! say why and how to enable it later; `--first-guard-anyway` enables it
//! anyway, after the warning. It never asks for, reads or prints the admin
//! password or a token: it ends by saying how to set the password.
//!
//! Shape: [`look`] gathers the [`Facts`] (read-only); [`plan`] is a pure
//! function from the facts to the [`Step`]s; [`run`] takes each step's
//! [`Action`]s through [`Hands`]: run a program with an argument list (never
//! a shell), or write a file with its mode and owner. [`RealHands`] does it
//! on this machine; the tests use a recording pair of hands.
//!
//! Expert terms: idempotent installer, convergent configuration (plan,
//! then apply), systemd unit installation. It runs as root by hand, before
//! wick's own root helper exists, so it runs its programs itself.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Where the program goes: the path every unit names in `ExecStart=`.
pub const BINARY: &str = "/usr/local/bin/wickd";
/// The account wickd, its helper's socket group and the boot stages use.
pub const ACCOUNT: &str = "wick";
/// The home bridge the first guard lets in by name.
pub const HOME_BRIDGE: &str = "br-wick";
/// The nft the first guard's unit runs.
pub const NFT: &str = "/usr/sbin/nft";
/// The programs install runs as root, by their full paths on Ubuntu and
/// Raspberry Pi OS (both keep /bin inside /usr), never found through the
/// caller's `PATH` (round-5 SEC-12).
const GROUPADD: &str = "/usr/sbin/groupadd";
const USERADD: &str = "/usr/sbin/useradd";
const INSTALL: &str = "/usr/bin/install";
const CHOWN: &str = "/usr/bin/chown";
const CHMOD: &str = "/usr/bin/chmod";
const SYSTEMCTL: &str = "/usr/bin/systemctl";
/// The `PATH` a program install starts is given: the system's own folders.
const SYSTEM_FOLDERS: [&str; 4] = ["/usr/sbin", "/usr/bin", "/sbin", "/bin"];
/// The settings folder and the state folder, wick's own.
const OWN_FOLDERS: [&str; 2] = ["/etc/wick", "/var/lib/wick"];
/// root's folder for the public name's curl files, which hold the token and
/// which root's curl reads (round-5 SEC-9): outside `/etc/wick`, which the
/// user `wick` owns and could swap. Only root may read it.
const CURL_FOLDER: &str = wick_router::jobs::hosting::nm_dnsmasq_curl::CURL_FOLDER;
const CURL_FOLDER_MODE: u32 = 0o700;
/// Where the curl files were before round 5. An upgrade removes them: they
/// hold the token, and the hosting way writes them anew in [`CURL_FOLDER`]
/// at its next apply.
const OLD_CURL_FILES: [&str; 2] = ["/etc/wick/hosting/ddns.curl", "/etc/wick/hosting/ddns6.curl"];
/// Where the first guard's two files go (root's, read at boot).
const GUARD_FOLDER: &str = "/usr/lib/wick";
/// Where the units go.
const UNIT_FOLDER: &str = "/etc/systemd/system";
/// Where NetworkManager's drop-in goes.
const DROP_IN_FOLDER: &str = "/etc/systemd/system/NetworkManager.service.d";
/// Wick's own folders: only wick may read them (they hold password hashes).
const OWN_FOLDER_MODE: u32 = 0o700;
/// Root's folders that everyone may read.
const ROOT_FOLDER_MODE: u32 = 0o755;
/// A unit, a guard file or the drop-in: root writes, everyone reads.
const SHIPPED_FILE_MODE: u32 = 0o644;
/// The program itself.
const PROGRAM_MODE: u32 = 0o755;
/// Only the permission bits of a file's mode.
const PERMISSION_BITS: u32 = 0o7777;
/// The end of the name a file is written under before it is moved into place.
const BESIDE: &str = "wick-install";
/// The end of the name a changed file is kept under before it is replaced
/// (round-5 SEC-14), and the mode of that copy: root's only.
const KEPT: &str = "wick-old";
const KEPT_MODE: u32 = 0o600;
/// The first guard's unit.
const GUARD_UNIT: &str = "wick-first-guard.service";
/// The units that run the wickd program and are started at install.
const PROGRAM_UNITS: [&str; 2] = ["wick-helper.service", "wickd.service"];
/// Where the pages answer when `wickd.json` names no address (cli.rs, --listen).
const PAGES_BY_DEFAULT: &str = "http://127.0.0.1:8088/";

/// root's user and group numbers.
pub const ROOT: Owner = Owner { user: 0, group: 0 };

/// One file built into the binary from `server/systemd/`, and where it goes.
#[derive(Clone, Copy, Debug)]
pub struct Shipped {
    /// Its name in `server/systemd/`.
    pub source: &'static str,
    /// Where install puts it.
    pub path: &'static str,
    pub text: &'static str,
}

/// The fallback guard first, then the first guard (the unit's order).
pub const GUARD_FILES: [Shipped; 2] = [
    Shipped {
        source: "first-guard-fallback.nft",
        path: "/usr/lib/wick/first-guard-fallback.nft",
        text: include_str!("../systemd/first-guard-fallback.nft"),
    },
    Shipped { source: "first-guard.nft", path: "/usr/lib/wick/first-guard.nft", text: include_str!("../systemd/first-guard.nft") },
];

/// NetworkManager waits for the first guard, and wants it (`Wants=`).
pub const DROP_IN: Shipped = Shipped {
    source: "NetworkManager.service.d/wick-first-guard.conf",
    path: "/etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf",
    text: include_str!("../systemd/NetworkManager.service.d/wick-first-guard.conf"),
};

/// The five units, the first guard first.
pub const UNITS: [Shipped; 5] = [
    Shipped {
        source: "wick-first-guard.service",
        path: "/etc/systemd/system/wick-first-guard.service",
        text: include_str!("../systemd/wick-first-guard.service"),
    },
    Shipped {
        source: "wick-helper.service",
        path: "/etc/systemd/system/wick-helper.service",
        text: include_str!("../systemd/wick-helper.service"),
    },
    Shipped {
        source: "wick-apply-kept.service",
        path: "/etc/systemd/system/wick-apply-kept.service",
        text: include_str!("../systemd/wick-apply-kept.service"),
    },
    Shipped {
        source: "wick-apply-kept-network.service",
        path: "/etc/systemd/system/wick-apply-kept-network.service",
        text: include_str!("../systemd/wick-apply-kept-network.service"),
    },
    Shipped { source: "wickd.service", path: "/etc/systemd/system/wickd.service", text: include_str!("../systemd/wickd.service") },
];

/// What the owner asked for on the command line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wish {
    /// `--apply`: take the steps (needs root). Without it: only show them.
    pub apply: bool,
    /// `--first-guard-anyway`: enable the first guard with no `br-wick`.
    pub first_guard_anyway: bool,
}

/// A file's or folder's owner, as numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    pub user: u32,
    pub group: u32,
}

/// A folder or file as it is now: its permission bits and owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub mode: u32,
    pub owner: Owner,
    /// A shipped file's text; empty for a folder.
    pub text: String,
}

/// What the machine has, as far as install cares (gathered by [`look`]).
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub root: bool,
    pub systemd: bool,
    pub home_bridge: bool,
    pub nft: bool,
    pub group: bool,
    /// The account's numbers, when the user `wick` exists.
    pub account: Option<Owner>,
    /// The folders and shipped files that exist, by path.
    pub found: BTreeMap<String, Found>,
    /// [`BINARY`] holds the same bytes as the running program.
    pub binary_installed: bool,
    /// The running program, copied to [`BINARY`] when it differs.
    pub running: PathBuf,
    pub enabled: BTreeSet<String>,
    pub active: BTreeSet<String>,
    /// `/etc/wick/wickd.json` exists (never read: it holds the password's hash).
    pub settings_file: bool,
}

/// What a step writes: built-in text, or a copy of a file (the program).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Contents {
    Text(&'static str),
    CopyOf(PathBuf),
    /// The text a file held when install looked (a changed file, kept).
    Kept(String),
}

/// One thing a step does to the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// A program and its argument list (never a shell).
    Run { program: &'static str, args: Vec<String> },
    /// A whole file, written beside its place then moved over it.
    Write { path: PathBuf, contents: Contents, mode: u32, owner: Owner },
    /// A file removed, never through a link someone else could have made.
    Remove { path: PathBuf },
}

/// Whether a step is to be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Todo {
    /// Already true: nothing to do.
    Already,
    /// Left out on purpose, with why.
    Held(String),
    /// These actions, in order.
    Do(Vec<Action>),
}

/// One step of the install: what it makes true, and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub says: String,
    pub todo: Todo,
}

/// The plan: the steps in order, and what the owner should know.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub notes: Vec<String>,
}

impl Plan {
    /// Nothing to do: every step is already true or held.
    pub fn is_done(&self) -> bool {
        self.steps.iter().all(|s| !matches!(s.todo, Todo::Do(_)))
    }
}

/// The hands install changes the machine with: two things only.
pub trait Hands {
    /// Run a program with an argument list; `Err` with its own words.
    fn run(&mut self, program: &str, args: &[String]) -> Result<(), String>;
    /// Write a whole file with its mode and owner.
    fn write(&mut self, path: &Path, contents: &Contents, mode: u32, owner: Owner) -> Result<(), String>;
    /// Remove a file (nothing to do when it is not there).
    fn remove(&mut self, path: &Path) -> Result<(), String>;
}

/// Why install cannot go on here, before any step; `None` when it can.
pub fn refusal(facts: &Facts, wish: Wish) -> Option<String> {
    if !facts.systemd {
        return Some(
            "wickd install works only on a Linux machine that runs systemd, and this one does not, so nothing was changed.".into(),
        );
    }
    if wish.apply && !facts.root {
        return Some("wickd install --apply changes root's files, so it needs root: run it with sudo. Nothing was changed.".into());
    }
    None
}

// ---------------------------------------------------------------- the plan

/// The steps that make this machine run wick, in the README's order.
pub fn plan(facts: &Facts, wish: Wish) -> Plan {
    let guard = guard_held(facts, wish);
    let mut plan = Plan::default();
    plan.steps.extend(account_steps(facts));
    for folder in OWN_FOLDERS {
        plan.steps.push(folder_step(facts, folder, OWN_FOLDER_MODE, facts.account));
    }
    plan.steps.push(folder_step(facts, CURL_FOLDER, CURL_FOLDER_MODE, Some(ROOT)));
    plan.steps.push(old_curl_files_step(facts));
    plan.steps.push(binary_step(facts));
    plan.steps.push(folder_step(facts, GUARD_FOLDER, ROOT_FOLDER_MODE, Some(ROOT)));
    let guard_files: Vec<Step> = GUARD_FILES.iter().map(|file| file_step(facts, file)).collect();
    let guard_files_change = guard_files.iter().any(|s| matches!(s.todo, Todo::Do(_)));
    plan.steps.extend(guard_files);
    let guard_turns_on = guard.is_none() && !facts.enabled.contains(GUARD_UNIT);
    if facts.nft && (guard_files_change || guard_turns_on) {
        plan.steps.extend(GUARD_FILES.iter().map(nft_check));
    }
    plan.steps.push(drop_in_step(facts, guard.as_deref()));
    let units: Vec<Step> = UNITS.iter().map(|unit| file_step(facts, unit)).collect();
    let guard_changes = guard_files_change || units.first().is_some_and(|s| matches!(s.todo, Todo::Do(_)));
    plan.steps.extend(units);
    plan.steps.extend(systemctl_steps(facts, guard.as_deref(), &plan.steps));
    plan.notes.extend(guard_notes(facts, guard, guard_changes));
    plan
}

/// Why the first guard stays off (DOC-2), or `None` when it may go on.
/// Once enabled (an earlier run or the owner), it is never held.
fn guard_held(facts: &Facts, wish: Wish) -> Option<String> {
    if facts.enabled.contains(GUARD_UNIT) {
        return None;
    }
    if !facts.nft {
        return Some(format!("there is no {NFT} on this machine, so the first guard could not load. Install nftables, then run sudo wickd install --apply again."));
    }
    if facts.home_bridge || wish.first_guard_anyway {
        return None;
    }
    Some(format!(
        "this machine has no home bridge {HOME_BRIDGE}. The first guard lets in only {HOME_BRIDGE}, Tailscale and the machine itself, so SSH and the pages would stop answering from every other network, now and at every boot. Its files are in place. Once the home network is {HOME_BRIDGE}, enable it with: sudo wickd install --apply (or, if you reach this machine over Tailscale or its console, sudo wickd install --apply --first-guard-anyway)"
    ))
}

/// The group and the user `wick`.
fn account_steps(facts: &Facts) -> [Step; 2] {
    let group = Step {
        says: format!("the group {ACCOUNT}"),
        todo: if facts.group { Todo::Already } else { Todo::Do(vec![command(GROUPADD, &["--system", ACCOUNT])]) },
    };
    let user_args = ["--system", "--gid", ACCOUNT, "--home-dir", OWN_FOLDERS[1], "--shell", "/usr/sbin/nologin", ACCOUNT];
    let user = Step {
        says: format!("the user {ACCOUNT}, with no login"),
        todo: if facts.account.is_some() { Todo::Already } else { Todo::Do(vec![command(USERADD, &user_args)]) },
    };
    [group, user]
}

/// A folder with its mode and owner. `owner` is `None` when the owner's
/// account does not exist yet (it will, by an earlier step).
fn folder_step(facts: &Facts, folder: &str, mode: u32, owner: Option<Owner>) -> Step {
    let name = if owner == Some(ROOT) { "root" } else { ACCOUNT };
    let says = format!("the folder {folder}, mode {mode:04o}, {name}'s");
    let found = facts.found.get(folder);
    if let (Some(found), Some(owner)) = (found, owner) {
        if found.mode == mode && found.owner == owner {
            return Step { says, todo: Todo::Already };
        }
    }
    let mode_word = format!("{mode:04o}");
    let actions = match found {
        None => vec![command(INSTALL, &["-d", "-o", name, "-g", name, "-m", &mode_word, folder])],
        Some(_) => vec![command(CHOWN, &[&format!("{name}:{name}"), folder]), command(CHMOD, &[&mode_word, folder])],
    };
    Step { says, todo: Todo::Do(actions) }
}

/// The curl files of an older wick, removed (an upgrade): they hold the
/// token in a folder inside `/etc/wick`.
fn old_curl_files_step(facts: &Facts) -> Step {
    let says = format!("no curl file with the token is left in /etc/wick/hosting (they live in {CURL_FOLDER} now)");
    let removes: Vec<Action> =
        OLD_CURL_FILES.iter().filter(|path| facts.found.contains_key(**path)).map(|path| Action::Remove { path: path.into() }).collect();
    Step { says, todo: if removes.is_empty() { Todo::Already } else { Todo::Do(removes) } }
}

/// The running program, copied to [`BINARY`] unless it already is that file.
fn binary_step(facts: &Facts) -> Step {
    let says = format!("this wickd at {BINARY}");
    if facts.binary_installed {
        return Step { says, todo: Todo::Already };
    }
    let write = Action::Write { path: BINARY.into(), contents: Contents::CopyOf(facts.running.clone()), mode: PROGRAM_MODE, owner: ROOT };
    Step { says, todo: Todo::Do(vec![write]) }
}

/// A shipped file, written when its text or mode differs. A file found
/// with other text (the owner's hand, or an older wick: install cannot tell
/// them apart) is kept beside it as `<path>.wick-old` first, and the plan
/// says so before anything is replaced (round-5 SEC-14).
fn file_step(facts: &Facts, file: &Shipped) -> Step {
    let mut says = format!("{} (from server/systemd/{})", file.path, file.source);
    let found = facts.found.get(file.path);
    let right = |found: &&Found| found.text == file.text && found.mode == SHIPPED_FILE_MODE && found.owner == ROOT;
    if found.is_some_and(|f| right(&f)) {
        return Step { says, todo: Todo::Already };
    }
    let mut actions = Vec::new();
    if let Some(changed) = found.filter(|f| f.text != file.text) {
        let kept = format!("{}.{KEPT}", file.path);
        says.push_str(&format!(": the file there differs from what this wick ships, so it is kept as {kept}"));
        actions.push(Action::Write { path: kept.into(), contents: Contents::Kept(changed.text.clone()), mode: KEPT_MODE, owner: ROOT });
    }
    actions.push(write_shipped(file));
    Step { says, todo: Todo::Do(actions) }
}

fn write_shipped(file: &Shipped) -> Action {
    Action::Write { path: file.path.into(), contents: Contents::Text(file.text), mode: SHIPPED_FILE_MODE, owner: ROOT }
}

/// `nft -c -f`: the file parses and would load, checked without loading it.
fn nft_check(file: &Shipped) -> Step {
    Step { says: format!("nft checks {} without loading it", file.path), todo: Todo::Do(vec![command(NFT, &["-c", "-f", file.path])]) }
}

/// NetworkManager's drop-in. Its `Wants=` starts the first guard whenever
/// NetworkManager starts, enabled or not, so it goes in only with the guard.
fn drop_in_step(facts: &Facts, guard: Option<&str>) -> Step {
    if guard.is_some() {
        let why =
            "NetworkManager's drop-in wants the first guard (Wants=), so it would start the guard at every boot: it goes in with the guard"
                .to_string();
        return Step { says: DROP_IN.path.to_string(), todo: Todo::Held(why) };
    }
    let mut step = file_step(facts, &DROP_IN);
    if let Todo::Do(actions) = &mut step.todo {
        if let Todo::Do(folder) = folder_step(facts, DROP_IN_FOLDER, ROOT_FOLDER_MODE, Some(ROOT)).todo {
            actions.splice(0..0, folder);
        }
    }
    step
}

/// daemon-reload, enable, start, and restart what changed (the upgrade).
fn systemctl_steps(facts: &Facts, guard: Option<&str>, before: &[Step]) -> Vec<Step> {
    let unit_changed = |path: &str| before.iter().any(|s| s.says.starts_with(path) && matches!(s.todo, Todo::Do(_)));
    let mut wanted: Vec<&str> = UNITS.iter().map(|u| u.source).collect();
    if guard.is_some() {
        wanted.retain(|u| *u != GUARD_UNIT);
    }
    let to_enable: Vec<&str> = wanted.iter().copied().filter(|u| !facts.enabled.contains(*u)).collect();
    let mut started: Vec<&str> = PROGRAM_UNITS.to_vec();
    if guard.is_none() {
        started.insert(0, GUARD_UNIT);
    }
    let to_start: Vec<&str> = started.iter().copied().filter(|u| !facts.active.contains(*u)).collect();
    let to_restart: Vec<&str> = PROGRAM_UNITS
        .iter()
        .copied()
        .filter(|u| facts.active.contains(*u) && (!facts.binary_installed || unit_changed(&format!("{UNIT_FOLDER}/{u}"))))
        .collect();
    let units_written = before.iter().any(|s| s.says.starts_with(UNIT_FOLDER) && matches!(s.todo, Todo::Do(_)));
    let reload = units_written || !to_enable.is_empty() || !to_start.is_empty() || !to_restart.is_empty();
    let says = "systemd reads the units again".to_string();
    vec![
        Step { says, todo: if reload { Todo::Do(vec![command(SYSTEMCTL, &["daemon-reload"])]) } else { Todo::Already } },
        systemctl("the units start at every boot", "enable", to_enable),
        systemctl("the services run", "start", to_start),
        systemctl("the services that changed start again", "restart", to_restart),
    ]
}

/// One systemctl step over these units; already true when there are none.
fn systemctl(says: &str, verb: &'static str, units: Vec<&str>) -> Step {
    if units.is_empty() {
        return Step { says: says.to_string(), todo: Todo::Already };
    }
    let says = format!("{says}: {}", units.join(", "));
    let mut args = vec![verb.to_string()];
    args.extend(units.iter().map(|u| u.to_string()));
    Step { says, todo: Todo::Do(vec![Action::Run { program: SYSTEMCTL, args }]) }
}

/// What the owner should read before saying yes.
fn guard_notes(facts: &Facts, guard: Option<String>, guard_files_change: bool) -> Vec<String> {
    let mut notes = Vec::new();
    match guard {
        Some(why) => notes.push(format!("The first guard is not enabled: {why}.")),
        None if !facts.active.contains(GUARD_UNIT) => notes.push(format!(
            "Read this before the first guard starts: from then on, and at every boot, nothing new comes in from the uplink. SSH answers only from {HOME_BRIDGE}, Tailscale or the console (README, \"Run it on the board\")."
        )),
        None if guard_files_change => notes.push(
            "The first guard runs now and is not loaded again over the owner's kept rules: its new files take effect at the next boot.".into(),
        ),
        None => {}
    }
    notes
}

fn command(program: &'static str, args: &[&str]) -> Action {
    Action::Run { program, args: args.iter().map(|a| a.to_string()).collect() }
}

// ---------------------------------------------------------------- the run

/// What a run did: the steps done, the one that failed with the program's
/// own words, and the ones not tried after it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub done: Vec<String>,
    pub failed: Option<(String, String)>,
    pub not_tried: Vec<String>,
}

/// Take the plan's steps in order; the first that fails stops the run.
pub fn run(plan: &Plan, hands: &mut dyn Hands) -> Report {
    let mut report = Report::default();
    for step in &plan.steps {
        let Todo::Do(actions) = &step.todo else { continue };
        if report.failed.is_some() {
            report.not_tried.push(step.says.clone());
            continue;
        }
        match actions.iter().try_for_each(|action| act(action, hands)) {
            Ok(()) => report.done.push(step.says.clone()),
            Err(words) => report.failed = Some((step.says.clone(), words)),
        }
    }
    report
}

fn act(action: &Action, hands: &mut dyn Hands) -> Result<(), String> {
    match action {
        Action::Run { program, args } => hands.run(program, args),
        Action::Write { path, contents, mode, owner } => hands.write(path, contents, *mode, *owner),
        Action::Remove { path } => hands.remove(path),
    }
}

// ---------------------------------------------------------------- the words

/// The plan as the owner reads it.
pub fn show(plan: &Plan) -> String {
    let mut text = String::new();
    for step in &plan.steps {
        match &step.todo {
            Todo::Already => text.push_str(&format!("  already    {}\n", step.says)),
            Todo::Held(why) => text.push_str(&format!("  held       {}: {why}\n", step.says)),
            Todo::Do(actions) => {
                text.push_str(&format!("  to do      {}\n", step.says));
                for action in actions {
                    text.push_str(&format!("               {}\n", action_words(action)));
                }
            }
        }
    }
    for note in &plan.notes {
        text.push_str(&format!("\n{note}\n"));
    }
    text
}

fn action_words(action: &Action) -> String {
    match action {
        Action::Run { program, args } => format!("{program} {}", args.join(" ")),
        Action::Write { path, contents: Contents::CopyOf(from), mode, .. } => {
            format!("copy {} to {} (mode {mode:04o})", from.display(), path.display())
        }
        Action::Write { path, contents: Contents::Kept(_), mode, .. } => {
            format!("keep the file found there as {} (mode {mode:04o}, root's)", path.display())
        }
        Action::Write { path, mode, .. } => format!("write {} (mode {mode:04o}, root's)", path.display()),
        Action::Remove { path } => format!("remove {}", path.display()),
    }
}

/// What a run did, in the order it happened.
pub fn told(report: &Report) -> String {
    let mut text = String::new();
    for says in &report.done {
        text.push_str(&format!("  done       {says}\n"));
    }
    if let Some((says, words)) = &report.failed {
        text.push_str(&format!("  failed     {says}: {words}\n"));
    }
    for says in &report.not_tried {
        text.push_str(&format!("  not tried  {says}\n"));
    }
    text
}

/// What is left for the owner once install is done. Never a secret: the
/// password is asked by `wickd password`, never here.
pub fn left_to_do(facts: &Facts) -> String {
    let password = "sudo -u wick wickd password --settings /etc/wick";
    let pages = if facts.settings_file {
        format!("The pages answer where \"listen\" in /etc/wick/wickd.json says ({PAGES_BY_DEFAULT} when it names none)")
    } else {
        format!("The pages answer on {PAGES_BY_DEFAULT}, on this machine only (from another: ssh -L 8088:127.0.0.1:8088 to this one, or set \"listen\" in /etc/wick/wickd.json)")
    };
    format!(
        "What is left:\n  1. Set the admin password{}: {password}\n     (at least 15 characters, asked twice, not shown). Until then nobody can log in.\n  2. Then start wickd again so it reads it: sudo systemctl restart wickd.service\n  3. {pages}. wickd only looks and plans (observe mode) until \"mode\": \"apply\" is in /etc/wick/wickd.json.\n",
        if facts.settings_file { ", unless it is set already" } else { "" }
    )
}

/// `wickd install [--apply] [--first-guard-anyway]` on this machine.
pub fn main(wish: Wish) -> Result<(), String> {
    let facts = look();
    if let Some(why) = refusal(&facts, wish) {
        return Err(why);
    }
    let plan = plan(&facts, wish);
    if !wish.apply {
        print!("wickd install: the plan for this machine. Nothing is changed.\n\n{}", show(&plan));
        if !plan.is_done() {
            println!("\nTo take these steps: sudo wickd install --apply");
        }
        return Ok(());
    }
    if plan.is_done() {
        print!("wickd install: nothing to do; every step is already true.\n\n{}\n{}", show(&plan), left_to_do(&facts));
        return Ok(());
    }
    for note in &plan.notes {
        println!("{note}\n");
    }
    let report = run(&plan, &mut RealHands);
    print!("{}", told(&report));
    if report.failed.is_some() {
        return Err(
            "install stopped at the step that failed. Mend it, then run sudo wickd install --apply again: it goes on from there.".into()
        );
    }
    print!("\n{}", left_to_do(&facts));
    Ok(())
}

// ---------------------------------------------------------------- this machine

/// Read what install needs to know from this machine; changes nothing.
pub fn look() -> Facts {
    let systemd = cfg!(target_os = "linux") && Path::new("/run/systemd/system").is_dir();
    let mut facts = Facts {
        root: effective_user() == Some(0),
        systemd,
        home_bridge: Path::new("/sys/class/net").join(HOME_BRIDGE).exists(),
        nft: Path::new(NFT).is_file(),
        group: account_line("/etc/group").is_some(),
        account: account_line("/etc/passwd").and_then(|fields| account_numbers(&fields)),
        running: std::env::current_exe().unwrap_or_default(),
        settings_file: Path::new(OWN_FOLDERS[0]).join("wickd.json").exists(),
        ..Facts::default()
    };
    facts.binary_installed = same_bytes(&facts.running, Path::new(BINARY));
    let folders = OWN_FOLDERS.into_iter().chain([CURL_FOLDER, GUARD_FOLDER, DROP_IN_FOLDER]);
    let files = GUARD_FILES.iter().chain([&DROP_IN]).chain(UNITS.iter()).map(|f| f.path).chain(OLD_CURL_FILES);
    for path in folders.chain(files) {
        if let Some(found) = found_at(Path::new(path)) {
            facts.found.insert(path.to_string(), found);
        }
    }
    if systemd {
        for unit in UNITS.iter().map(|u| u.source) {
            if systemctl_says("is-enabled", unit, "enabled") {
                facts.enabled.insert(unit.to_string());
            }
            if systemctl_says("is-active", unit, "active") {
                facts.active.insert(unit.to_string());
            }
        }
    }
    facts
}

/// The effective user number, from `/proc/self/status` (no unsafe code).
fn effective_user() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find_map(|l| l.strip_prefix("Uid:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// The fields of `wick`'s line in `/etc/passwd` or `/etc/group`.
fn account_line(file: &str) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(file).ok()?;
    let line = text.lines().find(|l| l.split(':').next() == Some(ACCOUNT))?;
    Some(line.split(':').map(String::from).collect())
}

/// The user and group numbers of a passwd line.
fn account_numbers(fields: &[String]) -> Option<Owner> {
    Some(Owner { user: fields.get(2)?.parse().ok()?, group: fields.get(3)?.parse().ok()? })
}

/// Both files exist and hold the same bytes (or are the same file).
fn same_bytes(a: &Path, b: &Path) -> bool {
    if let (Ok(a), Ok(b)) = (a.canonicalize(), b.canonicalize()) {
        if a == b {
            return true;
        }
    }
    matches!((std::fs::read(a), std::fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

/// A folder or plain file as it is (a link counts as missing: install
/// writes over it).
fn found_at(path: &Path) -> Option<Found> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() {
        return None;
    }
    let text = if meta.is_file() { std::fs::read_to_string(path).unwrap_or_default() } else { String::new() };
    Some(Found { mode: meta.mode() & PERMISSION_BITS, owner: Owner { user: meta.uid(), group: meta.gid() }, text })
}

/// `systemctl VERB UNIT` printed this word (read-only questions).
fn systemctl_says(verb: &str, unit: &str, word: &str) -> bool {
    clean_command(SYSTEMCTL).args([verb, unit]).output().is_ok_and(|out| String::from_utf8_lossy(&out.stdout).trim() == word)
}

/// A program install starts, by its full path, with nothing of the
/// caller's environment: only `PATH` (the system's own folders, for what
/// that program starts in turn) and `LC_ALL=C`, as wick's own programs run
/// (`wick_router::linux`). A root installer must not trust the `PATH` or
/// the variables of the shell it was started from (round-5 SEC-12).
fn clean_command(program: &str) -> std::process::Command {
    let mut command = std::process::Command::new(program);
    command.env_clear().env("PATH", SYSTEM_FOLDERS.join(":")).env("LC_ALL", "C");
    command
}

/// The real hands: this machine, as root.
pub struct RealHands;

impl Hands for RealHands {
    fn run(&mut self, program: &str, args: &[String]) -> Result<(), String> {
        let out = clean_command(program).args(args).output().map_err(|e| format!("could not start {program}: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(if out.stderr.is_empty() { &out.stdout } else { &out.stderr }).trim().to_string();
        Err(if said.is_empty() { format!("{program} ended with {}", out.status) } else { said })
    }

    /// Written beside its place, flushed, given its mode and owner, then
    /// moved over the old one in one step: a running wickd keeps its file.
    /// The beside file is made new (`create_new`, `O_NOFOLLOW`) after any
    /// old one is removed (a link is removed itself, never followed), and
    /// its mode and owner are set through the open file, never by its name:
    /// a link planted beside the target can neither be written through nor
    /// moved into place (round-5 SEC-13).
    fn write(&mut self, path: &Path, contents: &Contents, mode: u32, owner: Owner) -> Result<(), String> {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let bytes = match contents {
            Contents::Text(text) => text.as_bytes().to_vec(),
            Contents::Kept(text) => text.as_bytes().to_vec(),
            Contents::CopyOf(from) => std::fs::read(from).map_err(|e| format!("could not read {}: {e}", from.display()))?,
        };
        let beside = PathBuf::from(format!("{}.{BESIDE}", path.display()));
        let failed = |e: std::io::Error| format!("could not write {}: {e}", beside.display());
        match std::fs::remove_file(&beside) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(failed(e)),
            _ => {}
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&beside)
            .map_err(failed)?;
        file.write_all(&bytes)
            .and_then(|()| file.set_permissions(std::fs::Permissions::from_mode(mode)))
            .and_then(|()| std::os::unix::fs::fchown(&file, Some(owner.user), Some(owner.group)))
            .and_then(|()| file.sync_all())
            .map_err(failed)?;
        std::fs::rename(&beside, path).map_err(|e| format!("could not move {} to {}: {e}", beside.display(), path.display()))
    }

    fn remove(&mut self, path: &Path) -> Result<(), String> {
        wick_router::no_links::remove_without_links(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WICK: Owner = Owner { user: 990, group: 990 };

    /// A Linux machine with systemd, nft and the home bridge, and nothing of wick's.
    fn fresh() -> Facts {
        Facts { root: true, systemd: true, home_bridge: true, nft: true, running: "/home/owner/wickd".into(), ..Facts::default() }
    }

    /// The same machine after a good install.
    fn installed() -> Facts {
        let mut facts = Facts { group: true, account: Some(WICK), binary_installed: true, ..fresh() };
        for folder in OWN_FOLDERS {
            facts.found.insert(folder.into(), Found { mode: OWN_FOLDER_MODE, owner: WICK, text: String::new() });
        }
        for folder in [GUARD_FOLDER, DROP_IN_FOLDER] {
            facts.found.insert(folder.into(), Found { mode: ROOT_FOLDER_MODE, owner: ROOT, text: String::new() });
        }
        facts.found.insert(CURL_FOLDER.into(), Found { mode: CURL_FOLDER_MODE, owner: ROOT, text: String::new() });
        for file in GUARD_FILES.iter().chain([&DROP_IN]).chain(UNITS.iter()) {
            facts.found.insert(file.path.into(), Found { mode: SHIPPED_FILE_MODE, owner: ROOT, text: file.text.into() });
        }
        facts.enabled = UNITS.iter().map(|u| u.source.to_string()).collect();
        facts.active = [GUARD_UNIT].into_iter().chain(PROGRAM_UNITS).map(String::from).collect();
        facts
    }

    fn to_do(plan: &Plan) -> Vec<&str> {
        plan.steps.iter().filter(|s| matches!(s.todo, Todo::Do(_))).map(|s| s.says.as_str()).collect()
    }

    fn commands(plan: &Plan) -> Vec<String> {
        let actions = plan.steps.iter().filter_map(|s| if let Todo::Do(a) = &s.todo { Some(a) } else { None }).flatten();
        actions.map(action_words).collect()
    }

    /// Hands that write down what they were asked, and fail on one program.
    #[derive(Default)]
    struct Recorder {
        did: Vec<String>,
        fail_on: Option<&'static str>,
    }

    impl Hands for Recorder {
        fn run(&mut self, program: &str, args: &[String]) -> Result<(), String> {
            self.did.push(format!("{program} {}", args.join(" ")));
            match self.fail_on {
                Some(word) if program == word => Err(format!("{program}: the machine said no")),
                _ => Ok(()),
            }
        }
        fn write(&mut self, path: &Path, _: &Contents, mode: u32, _: Owner) -> Result<(), String> {
            self.did.push(format!("write {} {mode:o}", path.display()));
            Ok(())
        }
        fn remove(&mut self, path: &Path) -> Result<(), String> {
            self.did.push(format!("remove {}", path.display()));
            Ok(())
        }
    }

    #[test]
    fn a_fresh_machine_gets_every_step_in_the_readmes_order() {
        let plan = plan(&fresh(), Wish::default());
        let got = commands(&plan);
        let expected = [
            "/usr/sbin/groupadd --system wick",
            "/usr/sbin/useradd --system --gid wick --home-dir /var/lib/wick --shell /usr/sbin/nologin wick",
            "/usr/bin/install -d -o wick -g wick -m 0700 /etc/wick",
            "/usr/bin/install -d -o wick -g wick -m 0700 /var/lib/wick",
            "/usr/bin/install -d -o root -g root -m 0700 /etc/wick-hosting",
            "copy /home/owner/wickd to /usr/local/bin/wickd (mode 0755)",
            "/usr/bin/install -d -o root -g root -m 0755 /usr/lib/wick",
            "write /usr/lib/wick/first-guard-fallback.nft (mode 0644, root's)",
            "write /usr/lib/wick/first-guard.nft (mode 0644, root's)",
            "/usr/sbin/nft -c -f /usr/lib/wick/first-guard-fallback.nft",
            "/usr/sbin/nft -c -f /usr/lib/wick/first-guard.nft",
            "/usr/bin/install -d -o root -g root -m 0755 /etc/systemd/system/NetworkManager.service.d",
            "write /etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf (mode 0644, root's)",
            "write /etc/systemd/system/wick-first-guard.service (mode 0644, root's)",
            "write /etc/systemd/system/wick-helper.service (mode 0644, root's)",
            "write /etc/systemd/system/wick-apply-kept.service (mode 0644, root's)",
            "write /etc/systemd/system/wick-apply-kept-network.service (mode 0644, root's)",
            "write /etc/systemd/system/wickd.service (mode 0644, root's)",
            "/usr/bin/systemctl daemon-reload",
            "/usr/bin/systemctl enable wick-first-guard.service wick-helper.service wick-apply-kept.service wick-apply-kept-network.service wickd.service",
            "/usr/bin/systemctl start wick-first-guard.service wick-helper.service wickd.service",
        ];
        assert_eq!(got, expected);
        assert!(plan.notes.iter().any(|n| n.contains("SSH answers only from br-wick")), "the warning before the guard starts");
    }

    #[test]
    fn an_installed_machine_has_nothing_to_do() {
        let plan = plan(&installed(), Wish { apply: true, first_guard_anyway: false });
        assert!(plan.is_done(), "{:?}", to_do(&plan));
        assert!(plan.notes.is_empty(), "{:?}", plan.notes);
        assert!(run(&plan, &mut Recorder::default()).done.is_empty());
    }

    #[test]
    fn a_newer_binary_writes_only_the_binary_and_starts_only_the_programs_again() {
        let plan = plan(&Facts { binary_installed: false, ..installed() }, Wish::default());
        assert_eq!(
            commands(&plan),
            [
                "copy /home/owner/wickd to /usr/local/bin/wickd (mode 0755)",
                "/usr/bin/systemctl daemon-reload",
                "/usr/bin/systemctl restart wick-helper.service wickd.service"
            ]
        );
    }

    /// SEC-14: a shipped file found changed (by the owner, or an older
    /// wick) is kept beside it before it is replaced, and the plan says so;
    /// a file that differs only in its mode keeps no copy.
    #[test]
    fn a_changed_file_is_kept_as_a_copy_and_the_plan_says_it_differs() {
        let mut facts = installed();
        let guard = GUARD_FILES[1];
        facts.found.insert(guard.path.into(), Found { mode: SHIPPED_FILE_MODE, owner: ROOT, text: "# tightened by hand\n".into() });
        let plan = plan(&facts, Wish::default());
        let words = show(&plan);
        assert!(words.contains("differs from what this wick ships") && words.contains("/usr/lib/wick/first-guard.nft.wick-old"), "{words}");
        let mut hands = Recorder::default();
        assert!(run(&plan, &mut hands).failed.is_none());
        let kept = hands.did.iter().position(|d| d == "write /usr/lib/wick/first-guard.nft.wick-old 600");
        let written = hands.did.iter().position(|d| d == "write /usr/lib/wick/first-guard.nft 644");
        assert!(kept.is_some() && kept < written, "the copy is kept before the new file goes in: {:?}", hands.did);
        let mut mode_only = installed();
        mode_only.found.insert(guard.path.into(), Found { mode: 0o664, owner: ROOT, text: guard.text.into() });
        assert!(!show(&plan_of(&mode_only)).contains("wick-old"), "same text, no copy");
    }

    fn plan_of(facts: &Facts) -> Plan {
        plan(facts, Wish::default())
    }

    #[test]
    fn a_changed_unit_is_written_and_only_its_service_starts_again() {
        let mut facts = installed();
        let wickd = UNITS[4];
        facts.found.insert(wickd.path.into(), Found { mode: SHIPPED_FILE_MODE, owner: ROOT, text: "older".into() });
        let plan = plan(&facts, Wish::default());
        assert_eq!(
            commands(&plan),
            [
                "keep the file found there as /etc/systemd/system/wickd.service.wick-old (mode 0600, root's)",
                "write /etc/systemd/system/wickd.service (mode 0644, root's)",
                "/usr/bin/systemctl daemon-reload",
                "/usr/bin/systemctl restart wickd.service"
            ]
        );
    }

    /// SEC-9: an upgrade from before round 5 removes the curl files that
    /// hold the token from /etc/wick (wick's), and root's own folder for
    /// them is only root's.
    #[test]
    fn an_upgrade_removes_the_old_curl_files_and_keeps_roots_folder_for_them() {
        let mut facts = installed();
        facts.found.insert(OLD_CURL_FILES[0].into(), Found { mode: 0o600, owner: ROOT, text: String::new() });
        facts.found.insert(CURL_FOLDER.into(), Found { mode: ROOT_FOLDER_MODE, owner: ROOT, text: String::new() });
        let plan = plan(&facts, Wish::default());
        assert_eq!(
            commands(&plan),
            ["/usr/bin/chown root:root /etc/wick-hosting", "/usr/bin/chmod 0700 /etc/wick-hosting", "remove /etc/wick/hosting/ddns.curl"]
        );
        let mut hands = Recorder::default();
        assert!(run(&plan, &mut hands).failed.is_none());
        assert_eq!(hands.did.last().map(String::as_str), Some("remove /etc/wick/hosting/ddns.curl"));
    }

    /// SEC-12: root's programs by their full paths only, never found
    /// through the caller's PATH.
    #[test]
    fn every_program_install_runs_is_named_by_its_full_path() {
        let mut machines = vec![fresh(), Facts { home_bridge: false, ..fresh() }];
        let mut upgraded = installed();
        upgraded.binary_installed = false;
        upgraded.found.insert(OWN_FOLDERS[0].into(), Found { mode: 0o755, owner: ROOT, text: String::new() });
        machines.push(upgraded);
        for facts in machines {
            let plan = plan(&facts, Wish { apply: true, first_guard_anyway: true });
            for step in &plan.steps {
                if let Todo::Do(actions) = &step.todo {
                    for action in actions {
                        if let Action::Run { program, .. } = action {
                            assert!(program.starts_with('/'), "{program} in: {}", step.says);
                        }
                    }
                }
            }
        }
    }

    /// SEC-12: a program install starts sees PATH and LC_ALL only, never
    /// the environment install was started with.
    #[test]
    fn a_program_install_starts_gets_a_clean_environment() {
        let out = clean_command("/usr/bin/env").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let mut names: Vec<&str> = out.lines().filter_map(|l| l.split_once('=').map(|(name, _)| name)).collect();
        names.sort_unstable();
        assert_eq!(names, ["LC_ALL", "PATH"], "{out}");
        assert!(out.contains(&format!("PATH={}", SYSTEM_FOLDERS.join(":"))), "{out}");
    }

    /// A folder of its own for one test, under the system's temporary folder.
    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("wick-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::create_dir_all(&folder);
        folder
    }

    /// SEC-13: a link planted at the name install writes beside the target
    /// is never followed: its target keeps its bytes and mode, and the
    /// target is a plain file afterwards, not the link.
    #[test]
    fn a_link_planted_beside_the_target_is_never_written_through() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let folder = scratch("link");
        let private = folder.join("private.txt");
        let _ = std::fs::write(&private, "the owner's own");
        let _ = std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o600));
        let target = folder.join("wickd");
        let _ = std::os::unix::fs::symlink(&private, folder.join(format!("wickd.{BESIDE}")));
        let me = std::fs::metadata(&folder).map(|m| Owner { user: m.uid(), group: m.gid() }).unwrap_or(ROOT);
        let wrote = RealHands.write(&target, &Contents::Text("NEW PROGRAM BYTES"), PROGRAM_MODE, me);
        assert_eq!(wrote, Ok(()));
        assert_eq!(std::fs::read_to_string(&private).unwrap_or_default(), "the owner's own");
        assert_eq!(std::fs::metadata(&private).map(|m| m.mode() & PERMISSION_BITS).unwrap_or(0), 0o600);
        let written = std::fs::symlink_metadata(&target);
        assert!(written.as_ref().is_ok_and(|m| m.is_file() && m.mode() & PERMISSION_BITS == PROGRAM_MODE), "{written:?}");
        assert_eq!(std::fs::read_to_string(&target).unwrap_or_default(), "NEW PROGRAM BYTES");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_running_first_guard_is_never_loaded_again_over_kept_rules() {
        let mut facts = installed();
        facts.found.insert(GUARD_FILES[1].path.into(), Found { mode: SHIPPED_FILE_MODE, owner: ROOT, text: "older".into() });
        let plan = plan(&facts, Wish::default());
        assert!(!commands(&plan).iter().any(|c| c.contains("restart wick-first-guard") || c.contains("start wick-first-guard")));
        assert!(commands(&plan).iter().any(|c| c.starts_with("/usr/sbin/nft -c -f")), "a changed guard file is checked");
        assert!(plan.notes.iter().any(|n| n.contains("next boot")), "{:?}", plan.notes);
    }

    #[test]
    fn without_the_home_bridge_the_first_guard_is_not_enabled_and_the_words_say_why() {
        let plan = plan(&Facts { home_bridge: false, ..fresh() }, Wish::default());
        let all = commands(&plan).join("\n");
        assert!(all.contains("write /usr/lib/wick/first-guard.nft"), "its files are in place");
        assert!(!all.contains("wick-first-guard.service wick-helper"), "not enabled, not started: {all}");
        assert!(!all.contains("wick-first-guard.conf"), "the drop-in's Wants= would start it at boot");
        assert!(all.contains(
            "/usr/bin/systemctl enable wick-helper.service wick-apply-kept.service wick-apply-kept-network.service wickd.service"
        ));
        let words = show(&plan);
        assert!(words.contains("no home bridge br-wick") && words.contains("SSH"), "{words}");
        assert!(words.contains("sudo wickd install --apply"), "the one command that enables it later: {words}");
    }

    #[test]
    fn the_anyway_word_enables_the_guard_after_the_warning() {
        let plan = plan(&Facts { home_bridge: false, ..fresh() }, Wish { apply: true, first_guard_anyway: true });
        assert!(commands(&plan).iter().any(|c| c.starts_with("/usr/bin/systemctl start wick-first-guard.service")));
        assert!(plan.notes.iter().any(|n| n.contains("Read this before the first guard starts")));
    }

    #[test]
    fn without_nft_the_guard_is_held_even_with_the_anyway_word() {
        let plan = plan(&Facts { nft: false, ..fresh() }, Wish { apply: true, first_guard_anyway: true });
        assert!(!commands(&plan).iter().any(|c| c.contains("nft -c") || c.contains("start wick-first-guard")));
        assert!(show(&plan).contains("there is no /usr/sbin/nft"));
    }

    #[test]
    fn without_root_applying_is_refused_before_any_step() {
        let facts = Facts { root: false, ..fresh() };
        let why = refusal(&facts, Wish { apply: true, first_guard_anyway: false });
        assert!(why.is_some_and(|w| w.contains("needs root") && w.contains("Nothing was changed")));
        assert_eq!(refusal(&facts, Wish::default()), None, "showing the plan needs no root");
    }

    #[test]
    fn without_systemd_install_is_refused_even_to_show_the_plan() {
        let why = refusal(&Facts { systemd: false, ..fresh() }, Wish::default());
        assert!(why.is_some_and(|w| w.contains("only on a Linux machine that runs systemd") && !w.contains('\n')));
    }

    #[test]
    fn a_failing_step_stops_the_run_and_names_done_failed_and_not_tried() {
        let plan = plan(&fresh(), Wish::default());
        let mut hands = Recorder { fail_on: Some(NFT), ..Recorder::default() };
        let report = run(&plan, &mut hands);
        assert_eq!(report.done.len(), 9, "{:?}", report.done);
        let (step, words) = report.failed.clone().unwrap_or_default();
        assert!(step.contains("first-guard-fallback.nft") && words.contains("the machine said no"), "{step}: {words}");
        assert_eq!(report.not_tried.len(), 10, "{:?}", report.not_tried);
        assert!(!hands.did.iter().any(|d| d.starts_with("/usr/bin/systemctl")), "nothing after the failure ran");
        let told = told(&report);
        assert!(told.contains("  done ") && told.contains("  failed ") && told.contains("  not tried "));
    }

    #[test]
    fn the_last_words_name_the_password_command_and_never_a_secret() {
        let words = left_to_do(&fresh());
        assert!(words.contains("sudo -u wick wickd password --settings /etc/wick"));
        assert!(words.contains("http://127.0.0.1:8088/") && words.contains("systemctl restart wickd.service"));
        assert!(left_to_do(&installed_with_settings()).contains("unless it is set already"));
    }

    fn installed_with_settings() -> Facts {
        Facts { settings_file: true, ..installed() }
    }

    #[test]
    fn the_built_in_files_are_byte_equal_to_server_systemd_and_cover_it() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("systemd");
        let shipped: Vec<&Shipped> = GUARD_FILES.iter().chain([&DROP_IN]).chain(UNITS.iter()).collect();
        for file in &shipped {
            let on_disk = std::fs::read_to_string(folder.join(file.source)).unwrap_or_default();
            assert_eq!(file.text, on_disk, "{} is built in as it is in server/systemd/", file.source);
            assert!(file.path.ends_with(file.source.rsplit('/').next().unwrap_or_default()), "{} keeps its name", file.path);
        }
        let mut in_folder = Vec::new();
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let inside: Vec<_> = if path.is_dir() {
                std::fs::read_dir(&path).into_iter().flatten().flatten().map(|e| e.path()).collect()
            } else {
                vec![path]
            };
            in_folder.extend(inside.iter().filter_map(|p| p.strip_prefix(&folder).ok()).map(|p| p.to_string_lossy().into_owned()));
        }
        in_folder.sort();
        let mut built_in: Vec<String> = shipped.iter().map(|f| f.source.to_string()).collect();
        built_in.sort();
        assert_eq!(in_folder, built_in, "every file in server/systemd/ is installed");
    }
}
