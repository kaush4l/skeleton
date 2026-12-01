//! NetworkManager keyfiles: the profile files in
//! `/etc/NetworkManager/system-connections/`, written only from checked
//! values.
//!
//! A profile that holds a secret (a Wi-Fi password, a WireGuard private key)
//! cannot be changed with `nmcli connection modify`: the secret would ride on
//! the command line, where every user of the router can read it
//! (`/proc/<pid>/cmdline`; docs/standard.md F-07). So those ways write the
//! whole profile file instead, owner-only (the machine writes a file that
//! holds a secret with mode 0600), and then ask NetworkManager to read it
//! again (`nmcli connection reload`).
//!
//! The format is GLib's key file: `[group]` lines, then `key=value` lines.
//! A value is written with GLib's escapes (`\\` for a backslash, `\s` for a
//! leading space); the checked types that reach this file already refuse
//! line breaks and control characters, so no value can start a new line, a
//! new key or a new group. [`Keyfile::render`] refuses (returns `None`) if
//! one ever does.
//!
//! Nothing here reads a keyfile: they hold secrets, and the ways read a
//! profile's plain fields with `nmcli -t -f ...` instead. (The tunnel's
//! WireGuard way reads back the one file wick wrote itself, for its own key.)

/// Where NetworkManager keeps profiles it reads from disk.
pub const FOLDER: &str = "/etc/NetworkManager/system-connections";

/// The keyfile path of a profile: `<folder>/<name>.nmconnection`.
pub fn path(profile: &str) -> String {
    format!("{FOLDER}/{profile}.nmconnection")
}

/// A keyfile being written: a comment at the top, then groups of keys, each
/// with an optional comment line above it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keyfile {
    comment: String,
    groups: Vec<Group>,
    /// A comment for the next group.
    pending: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Group {
    comment: Option<String>,
    name: String,
    keys: Vec<(String, String)>,
}

impl Keyfile {
    /// A new file whose first line is `# <comment>`.
    pub fn new(comment: &str) -> Keyfile {
        Keyfile { comment: comment.to_string(), ..Keyfile::default() }
    }

    /// A comment line written just above the next group (`# peer: phone`).
    pub fn note(mut self, comment: &str) -> Keyfile {
        self.pending = Some(comment.to_string());
        self
    }

    /// Start a group: `[connection]`.
    pub fn group(mut self, name: &str) -> Keyfile {
        let comment = self.pending.take();
        self.groups.push(Group { comment, name: name.to_string(), keys: Vec::new() });
        self
    }

    /// Add `key=value` to the last group. The value is escaped here.
    pub fn set(mut self, key: &str, value: &str) -> Keyfile {
        if let Some(group) = self.groups.last_mut() {
            group.keys.push((key.to_string(), escape(value)));
        }
        self
    }

    /// The file's text, or `None` if any part could break out of its line
    /// (a control character), which the checked types make impossible.
    pub fn render(&self) -> Option<String> {
        let clean = |text: &str| !text.chars().any(char::is_control);
        let mut text = format!("# {}\n", self.comment);
        for group in &self.groups {
            if !clean(&group.name) || group.name.contains(['[', ']']) || !group.comment.as_deref().is_none_or(clean) {
                return None;
            }
            text.push('\n');
            if let Some(comment) = &group.comment {
                text.push_str(&format!("# {comment}\n"));
            }
            text.push_str(&format!("[{}]\n", group.name));
            for (key, value) in &group.keys {
                if !clean(key) || !clean(value) || key.contains('=') {
                    return None;
                }
                text.push_str(&format!("{key}={value}\n"));
            }
        }
        clean(&self.comment).then_some(text)
    }
}

/// GLib key-file escapes for a string value: a backslash becomes `\\`, and a
/// leading space `\s` (GLib would drop it otherwise).
pub fn escape(value: &str) -> String {
    let doubled = value.replace('\\', "\\\\");
    match doubled.strip_prefix(' ') {
        Some(rest) => format!("\\s{rest}"),
        None => doubled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyfile_has_its_comment_groups_and_keys_in_order() {
        let file = Keyfile::new("Written by wick-router.").group("connection").set("id", "wick-wg0").group("ipv4").set("method", "manual");
        assert_eq!(file.render().as_deref(), Some("# Written by wick-router.\n\n[connection]\nid=wick-wg0\n\n[ipv4]\nmethod=manual\n"));
    }

    #[test]
    fn a_note_goes_just_above_its_group() {
        let file = Keyfile::new("x")
            .group("wireguard")
            .set("listen-port", "51820")
            .note("peer: phone")
            .group("wireguard-peer.abc=")
            .set("allowed-ips", "10.8.0.2/32;");
        assert_eq!(
            file.render().as_deref(),
            Some("# x\n\n[wireguard]\nlisten-port=51820\n\n# peer: phone\n[wireguard-peer.abc=]\nallowed-ips=10.8.0.2/32;\n")
        );
        assert_eq!(Keyfile::new("x").note("a\n[evil]").group("g").render(), None);
    }

    #[test]
    fn a_backslash_and_a_leading_space_are_escaped() {
        assert_eq!(escape("a\\b"), "a\\\\b");
        assert_eq!(escape(" pass word"), "\\spass word");
        assert_eq!(escape("plain;text#x"), "plain;text#x");
    }

    #[test]
    fn nothing_can_start_a_new_line_or_group() {
        assert_eq!(Keyfile::new("x").group("wifi").set("ssid", "Cafe\n[connection]").render(), None);
        assert_eq!(Keyfile::new("x").group("wifi]\n[ipv4").render(), None);
        assert_eq!(Keyfile::new("x\nid=evil").render(), None);
    }

    #[test]
    fn the_path_is_the_profile_name_in_networkmanagers_folder() {
        assert_eq!(path("guest-a9000"), "/etc/NetworkManager/system-connections/guest-a9000.nmconnection");
    }
}
