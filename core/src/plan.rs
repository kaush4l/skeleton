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

use std::fmt;

use serde::Serialize;

use crate::job::WayAbout;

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
}

impl Problem {
    /// A problem with one setting.
    pub fn about(setting: &str, says: impl Into<String>) -> Problem {
        Problem { setting: Some(setting.to_string()), says: says.into() }
    }

    /// A problem with the settings as a whole, or with the machine.
    pub fn general(says: impl Into<String>) -> Problem {
        Problem { setting: None, says: says.into() }
    }
}

/// How much harm a step could do if it were wrong.
///
/// The rule for an agent (MCP) is: low-impact plans it may apply itself;
/// a plan with any high-impact step waits for the owner to approve it on the
/// page (docs/standard.md, D-07). A step's impact is the highest impact of
/// everything it runs, undo included, as the way's declaration rates each
/// command (`Change::high` / `Change::low` in `reach.rs`); a step nobody
/// rated is high.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Impact {
    /// Cannot cut anyone off or open the router up, whatever the value: a
    /// program re-reading a list of fixed addresses without restarting.
    Low,
    /// Could cut connectivity or widen exposure: Wi-Fi security or radio,
    /// the home network's address, the firewall, door forwarding, the uplink,
    /// tunnels, admin settings.
    #[default]
    High,
}

impl Impact {
    pub fn says(self) -> &'static str {
        match self {
            Impact::Low => "low impact: cannot cut anyone off or open the router up",
            Impact::High => "high impact: could cut someone off or open the router up",
        }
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
    /// The way whose declaration this step runs and is undone under, when
    /// it is not the plan's own way: in a handover plan, the old way's stop
    /// steps run as the old way (`Proposal::handover`). `None`: the plan's
    /// way. Set only by core; a way cannot set it. Boxed, so the many
    /// steps that never name a way stay small.
    pub(crate) way: Option<Box<WayAbout>>,
}

impl Step {
    pub fn new(says: impl Into<String>) -> Step {
        Step { says: says.into(), commands: Vec::new(), undo: Vec::new(), notice: None, impact: Impact::High, way: None }
    }

    /// How much harm this step could do (see [`Impact`]).
    pub fn impact(&self) -> Impact {
        self.impact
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
            Command::WriteFile { path, content, secrets } => format!("write {path}:\n{}", hide(content, secrets)),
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
