//! `wickd uninstall`: take wick off this machine again in one step (F-87).
//!
//! In plain words: install, backwards. `wickd uninstall` alone shows the
//! steps and changes nothing; `--apply`, as root, takes them: wickd and its
//! helper stop and no longer start at boot, the first guard no longer
//! starts at boot (never stopped: stopping it unloads nothing), and the
//! units, NetworkManager's drop-in, the guard's files and the program go.
//!
//! What it keeps, and says so: wick's settings (`/etc/wick`: the password's
//! hash, the tokens, the kept tables), its state (`/var/lib/wick`: the
//! journal and its key, the backups), the public name's curl files
//! (`/etc/wick-hosting`) and root's own record (`/var/lib/wick-helper`),
//! unless the owner adds `--erase` and then types the word `erase`; the
//! user and group `wick` (files may still name them); a `.wick-old` copy
//! install kept (it may be the owner's own edit); and everything other
//! programs keep. What runs in the kernel now (wick's tables, roads,
//! queues) stays until the next boot, and nothing of wick's loads it again.
//!
//! Expert terms: idempotent uninstaller (plan, then apply), the reverse of
//! a convergent install.

use std::path::Path;

use super::{
    command, run, show, told, Action, Facts, Plan, RealHands, Step, Todo, BINARY, CURL_FOLDER, DROP_IN, GUARD_FILES, GUARD_FOLDER,
    GUARD_UNIT, OWN_FOLDERS, SYSTEMCTL, UNITS,
};

/// root's own record of what root did (wick-helper.service's `--state`).
const ROOTS_RECORD: &str = "/var/lib/wick-helper";
/// The word the owner types before `--erase` removes anything (`wickd
/// reset`'s word).
pub const SAY_YES: &str = crate::reset::SAY_YES;
const RMDIR: &str = "/usr/bin/rmdir";
const RM: &str = "/usr/bin/rm";

/// What the owner asked for: `--apply` takes the steps; `--erase` removes
/// wick's stores and root's record too, after the typed word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Uninstall {
    pub erase: bool,
}

/// The folders `--erase` removes, whole: everything wick kept, and root's
/// record of what root did for it.
fn erased() -> [&'static str; 4] {
    [OWN_FOLDERS[0], OWN_FOLDERS[1], CURL_FOLDER, ROOTS_RECORD]
}

/// The steps that take wick off this machine, install's order backwards.
/// `present`: whether a path exists (the program and the folders install's
/// facts do not cover).
pub fn plan(facts: &Facts, wish: Uninstall, present: &dyn Fn(&str) -> bool) -> Plan {
    let mut plan = Plan::default();
    let programs: Vec<&str> = UNITS.iter().rev().map(|u| u.source).filter(|u| *u != GUARD_UNIT).collect();
    let running: Vec<&str> = programs.into_iter().filter(|u| facts.enabled.contains(*u) || facts.active.contains(*u)).collect();
    plan.steps.push(systemctl("wickd, its helper and the boot stages stop and no longer start at boot", &["disable", "--now"], &running));
    let guard: Vec<&str> = [GUARD_UNIT].into_iter().filter(|u| facts.enabled.contains(*u)).collect();
    plan.steps.push(systemctl(
        "the first guard no longer starts at boot (never stopped: stopping it unloads nothing)",
        &["disable"],
        &guard,
    ));
    let shipped = [&DROP_IN].into_iter().chain(UNITS.iter()).chain(GUARD_FILES.iter());
    for file in shipped {
        let todo =
            if facts.found.contains_key(file.path) { Todo::Do(vec![Action::Remove { path: file.path.into() }]) } else { Todo::Already };
        plan.steps.push(Step { says: format!("{} is gone", file.path), todo });
    }
    let reload = plan.steps.iter().any(|s| matches!(s.todo, Todo::Do(_)));
    let says = "systemd reads the units again".to_string();
    plan.steps.push(Step { says, todo: if reload { Todo::Do(vec![command(SYSTEMCTL, &["daemon-reload"])]) } else { Todo::Already } });
    let folder = facts.found.contains_key(GUARD_FOLDER);
    let empty_folder = command(RMDIR, &["--ignore-fail-on-non-empty", GUARD_FOLDER]);
    plan.steps.push(Step { says: format!("{GUARD_FOLDER} is gone when nothing else is in it"), todo: done_unless(folder, empty_folder) });
    let program = Action::Remove { path: BINARY.into() };
    plan.steps.push(Step { says: format!("{BINARY} is gone"), todo: done_unless(present(BINARY), program) });
    for folder in erased() {
        let says = format!("{folder} and everything in it");
        let todo = match (wish.erase, present(folder)) {
            (false, true) => Todo::Held("kept: wickd uninstall --apply --erase removes it, after you type the word".into()),
            (true, true) => Todo::Do(vec![command(RM, &["-r", "--one-file-system", "--preserve-root=all", "--", folder])]),
            (_, false) => Todo::Already,
        };
        plan.steps.push(Step { says, todo });
    }
    plan.notes = notes(wish);
    plan
}

fn done_unless(there: bool, action: Action) -> Todo {
    if there {
        Todo::Do(vec![action])
    } else {
        Todo::Already
    }
}

fn systemctl(says: &str, verb: &[&str], units: &[&str]) -> Step {
    if units.is_empty() {
        return Step { says: says.to_string(), todo: Todo::Already };
    }
    let args: Vec<&str> = verb.iter().chain(units).copied().collect();
    Step { says: format!("{says}: {}", units.join(", ")), todo: Todo::Do(vec![command(SYSTEMCTL, &args)]) }
}

/// What the owner should read before saying yes.
fn notes(wish: Uninstall) -> Vec<String> {
    let mut notes = vec![format!(
        "What runs now stays until the next boot: wick's firewall tables (the first guard or the gatekeeper's own rules among them), its roads and queues. Nothing of wick's loads them again. To open the router's own doors now: sudo nft delete table inet {}",
        wick_router::firewall::GUARD_TABLE
    )];
    notes.push("Kept: the user and group wick (files may still name them), any <file>.wick-old copy install kept, and what other programs keep: NetworkManager's connection profiles, dnsmasq's leases, hostapd's files, and the folders the helper made for the ways (/var/lib/wick-gatekeeper and the like).".into());
    if wish.erase {
        notes.push(format!("--erase removes, whole and not overwritten, wick's settings (the admin password's hash, the tokens, every job's settings, the kept tables), its journal and the journal's key, the backups, the public name's curl files and root's own record of what root did. You will be asked to type {SAY_YES}."));
    }
    notes
}

/// Why uninstall cannot go on here, before any step; `None` when it can.
fn refusal(facts: &Facts, apply: bool) -> Option<String> {
    if !facts.systemd {
        return Some(
            "wickd uninstall works only on a Linux machine that runs systemd, and this one does not, so nothing was changed.".into(),
        );
    }
    (apply && !facts.root)
        .then(|| "wickd uninstall --apply changes root's files, so it needs root: run it with sudo. Nothing was changed.".into())
}

/// `wickd uninstall [--apply] [--erase]` on this machine.
pub fn main(apply: bool, wish: Uninstall) -> Result<(), String> {
    let facts = super::look();
    if let Some(why) = refusal(&facts, apply) {
        return Err(why);
    }
    let plan = plan(&facts, wish, &|path| Path::new(path).exists());
    if !apply || plan.is_done() {
        let first = if apply { "nothing to do; wick is not on this machine" } else { "the plan for this machine. Nothing is changed" };
        print!("wickd uninstall: {first}.\n\n{}", show(&plan));
        if !plan.is_done() {
            println!("\nTo take these steps: sudo wickd uninstall --apply{}", if wish.erase { " --erase" } else { "" });
        }
        return Ok(());
    }
    for note in &plan.notes {
        println!("{note}\n");
    }
    if wish.erase {
        eprint!("Type {SAY_YES} to go on: ");
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).map_err(|e| format!("Could not read the answer: {e}."))?;
        if answer.trim() != SAY_YES {
            return Err("Nothing was changed.".into());
        }
    }
    let report = run(&plan, &mut RealHands);
    print!("{}", told(&report));
    match report.failed {
        Some(_) => {
            Err("uninstall stopped at the step that failed. Mend it, then run sudo wickd uninstall --apply again: it goes on from there."
                .into())
        }
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, installed, Recorder};
    use super::*;

    fn everything_there(_: &str) -> bool {
        true
    }

    #[test]
    fn an_installed_machine_loses_the_program_the_units_and_the_guard_and_keeps_the_stores() {
        let plan = plan(&installed(), Uninstall::default(), &everything_there);
        assert_eq!(
            commands(&plan),
            [
                "/usr/bin/systemctl disable --now wickd.service wick-apply-kept-network.service wick-apply-kept.service wick-helper.service",
                "/usr/bin/systemctl disable wick-first-guard.service",
                "remove /etc/systemd/system/NetworkManager.service.d/wick-first-guard.conf",
                "remove /etc/systemd/system/wick-first-guard.service",
                "remove /etc/systemd/system/wick-helper.service",
                "remove /etc/systemd/system/wick-apply-kept.service",
                "remove /etc/systemd/system/wick-apply-kept-network.service",
                "remove /etc/systemd/system/wickd.service",
                "remove /usr/lib/wick/first-guard-fallback.nft",
                "remove /usr/lib/wick/first-guard.nft",
                "/usr/bin/systemctl daemon-reload",
                "/usr/bin/rmdir --ignore-fail-on-non-empty /usr/lib/wick",
                "remove /usr/local/bin/wickd",
            ]
        );
        let words = show(&plan);
        for kept in ["/etc/wick and", "/var/lib/wick and", "/etc/wick-hosting and", "/var/lib/wick-helper and"] {
            assert!(words.contains(&format!("held       {kept} everything in it: kept")), "{kept}: {words}");
        }
        assert!(words.contains("stays until the next boot") && words.contains("nft delete table inet wick_gatekeeper"), "{words}");
        let mut hands = Recorder::default();
        assert!(run(&plan, &mut hands).failed.is_none());
        assert!(!hands.did.iter().any(|d| d.contains("stop wick-first-guard") || d.contains("--now wick-first-guard")), "{:?}", hands.did);
    }

    #[test]
    fn the_second_word_removes_the_stores_and_roots_record_and_only_those() {
        let plan = plan(&installed(), Uninstall { erase: true }, &everything_there);
        let removed: Vec<String> = commands(&plan).into_iter().filter(|c| c.starts_with("/usr/bin/rm ")).collect();
        let expected: Vec<String> = ["/etc/wick", "/var/lib/wick", "/etc/wick-hosting", "/var/lib/wick-helper"]
            .iter()
            .map(|f| format!("/usr/bin/rm -r --one-file-system --preserve-root=all -- {f}"))
            .collect();
        assert_eq!(removed, expected);
        assert!(show(&plan).contains(&format!("You will be asked to type {SAY_YES}")));
    }

    #[test]
    fn a_machine_without_wick_has_nothing_to_do_and_a_second_run_finds_nothing() {
        let nothing = Facts { root: true, systemd: true, ..Facts::default() };
        assert!(plan(&nothing, Uninstall { erase: true }, &|_| false).is_done());
        assert!(refusal(&Facts { root: false, ..nothing.clone() }, true).is_some_and(|w| w.contains("needs root")));
        assert!(refusal(&Facts::default(), false).is_some_and(|w| w.contains("only on a Linux machine that runs systemd")));
        assert_eq!(refusal(&Facts { root: false, ..nothing }, false), None, "showing the plan needs no root");
    }
}
