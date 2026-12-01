//! Putting back, once at boot, what the owner kept: `wickd apply-kept`.
//!
//! In plain words: some of what the router was told lives only inside the
//! running kernel: the firewall's tables, the queues that keep the line
//! smooth, the road rules, a road shared over two uplinks. A restart wipes
//! them, while the settings the owner kept are still on disk. So a systemd
//! unit (`wick-apply-kept.service`, in `server/systemd/`) runs `wickd
//! apply-kept` once at boot, before wickd serves any page. For each job
//! whose work does not survive a restart, it reads the settings the owner
//! kept, looks at the machine, and plans the difference, exactly as a page
//! would with no change typed. A plan that is not empty is applied and
//! kept at once: nobody is there to press Keep, and the owner already kept
//! these settings.
//!
//! The rules, so this can never do more than put back what was kept:
//!
//! - only in apply mode (observe mode says so and does nothing);
//! - never while an earlier change could not be undone (the pending record
//!   was set aside: applying is blocked, as for the pages);
//! - only the jobs in [`REAPPLIED_AT_BOOT`], each with why its work is lost
//!   at a restart; every other job keeps its work in files the programs read
//!   by themselves (NetworkManager profiles, dnsmasq drop-ins, systemd
//!   units);
//! - only settings that were kept: a job without a settings file is
//!   skipped (nothing is adopted here), and requests are never stored, so a
//!   restart, a download or an upgrade can never be repeated by it;
//! - one plan at a time, journaled with the actor "wickd at boot"; a plan
//!   with problems is not run and the journal says why; a step that fails
//!   is undone like any other apply.
//!
//! Expert terms: idempotent reconciliation of kept configuration with the
//! running state at boot, ordered `After=nftables.service
//! network-online.target`, `Before=wickd.service`.

use std::path::Path;
use std::time::Duration;

use crate::config::Mode;
use crate::lifecycle::{Actor, Lifecycle, Outcome};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The jobs whose work lives in the running kernel or in a unit that may
/// not start by itself, and why. Order matters: the firewall first, so the
/// router is guarded before any road is opened.
pub const REAPPLIED_AT_BOOT: &[(&str, &str)] = &[
    ("gatekeeper", "its nftables table lives in the kernel; nftables.service loads it only if /etc/nftables.conf includes wick's files"),
    ("guest-network", "its nftables table lives in the kernel"),
    ("access-rules", "its nftables table lives in the kernel"),
    ("address-sharing", "wick's own masquerade table lives in the kernel"),
    ("door-forwarding", "its nftables table lives in the kernel"),
    ("usage", "its counting table lives in the kernel"),
    ("road-map", "roads added with ip route live in the kernel"),
    ("road-rules", "ip rules live in the kernel"),
    ("load-balancing", "the shared road and the multipath hash setting live in the kernel"),
    ("traffic-shaping", "tc queues live in the kernel"),
    ("wireless-network", "whether the access point is on: hostapd's unit may not start by itself"),
];

/// Which of [`REAPPLIED_AT_BOOT`] have a kept settings file, read before
/// [`Lifecycle::start`], which adopts (and writes) settings for jobs that
/// have none.
pub fn kept_jobs(settings_dir: &Path) -> Vec<&'static str> {
    REAPPLIED_AT_BOOT.iter().map(|(id, _)| *id).filter(|id| settings_dir.join(format!("{id}.json")).is_file()).collect()
}

/// Re-apply what was kept, job by job. Returns one sentence per job, also
/// written to the journal; `Err` only when nothing may run at all.
pub fn apply_kept(life: &mut Lifecycle, kept: &[&str], now: Duration) -> Result<Vec<String>, String> {
    if life.mode() == Mode::Observe {
        let says = "apply-kept: observe mode, so nothing was put back (wickd.json \"mode\": \"apply\" turns it on)";
        life.note(says);
        return Err(says.into());
    }
    if let Some(why) = life.blocked().map(str::to_string) {
        let says = format!("apply-kept: nothing was put back. {why}");
        life.note(&says);
        return Err(says);
    }
    let mut said = Vec::new();
    for (id, why) in REAPPLIED_AT_BOOT {
        let says = if kept.contains(id) { put_back(life, id, now) } else { format!("{id}: no kept settings, so nothing to put back") };
        life.note(&format!("apply-kept: {says} ({why})"));
        said.push(says);
    }
    Ok(said)
}

/// One job: plan from its kept settings with no change typed; run it and
/// keep it when it is not empty.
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
    use wick_router::simulated::Simulated;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("wickd-boot-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// A wickd on a fresh simulated board: what the board looks like after
    /// a restart (the simulated board keeps nothing between two of them).
    fn life(folder: &Path, mode: Mode) -> Lifecycle {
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
        let started = Lifecycle::start(Box::new(Simulated::new()), folder.join("settings"), Journal::in_memory(), pending, layouts, rules);
        started.unwrap_or_else(|why| panic!("{why}"))
    }

    fn typed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn after_a_restart_the_kept_gatekeeper_is_put_back_and_kept() {
        let folder = folder("put-back");
        let mut before = life(&folder, Mode::Apply);
        let plan = before.propose("gatekeeper", &typed(&[("on", "on")]), Actor::Owner, Duration::from_secs(1)).unwrap_or_default();
        assert!(matches!(before.apply(&plan, Actor::Owner, Duration::from_secs(2)), Ok(Outcome::Applied { .. })));
        assert!(before.keep(Actor::Owner, Duration::from_secs(3)).is_ok());
        drop(before);
        let kept = kept_jobs(&folder.join("settings"));
        assert!(kept.contains(&"gatekeeper"));
        let mut after = life(&folder, Mode::Apply);
        let said = apply_kept(&mut after, &kept, Duration::from_secs(10)).unwrap_or_default();
        assert!(said.iter().any(|s| s.starts_with("gatekeeper: put back as kept")), "{said:#?}");
        let journal = after.recent(400).join("\n");
        assert!(journal.contains("nft -f /etc/wick/nftables/wick_gatekeeper.nft"), "{journal}");
        assert!(journal.contains("apply-kept: gatekeeper: put back as kept"));
        assert!(said.iter().any(|s| s == "road-rules: already as kept"), "what the machine still has is left alone: {said:#?}");
        assert!(!said.iter().any(|s| s.contains("not put back") || s.contains("undone")), "{said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_job_with_no_kept_settings_is_skipped_and_observe_mode_puts_back_nothing() {
        let folder = folder("skip");
        let kept = kept_jobs(&folder.join("settings"));
        assert!(kept.is_empty(), "a first start has kept nothing yet");
        let mut observing = life(&folder, Mode::Observe);
        assert!(apply_kept(&mut observing, &["gatekeeper"], Duration::ZERO).is_err_and(|e| e.contains("observe mode")));
        let mut first = life(&folder, Mode::Apply);
        let said = apply_kept(&mut first, &kept, Duration::ZERO).unwrap_or_default();
        assert!(said.iter().all(|s| s.ends_with("no kept settings, so nothing to put back")), "{said:#?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn every_job_put_back_at_boot_is_built_and_says_why() {
        let built: Vec<&str> = wick_router::registry::built().iter().map(|c| c.about().id).collect();
        for (id, why) in REAPPLIED_AT_BOOT {
            assert!(built.contains(id), "{id} is a built job");
            assert!(why.len() > 20, "{id} says why its work is lost at a restart");
        }
        assert_eq!(REAPPLIED_AT_BOOT[0].0, "gatekeeper", "the firewall goes up before any road opens");
    }

    #[test]
    fn requests_are_never_kept_so_boot_cannot_repeat_them() {
        // A restart, a download or an upgrade is a request field marked
        // #[serde(skip)]: a kept settings file can never hold one.
        let system = wick_router::jobs::system::Settings { reboot: true, ..Default::default() };
        assert!(!serde_json::to_string(&system).unwrap_or_default().contains("reboot"));
        assert!(!REAPPLIED_AT_BOOT.iter().any(|(id, _)| ["system", "software", "backup", "blocklist"].contains(id)));
    }
}
