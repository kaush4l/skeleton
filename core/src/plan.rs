//! What would happen if the owner pressed Apply, written down before anything
//! runs.
//!
//! - A [`Problem`] is a plain sentence saying why settings cannot be applied
//!   ("the pool's first address is outside the home network").
//! - A [`Plan`] is the ordered list of [`Step`]s that would make the machine
//!   match the settings.
//! - A [`Step`] is one sentence a person can read, the exact [`Command`]s
//!   that do it, the commands that undo it, what the person will notice
//!   while it runs ("Wi-Fi devices drop for about 5 s"), and its [`Impact`]:
//!   whether it could cut someone off or open the router up. A high-impact
//!   step asked for by an agent waits for a person to approve it. The way
//!   does not choose a step's impact: core works it out from the way's
//!   declaration (`reach::impact_of`), so a restart is high impact in every
//!   job that runs it. In a handover plan (one way hands its job to
//!   another) a step may belong to the old way; it then runs, and is undone,
//!   with that way's declaration ([`Step::way`]).
//! - A [`Command`] is a program plus its list of arguments (argv), or "write
//!   this file", or "remove this file". It is never a shell line, so nothing
//!   typed on a page can become a second command.
//!
//! Secrets (a Wi-Fi password) may sit inside a command, because the machine
//! needs them. A command remembers which strings are secret, and every way of
//! showing it ([`Command::shown`], [`Command::short`], `{:?}`) prints
//! "(hidden)" instead. There is no way to print a command with its secret.
//! And as a second lock, a file's line whose setting is named like a secret
//! (`wpa_passphrase=`, `psk=`, `PrivateKey = `, `"token":`) is shown with
//! its value hidden even when the way forgot to mark it
//! ([`hide_secret_settings`], round-3 judging WB3-03).

use std::fmt;

use serde::Serialize;

pub use crate::declare::Impact;
use crate::declare::WayAbout;

/// What a person sees in place of a secret.
pub const HIDDEN: &str = "(hidden)";

/// How many characters of a value someone typed a problem shows back
/// ("\"12:60\" is not a time"): enough to recognise it, never a page of it.
pub const ECHO_MOST: usize = 40;

/// Text someone typed (or a file held), made safe to show back in a
/// problem: control characters (a line break, an escape) left out, and at
/// most `most` characters, so a value can never start a new line or fill
/// the page. Every problem that quotes a value uses this.
pub fn shown(text: &str, most: usize) -> String {
    text.chars().filter(|c| !c.is_control()).take(most).collect()
}

/// Why settings cannot be applied, in one sentence a person can act on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// The setting it is about, if it is about one (the form shows it there).
    pub setting: Option<String>,
    pub says: String,
    /// Not a fault: a check stopped the plan to tell the owner something
    /// (a better channel exists), and nothing is wrong (W-4).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub news: bool,
}

impl Problem {
    /// A problem with one setting.
    pub fn about(setting: &str, says: impl Into<String>) -> Problem {
        Problem { setting: Some(setting.to_string()), says: says.into(), news: false }
    }

    /// A problem with the settings as a whole, or with the machine.
    pub fn general(says: impl Into<String>) -> Problem {
        Problem { setting: None, says: says.into(), news: false }
    }

    /// News a check stops the plan to tell, about one setting: nothing
    /// runs, and nothing is wrong (W-4: a schedule's check says it as news,
    /// not as a line that did not run).
    pub fn news(setting: &str, says: impl Into<String>) -> Problem {
        Problem { news: true, ..Problem::about(setting, says) }
    }
}

/// The steps that would make the machine match the settings, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub steps: Vec<Step>,
}

impl Plan {
    pub fn new(steps: Vec<Step>) -> Plan {
        Plan { steps }
    }

    /// Nothing on the machine needs to change.
    pub fn empty() -> Plan {
        Plan::default()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The highest impact of any step. An empty plan is low impact.
    pub fn impact(&self) -> Impact {
        self.steps.iter().map(|s| s.impact).max().unwrap_or(Impact::Low)
    }
}

/// One thing the plan does: a sentence, the commands, and how to undo them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// One plain sentence: "Restart the access point with the new channel".
    pub says: String,
    /// Run in order. If one fails, the step and every step before it are undone.
    pub commands: Vec<Command>,
    /// Run in order to undo this step, after the applier has put back any
    /// file this step overwrote.
    pub undo: Vec<Command>,
    /// What a person will notice while it runs, if anything.
    pub notice: Option<String>,
    /// How much harm it could do. Set by core from the way's declaration
    /// when the plan becomes a proposal (`Proposal::from_way`); high until
    /// then. A way cannot set it.
    pub(crate) impact: Impact,
    /// Why it is high impact, in its declaration's own words (the `does`
    /// of the high change that allows it, finishing "it ..."): set with
    /// `impact`, by core. `None` for a low step (UI-39, A199).
    pub(crate) reason: Option<&'static str>,
    /// The way whose declaration this step runs and is undone under, when
    /// it is not the plan's own way: in a handover plan, the old way's stop
    /// steps run as the old way (`Proposal::handover`). `None`: the plan's
    /// way. Set only by core; a way cannot set it. Boxed, so the many
    /// steps that never name a way stay small.
    pub(crate) way: Option<Box<WayAbout>>,
    /// The indexes of the commands that may fail without failing the step
    /// ([`Step::run_or_skip`]): a download that is only a cache.
    may_fail: Vec<usize>,
    /// The commands are shown folded under "Advanced": the sentence says
    /// what the step does, the commands are for whoever wants them.
    advanced: bool,
}

impl Step {
    pub fn new(says: impl Into<String>) -> Step {
        Step {
            says: says.into(),
            commands: Vec::new(),
            undo: Vec::new(),
            notice: None,
            impact: Impact::High,
            reason: None,
            way: None,
            may_fail: Vec::new(),
            advanced: false,
        }
    }

    /// How much harm this step could do (see [`Impact`]).
    pub fn impact(&self) -> Impact {
        self.impact
    }

    /// Why this step is high impact, in its declaration's words, if it is.
    pub fn reason(&self) -> Option<&'static str> {
        self.reason
    }

    /// The step's impact as a person reads it: its own reason when it is
    /// high ("high impact: it seals every secret ..."), else the general
    /// sentence (UI-39).
    pub fn impact_words(&self) -> String {
        match (self.impact, self.reason) {
            (Impact::High, Some(does)) => format!("high impact: it {does}"),
            (impact, _) => impact.says().to_string(),
        }
    }

    /// The way this step runs as, when it is not the plan's own way (the
    /// old way's steps in a handover). The applier runs and undoes the
    /// step with this way's declaration.
    pub fn way(&self) -> Option<&WayAbout> {
        self.way.as_deref()
    }

    /// Add a command this step runs.
    pub fn run(mut self, command: Command) -> Step {
        self.commands.push(command);
        self
    }

    /// Add a command that may fail without failing the step: the applier
    /// writes down why it failed and goes on with the next command. Only
    /// for a program that changes nothing else when it fails (a download
    /// into a cache, which the steps after it may find missing).
    pub fn run_or_skip(mut self, command: Command) -> Step {
        self.may_fail.push(self.commands.len());
        self.commands.push(command);
        self
    }

    /// May the command at this index fail without failing the step?
    pub fn may_fail(&self, index: usize) -> bool {
        self.may_fail.contains(&index)
    }

    /// Show the commands folded under "Advanced".
    pub fn advanced(mut self) -> Step {
        self.advanced = true;
        self
    }

    /// Are the commands shown folded under "Advanced"?
    pub fn is_advanced(&self) -> bool {
        self.advanced
    }

    /// Add a command that undoes this step.
    pub fn undo(mut self, command: Command) -> Step {
        self.undo.push(command);
        self
    }

    /// Say what a person will notice while this step runs.
    pub fn notice(mut self, text: impl Into<String>) -> Step {
        self.notice = Some(text.into());
        self
    }
}

/// How the name of a setting that holds a secret ends, in any settings file
/// wick writes (hostapd, NetworkManager keyfiles, wg-quick, JSON): a
/// password, a passphrase, a shared secret, a pre-shared or private key, a
/// token. Compared in lower case, with `-` read as `_`.
const SECRET_SETTING_ENDINGS: &[&str] =
    &["password", "passphrase", "passwd", "secret", "psk", "private_key", "privatekey", "preshared_key", "presharedkey", "token"];

/// The setting a line of a settings file is about, as written: everything
/// up to and including its first `=` or `:` and the spaces after it
/// (`wpa_passphrase=`, `PrivateKey = `, `"token": `); `None` for a line
/// that sets nothing (a comment, a section, a rule).
pub fn setting_of(line: &str) -> Option<&str> {
    let start = line.len() - line.trim_start().len();
    let at = line.find(['=', ':'])?;
    let name = line.get(start..at)?.trim();
    if name.is_empty() || name.contains(char::is_whitespace) || name.starts_with('#') {
        return None;
    }
    let value_starts = line.get(at + 1..).map_or(at + 1, |rest| at + 1 + (rest.len() - rest.trim_start().len()));
    line.get(..value_starts)
}

/// The plain name of a setting, for comparing: lower case, `-` read as
/// `_`, without spaces, quotes or the `=`/`:`.
pub fn setting_name(setting: &str) -> String {
    setting.trim().trim_end_matches(['=', ':', ' ']).trim_matches('"').trim().to_lowercase().replace('-', "_")
}

/// Is a setting with this name a secret, whatever file it is in?
pub fn is_secret_setting(setting: &str) -> bool {
    let name = setting_name(setting);
    SECRET_SETTING_ENDINGS.iter().any(|end| name.ends_with(end))
}

/// The text with the value of every setting named like a secret hidden:
/// `wpa_passphrase=(hidden)`, or `"password": "(hidden)",` in JSON.
pub fn hide_secret_settings(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| match setting_of(line) {
            Some(setting) if is_secret_setting(setting) => hidden_value(line, setting),
            _ => line.to_string(),
        })
        .collect();
    let ends_with_newline = text.ends_with('\n');
    lines.join("\n") + if ends_with_newline { "\n" } else { "" }
}

/// A secret setting's line with its value hidden, keeping JSON's quotes
/// and comma; a value that is already "(hidden)" stays as it is.
fn hidden_value(line: &str, setting: &str) -> String {
    let value = line.get(setting.len()..).unwrap_or_default().trim_end();
    let comma = if value.ends_with(',') { "," } else { "" };
    let bare = value.trim_end_matches(',').trim_matches('"');
    if bare == HIDDEN {
        return line.to_string();
    }
    if value.starts_with('"') {
        return format!("{setting}\"{HIDDEN}\"{comma}");
    }
    format!("{setting}{HIDDEN}")
}

/// One thing the machine is asked to do. Never a shell line.
#[derive(Clone, PartialEq, Eq)]
pub enum Command {
    /// Run `program` with exactly these arguments.
    Run { program: String, args: Vec<String>, secrets: Vec<String> },
    /// Put `content` in the file at `path`, replacing what was there. A file
    /// that holds a secret is made readable by its owner only.
    WriteFile { path: String, content: String, secrets: Vec<String> },
    /// Remove the file at `path` (used to undo a file that did not exist).
    RemoveFile { path: String },
}

impl Command {
    pub fn program(program: &str, args: &[&str]) -> Command {
        Command::Run { program: program.to_string(), args: args.iter().map(|a| a.to_string()).collect(), secrets: Vec::new() }
    }

    /// Like [`Command::program`], for arguments built at run time.
    pub fn program_with(program: &str, args: Vec<String>) -> Command {
        Command::Run { program: program.to_string(), args, secrets: Vec::new() }
    }

    pub fn write_file(path: &str, content: impl Into<String>) -> Command {
        Command::WriteFile { path: path.to_string(), content: content.into(), secrets: Vec::new() }
    }

    pub fn remove_file(path: &str) -> Command {
        Command::RemoveFile { path: path.to_string() }
    }

    /// Mark a string inside this command as secret: it is shown as "(hidden)"
    /// everywhere, and a file holding it is readable by its owner only.
    pub fn hiding(mut self, secret: &str) -> Command {
        if !secret.is_empty() {
            match &mut self {
                Command::Run { secrets, .. } | Command::WriteFile { secrets, .. } => secrets.push(secret.to_string()),
                Command::RemoveFile { .. } => {}
            }
        }
        self
    }

    pub fn holds_a_secret(&self) -> bool {
        match self {
            Command::Run { secrets, .. } | Command::WriteFile { secrets, .. } => !secrets.is_empty(),
            Command::RemoveFile { .. } => false,
        }
    }

    /// The command as a person reads it, secrets hidden. A file write shows
    /// the whole new file. Arguments with spaces are quoted for reading only:
    /// the machine receives the argument list, never this text.
    pub fn shown(&self) -> String {
        match self {
            Command::Run { program, args, secrets } => {
                let words = std::iter::once(program).chain(args).map(|w| quote_for_reading(&hide(w, secrets)));
                words.collect::<Vec<_>>().join(" ")
            }
            Command::WriteFile { path, content, secrets } => format!("write {path}:\n{}", hide_secret_settings(&hide(content, secrets))),
            Command::RemoveFile { path } => format!("remove {path}"),
        }
    }

    /// One line, for the journal: "write /etc/hostapd/wlp3s0.conf (39 lines)".
    pub fn short(&self) -> String {
        match self {
            Command::WriteFile { path, content, .. } => format!("write {path} ({} lines)", content.lines().count()),
            other => other.shown(),
        }
    }
}

/// `{:?}` shows the same thing as [`Command::shown`], so a stray debug print
/// can never leak a secret.
impl fmt::Debug for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.shown())
    }
}

fn hide(text: &str, secrets: &[String]) -> String {
    secrets.iter().filter(|s| !s.is_empty()).fold(text.to_string(), |shown, secret| shown.replace(secret.as_str(), HIDDEN))
}

fn quote_for_reading(word: &str) -> String {
    let plain = !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=,@+%".contains(c));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_inside_a_file_is_never_shown() {
        let c = Command::write_file("/etc/hostapd/wlp3s0.conf", "ssid=Wick\nwpa_passphrase=correct horse\n").hiding("correct horse");
        assert!(c.shown().contains("wpa_passphrase=(hidden)"));
        assert!(!c.shown().contains("correct horse"));
        assert!(!format!("{c:?}").contains("correct horse"));
        assert!(!c.short().contains("correct horse"));
    }

    #[test]
    fn a_secret_setting_the_way_forgot_to_mark_is_still_hidden() {
        let forgot = Command::write_file(
            "/run/wick-tunnel/new-end.conf",
            "[Interface]\nPrivateKey = cGxhaW4ta2V5\n[Peer]\nPublicKey = cHVibGlj\nPresharedKey = c2hhcmVk\n",
        );
        let shown = forgot.shown();
        assert!(shown.contains("PrivateKey = (hidden)") && shown.contains("PresharedKey = (hidden)"), "{shown}");
        assert!(shown.contains("PublicKey = cHVibGlj"), "a public key is not a secret: {shown}");
        let keyfile = Command::write_file(
            "/etc/NetworkManager/system-connections/up.nmconnection",
            "[wifi-security]\nkey-mgmt=wpa-psk\npsk=cafe-password\npsk-flags=0\n",
        );
        let shown = keyfile.shown();
        assert!(shown.contains("psk=(hidden)") && shown.contains("key-mgmt=wpa-psk") && shown.contains("psk-flags=0"), "{shown}");
        assert!(!shown.contains("cafe-password"));
        assert_eq!(hide_secret_settings("  \"token\": \"abc\",\n"), "  \"token\": \"(hidden)\",\n");
        assert_eq!(
            hide_secret_settings("# password=example\nchannel=36"),
            "# password=example\nchannel=36",
            "comments and other lines stay"
        );
    }

    #[test]
    fn a_secret_argument_is_never_shown() {
        let c = Command::program("nmcli", &["wifi", "connect", "Cafe", "password", "s3cret-pass"]).hiding("s3cret-pass");
        assert_eq!(c.shown(), "nmcli wifi connect Cafe password '(hidden)'");
    }

    #[test]
    fn an_empty_secret_hides_nothing() {
        let c = Command::write_file("/x", "abc").hiding("");
        assert!(!c.holds_a_secret());
        assert!(c.shown().ends_with("abc"));
    }

    #[test]
    fn arguments_with_spaces_are_quoted_for_reading() {
        let c = Command::program("nmcli", &["connection", "modify", "wick-lan", "ipv4.shared-dhcp-range", ""]);
        assert_eq!(c.shown(), "nmcli connection modify wick-lan ipv4.shared-dhcp-range ''");
    }

    #[test]
    fn a_step_reads_like_a_sentence_with_its_commands() {
        let step = Step::new("Restart the access point")
            .run(Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"]))
            .undo(Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"]))
            .notice("Wi-Fi devices drop for about 5 s.");
        assert_eq!(step.commands.len(), 1);
        assert_eq!(step.undo.len(), 1);
        assert_eq!(step.notice.as_deref(), Some("Wi-Fi devices drop for about 5 s."));
        assert_eq!(step.impact(), Impact::High, "a step is high impact until its declaration says otherwise");
    }

    #[test]
    fn a_plan_is_as_risky_as_its_riskiest_step() {
        let low = Step { impact: Impact::Low, ..Step::new("add a fixed address") };
        assert_eq!(Plan::new(vec![low.clone()]).impact(), Impact::Low);
        assert_eq!(Plan::new(vec![low, Step::new("restart the radio")]).impact(), Impact::High);
        assert_eq!(Plan::empty().impact(), Impact::Low);
    }
}
