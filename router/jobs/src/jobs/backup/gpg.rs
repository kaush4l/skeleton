//! The gpg way of making backups: every copy sealed with a passphrase.
//!
//! In plain words: the copy of the settings is locked with a passphrase you
//! choose, like a diary with a lock. Everything is inside, the Wi-Fi
//! password too, and without the passphrase nobody can read it. Forget the
//! passphrase and the copy is lost. The locked copy is written as letters
//! and digits, so the page can show it for you to keep on your own
//! computer.
//!
//! Expert terms: OpenPGP symmetric encryption with GnuPG
//! (`gpg --symmetric --cipher-algo AES256 --armor`): a key is derived from
//! the passphrase (iterated and salted S2K) and the data is encrypted in an
//! integrity-protected packet, so a changed byte makes decryption fail
//! instead of giving altered settings; `--armor` writes it as ASCII armour
//! (base64 lines between `BEGIN PGP MESSAGE` and `END PGP MESSAGE`). RFC
//! 9580 is the current OpenPGP standard.
//!
//! What is read: what the job reads (every job's settings file, the list of
//! copies, the clock, an opened copy, restored settings, a copy to show).
//! Nothing of its own.
//!
//! What Apply does:
//!
//! - Make a backup: make the backups folder and the staging folder
//!   owner-only; write the passphrase and the plain copy into the staging
//!   folder (both owner-only, and the plan shows neither); seal the copy
//!   with `gpg` as `<name>.json.asc`, reading the passphrase from its file
//!   (never from the command line, where other users could read it);
//!   remove both staging files. Undo removes the sealed copy and both
//!   staging files.
//! - Open a backup: write the passphrase into the staging folder, unseal
//!   the copy into `restore.json` there, remove the passphrase. A copy
//!   sealed before copies were armoured (`<name>.json.gpg`) opens the same
//!   way. A plain copy is copied there instead. Undo removes what was
//!   written.
//! - Add a pasted backup, restore, close and forget: the job's steps (see
//!   `mod.rs`).
//!
//! The passphrase is this way's own setting, typed for one plan and never
//! stored anywhere: not in `backup.json`, not in the journal, not on the
//! plan page.

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answers, Change, Changes, Command, Field, FieldKind, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{
    Backup, BackupName, Kept, Kind, Seen, Settings, Task, BACKUPS_FOLDER, HOLD_OPENED, MAKE_BACKUPS_FOLDER, MAKE_RESTORED_FOLDER,
    MAKE_STAGING_FOLDER, OPENED, OPEN_PLAIN, READS, SHORTEST_PASSPHRASE, STAGING_FOLDER, WRITE_PLAIN, WRITE_RESTORED, WRITE_SEALED_TEXT,
};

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
    trade_off: "Every secret is in the copy, sealed with a passphrase (AES-256), so a restore can bring everything back; forget the passphrase and the copy cannot be opened by anyone, and it needs the gpg program.",
    reads: READS,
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
        Change::high(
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
                    "--armor",
                    "--output",
                    "/var/lib/wick/backups/*.json.asc",
                    PLAIN_COPY,
                ],
            },
            "seals every secret (Wi-Fi passwords, the PPPoE login, tokens) into a copy with the passphrase given: whoever knows it reads them all, so the owner approves it (round-3 judging WB3-04)",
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
                    "/var/lib/wick/backups/*.json.asc",
                ],
            },
            "unseals a copy into the private staging folder so the page can check it; nothing the router uses reads it",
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
            "unseals a copy made before copies were written as text into the private staging folder; nothing the router uses reads it",
        ),
        OPEN_PLAIN,
        HOLD_OPENED,
        WRITE_PLAIN,
        WRITE_SEALED_TEXT,
        MAKE_RESTORED_FOLDER,
        WRITE_RESTORED,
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
    // Round-3 CD3-01: said, not built (integration record).
    const WHY_NO_HANDOVER: &'static str = "neither way keeps anything running: a copy is made only when you ask, so nothing on the router moves. A sealed copy is the safer one, so wick uses this way from its first start wherever gpg is installed; plain copies (secrets left out) are made where it is not.";

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &Own, _seen: &Seen, _facts: &()) -> Vec<Look> {
        super::looks()
    }

    fn see(&self, settings: &Settings, _own: &Own, answers: &Answers) -> (Seen, ()) {
        let mut seen = super::see_files(settings, answers);
        seen.seals = true;
        seen.source = super::read_from();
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
        let sealed = |name| seen.kept.iter().flatten().any(|k| Some(&k.name) == name && k.kind.sealed());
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
            Task::Save => new.name.as_ref().map(|name| save_step(name, own, seen)),
            Task::BringIn => new.name.as_ref().zip(new.pasted.as_ref()).map(|(name, pasted)| super::bring_in_step(name, pasted)),
            Task::Open => {
                let kept = seen.kept.iter().flatten().find(|k| Some(&k.name) == new.name.as_ref());
                kept.map(|kept| match kept.kind {
                    Kind::SealedText | Kind::Sealed => open_sealed_step(&kept.path(), own),
                    Kind::Plain => super::plain::open_step(&kept.path()),
                })
            }
            Task::Restore => super::restore_step(seen),
            Task::Close => Some(super::close_step()),
            Task::Forget => super::forget_step(seen),
            Task::Reset => super::reset_step(seen),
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

/// Seal a new copy, as text. The plain copy and the passphrase only ever
/// exist in the owner-only staging folder, for the length of this step.
fn save_step(name: &BackupName, own: &Own, seen: &Seen) -> Step {
    let sealed = Kept { name: name.clone(), kind: Kind::SealedText };
    let copy = super::archive::make_copy(seen, None);
    Step::new(format!("Seal a copy of the settings of {} jobs as {}", seen.files.len(), sealed.file()))
        .run(Command::program("install", &["-d", "-m", "700", BACKUPS_FOLDER]))
        .run(Command::program("install", &["-d", "-m", "700", STAGING_FOLDER]))
        .run(passphrase_file(own))
        .run(Command::write_file(PLAIN_COPY, copy.clone()).hiding(&copy))
        .run(gpg(&["--symmetric", "--cipher-algo", "AES256", "--armor", "--output", &sealed.path(), PLAIN_COPY]))
        .run(Command::remove_file(PLAIN_COPY))
        .run(Command::remove_file(PASSPHRASE_FILE))
        .undo(Command::remove_file(&sealed.path()))
        .undo(Command::remove_file(PASSPHRASE_FILE))
        .undo(Command::remove_file(PLAIN_COPY))
        // High impact is about the secrets, not the network: say both, so
        // the rating and the notice agree (UI-29).
        .notice("Nothing anyone uses changes, but the copy holds every secret (Wi-Fi passwords, the PPPoE login, tokens): whoever has it and the passphrase reads them all. That is why it is high impact: your password is asked again, and an agent's copy waits for your approval. Without the passphrase nobody can open it, not even you.")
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

    use super::super::tests::{board_with_settings, forms, kept_wifi, looked, propose, WICKD};
    use super::*;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use serde_json::{json, Value};
    use wick_core::{Impact, Proposal};

    const PHRASE: &str = "copper kettle river lamp";

    fn board() -> Simulated {
        board_with_settings(Simulated::new())
    }

    fn shorts(commands: &[Command]) -> Vec<String> {
        commands.iter().map(Command::short).collect()
    }

    fn save(concept: &crate::concept::Concept) -> Proposal {
        propose(concept, &[("task", "save"), ("name", "2026-12-01"), ("passphrase", PHRASE), ("passphrase_again", PHRASE)])
    }

    /// An opened copy (synthetic, as `gpg --decrypt` would leave it) holding
    /// the board's kept Wi-Fi settings changed by `change`, and its devices
    /// settings as they are.
    fn opened_wifi(board: &Simulated, change: impl Fn(&mut Value)) {
        let mut wifi = kept_wifi(board);
        change(&mut wifi);
        let devices: Value = serde_json::from_str(&board.file("/etc/wick/devices.json").unwrap_or_default()).unwrap_or_default();
        let copy = json!({ "format": "wick-backup", "version": 1, "made": "2026-11-30T22:00:00Z", "files": { "wireless-network": wifi, "devices": devices } });
        let _ = board.run(&WAY, &Command::write_file(OPENED, copy.to_string()));
    }

    /// Run a plan's commands on the board, as the applier would.
    fn apply(board: &Simulated, proposal: &Proposal) {
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(board.run(&WAY, command).is_ok(), "{}", command.short());
        }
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
    fn making_a_backup_seals_it_as_text_with_the_passphrase_from_a_file_and_waits_for_the_owner() {
        let proposal = save(&looked(&board()));
        let step = &proposal.plan().steps[0];
        assert_eq!(step.says, "Seal a copy of the settings of 2 jobs as 2026-12-01.json.asc");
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
                "gpg --batch --yes --pinentry-mode loopback --passphrase-file /var/lib/wick/backup-staging/passphrase --symmetric --cipher-algo AES256 --armor --output /var/lib/wick/backups/2026-12-01.json.asc /var/lib/wick/backup-staging/settings.json",
                "remove /var/lib/wick/backup-staging/settings.json",
                "remove /var/lib/wick/backup-staging/passphrase",
            ]
        );
        assert_eq!(
            shorts(&step.undo),
            [
                "remove /var/lib/wick/backups/2026-12-01.json.asc",
                "remove /var/lib/wick/backup-staging/passphrase",
                "remove /var/lib/wick/backup-staging/settings.json"
            ]
        );
        assert_eq!(step.impact(), Impact::High, "every secret, sealed with a passphrase the proposer chose (WB3-04)");
        assert_eq!(proposal.impact(), Impact::High, "so an agent's sealed backup waits for the owner's approval");
    }

    /// Sealing stays high impact (WB3-04: it hands every secret to whoever
    /// knows the passphrase), so the step must say that, not only that
    /// nothing in use changes (UI-29).
    #[test]
    fn a_sealed_backup_says_why_it_is_high_impact_beside_saying_nothing_in_use_changes() {
        let proposal = save(&looked(&board()));
        let notice = proposal.plan().steps[0].notice.clone().unwrap_or_default();
        assert_eq!(proposal.impact(), Impact::High);
        assert!(notice.contains("Nothing anyone uses changes"), "{notice}");
        assert!(notice.contains("every secret") && notice.contains("your password"), "the notice says why it is high: {notice}");
        // UI-39: the step's own impact words give its own reason, not the
        // general "could cut someone off".
        let words = proposal.plan().steps[0].impact_words();
        assert!(words.starts_with("high impact: it seals every secret") && !words.contains("cut someone off"), "{words}");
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
        let _ = board.run(&WICKD, &Command::write_file("/var/lib/wick/backups/nightly.json.asc", "sealed (synthetic)"));
        let _ = board.run(&WICKD, &Command::write_file("/var/lib/wick/backups/older.json.gpg", "sealed as bytes (synthetic)"));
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
                "gpg --batch --yes --pinentry-mode loopback --passphrase-file /var/lib/wick/backup-staging/passphrase --decrypt --output /var/lib/wick/backup-staging/restore.json /var/lib/wick/backups/nightly.json.asc",
                "remove /var/lib/wick/backup-staging/passphrase",
            ]
        );
        assert_eq!(
            shorts(&step.undo),
            ["remove /var/lib/wick/backup-staging/restore.json", "remove /var/lib/wick/backup-staging/passphrase"]
        );
        assert_eq!(proposal.impact(), Impact::Low);
        let older = propose(&concept, &[("task", "open"), ("name", "older"), ("passphrase", PHRASE)]);
        assert!(older.is_ready(), "a copy sealed before copies were armoured still opens: {:?}", older.problems());
        assert!(shorts(&older.plan().steps[0].commands)[2].ends_with("/var/lib/wick/backups/older.json.gpg"));
    }

    #[test]
    fn the_opened_backup_shows_what_it_would_change_with_secrets_hidden() {
        let board = board();
        opened_wifi(&board, |wifi| {
            wifi["settings"]["channel"] = Value::from(36);
            wifi["settings"]["password"] = Value::from("another-passphrase");
        });
        let page = looked(&board).page().labels().join("\n");
        assert!(page.contains("made 2026-11-30T22:00:00Z"), "{page}");
        assert!(page.contains("settings.channel") && page.contains("149") && page.contains("36"));
        assert!(page.contains("settings.password") && page.contains("(hidden)"));
        assert!(page.contains("the same as kept"), "the devices settings are already the same");
        assert!(!page.contains("another-passphrase") && !page.contains("example-passphrase"));
    }

    #[test]
    fn restoring_leaves_each_differing_job_in_the_waiting_room_and_never_writes_kept_settings() {
        let board = board();
        opened_wifi(&board, |wifi| {
            wifi["settings"]["channel"] = Value::from(36);
            wifi["settings"]["password"] = Value::from("another-passphrase");
        });
        let proposal = propose(&looked(&board), &[("task", "restore")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(
            shorts(&step.commands),
            [
                "install -d -m 700 /etc/wick/restored",
                &format!("write /etc/wick/restored/wireless-network.json ({} lines)", step.commands[1].shown().lines().count() - 1),
                "remove /var/lib/wick/backup-staging/restore.json",
            ]
        );
        let written = step.commands[1].shown();
        assert!(written.contains("\"channel\": 36"), "the rest of the file is shown: {written}");
        assert!(written.contains("\"password\": \"(hidden)\"") && !written.contains("another-passphrase"), "{written}");
        assert!(step.commands[1].holds_a_secret(), "a file with a secret is written owner-only");
        for command in step.commands.iter().chain(&step.undo) {
            let kept_file = matches!(command, Command::WriteFile { path, .. } if !path.starts_with("/etc/wick/restored/"))
                && command.short().starts_with("write /etc/wick/");
            assert!(!kept_file, "a restore never writes a kept settings file: {}", command.short());
        }
        assert_eq!(proposal.impact(), Impact::Low, "nothing in use changes, so an agent's restore needs no approval either");
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("now or at the next start")));
    }

    #[test]
    fn after_a_restore_the_settings_a_boot_would_put_back_are_the_ones_kept_before() {
        let board = board();
        let kept_before = board.file("/etc/wick/wireless-network.json");
        opened_wifi(&board, |wifi| wifi["settings"]["channel"] = Value::from(36));
        apply(&board, &propose(&looked(&board), &[("task", "restore")]));
        assert_eq!(board.file("/etc/wick/wireless-network.json"), kept_before, "wickd apply-kept reads only this file");
        assert!(board.file("/etc/wick/restored/wireless-network.json").is_some_and(|f| f.contains("\"channel\": 36")));
        assert_eq!(board.file(OPENED), None);
    }

    #[test]
    fn restored_settings_go_through_their_own_jobs_plan() {
        let board = board();
        opened_wifi(&board, |wifi| wifi["settings"]["channel"] = Value::from(36));
        apply(&board, &propose(&looked(&board), &[("task", "restore")]));
        let backup = looked(&board);
        let page = backup.page();
        let text = page.labels().join("\n");
        assert!(text.contains("Restored settings waiting for their plans") && text.contains("Check the plan for Wireless network"));
        let found = forms(&page);
        let (job, fields) = found.iter().find(|(job, _)| job == "wireless-network").cloned().unwrap_or_default();
        assert_eq!(job, "wireless-network");
        assert_eq!(fields.iter().map(|f| (f.key.as_str(), f.value.as_str())).collect::<Vec<_>>(), [("channel", "36")]);
        // The owner sends that form: the Wi-Fi job plans it as if typed.
        let mut wifi = crate::jobs::wireless_network::concept();
        wifi.probe(&|thing| board.has(thing));
        let _ = wifi.load(&board.file("/etc/wick/wireless-network.json").unwrap_or_default());
        wifi.look(&mut |way, look| board.look(way, look));
        let typed: Vec<(String, String)> = fields.into_iter().map(|f| (f.key, f.value)).collect();
        let planned = wifi.propose(&typed);
        assert!(planned.is_ready(), "{:?}", planned.problems());
        assert!(planned.settings().contains("\"channel\": 36") && planned.settings().contains("example-passphrase"));
        assert!(!planned.plan().is_empty() && planned.impact() == Impact::High, "the Wi-Fi job rates its own plan");
    }

    #[test]
    fn a_second_restore_replaces_what_the_first_one_left_and_forgetting_clears_it() {
        let board = board();
        opened_wifi(&board, |wifi| wifi["settings"]["channel"] = Value::from(36));
        apply(&board, &propose(&looked(&board), &[("task", "restore")]));
        opened_wifi(&board, |_| {});
        let again = propose(&looked(&board), &[("task", "restore")]);
        assert_eq!(
            shorts(&again.plan().steps[0].commands),
            [
                "install -d -m 700 /etc/wick/restored",
                "remove /etc/wick/restored/wireless-network.json",
                "remove /var/lib/wick/backup-staging/restore.json"
            ],
            "the new backup holds the settings kept now, so nothing is left waiting"
        );
        let forget = propose(&looked(&board), &[("task", "forget")]);
        assert_eq!(shorts(&forget.plan().steps[0].commands), ["remove /etc/wick/restored/wireless-network.json"]);
        assert_eq!(forget.impact(), Impact::Low);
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
        let _ = board.run(&WICKD, &Command::write_file("/var/lib/wick/backups/nightly.json.asc", "sealed (synthetic)"));
        let text = looked(&board).page().labels().join("\n");
        assert!(text.contains("Backups kept on this router (1 of at most 10)") && text.contains("sealed with a passphrase"));
        assert!(text.contains("the settings of 2 jobs: wireless-network, devices"));
        assert!(text.contains("Never in a backup and never restored: wickd.json"));
    }

    #[test]
    fn a_pasted_sealed_backup_is_kept_with_the_others() {
        let pasted = "-----BEGIN PGP MESSAGE-----\njA0ECQMC\n=AbCd\n-----END PGP MESSAGE-----";
        let proposal = propose(&looked(&board()), &[("task", "add-pasted"), ("name", "from-laptop"), ("pasted", pasted)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(
            step.commands.iter().map(Command::shown).collect::<Vec<_>>(),
            [
                "install -d -m 700 /var/lib/wick/backups",
                "write /var/lib/wick/backups/from-laptop.json.asc:\n-----BEGIN PGP MESSAGE-----\n\njA0ECQMC\n=AbCd\n-----END PGP MESSAGE-----\n"
            ]
        );
        assert_eq!(proposal.impact(), Impact::Low);
        assert!(!proposal.settings().contains("PGP"), "a pasted copy is never stored in the settings");
    }

    #[test]
    fn a_kept_backup_is_pointed_to_by_the_owners_download_link_and_its_text_is_never_on_the_page() {
        let board = board();
        let armoured = "-----BEGIN PGP MESSAGE-----\n\njA0ECQMC\n-----END PGP MESSAGE-----\n";
        let _ = board.run(&WICKD, &Command::write_file("/var/lib/wick/backups/nightly.json.asc", armoured));
        let concept = looked(&board);
        let chosen = propose(&concept, &[("shown", "nightly")]);
        assert!(chosen.is_ready() && chosen.plan().is_empty(), "showing runs nothing: {:?}", chosen.problems());
        assert!(chosen.settings().contains("\"shown\": \"nightly\""));
        let mut concept = looked(&board);
        assert!(concept.load(chosen.settings()).is_ok());
        concept.look(&mut |way, look| board.look(way, look));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("nightly.json.asc downloads as a file") && text.contains("(/backups/nightly)"), "{text}");
        assert!(!text.contains("jA0ECQMC") && !text.contains("BEGIN PGP"), "an agent's look reads this page: {text}");
    }
}
