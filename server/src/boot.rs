//! Putting back, at boot, what the owner kept: `wickd apply-kept`.
//!
//! In plain words: some of what the router was told lives only inside the
//! running kernel: the firewall's tables, the queues that keep the line
//! smooth, the road rules, a road shared over two uplinks. A restart wipes
//! them, while what the owner kept is still on disk. So at boot they are
//! put back, in three steps, each run by its own systemd unit (in
//! `server/systemd/`):
//!
//! 0. **The first guard, before anything else** (`wick-first-guard.service`,
//!    root, `nft -f /usr/lib/wick/first-guard-fallback.nft` then
//!    `nft -f /usr/lib/wick/first-guard.nft` over it): the firewall every
//!    boot starts with, in every mode (round-3 judging WB3-01, WB3-02). It
//!    reads nothing of wick's (no `wickd.json`, no helper, no settings), so
//!    no typo, missing file or helper that will not start can leave the
//!    router open. When the first guard will not load, the smaller
//!    fallback guard stays; NetworkManager waits for the unit but never
//!    needs it, so the owner keeps Tailscale whatever happens. This file
//!    does not run it; it only ever replaces it with what the owner kept,
//!    or, when `wickd.json` says `"without_wicks_firewall": true` and there
//!    is no kept table, takes it down.
//! 1. **Before the network comes up** (`wick-apply-kept.service`,
//!    `Before=network-pre.target`): the firewall. The router's guard (the
//!    gatekeeper) goes first, then every other firewall table, each loaded
//!    from the very file the owner kept (`/etc/wick/nftables/<table>.nft`),
//!    so the tables are exactly as kept (a door forwarding's "router's own
//!    doors" list included, worked out when wickd was listening). The guard
//!    is put back in observe mode too: the owner kept it, and boot is not
//!    run time. When the guard's kept file is missing, unreadable or will
//!    not load, or its settings file cannot be used, the first guard stays
//!    (it is loaded again, to be sure) and the journal says why: the router
//!    never comes up open (docs/standard.md B-02). One table that will not
//!    load does not stop the others.
//! 2. **Once the network is up** (`wick-apply-kept-network.service`,
//!    `After=network-online.target`, `Before=wickd.service`): every other
//!    job whose work a restart wipes (roads, road rules, the shared road,
//!    queues, the access point). These need their connections to exist, so
//!    each is planned from its kept settings with no change typed, exactly
//!    as a page would, and a plan that is not empty is applied and kept at
//!    once: nobody is there to press Keep, and the owner already kept these
//!    settings.
//!
//! Which job belongs to which stage is the job's own declaration
//! (`About::wickd.at_restart`: `Guard`, `FirewallTable`, `PlannedAgain`, or
//! `Kept` for work that lives in files programs read by themselves). This
//! file names no job (round-2 judging, CD-01). Each unit says its stage on
//! the command line (`wickd apply-kept --stage before-network`, `cli.rs`);
//! run by hand, without it, both stages run, firewall first.
//!
//! Who does the work: `wickd apply-kept` runs as the user `wick`, like
//! wickd, and asks the root helper (`wick-helper.service`, started before
//! either stage) for each command and file, so the settings it saves are
//! ones wickd can read at its next start. A settings file that cannot be
//! read or loaded leaves only that job out
//! ([`Lifecycle::start_at_boot`]); if it is the guard's, the first guard
//! stays.
//!
//! The rules, so this can never do more than put back what was kept:
//!
//! - the guard in every mode; everything else only in apply mode (observe
//!   mode says so and puts back nothing else);
//! - never while an earlier change could not be undone (applying is
//!   blocked, as for the pages); then only the guard is put back, because a
//!   router without its firewall is worse than one whose firewall is old;
//! - only what was kept: a table file exists only after the owner applied
//!   it (and the start's recovery has already undone a change nobody kept),
//!   and a job without a settings file is skipped in stage 2 (nothing is
//!   adopted here); requests are never stored, so a restart, a download or
//!   an upgrade can never be repeated by it;
//! - one job at a time, journaled with the actor "wickd at boot"; a plan
//!   with problems is not run and the journal says why; a step that fails
//!   is undone like any other apply.
//!
//! Expert terms: a default-deny boot ruleset loaded before
//! `network-pre.target`, which NetworkManager waits for but never requires
//! (fail-closed boot ordering that cannot lock the owner out), atomic
//! per-table loads (`nft -f`), and idempotent
//! reconciliation of kept configuration with the running state.

use std::path::Path;
use std::time::Duration;

use wick_core::{Answer, AtRestart, Command, Look, WayAbout};
use wick_router::firewall;
use wick_router::programs::nft;

use crate::config::Mode;
use crate::lifecycle::{Actor, ByItself, Lifecycle};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// Which part of the put-back this run does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The firewall tables, from their kept files, before the network.
    BeforeNetwork,
    /// The rest, planned again from kept settings, once the network is up.
    AfterNetwork,
    /// Both, firewall first: a run by hand.
    Both,
}

impl Stage {
    /// The stage a unit file asks for with `--stage`: `before-network` or
    /// `after-network`; `None` for any other word.
    pub fn from_word(word: &str) -> Option<Stage> {
        match word {
            "before-network" => Some(Stage::BeforeNetwork),
            "after-network" => Some(Stage::AfterNetwork),
            _ => None,
        }
    }

    fn tables(self) -> bool {
        self != Stage::AfterNetwork
    }

    fn the_rest(self) -> bool {
        self != Stage::BeforeNetwork
    }
}

/// One job a restart wipes, as its declaration says, in the order boot
/// puts them back: the guard, the other tables, then the rest.
struct ToPutBack {
    id: &'static str,
    at_restart: AtRestart,
}

/// Every built job whose work a restart wipes, in boot order: the guard
/// first, then the other firewall tables, then the rest (each group in
/// the registry's order).
fn to_put_back() -> Vec<ToPutBack> {
    let mut jobs: Vec<ToPutBack> = wick_router::registry::built()
        .iter()
        .map(|c| ToPutBack { id: c.about().id, at_restart: c.about().wickd.at_restart })
        .filter(|j| j.at_restart != AtRestart::Kept)
        .collect();
    jobs.sort_by_key(|j| match j.at_restart {
        AtRestart::Guard { .. } => 0,
        AtRestart::FirewallTable { .. } => 1,
        AtRestart::PlannedAgain { .. } | AtRestart::Kept => 2,
    });
    jobs
}

/// Which jobs a restart wipes and have a kept settings file, read before
/// [`Lifecycle::start`], which adopts (and writes) settings for jobs that
/// have none.
pub fn kept_jobs(settings_dir: &Path) -> Vec<&'static str> {
    to_put_back().iter().map(|j| j.id).filter(|id| settings_dir.join(format!("{id}.json")).is_file()).collect()
}

/// How one job came back at boot (research RQ-M5): a value the caller
/// counts, beside the sentence the journal keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// Put back as kept, or already as kept.
    Back,
    /// Nothing was kept for it, so there is nothing to put back.
    NothingKept,
    /// Its settings file could not be used, so it was left out.
    LeftOut,
    /// It was not put back, or not fully.
    Failed,
}

/// One job's line of `wickd apply-kept`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobBack {
    pub job: &'static str,
    pub came: Came,
    pub says: String,
}

/// What `wickd apply-kept` did: a value per job, and notes that are about
/// no one job (observe mode).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptBack {
    pub jobs: Vec<JobBack>,
    pub notes: Vec<String>,
}

impl KeptBack {
    /// Every line, in the order they were said.
    pub fn lines(&self) -> Vec<String> {
        self.jobs.iter().map(|j| j.says.clone()).chain(self.notes.iter().cloned()).collect()
    }

    /// How many jobs did not come back (left out or failed).
    pub fn not_back(&self) -> usize {
        self.jobs.iter().filter(|j| matches!(j.came, Came::LeftOut | Came::Failed)).count()
    }
}

/// Put back what was kept, for the stage the unit file asked for
/// (`--stage`). Returns a value per job, each with its sentence, also
/// written to the journal. In observe mode only the guard is put back (the
/// owner kept it, and boot is not run time); everything else waits for
/// apply mode.
pub fn apply_kept(life: &mut Lifecycle, kept: &[&str], now: Duration, stage: Stage) -> KeptBack {
    let observing = life.mode() == Mode::Observe;
    let blocked = life.blocked().map(str::to_string);
    let left_out: Vec<(String, String)> = life.left_out().to_vec();
    for (id, why) in &left_out {
        life.note(&format!("apply-kept: {id}: its settings file could not be used ({why}); it is left out and the rest go on"));
    }
    let unreadable = |id: &str| left_out.iter().find(|(left, _)| left == id).map(|(_, why)| why.clone());
    let mut back = KeptBack::default();
    for job in to_put_back() {
        let (came, says) = match job.at_restart {
            AtRestart::Guard { table_file, first_guard_file, .. } if stage.tables() => {
                let guard = Guard { id: job.id, table_file, first_guard_file };
                let says = put_back_guard(life, &guard, unreadable(job.id).as_deref());
                (guard_came(life), says)
            }
            _ if observing => continue,
            AtRestart::FirewallTable { table_file } if stage.tables() => match &blocked {
                Some(why) => (Came::Failed, format!("{}: not put back: {why}", job.id)),
                None => put_back_table(life, job.id, table_file),
            },
            AtRestart::PlannedAgain { why, .. } if stage.the_rest() => {
                let (came, says) = match (&blocked, unreadable(job.id)) {
                    (Some(blocked), _) => (Came::Failed, format!("{}: not put back: {blocked}", job.id)),
                    (None, Some(unread)) => {
                        (Came::LeftOut, format!("{}: not put back: its settings file could not be used ({unread})", job.id))
                    }
                    (None, None) if kept.contains(&job.id) => put_back(life, job.id, now),
                    (None, None) => (Came::NothingKept, format!("{}: no kept settings, so nothing to put back", job.id)),
                };
                (came, format!("{says} ({why})"))
            }
            _ => continue,
        };
        life.note(&format!("apply-kept: {says}"));
        back.jobs.push(JobBack { job: job.id, came, says });
    }
    if observing {
        let says = "observe mode: only the guard was put back; nothing else is (wickd.json \"mode\": \"apply\" turns the rest on)";
        life.note(&format!("apply-kept: {says}"));
        back.notes.push(says.to_string());
    }
    if stage.tables() {
        let guard = match guard_on_machine(life) {
            Ok(true) => "the running rules show wick's guard turning away what no rule lets in".to_string(),
            Ok(false) => "the running rules show no guard of wick's: the router has no firewall of wick's own now".to_string(),
            Err(why) => format!("whether wick's guard runs is unknown: {why}"),
        };
        life.note(&format!("apply-kept: {guard}"));
    }
    back
}

/// How the guard came back, from the machine, not from its sentence: back
/// when wick's guard runs (or the owner said another firewall guards the
/// router), else failed, so `wickd apply-kept` says a router that came up
/// without its guard.
fn guard_came(life: &Lifecycle) -> Came {
    if life.without_wicks_firewall() || guard_on_machine(life) == Ok(true) {
        Came::Back
    } else {
        Came::Failed
    }
}

/// The way that may load this table file: the job's active way, if it
/// declared `nft -f <file>`. `None`: the way in use keeps no table of its
/// own (address sharing through NetworkManager, say).
fn table_way(life: &Lifecycle, id: &str, table_file: &str) -> Option<WayAbout> {
    let way = life.concept(id)?.way()?;
    wick_core::reach::check_command(&way, &load(table_file)).ok().map(|()| way)
}

/// `nft -f <file>`: one transaction that replaces only that table.
fn load(file: &str) -> Command {
    Command::program("nft", &["-f", file])
}

/// Run one command through the machine for this way, and journal it with
/// what happened, as the applier journals every command it runs.
fn run(life: &mut Lifecycle, way: &WayAbout, command: &Command) -> Result<String, String> {
    let ran = life.machine().run(way, command);
    let outcome = match &ran {
        Ok(_) => "done".to_string(),
        Err(why) => format!("failed: {why}"),
    };
    life.note(&format!("apply-kept ran `{}` for {}: {outcome}", command.short(), way.job));
    ran
}

/// One firewall table: load its kept file again, as it is.
fn put_back_table(life: &mut Lifecycle, id: &str, table_file: &str) -> (Came, String) {
    let Some(way) = table_way(life, id, table_file) else {
        return (Came::NothingKept, format!("{id}: its way in use keeps no table of its own, so nothing to put back"));
    };
    match life.machine().look(&way, &Look::file(table_file)) {
        Answer::NoSuchFile => (Came::NothingKept, format!("{id}: no kept table, so nothing to put back")),
        Answer::Failed(why) => (Came::Failed, format!("{id}: not put back: {table_file} could not be read ({why})")),
        Answer::Text(_) => match run(life, &way, &load(table_file)) {
            Ok(_) => (Came::Back, format!("{id}: table put back from {table_file}")),
            Err(why) => (Came::Failed, format!("{id}: not put back: {table_file} would not load ({why})")),
        },
    }
}

/// The router's guard, as its declaration names it: its kept table file,
/// and the first guard's file (`first_guard_file` in the declaration),
/// which the install put outside every folder wick may write.
struct Guard<'a> {
    id: &'a str,
    table_file: &'a str,
    first_guard_file: &'a str,
}

/// The router's guard: load its kept file over the first guard. When there
/// is no kept file, it cannot be read or will not load, or the guard's own
/// settings file could not be used (`unreadable`), the first guard stays:
/// wick cannot tell what the owner kept, and a router that comes up closed
/// is better than one that comes up open (docs/standard.md B-02). With no
/// kept file and `"without_wicks_firewall": true`, the owner said another
/// firewall guards the router, so the first guard is taken down.
fn put_back_guard(life: &mut Lifecycle, guard: &Guard, unreadable: Option<&str>) -> String {
    let Guard { id, table_file, first_guard_file } = *guard;
    let Some(way) = table_way(life, id, table_file) else {
        return format!("{id}: its way in use keeps no table of its own, so wick has no firewall of its own at this boot");
    };
    let why = match (unreadable, life.machine().look(&way, &Look::file(table_file))) {
        (Some(unread), _) => format!("its settings file could not be used ({unread})"),
        (None, Answer::NoSuchFile) if life.without_wicks_firewall() => return take_the_first_guard_down(life, &way, id),
        (None, Answer::NoSuchFile) => "there is no kept table (the gatekeeper's own rules were never applied and kept)".to_string(),
        (None, Answer::Failed(why)) => format!("{table_file} could not be read ({why})"),
        (None, Answer::Text(_)) => match run(life, &way, &load(table_file)) {
            Ok(_) => return format!("{id}: table put back from {table_file}, before the network"),
            Err(why) => format!("{table_file} would not load ({why})"),
        },
    };
    if first_guard_held(life) {
        return format!(
            "{id}: the first guard is held, so it is not loaded although {why}: {}, and wick never loads it in systemd's place. Nothing of wick's guards the router's own doors at this boot; SSH answers from every network as before wick. Turn it on with: sudo wickd install --apply --first-guard-on",
            held_because(life)
        );
    }
    match run(life, &way, &load(first_guard_file)) {
        Ok(_) => format!(
            "{id}: wick's first guard stays, because {why}; only loopback, the home bridge and Tailscale reach the router until the owner applies and keeps the gatekeeper"
        ),
        Err(failed) => {
            format!("{id}: {why}, and the first guard could not be loaded again ({failed}); whatever wick-first-guard.service loaded (the first guard or its smaller fallback) still runs, since a load that fails changes nothing")
        }
    }
}

/// Is the first guard held? It is when nothing in systemd starts it at
/// boot: neither its unit's `[Install]` link nor NetworkManager's drop-in
/// that wants it is there (`install::GUARD_STARTERS`). Install leaves both
/// out on a machine with no home bridge, and `wickd install --first-guard-off`
/// takes both away. Only root writes those places, so a wickd that was
/// taken over cannot hold the guard by writing a file of its own; and the
/// boot then does what systemd does, never loading the guard in its place.
/// A masked unit is held too: systemd never starts it, whatever links it.
pub fn first_guard_held(life: &Lifecycle) -> bool {
    let machine = life.machine();
    !crate::install::GUARD_STARTERS.iter().any(|path| machine.has(&wick_core::Thing::File(path))) || first_guard_masked(life)
}

/// Which hold it is, in the boot's words.
fn held_because(life: &Lifecycle) -> &'static str {
    if first_guard_masked(life) {
        "its unit is masked by the owner (systemctl mask), the owner's word that systemd never start it"
    } else {
        "nothing in systemd starts it at boot (install holds it on a machine with no home bridge br-wick, or the owner turned it off)"
    }
}

/// Where the first guard's unit may be masked: `/etc/systemd/system`
/// (`systemctl mask`) and `/run/systemd/system` (`mask --runtime`), both
/// folders only root can change (A185). A link there is read only when
/// root made it (`no_links`).
const GUARD_UNIT_PLACES: [&str; 2] = [crate::install::UNITS[0].path, "/run/systemd/system/wick-first-guard.service"];

/// What the boot reads to see a mask, and nothing else.
const MASK_READS: WayAbout = WayAbout {
    job: "wickd",
    id: "boot",
    title: "the first guard's unit, read at boot to see whether the owner masked it",
    trade_off: "",
    reads: &[wick_core::Allow::File { path: GUARD_UNIT_PLACES[0] }, wick_core::Allow::File { path: GUARD_UNIT_PLACES[1] }],
    changes: &[],
    needs: &[],
    source: file!(),
};

/// The owner masked the first guard's unit. systemd.unit(5), "Description":
/// a unit file that is empty (size 0) or a link to /dev/null is not loaded,
/// its load state is "masked", and it cannot be started. Read through the
/// link, both are no text at all.
fn first_guard_masked(life: &Lifecycle) -> bool {
    GUARD_UNIT_PLACES
        .iter()
        .any(|path| matches!(life.machine().look(&MASK_READS, &Look::file(path)), Answer::Text(text) if text.is_empty()))
}

/// `"without_wicks_firewall": true` and no kept table: the owner's other
/// firewall guards the router, so wick's first guard comes down. Only the
/// owner can write that key (no agent, no restore).
fn take_the_first_guard_down(life: &mut Lifecycle, way: &WayAbout, id: &str) -> String {
    let destroy = Command::program("nft", &["destroy", "table", "inet", firewall::GUARD_TABLE]);
    match run(life, way, &destroy) {
        Ok(_) => format!(
            "{id}: no kept table, and wickd.json says another firewall guards this router (without_wicks_firewall), so wick's first guard was taken down"
        ),
        Err(why) => format!("{id}: wick's first guard could not be taken down ({why}), so it still guards the router"),
    }
}

/// Is wick's guard loaded on the machine now, dropping what no rule takes
/// in and through? A machine fact (`nft -j list ruleset`, read through the
/// guard's own way), never the guard's settings (architecture A23). `Err`
/// when there is no guard job or the rules cannot be read.
pub fn guard_on_machine(life: &Lifecycle) -> Result<bool, String> {
    let guard = life
        .concepts()
        .iter()
        .find(|c| matches!(c.about().wickd.at_restart, AtRestart::Guard { .. }))
        .ok_or("No job is the router's guard.")?;
    let way = guard.way().ok_or("The guard has no way that can run here.")?;
    match life.machine().look(&way, &nft::ruleset()) {
        Answer::Text(text) => nft::parse_ruleset(&text).map(|ruleset| firewall::guards_inbound(&ruleset)),
        Answer::Failed(why) => Err(format!("The running firewall rules could not be read: {why}")),
        Answer::NoSuchFile => Err("The running firewall rules could not be read.".into()),
    }
}

/// One job of stage 2: plan from its kept settings with no change typed;
/// run it and keep it when it is not empty.
/// While wickd runs: put back the work of each job whose declaration says
/// it is watched (`AtRestart::PlannedAgain { watched: true }`, traffic
/// shaping: a PPPoE login makes `ppp0` again and its queues are gone). wickd
/// calls this once a minute ([`WATCH_EVERY`]). The same rules as at boot,
/// and two more: nothing while a change waits for Keep, and nothing is
/// journaled or kept as a plan unless the job's plan from its kept settings
/// is not empty (a fresh look, then the concept's own plan, checked before
/// any plan is stored). Returns one sentence per job put back.
pub fn put_back_watched(life: &mut Lifecycle, now: Duration) -> Vec<String> {
    if life.mode() == Mode::Observe || life.blocked().is_some() || life.in_flight(now).is_some() {
        return Vec::new();
    }
    let watched = to_put_back().into_iter().filter(|j| matches!(j.at_restart, AtRestart::PlannedAgain { watched: true, .. }));
    let mut said = Vec::new();
    for job in watched {
        if life.differs_from_kept(job.id, now) {
            let (_, says) = put_back(life, job.id, now);
            life.note(&format!("put back while running: {says}"));
            said.push(says);
        }
    }
    said
}

/// How often wickd checks the watched jobs ([`put_back_watched`]).
pub const WATCH_EVERY: Duration = Duration::from_secs(60);

fn put_back(life: &mut Lifecycle, id: &str, now: Duration) -> (Came, String) {
    match life.apply_and_keep(id, &[], Actor::Boot, now, &|_| Ok(())) {
        ByItself::NotPlanned(why) => (Came::Failed, format!("{id}: could not be planned: {why}")),
        ByItself::NotRun(why) | ByItself::Told(why) => (Came::Failed, format!("{id}: not put back: {why}")),
        ByItself::AlreadySo | ByItself::Saved => (Came::Back, format!("{id}: already as kept")),
        ByItself::Kept { steps, .. } => (Came::Back, format!("{id}: put back as kept ({steps} step(s))")),
        ByItself::Undone(why) => (Came::Failed, format!("{id}: applied, but could not be kept, so it was undone: {why}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Autonomy;
    use crate::lifecycle::Outcome;
    use crate::lifecycle::Rules;
    use std::path::PathBuf;
    use wick_router::applier::Pending;
    use wick_router::journal::Journal;
    use wick_router::machine::Machine;
    use wick_router::simulated::Simulated;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("wickd-boot-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// A wickd on a simulated board: what the board looks like after a
    /// restart (the simulated board keeps nothing between two of them,
    /// except the files `board` already holds).
    fn life_on(folder: &Path, mode: Mode, board: Simulated) -> Lifecycle {
        start_on(folder, mode, board, false)
    }

    /// As `wickd apply-kept` starts: a job whose file cannot be used is
    /// left out, nothing is adopted.
    fn boot_life_on(folder: &Path, board: Simulated) -> Lifecycle {
        start_on(folder, Mode::Apply, board, true)
    }

    /// The rules a test wickd runs by. Most tests are not about the
    /// guard, so another firewall guards their router; the guard's own
    /// tests say otherwise.
    fn boot_rules(mode: Mode) -> Rules {
        Rules {
            mode,
            keep_window: Duration::from_secs(90),
            plan_lifetime: Duration::from_secs(900),
            most_plans: 8,
            look_cache: Duration::ZERO,
            agent_autonomy: Autonomy::Low,
            agent_pause: Duration::from_secs(300),
            without_wicks_firewall: false,
            answers_kept_most: crate::lifecycle::ANSWERS_KEPT_MOST,
            survey_kept: crate::lifecycle::SURVEY_KEPT,
        }
    }

    fn start_on(folder: &Path, mode: Mode, board: Simulated, at_boot: bool) -> Lifecycle {
        // Apply mode would make other high-impact plans wait for the
        // guard; these boards run none.
        let rules = Rules { without_wicks_firewall: !at_boot && mode == Mode::Apply, ..boot_rules(mode) };
        let pending = Pending::in_file(folder.join("state/pending-apply.json"), 4 << 20);
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let (machine, settings, journal) = (Box::new(board), folder.join("settings"), Journal::in_memory());
        let started = if at_boot {
            Lifecycle::start_at_boot(machine, settings, journal, pending, layouts, rules)
        } else {
            // A wickd that served: every job adopted, as it does in the
            // background once it listens (BD-06).
            Lifecycle::start(machine, settings, journal, pending, layouts, rules).map(|mut life| {
                while life.adopt_one() {}
                life
            })
        };
        started.unwrap_or_else(|why| panic!("{why}"))
    }

    fn life(folder: &Path, mode: Mode) -> Lifecycle {
        life_on(folder, mode, Simulated::new())
    }

    fn typed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// A board after a restart that still has the gatekeeper's kept file on
    /// disk (the simulated board forgets files between two of them).
    fn board_with_file(path: &str, text: &str) -> Simulated {
        let board = Simulated::new();
        let way = wick_router::registry::find_way("gatekeeper", "nftables").unwrap_or_else(|| panic!("the gatekeeper's way"));
        let written = board.run(&way, &Command::write_file(path, text));
        assert!(written.is_ok(), "{written:?}");
        board
    }

    const GUARD_FILE: &str = "/etc/wick/nftables/wick_gatekeeper.nft";

    #[test]
    fn before_the_network_the_kept_gatekeeper_table_is_loaded_from_its_file_first() {
        let folder = folder("guard-first");
        let mut after = life_on(&folder, Mode::Apply, board_with_file(GUARD_FILE, "table inet wick_gatekeeper { }\n"));
        let said = apply_kept(&mut after, &[], Duration::ZERO, Stage::BeforeNetwork).lines();
        assert!(said[0].starts_with("gatekeeper: table put back from /etc/wick/nftables/wick_gatekeeper.nft"), "{said:#?}");
        assert!(said.iter().any(|s| s == "door-forwarding: no kept table, so nothing to put back"), "{said:#?}");
        assert!(!said.iter().any(|s| s.starts_with("road-rules")), "roads wait for the network: {said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(journal.contains("nft -f /etc/wick/nftables/wick_gatekeeper.nft"), "{journal}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    const FIRST_GUARD_LOAD: &str = "nft -f /usr/lib/wick/first-guard.nft";

    #[test]
    fn a_kept_gatekeeper_file_that_will_not_load_leaves_the_first_guard_and_is_journaled() {
        let folder = folder("fail-closed");
        let board = board_with_file(GUARD_FILE, "this is not nftables\n");
        board.fail_when("nft -f /etc/wick/nftables/wick_gatekeeper.nft");
        let mut after = life_on(&folder, Mode::Apply, board);
        let said = apply_kept(&mut after, &[], Duration::ZERO, Stage::BeforeNetwork).lines();
        assert!(said[0].contains("wick's first guard stays") && said[0].contains("would not load"), "{said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(journal.contains(FIRST_GUARD_LOAD), "{journal}");
        assert!(journal.contains("apply-kept: gatekeeper: wick's first guard stays"), "{journal}");
        assert!(!journal.contains("destroy"), "a guard that will not load never leaves the router open: {journal}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn one_table_that_will_not_load_does_not_stop_the_others() {
        let folder = folder("one-bad-table");
        let board = board_with_file(GUARD_FILE, "table inet wick_gatekeeper { }\n");
        let doors = wick_router::registry::find_way("door-forwarding", "nftables").unwrap_or_else(|| panic!("door forwarding's way"));
        assert!(board.run(&doors, &Command::write_file("/etc/wick/nftables/wick_doors.nft", "broken\n")).is_ok());
        board.fail_when("nft -f /etc/wick/nftables/wick_doors.nft");
        let mut after = life_on(&folder, Mode::Apply, board);
        let back = apply_kept(&mut after, &[], Duration::ZERO, Stage::BeforeNetwork);
        let came = |id: &str| back.jobs.iter().find(|j| j.job == id).map(|j| j.came);
        assert_eq!(
            (came("door-forwarding"), came("gatekeeper"), came("usage")),
            (Some(Came::Failed), Some(Came::Back), Some(Came::NothingKept))
        );
        let said = back.lines();
        assert!(said.iter().any(|s| s.starts_with("door-forwarding: not put back")), "{said:#?}");
        assert!(said[0].starts_with("gatekeeper: table put back"), "{said:#?}");
        assert!(said.iter().any(|s| s == "usage: no kept table, so nothing to put back"), "the ones after it still ran: {said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn while_applying_is_blocked_only_the_guard_is_put_back() {
        let folder = folder("blocked");
        std::fs::create_dir_all(folder.join("state")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(folder.join("state/pending-apply.unrecovered.json"), "{}").unwrap_or_else(|e| panic!("{e}"));
        let mut after = life_on(&folder, Mode::Apply, board_with_file(GUARD_FILE, "table inet wick_gatekeeper { }\n"));
        assert!(after.blocked().is_some());
        let said = apply_kept(&mut after, &["road-rules"], Duration::ZERO, Stage::Both).lines();
        assert!(said[0].starts_with("gatekeeper: table put back"), "a firewall is better than none: {said:#?}");
        assert!(said.iter().filter(|s| !s.starts_with("gatekeeper")).all(|s| s.contains("not put back")), "{said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn with_no_kept_gatekeeper_file_the_first_guard_stays_and_is_said_plainly() {
        let folder = folder("never-on");
        let mut first = boot_life_on(&folder, Simulated::new());
        let said = apply_kept(&mut first, &[], Duration::ZERO, Stage::BeforeNetwork).lines();
        assert!(said[0].contains("wick's first guard stays, because there is no kept table"), "{said:#?}");
        let journal = first.recent(400).join("\n");
        assert!(journal.contains(FIRST_GUARD_LOAD) && !journal.contains("destroy"), "{journal}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The gatekeeper was on and kept, then its kept file was lost (a
    /// restore of the settings without it, a deleted file): its settings
    /// still say on, and the router must not come up open (WB3-02).
    #[test]
    fn a_lost_kept_file_with_the_gatekeeper_on_in_its_settings_leaves_the_first_guard() {
        let folder = folder("lost-file");
        kept_with_the_gatekeeper_on(&folder);
        assert!(std::fs::read_to_string(folder.join("settings/gatekeeper.json")).unwrap_or_default().contains("\"on\": true"));
        let mut after = boot_life_on(&folder, Simulated::new());
        let said = apply_kept(&mut after, &kept_jobs(&folder.join("settings")), Duration::ZERO, Stage::BeforeNetwork).lines();
        assert!(said[0].contains("wick's first guard stays, because there is no kept table"), "{said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A wickd that boots with `"without_wicks_firewall": true`.
    fn without_wicks_firewall(folder: &Path, board: Simulated) -> Lifecycle {
        let rules = Rules { without_wicks_firewall: true, ..boot_rules(Mode::Apply) };
        let pending = Pending::in_file(folder.join("state/pending-apply.json"), 4 << 20);
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        Lifecycle::start_at_boot(Box::new(board), folder.join("settings"), Journal::in_memory(), pending, layouts, rules)
            .unwrap_or_else(|why| panic!("{why}"))
    }

    #[test]
    fn only_without_wicks_firewall_and_no_kept_table_take_the_first_guard_down() {
        let folder = folder("without");
        let mut after = without_wicks_firewall(&folder, Simulated::new());
        let said = apply_kept(&mut after, &[], Duration::ZERO, Stage::BeforeNetwork).lines();
        assert!(said[0].contains("so wick's first guard was taken down"), "{said:#?}");
        assert!(after.recent(400).join("\n").contains("nft destroy table inet wick_gatekeeper"));
        let board = board_with_file(GUARD_FILE, "broken\n");
        board.fail_when("nft -f /etc/wick/nftables/wick_gatekeeper.nft");
        let mut broken = without_wicks_firewall(&folder, board);
        let said = apply_kept(&mut broken, &[], Duration::ZERO, Stage::BeforeNetwork).lines();
        assert!(said[0].contains("wick's first guard stays"), "a kept guard that will not load is something wrong: {said:#?}");
        assert!(!broken.recent(400).join("\n").contains("destroy"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn observe_mode_puts_back_the_kept_guard_and_nothing_else() {
        let folder = folder("observe-guard");
        let board = board_with_file(GUARD_FILE, "table inet wick_gatekeeper { }\n");
        let doors = wick_router::registry::find_way("door-forwarding", "nftables").unwrap_or_else(|| panic!("door forwarding's way"));
        assert!(board.run(&doors, &Command::write_file("/etc/wick/nftables/wick_doors.nft", "table inet wick_doors { }\n")).is_ok());
        let mut observing = life_on(&folder, Mode::Observe, board);
        let said = apply_kept(&mut observing, &["road-rules"], Duration::ZERO, Stage::Both).lines();
        assert!(said[0].starts_with("gatekeeper: table put back from /etc/wick/nftables/wick_gatekeeper.nft"), "{said:#?}");
        assert!(said.iter().any(|s| s.starts_with("observe mode: only the guard was put back")), "{said:#?}");
        let journal = observing.recent(400).join("\n");
        assert!(!journal.contains("wick_doors.nft") && !journal.contains("road-rules: put back"), "{journal}");
        let mut empty = life_on(&folder, Mode::Observe, Simulated::new());
        let said = apply_kept(&mut empty, &[], Duration::ZERO, Stage::BeforeNetwork).lines();
        assert!(said[0].contains("wick's first guard stays"), "observe mode never takes the first guard down: {said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// `wickd apply-kept` with a `wickd.json` it cannot use stops before it
    /// runs anything, so whatever the first guard loaded stays (WB3-02:
    /// the first guard's unit reads no file of wick's).
    #[test]
    fn a_wickd_json_with_a_typo_stops_apply_kept_before_anything_runs() {
        let folder = folder("typo");
        std::fs::create_dir_all(folder.join("settings")).unwrap_or_else(|e| panic!("{e}"));
        let config = folder.join("settings/wickd.json");
        std::fs::write(&config, "{ \"mode\": \"aply\" }\n").unwrap_or_else(|e| panic!("{e}"));
        let mut private = std::fs::metadata(&config).map(|m| m.permissions()).unwrap_or_else(|e| panic!("{e}"));
        std::os::unix::fs::PermissionsExt::set_mode(&mut private, 0o600);
        std::fs::set_permissions(&config, private).unwrap_or_else(|e| panic!("{e}"));
        let serve = crate::cli::Serve {
            settings: Some(folder.join("settings")),
            listen: Vec::new(),
            machine: crate::cli::MachineKind::Simulated,
            mode: None,
            helper: None,
            dev: false,
        };
        let refused = crate::apply_kept_once(serve, Stage::BeforeNetwork);
        assert!(refused.as_ref().is_err_and(|e| e.contains("wickd.json")), "{refused:?}");
        assert!(!folder.join("settings/state").exists(), "nothing was started, so nothing ran");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn after_the_network_the_rest_is_planned_again_from_kept_settings_and_tables_are_left_alone() {
        let folder = folder("after-network");
        let mut before = life(&folder, Mode::Apply);
        let plan = before.propose("gatekeeper", &typed(&[("on", "on")]), Actor::Owner, Duration::from_secs(1)).unwrap_or_default();
        assert!(matches!(before.apply(&plan, Actor::Owner, Duration::from_secs(2)), Ok(Outcome::Applied { .. })));
        assert!(before.keep(Actor::Owner, Duration::from_secs(3)).is_ok());
        drop(before);
        let kept = kept_jobs(&folder.join("settings"));
        assert!(kept.contains(&"gatekeeper") && kept.contains(&"road-rules"), "{kept:?}");
        let mut after = life(&folder, Mode::Apply);
        let said = apply_kept(&mut after, &kept, Duration::from_secs(10), Stage::AfterNetwork).lines();
        assert!(!said.iter().any(|s| s.starts_with("gatekeeper")), "the tables went up before the network: {said:#?}");
        assert!(said.iter().any(|s| s.starts_with("road-rules: already as kept")), "what the machine still has is left alone: {said:#?}");
        assert!(!said.iter().any(|s| s.contains("not put back") || s.contains("undone")), "{said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_job_with_no_kept_settings_is_skipped_and_observe_mode_puts_back_nothing() {
        let folder = folder("skip");
        let kept = kept_jobs(&folder.join("settings"));
        assert!(kept.is_empty(), "a first start has kept nothing yet");
        let mut observing = life(&folder, Mode::Observe);
        let said = apply_kept(&mut observing, &["road-rules"], Duration::ZERO, Stage::AfterNetwork).lines();
        assert_eq!(said.len(), 1, "observe mode puts back only the guard: {said:#?}");
        let mut first = life(&folder, Mode::Apply);
        let said = apply_kept(&mut first, &kept, Duration::ZERO, Stage::AfterNetwork).lines();
        assert!(said.iter().all(|s| s.contains("no kept settings, so nothing to put back")), "{said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The simulated board, with the kernel modules traffic shaping asks
    /// `modinfo` about (synthetic: the board's recordings have no modinfo).
    struct WithQueues(Simulated);

    impl Machine for WithQueues {
        fn name(&self) -> &'static str {
            self.0.name()
        }
        fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
            match look {
                Look::Command { program, args } if program == "modinfo" => {
                    Answer::Text(format!("/lib/modules/6.8.0/kernel/net/sched/{}.ko.zst\n", args.last().cloned().unwrap_or_default()))
                }
                _ => self.0.look(asking, look),
            }
        }
        fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
            self.0.run(asking, command)
        }
        fn has(&self, thing: &wick_core::Thing) -> bool {
            self.0.has(thing)
        }
    }

    #[test]
    fn while_wickd_runs_a_watched_jobs_lost_work_is_put_back_and_nothing_else_is_touched() {
        let folder = folder("watched");
        let rules = Rules {
            mode: Mode::Apply,
            keep_window: Duration::from_secs(90),
            plan_lifetime: Duration::from_secs(900),
            most_plans: 8,
            look_cache: Duration::ZERO,
            agent_autonomy: Autonomy::Low,
            agent_pause: Duration::from_secs(300),
            without_wicks_firewall: true,
            answers_kept_most: crate::lifecycle::ANSWERS_KEPT_MOST,
            survey_kept: crate::lifecycle::SURVEY_KEPT,
        };
        let pending = Pending::in_file(folder.join("state/pending-apply.json"), 4 << 20);
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let machine = Box::new(WithQueues(Simulated::new()));
        let started = Lifecycle::start(machine, folder.join("settings"), Journal::in_memory(), pending, layouts, rules);
        let mut life = started.unwrap_or_else(|why| panic!("{why}"));
        while life.adopt_one() {}
        let typed = typed(&[("upload_kbit", "9000"), ("download_kbit", "45000")]);
        let plan = life.propose("traffic-shaping", &typed, Actor::Owner, Duration::from_secs(1)).unwrap_or_default();
        let applied = life.apply(&plan, Actor::Owner, Duration::from_secs(2));
        assert!(
            matches!(applied, Ok(Outcome::Applied { .. })),
            "{applied:?} {:?}",
            life.plan(&plan).map(|p| p.proposal.problems().to_vec())
        );
        assert!(put_back_watched(&mut life, Duration::from_secs(3)).is_empty(), "never while a change waits for Keep");
        assert!(life.keep(Actor::Owner, Duration::from_secs(4)).is_ok());
        // The simulated board answers with the queue it had before (as a
        // board whose ppp0 was made again would): the kept queue is gone.
        let said = put_back_watched(&mut life, Duration::from_secs(70));
        assert_eq!(said.len(), 1, "{said:#?}");
        assert!(said[0].starts_with("traffic-shaping: put back as kept"), "{said:#?}");
        assert!(life.recent(20).join("\n").contains("put back while running: traffic-shaping"));
        let mut observing = life_on(&folder, Mode::Observe, Simulated::new());
        assert!(put_back_watched(&mut observing, Duration::from_secs(10)).is_empty(), "observe mode puts back nothing");
        let watched: Vec<&str> =
            to_put_back().iter().filter(|j| matches!(j.at_restart, AtRestart::PlannedAgain { watched: true, .. })).map(|j| j.id).collect();
        assert_eq!(watched, ["traffic-shaping"], "only what a reconnect loses is watched");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The settings every job keeps after the owner turned the gatekeeper
    /// on and kept it (written by a wickd that served).
    fn kept_with_the_gatekeeper_on(folder: &Path) {
        let mut before = life(folder, Mode::Apply);
        let plan = before.propose("gatekeeper", &typed(&[("on", "on")]), Actor::Owner, Duration::from_secs(1)).unwrap_or_default();
        assert!(matches!(before.apply(&plan, Actor::Owner, Duration::from_secs(2)), Ok(Outcome::Applied { .. })));
        assert!(before.keep(Actor::Owner, Duration::from_secs(3)).is_ok());
    }

    #[test]
    fn a_settings_file_that_cannot_be_used_leaves_only_that_job_out_at_boot() {
        let folder = folder("unreadable-one");
        kept_with_the_gatekeeper_on(&folder);
        std::fs::write(folder.join("settings/road-rules.json"), "{ not json").unwrap_or_else(|e| panic!("{e}"));
        let kept = kept_jobs(&folder.join("settings"));
        let mut after = boot_life_on(&folder, Simulated::new());
        assert_eq!(after.left_out().iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["road-rules"]);
        let back = apply_kept(&mut after, &kept, Duration::from_secs(10), Stage::AfterNetwork);
        let came = |id: &str| back.jobs.iter().find(|j| j.job == id).map(|j| j.came);
        assert_eq!((came("road-rules"), came("road-map")), (Some(Came::LeftOut), Some(Came::Back)), "a value per job (RQ-M5)");
        assert_eq!(back.not_back(), 1, "what `wickd apply-kept` counts, from the values");
        let said = back.lines();
        assert!(said.iter().any(|s| s.starts_with("road-rules: not put back: its settings file could not be used")), "{said:#?}");
        assert!(said.iter().any(|s| s.starts_with("road-map: already as kept")), "the others still go: {said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(
            journal.contains("apply-kept: road-rules: its settings file could not be used") && journal.contains("left out"),
            "{journal}"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_unusable_gatekeeper_settings_file_leaves_the_first_guard() {
        let folder = folder("unreadable-guard");
        kept_with_the_gatekeeper_on(&folder);
        std::fs::write(folder.join("settings/gatekeeper.json"), "{ not json").unwrap_or_else(|e| panic!("{e}"));
        let mut after = boot_life_on(&folder, board_with_file(GUARD_FILE, "table inet wick_gatekeeper { }\n"));
        let said = apply_kept(&mut after, &[], Duration::ZERO, Stage::BeforeNetwork).lines();
        assert!(said[0].contains("wick's first guard stays, because its settings file could not be used"), "{said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(journal.contains(FIRST_GUARD_LOAD), "{journal}");
        assert!(!journal.contains("nft -f /etc/wick/nftables/wick_gatekeeper.nft"), "what wick cannot read is not trusted: {journal}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn at_boot_nothing_is_adopted_or_written() {
        let folder = folder("boot-adopts-nothing");
        let first = boot_life_on(&folder, Simulated::new());
        assert!(first.left_out().is_empty());
        let written = std::fs::read_dir(folder.join("settings")).map(|entries| entries.count()).unwrap_or(0);
        assert_eq!(written, 0, "before the network the machine is not as it will be: nothing is adopted or saved");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A restore leaves each job's settings waiting in `restored/` until
    /// that job's own plan is applied and kept (docs/judging WB2-03): boot
    /// must never put them back.
    #[test]
    fn apply_kept_never_reads_the_restored_folder() {
        let folder = folder("restored");
        let waiting = r#"{ "way": "nftables", "settings": { "on": true, "open_doors": "tcp 22 from anywhere" } }"#;
        std::fs::create_dir_all(folder.join("settings/restored")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(folder.join("settings/restored/gatekeeper.json"), waiting).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(folder.join("settings/restored/road-rules.json"), "{}").unwrap_or_else(|e| panic!("{e}"));
        let kept = kept_jobs(&folder.join("settings"));
        assert!(kept.is_empty(), "a file waiting in restored/ is not a kept file: {kept:?}");
        let board = Simulated::new();
        let backup = wick_router::jobs::backup::plain::WAY;
        assert!(board.run(&backup, &Command::write_file("/etc/wick/restored/gatekeeper.json", waiting)).is_ok());
        let mut after = boot_life_on(&folder, board);
        let said = apply_kept(&mut after, &kept, Duration::ZERO, Stage::Both).lines();
        assert!(said[0].contains("wick's first guard stays, because there is no kept table"), "{said:#?}");
        assert!(said.iter().any(|s| s.starts_with("road-rules: no kept settings")), "{said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(!journal.contains("restored") && !journal.contains("open_doors"), "{journal}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_stage_comes_from_the_command_line_and_by_hand_both_run_firewall_first() {
        assert_eq!(Stage::from_word("before-network"), Some(Stage::BeforeNetwork));
        assert_eq!(Stage::from_word("after-network"), Some(Stage::AfterNetwork));
        assert_eq!(Stage::from_word("both"), None, "by hand, leave --stage out");
        let order: Vec<&str> = to_put_back().iter().map(|j| j.id).collect();
        assert_eq!(order[0], "gatekeeper", "the guard goes up before any other table: {order:?}");
        let last_table = to_put_back().iter().rposition(|j| matches!(j.at_restart, AtRestart::FirewallTable { .. }));
        let first_road = to_put_back().iter().position(|j| matches!(j.at_restart, AtRestart::PlannedAgain { .. }));
        assert!(last_table < first_road, "every table before any road: {order:?}");
    }

    /// The words after `key=` on every line of a unit file for that key.
    fn unit_words<'a>(unit: &'a str, key: &str) -> Vec<&'a str> {
        let prefix = format!("{key}=");
        unit.lines().filter_map(|l| l.strip_prefix(prefix.as_str())).flat_map(str::split_whitespace).collect()
    }

    /// One coherent boot (docs/judging WB2-01, WB2-04): the root helper,
    /// then the firewall from its kept files, both before the network;
    /// then the rest once the network is up; then wickd. Every part but
    /// the helper runs as the user `wick` and asks the helper for root's
    /// work, each in a sandbox.
    #[test]
    fn the_units_start_the_helper_then_the_firewall_before_the_network_then_the_rest_then_wickd() {
        let helper = include_str!("../systemd/wick-helper.service");
        let firewall = include_str!("../systemd/wick-apply-kept.service");
        let rest = include_str!("../systemd/wick-apply-kept-network.service");
        let wickd = include_str!("../systemd/wickd.service");
        assert_eq!(unit_words(helper, "DefaultDependencies"), ["no"], "the helper must answer before the network");
        assert_eq!(unit_words(helper, "Type"), ["notify"], "ready only once its socket listens");
        for later in ["network-pre.target", "wick-apply-kept.service", "wick-apply-kept-network.service", "wickd.service"] {
            assert!(unit_words(helper, "Before").contains(&later), "the helper starts before {later}");
        }
        assert_eq!(unit_words(firewall, "DefaultDependencies"), ["no"]);
        assert!(unit_words(firewall, "Before").contains(&"network-pre.target"));
        assert!(unit_words(firewall, "Wants").contains(&"network-pre.target"), "so the network waits for it");
        assert!(unit_words(firewall, "ExecStart").windows(2).any(|w| w == ["--stage", "before-network"]));
        for after in ["wick-apply-kept.service", "network-online.target"] {
            assert!(unit_words(rest, "After").contains(&after), "the rest waits for {after}");
        }
        assert!(unit_words(rest, "Before").contains(&"wickd.service"));
        assert!(unit_words(rest, "ExecStart").windows(2).any(|w| w == ["--stage", "after-network"]));
        for after in ["wick-apply-kept.service", "wick-apply-kept-network.service"] {
            assert!(unit_words(wickd, "After").contains(&after), "wickd serves after {after}");
        }
        for (name, unit) in [("wick-apply-kept", firewall), ("wick-apply-kept-network", rest), ("wickd", wickd)] {
            assert_eq!(unit_words(unit, "User"), ["wick"], "{name} runs as wick, so the settings it saves are wickd's to read");
            assert!(unit_words(unit, "Requires").contains(&"wick-helper.service"), "{name}");
            assert!(unit_words(unit, "After").contains(&"wick-helper.service"), "{name}");
            assert!(unit_words(unit, "ExecStart").windows(2).any(|w| w == ["--helper", "/run/wick/helper.sock"]), "{name}");
            for line in
                ["CapabilityBoundingSet=", "PrivateDevices=yes", "MemoryDenyWriteExecute=yes", "SystemCallFilter=~@privileged @resources"]
            {
                assert!(unit.lines().any(|l| l == line), "{name} lacks {line}");
            }
        }
        for (name, unit) in [("wick-helper", helper), ("wick-apply-kept", firewall), ("wick-apply-kept-network", rest), ("wickd", wickd)] {
            for line in [
                "NoNewPrivileges=yes",
                "ProtectSystem=strict",
                "ProtectHome=yes",
                "PrivateTmp=yes",
                "ProtectKernelModules=yes",
                "ProtectControlGroups=yes",
                "LockPersonality=yes",
                "RestrictRealtime=yes",
                "RestrictSUIDSGID=yes",
                "RestrictNamespaces=yes",
                "SystemCallArchitectures=native",
            ] {
                assert!(unit.lines().any(|l| l == line), "{name} lacks {line}");
            }
            assert!(!unit.contains("WICK_BOOT_STAGE"), "{name}: the stage is a command-line argument now");
        }
    }

    /// The first guard (WB3-01, WB3-02): root loads two fixed files before
    /// the network with nothing of wick's (no helper, no wickd.json, no
    /// settings): the smaller fallback guard, then the first guard over it,
    /// so a first guard that will not load leaves the fallback. The kept
    /// rules load over either, never the other way round.
    #[test]
    fn the_first_guard_loads_before_the_network_over_its_fallback_without_anything_of_wicks() {
        let first = include_str!("../systemd/wick-first-guard.service");
        let firewall = include_str!("../systemd/wick-apply-kept.service");
        let helper = include_str!("../systemd/wick-helper.service");
        assert_eq!(unit_words(first, "DefaultDependencies"), ["no"]);
        let starts: Vec<&str> = first.lines().filter_map(|l| l.strip_prefix("ExecStart=")).collect();
        assert_eq!(
            starts,
            ["-/usr/sbin/nft -f /usr/lib/wick/first-guard-fallback.nft", "-/usr/sbin/nft -f /usr/lib/wick/first-guard.nft"],
            "the fallback first, then the first guard over it; a failure of either still runs the next line"
        );
        assert_eq!(
            unit_words(first, "ExecStartPost"),
            ["/usr/sbin/nft", "list", "table", "inet", "wick_gatekeeper"],
            "no table at all shows as failed"
        );
        assert_eq!(unit_words(first, "RemainAfterExit"), ["yes"], "a later NetworkManager start must not load it over the kept rules");
        for later in ["network-pre.target", "wick-apply-kept.service"] {
            assert!(unit_words(first, "Before").contains(&later), "the first guard goes up before {later}");
        }
        assert!(unit_words(first, "Wants").contains(&"network-pre.target"));
        for nothing_of_wicks in ["Requires", "After", "User", "ConditionPathExists", "BindsTo"] {
            assert!(!unit_words(first, nothing_of_wicks).iter().any(|w| w.contains("wick")), "{nothing_of_wicks}");
        }
        assert_eq!(unit_words(first, "CapabilityBoundingSet"), ["CAP_NET_ADMIN"]);
        assert!(unit_words(firewall, "After").contains(&"wick-first-guard.service"), "the kept rules replace the first guard");
        assert!(!unit_words(helper, "ExecStart").contains(&"--settings"), "the helper reads no file of wick's to start");
        assert_eq!(
            include_str!("../systemd/first-guard.nft"),
            wick_router::jobs::gatekeeper::nftables::FIRST_GUARD,
            "server/systemd/first-guard.nft is the gatekeeper's FIRST_GUARD"
        );
        assert_eq!(
            include_str!("../systemd/first-guard-fallback.nft"),
            wick_router::jobs::gatekeeper::nftables::FALLBACK_GUARD,
            "server/systemd/first-guard-fallback.nft is the gatekeeper's FALLBACK_GUARD"
        );
    }

    /// Lock-out safety (integration of round 3): if the first guard ever
    /// fails on the board, the owner must still reach it over Tailscale.
    /// So NetworkManager, and every unit of wick's, only waits for the
    /// first guard: `After=` and `Wants=`, never a hard need that would
    /// keep the network down.
    #[test]
    fn networkmanager_waits_for_the_first_guard_but_never_needs_it() {
        let networkmanager = include_str!("../systemd/NetworkManager.service.d/wick-first-guard.conf");
        assert_eq!(unit_words(networkmanager, "After"), ["wick-first-guard.service"], "no connection before the guard has had its go");
        assert_eq!(unit_words(networkmanager, "Wants"), ["wick-first-guard.service"]);
        let units = [
            ("NetworkManager drop-in", networkmanager),
            ("wick-first-guard.service", include_str!("../systemd/wick-first-guard.service")),
            ("wick-helper.service", include_str!("../systemd/wick-helper.service")),
            ("wick-apply-kept.service", include_str!("../systemd/wick-apply-kept.service")),
            ("wick-apply-kept-network.service", include_str!("../systemd/wick-apply-kept-network.service")),
            ("wickd.service", include_str!("../systemd/wickd.service")),
        ];
        for (name, unit) in units {
            for hard in ["Requires", "BindsTo", "Requisite", "PartOf", "Upholds"] {
                assert!(!unit_words(unit, hard).contains(&"wick-first-guard.service"), "{name} must never {hard}= the first guard");
            }
        }
    }

    #[test]
    fn every_job_a_restart_wipes_says_so_in_its_own_declaration() {
        let ids: Vec<&str> = to_put_back().iter().map(|j| j.id).collect();
        for expected in ["gatekeeper", "guest-network", "access-rules", "address-sharing", "door-forwarding", "usage"] {
            assert!(ids.contains(&expected), "{expected} keeps a table in the kernel");
        }
        for expected in ["road-map", "road-rules", "load-balancing", "traffic-shaping", "wireless-network"] {
            assert!(ids.contains(&expected), "{expected} is planned again once the network is up");
        }
        for job in to_put_back() {
            if let AtRestart::PlannedAgain { why, .. } = job.at_restart {
                assert!(why.len() > 20, "{} says why its work is lost at a restart", job.id);
            }
        }
    }

    #[test]
    fn the_guard_on_the_machine_is_read_from_the_running_rules() {
        let folder = folder("guard-fact");
        let life = life(&folder, Mode::Observe);
        assert_eq!(guard_on_machine(&life), Ok(false), "the board runs no gatekeeper table");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn requests_are_never_kept_so_boot_cannot_repeat_them() {
        // A restart, a download or an upgrade is a request field marked
        // #[serde(skip)]: a kept settings file can never hold one.
        let system = wick_router::jobs::system::Settings { reboot: true, ..Default::default() };
        assert!(!serde_json::to_string(&system).unwrap_or_default().contains("reboot"));
        let ids: Vec<&str> = to_put_back().iter().map(|j| j.id).collect();
        assert!(!ids.iter().any(|id| ["system", "software", "backup"].contains(id)));
    }

    /// Round-4 S-2: the blocklist's exemption table is a firewall table the
    /// kernel forgets; boot loads it again from its kept file, and nothing
    /// else of the blocklist (its requests are never stored).
    #[test]
    fn the_blocklists_exemptions_are_loaded_again_at_boot() {
        let blocklist = to_put_back().into_iter().find(|j| j.id == "blocklist").map(|j| j.at_restart);
        assert_eq!(blocklist, Some(AtRestart::FirewallTable { table_file: "/etc/wick/nftables/wick_blocklist.nft" }));
        let settings = wick_router::jobs::blocklist::Settings { fetch_now: true, use_downloaded: true, ..Default::default() };
        let kept = serde_json::to_string(&settings).unwrap_or_default();
        assert!(!kept.contains("fetch_now") && !kept.contains("use_downloaded"), "{kept}");
    }

    /// The server keeps no list of job ids of its own (round-2 judging
    /// CD-01, round-3 CD3-11): whether a job's work survives a restart,
    /// which card of wickd's facts its page shows and what wickd does after
    /// its plan is kept are all in the job's declaration (`About::wickd`).
    /// Every server file is read (not three, as before), outside its tests;
    /// a page link (`Action::open("...")`) is navigation, not a fact about
    /// the job. What still names a job is listed below, each with why, so
    /// the list can only shrink: a new mention fails here.
    #[test]
    fn the_server_keeps_no_list_of_job_ids_of_its_own() {
        // (file, what it names, how often, why it may)
        let known: &[(&str, &str, usize, &str)] = &[
            ("account.rs", "\"admin-access\"", 2, "the account forms are shown inside the Admin access page (page ids)"),
            ("listen.rs", "\"admin-access\"", 2, "wickd's own reads (the listen check) run as admin access's ways"),
            ("reset.rs", "\"usage\"", 1, "a state folder's name (/var/lib/wick/usage), not the job"),
            ("reset.rs", "\"schedules\"", 1, "a state folder's name (/var/lib/wick/schedules), not the job"),
            ("reset.rs", "\"hosting\"", 1, "a settings folder's name (/etc/wick/hosting), not the job"),
            ("backups.rs", "\"backup\"", 2, "the upload form's field name, not the job"),
        ];
        let ids: Vec<&str> = wick_router::registry::built().iter().map(|c| c.about().id).collect();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files: Vec<_> = std::fs::read_dir(&folder).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        files.sort();
        assert!(files.len() > 20, "every server file is read: {files:?}");
        // Which job modules a server file reaches into is the structure
        // test's rule 8 (`structure.rs`, KNOWN), which reads every file
        // whole; this test keeps the job ids (K-52).
        for path in files.iter().filter(|p| p.extension().is_some_and(|e| e == "rs")) {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // A file that is all test code (`#[cfg(test)] mod structure;`).
            let only_tests = |main: &str| main.contains(&format!("#[cfg(test)]\nmod {};", name.trim_end_matches(".rs")));
            if name == "handler_tests.rs" || only_tests(&std::fs::read_to_string(folder.join("main.rs")).unwrap_or_default()) {
                continue;
            }
            let text = std::fs::read_to_string(path).unwrap_or_default();
            // The code before the file's tests: `main.rs` has a
            // `#[cfg(test)]` module line near its top, so stopping at the
            // first `#[cfg(test)]` would read none of it (K-52).
            let code = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
            for id in &ids {
                let quoted = format!("\"{id}\"");
                let links = code.matches(&format!("Action::open({quoted})")).count();
                let allowed = known.iter().filter(|(f, q, _, _)| *f == name && *q == quoted).map(|(_, _, n, _)| *n).sum::<usize>();
                let found = code.matches(&quoted).count() - links;
                assert_eq!(found, allowed, "{name} names the job {id}: put the fact in its About::wickd instead, or say why here");
            }
        }
    }
}
