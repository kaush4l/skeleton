//! `wickd.json`: the server's own settings, and its parameters.
//!
//! It lives in the settings folder (`/etc/wick` on the board), next to one
//! JSON file per job. It holds where to listen, the mode (observe or apply),
//! the admin password's hash, the MCP token's hash and what that token may
//! do, the privilege prefix for changing commands, and the server's
//! parameters. Every key is optional; an unknown key is an error (a typo must
//! not be quietly ignored). Because it holds hashes, wickd refuses to start
//! when other users could read it, and writes it owner-only.
//!
//! Agents (MCP) cannot change this file: no tool writes it. Only a person on
//! the router, with `wickd password` or `wickd token` or an editor, can.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use wick_core::{Impact, Parameter, Tuning, KEEP_WINDOW};
use wick_router::files::{read_own, write_private};
use wick_router::machine::{ANSWER_LIMIT, TIME_LIMIT};

/// The most `wickd.json` may be.
const LONGEST_CONFIG: u64 = 64 * 1024;

pub const REQUEST_LIMIT: Parameter = Parameter {
    key: "request_limit_kib",
    label: "Largest request",
    help: "The most a form post or an MCP request may carry. Larger ones are refused before they are read.",
    unit: "KiB",
    default: 64,
    min: 4,
    max: 1_024,
};

pub const SESSION_IDLE: Parameter = Parameter {
    key: "session_idle_minutes",
    label: "Log out after idle",
    help: "A login ends after this long without a request.",
    unit: "minutes",
    default: 30,
    min: 5,
    max: 1_440,
};

pub const SESSION_LONGEST: Parameter = Parameter {
    key: "session_longest_hours",
    label: "Longest login",
    help: "A login ends after this long, however busy.",
    unit: "hours",
    default: 12,
    min: 1,
    max: 168,
};

pub const MOST_SESSIONS: Parameter = Parameter {
    key: "most_sessions",
    label: "Most logins at once",
    help: "How many logins may be open at the same time; the oldest ends when a new one starts.",
    unit: "logins",
    default: 16,
    min: 1,
    max: 256,
};

pub const LOGIN_TRIES: Parameter = Parameter {
    key: "login_tries",
    label: "Wrong passwords before a pause",
    help: "After this many wrong passwords in a row, logins pause; each further wrong one doubles the pause.",
    unit: "tries",
    default: 5,
    min: 3,
    max: 100,
};

pub const LOGIN_PAUSE: Parameter = Parameter {
    key: "login_pause_seconds",
    label: "First login pause",
    help: "How long logins pause after too many wrong passwords. It doubles each time, up to an hour, and the right password works again after it.",
    unit: "seconds",
    default: 60,
    min: 10,
    max: 3_600,
};

pub const PLAN_LIFETIME: Parameter = Parameter {
    key: "plan_lifetime_minutes",
    label: "How long a plan stays valid",
    help: "A plan shown longer ago than this cannot be applied: the machine may have changed. Check again to make a fresh one.",
    unit: "minutes",
    default: 15,
    min: 1,
    max: 1_440,
};

pub const MOST_PLANS: Parameter = Parameter {
    key: "most_plans",
    label: "Most plans kept",
    help: "How many shown plans are kept for Apply; the oldest is forgotten first.",
    unit: "plans",
    default: 32,
    min: 4,
    max: 256,
};

pub const MCP_CALLS: Parameter = Parameter {
    key: "mcp_calls_per_minute",
    label: "Most agent calls per minute",
    help: "How many MCP requests an agent may make in a minute; more are refused until the minute is over.",
    unit: "calls",
    default: 60,
    min: 1,
    max: 6_000,
};

pub const MOST_CONNECTIONS: Parameter = Parameter {
    key: "most_connections",
    label: "Most connections at once",
    help: "How many browser or agent connections wickd serves at the same time (per worker).",
    unit: "connections",
    default: 64,
    min: 8,
    max: 4_096,
};

pub const WORKERS: Parameter = Parameter {
    key: "workers",
    label: "Worker threads",
    help: "How many threads answer requests. One is plenty for a home router and keeps memory small.",
    unit: "threads",
    default: 1,
    min: 1,
    max: 16,
};

pub const LOOK_CACHE: Parameter = Parameter {
    key: "look_cache_seconds",
    label: "Reuse a look for",
    help: "A page, the API and MCP reuse what was read from the machine this recently, so one page does not run the same command twice. 0 reads fresh every time.",
    unit: "seconds",
    default: 2,
    min: 0,
    max: 60,
};

/// Every server parameter.
pub const PARAMETERS: &[Parameter] = &[
    KEEP_WINDOW,
    TIME_LIMIT,
    ANSWER_LIMIT,
    REQUEST_LIMIT,
    SESSION_IDLE,
    SESSION_LONGEST,
    MOST_SESSIONS,
    LOGIN_TRIES,
    LOGIN_PAUSE,
    PLAN_LIFETIME,
    MOST_PLANS,
    MCP_CALLS,
    MOST_CONNECTIONS,
    WORKERS,
    LOOK_CACHE,
];

/// Observe (look and plan only) or apply (plans may run).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Observe,
    Apply,
}

/// What the MCP token may do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// Look only.
    Read,
    /// Look and propose.
    Plan,
    /// Look, propose, apply (within its autonomy), keep its own, undo.
    #[default]
    Apply,
}

/// Which plans the MCP token may apply without the owner's approval.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Autonomy {
    /// Every plan waits for the owner.
    None,
    /// Low-impact plans run; high-impact ones wait for the owner (the
    /// default, docs/standard.md D-07).
    #[default]
    Low,
}

impl Autonomy {
    pub fn allows(self, impact: Impact) -> bool {
        matches!((self, impact), (Autonomy::Low, Impact::Low))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Addresses to listen on; see `listen.rs` for which are allowed.
    #[serde(default)]
    pub listen: Vec<String>,
    #[serde(default)]
    pub mode: Mode,
    /// Names browsers may use for the router (`router.lan`), on top of the
    /// listen addresses. Requests for any other name are refused (DNS
    /// rebinding defence).
    #[serde(default)]
    pub hostnames: Vec<String>,
    #[serde(default)]
    pub admin_password_hash: Option<String>,
    #[serde(default)]
    pub mcp_token_hash: Option<String>,
    #[serde(default)]
    pub mcp_scope: Scope,
    #[serde(default)]
    pub mcp_autonomy: Autonomy,
    /// Put before every changing command, e.g. `["sudo", "-n"]`.
    #[serde(default)]
    pub privilege: Vec<String>,
    /// Folder for the journal and the pending-apply record.
    #[serde(default)]
    pub state: Option<PathBuf>,
    /// The layout pages start in: `tabs`, `sidebar` or `simple`.
    #[serde(default)]
    pub layout: Option<String>,
    /// Server parameter values that differ from their defaults.
    #[serde(default)]
    pub tuning: Tuning,
}

impl Config {
    /// Read `wickd.json` from the settings folder. A missing file means
    /// every default (no password: login is impossible until one is set).
    pub fn load(folder: &Path) -> Result<Config, String> {
        let path = folder.join("wickd.json");
        let Some(text) = read_own(&path, LONGEST_CONFIG)? else { return Ok(Config::default()) };
        let mode = std::fs::metadata(&path).map(|m| m.permissions().mode() & 0o077).unwrap_or(0);
        if mode != 0 {
            return Err(format!(
                "{} can be read by other users of this machine, and it holds password hashes. Run: chmod 600 {}",
                path.display(),
                path.display()
            ));
        }
        let config: Config = serde_json::from_str(&text).map_err(|e| format!("{}: {e}.", path.display()))?;
        if let Some(problem) = config.tuning.check(PARAMETERS).first() {
            return Err(format!("{}: {}", path.display(), problem.says));
        }
        Ok(config)
    }

    pub fn get(&self, parameter: &Parameter) -> i64 {
        self.tuning.get(parameter)
    }
}

/// Set one top-level key of `wickd.json` (creating the file if needed),
/// keeping every other key as it was. Written owner-only, atomically.
pub fn set_key(folder: &Path, key: &str, value: serde_json::Value) -> Result<PathBuf, String> {
    let path = folder.join("wickd.json");
    let mut object = match read_own(&path, LONGEST_CONFIG)? {
        Some(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => return Err(format!("{} is not a JSON object; fix it by hand first.", path.display())),
        },
        None => serde_json::Map::new(),
    };
    object.insert(key.to_string(), value);
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(object))
        .map_err(|e| format!("Could not write {}: {e}.", path.display()))?;
    write_private(&path, &(text + "\n"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("wickd-config-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn no_file_means_defaults_and_no_password() {
        let config = Config::load(&folder("none"));
        assert!(config.as_ref().is_ok_and(|c| c.admin_password_hash.is_none() && c.mode == Mode::Observe));
    }

    #[test]
    fn a_typo_in_a_key_is_an_error() {
        let dir = folder("typo");
        assert!(set_key(&dir, "mdoe", serde_json::json!("apply")).is_ok());
        assert!(Config::load(&dir).is_err_and(|e| e.contains("mdoe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_others_can_read_is_refused() {
        let dir = folder("open");
        assert!(set_key(&dir, "mode", serde_json::json!("apply")).is_ok());
        let path = dir.join("wickd.json");
        assert!(std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).is_ok());
        assert!(Config::load(&dir).is_err_and(|e| e.contains("chmod 600")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn setting_a_key_keeps_the_others() {
        let dir = folder("keep");
        assert!(set_key(&dir, "mode", serde_json::json!("apply")).is_ok());
        assert!(set_key(&dir, "admin_password_hash", serde_json::json!("$argon2id$x")).is_ok());
        let config = Config::load(&dir).unwrap_or_default();
        assert_eq!(config.mode, Mode::Apply);
        assert_eq!(config.admin_password_hash.as_deref(), Some("$argon2id$x"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn agents_may_apply_only_low_impact_plans_by_default() {
        assert!(Autonomy::default().allows(Impact::Low));
        assert!(!Autonomy::default().allows(Impact::High));
        assert!(!Autonomy::None.allows(Impact::Low));
    }
}
