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
//! `br-wick` its files are put in place but it is **held**: nothing starts
//! it at boot (not its unit, not NetworkManager's drop-in, not `wickd
//! apply-kept`, which reads the same two places: [`GUARD_STARTERS`]), and
//! the words say why and the one command that turns it on,
//! `--first-guard-on`. `--first-guard-off` holds it again. Only a first
//! install turns it on by itself, so an upgrade never cuts off SSH. It never
//! asks for, reads or prints the admin password or a token: it ends by
//! saying how to set the password.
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

use wick_router::firewall;
use wick_router::programs::nft;

mod links;
mod uninstall;
use links::{left_masked, link_at, masked, stale_guard_link_step, unit_step, Link, MASK};
pub use uninstall::Uninstall;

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
const CURL_FOLDER: &str = wick_router::programs::curl::DDNS_FOLDER;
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
/// The one command that turns the first guard on, and the one that holds it.
pub const TURN_ON: &str = "sudo wickd install --apply --first-guard-on";
pub const TURN_OFF: &str = "sudo wickd install --apply --first-guard-off";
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

/// The first guard's unit's `[Install]` link: what `systemctl enable` makes
/// (`WantedBy=sysinit.target`; a test keeps it equal to the unit).
pub const GUARD_LINK: &str = "/etc/systemd/system/sysinit.target.wants/wick-first-guard.service";

/// What makes systemd start the first guard at a boot: its unit's link and
/// NetworkManager's drop-in (`Wants=`, which starts it enabled or not).
/// When neither is there the first guard is **held**, and `wickd apply-kept`
/// does not load it either (boot.rs, `first_guard_held`). Both are root's
/// places, and the very state systemd obeys: no second switch that could
/// disagree with it, and none the user `wick` can write.
pub const GUARD_STARTERS: [&str; 2] = [GUARD_LINK, DROP_IN.path];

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
    /// `--first-guard-on` or `--first-guard-off`; neither leaves it as it is.
    pub first_guard: GuardWish,
    /// `wickd uninstall`: take wick off instead (`install/uninstall.rs`).
    /// main.rs has one arm for both directions.
    pub uninstall: Option<Uninstall>,
}

/// The first guard, as the owner asked for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuardWish {
    /// No word: a guard that starts at boot stays on; one that does not
    /// stays held. Only a first install with a home bridge turns it on.
    #[default]
    AsItIs,
    /// `--first-guard-on`: on at every boot and now, even with no
    /// `br-wick`, after the warning (never with no `nft`).
    On,
    /// `--first-guard-off`: held. Nothing starts it at boot any more, and
    /// when what runs now is exactly the first guard, it is taken out.
    Off,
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
    /// What runs in the kernel under the guard's table name now.
    pub guard_table: GuardTable,
    /// The links found at shipped paths, by path (round-6 SEC-18).
    pub links: BTreeMap<String, Link>,
    /// The units `systemctl is-enabled` calls `masked` or `masked-runtime`,
    /// with that word.
    pub masked: BTreeMap<String, String>,
}

/// What runs now under the guard's table name (`inet wick_gatekeeper`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuardTable {
    /// The rules could not be read (not root, or no `nft`).
    #[default]
    Unknown,
    /// No such table.
    Absent,
    /// Exactly the first guard or its fallback, comment for comment.
    FirstGuard,
    /// Other rules: the gatekeeper's own, which the owner applied and kept.
    GatekeepersOwn,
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
    let units: Vec<Step> = UNITS.iter().map(|unit| unit_step(facts, unit, guard.is_none())).collect();
    let guard_changes = guard_files_change || units.first().is_some_and(|s| matches!(s.todo, Todo::Do(_)));
    plan.steps.extend(units);
    plan.steps.extend(stale_guard_link_step(facts, guard.as_deref()));
    plan.steps.extend(systemctl_steps(facts, guard.as_deref(), &plan.steps));
    if wish.first_guard == GuardWish::Off && facts.guard_table == GuardTable::FirstGuard {
        plan.steps.push(take_out_the_first_guard());
    }
    plan.notes.extend(guard_notes(facts, wish, guard, guard_changes));
    plan.notes.extend(left_masked(facts, false).into_iter().filter(|u| *u != GUARD_UNIT).map(|unit| format!(
        "{unit} is masked by you, so install left it as it is: not written, enabled, started or restarted. To take the mask away: sudo systemctl unmask {unit}, then run install again."
    )));
    plan
}

/// Something in systemd starts the first guard at boot: its unit's link
/// (enabled) or NetworkManager's drop-in (its `Wants=`).
fn starts_at_boot(facts: &Facts) -> bool {
    facts.enabled.contains(GUARD_UNIT) || facts.found.contains_key(DROP_IN.path)
}

/// Why the first guard is held (DOC-2), or `None` when it is on. Install
/// turns it on by itself only on a first install that finds the home
/// bridge: on any later run a held guard stays held until the owner says
/// `--first-guard-on`, so an upgrade never cuts off SSH (the guard's hold).
fn guard_held(facts: &Facts, wish: Wish) -> Option<String> {
    let first_install = !facts.found.contains_key(UNITS[0].path);
    match wish.first_guard {
        GuardWish::Off => Some("you turned it off (--first-guard-off)".to_string()),
        GuardWish::AsItIs if masked(facts, &UNITS[0]) => Some(format!(
            "{GUARD_UNIT} is masked by you, and install leaves a mask as it is: it does not write, enable or start the unit. To turn the first guard on all the same (the mask goes first): {TURN_ON}"
        )),
        GuardWish::AsItIs if starts_at_boot(facts) => None,
        _ if !facts.nft => Some(format!(
            "there is no {NFT} on this machine, so the first guard could not load. Install nftables, then run: {TURN_ON}"
        )),
        GuardWish::On => None,
        GuardWish::AsItIs if first_install && facts.home_bridge => None,
        GuardWish::AsItIs if !facts.home_bridge => Some(format!(
            "this machine has no home bridge {HOME_BRIDGE}. The first guard lets in only {HOME_BRIDGE}, Tailscale and the machine itself, so SSH and the pages would stop answering from every other network, now and at every boot. Its files are in place. Once you reach this machine from {HOME_BRIDGE}, over Tailscale or at its console, turn it on with: {TURN_ON}"
        )),
        GuardWish::AsItIs => Some(format!(
            "its unit is in place but nothing starts it at boot (an earlier install held it, or it was turned off), and install never turns it on by itself after the first install. Once you reach this machine from {HOME_BRIDGE}, over Tailscale or at its console, turn it on with: {TURN_ON}"
        )),
    }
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
    let kept = format!("{}.{KEPT}", file.path);
    let link = facts.links.get(file.path).filter(|l| l.target != Path::new(MASK));
    if let Some(changed) = found.filter(|f| f.text != file.text) {
        says.push_str(&format!(": the file there differs from what this wick ships, so it is kept as {kept}"));
        actions.push(Action::Write { path: kept.into(), contents: Contents::Kept(changed.text.clone()), mode: KEPT_MODE, owner: ROOT });
    } else if let Some(link) = link {
        // Round-6 SEC-18: the link itself is replaced, never written through.
        let to = link.target.display();
        says.push_str(&format!(
            ": a link to {to} is there, which differs from what this wick ships, so the text it points at is kept as {kept}"
        ));
        actions.push(Action::Write { path: kept.into(), contents: Contents::Kept(link.text.clone()), mode: KEPT_MODE, owner: ROOT });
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
/// NetworkManager starts, enabled or not, so it goes in only with the guard,
/// and a guard turned off takes it away.
fn drop_in_step(facts: &Facts, guard: Option<&str>) -> Step {
    if guard.is_some() {
        let why =
            "NetworkManager's drop-in wants the first guard (Wants=), so it would start the guard at every boot: it goes with the guard";
        if facts.found.contains_key(DROP_IN.path) {
            let says = format!("{}: taken away, since {why}", DROP_IN.path);
            return Step { says, todo: Todo::Do(vec![Action::Remove { path: DROP_IN.path.into() }]) };
        }
        return Step { says: DROP_IN.path.to_string(), todo: Todo::Held(why.to_string()) };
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
    let left = left_masked(facts, guard.is_none());
    let mut wanted: Vec<&str> = UNITS.iter().map(|u| u.source).filter(|u| !left.contains(u)).collect();
    if guard.is_some() {
        wanted.retain(|u| *u != GUARD_UNIT);
    }
    let to_enable: Vec<&str> = wanted.iter().copied().filter(|u| !facts.enabled.contains(*u)).collect();
    let mut started: Vec<&str> = PROGRAM_UNITS.to_vec();
    if guard.is_none() {
        started.insert(0, GUARD_UNIT);
    }
    let to_start: Vec<&str> = started.iter().copied().filter(|u| !facts.active.contains(*u) && !left.contains(u)).collect();
    let to_restart: Vec<&str> = PROGRAM_UNITS
        .iter()
        .copied()
        .filter(|u| !left.contains(u))
        .filter(|u| facts.active.contains(*u) && (!facts.binary_installed || unit_changed(&format!("{UNIT_FOLDER}/{u}"))))
        .collect();
    let to_disable: Vec<&str> = [GUARD_UNIT].into_iter().filter(|u| guard.is_some() && facts.enabled.contains(*u)).collect();
    let units_written = before.iter().any(|s| s.says.starts_with(UNIT_FOLDER) && matches!(s.todo, Todo::Do(_)));
    let reload = units_written || !to_disable.is_empty() || !to_enable.is_empty() || !to_start.is_empty() || !to_restart.is_empty();
    let says = "systemd reads the units again".to_string();
    vec![
        Step { says, todo: if reload { Todo::Do(vec![command(SYSTEMCTL, &["daemon-reload"])]) } else { Todo::Already } },
        systemctl("the first guard no longer starts at boot (never stopped: stopping unloads nothing)", "disable", to_disable),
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

/// `--first-guard-off` when what runs now is exactly the first guard (or
/// its fallback): its table is taken out, last. Never the gatekeeper's own
/// rules: those the owner applied and kept.
fn take_out_the_first_guard() -> Step {
    Step {
        says: "the first guard's rules, loaded at this boot, are taken out now (what runs is exactly the first guard, not rules you kept)"
            .to_string(),
        todo: Todo::Do(vec![command(NFT, &["delete", "table", "inet", firewall::GUARD_TABLE])]),
    }
}

/// What holding the first guard means for the rules in the kernel now.
fn held_rules_note(facts: &Facts, wish: Wish) -> String {
    let held = "Held means nothing loads the first guard at boot: not its unit, not NetworkManager's drop-in, not wickd apply-kept (the journal says so at each boot). Holding it unloads nothing:";
    let now = match (facts.guard_table, wish.first_guard) {
        (GuardTable::FirstGuard, GuardWish::Off) => "the first guard runs now, so it is taken out as the last step; then the router's own doors answer every network until you apply and keep the gatekeeper.".to_string(),
        (GuardTable::FirstGuard, _) => format!("the first guard runs now (loaded at this boot) and stays until the next boot. To take it out now: {TURN_OFF}"),
        (GuardTable::GatekeepersOwn, _) => "the gatekeeper's own rules run now and stay: you applied and kept them, and they load at every boot whether the first guard is held or not.".to_string(),
        (GuardTable::Absent, _) => "no guard table runs now.".to_string(),
        (GuardTable::Unknown, _) => "what runs now could not be read (run it with sudo); rules already loaded stay until the next boot.".to_string(),
    };
    format!("{held} {now}")
}

/// What the owner should read before saying yes.
fn guard_notes(facts: &Facts, wish: Wish, guard: Option<String>, guard_files_change: bool) -> Vec<String> {
    let mut notes = Vec::new();
    match guard {
        Some(why) => {
            notes.push(format!("The first guard is held: {why}."));
            notes.push(held_rules_note(facts, wish));
        }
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

/// `wickd install [--apply] [--first-guard-on | --first-guard-off]` on this machine.
pub fn main(wish: Wish) -> Result<(), String> {
    if let Some(uninstall) = wish.uninstall {
        return uninstall::main(wish.apply, uninstall);
    }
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
    for path in folders.chain(files).chain([GUARD_LINK]) {
        if let Some(found) = found_at(Path::new(path)) {
            facts.found.insert(path.to_string(), found);
        } else if let Some(link) = link_at(Path::new(path)) {
            facts.links.insert(path.to_string(), link);
        }
    }
    if systemd && facts.nft {
        facts.guard_table = guard_table_now();
    }
    if systemd {
        for unit in UNITS.iter().map(|u| u.source) {
            match systemctl_word("is-enabled", unit).as_str() {
                "enabled" => _ = facts.enabled.insert(unit.to_string()),
                word if word.starts_with("masked") => _ = facts.masked.insert(unit.to_string(), word.to_string()),
                _ => {}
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

/// A folder or plain file as it is; a link is no file here ([`link_at`]
/// reads it).
fn found_at(path: &Path) -> Option<Found> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() {
        return None;
    }
    let text = if meta.is_file() { std::fs::read_to_string(path).unwrap_or_default() } else { String::new() };
    Some(Found { mode: meta.mode() & PERMISSION_BITS, owner: Owner { user: meta.uid(), group: meta.gid() }, text })
}

/// What runs under the guard's table name now (`nft -j list ruleset`, read-only).
fn guard_table_now() -> GuardTable {
    let Ok(out) = clean_command(NFT).args(["-j", "list", "ruleset"]).output() else { return GuardTable::Unknown };
    match nft::parse_ruleset(&String::from_utf8_lossy(&out.stdout)) {
        Ok(ruleset) if out.status.success() => guard_table_in(&ruleset),
        _ => GuardTable::Unknown,
    }
}

/// The guard's table in these rules: none, exactly one of the two guard
/// files install ships (comment for comment, as the gatekeeper tells them
/// apart), or the gatekeeper's own rules.
fn guard_table_in(ruleset: &nft::Ruleset) -> GuardTable {
    if !ruleset.has_table("inet", firewall::GUARD_TABLE) {
        return GuardTable::Absent;
    }
    let mut running: Vec<String> = ruleset.rules_of("inet", firewall::GUARD_TABLE).filter_map(|r| r.comment.clone()).collect();
    running.sort();
    let shipped = |file: &Shipped| {
        let mut comments = nft::comments_in(file.text);
        comments.sort();
        comments == running
    };
    if GUARD_FILES.iter().any(shipped) {
        GuardTable::FirstGuard
    } else {
        GuardTable::GatekeepersOwn
    }
}

/// `systemctl VERB UNIT` printed this word (read-only questions).
fn systemctl_says(verb: &str, unit: &str, word: &str) -> bool {
    systemctl_word(verb, unit) == word
}

/// The word `systemctl VERB UNIT` printed (`masked` exits 1 and says so).
fn systemctl_word(verb: &str, unit: &str) -> String {
    clean_command(SYSTEMCTL)
        .args([verb, unit])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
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
    pub(super) fn installed() -> Facts {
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

    pub(super) fn commands(plan: &Plan) -> Vec<String> {
        let actions = plan.steps.iter().filter_map(|s| if let Todo::Do(a) = &s.todo { Some(a) } else { None }).flatten();
        actions.map(action_words).collect()
    }

    /// Hands that write down what they were asked, and fail on one program.
    #[derive(Default)]
    pub(super) struct Recorder {
        pub(super) did: Vec<String>,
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
        let plan = plan(&installed(), Wish { apply: true, first_guard: GuardWish::AsItIs, uninstall: None });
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

    pub(super) fn plan_of(facts: &Facts) -> Plan {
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
            let plan = plan(&facts, Wish { apply: true, first_guard: GuardWish::On, uninstall: None });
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
    pub(super) fn scratch(name: &str) -> PathBuf {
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
        let plan = plan(&Facts { home_bridge: false, ..fresh() }, Wish { apply: true, first_guard: GuardWish::On, uninstall: None });
        assert!(commands(&plan).iter().any(|c| c.starts_with("/usr/bin/systemctl start wick-first-guard.service")));
        assert!(plan.notes.iter().any(|n| n.contains("Read this before the first guard starts")));
    }

    #[test]
    fn without_nft_the_guard_is_held_even_with_the_anyway_word() {
        let plan = plan(&Facts { nft: false, ..fresh() }, Wish { apply: true, first_guard: GuardWish::On, uninstall: None });
        assert!(!commands(&plan).iter().any(|c| c.contains("nft -c") || c.contains("start wick-first-guard")));
        assert!(show(&plan).contains("there is no /usr/sbin/nft"));
    }

    #[test]
    fn without_root_applying_is_refused_before_any_step() {
        let facts = Facts { root: false, ..fresh() };
        let why = refusal(&facts, Wish { apply: true, first_guard: GuardWish::AsItIs, uninstall: None });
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

    /// `nft -j list ruleset` with the guard's table holding rules with
    /// these comments.
    fn ruleset_with(comments: &[String]) -> nft::Ruleset {
        let mut items = vec![serde_json::json!({"table": {"family": "inet", "name": firewall::GUARD_TABLE, "handle": 1}})];
        for (handle, comment) in comments.iter().enumerate() {
            let rule = serde_json::json!({"family": "inet", "table": firewall::GUARD_TABLE, "chain": "input", "handle": handle + 2, "expr": [], "comment": comment});
            items.push(serde_json::json!({ "rule": rule }));
        }
        nft::parse_ruleset(&serde_json::json!({ "nftables": items }).to_string()).unwrap_or_else(|why| panic!("{why}"))
    }

    #[test]
    fn the_first_guard_and_its_fallback_are_told_apart_from_the_gatekeepers_own_rules() {
        for file in GUARD_FILES {
            assert_eq!(guard_table_in(&ruleset_with(&nft::comments_in(file.text))), GuardTable::FirstGuard, "{}", file.source);
        }
        assert_eq!(guard_table_in(&ruleset_with(&["your door to the printer".to_string()])), GuardTable::GatekeepersOwn);
        let none = nft::parse_ruleset(r#"{"nftables": []}"#).unwrap_or_else(|why| panic!("{why}"));
        assert_eq!(guard_table_in(&none), GuardTable::Absent);
    }

    /// The guard's unit, installed but held: the state after a first
    /// install on a machine with no home bridge.
    fn held() -> Facts {
        let mut facts = Facts { home_bridge: false, ..installed() };
        facts.found.remove(DROP_IN.path);
        facts.enabled.remove(GUARD_UNIT);
        facts.active.remove(GUARD_UNIT);
        facts.guard_table = GuardTable::Absent;
        facts
    }

    /// (c) `--first-guard-off`: the unit's link and the drop-in go, systemd
    /// reads the units again, nothing is stopped, and a first guard that
    /// runs now is taken out last.
    #[test]
    fn first_guard_off_takes_away_both_starters_and_then_the_first_guard_that_runs() {
        let facts = Facts { guard_table: GuardTable::FirstGuard, ..installed() };
        let off = plan(&facts, Wish { apply: true, first_guard: GuardWish::Off, uninstall: None });
        assert_eq!(
            commands(&off),
            [
                "remove /etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf",
                "/usr/bin/systemctl daemon-reload",
                "/usr/bin/systemctl disable wick-first-guard.service",
                "/usr/sbin/nft delete table inet wick_gatekeeper",
            ]
        );
        let words = show(&off);
        assert!(words.contains("The first guard is held: you turned it off") && words.contains("taken out as the last step"), "{words}");
        let kept = plan(
            &Facts { guard_table: GuardTable::GatekeepersOwn, ..installed() },
            Wish { apply: true, first_guard: GuardWish::Off, uninstall: None },
        );
        assert!(
            !commands(&kept).iter().any(|c| c.contains("nft delete")),
            "the gatekeeper's own rules are the owner's: {:?}",
            commands(&kept)
        );
        assert!(show(&kept).contains("the gatekeeper's own rules run now and stay"));
        for wish in [GuardWish::Off, GuardWish::On, GuardWish::AsItIs] {
            let all = commands(&plan(&facts, Wish { apply: true, first_guard: wish, uninstall: None })).join("\n");
            assert!(!all.contains("stop"), "a loaded guard is never stopped to hold it: {all}");
        }
        assert!(plan(&held(), Wish { apply: true, first_guard: GuardWish::Off, uninstall: None }).is_done(), "held already: nothing to do");
    }

    /// (e) The guard's hold: a later run (an upgrade) on a held machine
    /// never turns the guard on by itself, even once the home bridge is
    /// there, and says the one command that does.
    #[test]
    fn a_held_guard_stays_held_on_an_upgrade_and_the_words_say_how_to_turn_it_on() {
        for facts in [held(), Facts { home_bridge: true, binary_installed: false, ..held() }] {
            let plan = plan(&facts, Wish { apply: true, first_guard: GuardWish::AsItIs, uninstall: None });
            let all = commands(&plan).join("\n");
            assert!(!all.contains("wick-first-guard"), "{all}");
            let words = show(&plan);
            assert!(words.contains("The first guard is held") && words.contains(TURN_ON), "{words}");
            assert!(words.contains("Holding it unloads nothing"), "{words}");
        }
    }

    /// (c) `--first-guard-on` on a held machine: the nft check, the drop-in,
    /// the unit's link, and the guard started, after the warning.
    #[test]
    fn first_guard_on_turns_a_held_guard_on_with_both_starters() {
        let plan = plan(&held(), Wish { apply: true, first_guard: GuardWish::On, uninstall: None });
        let all = commands(&plan);
        for expected in [
            "/usr/sbin/nft -c -f /usr/lib/wick/first-guard.nft",
            "write /etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf (mode 0644, root's)",
            "/usr/bin/systemctl enable wick-first-guard.service",
            "/usr/bin/systemctl start wick-first-guard.service",
        ] {
            assert!(all.iter().any(|c| c == expected), "{expected} in {all:#?}");
        }
        assert!(plan.notes.iter().any(|n| n.contains("Read this before the first guard starts")));
    }

    /// The link `systemctl enable` makes is where the unit's `WantedBy=`
    /// says, and the drop-in is the one that wants the guard: the two
    /// places boot reads to tell a held guard.
    #[test]
    fn the_guards_starters_are_its_units_link_and_the_drop_in_that_wants_it() {
        let wanted_by = UNITS[0].text.lines().find_map(|l| l.strip_prefix("WantedBy=")).unwrap_or_default();
        assert_eq!(GUARD_LINK, format!("{UNIT_FOLDER}/{wanted_by}.wants/{GUARD_UNIT}"));
        assert!(DROP_IN.text.lines().any(|l| l == format!("Wants={GUARD_UNIT}")));
        assert_eq!(GUARD_STARTERS, [GUARD_LINK, DROP_IN.path]);
    }

    /// `wickd apply-kept --stage before-network` on a simulated board, as at
    /// boot, with no kept table of the gatekeeper's: what it said, and its
    /// journal (every command it runs is journaled).
    pub(super) fn boot_with_no_kept_table(board: wick_router::simulated::Simulated, name: &str) -> (Vec<String>, String) {
        use crate::lifecycle::{Lifecycle, Rules};
        use std::time::Duration;
        let folder = scratch(name);
        let rules = Rules {
            mode: crate::config::Mode::Apply,
            keep_window: Duration::from_secs(90),
            plan_lifetime: Duration::from_secs(900),
            most_plans: 8,
            look_cache: Duration::ZERO,
            agent_autonomy: crate::config::Autonomy::Low,
            agent_pause: Duration::from_secs(300),
            without_wicks_firewall: false,
            answers_kept_most: crate::lifecycle::ANSWERS_KEPT_MOST,
            survey_kept: crate::lifecycle::SURVEY_KEPT,
        };
        let pending = wick_router::applier::Pending::in_file(folder.join("state/pending-apply.json"), 4 << 20);
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let journal = wick_router::journal::Journal::in_memory();
        let started = Lifecycle::start_at_boot(Box::new(board), folder.join("settings"), journal, pending, layouts, rules);
        let mut life = started.unwrap_or_else(|why| panic!("{why}"));
        let said = crate::boot::apply_kept(&mut life, &[], Duration::ZERO, crate::boot::Stage::BeforeNetwork).lines();
        let journal = life.recent(400).join("\n");
        let _ = std::fs::remove_dir_all(&folder);
        (said, journal)
    }

    /// The guard's hold (b4-docs, need 1): install held the first guard (its
    /// unit is not enabled and NetworkManager's drop-in is not there), and
    /// the gatekeeper has no kept table. The boot loads no first guard, so
    /// SSH still answers after a reboot, and the journal says it is held,
    /// why, and the one command that turns it on.
    #[test]
    fn a_boot_where_install_held_the_first_guard_never_loads_it() {
        use wick_core::Thing;
        let held = wick_router::simulated::Simulated::new()
            .without(Thing::File("/etc/systemd/system/sysinit.target.wants/wick-first-guard.service"))
            .without(Thing::File(DROP_IN.path));
        let (said, journal) = boot_with_no_kept_table(held, "held-boot");
        assert!(!journal.contains("nft -f /usr/lib/wick/first-guard"), "a held first guard is never loaded at boot: {journal}");
        assert!(said[0].contains("the first guard is held") && said[0].contains("--first-guard-on"), "{said:#?}");
        assert!(journal.contains("apply-kept: gatekeeper: the first guard is held"), "{journal}");
        let (said, journal) = boot_with_no_kept_table(wick_router::simulated::Simulated::new(), "not-held-boot");
        assert!(journal.contains("nft -f /usr/lib/wick/first-guard.nft"), "a guard systemd starts is loaded again: {journal}");
        assert!(said[0].contains("wick's first guard stays"), "{said:#?}");
        let one = wick_router::simulated::Simulated::new().without(Thing::File(GUARD_LINK));
        assert!(
            boot_with_no_kept_table(one, "drop-in-only").1.contains("nft -f /usr/lib/wick/first-guard.nft"),
            "the drop-in alone starts it"
        );
    }
}
