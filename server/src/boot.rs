//! Putting back, at boot, what the owner kept: `wickd apply-kept`.
//!
//! In plain words: some of what the router was told lives only inside the
//! running kernel: the firewall's tables, the queues that keep the line
//! smooth, the road rules, a road shared over two uplinks. A restart wipes
//! them, while what the owner kept is still on disk. So at boot wickd puts
//! them back, in two stages, each run by its own systemd unit (in
//! `server/systemd/`):
//!
//! 1. **Before the network comes up** (`wick-apply-kept.service`,
//!    `Before=network-pre.target`): the firewall. The router's guard (the
//!    gatekeeper) goes first, then every other firewall table, each loaded
//!    from the very file the owner kept (`/etc/wick/nftables/<table>.nft`),
//!    so the router is guarded before any connection is up and the tables
//!    are exactly as kept (a door forwarding's "router's own doors" list
//!    included, worked out when wickd was listening). If the guard's kept
//!    file is there but will not load, a fail-closed table is loaded in its
//!    place (only loopback, the home bridge and Tailscale get in), and the
//!    journal says why: the router never comes up open
//!    (docs/standard.md B-02). One table that will not load does not stop
//!    the others.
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
//! file names no job (round-2 judging, CD-01). Each unit says its stage in
//! the environment variable [`STAGE_VARIABLE`]; run by hand, without it,
//! both stages run, firewall first.
//!
//! The rules, so this can never do more than put back what was kept:
//!
//! - only in apply mode (observe mode says so and does nothing);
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
//! Expert terms: fail-closed boot ordering (`Before=network-pre.target`,
//! `Wants=network-pre.target`), atomic per-table loads (`nft -f`), and
//! idempotent reconciliation of kept configuration with the running state.

use std::path::Path;
use std::time::Duration;

use wick_core::{Answer, AtRestart, Command, Look, WayAbout};
use wick_router::firewall;
use wick_router::programs::nft;

use crate::config::Mode;
use crate::lifecycle::{Actor, Lifecycle, Outcome};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The environment variable a unit file sets to choose the stage:
/// `before-network` or `after-network`. Unset: both, firewall first.
pub const STAGE_VARIABLE: &str = "WICK_BOOT_STAGE";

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
    /// The stage a unit file asked for (`before-network`,
    /// `after-network`), or both when it asked for none.
    pub fn from_word(word: Option<&str>) -> Stage {
        match word {
            Some("before-network") => Stage::BeforeNetwork,
            Some("after-network") => Stage::AfterNetwork,
            _ => Stage::Both,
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

/// Put back what was kept, for the stage the unit file asked for
/// ([`STAGE_VARIABLE`]). Returns one sentence per job, also written to the
/// journal; `Err` only when nothing may run at all.
pub fn apply_kept(life: &mut Lifecycle, kept: &[&str], now: Duration) -> Result<Vec<String>, String> {
    let stage = Stage::from_word(std::env::var(STAGE_VARIABLE).ok().as_deref());
    apply_kept_at(life, kept, now, stage)
}

/// Put back what was kept, for one stage.
pub fn apply_kept_at(life: &mut Lifecycle, kept: &[&str], now: Duration, stage: Stage) -> Result<Vec<String>, String> {
    if life.mode() == Mode::Observe {
        let says = "apply-kept: observe mode, so nothing was put back (wickd.json \"mode\": \"apply\" turns it on)";
        life.note(says);
        return Err(says.into());
    }
    let blocked = life.blocked().map(str::to_string);
    let mut said = Vec::new();
    for job in to_put_back() {
        let says = match job.at_restart {
            AtRestart::Guard { table_file, fail_closed_file, fail_closed } if stage.tables() => {
                put_back_guard(life, job.id, table_file, fail_closed_file, fail_closed)
            }
            AtRestart::FirewallTable { table_file } if stage.tables() => match &blocked {
                Some(why) => format!("{}: not put back: {why}", job.id),
                None => put_back_table(life, job.id, table_file),
            },
            AtRestart::PlannedAgain { why } if stage.the_rest() => {
                let says = match &blocked {
                    Some(blocked) => format!("{}: not put back: {blocked}", job.id),
                    None if kept.contains(&job.id) => put_back(life, job.id, now),
                    None => format!("{}: no kept settings, so nothing to put back", job.id),
                };
                format!("{says} ({why})")
            }
            _ => continue,
        };
        life.note(&format!("apply-kept: {says}"));
        said.push(says);
    }
    if stage.tables() {
        let guard = match guard_on_machine(life) {
            Ok(true) => "the running rules show wick's guard turning away what no rule lets in".to_string(),
            Ok(false) => "the running rules show no guard of wick's: the router has no firewall of wick's own now".to_string(),
            Err(why) => format!("whether wick's guard runs is unknown: {why}"),
        };
        life.note(&format!("apply-kept: {guard}"));
    }
    Ok(said)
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
fn put_back_table(life: &mut Lifecycle, id: &str, table_file: &str) -> String {
    let Some(way) = table_way(life, id, table_file) else {
        return format!("{id}: its way in use keeps no table of its own, so nothing to put back");
    };
    match life.machine().look(&way, &Look::file(table_file)) {
        Answer::NoSuchFile => format!("{id}: no kept table, so nothing to put back"),
        Answer::Failed(why) => format!("{id}: not put back: {table_file} could not be read ({why})"),
        Answer::Text(_) => match run(life, &way, &load(table_file)) {
            Ok(_) => format!("{id}: table put back from {table_file}"),
            Err(why) => format!("{id}: not put back: {table_file} would not load ({why})"),
        },
    }
}

/// The router's guard: its kept file, or the fail-closed table when the
/// kept file is there but cannot be read or will not load.
fn put_back_guard(life: &mut Lifecycle, id: &str, table_file: &str, fail_closed_file: &str, fail_closed: &str) -> String {
    let Some(way) = table_way(life, id, table_file) else {
        return format!("{id}: its way in use keeps no table of its own, so wick has no firewall of its own at this boot");
    };
    let why = match life.machine().look(&way, &Look::file(table_file)) {
        Answer::NoSuchFile => {
            return format!("{id}: no kept table (it was never turned on), so wick has no firewall of its own at this boot")
        }
        Answer::Failed(why) => format!("{table_file} could not be read ({why})"),
        Answer::Text(_) => match run(life, &way, &load(table_file)) {
            Ok(_) => return format!("{id}: table put back from {table_file}, before the network"),
            Err(why) => format!("{table_file} would not load ({why})"),
        },
    };
    let fallback =
        run(life, &way, &Command::write_file(fail_closed_file, fail_closed)).and_then(|_| run(life, &way, &load(fail_closed_file)));
    match fallback {
        Ok(_) => format!(
            "{id}: the fail-closed table was loaded instead, because {why}; only loopback, the home bridge and Tailscale reach the router until the owner fixes the gatekeeper and applies it"
        ),
        Err(failed) => format!("{id}: not put back: {why}, and the fail-closed table would not load either ({failed})"),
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
fn put_back(life: &mut Lifecycle, id: &str, now: Duration) -> String {
    let plan = match life.propose(id, &[], Actor::Boot, now) {
        Ok(plan) => plan,
        Err(why) => return format!("{id}: could not be planned: {why}"),
    };
    let Some(planned) = life.plan(&plan) else { return format!("{id}: the plan disappeared") };
    if !planned.proposal.is_ready() {
        let problems: Vec<String> = planned.proposal.problems().iter().map(|p| p.says.clone()).collect();
        return format!("{id}: not put back, its plan has problems: {}", problems.join(" "));
    }
    if planned.proposal.plan().is_empty() {
        return format!("{id}: already as kept");
    }
    let steps = planned.proposal.plan().steps.len();
    match life.apply(&plan, Actor::Boot, now) {
        Ok(Outcome::Applied { .. }) => match life.keep(Actor::Boot, now) {
            Ok(_) => format!("{id}: put back as kept ({steps} step(s))"),
            Err(why) => format!("{id}: applied, but could not be kept, so it was undone: {why}"),
        },
        Ok(other) => format!("{id}: not put back ({other:?})"),
        Err(why) => format!("{id}: not put back: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Autonomy;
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
        let rules = Rules {
            mode,
            keep_window: Duration::from_secs(90),
            plan_lifetime: Duration::from_secs(900),
            most_plans: 8,
            look_cache: Duration::ZERO,
            agent_autonomy: Autonomy::Low,
            agent_pause: Duration::from_secs(300),
        };
        let pending = Pending::in_file(folder.join("state/pending-apply.json"), 4 << 20);
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let started = Lifecycle::start(Box::new(board), folder.join("settings"), Journal::in_memory(), pending, layouts, rules);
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
        let said = apply_kept_at(&mut after, &[], Duration::ZERO, Stage::BeforeNetwork).unwrap_or_default();
        assert!(said[0].starts_with("gatekeeper: table put back from /etc/wick/nftables/wick_gatekeeper.nft"), "{said:#?}");
        assert!(said.iter().any(|s| s == "door-forwarding: no kept table, so nothing to put back"), "{said:#?}");
        assert!(!said.iter().any(|s| s.starts_with("road-rules")), "roads wait for the network: {said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(journal.contains("nft -f /etc/wick/nftables/wick_gatekeeper.nft"), "{journal}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_kept_gatekeeper_file_that_will_not_load_is_replaced_by_the_fail_closed_table_and_journaled() {
        let folder = folder("fail-closed");
        let board = board_with_file(GUARD_FILE, "this is not nftables\n");
        board.fail_when("nft -f /etc/wick/nftables/wick_gatekeeper.nft");
        let mut after = life_on(&folder, Mode::Apply, board);
        let said = apply_kept_at(&mut after, &[], Duration::ZERO, Stage::BeforeNetwork).unwrap_or_default();
        assert!(said[0].contains("the fail-closed table was loaded instead") && said[0].contains("would not load"), "{said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(journal.contains("nft -f /etc/wick/nftables/wick_gatekeeper.fail-closed"), "{journal}");
        assert!(journal.contains("apply-kept: gatekeeper: the fail-closed table was loaded instead"), "{journal}");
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
        let said = apply_kept_at(&mut after, &[], Duration::ZERO, Stage::BeforeNetwork).unwrap_or_default();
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
        let said = apply_kept_at(&mut after, &["road-rules"], Duration::ZERO, Stage::Both).unwrap_or_default();
        assert!(said[0].starts_with("gatekeeper: table put back"), "a firewall is better than none: {said:#?}");
        assert!(said.iter().filter(|s| !s.starts_with("gatekeeper")).all(|s| s.contains("not put back")), "{said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_gatekeeper_never_turned_on_is_said_plainly_and_nothing_is_loaded() {
        let folder = folder("never-on");
        let mut first = life(&folder, Mode::Apply);
        let said = apply_kept_at(&mut first, &[], Duration::ZERO, Stage::BeforeNetwork).unwrap_or_default();
        assert!(said[0].contains("wick has no firewall of its own at this boot"), "{said:#?}");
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
        let said = apply_kept_at(&mut after, &kept, Duration::from_secs(10), Stage::AfterNetwork).unwrap_or_default();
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
        assert!(apply_kept_at(&mut observing, &["gatekeeper"], Duration::ZERO, Stage::Both).is_err_and(|e| e.contains("observe mode")));
        let mut first = life(&folder, Mode::Apply);
        let said = apply_kept_at(&mut first, &kept, Duration::ZERO, Stage::AfterNetwork).unwrap_or_default();
        assert!(said.iter().all(|s| s.contains("no kept settings, so nothing to put back")), "{said:#?}");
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
        let mut after = life_on(&folder, Mode::Apply, board);
        let said = apply_kept_at(&mut after, &kept, Duration::ZERO, Stage::Both).unwrap_or_default();
        assert!(said[0].contains("no kept table (it was never turned on)"), "{said:#?}");
        assert!(said.iter().any(|s| s.starts_with("road-rules: no kept settings")), "{said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(!journal.contains("restored") && !journal.contains("open_doors"), "{journal}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_stage_comes_from_the_unit_file_and_by_hand_both_run_firewall_first() {
        assert_eq!(Stage::from_word(Some("before-network")), Stage::BeforeNetwork);
        assert_eq!(Stage::from_word(Some("after-network")), Stage::AfterNetwork);
        assert_eq!(Stage::from_word(None), Stage::Both);
        let order: Vec<&str> = to_put_back().iter().map(|j| j.id).collect();
        assert_eq!(order[0], "gatekeeper", "the guard goes up before any other table: {order:?}");
        let last_table = to_put_back().iter().rposition(|j| matches!(j.at_restart, AtRestart::FirewallTable { .. }));
        let first_road = to_put_back().iter().position(|j| matches!(j.at_restart, AtRestart::PlannedAgain { .. }));
        assert!(last_table < first_road, "every table before any road: {order:?}");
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
            if let AtRestart::PlannedAgain { why } = job.at_restart {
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
        assert!(!ids.iter().any(|id| ["system", "software", "backup", "blocklist"].contains(id)));
    }

    /// The server keeps no list of job ids of its own (round-2 judging,
    /// CD-01): whether a job's work survives a restart, which card of
    /// wickd's facts its page shows and what wickd does after its plan is
    /// kept are all in the job's declaration (`About::wickd`). This fails
    /// if a job's id comes back as a string in the code of the three files
    /// that used to keep such lists (a page link, `Action::open("...")`, is
    /// navigation, not a fact about the job, and is allowed).
    #[test]
    fn the_server_keeps_no_list_of_job_ids_of_its_own() {
        let files =
            [("boot.rs", include_str!("boot.rs")), ("lifecycle.rs", include_str!("lifecycle.rs")), ("pages.rs", include_str!("pages.rs"))];
        let ids: Vec<&str> = wick_router::registry::built().iter().map(|c| c.about().id).collect();
        for (name, text) in files {
            let code = text.split("#[cfg(test)]").next().unwrap_or_default();
            for id in &ids {
                let quoted = format!("\"{id}\"");
                let links = code.matches(&format!("Action::open({quoted})")).count();
                assert_eq!(code.matches(&quoted).count(), links, "{name} names the job {id}: put the fact in its About::wickd instead");
            }
        }
    }
}
