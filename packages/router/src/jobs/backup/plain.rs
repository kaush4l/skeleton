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
//! copies, the clock, an opened copy). Nothing of its own.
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
//! - Restore and close: the job's steps (see `mod.rs`), which keep the
//!   left-out secrets from the router's settings files as they are then.

use wick_core::{Answers, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{
    Backup, Kind, Seen, Settings, Task, BACKUPS_FOLDER, HOLD_OPENED, MAKE_BACKUPS_FOLDER, MAKE_STAGING_FOLDER, OPENED, OPEN_PLAIN,
    READ_BACKUPS, READ_SETTINGS, RESTORE_SETTINGS, STAGING_FOLDER, WRITE_PLAIN,
};
use crate::programs::date;

pub const WAY: WayAbout = WayAbout {
    job: "backup",
    id: "plain",
    title: "Plain, secrets left out",
    trade_off: "Needs no extra program and no passphrase to remember, and you can read the copy; every secret (the Wi-Fi password, keys) is left out, so a restore keeps the router's secrets of that moment and cannot bring back lost ones.",
    reads: &[READ_SETTINGS, READ_BACKUPS, date::READ_UTC_NOW],
    changes: &[MAKE_BACKUPS_FOLDER, MAKE_STAGING_FOLDER, WRITE_PLAIN, OPEN_PLAIN, HOLD_OPENED, RESTORE_SETTINGS],
    needs: &[Need { thing: Thing::Program("install"), why: "makes the backup folders owner-only", install: "apt install coreutils" }],
    source: file!(),
};

pub struct Plain;

impl Way<Backup> for Plain {
    type Own = ();
    type Facts = ();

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
        seen.source = format!(
            "the settings files in {}, the backups folder {BACKUPS_FOLDER} and the staging folder {STAGING_FOLDER}",
            super::SETTINGS_FOLDER
        );
        (seen, ())
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Problem> {
        let sealed = seen.kept.iter().flatten().any(|k| Some(&k.name) == new.name.as_ref() && k.kind == Kind::Sealed);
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
            Task::Open => {
                let kept = seen.kept.iter().flatten().find(|k| Some(&k.name) == new.name.as_ref() && k.kind == Kind::Plain);
                kept.map(|kept| open_step(&kept.path()))
            }
            Task::Restore => super::restore_step(seen),
            Task::Close => Some(super::close_step()),
        };
        Plan::new(step.into_iter().collect())
    }
}

/// Write a plain copy, secrets left out. It is shown whole on the plan
/// page: what you see is what is kept.
fn save_step(name: &str, seen: &Seen) -> Step {
    let copy = super::archive(seen, Some(&super::known()));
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
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    /// The board without gpg, so this way is the one used, with the
    /// settings files a first start writes (made by the real jobs).
    fn board() -> Simulated {
        let board = Simulated::new().without(Thing::Program("gpg"));
        let mut wifi = crate::jobs::wireless_network::concept();
        wifi.probe(&|thing| board.has(thing));
        wifi.adopt(&mut |way, look| board.look(way, look));
        let _ = board.run(&WAY, &Command::write_file("/etc/wick/wireless-network.json", wifi.settings()));
        board
    }

    fn looked(board: &Simulated) -> Concept {
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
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
        let _ = board.run(&super::super::gpg::WAY, &Command::write_file("/var/lib/wick/backups/sealed.json.gpg", "sealed (synthetic)"));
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
    fn restoring_a_plain_backup_brings_back_the_settings_with_todays_password() {
        let board = board();
        let mut wifi: serde_json::Value =
            serde_json::from_str(&board.file("/etc/wick/wireless-network.json").unwrap_or_default()).unwrap_or_default();
        wifi["settings"]["channel"] = serde_json::Value::from(36);
        if let Some(settings) = wifi["settings"].as_object_mut() {
            settings.remove("password");
        }
        // Synthetic: a plain copy made earlier, opened into the staging folder.
        let copy = serde_json::json!({ "format": "wick-backup", "version": 1, "made": "unknown", "files": { "wireless-network": wifi }, "left_out": { "wireless-network": [["settings", "password"]] } });
        let _ = board.run(&WAY, &Command::write_file(OPENED, copy.to_string()));
        let proposal = propose(&looked(&board), &[("task", "restore")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let Some(Command::WriteFile { path, content, .. }) = proposal.plan().steps[0].commands.first() else { panic!("no write") };
        assert_eq!(path, "/etc/wick/wireless-network.json");
        assert!(content.contains("\"channel\": 36") && content.contains("\"password\": \"example-passphrase\""));
        assert_eq!(proposal.impact(), Impact::High);
    }
}
