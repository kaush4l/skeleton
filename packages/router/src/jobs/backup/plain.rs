//! The plain way of making backups: no passphrase, and no secrets.
//!
//! In plain words: the copy is written as ordinary text anyone can read,
//! so everything secret (like the Wi-Fi password) is left out of it, and
//! the copy says what was left out. When it is put back, the router keeps
//! the secrets it has at that moment.
//!
//! Expert terms: a configuration export with secrets excluded (the
//! alternative docs/standard.md F-08 allows to encrypting them). Which keys
//! are secret: the keys of each job's password fields, and, as a second
//! net, any text value whose key names a secret (password, passphrase,
//! secret, psk, private_key, token).
//!
//! What is read: what the job reads (every job's settings file, the list of
//! copies, the clock, an opened copy, restored settings, a copy to show).
//! Nothing of its own.
//!
//! What Apply does:
//!
//! - Make a backup: make the backups folder owner-only, then write the copy
//!   as `/var/lib/wick/backups/<name>.json`, whole, on the plan page (it
//!   holds no secret). Undo removes it.
//! - Open a backup: copy a plain copy into the staging folder
//!   (`cp -- <copy> /var/lib/wick/backup-staging/restore.json`), where the
//!   page checks it. A sealed copy cannot be opened this way. Undo removes
//!   it.
//! - Add a pasted backup, restore, close and forget: the job's steps (see
//!   `mod.rs`); a restore keeps the left-out secrets from the router's
//!   settings files as they are then.

use wick_core::{Answers, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{
    Backup, Kind, Seen, Settings, Task, BACKUPS_FOLDER, HOLD_OPENED, MAKE_BACKUPS_FOLDER, MAKE_RESTORED_FOLDER, MAKE_STAGING_FOLDER,
    OPENED, OPEN_PLAIN, READS, STAGING_FOLDER, WRITE_PLAIN, WRITE_RESTORED, WRITE_SEALED_TEXT,
};

pub const WAY: WayAbout = WayAbout {
    job: "backup",
    id: "plain",
    title: "Plain, secrets left out",
    trade_off: "Needs no extra program and no passphrase to remember, and you can read the copy; every secret (the Wi-Fi password, keys) is left out, so a restore keeps the router's secrets of that moment and cannot bring back lost ones.",
    reads: READS,
    changes: &[
        MAKE_BACKUPS_FOLDER,
        MAKE_STAGING_FOLDER,
        WRITE_PLAIN,
        WRITE_SEALED_TEXT,
        OPEN_PLAIN,
        HOLD_OPENED,
        MAKE_RESTORED_FOLDER,
        WRITE_RESTORED,
    ],
    needs: &[Need { thing: Thing::Program("install"), why: "makes the backup folders owner-only", install: "apt install coreutils" }],
    source: file!(),
};

pub struct Plain;

impl Way<Backup> for Plain {
    type Own = ();
    type Facts = ();
    // Round-3 CD3-01: said, not built (integration record).
    const WHY_NO_HANDOVER: &'static str = "neither way keeps anything running: a copy is made only when you ask, so nothing on the router moves. Sealed copies need gpg (apt install gnupg); wick uses them from its first start wherever gpg is installed.";

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        super::looks()
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = super::see_files(settings, answers);
        seen.seals = false;
        seen.leaves_out = super::leaves_out(&seen);
        seen.source = super::read_from();
        (seen, ())
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Problem> {
        let sealed = seen.kept.iter().flatten().any(|k| Some(&k.name) == new.name.as_ref() && k.kind.sealed());
        if new.task == Task::Open && sealed {
            return vec![Problem::about(
                "name",
                "That backup is sealed with a passphrase; this way has no passphrase to open it. The gpg way can (it needs gpg installed).",
            )];
        }
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        let step = match new.task {
            Task::Nothing => None,
            Task::Save => new.name.as_ref().map(|name| save_step(name.as_str(), seen)),
            Task::BringIn => new.name.as_ref().zip(new.pasted.as_ref()).map(|(name, pasted)| super::bring_in_step(name, pasted)),
            Task::Open => {
                let kept = seen.kept.iter().flatten().find(|k| Some(&k.name) == new.name.as_ref() && k.kind == Kind::Plain);
                kept.map(|kept| open_step(&kept.path()))
            }
            Task::Restore => super::restore_step(seen),
            Task::Close => Some(super::close_step()),
            Task::Forget => super::forget_step(seen),
            Task::Reset => super::reset_step(seen),
        };
        Plan::new(step.into_iter().collect())
    }
}

/// Write a plain copy, secrets left out. It is shown whole on the plan
/// page: what you see is what is kept.
fn save_step(name: &str, seen: &Seen) -> Step {
    let copy = super::archive::make_copy(seen, Some(&super::Known::now()));
    Step::new(format!("Write a plain copy of the settings of {} jobs as {name}.json, every secret left out", seen.files.len()))
        .run(Command::program("install", &["-d", "-m", "700", BACKUPS_FOLDER]))
        .run(Command::write_file(&format!("{BACKUPS_FOLDER}/{name}.json"), copy))
}

/// Copy a plain copy into the staging folder, where the page checks it.
/// The gpg way uses this step too, for plain copies.
pub(super) fn open_step(copy: &str) -> Step {
    Step::new(format!("Copy {copy} into the private staging folder, to check it before restoring"))
        .run(Command::program("install", &["-d", "-m", "700", STAGING_FOLDER]))
        .run(Command::program("cp", &["--", copy, OPENED]))
        .undo(Command::remove_file(OPENED))
}

#[cfg(test)]
mod tests {

    use super::super::tests::{kept_wifi, looked, propose, WICKD};
    use super::*;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::Impact;

    /// The board without gpg, so this way is the one used, with the Wi-Fi
    /// settings file a first start writes (made by the real job).
    fn board() -> Simulated {
        let board = Simulated::new().without(Thing::Program("gpg"));
        let mut wifi = crate::jobs::wireless_network::concept();
        wifi.probe(&|thing| board.has(thing));
        wifi.adopt(&mut |way, look| board.look(way, look));
        let _ = board.run(&WICKD, &Command::write_file("/etc/wick/wireless-network.json", wifi.settings()));
        board
    }

    #[test]
    fn without_gpg_this_way_is_used_and_the_page_says_what_it_leaves_out() {
        let concept = looked(&board());
        assert_eq!(concept.way().map(|w| w.id), Some("plain"));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("every secret is left out") && text.contains("settings.password"));
        assert!(!text.contains("example-passphrase"));
    }

    #[test]
    fn a_plain_backup_is_written_whole_without_the_wifi_password_and_is_low_impact() {
        let proposal = propose(&looked(&board()), &[("task", "save"), ("name", "before-new-wifi")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands[0].shown(), "install -d -m 700 /var/lib/wick/backups");
        let written = step.commands[1].shown();
        assert!(written.starts_with("write /var/lib/wick/backups/before-new-wifi.json:\n{"));
        assert!(written.contains("\"left_out\"") && written.contains("\"password\"") && written.contains("\"name\": \"Wick\""));
        assert!(!written.contains("example-passphrase"));
        assert!(step.undo.is_empty(), "the applier removes the new file on undo");
        assert_eq!(proposal.impact(), Impact::Low);
    }

    #[test]
    fn this_way_cannot_open_a_sealed_backup_but_copies_a_plain_one() {
        let board = board();
        let _ = board.run(&WAY, &Command::write_file("/var/lib/wick/backups/old.json", "{} (synthetic)"));
        let _ = board.run(&WICKD, &Command::write_file("/var/lib/wick/backups/sealed.json.asc", "sealed (synthetic)"));
        let concept = looked(&board);
        let sealed = propose(&concept, &[("task", "open"), ("name", "sealed")]);
        assert!(sealed.problems().iter().any(|p| p.says.contains("sealed with a passphrase")));
        let plain = propose(&concept, &[("task", "open"), ("name", "old")]);
        let step = &plain.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert_eq!(
            shown,
            [
                "install -d -m 700 /var/lib/wick/backup-staging",
                "cp -- /var/lib/wick/backups/old.json /var/lib/wick/backup-staging/restore.json"
            ]
        );
        assert_eq!(step.undo.iter().map(Command::shown).collect::<Vec<_>>(), ["remove /var/lib/wick/backup-staging/restore.json"]);
        assert_eq!(plain.impact(), Impact::Low);
    }

    #[test]
    fn restoring_a_plain_backup_leaves_its_settings_waiting_with_todays_password() {
        let board = board();
        let mut wifi = kept_wifi(&board);
        wifi["settings"]["channel"] = serde_json::Value::from(36);
        if let Some(settings) = wifi["settings"].as_object_mut() {
            settings.remove("password");
        }
        // Synthetic: a plain copy made earlier, opened into the staging folder.
        let copy = serde_json::json!({ "format": "wick-backup", "version": 1, "made": "unknown", "files": { "wireless-network": wifi }, "left_out": { "wireless-network": [["settings", "password"]] } });
        let _ = board.run(&WAY, &Command::write_file(OPENED, copy.to_string()));
        let concept = looked(&board);
        let page = concept.page().labels().join("\n");
        assert!(page.contains("1 secrets left out of this plain backup are kept from the settings now"), "{page}");
        let proposal = propose(&concept, &[("task", "restore")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let Some(Command::WriteFile { path, content, .. }) = proposal.plan().steps[0].commands.get(1) else { panic!("no write") };
        assert_eq!(path, "/etc/wick/restored/wireless-network.json");
        assert!(content.contains("\"channel\": 36") && content.contains("\"password\": \"example-passphrase\""));
        assert!(!proposal.plan().steps[0].commands[1].shown().contains("example-passphrase"));
        assert_eq!(proposal.impact(), Impact::Low);
    }

    #[test]
    fn a_plain_backup_pointed_to_never_shows_its_text_or_a_secret_pasted_in() {
        let board = board();
        let mut wifi = kept_wifi(&board);
        wifi["settings"]["password"] = serde_json::Value::from("pasted-in-passphrase");
        let copy = serde_json::json!({ "format": "wick-backup", "version": 1, "made": "unknown", "files": { "wireless-network": wifi } });
        let pasted = serde_json::to_string_pretty(&copy).unwrap_or_default();
        let concept = looked(&board);
        let brought = propose(&concept, &[("task", "add-pasted"), ("name", "odd"), ("pasted", &pasted)]);
        assert!(brought.is_ready(), "{:?}", brought.problems());
        let write = &brought.plan().steps[0].commands[1];
        assert!(write.shown().starts_with("write /var/lib/wick/backups/odd.json:") && !write.shown().contains("pasted-in-passphrase"));
        assert!(board.run(&WAY, write).is_ok());
        let shown = propose(&looked(&board), &[("shown", "odd")]);
        let mut concept = looked(&board);
        assert!(concept.load(shown.settings()).is_ok());
        concept.look(&mut |way, look| board.look(way, look));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("odd.json downloads as a file") && !text.contains("\"password\""), "{text}");
        assert!(!text.contains("pasted-in-passphrase"));
    }
}
