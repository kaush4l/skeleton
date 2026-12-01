//! The gpg way of making backups: every copy sealed with a passphrase.
//!
//! In plain words: the copy of the settings is locked with a passphrase you
//! choose, like a diary with a lock. Everything is inside, the Wi-Fi
//! password too, and without the passphrase nobody can read it. Forget the
//! passphrase and the copy is lost.
//!
//! Expert terms: OpenPGP symmetric encryption with GnuPG
//! (`gpg --symmetric --cipher-algo AES256`): a key is derived from the
//! passphrase (iterated and salted S2K) and the data is encrypted in an
//! integrity-protected packet, so a changed byte makes decryption fail
//! instead of giving altered settings. RFC 9580 is the current OpenPGP
//! standard.
//!
//! What is read: what the job reads (every job's settings file, the list of
//! copies, the clock, an opened copy). Nothing of its own.
//!
//! What Apply does:
//!
//! - Make a backup: make the backups folder and the staging folder
//!   owner-only; write the passphrase and the plain copy into the staging
//!   folder (both owner-only, and the plan shows neither); seal the copy
//!   with `gpg`, reading the passphrase from its file (never from the
//!   command line, where other users could read it); remove both staging
//!   files. Undo removes the sealed copy and both staging files.
//! - Open a backup: write the passphrase into the staging folder, unseal
//!   the copy into `restore.json` there, remove the passphrase. A plain
//!   copy is copied there instead. Undo removes what was written.
//! - Restore and close: the job's steps (see `mod.rs`).
//!
//! The passphrase is this way's own setting, typed for one plan and never
//! stored anywhere: not in `backup.json`, not in the journal, not on the
//! plan page.

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answers, Change, Changes, Command, Field, FieldKind, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{
    Backup, Kind, Seen, Settings, Task, BACKUPS_FOLDER, HOLD_OPENED, MAKE_BACKUPS_FOLDER, MAKE_STAGING_FOLDER, OPENED, OPEN_PLAIN,
    READ_BACKUPS, READ_SETTINGS, RESTORE_SETTINGS, SHORTEST_PASSPHRASE, STAGING_FOLDER,
};
use crate::programs::date;

/// The passphrase's file, for one gpg run.
pub const PASSPHRASE_FILE: &str = "/var/lib/wick/backup-staging/passphrase";

/// The plain copy, for one gpg run.
pub const PLAIN_COPY: &str = "/var/lib/wick/backup-staging/settings.json";

/// The longest passphrase accepted (gpg reads the first line of its file).
const PASSPHRASE_MOST: usize = 256;

pub const WAY: WayAbout = WayAbout {
    job: "backup",
    id: "gpg",
    title: "Sealed with a passphrase (gpg)",
    trade_off: "Every secret is in the copy, sealed with a passphrase (AES-256), so a restore brings everything back; forget the passphrase and the copy cannot be opened by anyone, and it needs the gpg program.",
    reads: &[READ_SETTINGS, READ_BACKUPS, date::READ_UTC_NOW],
    changes: &[
        MAKE_BACKUPS_FOLDER,
        MAKE_STAGING_FOLDER,
        Change::low(
            Allow::File { path: PASSPHRASE_FILE },
            "holds the passphrase for one gpg run in the private staging folder, owner-only; removed in the same step",
        ),
        Change::low(
            Allow::File { path: PLAIN_COPY },
            "holds the copy being sealed in the private staging folder, owner-only; removed in the same step",
        ),
        Change::low(
            Allow::Program {
                program: "gpg",
                args: &[
                    "--batch",
                    "--yes",
                    "--pinentry-mode",
                    "loopback",
                    "--passphrase-file",
                    PASSPHRASE_FILE,
                    "--symmetric",
                    "--cipher-algo",
                    "AES256",
                    "--output",
                    "/var/lib/wick/backups/*.json.gpg",
                    PLAIN_COPY,
                ],
            },
            "seals a copy of the settings with the passphrase into the backups folder; nothing the router uses reads it",
        ),
        Change::low(
            Allow::File { path: "/var/lib/wick/backups/*.json.gpg" },
            "removes a sealed copy this plan just made (only when it is undone)",
        ),
        Change::low(
            Allow::Program {
                program: "gpg",
                args: &[
                    "--batch",
                    "--yes",
                    "--pinentry-mode",
                    "loopback",
                    "--passphrase-file",
                    PASSPHRASE_FILE,
                    "--decrypt",
                    "--output",
                    OPENED,
                    "/var/lib/wick/backups/*.json.gpg",
                ],
            },
            "unseals a copy into the private staging folder so the page can check it; nothing the router uses reads it",
        ),
        OPEN_PLAIN,
        HOLD_OPENED,
        RESTORE_SETTINGS,
    ],
    needs: &[
        Need { thing: Thing::Program("gpg"), why: "seals and unseals backups with a passphrase", install: "apt install gpg" },
        Need { thing: Thing::Program("install"), why: "makes the backup folders owner-only", install: "apt install coreutils" },
    ],
    source: file!(),
};

pub struct Gpg;

/// A passphrase: printable text, at most 256 bytes, one line. The shortest
/// length is the "Shortest passphrase" parameter, checked with the plan.
/// `{:?}` never shows it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Passphrase(String);

impl Passphrase {
    pub fn parse(text: &str) -> Result<Passphrase, String> {
        if text.len() > PASSPHRASE_MOST || text.chars().any(char::is_control) {
            return Err(format!("A passphrase is one line of at most {PASSPHRASE_MOST} bytes."));
        }
        Ok(Passphrase(text.to_string()))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn length(&self) -> usize {
        self.0.chars().count()
    }

    /// The text, for the one place that needs it: the passphrase file.
    fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() { "Passphrase(none)" } else { "Passphrase((hidden))" })
    }
}

/// This way's own settings: the passphrase, typed twice, for one plan. Both
/// are skipped when settings are written, so nothing of it is ever stored.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    #[serde(skip)]
    pub passphrase: Passphrase,
    #[serde(skip)]
    pub again: Passphrase,
}

/// As stored settings, every `Own` is the same: it holds nothing that is
/// stored. So the settings file never gets a `way_settings` section from a
/// passphrase someone typed.
impl PartialEq for Own {
    fn eq(&self, _other: &Own) -> bool {
        true
    }
}

impl Way<Backup> for Gpg {
    type Own = Own;
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &Own, _seen: &Seen, _facts: &()) -> Vec<Look> {
        super::looks()
    }

    fn see(&self, settings: &Settings, _own: &Own, answers: &Answers) -> (Seen, ()) {
        let mut seen = super::see_files(settings, answers);
        seen.seals = true;
        seen.source = format!(
            "the settings files in {}, the backups folder {BACKUPS_FOLDER} and the staging folder {STAGING_FOLDER}",
            super::SETTINGS_FOLDER
        );
        (seen, ())
    }

    fn fields(&self, _own: &Own) -> Vec<Field> {
        let kind = || FieldKind::Secret { max_len: PASSPHRASE_MOST };
        vec![
            Field::new(
                "passphrase",
                "Passphrase",
                "OpenPGP symmetric passphrase (never stored)",
                "Seals a new backup, or opens a sealed one. Choose a few unrelated words and keep them somewhere safe: without it, nobody can open the backup.",
                kind(),
                "",
            ),
            Field::new(
                "passphrase_again",
                "Passphrase again",
                "confirmation (never stored)",
                "The same passphrase once more, when making a backup, so a typing mistake cannot lock the backup for ever.",
                kind(),
                "",
            ),
        ]
    }

    fn take(&self, own: &mut Own, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (key, slot) in [("passphrase", &mut own.passphrase), ("passphrase_again", &mut own.again)] {
            if let Some(text) = changes.get(key) {
                match Passphrase::parse(text) {
                    Ok(passphrase) => *slot = passphrase,
                    Err(why) => problems.push(Problem::about(key, why)),
                }
            }
        }
        problems
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, _facts: &()) -> Vec<Problem> {
        let shortest = usize::try_from(new.tuning.get(&SHORTEST_PASSPHRASE)).unwrap_or(usize::MAX);
        let sealed = |name| seen.kept.iter().flatten().any(|k| Some(&k.name) == name && k.kind == Kind::Sealed);
        match new.task {
            Task::Save if own.passphrase.is_empty() => vec![Problem::about("passphrase", "A sealed backup needs a passphrase.")],
            Task::Save if own.passphrase.length() < shortest => vec![Problem::about(
                "passphrase",
                format!("The passphrase must be at least {shortest} characters (\"Shortest passphrase\"). A few unrelated words make a good one."),
            )],
            Task::Save if own.again != own.passphrase => {
                vec![Problem::about("passphrase_again", "The two passphrases are not the same; type it again in both.")]
            }
            Task::Open if sealed(new.name.as_ref()) && own.passphrase.is_empty() => {
                vec![Problem::about("passphrase", "This backup is sealed: give its passphrase to open it.")]
            }
            _ => Vec::new(),
        }
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, _facts: &()) -> Plan {
        let step = match new.task {
            Task::Nothing => None,
            Task::Save => new.name.as_ref().map(|name| save_step(name.as_str(), own, seen)),
            Task::Open => {
                let kept = seen.kept.iter().flatten().find(|k| Some(&k.name) == new.name.as_ref());
                kept.map(|kept| match kept.kind {
                    Kind::Sealed => open_sealed_step(&kept.path(), own),
                    Kind::Plain => super::plain::open_step(&kept.path()),
                })
            }
            Task::Restore => super::restore_step(seen),
            Task::Close => Some(super::close_step()),
        };
        Plan::new(step.into_iter().collect())
    }
}

fn passphrase_file(own: &Own) -> Command {
    let text = format!("{}\n", own.passphrase.expose());
    Command::write_file(PASSPHRASE_FILE, text).hiding(own.passphrase.expose())
}

fn gpg(middle: &[&str]) -> Command {
    let mut args = vec!["--batch", "--yes", "--pinentry-mode", "loopback", "--passphrase-file", PASSPHRASE_FILE];
    args.extend_from_slice(middle);
    Command::program("gpg", &args)
}

/// Seal a new copy. The plain copy and the passphrase only ever exist in
/// the owner-only staging folder, for the length of this step.
fn save_step(name: &str, own: &Own, seen: &Seen) -> Step {
    let sealed = format!("{BACKUPS_FOLDER}/{name}.json.gpg");
    let copy = super::archive(seen, None);
    Step::new(format!("Seal a copy of the settings of {} jobs as {name}.json.gpg", seen.files.len()))
        .run(Command::program("install", &["-d", "-m", "700", BACKUPS_FOLDER]))
        .run(Command::program("install", &["-d", "-m", "700", STAGING_FOLDER]))
        .run(passphrase_file(own))
        .run(Command::write_file(PLAIN_COPY, copy.clone()).hiding(&copy))
        .run(gpg(&["--symmetric", "--cipher-algo", "AES256", "--output", &sealed, PLAIN_COPY]))
        .run(Command::remove_file(PLAIN_COPY))
        .run(Command::remove_file(PASSPHRASE_FILE))
        .undo(Command::remove_file(&sealed))
        .undo(Command::remove_file(PASSPHRASE_FILE))
        .undo(Command::remove_file(PLAIN_COPY))
        .notice("Nothing anyone uses changes. Without the passphrase nobody can open this backup, not even you.")
}

/// Unseal a kept copy into the staging folder, where the page checks it.
fn open_sealed_step(sealed: &str, own: &Own) -> Step {
    Step::new(format!("Unseal {sealed} into the private staging folder, to check it before restoring"))
        .run(Command::program("install", &["-d", "-m", "700", STAGING_FOLDER]))
        .run(passphrase_file(own))
        .run(gpg(&["--decrypt", "--output", OPENED, sealed]))
        .run(Command::remove_file(PASSPHRASE_FILE))
        .undo(Command::remove_file(OPENED))
        .undo(Command::remove_file(PASSPHRASE_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    const PHRASE: &str = "copper kettle river lamp";

    /// The settings files a first start writes on the board (made by the
    /// real jobs from the board's recordings), put on the simulated board
    /// where this job reads them.
    fn board() -> Simulated {
        let board = Simulated::new();
        for mut concept in [crate::jobs::wireless_network::concept(), crate::jobs::devices::concept()] {
            concept.probe(&|thing| board.has(thing));
            concept.adopt(&mut |way, look| board.look(way, look));
            let path = super::super::settings_path(concept.about().id);
            let _ = board.run(&WAY, &Command::write_file(&path, concept.settings()));
        }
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

    fn shorts(commands: &[Command]) -> Vec<String> {
        commands.iter().map(Command::short).collect()
    }

    fn save(concept: &Concept) -> Proposal {
        propose(concept, &[("task", "save"), ("name", "2026-12-01"), ("passphrase", PHRASE), ("passphrase_again", PHRASE)])
    }

    #[test]
    fn this_way_is_adopted_first_and_stores_nothing_of_the_passphrase() {
        let concept = looked(&board());
        assert_eq!(concept.way().map(|w| w.id), Some("gpg"));
        let proposal = save(&concept);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(!proposal.settings().contains("way_settings") && !proposal.settings().contains(PHRASE));
        assert!(!proposal.settings().contains("2026-12-01"), "the action and its name are never stored");
    }

    #[test]
    fn making_a_backup_seals_it_with_the_passphrase_from_a_file_and_is_low_impact() {
        let proposal = save(&looked(&board()));
        let step = &proposal.plan().steps[0];
        assert_eq!(step.says, "Seal a copy of the settings of 2 jobs as 2026-12-01.json.gpg");
        let copy_lines = match &step.commands[3] {
            Command::WriteFile { content, .. } => content.lines().count(),
            _ => 0,
        };
        assert_eq!(
            shorts(&step.commands),
            [
                "install -d -m 700 /var/lib/wick/backups",
                "install -d -m 700 /var/lib/wick/backup-staging",
                "write /var/lib/wick/backup-staging/passphrase (1 lines)",
                &format!("write {PLAIN_COPY} ({copy_lines} lines)"),
                "gpg --batch --yes --pinentry-mode loopback --passphrase-file /var/lib/wick/backup-staging/passphrase --symmetric --cipher-algo AES256 --output /var/lib/wick/backups/2026-12-01.json.gpg /var/lib/wick/backup-staging/settings.json",
                "remove /var/lib/wick/backup-staging/settings.json",
                "remove /var/lib/wick/backup-staging/passphrase",
            ]
        );
        assert_eq!(
            shorts(&step.undo),
            [
                "remove /var/lib/wick/backups/2026-12-01.json.gpg",
                "remove /var/lib/wick/backup-staging/passphrase",
                "remove /var/lib/wick/backup-staging/settings.json"
            ]
        );
        assert_eq!(step.impact(), Impact::Low);
        assert_eq!(proposal.impact(), Impact::Low);
    }

    #[test]
    fn neither_the_passphrase_nor_any_settings_secret_is_ever_shown() {
        let concept = looked(&board());
        let proposal = save(&concept);
        let commands = proposal.plan().steps.iter().flat_map(|s| s.commands.iter().chain(&s.undo));
        for shown in commands.map(Command::shown) {
            assert!(!shown.contains(PHRASE) && !shown.contains("example-passphrase"), "{shown}");
        }
        let labels = concept.page().labels().join("\n");
        assert!(!labels.contains("example-passphrase"));
        assert!(concept.fields().iter().all(|f| !f.value.contains(PHRASE) && !f.value.contains("example-passphrase")));
        let written = proposal.plan().steps[0].commands.iter().filter(|c| matches!(c, Command::WriteFile { .. }));
        assert!(written.clone().count() == 2 && written.into_iter().all(Command::holds_a_secret), "both staging files are owner-only");
    }

    #[test]
    fn a_short_or_mistyped_passphrase_is_refused() {
        let concept = looked(&board());
        let short = propose(&concept, &[("task", "save"), ("name", "a"), ("passphrase", "too short"), ("passphrase_again", "too short")]);
        assert!(short.problems().iter().any(|p| p.says.contains("at least 15 characters")));
        let typo =
            propose(&concept, &[("task", "save"), ("name", "a"), ("passphrase", PHRASE), ("passphrase_again", "copper kettle river lump")]);
        assert!(typo.problems().iter().any(|p| p.says.contains("not the same")));
        let none = propose(&concept, &[("task", "save"), ("name", "a")]);
        assert!(none.problems().iter().any(|p| p.says.contains("needs a passphrase")));
    }

    #[test]
    fn opening_a_sealed_backup_unseals_it_into_the_staging_folder() {
        let board = board();
        let _ = board.run(&WAY, &Command::write_file("/var/lib/wick/backups/nightly.json.gpg", "sealed (synthetic)"));
        let concept = looked(&board);
        assert!(propose(&concept, &[("task", "open"), ("name", "nightly")])
            .problems()
            .iter()
            .any(|p| p.says.contains("give its passphrase")));
        let proposal = propose(&concept, &[("task", "open"), ("name", "nightly"), ("passphrase", PHRASE)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(
            shorts(&step.commands),
            [
                "install -d -m 700 /var/lib/wick/backup-staging",
                "write /var/lib/wick/backup-staging/passphrase (1 lines)",
                "gpg --batch --yes --pinentry-mode loopback --passphrase-file /var/lib/wick/backup-staging/passphrase --decrypt --output /var/lib/wick/backup-staging/restore.json /var/lib/wick/backups/nightly.json.gpg",
                "remove /var/lib/wick/backup-staging/passphrase",
            ]
        );
        assert_eq!(
            shorts(&step.undo),
            ["remove /var/lib/wick/backup-staging/restore.json", "remove /var/lib/wick/backup-staging/passphrase"]
        );
        assert_eq!(proposal.impact(), Impact::Low);
    }

    #[test]
    fn restoring_the_opened_backup_replaces_settings_files_and_is_high_impact() {
        let board = board();
        let mut wifi: serde_json::Value =
            serde_json::from_str(&board.file("/etc/wick/wireless-network.json").unwrap_or_default()).unwrap_or_default();
        wifi["settings"]["channel"] = serde_json::Value::from(36);
        let devices: serde_json::Value =
            serde_json::from_str(&board.file("/etc/wick/devices.json").unwrap_or_default()).unwrap_or_default();
        // Synthetic: an opened copy, as gpg --decrypt would leave it.
        let copy = serde_json::json!({ "format": "wick-backup", "version": 1, "made": "2026-11-30T22:00:00Z", "files": { "wireless-network": wifi, "devices": devices } });
        let _ = board.run(&WAY, &Command::write_file(OPENED, copy.to_string()));
        let concept = looked(&board);
        let page = concept.page().labels().join("\n");
        assert!(page.contains("made 2026-11-30T22:00:00Z") && page.contains("replaced") && page.contains("already the same"));
        let proposal = propose(&concept, &[("task", "restore")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(shorts(&step.commands)[1], "remove /var/lib/wick/backup-staging/restore.json");
        assert!(matches!(&step.commands[0], Command::WriteFile { path, .. } if path == "/etc/wick/wireless-network.json"));
        assert!(step.commands[0].shown().ends_with("(hidden)"), "a settings file is never shown on the plan page");
        assert!(step.commands[0].holds_a_secret());
        assert_eq!(shorts(&step.undo), ["remove /var/lib/wick/backup-staging/restore.json"]);
        assert_eq!(proposal.impact(), Impact::High);
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("After Keep, wickd loads the restored settings")));
    }

    #[test]
    fn closing_the_opened_backup_removes_it() {
        let board = board();
        let _ = board.run(&WAY, &Command::write_file(OPENED, "{}"));
        let proposal = propose(&looked(&board), &[("task", "close")]);
        assert_eq!(shorts(&proposal.plan().steps[0].commands), ["remove /var/lib/wick/backup-staging/restore.json"]);
        assert_eq!(proposal.impact(), Impact::Low);
    }

    #[test]
    fn choosing_nothing_runs_nothing() {
        let concept = looked(&board());
        assert!(propose(&concept, &[("task", "nothing")]).plan().is_empty());
        let tuned = propose(&concept, &[("most_backups", "5")]);
        assert!(tuned.is_ready() && tuned.plan().is_empty() && tuned.settings().contains("\"most_backups\": 5"));
    }

    #[test]
    fn the_page_lists_kept_backups_and_whats_in_a_new_one() {
        let board = board();
        let _ = board.run(&WAY, &Command::write_file("/var/lib/wick/backups/nightly.json.gpg", "sealed (synthetic)"));
        let text = looked(&board).page().labels().join("\n");
        assert!(text.contains("Backups kept on this router (1 of at most 10)") && text.contains("sealed with a passphrase"));
        assert!(text.contains("the settings of 2 jobs: wireless-network, devices"));
        assert!(text.contains("Never in a backup: wickd.json"));
    }
}
