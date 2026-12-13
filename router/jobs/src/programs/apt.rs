//! apt: Ubuntu's package tool. Which programs have a newer version waiting,
//! where they come from, whether security fixes install by themselves, and
//! which keys vouch for the package servers.
//!
//! Three things are read, none of them JSON (apt has no JSON output):
//!
//! - `apt list --upgradable` prints one line per package with a newer
//!   version in the package lists apt last downloaded:
//!
//!   ```text
//!   Listing... Done
//!   openssl/noble-updates,noble-security 3.0.13-0ubuntu3.7 arm64 [upgradable from: 3.0.13-0ubuntu3.6]
//!   <name>/<suites> <new version> <architecture> [upgradable from: <installed version>]
//!   ```
//!
//!   apt itself warns that this output is not a stable interface, so the
//!   reader is strict about each line and tolerant about the rest: a line
//!   that is not exactly a package line ("Listing...", "WARNING: ...", "N:
//!   ...") is skipped; text with lines but no package line at all is an
//!   error sentence. A suite ending in `-security` (`noble-security`) means
//!   the new version fixes a security problem.
//! - `/etc/apt/apt.conf.d/20auto-upgrades`: lines like
//!   `APT::Periodic::Unattended-Upgrade "1";`, which switch Ubuntu's own
//!   automatic security updates (unattended-upgrades) on or off.
//! - `/etc/apt/sources.list.d/ubuntu.sources`: the package servers, in the
//!   deb822 format (blocks of `Key: value` lines separated by blank lines),
//!   each with the key file that signs it (`Signed-By:`).
//! - `dpkg-query --show --showformat=${db:Status-Abbrev} unattended-upgrades`:
//!   whether the package that installs security fixes by itself is there.
//!   dpkg-query(1) prints the package's state in two letters and a space
//!   (`ii ` installed; `rc ` removed, its settings left), and exits 1 with
//!   "no packages found matching" when dpkg has never heard of it.
//!
//! And one file is written, by the software job's switch: the same
//! `20auto-upgrades`, whole, from [`auto_upgrades_text`]. Only
//! `APT::Periodic::<name> "<number>";` lines are written (a `//` comment
//! first), so the file can never make apt run a program (`DPkg::Pre-Invoke`)
//! or read another file (`#include`); the root helper refuses any other
//! line there.

use std::collections::BTreeMap;

use wick_core::{Allow, Answer, Look};

/// Ubuntu's own switch file for automatic updates.
pub const AUTO_UPGRADES: &str = "/etc/apt/apt.conf.d/20auto-upgrades";

/// Ubuntu 24.04's list of package servers (deb822 format).
pub const UBUNTU_SOURCES: &str = "/etc/apt/sources.list.d/ubuntu.sources";

/// The longest Debian package name this project accepts (a name is one
/// word; Debian policy sets no limit, 63 keeps it to one DNS-label size).
pub const LONGEST_PACKAGE_NAME: usize = 63;

pub const READ_UPGRADABLE: Allow = Allow::Program { program: "apt", args: &["list", "--upgradable"] };
pub const READ_AUTO_UPGRADES: Allow = Allow::File { path: AUTO_UPGRADES };
pub const READ_SOURCES: Allow = Allow::File { path: UBUNTU_SOURCES };

/// The package that installs security fixes by itself every day.
pub const UNATTENDED_PACKAGE: &str = "unattended-upgrades";

pub const READ_UNATTENDED_PACKAGE: Allow =
    Allow::Program { program: "dpkg-query", args: &["--show", "--showformat=${db:Status-Abbrev}", UNATTENDED_PACKAGE] };

/// The switch for daily package lists (apt's periodic settings, read by
/// `apt.systemd.daily` from `apt-daily.timer`).
pub const LISTS_DAILY: &str = "APT::Periodic::Update-Package-Lists";

/// The switch for security fixes installed by themselves
/// (`apt-daily-upgrade.timer` runs unattended-upgrade when it is on).
pub const SECURITY_DAILY: &str = "APT::Periodic::Unattended-Upgrade";

/// The first line wick writes into [`AUTO_UPGRADES`].
const AUTO_UPGRADES_HEADER: &str =
    "// Written by wick-router (software). Switch it on the Software and updates page; the router's own helper refuses any other kind of line here.";

/// `dpkg-query --show --showformat=${db:Status-Abbrev} unattended-upgrades`
pub fn unattended_package() -> Look {
    Look::command("dpkg-query", &["--show", "--showformat=${db:Status-Abbrev}", UNATTENDED_PACKAGE])
}

/// Is the package installed? `ii` is; any other state, or dpkg never
/// having heard of it, is not; any other failure cannot tell.
pub fn installed(answer: Option<&Answer>) -> Option<bool> {
    match answer? {
        Answer::Text(text) => {
            let state = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
            Some(state.starts_with("ii"))
        }
        Answer::Failed(why) if why.contains("no packages found") => Some(false),
        _ => None,
    }
}

/// Is this one of apt's periodic settings with a whole number, the only
/// lines wick keeps and writes in [`AUTO_UPGRADES`]?
pub fn is_periodic(name: &str, value: &str) -> bool {
    let switch = name
        .strip_prefix("APT::Periodic::")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    switch && !value.is_empty() && value.len() <= 6 && value.chars().all(|c| c.is_ascii_digit())
}

/// The whole `20auto-upgrades` for the switch: security fixes on means the
/// lists are refreshed daily too (unattended-upgrade installs only what the
/// lists offer); off keeps the lists as they were. Every other periodic
/// setting of the old file is kept; anything else in it is left out.
pub fn auto_upgrades_text(old: Option<&str>, on: bool) -> String {
    let mut settings: BTreeMap<String, String> =
        parse_settings(old.unwrap_or_default()).into_iter().filter(|(name, value)| is_periodic(name, value)).collect();
    let lists = settings.get(LISTS_DAILY).cloned().unwrap_or_else(|| "0".into());
    settings.insert(LISTS_DAILY.into(), if on { "1".into() } else { lists });
    settings.insert(SECURITY_DAILY.into(), if on { "1" } else { "0" }.into());
    let mut text = format!("{AUTO_UPGRADES_HEADER}\n");
    for (name, value) in settings {
        text.push_str(&format!("{name} \"{value}\";\n"));
    }
    text
}

/// `apt list --upgradable`
pub fn upgradable() -> Look {
    Look::command("apt", &["list", "--upgradable"])
}

/// What the board printed for these reads and files, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: upgradable, said: include_str!("../../fixtures/board/apt-list-upgradable.txt") },
    super::Recorded { asks: unattended_package, said: include_str!("../../fixtures/board/dpkg-query-unattended-upgrades.txt") },
    super::Recorded { asks: || Look::file(AUTO_UPGRADES), said: include_str!("../../fixtures/board/apt-20auto-upgrades.txt") },
    super::Recorded { asks: || Look::file(UBUNTU_SOURCES), said: include_str!("../../fixtures/board/apt-ubuntu.sources") },
];

/// A Debian package name (Debian Policy 5.6.1): lower-case letters, digits,
/// `+`, `-` and `.`, at least two characters, starting with a letter or a
/// digit. Never starts with `-`, so it can never become an option.
pub fn is_package_name(name: &str) -> bool {
    let mut chars = name.chars();
    let first_ok = chars.next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    (2..=LONGEST_PACKAGE_NAME).contains(&name.len())
        && first_ok
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
}

/// A Debian version (`2:2.10-21ubuntu0.5`): letters, digits and `.+~:-`.
fn is_version(text: &str) -> bool {
    !text.is_empty() && text.len() <= 128 && text.chars().all(|c| c.is_ascii_alphanumeric() || ".+~:-".contains(c))
}

/// One package with a newer version waiting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    /// Where the new version comes from: `noble-updates`, `noble-security`.
    pub suites: Vec<String>,
    /// The version that would be installed.
    pub version: String,
    /// The processor family it is built for (`arm64`, or `all`).
    pub arch: String,
    /// The version installed now, if apt said.
    pub from: Option<String>,
}

impl Package {
    /// The new version fixes a security problem: it is in a `-security` suite.
    pub fn security(&self) -> bool {
        self.suites.iter().any(|s| s.ends_with("-security"))
    }
}

/// Read `apt list --upgradable`. An empty list (only "Listing... Done") is
/// an empty list; text that has lines but not one package line cannot be
/// read, and says so.
pub fn parse_upgradable(text: &str) -> Result<Vec<Package>, String> {
    let mut packages = Vec::new();
    let mut other = 0usize;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with('#') || line.starts_with("Listing") || line.starts_with("WARNING") || line.starts_with("N:") {
            continue;
        }
        match parse_package(line) {
            Some(package) => packages.push(package),
            None => other += 1,
        }
    }
    if packages.is_empty() && other > 0 {
        return Err(format!("apt list --upgradable printed {other} line(s) this page cannot read, and no package line."));
    }
    Ok(packages)
}

/// `name/suite[,suite] version arch [upgradable from: old]`
fn parse_package(line: &str) -> Option<Package> {
    let (head, from) = match line.split_once(" [") {
        Some((head, rest)) => (head, Some(rest.strip_suffix(']')?)),
        None => (line, None),
    };
    let words: Vec<&str> = head.split_whitespace().collect();
    let [name_suites, version, arch] = words.as_slice() else { return None };
    let (name, suites) = name_suites.split_once('/')?;
    if !is_package_name(name) || !is_version(version) || arch.is_empty() || !arch.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let suites: Vec<String> = suites.split(',').map(str::to_string).collect();
    if suites.iter().any(|s| s.is_empty() || !s.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))) {
        return None;
    }
    let from = match from.map(|f| f.strip_prefix("upgradable from: ")) {
        None => None,
        Some(Some(old)) if is_version(old) => Some(old.to_string()),
        Some(_) => return None,
    };
    Some(Package { name: name.to_string(), suites, version: version.to_string(), arch: arch.to_string(), from })
}

/// Read apt configuration lines like `APT::Periodic::Unattended-Upgrade "1";`
/// into a map of name to value. Comments (`//`, `#`) and anything else are
/// skipped.
pub fn parse_settings(text: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with("//") || line.starts_with('#') {
            continue;
        }
        let Some((name, rest)) = line.split_once(char::is_whitespace) else { continue };
        let Some(value) = rest.trim().strip_suffix(';').and_then(|v| v.trim().strip_prefix('"')).and_then(|v| v.strip_suffix('"')) else {
            continue;
        };
        if name.chars().all(|c| c.is_ascii_alphanumeric() || ":-_".contains(c)) {
            found.insert(name.to_string(), value.to_string());
        }
    }
    found
}

/// Is this apt switch on? apt reads `"1"` and `"true"` as on (and a
/// number of days for the periodic settings, where anything but 0 is on).
pub fn switched_on(value: &str) -> bool {
    matches!(value, "true" | "yes" | "on") || value.parse::<u32>().is_ok_and(|n| n > 0)
}

/// One package source (a deb822 block).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// `deb` (programs) or `deb-src` (source code).
    pub types: String,
    /// The server: `http://ports.ubuntu.com/ubuntu-ports/`.
    pub uris: String,
    pub suites: String,
    pub components: String,
    /// The key file that signs this source, if it names one.
    pub signed_by: Option<String>,
    /// `Trusted: yes` turns apt's signature check off for this source.
    pub trusted: bool,
    /// `Enabled: no` switches the block off.
    pub enabled: bool,
}

/// Read deb822 source blocks. Comment lines (`#`) are skipped, a block ends
/// at a blank line, and a block without `Types:` or `URIs:` is not a source.
pub fn parse_sources(text: &str) -> Vec<Source> {
    let mut sources = Vec::new();
    let mut fields: BTreeMap<String, String> = BTreeMap::new();
    let mut finish = |fields: &mut BTreeMap<String, String>| {
        let field = |key: &str| fields.get(key).cloned();
        if let (Some(types), Some(uris)) = (field("types"), field("uris")) {
            sources.push(Source {
                types,
                uris,
                suites: field("suites").unwrap_or_default(),
                components: field("components").unwrap_or_default(),
                signed_by: field("signed-by").filter(|s| !s.is_empty()),
                trusted: field("trusted").is_some_and(|v| v.eq_ignore_ascii_case("yes")),
                enabled: !field("enabled").is_some_and(|v| v.eq_ignore_ascii_case("no")),
            });
        }
        fields.clear();
    };
    for line in text.lines() {
        if line.trim().is_empty() {
            finish(&mut fields);
            continue;
        }
        if line.starts_with('#') || line.starts_with(char::is_whitespace) {
            // Comments, and continuation lines (an inline key block in
            // Signed-By), are not shown.
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            fields.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    finish(&mut fields);
    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_upgradable_list_reads_every_package_and_skips_the_rest() {
        let packages = parse_upgradable(&fixture("apt-list-upgradable.txt")).unwrap_or_default();
        assert_eq!(packages.len(), 7, "the synthetic header and the Listing line are skipped");
        let openssl = packages.iter().find(|p| p.name == "openssl");
        assert_eq!(
            openssl,
            Some(&Package {
                name: "openssl".into(),
                suites: vec!["noble-updates".into(), "noble-security".into()],
                version: "3.0.13-0ubuntu3.7".into(),
                arch: "arm64".into(),
                from: Some("3.0.13-0ubuntu3.6".into()),
            })
        );
    }

    #[test]
    fn a_security_suite_marks_a_security_fix() {
        let packages = parse_upgradable(&fixture("apt-list-upgradable.txt")).unwrap_or_default();
        let security: Vec<&str> = packages.iter().filter(|p| p.security()).map(|p| p.name.as_str()).collect();
        assert_eq!(security, ["hostapd", "libssl3t64", "openssl", "tzdata"]);
    }

    #[test]
    fn an_epoch_in_a_version_is_read() {
        let packages = parse_upgradable(&fixture("apt-list-upgradable.txt")).unwrap_or_default();
        assert!(packages.iter().any(|p| p.name == "hostapd" && p.version == "2:2.10-21ubuntu0.5"));
    }

    #[test]
    fn an_empty_list_is_empty_and_nonsense_is_an_error() {
        assert_eq!(parse_upgradable("Listing... Done\n"), Ok(Vec::new()));
        assert_eq!(parse_upgradable(""), Ok(Vec::new()));
        assert!(parse_upgradable("E: Could not open lock file\n").is_err_and(|e| e.contains("cannot read")));
    }

    #[test]
    fn a_line_with_a_bad_name_or_version_is_skipped() {
        let text = "-evil/noble 1.0 arm64\nok-pkg/noble 1.0 arm64 [upgradable from: 0.9]\nbad/noble 1.0;rm arm64\nUpper/noble 1 arm64\n";
        let names: Vec<String> = parse_upgradable(text).unwrap_or_default().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["ok-pkg"]);
    }

    #[test]
    fn package_names_follow_debian_policy() {
        for good in ["openssl", "libssl3t64", "g++", "libstdc++6", "linux-image-6.8.0-151-generic", "x2"] {
            assert!(is_package_name(good), "{good}");
        }
        for bad in ["", "a", "-y", "Openssl", "open ssl", "a/b", "a;b", "--only-upgrade", ".hidden", &"a".repeat(64)] {
            assert!(!is_package_name(bad), "{bad}");
        }
    }

    #[test]
    fn the_automatic_update_switches_are_read() {
        let settings = parse_settings(&fixture("apt-20auto-upgrades.txt"));
        assert_eq!(settings.get("APT::Periodic::Unattended-Upgrade").map(String::as_str), Some("1"));
        assert!(settings.get("APT::Periodic::Update-Package-Lists").is_some_and(|v| switched_on(v)));
        assert!(!switched_on("0") && !switched_on("false"));
    }

    #[test]
    fn the_ubuntu_sources_are_signed_by_the_archive_key() {
        let sources = parse_sources(&fixture("apt-ubuntu.sources"));
        assert_eq!(sources.len(), 2);
        assert!(sources.iter().all(|s| s.signed_by.as_deref() == Some("/usr/share/keyrings/ubuntu-archive-keyring.gpg")));
        assert!(sources[1].suites.contains("noble-security"));
        assert!(sources.iter().all(|s| !s.trusted && s.enabled));
    }

    #[test]
    fn the_switch_file_keeps_the_other_periodic_settings_and_nothing_else() {
        let old = "APT::Periodic::Update-Package-Lists \"1\";\nAPT::Periodic::AutocleanInterval \"7\";\nDPkg::Pre-Invoke \"x\";\n";
        let off = auto_upgrades_text(Some(old), false);
        assert!(off.ends_with("APT::Periodic::AutocleanInterval \"7\";\nAPT::Periodic::Unattended-Upgrade \"0\";\nAPT::Periodic::Update-Package-Lists \"1\";\n"), "{off}");
        assert!(!off.contains("Pre-Invoke"));
        let on = auto_upgrades_text(None, true);
        let read = parse_settings(&on);
        assert!(read.get(SECURITY_DAILY).is_some_and(|v| switched_on(v)) && read.get(LISTS_DAILY).is_some_and(|v| switched_on(v)));
        assert!(!parse_settings(&auto_upgrades_text(None, false)).get(SECURITY_DAILY).is_some_and(|v| switched_on(v)));
    }

    #[test]
    fn the_package_is_installed_only_when_dpkg_says_ii() {
        assert_eq!(installed(Some(&Answer::Text(fixture("dpkg-query-unattended-upgrades.txt")))), Some(true));
        assert_eq!(installed(Some(&Answer::Text("rc \n".into()))), Some(false));
        let never = Answer::Failed("`dpkg-query ...` failed (exit 1): dpkg-query: no packages found matching unattended-upgrades".into());
        assert_eq!(installed(Some(&never)), Some(false));
        assert_eq!(installed(Some(&Answer::Failed("Could not start dpkg-query".into()))), None);
    }

    #[test]
    fn a_source_that_turns_off_signature_checks_is_seen() {
        let sources = parse_sources("Types: deb\nURIs: http://example.com/\nSuites: x\nComponents: main\nTrusted: yes\n");
        assert!(sources[0].trusted);
        assert_eq!(sources[0].signed_by, None);
    }
}
