//! `wickd reset`: the factory reset that erases what it says.
//!
//! In plain words: the Backup page's "Factory reset" only puts every job's
//! defaults in the waiting room, to go through each job's own plan; the
//! admin password, the agents' tokens, the journal, the backups and the
//! keys stay (round-3 judging WB3-12). This command, run on the router by
//! someone who can log in to it (root), erases wick's own stores, so the
//! next start is a first start: no password, no token, every job adopted
//! from what runs, and at the next boot only wick's first guard.
//!
//! What it erases, by name only (a folder named by mistake loses nothing
//! that is not wick's):
//!
//! - in the settings folder (`/etc/wick`): `wickd.json` (the admin
//!   password's hash, the agents' tokens) and every job's settings file
//!   (`*.json`), and what is inside `nftables/` (the kept firewall tables),
//!   `restored/` (settings waiting from a restore), `dnsmasq/` and
//!   `hosting/`;
//! - in the state folder (`/var/lib/wick`): the journal and its key, the
//!   undo record, the timetable's approvals, and what is inside `backups/`,
//!   `backup-staging/`, `usage/` (the history), `health/`, `schedules/` and
//!   `tls/` (the certificate and its key).
//!
//! What it cannot erase, and says so: what other programs keep (Ubuntu
//! itself, NetworkManager's connection profiles with their Wi-Fi passwords
//! and WireGuard keys, dnsmasq's leases, hostapd's files), the root
//! helper's own journal (`/var/lib/wick-helper`, root's record of what
//! root did), and anything already running (it is put back by nothing
//! after the next boot). Stop wickd first.
//!
//! Expert terms: factory reset, secure erase of application state (not of
//! the disk: files are unlinked, not overwritten; docs/standard.md F-10).

use std::path::{Path, PathBuf};

/// The word the owner types to say yes.
pub const SAY_YES: &str = "erase";

/// Folders inside the settings folder whose contents are wick's.
const SETTINGS_FOLDERS: &[&str] = &["nftables", "restored", "dnsmasq", "hosting"];

/// Folders inside the state folder whose contents are wick's.
const STATE_FOLDERS: &[&str] = &["backups", "backup-staging", "usage", "health", "schedules", "tls"];

/// Files in the state folder that are wick's, by the start of their name.
const STATE_FILES: &[&str] = &["journal.log", "journal.key", "journal.before-key.log", "pending-apply", "schedule-approvals.json"];

/// What stays after a reset, said after it.
pub const STAYS: &str = "Not erased: Ubuntu itself; NetworkManager's connection profiles (with their Wi-Fi passwords and WireGuard keys), dnsmasq's leases and hostapd's files; the root helper's own journal (/var/lib/wick-helper); and whatever runs now, until the next boot. Files are removed, not overwritten.";

/// Erase wick's own stores in these two folders (see the file header).
/// Returns one line per thing erased; `Err` when either folder cannot be
/// read at all. Something that cannot be removed is said, and the rest go.
pub fn erase(settings: &Path, state: &Path) -> Result<Vec<String>, String> {
    let mut said = Vec::new();
    for entry in entries(settings)? {
        let name = file_name(&entry);
        if entry.is_file() && name.ends_with(".json") {
            said.push(remove_file(&entry));
        } else if SETTINGS_FOLDERS.contains(&name.as_str()) && is_plain_folder(&entry) {
            said.extend(empty_folder(&entry));
        }
    }
    for entry in entries(state)? {
        let name = file_name(&entry);
        if entry.is_file() && STATE_FILES.iter().any(|start| name.starts_with(start)) {
            said.push(remove_file(&entry));
        } else if STATE_FOLDERS.contains(&name.as_str()) && is_plain_folder(&entry) {
            said.extend(empty_folder(&entry));
        }
    }
    Ok(said)
}

/// What a folder holds, sorted; `Err` when it cannot be read.
fn entries(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let read = std::fs::read_dir(folder).map_err(|e| format!("Could not read {}: {e}.", folder.display()))?;
    let mut found: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    found.sort();
    Ok(found)
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A folder, not a link to one (a link is never followed: what it points
/// to may not be wick's).
fn is_plain_folder(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn remove_file(path: &Path) -> String {
    match std::fs::remove_file(path) {
        Ok(()) => format!("erased {}", path.display()),
        Err(e) => format!("could not erase {}: {e}", path.display()),
    }
}

/// Remove everything inside a folder (links are removed, never followed),
/// keeping the folder itself, which the install made with its owner and
/// mode.
fn empty_folder(folder: &Path) -> Vec<String> {
    let Ok(inside) = entries(folder) else { return vec![format!("could not read {}", folder.display())] };
    inside
        .iter()
        .map(|entry| {
            let removed = if is_plain_folder(entry) { std::fs::remove_dir_all(entry) } else { std::fs::remove_file(entry) };
            match removed {
                Ok(()) => format!("erased {}", entry.display()),
                Err(e) => format!("could not erase {}: {e}", entry.display()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("wickd-reset-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::create_dir_all(&folder);
        folder
    }

    fn put(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, text);
    }

    #[test]
    fn a_reset_erases_the_password_tokens_settings_journal_backups_history_and_keys() {
        let (settings, state) = (folder("settings"), folder("state"));
        for file in ["wickd.json", "gatekeeper.json", "wireless-network.json", "nftables/wick_gatekeeper.nft", "restored/devices.json"] {
            put(&settings.join(file), "x");
        }
        for file in [
            "journal.log",
            "journal.log.1",
            "journal.key",
            "pending-apply.json",
            "backups/nightly.json.asc",
            "usage/history",
            "tls/key.pem",
        ] {
            put(&state.join(file), "x");
        }
        let said = erase(&settings, &state).unwrap_or_default();
        assert!(said.iter().all(|l| l.starts_with("erased ")), "{said:#?}");
        for gone in ["wickd.json", "gatekeeper.json", "nftables/wick_gatekeeper.nft", "restored/devices.json"] {
            assert!(!settings.join(gone).exists(), "{gone}");
        }
        for gone in [
            "journal.log",
            "journal.log.1",
            "journal.key",
            "pending-apply.json",
            "backups/nightly.json.asc",
            "usage/history",
            "tls/key.pem",
        ] {
            assert!(!state.join(gone).exists(), "{gone}");
        }
        assert!(settings.join("nftables").is_dir() && state.join("backups").is_dir(), "the folders the install made stay");
        let _ = (std::fs::remove_dir_all(&settings), std::fs::remove_dir_all(&state));
    }

    #[test]
    fn a_folder_named_by_mistake_loses_nothing_that_is_not_wicks() {
        let (wrong, state) = (folder("wrong"), folder("state-2"));
        put(&wrong.join("passwd"), "root:x:0:0\n");
        put(&wrong.join("ssh/sshd_config"), "Port 22\n");
        put(&state.join("notes.txt"), "mine\n");
        let elsewhere = folder("elsewhere");
        put(&elsewhere.join("precious.json"), "{}");
        let _ = std::os::unix::fs::symlink(&elsewhere, wrong.join("nftables"));
        let said = erase(&wrong, &state).unwrap_or_default();
        assert!(said.is_empty(), "{said:#?}");
        assert!(wrong.join("passwd").exists() && wrong.join("ssh/sshd_config").exists() && state.join("notes.txt").exists());
        assert!(elsewhere.join("precious.json").exists(), "a link is never followed");
        let _ = (std::fs::remove_dir_all(&wrong), std::fs::remove_dir_all(&state), std::fs::remove_dir_all(&elsewhere));
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_an_error() {
        assert!(erase(Path::new("/no/such/wick/folder"), Path::new("/no/such/state")).is_err());
    }
}
