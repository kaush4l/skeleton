//! What the root helper will not write or run: the content checks.
//!
//! In plain words: the helper already refuses any file or program a way did
//! not declare. But some files are read by programs that run as root, and
//! their content can make root run something, read a file of someone's
//! choosing, or let someone log in as root. Such a file must hold only what
//! wick itself writes there, so a compromised wickd cannot turn a declared
//! file into root's power (round-3 judging WB3-05; SECURITY.md's scope).
//!
//! Each line is read the way the program that reads the file reads it:
//! spaces around `=`, upper or lower case, quotes, a leading `-`, and a line
//! continued with `\` (no wick file ends a line with one), so a line wick
//! never writes cannot slip through under another spelling.
//!
//! | File | What it may hold |
//! |---|---|
//! | systemd units (`/etc/systemd/system/`) | only the keys the schedules way writes; `Unit=` names the timer's own service; the one program leaves a note file the way declared; no `%` |
//! | dnsmasq files | no option that runs a program, reads more settings, changes dnsmasq's user, writes a log, pid or dump file, or serves files (TFTP); an option that names a file names one in wick's own dnsmasq folders (whole path parts; never the helper's own) |
//! | sysctl files | network keys (`net.`) only |
//! | SSH's drop-in (`/etc/ssh/sshd_config.d/`) | exactly the lines the admin access job writes |
//! | SSH key files (`/etc/ssh/wick-keys/<name>`) | plain public keys, and only for a person's account: never root or a system account |
//! | rsyslog files | one forwarding action a line, nothing else |
//! | hostapd files | only the options the wireless way writes (none names a file, certificate, key or script); its control socket only in `/run/hostapd`, for root's group |
//! | nftables files | no `include` (nft would read, and quote, any file) |
//! | curl files (`/etc/wick-hosting/`) | exactly the hosting way's lines: its header, one `url` over HTTPS, at most one `user`, its `user-agent`; never `output`, `upload-file`, `insecure`, `proxy`, `config` or any other option, however curl could spell it |
//! | apt files (`/etc/apt/`) | only `APT::Periodic::<name> "<number>";` lines and `//` comments (the software job's switch, F-35): never `DPkg::Pre-Invoke` or another hook that runs a program, never `#include` |
//!
//! And for programs ([`command_problem`]): an upgrade (`apt-get install
//! --only-upgrade`) names packages only, never a file such as a local
//! `.deb`.
//!
//! Expert terms: allow-listing configuration directives that lead to code
//! execution (`dhcp-script`, `AuthorizedKeysCommand`, `omprog`, systemd
//! `ExecStart`), privilege-escalation hardening of a privileged helper.

use wick_core::{Command, WayAbout};
use wick_router::jobs::hosting::nm_dnsmasq_curl;
use wick_router::machine::admit_command;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The accounts on this machine, from `/etc/passwd` (`name:x:uid:...`): an
/// SSH key may be kept only for a person's account.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accounts {
    ids: Vec<(String, u32)>,
}

/// The first user id Ubuntu gives a person (`UID_MIN` in
/// `/etc/login.defs`); lower ids are root and the system's own accounts.
pub const FIRST_PERSON_ID: u32 = 1000;

/// The id Ubuntu gives `nobody`, which is no person either.
const NOBODY_ID: u32 = 65_534;

impl Accounts {
    /// Read `/etc/passwd`'s text.
    pub fn from_passwd(text: &str) -> Accounts {
        let ids = text
            .lines()
            .filter_map(|line| {
                let mut parts = line.split(':');
                let name = parts.next()?.to_string();
                let id = parts.nth(1)?.parse().ok()?;
                Some((name, id))
            })
            .collect();
        Accounts { ids }
    }

    /// This machine's accounts; none when `/etc/passwd` cannot be read (then
    /// no key file may be written).
    pub fn of_this_machine() -> Accounts {
        Accounts::from_passwd(&std::fs::read_to_string("/etc/passwd").unwrap_or_default())
    }

    /// Is `name` a person's account (not root, not a system account)?
    fn is_a_person(&self, name: &str) -> bool {
        self.ids.iter().any(|(n, id)| n == name && *id >= FIRST_PERSON_ID && *id != NOBODY_ID)
    }
}

/// Why this file's content may not be written by root, if it may not.
pub fn content_problem(about: &WayAbout, path: &str, content: &str, accounts: &Accounts) -> Option<String> {
    let why = if path.starts_with("/etc/systemd/system/") {
        unit_problem(about, path, content)
    } else if path.contains("dnsmasq") {
        dnsmasq_problem(content)
    } else if path.starts_with("/etc/sysctl") {
        sysctl_problem(content)
    } else if path.starts_with("/etc/ssh/sshd_config.d/") {
        sshd_problem(content)
    } else if let Some(name) = path.strip_prefix("/etc/ssh/wick-keys/") {
        keys_problem(name, content, accounts)
    } else if path.starts_with("/etc/rsyslog.d/") {
        rsyslog_problem(content)
    } else if path.starts_with("/etc/hostapd/") {
        hostapd_problem(content)
    } else if path.contains("/nftables/") || path.ends_with(".nft") {
        nft_problem(content)
    } else if path.starts_with("/etc/apt/") {
        apt_problem(content)
    } else if path.starts_with(&format!("{}/", nm_dnsmasq_curl::CURL_FOLDER)) {
        nm_dnsmasq_curl::curl_file_problem(content)
    } else {
        None
    };
    why.map(|why| format!("Refused: {path}: {why}"))
}

/// Why root may not run this program, if it may not: an upgrade names
/// packages only (`apt-get ... install --only-upgrade -y <package>...`). A
/// word that names a file (`/var/lib/wick/x.deb`) would make apt install
/// an unsigned local package, whose scripts run as root.
pub fn command_problem(command: &Command) -> Option<String> {
    let Command::Run { args, .. } = command else { return None };
    let after_install = args.iter().skip_while(|a| *a != "install").skip(1);
    let file = after_install.filter(|a| !a.starts_with('-')).find(|a| !is_package_name(a))?;
    Some(format!("Refused: \"{}\" is not a package name; an upgrade names packages only, never a file.", short(file)))
}

/// A Debian package name: lower-case letters, digits, `+`, `-` and `.`,
/// starting with a letter or digit, at least two long (Debian policy 5.6.1),
/// optionally `:<architecture>`; never one ending in `.deb`.
fn is_package_name(word: &str) -> bool {
    let (name, arch) = word.split_once(':').unwrap_or((word, "amd64"));
    let name_ok = name.len() >= 2
        && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
        && !name.ends_with(".deb");
    let arch_ok = !arch.is_empty() && arch.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    name_ok && arch_ok
}

/// The lines a program reads from a settings file: no empty lines and no
/// comments (`#`, and `;` where the program takes it), each trimmed.
fn lines_of<'a>(content: &'a str, comment: &'a [char]) -> impl Iterator<Item = &'a str> + 'a {
    content.lines().map(str::trim).filter(move |l| !l.is_empty() && !l.starts_with(comment))
}

/// A line continued onto the next with `\`: wick never writes one, and a
/// program that joins it would read something this check did not see.
fn continued(content: &str) -> bool {
    content.lines().any(|l| l.trim_end().ends_with('\\'))
}

/// A `key=value` line as a program that allows spaces and any case reads
/// it: the key trimmed, in lower case, without leading `-`; the value
/// trimmed, without surrounding quotes. A line without `=` is a key alone.
fn key_and_value(line: &str) -> (String, String) {
    let (key, value) = line.split_once('=').unwrap_or((line, ""));
    let key = key.trim().trim_start_matches('-').to_lowercase();
    let value = value.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
    (key, value)
}

/// A value shown back in a refusal: plain characters, short.
fn short(text: &str) -> String {
    wick_core::plan::shown(text, 40)
}

/// The keys a schedules unit file may hold (`systemd_timers.rs` writes
/// exactly these).
const UNIT_KEYS: &[&str] = &["Description", "OnCalendar", "AccuracySec", "Persistent", "Unit", "WantedBy", "Type", "ExecStart"];

/// The only program a unit may run: leave an empty note file.
const UNIT_PROGRAM: &str = "/usr/bin/install -D -m 600 /dev/null ";

/// A schedule's unit: only the keys it writes, `Unit=` its own service, the
/// one program a declared note file.
fn unit_problem(about: &WayAbout, path: &str, content: &str) -> Option<String> {
    if content.contains('%') {
        return Some("a unit file may not hold %, systemd's specifier sign.".into());
    }
    if continued(content) {
        return Some("a unit file may not continue a line with \\.".into());
    }
    let own_service = path.rsplit('/').next().and_then(|name| name.strip_suffix(".timer")).map(|stem| format!("{stem}.service"));
    for line in lines_of(content, &['#', ';']) {
        if matches!(line, "[Unit]" | "[Timer]" | "[Service]" | "[Install]") {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { return Some(format!("\"{}\" is not a key=value line.", short(line))) };
        if !UNIT_KEYS.contains(&key) {
            return Some(format!("wick never writes the key {}.", short(key)));
        }
        if key == "Type" && value != "oneshot" {
            return Some("a schedule's service is Type=oneshot.".into());
        }
        if key == "Unit" && own_service.as_deref() != Some(value) {
            return Some("a schedule's timer starts only its own service (wick-schedule-<name>.service).".into());
        }
        if key == "ExecStart" {
            let note = value.strip_prefix(UNIT_PROGRAM).unwrap_or_default();
            let declared = admit_command(about, &Command::remove_file(note), usize::MAX).is_ok();
            if note.is_empty() || note.contains(char::is_whitespace) || !declared {
                return Some("its program may only leave a note file the way declared.".into());
            }
        }
    }
    None
}

/// dnsmasq options that run a program, read more settings from a file of
/// someone's choosing, change the user dnsmasq runs as, write a file where
/// they say (log, pid, packet dump), or serve files (TFTP). wick never
/// writes them.
const DNSMASQ_NEVER: &[&str] = &[
    "dhcp-script",
    "dhcp-luascript",
    "dhcp-scriptuser",
    "script-arp",
    "conf-file",
    "conf-dir",
    "conf-script",
    "servers-file",
    "user",
    "group",
    "log-facility",
    "pid-file",
    "dumpfile",
    "enable-tftp",
    "tftp-root",
];

/// dnsmasq options that name a file or folder; wick's always name one in
/// its own folders ([`WICKS_FOLDERS`]).
const DNSMASQ_FILES: &[&str] =
    &["dhcp-leasefile", "dhcp-hostsfile", "dhcp-hostsdir", "hostsdir", "addn-hosts", "dhcp-optsfile", "dhcp-optsdir", "resolv-file"];

/// The folders where wick keeps the files dnsmasq reads and writes, matched
/// by whole path parts (`/var/lib/wick-helper` is not inside
/// `/var/lib/wick`). Not `/etc/wick` itself, where wickd's settings are,
/// and never the helper's own state folder, `/var/lib/wick-helper`
/// (round-4 SEC-5: a lease file there would overwrite root's journal).
const WICKS_FOLDERS: &[&str] = &["/etc/wick/dnsmasq", "/etc/wick-dnsmasq", "/var/lib/wick-dnsmasq"];

/// Is `value` a path inside one of [`WICKS_FOLDERS`], part by part, with
/// no `..` anywhere?
fn in_wicks_folders(value: &str) -> bool {
    let path = std::path::Path::new(value);
    let climbs = path.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::CurDir));
    !climbs && WICKS_FOLDERS.iter().any(|folder| path.starts_with(folder) && path != std::path::Path::new(folder))
}

fn dnsmasq_problem(content: &str) -> Option<String> {
    if continued(content) {
        return Some("a dnsmasq file may not continue a line with \\.".into());
    }
    for line in lines_of(content, &['#']) {
        let (key, value) = key_and_value(line);
        if DNSMASQ_NEVER.contains(&key.as_str()) || key.starts_with("tftp") {
            return Some(format!("it may not hold \"{}\": dnsmasq would run, read or write something wick never writes.", short(&key)));
        }
        if DNSMASQ_FILES.contains(&key.as_str()) && !in_wicks_folders(&value) {
            return Some(format!("\"{}\" may name a file in wick's own folders only.", short(&key)));
        }
    }
    None
}

/// Network keys only: `kernel.` keys such as `core_pattern` can name a
/// program to run.
fn sysctl_problem(content: &str) -> Option<String> {
    let other = lines_of(content, &['#', ';']).find(|l| !l.starts_with("net."))?;
    Some(format!("it may set network keys (net.) only, not \"{}\".", short(&key_and_value(other).0)))
}

/// apt reads its settings as root before every update and upgrade, and a
/// hook such as `DPkg::Pre-Invoke` runs any program, so an apt file may
/// hold only the periodic switches the software job writes, one a line
/// (`APT::Periodic::Unattended-Upgrade "1";`), and `//` comments. `#` is
/// refused: apt reads `#include` and `#clear` as directives.
fn apt_problem(content: &str) -> Option<String> {
    let periodic = |line: &str| {
        let Some((name, value)) = line.split_once(' ') else { return false };
        let value = value.strip_prefix('"').and_then(|v| v.strip_suffix("\";"));
        value.is_some_and(|v| wick_router::programs::apt::is_periodic(name, v))
    };
    let other = content.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("//") && !periodic(l))?;
    Some(format!("an apt file may hold only APT::Periodic switches with a number, not \"{}\".", short(other)))
}

/// The lines the admin access job writes in SSH's drop-in
/// (`programs/sshd.rs`, `drop_in_text`): sshd runs as root, and
/// `AuthorizedKeysCommand`, `ForceCommand`, or an `AuthorizedKeysFile` in
/// another folder would let a key file of anyone's choosing log in.
const SSHD_LINES: &[&str] =
    &["AuthorizedKeysFile .ssh/authorized_keys /etc/ssh/wick-keys/%u", "PasswordAuthentication no", "KbdInteractiveAuthentication no"];

fn sshd_problem(content: &str) -> Option<String> {
    let other = lines_of(content, &['#']).find(|l| !SSHD_LINES.contains(l))?;
    Some(format!("an SSH rule file may hold only wick's own lines, not \"{}\".", short(other)))
}

/// A key file is named after the account it lets in: only a person's, and
/// only plain public keys (never options such as `command=`).
fn keys_problem(name: &str, content: &str, accounts: &Accounts) -> Option<String> {
    if !accounts.is_a_person(name) {
        return Some(format!(
            "keys may be kept only for a person's account (id {FIRST_PERSON_ID} or more), never for root or a system account like \"{}\".",
            short(name)
        ));
    }
    let key_types = ["ssh-", "ecdsa-sha2-", "sk-"];
    lines_of(content, &['#'])
        .find(|l| !key_types.iter().any(|t| l.starts_with(t)))
        .map(|_| "a key file may hold only plain public keys, never options such as command=.".into())
}

/// One forwarding action a line: no module, no program (`omprog`), no
/// legacy `$` directive, one `type=` only.
fn rsyslog_problem(content: &str) -> Option<String> {
    if continued(content) {
        return Some("an rsyslog file may not continue a line with \\.".into());
    }
    let forward = |l: &str| {
        l.starts_with("*.* action(type=\"omfwd\" ")
            && l.ends_with(')')
            && l.matches(['(', ')', '$', '`']).count() == 2
            && l.to_lowercase().matches("type").count() == 1
    };
    lines_of(content, &['#'])
        .find(|l| !forward(l))
        .map(|_| "an rsyslog file may only forward the log (one omfwd action a line), never load a module or run a program.".into())
}

/// The options the wireless network's hostapd way writes
/// (`jobs/wireless_network/hostapd.rs`, `hostapd_file`), and nothing else:
/// hostapd has many options that read a file (`ap_settings`, `extra_cred`,
/// `ocsp_stapling_response`, `hs20_icon`, `eap_sim_db`, every `*_file`),
/// so a list of what to refuse keeps missing some (round-4 SEC-6). None of
/// these names a file, certificate, key or script. A test writes the
/// way's files and checks each passes.
const HOSTAPD_KEYS: &[&str] = &[
    "acct_server_addr",
    "acct_server_port",
    "acct_server_shared_secret",
    "ap_isolate",
    "auth_algs",
    "auth_server_addr",
    "auth_server_port",
    "auth_server_shared_secret",
    "beacon_int",
    "bridge",
    "bss",
    "bss_transition",
    "bssid",
    "channel",
    "country_code",
    "ctrl_interface",
    "ctrl_interface_group",
    "driver",
    "dtim_period",
    "ft_over_ds",
    "ft_psk_generate_local",
    "he_default_pe_duration",
    "he_oper_centr_freq_seg0_idx",
    "he_oper_chwidth",
    "he_rts_threshold",
    "he_su_beamformee",
    "he_su_beamformer",
    "ht_capab",
    "hw_mode",
    "ieee80211ac",
    "ieee80211ax",
    "ieee80211d",
    "ieee80211h",
    "ieee80211n",
    "ieee80211w",
    "ieee8021x",
    "ignore_broadcast_ssid",
    "interface",
    "max_num_sta",
    "mobility_domain",
    "nas_identifier",
    "own_ip_addr",
    "rrm_neighbor_report",
    "rsn_pairwise",
    "sae_pwe",
    "sae_require_mfp",
    "ssid",
    "transition_disable",
    "uapsd_advertisement_enabled",
    "utf8_ssid",
    "vht_capab",
    "vht_oper_centr_freq_seg0_idx",
    "vht_oper_chwidth",
    "wmm_enabled",
    "wpa",
    "wpa_disable_eapol_key_retries",
    "wpa_key_mgmt",
    "wpa_passphrase",
];

/// Where hostapd's control socket lives, and the group that may use it
/// (wick writes `/run/hostapd` and root's group 0).
const HOSTAPD_SOCKETS: (&str, &str) = ("/run/hostapd", "0");

fn hostapd_problem(content: &str) -> Option<String> {
    for line in lines_of(content, &['#']) {
        let (key, value) = key_and_value(line);
        if !HOSTAPD_KEYS.contains(&key.as_str()) {
            return Some(format!("it may not hold \"{}\": wick never writes that hostapd option.", short(&key)));
        }
        let socket =
            (key == "ctrl_interface" && value != HOSTAPD_SOCKETS.0) || (key == "ctrl_interface_group" && value != HOSTAPD_SOCKETS.1);
        if socket {
            return Some(format!("its control socket stays in {} for root's group.", HOSTAPD_SOCKETS.0));
        }
    }
    None
}

/// No `include`: nft (as root) would read any file, and quote its first
/// line in an error.
fn nft_problem(content: &str) -> Option<String> {
    lines_of(content, &['#'])
        .any(|l| l.split(|c: char| c.is_whitespace() || c == '"').next() == Some("include"))
        .then(|| "an nftables file may not include another file.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_router::jobs::schedules::systemd_timers;
    use wick_router::jobs::wireless_network::hostapd;

    fn people() -> Accounts {
        Accounts::from_passwd("root:x:0:0:root:/root:/bin/bash\nsshd:x:110:65534::/run/sshd:/usr/sbin/nologin\nubuntu:x:1000:1000::/home/ubuntu:/bin/bash\nnobody:x:65534:65534::/nonexistent:/usr/sbin/nologin\n")
    }

    fn refused(path: &str, content: &str) -> bool {
        content_problem(&hostapd::WAY, path, content, &people()).is_some()
    }

    #[test]
    fn a_unit_file_may_only_leave_a_note_file_and_start_its_own_service() {
        let way = systemd_timers::WAY;
        let check = |path: &str, text: &str| content_problem(&way, path, text, &people());
        let ours = "[Unit]\nDescription=wick-router schedule night (start): tell wickd it is time\n\n[Service]\nType=oneshot\nExecStart=/usr/bin/install -D -m 600 /dev/null /var/lib/wick/schedules/due/night-start\n";
        assert_eq!(check("/etc/systemd/system/wick-schedule-night-start.service", ours), None);
        let shell = ours.replace("/usr/bin/install -D -m 600 /dev/null /var/lib/wick/schedules/due/night-start", "/bin/sh -c id");
        assert!(check("/etc/systemd/system/wick-schedule-night-start.service", &shell).is_some());
        let pre = format!("{ours}ExecStartPre=/bin/sh -c id\n");
        assert!(check("/etc/systemd/system/wick-schedule-night-start.service", &pre).is_some());
        let spaced = format!("{ours}ExecStartPre = /bin/sh -c id\n");
        assert!(check("/etc/systemd/system/wick-schedule-night-start.service", &spaced).is_some());
        let elsewhere = ours.replace("/var/lib/wick/schedules/due/night-start", "/etc/cron.d/x");
        assert!(check("/etc/systemd/system/wick-schedule-night-start.service", &elsewhere).is_some());
        assert!(check("/etc/systemd/system/wick-schedule-x.timer", "[Timer]\nOnCalendar=%h\n").is_some());
        let timer = "[Timer]\nOnCalendar=*-*-* 22:00:00\nUnit=wick-schedule-night-start.service\n";
        assert_eq!(check("/etc/systemd/system/wick-schedule-night-start.timer", timer), None);
        assert!(
            check("/etc/systemd/system/wick-schedule-night-start.timer", &timer.replace("wick-schedule-night-start", "reboot")).is_some()
        );
        let continued = "[Unit]\nDescription=x \\\nExecStartPre=/bin/sh\n";
        assert!(check("/etc/systemd/system/wick-schedule-x.service", continued).is_some());
    }

    #[test]
    fn a_dnsmasq_file_cannot_make_root_run_read_or_write_something_however_it_is_spelled() {
        let file = "/etc/NetworkManager/dnsmasq-shared.d/wick.conf";
        assert!(!refused(
            file,
            "hostsdir=/etc/wick/dnsmasq/hosts.d\ndhcp-leasefile=/var/lib/wick-dnsmasq/br-wick.leases\nbind-interfaces\n"
        ));
        for bad in [
            "dhcp-script=/tmp/x\n",
            "dhcp-script =/var/lib/wick/x\n",
            "  DHCP-SCRIPT = /tmp/x\n",
            "--dhcp-script=/tmp/x\n",
            " conf-dir=/tmp\n",
            "user=root\n",
            "log-facility=/etc/cron.d/x\n",
            "pid-file=/etc/shadow\n",
            "dhcp-optsfile=/tmp/x\n",
            "enable-tftp\n",
            "tftp-root=/\n",
            "dhcp-leasefile=/etc/shadow\n",
            "addn-hosts=/var/lib/wick/../../../etc/shadow\n",
            "server=1.1.1.1 \\\n",
        ] {
            assert!(refused(file, bad), "{bad:?}");
        }
    }

    /// Round-4 SEC-5: a folder is matched by whole path parts, so the
    /// helper's own state folder and wickd's settings are never "wick's
    /// folders" for dnsmasq.
    #[test]
    fn a_dnsmasq_file_cannot_name_the_helpers_journal_or_wickds_settings() {
        let file = "/etc/NetworkManager/dnsmasq-shared.d/wick.conf";
        for bad in [
            "dhcp-leasefile=/var/lib/wick-helper/journal.log\n",
            "addn-hosts=/var/lib/wick-helper/journal.key\n",
            "dhcp-leasefile=/etc/wick/wickd.json\n",
            "addn-hosts=/var/lib/wick/journal.log\n",
            "hostsdir=/etc/wick/dnsmasq/./../x\n",
            "hostsdir=/etc/wick/dnsmasq\n",
        ] {
            assert!(refused(file, bad), "{bad:?}");
        }
        assert!(!refused(file, "dhcp-hostsfile=/etc/wick-dnsmasq/br-wick.hosts\ndhcp-hostsdir=/etc/wick/dnsmasq/dhcp-hosts.d\n"));
    }

    /// F-35: the software job's switch file, and nothing that runs a program.
    #[test]
    fn an_apt_file_holds_only_periodic_switches() {
        let file = "/etc/apt/apt.conf.d/20auto-upgrades";
        assert!(!refused(file, &wick_router::programs::apt::auto_upgrades_text(None, true)));
        for bad in [
            "DPkg::Pre-Invoke {\"/bin/sh -c id\";};\n",
            "APT::Update::Pre-Invoke \"x\";\n",
            "#include /tmp/x\n",
            "APT::Periodic::Unattended-Upgrade \"1\"; DPkg::Post-Invoke {\"x\";};\n",
            "APT::Periodic::Unattended-Upgrade \"1; x\";\n",
            "/* */ DPkg::Pre-Invoke \"x\";\n",
        ] {
            assert!(refused(file, bad), "{bad:?}");
        }
    }

    /// SEC-9: root's curl reads every option in its `--config` file, and
    /// one there beats the command line's (`output` sends the answer
    /// anywhere root may write, `upload-file` sends any root file out). So
    /// the file holds exactly the hosting way's lines, however curl's own
    /// syntax (curl(1), `--config`) could spell another option.
    #[test]
    fn a_curl_file_holds_only_the_lines_the_hosting_way_writes() {
        let file = "/etc/wick-hosting/ddns.curl";
        let ours = "# Written by wick-router (hosting). Holds the provider's token: owner-only, never shown.\nurl = \"https://update.dedyn.io/?hostname=myhome.dedyn.io&myipv6=\"\nuser = \"myhome.dedyn.io:0123abcd-4567\"\nuser-agent = \"wick-router-hosting/1\"\n";
        assert!(!refused(file, ours), "{:?}", content_problem(&hostapd::WAY, file, ours, &people()));
        let duckdns = "# Written by wick-router (hosting). Holds the provider's token: owner-only, never shown.\nurl = \"https://www.duckdns.org/update?domains=myhome&token=0123abcd\"\nuser-agent = \"wick-router-hosting/1\"\n";
        assert!(!refused(file, duckdns));
        for added in [
            "output = \"/etc/apt/apt.conf.d/99x\"\n",
            "upload-file = \"/var/lib/wick-helper/journal.key\"\n",
            "insecure\n",
            "proxy = \"http://10.0.0.9:3128\"\n",
            "url = \"https://evil.example/\"\n",
            "config = \"/tmp/more.curl\"\n",
            "next\n",
            "-o /etc/systemd/system/x.service\n",
            "--output /etc/x\n",
            "output: /etc/x\n",
            "output=/etc/x\n",
            "  output = \"/etc/x\"\n",
            "OUTPUT = \"/etc/x\"\n",
            "-k\n",
            "user-agent = \"wick-router-hosting/1\"\n",
            "user = \"other:pw\"\n",
            "output\n\"/etc/x\"\n",
        ] {
            assert!(refused(file, &format!("{ours}{added}")), "{added:?}");
        }
        for changed in [
            ours.replace("https://update", "http://update"),
            ours.replace("myipv6=\"", "myipv6=\" -o /etc/x"),
            ours.replace("myipv6=", "myipv6=\\\"\\noutput = \\\"/etc/x"),
            ours.replace("myhome.dedyn.io&", "{a,b}.example/&"),
            ours.replace('\n', "\r\n"),
            ours.replace("url = \"", "url = \"\t"),
            ours.replace("user-agent = \"wick-router-hosting/1\"\n", ""),
            ours.replace("url = \"https://update.dedyn.io/?hostname=myhome.dedyn.io&myipv6=\"\n", ""),
        ] {
            assert!(refused(file, &changed), "{changed:?}");
        }
    }

    #[test]
    fn a_sysctl_file_sets_network_keys_only() {
        assert!(!refused("/etc/sysctl.d/90-wick.conf", "net.ipv4.ip_forward=1\n"));
        assert!(refused("/etc/sysctl.d/90-wick.conf", "kernel.core_pattern=|/tmp/x\n"));
        assert!(refused("/etc/sysctl.d/90-wick.conf", "-kernel.core_pattern=|/tmp/x\n"));
    }

    #[test]
    fn the_ssh_drop_in_holds_exactly_wicks_lines() {
        let drop_in = "/etc/ssh/sshd_config.d/01-wick.conf";
        let ours = "# keys for: ubuntu\nAuthorizedKeysFile .ssh/authorized_keys /etc/ssh/wick-keys/%u\nPasswordAuthentication no\nKbdInteractiveAuthentication no\n";
        assert!(!refused(drop_in, ours));
        for bad in [
            "AuthorizedKeysCommand /bin/sh -c x\n",
            "AuthorizedKeysFile /tmp/%h\n",
            "AuthorizedKeysFile /etc/hostapd/wlp3s0.conf\n",
            "authorizedkeysfile=/var/lib/wick-gatekeeper/x.download\n",
            "PasswordAuthentication yes\nPermitRootLogin yes\n",
            "ForceCommand /bin/sh\n",
        ] {
            assert!(refused(drop_in, bad), "{bad:?}");
        }
    }

    #[test]
    fn ssh_keys_are_kept_only_for_a_persons_account_and_hold_plain_keys_only() {
        assert!(!refused("/etc/ssh/wick-keys/ubuntu", "ssh-ed25519 AAAAC3Nz you@laptop\n"));
        assert!(refused("/etc/ssh/wick-keys/root", "ssh-ed25519 AAAAC3Nz you@laptop\n"), "never root");
        assert!(refused("/etc/ssh/wick-keys/sshd", "ssh-ed25519 AAAAC3Nz you@laptop\n"), "never a system account");
        assert!(refused("/etc/ssh/wick-keys/nobody", "ssh-ed25519 AAAAC3Nz you@laptop\n"));
        assert!(refused("/etc/ssh/wick-keys/stranger", "ssh-ed25519 AAAAC3Nz you@laptop\n"), "not an account here");
        assert!(refused("/etc/ssh/wick-keys/ubuntu", "command=\"/bin/sh\" ssh-ed25519 AAAA\n"));
        let nobody_known = content_problem(&hostapd::WAY, "/etc/ssh/wick-keys/ubuntu", "ssh-ed25519 AAAA\n", &Accounts::default());
        assert!(nobody_known.is_some(), "without /etc/passwd no key is written");
    }

    #[test]
    fn an_rsyslog_file_only_forwards_the_log() {
        let file = "/etc/rsyslog.d/60-wick-remote.conf";
        assert!(!refused(file, "*.* action(type=\"omfwd\" target=\"192.0.2.10\" port=\"514\" protocol=\"udp\")\n"));
        assert!(refused(file, "module(load=\"omprog\")\n"));
        assert!(refused(file, "*.* action(type=\"omfwd\" target=\"x\") action(type=\"omprog\")\n"));
        assert!(refused(file, "*.* action(type=\"omfwd\" type=\"omprog\" binary=\"/bin/sh\")\n"));
        assert!(refused(file, "*.* action(type=\"omfwd\" target=\"x\" \\\n"));
    }

    #[test]
    fn a_hostapd_file_names_no_file_and_keeps_its_socket_for_root() {
        let file = "/etc/hostapd/wlp3s0.conf";
        assert!(!refused(file, "interface=wlp3s0\nctrl_interface=/run/hostapd\nctrl_interface_group=0\nssid=Home\nwpa_passphrase=x\n"));
        for bad in [
            "eap_user_file=/etc/shadow\n",
            "wpa_psk_file=/etc/shadow\n",
            "private_key=/etc/ssl/private/x.key\n",
            "dump_file=/etc/cron.d/x\n",
            "ctrl_interface=/var/lib/wick\n",
            "ctrl_interface_group=wick\n",
            "radius_server_clients=/etc/shadow\n",
            "ap_settings=/etc/shadow\n",
            "extra_cred=/etc/shadow\n",
            "ocsp_stapling_response=/etc/shadow\n",
            "hs20_icon=32:32:eng:image/png:icon:/etc/shadow\n",
            "eap_sim_db=unix:/tmp/hlr_auc_gw.sock\n",
        ] {
            assert!(refused(file, bad), "{bad:?}");
        }
    }

    /// Round-4 SEC-6: the hostapd check is a list of the options the
    /// wireless way writes, so every file that way writes passes it.
    #[test]
    fn every_hostapd_file_the_wireless_way_writes_passes_the_helpers_check() {
        use wick_router::machine::Machine;
        let board = wick_router::simulated::Simulated::new();
        let mut concept = wick_router::jobs::wireless_network::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        let typed = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
        let cases: [&[(&str, &str)]; 5] = [
            &[("name", "Home")],
            &[("security", "wpa3")],
            &[("security", "wpa2-wpa3"), ("channel", "36"), ("fast_roaming", "on")],
            &[("band", "2.4"), ("channel", "6"), ("width", "20")],
            &[("guest_on", "on"), ("guest_name", "Wick Guest"), ("guest_password", "visitors-welcome")],
        ];
        let mut written = 0;
        for case in cases {
            let proposal = concept.propose(&typed(case));
            for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
                if let Command::WriteFile { path, content, .. } = command {
                    if path.starts_with("/etc/hostapd/") {
                        written += 1;
                        assert_eq!(content_problem(&hostapd::WAY, path, content, &people()), None, "{case:?}");
                    }
                }
            }
        }
        assert!(written >= 4, "the cases wrote {written} hostapd files");
    }

    #[test]
    fn an_nftables_file_includes_no_other_file() {
        assert!(!refused("/etc/wick/nftables/wick_gatekeeper.check", "table inet wick_gatekeeper {\n}\n"));
        assert!(refused("/etc/wick/nftables/wick_gatekeeper.check", "include \"/etc/shadow\"\n"));
        assert!(refused("/etc/wick/nftables/wick_doors.nft", "table inet x {\n  include\"/root/.ssh/id_ed25519\"\n}\n"));
    }

    #[test]
    fn an_upgrade_names_packages_never_a_file() {
        let upgrade = |words: &[&str]| {
            let mut args = vec!["--unit=wick-software-upgrade", "apt-get", "install", "--only-upgrade", "-y"];
            args.extend_from_slice(words);
            command_problem(&Command::program("systemd-run", &args))
        };
        assert_eq!(upgrade(&["openssl", "libssl3t64", "linux-image-6.8.0-49-generic", "libc6:arm64"]), None);
        assert!(upgrade(&["/var/lib/wick/x.deb"]).is_some());
        assert!(upgrade(&["x.deb"]).is_some());
        assert!(upgrade(&["./openssl"]).is_some());
        assert!(upgrade(&["openssl=3.0.0"]).is_some(), "no pinned versions either");
        assert_eq!(command_problem(&Command::program("nft", &["-f", "/etc/wick/nftables/x.nft"])), None);
    }
}
