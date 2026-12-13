//! OpenSSH's server (`sshd`): the one drop-in and the one key file wick may
//! keep, and the checked words written into them.
//!
//! In plain words: SSH is the owner's back door into the router's own
//! computer, a shell. Out of the box Ubuntu lets anyone who knows a
//! password try it. Safer is a key: a long secret that stays on the
//! owner's laptop, with only its public half on the router. Wick can keep
//! two small files for that: a list of the owner's public keys, and a rule
//! file that may switch password logins off once a key is there.
//!
//! Expert terms: `sshd_config(5)` drop-ins in `/etc/ssh/sshd_config.d/`
//! (Ubuntu's `sshd_config` includes them first, and for each keyword the
//! **first** value sshd reads wins, so wick's file is named `01-wick.conf`
//! to come before `50-cloud-init.conf`, which turns passwords on);
//! `AuthorizedKeysFile` with `%u` (the account logging in), keeping
//! `.ssh/authorized_keys` so keys already in a home folder still work;
//! `PasswordAuthentication no` and `KbdInteractiveAuthentication no` (both,
//! or PAM's keyboard-interactive prompt still asks for the password);
//! `sshd -t` (test mode: checks the whole configuration and the keys'
//! files, changes nothing); `authorized_keys` lines as `sshd(8)`,
//! "AUTHORIZED_KEYS FILE FORMAT", describes them, without options.
//!
//! Why no options in a key line: `command=`, `from=` and the rest change
//! what a key may do; a list on a web form must not be able to give a key
//! a forced command. A line here is a key type, its base64 blob, and an
//! optional plain comment, nothing else ([`SshKey`]).

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Change, Command, Look};

/// wick's drop-in. "01" sorts before Ubuntu's and cloud-init's files.
pub const DROP_IN: &str = "/etc/ssh/sshd_config.d/01-wick.conf";

/// The folder of wick's key files, one per account (`%u`).
pub const KEYS_FOLDER: &str = "/etc/ssh/wick-keys";

/// The main configuration: it is there when openssh-server is installed.
pub const MAIN_CONFIG: &str = "/etc/ssh/sshd_config";

/// The accounts on the machine (passwd(5)), readable by everyone.
pub const PASSWD: &str = "/etc/passwd";

pub const READ_MAIN: Allow = Allow::File { path: MAIN_CONFIG };
pub const READ_PASSWD: Allow = Allow::File { path: PASSWD };

pub const WRITE_DROP_IN: Change = Change::high(
    Allow::File { path: DROP_IN },
    "sets how the owner may log in over SSH; a wrong rule could lock the owner out of the router's shell",
);
pub const WRITE_KEYS: Change = Change::high(
    Allow::File { path: "/etc/ssh/wick-keys/*" },
    "lists the keys that may log in over SSH as one account; a missing key could lock the owner out of the shell",
);
pub const TEST: Change = Change::low(
    Allow::Program { program: "sshd", args: &["-t"] },
    "checks SSH's whole configuration and changes nothing; a mistake stops the step before SSH reads it",
);
pub const RELOAD: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["try-reload-or-restart", "ssh.service"] },
    "makes SSH read its rules again; open sessions stay, new logins follow the new rules",
);

/// The key file of one account.
pub fn keys_file(user: &UserName) -> String {
    format!("{KEYS_FOLDER}/{user}")
}

pub fn drop_in() -> Look {
    Look::file(DROP_IN)
}

pub fn main_config() -> Look {
    Look::file(MAIN_CONFIG)
}

pub fn passwd() -> Look {
    Look::file(PASSWD)
}

/// The board's files, for the simulated machine (`simulated.rs` gathers
/// every program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    // Synthetic (round-4 LN-5): sshd listens on port 22 in the recorded
    // `ss` answer, so openssh-server is installed; its main file was not
    // recorded. Ubuntu 24.04's, cut to the include line wick relies on.
    super::Recorded {
        asks: main_config,
        said: "# synthetic: Ubuntu 24.04's /etc/ssh/sshd_config, cut to the include line\nInclude /etc/ssh/sshd_config.d/*.conf\n",
    },
    // Synthetic: the accounts of an Ubuntu 24.04 install, cut to root and
    // the first user (`ubuntu`, as its images name it), so the lab can plan
    // SSH keys. Not the board's.
    super::Recorded {
        asks: passwd,
        said: "# synthetic: an Ubuntu 24.04 account list, cut to root and the first user\nroot:x:0:0:root:/root:/bin/bash\nubuntu:x:1000:1000:Ubuntu:/home/ubuntu:/bin/bash\n",
    },
];

pub fn test() -> Command {
    Command::program("sshd", &["-t"])
}

pub fn reload() -> Command {
    Command::program("systemctl", &["try-reload-or-restart", "ssh.service"])
}

/// What the drop-in says: the account its keys are for, and whether
/// passwords may log in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub user: UserName,
    pub passwords: bool,
}

/// The drop-in wick writes. Every value is a checked [`UserName`] or a
/// fixed word.
pub fn drop_in_text(rules: &Rules) -> String {
    let mut text =
        String::from("# Written by wick-router (admin access). wickd rewrites it; change SSH's login rules on the Admin access page.\n");
    text.push_str(&format!("# keys for: {}\n", rules.user));
    text.push_str(&format!("AuthorizedKeysFile .ssh/authorized_keys {KEYS_FOLDER}/%u\n"));
    if !rules.passwords {
        text.push_str("PasswordAuthentication no\nKbdInteractiveAuthentication no\n");
    }
    text
}

/// Read wick's own drop-in back. `None` when it is not wick's shape.
pub fn parse_drop_in(text: &str) -> Option<Rules> {
    let user = text.lines().find_map(|l| l.strip_prefix("# keys for: ")).and_then(|u| UserName::parse(u.trim()).ok())?;
    let passwords = !text.lines().any(|l| l.trim() == "PasswordAuthentication no");
    Some(Rules { user, passwords })
}

/// The key file: one key a line.
pub fn keys_text(keys: &[SshKey]) -> String {
    let mut text = String::from("# Written by wick-router (admin access): the keys that may log in as this account.\n");
    for key in keys {
        text.push_str(&key.to_string());
        text.push('\n');
    }
    text
}

/// The keys in a key file; comments and lines not in shape are skipped.
pub fn parse_keys(text: &str) -> Vec<SshKey> {
    text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| SshKey::parse(l).ok()).collect()
}

/// The account names in `/etc/passwd`.
pub fn accounts(passwd: &str) -> Vec<String> {
    passwd.lines().filter_map(|l| l.split(':').next()).filter(|n| UserName::parse(n).is_ok()).map(str::to_string).collect()
}

/// An account name as `useradd(8)` takes it on Ubuntu: a lower-case letter
/// or `_` first, then lower-case letters, digits, `_` and `-`, at most 32.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UserName(String);

/// The longest account name (useradd(8), `LOGIN_NAME_MAX` aside).
pub const USER_NAME_MOST: usize = 32;

impl UserName {
    pub fn parse(text: &str) -> Result<UserName, String> {
        let first_ok = text.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_');
        let rest_ok = text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
        if !first_ok || !rest_ok || text.len() > USER_NAME_MOST {
            return Err(format!(
                "\"{}\" is not an account name: lower-case letters, digits, _ and -, starting with a letter, at most {USER_NAME_MOST}.",
                wick_core::plan::shown(text, wick_core::plan::ECHO_MOST)
            ));
        }
        if text == "root" {
            return Err("Keys for root are not kept here: log in as your own account and use sudo.".into());
        }
        Ok(UserName(text.to_string()))
    }
}

impl fmt::Display for UserName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for UserName {
    type Error = String;
    fn try_from(text: String) -> Result<UserName, String> {
        UserName::parse(&text)
    }
}

impl From<UserName> for String {
    fn from(name: UserName) -> String {
        name.0
    }
}

/// The key types taken, each with the start of its blob in base64: the
/// blob begins with the type's name, length-prefixed (RFC 4253 section
/// 6.6; RFC 5656 section 3.1; RFC 8709 section 4; OpenSSH PROTOCOL.u2f),
/// so a pasted key whose blob is of another type, or no key at all, is
/// refused. DSA is left out (OpenSSH removed it in 9.8).
const KEY_TYPES: &[(&str, &str)] = &[
    ("ssh-ed25519", "AAAAC3NzaC1lZDI1NTE5"),
    ("ecdsa-sha2-nistp256", "AAAAE2VjZHNhLXNoYTItbmlzdHAyNTY"),
    ("ecdsa-sha2-nistp384", "AAAAE2VjZHNhLXNoYTItbmlzdHAzODQ"),
    ("ecdsa-sha2-nistp521", "AAAAE2VjZHNhLXNoYTItbmlzdHA1MjE"),
    ("sk-ssh-ed25519@openssh.com", "AAAAGnNrLXNzaC1lZDI1NTE5QG9wZW5zc2guY29t"),
    ("sk-ecdsa-sha2-nistp256@openssh.com", "AAAAInNrLWVjZHNhLXNoYTItbmlzdHAyNTZAb3BlbnNzaC5jb20"),
    ("ssh-rsa", "AAAAB3NzaC1yc2E"),
];

/// The longest key line (an RSA 16384-bit key is about 2,800 characters).
pub const KEY_LINE_MOST: usize = 4096;

/// The longest comment kept after a key.
const KEY_COMMENT_MOST: usize = 100;

/// One public key, as an `authorized_keys` line without options.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SshKey {
    kind: String,
    blob: String,
    comment: String,
}

impl SshKey {
    /// Read `<type> <base64> [comment]`.
    pub fn parse(line: &str) -> Result<SshKey, String> {
        let line = line.trim();
        if line.len() > KEY_LINE_MOST || line.chars().any(char::is_control) {
            return Err("That is not one public key line (too long, or more than one line).".into());
        }
        let mut words = line.splitn(3, ' ');
        let (kind, blob) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        let comment = words.next().unwrap_or_default().trim();
        let Some((_, start)) = KEY_TYPES.iter().find(|(name, _)| *name == kind) else {
            return Err(format!(
                "\"{}\" is not a key type wick takes (ssh-ed25519, ecdsa-sha2-nistp256/384/521, the sk- security-key kinds, ssh-rsa); options such as command= are not taken.",
                wick_core::plan::shown(kind, wick_core::plan::ECHO_MOST)
            ));
        };
        let base64 = blob.chars().all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c));
        if !base64 || !blob.starts_with(start) || blob.len() < start.len() + 16 {
            return Err(format!("The key after {kind} is not a {kind} key (paste the whole line of your .pub file)."));
        }
        if comment.len() > KEY_COMMENT_MOST || !comment.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
            return Err(format!("The comment after the key may be at most {KEY_COMMENT_MOST} plain characters."));
        }
        Ok(SshKey { kind: kind.to_string(), blob: blob.to_string(), comment: comment.to_string() })
    }

    /// The key type and its comment, for a short list on the page.
    pub fn short(&self) -> String {
        let tail: String = self.blob.chars().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect();
        let comment = if self.comment.is_empty() { String::new() } else { format!(" ({})", self.comment) };
        format!("{} ...{tail}{comment}", self.kind)
    }
}

impl fmt::Display for SshKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.comment.is_empty() {
            write!(f, "{} {}", self.kind, self.blob)
        } else {
            write!(f, "{} {} {}", self.kind, self.blob, self.comment)
        }
    }
}

impl TryFrom<String> for SshKey {
    type Error = String;
    fn try_from(text: String) -> Result<SshKey, String> {
        SshKey::parse(&text)
    }
}

impl From<SshKey> for String {
    fn from(key: SshKey) -> String {
        key.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up ed25519 public key in the right shape (not anyone's key).
    pub const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAbCdEfGhIjKlMnOpQrStUvWxYz0123456789AbCdEfGhIj owner@laptop";

    #[test]
    fn a_key_line_is_a_type_a_blob_of_that_type_and_a_plain_comment() {
        let key = SshKey::parse(KEY).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(key.to_string(), KEY);
        assert!(key.short().starts_with("ssh-ed25519 ...") && key.short().ends_with("(owner@laptop)"));
    }

    #[test]
    fn options_other_types_and_pasted_garbage_are_refused() {
        assert!(SshKey::parse(&format!("command=\"rm -rf /\" {KEY}")).is_err(), "no options");
        assert!(SshKey::parse("ssh-dss AAAAB3NzaC1kc3MAAACBAP").is_err(), "DSA");
        assert!(SshKey::parse("ssh-ed25519 AAAAB3NzaC1yc2EAAAADAQABAAABAQ").is_err(), "an RSA blob called ed25519");
        assert!(SshKey::parse("ssh-ed25519 hello").is_err());
        assert!(SshKey::parse(&format!("{KEY}\nssh-rsa x")).is_err(), "one line only");
    }

    #[test]
    fn account_names_are_useradds_and_never_root() {
        assert!(UserName::parse("ubuntu").is_ok());
        assert!(UserName::parse("_svc-1").is_ok());
        assert!(UserName::parse("root").is_err());
        assert!(UserName::parse("../etc").is_err());
        assert!(UserName::parse("Admin").is_err());
        assert!(UserName::parse("").is_err());
    }

    #[test]
    fn the_drop_in_reads_back_and_turns_off_both_password_prompts() {
        let rules = Rules { user: UserName::parse("ubuntu").unwrap_or_else(|e| panic!("{e}")), passwords: false };
        let text = drop_in_text(&rules);
        assert!(text.contains("PasswordAuthentication no\nKbdInteractiveAuthentication no\n"));
        assert!(text.contains("AuthorizedKeysFile .ssh/authorized_keys /etc/ssh/wick-keys/%u"));
        assert_eq!(parse_drop_in(&text), Some(rules));
        assert_eq!(parse_drop_in("PasswordAuthentication no\n"), None, "not wick's file");
    }

    #[test]
    fn accounts_come_from_passwd() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nubuntu:x:1000:1000::/home/ubuntu:/bin/bash\n";
        assert_eq!(accounts(passwd), vec!["ubuntu".to_string()], "root is never one wick keeps keys for");
    }
}
