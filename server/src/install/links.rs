//! Links at the places install writes (round-6 SEC-18).
//!
//! In plain words: the owner may have put a link where install puts one
//! of wick's files. `systemctl mask` makes a unit a link to `/dev/null`:
//! the owner's plain word that systemd never start it. Install leaves a
//! mask as it is, says so, and holds that unit (no write, no enable, no
//! start), unless the owner names the first guard with `--first-guard-on`.
//! Any other link (`systemctl link`) is said to differ, and the text it
//! points at is kept as `.wick-old` before the link itself is replaced.
//!
//! Expert terms: systemd unit masking (`systemctl mask`, `is-enabled`
//! printing `masked` or `masked-runtime`), symbolic links read with
//! `readlink` and never written through.

use std::path::{Path, PathBuf};

use super::{command, file_step, Action, Facts, Shipped, Step, Todo, GUARD_LINK, GUARD_UNIT, SYSTEMCTL, UNITS};

/// Where `systemctl mask` points a unit: systemd then never starts it.
pub(super) const MASK: &str = "/dev/null";
/// The most of a linked file's text install keeps as `.wick-old`: a unit
/// is a few hundred bytes; anything larger is not a unit.
const MOST_KEPT_BYTES: u64 = 1 << 20;

/// A link found where install would put a shipped file: where it points,
/// and the text there when that is a plain file. A mask points at
/// [`MASK`]: the owner's word that systemd never start the unit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    pub target: PathBuf,
    pub text: String,
}

/// The owner masked this unit: `systemctl mask` made it a link to
/// [`MASK`], or `systemctl is-enabled` says so (a mask in `/run` too).
pub(super) fn masked(facts: &Facts, unit: &Shipped) -> bool {
    facts.masked.contains_key(unit.source) || facts.links.get(unit.path).is_some_and(|l| l.target == Path::new(MASK))
}

/// The units whose masks install leaves as they are: every masked unit,
/// but the first guard when `--first-guard-on` turns it on.
pub(super) fn left_masked(facts: &Facts, guard_on: bool) -> Vec<&'static str> {
    UNITS.iter().filter(|u| masked(facts, u) && !(guard_on && u.source == GUARD_UNIT)).map(|u| u.source).collect()
}

/// A unit, as [`file_step`], unless the owner masked it (round-6 SEC-18):
/// a mask is the owner's plain word, so the unit is held as it is. Only
/// `--first-guard-on` names the first guard's: then the mask goes first.
pub(super) fn unit_step(facts: &Facts, unit: &Shipped, guard_on: bool) -> Step {
    if !masked(facts, unit) {
        return file_step(facts, unit);
    }
    if !(guard_on && unit.source == GUARD_UNIT) {
        let why = format!("masked by you: left as it is (sudo systemctl unmask {} takes the mask away)", unit.source);
        return Step { says: unit.path.to_string(), todo: Todo::Held(why) };
    }
    let mut step = file_step(facts, unit);
    let runtime = facts.masked.get(unit.source).is_some_and(|word| word == "masked-runtime");
    let unmask: &[&str] = if runtime { &["unmask", "--runtime", unit.source] } else { &["unmask", unit.source] };
    step.says.push_str(": masked by you, and --first-guard-on takes the mask away first");
    match &mut step.todo {
        Todo::Do(actions) => actions.insert(0, command(SYSTEMCTL, unmask)),
        todo => *todo = Todo::Do(vec![command(SYSTEMCTL, unmask)]),
    }
    step
}

/// A held first guard whose unit the owner masked may still have the link
/// `systemctl enable` made: `systemctl disable` is not asked of a masked
/// unit, and wickd apply-kept counts that link as a starter. It goes.
pub(super) fn stale_guard_link_step(facts: &Facts, guard: Option<&str>) -> Option<Step> {
    let stale = guard.is_some() && masked(facts, &UNITS[0]) && facts.links.contains_key(GUARD_LINK);
    let says =
        format!("{GUARD_LINK}: taken away, since the first guard is masked and held, and wickd apply-kept reads this link as a starter");
    stale.then(|| Step { says, todo: Todo::Do(vec![Action::Remove { path: GUARD_LINK.into() }]) })
}

/// A link at a shipped path: where it points, and the text there when that
/// is a plain file no larger than [`MOST_KEPT_BYTES`] (a mask points at
/// [`MASK`]; a device or a pipe is never opened). Read only, as root.
pub(super) fn link_at(path: &Path) -> Option<Link> {
    let target = std::fs::read_link(path).ok()?;
    let plain = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= MOST_KEPT_BYTES);
    let text = if plain { std::fs::read_to_string(path).unwrap_or_default() } else { String::new() };
    Some(Link { target, text })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, installed, plan_of, scratch, Recorder};
    use super::super::*;
    use super::*;

    /// Round-6 SEC-18: the owner masked the first guard (its unit is a link
    /// to /dev/null) and kept rules of the gatekeeper's. An upgrade leaves
    /// the mask as it is and says so: no write, enable or start. Only
    /// `--first-guard-on` names it: then the mask goes first.
    #[test]
    fn a_masked_unit_is_left_as_it_is_and_named_unless_the_owner_names_it() {
        let mut facts = Facts { binary_installed: false, guard_table: GuardTable::GatekeepersOwn, ..installed() };
        facts.found.remove(UNITS[0].path);
        facts.links.insert(UNITS[0].path.into(), Link { target: MASK.into(), text: String::new() });
        facts.enabled.remove(GUARD_UNIT);
        facts.active.remove(GUARD_UNIT);
        facts.links.insert(GUARD_LINK.into(), Link { target: UNITS[0].path.into(), text: String::new() });
        let upgrade = plan(&facts, Wish { apply: true, ..Wish::default() });
        let mut hands = Recorder::default();
        assert!(run(&upgrade, &mut hands).failed.is_none());
        let touches_the_unit = |d: &String| d.contains(UNITS[0].path) || (d.starts_with(SYSTEMCTL) && d.contains(GUARD_UNIT));
        assert!(!hands.did.iter().any(touches_the_unit), "{:#?}", hands.did);
        assert!(hands.did.contains(&format!("remove {GUARD_LINK}")), "the old link apply-kept reads goes: {:#?}", hands.did);
        let all = commands(&upgrade);
        assert!(!all.iter().any(touches_the_unit), "the mask is the owner's word: {all:#?}");
        let words = show(&upgrade);
        assert!(words.contains("wick-first-guard.service: masked by you: left as it is"), "{words}");
        assert!(upgrade.notes.iter().any(|n| n.contains("masked by you") && n.contains(TURN_ON)), "{:?}", upgrade.notes);
        let on = commands(&plan(&facts, Wish { apply: true, first_guard: GuardWish::On, uninstall: None }));
        let unmask = on.iter().position(|c| c == "/usr/bin/systemctl unmask wick-first-guard.service");
        let write = on.iter().position(|c| c == "write /etc/systemd/system/wick-first-guard.service (mode 0644, root's)");
        assert!(unmask.is_some() && unmask < write, "{on:#?}");
        assert!(on.iter().any(|c| c.starts_with("/usr/bin/systemctl start wick-first-guard.service")), "{on:#?}");
        let mut runtime = installed();
        runtime.masked.insert("wickd.service".into(), "masked-runtime".into());
        runtime.active.remove("wickd.service");
        runtime.binary_installed = false;
        let all = commands(&plan(&runtime, Wish::default())).join("\n");
        assert!(!all.contains("wickd.service"), "a masked wickd.service is never started again: {all}");
    }

    /// Round-6 SEC-18: any other link at a shipped path (`systemctl link`)
    /// is said to differ, and the text it points at is kept as `.wick-old`.
    #[test]
    fn a_linked_unit_is_said_to_differ_and_the_text_it_points_at_is_kept() {
        let mut facts = installed();
        facts.found.remove(UNITS[4].path);
        facts.links.insert(UNITS[4].path.into(), Link { target: "/opt/mine/wickd.service".into(), text: "# mine\n".into() });
        let plan = plan_of(&facts);
        let words = show(&plan);
        assert!(words.contains("a link to /opt/mine/wickd.service") && words.contains("differs from what this wick ships"), "{words}");
        let kept =
            plan.steps.iter().filter_map(|s| if let Todo::Do(a) = &s.todo { Some(a) } else { None }).flatten().find_map(|a| match a {
                Action::Write { path, contents: Contents::Kept(text), .. } => Some((path.clone(), text.clone())),
                _ => None,
            });
        assert_eq!(kept, Some(("/etc/systemd/system/wickd.service.wick-old".into(), "# mine\n".to_string())));
    }

    /// Round-6 SEC-18: look reads a link as a link (where it points, the
    /// text there when it is a plain file), never as a missing file.
    #[test]
    fn a_link_is_read_with_where_it_points() {
        let folder = scratch("links");
        let mine = folder.join("mine.service");
        let _ = std::fs::write(&mine, "# mine\n");
        let _ = std::os::unix::fs::symlink(&mine, folder.join("linked.service"));
        let _ = std::os::unix::fs::symlink(MASK, folder.join("masked.service"));
        assert_eq!(link_at(&folder.join("linked.service")), Some(Link { target: mine, text: "# mine\n".into() }));
        assert_eq!(link_at(&folder.join("masked.service")), Some(Link { target: MASK.into(), text: String::new() }));
        assert_eq!(found_at(&folder.join("masked.service")), None);
        assert_eq!(link_at(&folder.join("mine.service")), None, "a plain file is no link");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// What `systemctl mask` leaves, as the simulated board takes a write.
    const MASKS: wick_core::WayAbout = wick_core::WayAbout {
        job: "test",
        id: "mask",
        title: "test",
        trade_off: "",
        reads: &[],
        changes: &[wick_core::Change::low(wick_core::Allow::File { path: UNITS[0].path }, "the owner's mask")],
        needs: &[],
        source: "",
    };

    /// The owner masked the first guard by hand after install: both of
    /// systemd's starters are still there, the unit reads as empty (a link
    /// to /dev/null), and no kept table. The boot loads no first guard over
    /// the mask, and its words say it was the owner's mask.
    #[test]
    fn a_boot_never_loads_a_first_guard_the_owner_masked() {
        use wick_router::machine::Machine;
        let board = wick_router::simulated::Simulated::new();
        assert!(board.run(&MASKS, &wick_core::Command::write_file(UNITS[0].path, "")).is_ok());
        let (said, journal) = super::super::tests::boot_with_no_kept_table(board, "masked-boot");
        assert!(!journal.contains("nft -f /usr/lib/wick/first-guard"), "a masked first guard is never loaded at boot: {journal}");
        assert!(said[0].contains("masked by the owner") && said[0].contains("--first-guard-on"), "{said:#?}");
    }
}
