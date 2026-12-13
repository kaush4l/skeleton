//! `wickd.json`: the server's own settings, and its parameters.
//!
//! It lives in the settings folder (`/etc/wick` on the board), next to one
//! JSON file per job. It holds where to listen, the mode (observe or apply),
//! the admin password's hash, the MCP token's hash and what that token may
//! do, the root helper's socket (when wickd runs unprivileged, `helper.rs`),
//! and the server's parameters. Every key is optional; an unknown key is an error (a typo must
//! not be quietly ignored). Because it holds hashes, wickd refuses to start
//! when other users could read it, and writes it owner-only.
//!
//! Agents (MCP) cannot change this file: no tool writes it. Only the owner
//! can: on the router with `wickd password`, `wickd token` or an editor, or
//! logged in on the Admin access page, with the password asked again
//! (`account.rs`).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wick_core::state;
use wick_core::{Impact, Parameter, Tuning, KEEP_WINDOW};
use wick_router::files::{read_own, write_private};
use wick_router::journal::{JOURNAL_KEEP_DAYS, JOURNAL_KEPT, JOURNAL_MOST};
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

pub const BODY_TIMEOUT: Parameter = Parameter {
    key: "body_timeout_seconds",
    label: "Time to send a request's body",
    help: "A form post or an MCP request whose body has not arrived whole this long after its headers did is refused, so a sender that trickles its body cannot hold a connection.",
    unit: "seconds",
    default: 5,
    min: 1,
    max: 60,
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
    help: "How long logins pause after too many wrong passwords. It doubles each time, up to the longest pause, and the right password works again after it.",
    unit: "seconds",
    default: 60,
    min: 10,
    max: 3_600,
};

pub const LOGIN_PAUSE_MOST: Parameter = Parameter {
    key: "login_pause_most_seconds",
    label: "Longest login pause",
    help: "The doubling login pause stops growing here, so nobody can lock the owner out for longer.",
    unit: "seconds",
    default: 3_600,
    min: 60,
    max: 86_400,
};

pub const LOGIN_ATTEMPTS_ALL: Parameter = Parameter {
    key: "login_attempts_per_minute",
    label: "Login attempts per minute, from everywhere",
    help: "How many password checks wickd does in a minute for all addresses that guessed wrong, together, and as many again for addresses that have not. More wait for the next minute, so a crowd of addresses cannot guess faster than one, and a guesser cannot keep the owner out: an address the right password came from is not held by either.",
    unit: "attempts",
    default: 20,
    min: 3,
    max: 600,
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
    help: "How many shown plans each asker (the owner, each agent token) keeps for Apply. A newer plan for the same job replaces that asker's older one; past this number the asker's own oldest is forgotten first.",
    unit: "plans",
    default: 32,
    min: 4,
    max: 256,
};

pub const MCP_CALLS: Parameter = Parameter {
    key: "mcp_calls_per_minute",
    label: "Most agent calls per minute",
    help: "How many MCP and API requests the token may make in a minute, and how many any one address may send; more are refused until the minute is over. Requests without the right token count only against their own address.",
    unit: "calls",
    default: 60,
    min: 1,
    max: 6_000,
};

pub const AGENT_PAUSE: Parameter = Parameter {
    key: "agent_apply_pause_seconds",
    label: "Pause between an agent's changes",
    help: "After an agent's change ends (kept or undone), how long before the agent may apply another. One change at a time, and never a quick loop of them.",
    unit: "seconds",
    default: 300,
    min: 0,
    max: 86_400,
};

pub const MOST_CONNECTIONS: Parameter = Parameter {
    key: "most_connections",
    label: "Most connections at once",
    help: "How many browser or agent connections wickd serves at the same time (per worker).",
    unit: "connections",
    default: 256,
    min: 8,
    max: 4_096,
};

pub const CONNECTIONS_PER_ADDRESS: Parameter = Parameter {
    key: "connections_per_address",
    label: "Most connections from one address",
    help: "How many connections one address may hold open at once. More are closed as soon as they open, so one device cannot use up every connection.",
    unit: "connections",
    default: 8,
    min: 1,
    max: 256,
};

pub const CONNECTIONS_KEPT_FREE: Parameter = Parameter {
    key: "connections_kept_free",
    label: "Connections kept for newcomers",
    help: "The last places under Most connections at once, kept for addresses that hold no connection yet. One device that keeps reopening connections it never reads then cannot keep every other device off the pages. It must leave at least two places under Most connections at once; wickd does not start otherwise.",
    unit: "connections",
    default: 4,
    min: 1,
    max: 64,
};

pub const REQUEST_TIMEOUT: Parameter = Parameter {
    key: "request_timeout_seconds",
    label: "Time to send a request",
    help: "A connection that has not sent a whole request (its first line and headers) this long after it opened is closed.",
    unit: "seconds",
    default: 3,
    min: 1,
    max: 60,
};

pub const DISCONNECT_TIMEOUT: Parameter = Parameter {
    key: "disconnect_timeout_seconds",
    label: "Time to say goodbye",
    help: "How long a closing connection may take to finish before it is cut.",
    unit: "seconds",
    default: 2,
    min: 1,
    max: 60,
};

pub const KEEP_ALIVE: Parameter = Parameter {
    key: "keep_alive_seconds",
    label: "Idle connection kept for",
    help: "How long an idle connection is kept open for the next request.",
    unit: "seconds",
    default: 5,
    min: 1,
    max: 300,
};

pub const REAUTH_WINDOW: Parameter = Parameter {
    key: "reauth_window_minutes",
    label: "Password asked again after",
    help: "Applying a high-impact change from a page asks for the password again unless the login (or the last time the password was given) is at most this old (docs/standard.md C-12).",
    unit: "minutes",
    default: 5,
    min: 1,
    max: 60,
};

pub const MOST_TOKENS: Parameter = Parameter {
    key: "most_tokens",
    label: "Most agent tokens",
    help: "How many MCP tokens may exist at once. Each is checked against its hash, so fewer is faster and safer.",
    unit: "tokens",
    default: 8,
    min: 1,
    max: 32,
};

pub const LOGINS_SHOWN: Parameter = Parameter {
    key: "login_lines_shown",
    label: "Login lines on Admin access",
    help: "How many of the newest login lines (logins, wrong passwords, pauses) the Admin access page shows.",
    unit: "lines",
    default: 10,
    min: 0,
    max: 100,
};

pub const RECENT_SHOWN: Parameter = Parameter {
    key: "recent_changes_shown",
    label: "Journal lines on the overview",
    help: "How many of the newest journal lines the overview shows.",
    unit: "lines",
    default: 10,
    min: 0,
    max: 200,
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

pub const ANSWERS_KEPT_MOST: Parameter = Parameter {
    key: "answers_kept_most_kib",
    label: "Keep what the machine said up to",
    help: "What wickd keeps of the machine's answers, one per question, for the pages to reuse. Past it the oldest are let go first.",
    unit: "KiB",
    default: 2048,
    min: 64,
    max: 65_536,
};

pub const SURVEY_KEPT: Parameter = Parameter {
    key: "survey_kept_minutes",
    label: "Show the last survey for",
    help: "How long a page still shows the networks a radio's last survey heard, after the kernel has forgotten them. 0 shows only what the kernel still knows.",
    unit: "minutes",
    default: 5,
    min: 0,
    max: 30,
};

/// How often the live graphs page (`graphs.rs`) reloads itself, and so how
/// far apart the points are.
/// Slow by default: each reload starts a screen reader again, and the page
/// offers faster paces and a pause (docs/judging UI3-09).
pub const RELOAD: Parameter = Parameter {
    key: "graphs_reload_seconds",
    label: "Live graphs reload every",
    help: "How often the live speed page (/graphs) reads the counters and draws again. Faster shows more detail; slower is calmer for screen readers. The page can also be paused.",
    unit: "seconds",
    default: 10,
    min: 2,
    max: 20,
};

/// How long an answer may wait to be taken by its client (A147, BB-1),
/// read by the web layer (`steady.rs`).
pub const ANSWER_SEND: Parameter = Parameter {
    key: "answer_send_seconds",
    label: "Longest time to send one answer",
    help: "An answer its browser or agent has not taken this long after it was ready (a client that stopped reading) has its connection closed, so a few such clients cannot hold every connection, and each holds at most one answer meanwhile. A page of 300 KB over a link of 10 KB a second takes 30 seconds.",
    unit: "seconds",
    default: 30,
    min: 5,
    max: 600,
};

/// How long an answer may wait to be taken while wickd is nearly full
/// (RUN-12), read by the web layer (`steady.rs`).
pub const ANSWER_SEND_CROWDED: Parameter = Parameter {
    key: "answer_send_crowded_seconds",
    label: "Longest time to send one answer when nearly full",
    help: "While all but Connections kept for newcomers of Most connections at once are open, an answer its client has not taken this long after it was ready has its connection closed, so clients that never read cannot keep a reading one waiting for Longest time to send one answer.",
    unit: "seconds",
    default: 2,
    min: 1,
    max: 30,
};

/// The most bytes of answers ready and not yet taken by their clients
/// (RUN-12), read by the web layer (`steady.rs`).
pub const ANSWERS_HELD_MOST: Parameter = Parameter {
    key: "answers_held_most_mib",
    label: "Most answers waiting to be taken",
    help: "While answers that their clients have not taken yet hold more than this, the connections whose answers have stalled longest are closed, and an answer not taken is cut at Longest time to send one answer when nearly full, so clients that never read cannot fill wickd's memory or keep others waiting. Beyond twice this, the oldest untaken answers are cut however lately they moved, and a page, the API or MCP is answered 503 (try again in a moment) only if that cannot bring them under it.",
    unit: "MiB",
    default: 16,
    min: 4,
    max: 512,
};

/// How many rows a table's page of the state view shows (P-T1).
pub const STATE_ROWS_SHOWN: Parameter = Parameter {
    key: "state_rows_shown",
    label: "Rows shown of a state table",
    help: "The page /state/<table> shows at most this many rows of a table, and copies no more out of the part that holds it; a line under them says how many there are. The list of tables copies none.",
    unit: "rows",
    default: 200,
    min: 10,
    max: 5000,
};

/// The web server's stability limits (A147, `steady.rs`): each one keeps
/// wickd answering when a request is too big, too slow, or one of too many.
/// The web server's own hard ceilings (actix-http: 96 header lines, a
/// 128 KiB request head) are above every maximum here.
pub const MOST_HEADERS: Parameter = Parameter {
    key: "most_headers",
    label: "Most header lines in a request",
    help: "A request with more header lines than this is refused (431) before any page runs. A browser sends about 10 to 20.",
    unit: "lines",
    default: 48,
    min: 16,
    max: 96,
};

pub const HEADER_LIMIT: Parameter = Parameter {
    key: "header_limit_kib",
    label: "Largest request head",
    help:
        "The most a request's first line and headers may be together (cookies count); a larger one is refused (431) before any page runs.",
    unit: "KiB",
    default: 16,
    min: 4,
    max: 64,
};

pub const ANSWER_TIME: Parameter = Parameter {
    key: "answer_time_seconds",
    label: "Longest time for one answer",
    help: "An answer not ready this long after its request arrived is cut with 503 (try again). Work already started, such as a change being applied, goes on, and the journal says how it ended. Keep it above 4 times the longest a program may run, so a look at a job is never cut.",
    unit: "seconds",
    default: 120,
    min: 30,
    max: 900,
};

pub const STOP_WAIT: Parameter = Parameter {
    key: "stop_wait_seconds",
    label: "Time to finish answers when stopping",
    help: "When wickd is asked to stop (systemctl stop or restart, an update), it takes no new connections and gives the answers already started this long to finish; then it stops anyway.",
    unit: "seconds",
    default: 10,
    min: 1,
    max: 60,
};

pub const BLOCKING_THREADS: Parameter = Parameter {
    key: "blocking_threads",
    label: "Threads for slow work",
    help: "How many threads may do a page's slow work (reading the machine, hashing a password) at once, per worker. More wait their turn, so a crowd of requests cannot start a crowd of threads that only wait for each other.",
    unit: "threads",
    default: 8,
    min: 2,
    max: 64,
};

pub const ANSWER_TIMES_KEPT: Parameter = Parameter {
    key: "answer_times_kept",
    label: "Answer times kept per kind",
    help: "How many of the newest answer times wickd keeps for each kind of answer (pages, API, MCP, files, logging in), to show the usual and the slowest on the Status page. Each costs 24 bytes: 1000 is 24 KB per kind.",
    unit: "answers",
    default: 1_000,
    min: 100,
    max: 10_000,
};

/// The least time between two auto checks, however started.
pub const AUTO_CHECK_SPACING: Parameter = Parameter {
    key: "auto_check_spacing_seconds",
    label: "Auto checks at least this far apart",
    help: "An auto check asked for (the Status page's button, an agent's check, the monitor) within this many seconds of the last one's end answers with that one's report: nothing runs again and no journal line is written. Only one runs at a time.",
    unit: "seconds",
    default: 60,
    min: 5,
    max: 3_600,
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
    LOGIN_PAUSE_MOST,
    LOGIN_ATTEMPTS_ALL,
    PLAN_LIFETIME,
    MOST_PLANS,
    MCP_CALLS,
    AGENT_PAUSE,
    MOST_CONNECTIONS,
    CONNECTIONS_PER_ADDRESS,
    CONNECTIONS_KEPT_FREE,
    REQUEST_TIMEOUT,
    BODY_TIMEOUT,
    DISCONNECT_TIMEOUT,
    KEEP_ALIVE,
    WORKERS,
    LOOK_CACHE,
    ANSWERS_KEPT_MOST,
    SURVEY_KEPT,
    JOURNAL_MOST,
    JOURNAL_KEPT,
    JOURNAL_KEEP_DAYS,
    RECENT_SHOWN,
    REAUTH_WINDOW,
    MOST_TOKENS,
    LOGINS_SHOWN,
    RELOAD,
    MOST_HEADERS,
    HEADER_LIMIT,
    ANSWER_TIME,
    STOP_WAIT,
    BLOCKING_THREADS,
    ANSWER_TIMES_KEPT,
    AUTO_CHECK_SPACING,
    ANSWER_SEND,
    ANSWER_SEND_CROWDED,
    ANSWERS_HELD_MOST,
    STATE_ROWS_SHOWN,
];

/// Where a tuning value is set, as a page tells the owner: the key under
/// `"tuning"`, with its value, so the words can be copied into wickd.json
/// as they are (UI-25: a key put at the top stops wickd from starting).
pub fn tuning_advice(parameter: &Parameter, value: i64) -> String {
    format!("\"tuning\": {{\"{}\": {value}}}", parameter.key)
}

/// Observe (look and plan only) or apply (plans may run).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Observe,
    Apply,
}

/// What the MCP token may do. Each scope may do everything the ones before
/// it may: the order of the list is the order of power (`Read < Plan <
/// Apply`), which is what `<` compares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// Look only (the default: least power unless the owner gives more).
    #[default]
    Read,
    /// Look and propose.
    Plan,
    /// Look, propose, apply (within its autonomy), keep and undo its own.
    Apply,
}

impl Scope {
    pub fn word(self) -> &'static str {
        match self {
            Scope::Read => "read",
            Scope::Plan => "plan",
            Scope::Apply => "apply",
        }
    }

    pub fn from_word(word: &str) -> Option<Scope> {
        match word {
            "read" => Some(Scope::Read),
            "plan" => Some(Scope::Plan),
            "apply" => Some(Scope::Apply),
            _ => None,
        }
    }
}

/// One named MCP token as `wickd.json` keeps it (docs/standard.md D-03):
/// never the token itself, only its Argon2id hash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenEntry {
    /// The owner's name for it (`desk-agent`): [`token_name_problem`].
    pub name: String,
    /// The token's first characters, to tell tokens apart (not secret).
    pub id: String,
    /// The token's Argon2id hash.
    pub hash: String,
    pub scope: Scope,
    /// When it was made (UTC, as the router's clock said).
    pub created: String,
}

/// The longest token name.
pub const TOKEN_NAME_MOST: usize = 32;

/// Why a token name cannot be used, if it cannot: small letters, digits and
/// `-`, 1 to 32, starting with a letter or digit (it goes into the journal).
pub fn token_name_problem(name: &str) -> Option<String> {
    let first_ok = name.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest_ok = name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    (!first_ok || !rest_ok || name.len() > TOKEN_NAME_MOST)
        .then(|| format!("A token name uses small letters, digits and -, up to {TOKEN_NAME_MOST}, starting with a letter or digit."))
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

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Addresses to listen on; see `listen.rs` for which are allowed.
    #[serde(default)]
    pub listen: Vec<String>,
    /// The home network's interfaces: wickd may listen on their private
    /// addresses. Default `["br-wick"]`, the board's home bridge.
    #[serde(default = "home_interfaces")]
    pub home_interfaces: Vec<String>,
    #[serde(default)]
    pub mode: Mode,
    /// Names browsers may use for the router (`router.lan`), on top of the
    /// listen addresses. Requests for any other name are refused (DNS
    /// rebinding defence).
    #[serde(default)]
    pub hostnames: Vec<String>,
    #[serde(default)]
    pub admin_password_hash: Option<String>,
    /// The one unnamed token older versions made (`wickd token` before
    /// named tokens); it keeps working, with `mcp_scope`, and is listed as
    /// "first-token" until it is revoked.
    #[serde(default)]
    pub mcp_token_hash: Option<String>,
    #[serde(default)]
    pub mcp_scope: Scope,
    /// Named tokens, each with its own scope (docs/standard.md D-03).
    #[serde(default)]
    pub mcp_tokens: Vec<TokenEntry>,
    #[serde(default)]
    pub mcp_autonomy: Autonomy,
    /// The tokens the owner let see who is at home: the device list and
    /// each device's usage (decision A99, docs/standard.md D-10). Set when
    /// a token is made, gone when it is revoked; any other token is
    /// refused those pages.
    #[serde(default)]
    pub people_tokens: Vec<String>,
    /// The owner's word that another firewall guards this router, so apply
    /// mode may run high-impact plans while wick's gatekeeper is not
    /// running (docs/judging WB2-01). Owner-only: no agent writes this
    /// file. Default false: wick does not run without its gatekeeper by
    /// accident.
    #[serde(default)]
    pub without_wicks_firewall: bool,
    /// The root helper's socket (`/run/wick/helper.sock` on the board):
    /// wickd runs unprivileged and asks the helper for everything that
    /// needs root. Unset: wickd does it itself.
    #[serde(default)]
    pub helper: Option<PathBuf>,
    /// TLS for the pages and MCP: `auto` (on whenever wickd listens on
    /// anything but loopback), `on` or `off` (`tls.rs`).
    #[serde(default)]
    pub tls: crate::tls::Tls,
    /// The owner's own certificate and key (PEM), instead of the one wickd
    /// makes; both or neither.
    #[serde(default)]
    pub tls_certificate: Option<PathBuf>,
    /// The folder the app's files are served from, under `/app/`
    /// (`app_api.rs`); unset: /usr/share/wick/app.
    #[serde(default)]
    pub app: Option<PathBuf>,
    #[serde(default)]
    pub tls_key: Option<PathBuf>,
    /// The old privilege prefix (`["sudo", "-n"]`), gone: only read so a
    /// wickd.json that still sets it gets a plain sentence.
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
    /// Known tuning keys found at the top of the file instead of under
    /// "tuning": taken, and said to the owner, one sentence each (P-1).
    #[serde(skip)]
    pub misplaced: Vec<String>,
}

fn home_interfaces() -> Vec<String> {
    vec!["br-wick".to_string()]
}

impl Default for Config {
    fn default() -> Config {
        Config {
            listen: Vec::new(),
            home_interfaces: home_interfaces(),
            mode: Mode::default(),
            hostnames: Vec::new(),
            admin_password_hash: None,
            mcp_token_hash: None,
            mcp_scope: Scope::default(),
            mcp_tokens: Vec::new(),
            mcp_autonomy: Autonomy::default(),
            people_tokens: Vec::new(),
            without_wicks_firewall: false,
            helper: None,
            tls: crate::tls::Tls::default(),
            tls_certificate: None,
            app: None,
            tls_key: None,
            privilege: Vec::new(),
            state: None,
            layout: None,
            tuning: Tuning::default(),
            misplaced: Vec::new(),
        }
    }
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
        let mut file: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}.", path.display()))?;
        let misplaced = move_misplaced_tuning(&mut file);
        if let Some(problem) = tuning_type_problem(&file) {
            return Err(format!("{}: {problem}", path.display()));
        }
        let mut config: Config = serde_json::from_value(file).map_err(|e| format!("{}: {e}.", path.display()))?;
        config.misplaced = misplaced;
        if !config.privilege.is_empty() {
            return Err(format!(
                "{}: \"privilege\" is gone. A privilege prefix like sudo gave wickd root's power over any file; wickd now runs as its own user and asks the root helper (wick-helper.service). Remove \"privilege\" and set \"helper\": \"/run/wick/helper.sock\" (README, \"Run it on the board\").",
                path.display()
            ));
        }
        if let Some(problem) = config.tuning.check(PARAMETERS).first() {
            return Err(format!("{}: {}", path.display(), problem.says));
        }
        if let Some(problem) = places_problem(&config.tuning) {
            return Err(format!("{}: {problem}", path.display()));
        }
        for (index, token) in config.mcp_tokens.iter().enumerate() {
            if let Some(problem) = token_name_problem(&token.name) {
                return Err(format!("{}: mcp_tokens: {problem}", path.display()));
            }
            if config.mcp_tokens[..index].iter().any(|other| other.name == token.name) {
                return Err(format!("{}: mcp_tokens: the name {} is used twice.", path.display(), token.name));
            }
        }
        Ok(config)
    }

    pub fn get(&self, parameter: &Parameter) -> i64 {
        self.tuning.get(parameter)
    }
}

/// Why a value under "tuning" is not a whole number, if one is not (BB-22),
/// in the words an out-of-range value gets: the setting's label and key,
/// and what it takes. A key wickd does not know is left for the range
/// check, which names it.
fn tuning_type_problem(file: &serde_json::Value) -> Option<String> {
    let tuning = file.get("tuning")?.as_object()?;
    tuning.iter().find_map(|(key, value)| {
        let parameter = PARAMETERS.iter().find(|p| p.key == key)?;
        if value.as_i64().is_some() {
            return None;
        }
        let shown = match value {
            serde_json::Value::String(text) => format!("the text {}", serde_json::Value::String(text.clone())),
            other => other.to_string(),
        };
        let range = wick_core::field::range_words(parameter.min, parameter.max, parameter.unit);
        Some(format!("{} ({key}) must be a whole number {range}; it is {shown}.", parameter.label))
    })
}

/// Why two connection settings cannot go together, if they cannot (BB-20):
/// the places kept for newcomers must leave at least two for an address
/// that already holds a connection (a browser opens one for the page and
/// one for its stylesheet).
fn places_problem(tuning: &Tuning) -> Option<String> {
    let (most, free) = (tuning.get(&MOST_CONNECTIONS), tuning.get(&CONNECTIONS_KEPT_FREE));
    (free > most - 2).then(|| {
        format!(
            "{} (connections_kept_free) is {free} and {} (most_connections) is {most}: at least two places must be left for an address that already holds a connection. Make connections_kept_free at most {}.",
            CONNECTIONS_KEPT_FREE.label,
            MOST_CONNECTIONS.label,
            most - 2
        )
    })
}

/// Move each known tuning key found at the top of `wickd.json` under
/// "tuning", where it belongs, unless "tuning" sets it too (then that one is
/// used): an old page's words put such keys there, and a refused start on
/// the board leaves the owner with no admin page (UI-25, P-1). A key wickd
/// does not know stays where it is, and the file is refused as before.
/// What was moved, one sentence each, for the journal and every page.
fn move_misplaced_tuning(file: &mut serde_json::Value) -> Vec<String> {
    let Some(top) = file.as_object_mut() else { return Vec::new() };
    let found: Vec<&Parameter> = PARAMETERS.iter().filter(|p| top.contains_key(p.key)).collect();
    let mut said = Vec::new();
    for parameter in found {
        let (key, label) = (parameter.key, parameter.label);
        let Some(value) = top.remove(key) else { continue };
        let tuning = top.entry("tuning").or_insert_with(|| serde_json::json!({}));
        let Some(tuning) = tuning.as_object_mut() else { continue };
        let advice = format!("move it to \"tuning\": {{\"{key}\": {value}}}");
        said.push(match tuning.get(key) {
            Some(kept) => format!(
                "{label} ({key}) is set at the top of wickd.json ({value}) and under \"tuning\" ({kept}): {kept} is used. Remove the one at the top."
            ),
            None => {
                tuning.insert(key.to_string(), value.clone());
                format!("{label} ({key}) is set at the top of wickd.json: it is used, but {advice}.")
            }
        });
    }
    said
}

/// The tokens the owner let see who is at home ([`Config::people_tokens`]),
/// read from `wickd.json` now; none when it cannot be read.
pub fn people_tokens(folder: &Path) -> Vec<String> {
    Config::load(folder).map(|c| c.people_tokens).unwrap_or_default()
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

// ------------------------------------------------ the state view (ST-5)

/// wickd.json: wickd's own settings. Its hashes are never shown.
pub static SERVER_SETTINGS: state::Table = state::Table {
    id: "server-settings",
    plain: "wickd's own settings",
    expert: "wickd.json in the settings folder",
    row: "one setting: a named number with its value in use and where it came from, or a hash kept for logins",
    columns: &[
        state::Column { key: "key", plain: "Setting", expert: "key (under \"tuning\" for a number)", shown: state::Shown::Open },
        state::Column { key: "value", plain: "In use", expert: "value", shown: state::Shown::Open },
        state::Column { key: "from", plain: "From", expert: "wickd.json or the default", shown: state::Shown::Open },
        state::Column { key: "hash", plain: "Hash", expert: "Argon2id", shown: state::Shown::Secret },
    ],
    held: state::Held::Disk,
    cap: state::Cap::Constant("SETTINGS_ROWS", SETTINGS_ROWS as u64),
    steps: &[
        state::Touch { at: state::At::Start, writes: false, function: "Config::load" },
        state::Touch { at: state::At::Request, writes: true, function: "set_key" },
    ],
    source: file!(),
};

/// The kinds of hash wickd.json keeps for logins, each one row.
const HASHES: [&str; 2] = ["admin_password_hash", "mcp_tokens"];

/// The settings table's rows: one per named number, one per kind of hash.
/// The tokens are counted in their own table, so their cap is not this one.
const SETTINGS_ROWS: usize = PARAMETERS.len() + HASHES.len();

/// wickd.json as a table: its size, and a row for each named number (from
/// `tuning`, what wickd read at start) and for each kind of hash it keeps
/// (`held`, in [`HASHES`] order: what the login guard holds now, read from
/// the file at start and written back on every change); at most `rows` rows
/// copied out (0 for the list). The file is not read. A hash not held says
/// "not set", and only a held one is drawn as kept secret (BB-24).
pub fn settings_state(folder: &Path, tuning: &Tuning, held: [bool; 2], rows: usize) -> (state::Counted, Vec<state::Row>) {
    let bytes = std::fs::metadata(folder.join("wickd.json")).map_or(0, |m| usize::try_from(m.len()).unwrap_or(usize::MAX));
    let counted = state::Counted::new(&SERVER_SETTINGS, SETTINGS_ROWS, bytes);
    let numbers = PARAMETERS.iter().map(|p| {
        let from = if tuning.keys().contains(&p.key) { "wickd.json" } else { "the default" };
        state::Row::new().cell("key", p.key).cell("value", format!("{} {}", tuning.get(p), p.unit)).cell("from", from)
    });
    let kept = HASHES.into_iter().zip(held).map(|(key, held)| {
        let row = state::Row::new().cell("key", key).cell("value", "-");
        match held {
            true => row.cell("from", "wickd.json").cell("hash", "held"),
            false => row.cell("from", "not set"),
        }
    });
    (counted, numbers.chain(kept).take(rows).collect())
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

    /// UI-25: the words a page says when the tokens are full name the place
    /// in wickd.json; written there as they say, wickd starts with them.
    #[test]
    fn the_tokens_full_advice_can_be_followed_and_wickd_starts() {
        let dir = folder("advice");
        let says = crate::account::tokens_full(12);
        // The advice: from the first quoted key to " in wickd.json".
        let advice = says.find('"').and_then(|at| says[at..].split_once(" in wickd.json")).map(|(advice, _)| advice);
        let advice = advice.unwrap_or_default();
        assert!(std::fs::create_dir_all(&dir).is_ok());
        assert!(write_private(&dir.join("wickd.json"), &format!("{{{advice}}}")).is_ok());
        let loaded = Config::load(&dir);
        assert!(loaded.as_ref().is_ok_and(|c| c.get(&MOST_TOKENS) == 12), "{says}: {:?}", loaded.err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BB-20: places kept for newcomers must leave at least one more for an
    /// address that holds a connection: the pair is refused, naming both.
    #[test]
    fn places_kept_free_at_or_above_most_connections_less_one_are_refused_naming_both() {
        let dir = folder("kept-free");
        for (most, free, ok) in [(8, 8, false), (8, 7, false), (8, 64, false), (8, 6, true), (256, 4, true)] {
            assert!(set_key(&dir, "tuning", serde_json::json!({ "most_connections": most, "connections_kept_free": free })).is_ok());
            match Config::load(&dir) {
                Ok(_) => assert!(ok, "{most} and {free} were taken"),
                Err(said) => {
                    assert!(!ok, "{most} and {free}: {said}");
                    assert!(said.contains("connections_kept_free") && said.contains("most_connections"), "{said}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BB-22: a tuning value of the wrong type names its setting and what it
    /// takes, as an out-of-range value does.
    #[test]
    fn a_tuning_value_of_the_wrong_type_names_its_setting() {
        let dir = folder("wrong-type");
        for (value, shown) in [
            (serde_json::json!("5"), "the text \"5\""),
            (serde_json::json!(4.5), "4.5"),
            (serde_json::Value::Null, "null"),
            (serde_json::json!(true), "true"),
        ] {
            assert!(set_key(&dir, "tuning", serde_json::json!({ "survey_kept_minutes": value })).is_ok());
            let said = Config::load(&dir).err().unwrap_or_default();
            assert!(said.contains("Show the last survey for (survey_kept_minutes) must be a whole number from 0 to 30 minutes"), "{said}");
            assert!(said.contains(shown), "{said}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_typo_in_a_key_is_an_error() {
        let dir = folder("typo");
        assert!(set_key(&dir, "mdoe", serde_json::json!("apply")).is_ok());
        assert!(Config::load(&dir).is_err_and(|e| e.contains("mdoe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UI3-09: the live graphs' pace is tuned in wickd.json like any other
    /// parameter, within its range.
    #[test]
    fn the_live_graphs_pace_is_a_tuning_key_within_its_range() {
        let dir = folder("graphs");
        assert!(set_key(&dir, "tuning", serde_json::json!({ "graphs_reload_seconds": 5 })).is_ok());
        assert!(Config::load(&dir).is_ok_and(|c| c.tuning.get(&RELOAD) == 5));
        assert!(set_key(&dir, "tuning", serde_json::json!({ "graphs_reload_seconds": 1 })).is_ok());
        assert!(Config::load(&dir).is_err_and(|e| e.contains("Live graphs reload every must be from 2 to 20")));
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
    fn named_tokens_are_read_and_a_bad_or_doubled_name_is_refused() {
        let dir = folder("tokens");
        let token = |name: &str| serde_json::json!({"name": name, "id": "3fa9c2d1", "hash": "$argon2id$x", "scope": "plan", "created": "2026-12-01T00:35:58Z"});
        assert!(set_key(&dir, "mcp_tokens", serde_json::json!([token("desk-agent")])).is_ok());
        let config = Config::load(&dir).unwrap_or_default();
        assert_eq!(config.mcp_tokens.first().map(|t| (t.name.as_str(), t.scope)), Some(("desk-agent", Scope::Plan)));
        assert!(set_key(&dir, "mcp_tokens", serde_json::json!([token("Desk Agent")])).is_ok());
        assert!(Config::load(&dir).is_err_and(|e| e.contains("small letters")));
        assert!(set_key(&dir, "mcp_tokens", serde_json::json!([token("a"), token("a")])).is_ok());
        assert!(Config::load(&dir).is_err_and(|e| e.contains("used twice")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_old_privilege_prefix_is_refused_with_a_sentence() {
        let dir = folder("privilege");
        assert!(set_key(&dir, "privilege", serde_json::json!(["sudo", "-n"])).is_ok());
        assert!(Config::load(&dir).is_err_and(|e| e.contains("\"privilege\" is gone") && e.contains("helper")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_token_may_only_look_unless_the_owner_gives_it_more() {
        assert_eq!(Config::default().mcp_scope, Scope::Read);
        assert!(Scope::Read < Scope::Plan && Scope::Plan < Scope::Apply);
    }

    #[test]
    fn agents_may_apply_only_low_impact_plans_by_default() {
        assert!(Autonomy::default().allows(Impact::Low));
        assert!(!Autonomy::default().allows(Impact::High));
        assert!(!Autonomy::None.allows(Impact::Low));
    }
}
