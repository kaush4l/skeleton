//! Writing wickd's own files (settings, the pending-apply record) so that a
//! power cut can never leave half a file.
//!
//! The steps, in the order that makes them safe: write the new content to a
//! fresh file in the same folder (created new, owner-only), flush it to the
//! disk, rename it over the old name (a rename is all-or-nothing), then
//! flush the folder so the rename itself is on the disk. A reader sees the
//! old file or the new one, never a mix. These files can hold secrets (the
//! Wi-Fi password is in its settings file), so they are mode 0600.
//!
//! This is for wickd's own state. Files a plan writes on the machine go
//! through the machine (`linux.rs`), which uses the same idea.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Write `text` to `path` atomically, readable by its owner only.
pub fn write_private(path: &Path, text: &str) -> Result<(), String> {
    let folder = path.parent().ok_or_else(|| format!("{} has no folder.", path.display()))?;
    fs::create_dir_all(folder).map_err(|e| format!("Could not make {}: {e}.", folder.display()))?;
    let mut fresh = path.as_os_str().to_owned();
    fresh.push(format!(".new-{}", std::process::id()));
    let fresh = std::path::PathBuf::from(fresh);
    let _ = fs::remove_file(&fresh);
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&fresh)
        .and_then(|mut file| file.write_all(text.as_bytes()).and_then(|()| file.sync_all()));
    if let Err(e) = written {
        let _ = fs::remove_file(&fresh);
        return Err(format!("Could not write {}: {e}.", path.display()));
    }
    fs::rename(&fresh, path).map_err(|e| format!("Could not put {} in place: {e}.", path.display()))?;
    File::open(folder).and_then(|dir| dir.sync_all()).map_err(|e| format!("Could not flush {}: {e}.", folder.display()))
}

/// Can wickd make and remove files in this folder (making it if needed)?
/// Checked at start, so a folder only root may write is found before an
/// apply needs it.
pub fn writable_folder(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| format!("Could not make {}: {e}.", folder.display()))?;
    let probe = folder.join(format!(".wickd-write-test-{}", std::process::id()));
    let _ = fs::remove_file(&probe);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&probe)
        .map_err(|e| format!("Could not write in {}: {e}.", folder.display()))?;
    fs::remove_file(&probe).map_err(|e| format!("Could not remove a file in {}: {e}.", folder.display()))
}

/// Read a file of wickd's own, at most `limit` bytes. `Ok(None)` when it
/// does not exist.
pub fn read_own(path: &Path, limit: u64) -> Result<Option<String>, String> {
    match fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Could not read {}: {e}.", path.display())),
        Ok(meta) if meta.len() > limit => return Err(format!("{} is larger than wickd reads ({limit} bytes).", path.display())),
        Ok(_) => {}
    }
    fs::read_to_string(path).map(Some).map_err(|e| format!("Could not read {}: {e}.", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_written_file_is_whole_and_owner_only() {
        let folder = std::env::temp_dir().join(format!("wick-files-test-{}", std::process::id()));
        let path = folder.join("settings.json");
        assert!(write_private(&path, "{\"a\": 1}").is_ok());
        assert!(write_private(&path, "{\"a\": 2}").is_ok());
        assert_eq!(read_own(&path, 1024), Ok(Some("{\"a\": 2}".to_string())));
        let mode = fs::metadata(&path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        assert_eq!(mode, 0o600);
        assert_eq!(fs::read_dir(&folder).map(|d| d.count()).unwrap_or(0), 1, "no temporary file is left behind");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_folder_wickd_cannot_write_is_found_at_once() {
        let folder = std::env::temp_dir().join(format!("wick-files-writable-{}", std::process::id()));
        assert!(writable_folder(&folder).is_ok());
        assert!(fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).is_ok());
        assert!(writable_folder(&folder).is_err_and(|e| e.contains("Could not write")));
        let _ = fs::set_permissions(&folder, fs::Permissions::from_mode(0o700));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_missing_file_is_none_and_a_huge_one_is_refused() {
        assert_eq!(read_own(Path::new("/nonexistent/wick"), 10), Ok(None));
        let folder = std::env::temp_dir().join(format!("wick-files-big-{}", std::process::id()));
        let path = folder.join("big.json");
        assert!(write_private(&path, &"x".repeat(100)).is_ok());
        assert!(read_own(&path, 10).is_err());
        let _ = fs::remove_dir_all(&folder);
    }
}
