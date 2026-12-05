//! The command line: what `wickd` was asked to do.
//!
//! ```text
//! wickd [--settings DIR] [--listen ADDR:PORT]... [--machine linux|simulated]
//!       [--mode observe|apply] [--helper SOCKET] [--dev]
//! wickd password [--settings DIR]     set the admin password (asked, not echoed)
//! wickd token [--settings DIR] [--name NAME] [--scope read|plan|apply] [--people]
//!                                     make a new named MCP token (shown once)
//! wickd apply-kept [--stage before-network|after-network] [--settings DIR]
//!       [--machine linux|simulated] [--mode observe|apply] [--helper SOCKET]
//!                                     put back, once at boot, what the owner kept
//! wickd helper [--socket PATH] [--group NAME] [--state DIR] [--set KEY=VALUE]...
//!                                     the root helper: runs what the ways declared,
//!                                     for wickd, over a Unix socket (helper.rs)
//! wickd check [--settings DIR] [--machine linux|simulated] [--helper SOCKET]
//!                                     run the auto check once: read-only tests,
//!                                     exit 0 fine, 1 a problem, 2 could not run
//! wickd wake MAC BROADCAST            send one Wake-on-LAN packet (a plan's step)
//! wickd usage-snapshot MONTHS         add the link counters to their history
//!                                     (a plan's step, usually a timetable line's)
//! wickd verify-release FILE SIG --installed X.Y.Z --target TRIPLE [--allow-older]
//!                                       check a release's signature before installing it
//! wickd owner-check-release FILE SIG --key FILE [--installed X.Y.Z] [--target TRIPLE]
//!                                       the owner's own check against a key file: NOT A TRUST DECISION
//! wickd blocklist-summary             the blocklist's downloads and files, counted
//!                                     (a look; round-4 S-1)
//! wickd blocklist-build WHAT          build (or put back) the blocklist's files
//!                                     outside wickd's memory (a plan's step)
//! wickd install [--apply] [--first-guard-on | --first-guard-off]
//!                                     put wick on this machine in one step:
//!                                     the plan, then (--apply, root) the steps
//! wickd uninstall [--apply] [--erase] take wick off this machine again
//!                                     (--erase: its stores too, after a word)
//! wickd --version                     the version and the commit it was built from
//! wickd --help
//! ```
//!
//! Plain `std::env::args`, no parsing library: the list is short. Anything
//! unknown is an error with a sentence, never ignored. `--dev` skips the
//! login and the MCP token, so it is refused with the real machine.

use std::path::PathBuf;

use crate::boot::Stage;

/// Which machine to drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineKind {
    Linux,
    Simulated,
}

/// What to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Serve(Serve),
    Password {
        settings: Option<PathBuf>,
    },
    Token {
        settings: Option<PathBuf>,
        scope: String,
        name: String,
        /// The token may see who is at home: Devices and Usage (A99, D-10).
        people: bool,
    },
    /// Put back what the owner kept, once at boot, then exit (`boot.rs`):
    /// one stage, as its unit file says, or both when run by hand.
    ApplyKept(Serve, Stage),
    /// Run the auto check once and print what it found (`auto_check.rs`);
    /// always in observe mode: it only looks.
    Check(Serve),
    /// Serve as the root helper (`helper.rs`).
    Helper(crate::helper::Options),
    /// Erase wick's own stores, after the owner types the word
    /// (`reset.rs`): the next start is a first start.
    Reset {
        settings: Option<PathBuf>,
        state: Option<PathBuf>,
    },
    /// Put wick on this machine in one step (`install.rs`, F-55), or take
    /// it off again (`wickd uninstall`, F-87): the plan alone, or with
    /// `--apply` the steps too.
    Install(crate::install::Wish),
    /// Send one Wake-on-LAN packet: the devices job's plan step
    /// (`wick_router::programs::wickd::send_wake`).
    Wake {
        mac: String,
        broadcast: String,
    },
    /// Add the link counters to their history, keeping this many months:
    /// the usage job's plan step (`wick_router::programs::wickd::take_snapshot`).
    UsageSnapshot {
        months: u32,
    },
    /// A small command a job gives wickd, run as a look or a plan step in
    /// a process of its own (`wick_router::registry::JOB_COMMANDS`): its
    /// words, the command's name first.
    ForAJob(Vec<String>),
    /// Check a release file against its signature file and the pinned key,
    /// installing nothing (`wick_router::release`).
    VerifyRelease(VerifyRelease),
    /// The owner's own check against a key file they hold: never a trust
    /// decision, and never what an installer calls.
    OwnerCheckRelease(OwnerCheckRelease),
    Version,
    Help,
}

/// `wickd verify-release`'s words. The installer's check, so it has no key
/// option (the key is the pinned one) and the installed version and the
/// board's target are not optional: a caller that forgot them must fail, not
/// be given a default that weakens the check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyRelease {
    pub file: PathBuf,
    pub signature: PathBuf,
    pub installed: String,
    pub target: String,
    pub allow_older: bool,
}

/// `wickd owner-check-release`'s words: the owner's check of a signature
/// against a key file of their own. It trusts that file, so its answer says
/// it is not a trust decision and it exits 3 even when the signature is good.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerCheckRelease {
    pub file: PathBuf,
    pub signature: PathBuf,
    pub key: PathBuf,
    /// The installed version; 0.0.0 (nothing installed) when not given.
    pub installed: Option<String>,
    pub target: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Serve {
    pub settings: Option<PathBuf>,
    pub listen: Vec<String>,
    pub machine: MachineKind,
    pub mode: Option<String>,
    /// The root helper's socket (the unit files say it, so the board never
    /// depends on a key someone may forget in `wickd.json`); unset:
    /// `wickd.json`'s `helper`, if any.
    pub helper: Option<PathBuf>,
    pub dev: bool,
}

pub const HELP: &str = "\
wickd: router software you can read.

  wickd [--settings DIR] [--listen ADDR:PORT]... [--machine linux|simulated]
        [--mode observe|apply] [--helper SOCKET] [--dev]
      Serve the pages, the JSON API and the MCP endpoint.
      --settings  the settings folder (default /etc/wick; with the simulated
                  machine, a folder in the system's temporary folder)
      --listen    an address to listen on; repeat for more. Only loopback,
                  private addresses on the home network's interfaces and
                  Tailscale's are allowed (default 127.0.0.1:8088)
      --machine   linux drives this computer; simulated answers from outputs
                  recorded on the router board (default linux)
      --mode      observe (look and plan only) or apply (overrides wickd.json)
      --helper    the root helper's socket: ask it for everything that needs
                  root (overrides wickd.json's \"helper\"; the units say
                  /run/wick/helper.sock)
      --dev       no login and no MCP token: only with --machine simulated

  wickd password [--settings DIR]
      Set the admin password (at least 15 characters). It is asked twice and
      not shown; only its Argon2id hash is stored, in wickd.json.

  wickd token [--settings DIR] [--name NAME] [--scope read|plan|apply] [--people]
      Make a new named MCP token, show it once, and store only its hash
      (mcp_tokens in wickd.json). The name defaults to \"agent\"; the scope
      is read (look and run the auto check) unless you say plan or
      apply. With --people it may also see who is at home (the Devices
      and Usage pages; people_tokens). The Admin access page lists,
      makes and revokes tokens too.

  wickd apply-kept [--stage before-network|after-network] [--settings DIR]
        [--machine linux|simulated] [--mode observe|apply] [--helper SOCKET]
      Once at boot, put back what a restart wipes, from what the owner kept,
      journaled; then exit. Only in apply mode, only kept settings.
      --stage before-network: the firewall tables, each from its kept file,
              the gatekeeper first (wick-apply-kept.service)
      --stage after-network: the rest (roads, queues, the access point),
              planned again from kept settings (wick-apply-kept-network.service)
      Without --stage: both, firewall first (a run by hand).

  wickd helper [--socket PATH] [--group NAME] [--state DIR] [--set KEY=VALUE]...
      The root helper (run as root, by wick-helper.service): listen on PATH
      (default /run/wick/helper.sock, mode 0660, group NAME, default wick)
      and run, for wickd, only the programs and files the ways declare,
      journaled in DIR (default /var/lib/wick-helper). It reads no file of
      wick's: --set changes one of its own limits (command_time_limit_seconds,
      answer_limit_kib, request_timeout_seconds, helper_requests_at_once,
      journal_most_kib, journal_files_kept, journal_keep_days). wickd uses
      it when wickd.json says \"helper\": \"/run/wick/helper.sock\".

  wickd reset [--settings DIR] [--state DIR]
      The factory reset that erases (reset.rs): asks you to type \"erase\",
      then removes wick's own stores: wickd.json (the admin password, the
      agents' tokens), every job's settings, the kept firewall tables, the
      journal and its key, the backups, the usage history, the TLS key.
      The next start is a first start. Stop wickd first; run it as root
      (sudo), since some of these files were written by the root helper.
      Defaults: /etc/wick and the state folder wickd.json names, else
      /var/lib/wick.

  wickd check [--settings DIR] [--machine linux|simulated] [--helper SOCKET]
      Run the auto check once: the road out and the next router, names, the
      internet, the uplink's signal and link rate, addresses handed out, the
      Wi-Fi, and wickd itself. One line per check, a word first (fine, look,
      problem, unknown). It only reads and changes nothing. Exit status: 0
      nothing wrong found, 1 a problem found, 2 the check could not run. For
      a script or a timer; the running wickd's monitor also starts it when
      it sees a drop, and writes what it found in the journal.

  wickd wake MAC BROADCAST
      Send one Wake-on-LAN packet for the device MAC to the home network's
      broadcast address BROADCAST, UDP port 9. The Devices page's plan runs
      it; it changes nothing else.

  wickd usage-snapshot MONTHS
      Add every link's byte counters to /var/lib/wick/usage/history and
      forget lines older than MONTHS. The Usage page's plan runs it, usually
      from a timetable line once a day.

  wickd verify-release FILE SIG --installed X.Y.Z --target TRIPLE [--allow-older]
      Check a release (a package or bundle, opaque bytes) against its
      minisign signature file SIG and the release key wickd trusts: the
      key built into this wickd, else the keys in the root-owned
      /etc/wick/release.pub. FILE must be a regular file (not a link or a
      pipe). It refuses a file that is unsigned, signed with another key,
      cut short or changed, for another target, below this wickd's version
      floor, or older than --installed unless --allow-older. --installed
      and --target are required. Exit 0 and one line (with the file's
      digest, which the installer must install) when it is good; it
      installs nothing. docs/release-signing.md has the format and steps.

  wickd owner-check-release FILE SIG --key FILE [--installed X.Y.Z] [--target TRIPLE]
      The owner's own check of a signature against a key file they hold
      (your first signed release, before the key is built in). It trusts
      the file you name, so it is NOT A TRUST DECISION: it says so, and it
      exits 3 even when the signature is good. An installer never calls it.

  wickd blocklist-summary
      Print, for each list the Blocklist page downloaded, its size, names,
      refused lines and fingerprint, and the same for the files dnsmasq
      reads: a few hundred bytes, so wickd never holds a list (a look).

  wickd blocklist-build
        exact|exact-fewer|wildcard|restore-exact|restore-wildcard
      Write the blocklist's files from the recipe the plan wrote
      (/var/lib/wick-blocklist/recipe.json), keeping the files it replaces;
      restore-* puts those back. exact-fewer is exact after a list in use
      was turned off, which waits for the owner. The Blocklist page's plan
      runs it.

  wickd install [--apply] [--first-guard-on | --first-guard-off]
      Put wick on this Linux machine in one step (install.rs): the group and
      user wick, /etc/wick and /var/lib/wick, this program at
      /usr/local/bin/wickd, the first guard's files, NetworkManager's drop-in
      and the five units, enabled and started. Alone it shows the plan and
      changes nothing; --apply (as root) takes the steps, skips what is
      already true and stops at the first that fails. Run it again with a
      newer wickd to upgrade. With no home bridge br-wick the first guard
      is held (it would cut off SSH): nothing starts it at boot, and only
      a first install turns it on by itself. --first-guard-on turns it on
      (after the warning), --first-guard-off holds it again and takes out
      a first guard that runs now. It never asks for the admin password:
      it ends with the command that sets it.

  wickd uninstall [--apply] [--erase]
      Take wick off this machine again (install.rs, F-87): wickd, its
      helper and the boot stages stopped and disabled, the first guard
      disabled (never stopped), the units, NetworkManager's drop-in, the
      guard's files and the program removed. Alone it shows the plan;
      --apply (as root) takes the steps. It keeps /etc/wick, /var/lib/wick,
      /etc/wick-hosting and root's record /var/lib/wick-helper unless you add
      --erase and type the word erase. What runs now stays until the next
      boot.

  wickd --version
      The version and the commit this wickd was built from.
";

/// Read the arguments (without the program name).
pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut words = args.iter().peekable();
    let sub = match words.peek().map(|w| w.as_str()) {
        Some("password") | Some("token") | Some("apply-kept") | Some("check") => words.next().cloned(),
        Some("helper") => {
            words.next();
            return helper(words.cloned().collect());
        }
        Some("--help") | Some("-h") | Some("help") => return Ok(Command::Help),
        Some("--version") | Some("-V") | Some("version") if args.len() == 1 => return Ok(Command::Version),
        Some("wake") => return wake(&args[1..]),
        Some("usage-snapshot") => return usage_snapshot(&args[1..]),
        Some("verify-release") => return verify_release(&args[1..], false),
        Some("owner-check-release") => return verify_release(&args[1..], true),
        Some(word) if wick_router::registry::JOB_COMMANDS.iter().any(|(name, _)| *name == word) => {
            return Ok(Command::ForAJob(args.to_vec()))
        }
        Some("reset") => return reset(&args[1..]),
        Some("install") => return install(&args[1..]),
        Some("uninstall") => return uninstall(&args[1..]),
        _ => None,
    };
    let mut serve = Serve { settings: None, listen: Vec::new(), machine: MachineKind::Linux, mode: None, helper: None, dev: false };
    let mut stage = Stage::Both;
    let mut scope = "read".to_string();
    let mut name = "agent".to_string();
    let mut people = false;
    while let Some(word) = words.next() {
        let mut value = |name: &str| words.next().cloned().ok_or_else(|| format!("{name} needs a value after it."));
        match word.as_str() {
            "--settings" => serve.settings = Some(PathBuf::from(value("--settings")?)),
            "--listen" if sub.is_none() => serve.listen.push(value("--listen")?),
            "--machine" if sub.is_none() || matches!(sub.as_deref(), Some("apply-kept" | "check")) => {
                serve.machine = match value("--machine")?.as_str() {
                    "linux" => MachineKind::Linux,
                    "simulated" => MachineKind::Simulated,
                    other => return Err(format!("--machine is linux or simulated, not \"{other}\".")),
                }
            }
            "--mode" if sub.is_none() || sub.as_deref() == Some("apply-kept") => {
                let mode = value("--mode")?;
                if mode != "observe" && mode != "apply" {
                    return Err(format!("--mode is observe or apply, not \"{mode}\"."));
                }
                serve.mode = Some(mode);
            }
            "--helper" if sub.is_none() || matches!(sub.as_deref(), Some("apply-kept" | "check")) => {
                serve.helper = Some(PathBuf::from(value("--helper")?))
            }
            "--stage" if sub.as_deref() == Some("apply-kept") => {
                let word = value("--stage")?;
                stage = Stage::from_word(&word).ok_or_else(|| format!("--stage is before-network or after-network, not \"{word}\"."))?;
            }
            "--dev" if sub.is_none() => serve.dev = true,
            "--scope" if sub.as_deref() == Some("token") => {
                scope = value("--scope")?;
                if !["read", "plan", "apply"].contains(&scope.as_str()) {
                    return Err(format!("--scope is read, plan or apply, not \"{scope}\"."));
                }
            }
            "--name" if sub.as_deref() == Some("token") => name = value("--name")?,
            "--people" if sub.as_deref() == Some("token") => people = true,
            other => return Err(format!("I do not know \"{other}\". Try wickd --help.")),
        }
    }
    if serve.dev && serve.machine != MachineKind::Simulated {
        return Err("--dev switches off the login, so it only works with --machine simulated.".into());
    }
    Ok(match sub.as_deref() {
        Some("password") => Command::Password { settings: serve.settings },
        Some("token") => Command::Token { settings: serve.settings, scope, name, people },
        Some("apply-kept") => Command::ApplyKept(serve, stage),
        Some("check") => Command::Check(Serve { mode: Some("observe".into()), ..serve }),
        _ => Command::Serve(serve),
    })
}

/// `wickd wake MAC BROADCAST`: exactly two words, checked again when sent.
fn wake(words: &[String]) -> Result<Command, String> {
    match words {
        [mac, broadcast] => Ok(Command::Wake { mac: mac.clone(), broadcast: broadcast.clone() }),
        _ => Err("wickd wake takes a hardware address and a broadcast address: wickd wake 02:00:00:00:00:0d 10.77.0.255".into()),
    }
}

/// `wickd usage-snapshot MONTHS`: one whole number of months, 1 to 120.
fn usage_snapshot(words: &[String]) -> Result<Command, String> {
    match words {
        [months] => match months.parse::<u32>() {
            Ok(months) if (1..=120).contains(&months) => Ok(Command::UsageSnapshot { months }),
            _ => Err(format!("wickd usage-snapshot takes a number of months from 1 to 120, not \"{months}\".")),
        },
        _ => Err("wickd usage-snapshot takes one number of months: wickd usage-snapshot 12".into()),
    }
}

/// `wickd verify-release FILE SIG [options]` (the installer's check) or, with
/// `owner`, `wickd owner-check-release FILE SIG --key FILE [options]`: two
/// files, then options.
fn verify_release(words: &[String], owner: bool) -> Result<Command, String> {
    let name = if owner { "owner-check-release" } else { "verify-release" };
    let mut files = Vec::new();
    let (mut installed, mut target, mut key, mut allow_older) = (None, None, None, false);
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let mut value = |flag: &str| words.next().cloned().ok_or_else(|| format!("{flag} needs a value after it."));
        match word.as_str() {
            "--installed" => installed = Some(value("--installed")?),
            "--target" => target = Some(value("--target")?),
            "--key" if owner => key = Some(PathBuf::from(value("--key")?)),
            "--key" => {
                return Err("wickd verify-release always uses the pinned release key and takes no --key. To check a signature against a key file of your own, use wickd owner-check-release (it is not a trust decision).".into())
            }
            "--allow-older" if !owner => allow_older = true,
            other if other.starts_with("--") => return Err(format!("I do not know \"{other}\" for wickd {name}. Try wickd --help.")),
            file => files.push(PathBuf::from(file)),
        }
    }
    let Ok([file, signature]) = <[PathBuf; 2]>::try_from(files) else {
        return Err(format!(
            "wickd {name} takes the release file and its signature file: wickd {name} wick.tar.xz wick.tar.xz.minisig ..."
        ));
    };
    if owner {
        let key = key.ok_or("wickd owner-check-release needs --key FILE, the public key file to check against.")?;
        return Ok(Command::OwnerCheckRelease(OwnerCheckRelease { file, signature, key, installed, target }));
    }
    let installed = installed.ok_or(
        "wickd verify-release needs --installed X.Y.Z, the version installed now (read from the machine, never from the release).",
    )?;
    let target =
        target.ok_or("wickd verify-release needs --target TRIPLE, this board's target (for example mipsel-unknown-linux-musl).")?;
    Ok(Command::VerifyRelease(VerifyRelease { file, signature, installed, target, allow_older }))
}

/// `wickd reset [--settings DIR] [--state DIR]`.
fn reset(words: &[String]) -> Result<Command, String> {
    let (mut settings, mut state) = (None, None);
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let mut value = |name: &str| words.next().map(PathBuf::from).ok_or_else(|| format!("{name} needs a value after it."));
        match word.as_str() {
            "--settings" => settings = Some(value("--settings")?),
            "--state" => state = Some(value("--state")?),
            other => return Err(format!("I do not know \"{other}\" for wickd reset. Try wickd --help.")),
        }
    }
    Ok(Command::Reset { settings, state })
}

/// `wickd uninstall [--apply] [--erase]`: install's other direction, so it
/// is carried by the same command (`install.rs`, F-87).
fn uninstall(words: &[String]) -> Result<Command, String> {
    let mut wish = crate::install::Wish { uninstall: Some(crate::install::Uninstall::default()), ..Default::default() };
    for word in words {
        match word.as_str() {
            "--apply" => wish.apply = true,
            "--erase" => wish.uninstall = Some(crate::install::Uninstall { erase: true }),
            other => return Err(format!("I do not know \"{other}\" for wickd uninstall. Try wickd --help.")),
        }
    }
    Ok(Command::Install(wish))
}

/// `wickd install [--apply] [--first-guard-on | --first-guard-off]`.
/// `--first-guard-anyway` is round 1's word for `--first-guard-on`, kept
/// while older pages still name it.
fn install(words: &[String]) -> Result<Command, String> {
    use crate::install::GuardWish;
    let mut wish = crate::install::Wish::default();
    for word in words {
        let guard = match word.as_str() {
            "--apply" => {
                wish.apply = true;
                continue;
            }
            "--first-guard-on" | "--first-guard-anyway" => GuardWish::On,
            "--first-guard-off" => GuardWish::Off,
            other => return Err(format!("I do not know \"{other}\" for wickd install. Try wickd --help.")),
        };
        if wish.first_guard != GuardWish::AsItIs && wish.first_guard != guard {
            return Err("wickd install takes --first-guard-on or --first-guard-off, not both.".into());
        }
        wish.first_guard = guard;
    }
    Ok(Command::Install(wish))
}

/// `wickd helper`'s flags.
fn helper(words: Vec<String>) -> Result<Command, String> {
    let mut options = crate::helper::Options::default();
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let mut value = |name: &str| words.next().ok_or_else(|| format!("{name} needs a value after it."));
        match word.as_str() {
            "--socket" => options.socket = PathBuf::from(value("--socket")?),
            "--set" => options.set(&value("--set")?)?,
            "--group" => options.group = value("--group")?,
            "--state" => options.state = PathBuf::from(value("--state")?),
            other => return Err(format!("I do not know \"{other}\" for wickd helper. Try wickd --help.")),
        }
    }
    Ok(Command::Helper(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn verify_release_takes_two_files_and_requires_installed_and_target() {
        let want = VerifyRelease {
            file: "r.tar".into(),
            signature: "r.tar.minisig".into(),
            installed: "0.1.0".into(),
            target: "mipsel-unknown-linux-musl".into(),
            allow_older: true,
        };
        let line = "verify-release r.tar --installed 0.1.0 r.tar.minisig --target mipsel-unknown-linux-musl --allow-older";
        assert_eq!(parse(&words(line)), Ok(Command::VerifyRelease(want)));
        assert!(parse(&words("verify-release r.tar")).is_err());
        assert!(parse(&words("verify-release a b c --installed 0.1.0 --target t")).is_err());
        assert!(parse(&words("verify-release a b --force --installed 0.1.0 --target t")).is_err());
        assert!(parse(&words("verify-release a b --installed")).is_err());
        let missing_target = parse(&words("verify-release a b --installed 0.1.0"));
        assert!(missing_target.is_err_and(|e| e.contains("--target")));
        let missing_installed = parse(&words("verify-release a b --target t"));
        assert!(missing_installed.is_err_and(|e| e.contains("--installed")));
    }

    #[test]
    fn verify_release_never_takes_a_key_so_the_installer_cannot_bypass_the_pinned_one() {
        let refused = parse(&words("verify-release a b --installed 0.1.0 --target t --key k.pub"));
        assert!(refused.is_err_and(|e| e.contains("owner-check-release")));
    }

    #[test]
    fn owner_check_release_needs_a_key_and_takes_no_allow_older() {
        let want = OwnerCheckRelease { file: "r".into(), signature: "r.sig".into(), key: "k.pub".into(), installed: None, target: None };
        assert_eq!(parse(&words("owner-check-release r r.sig --key k.pub")), Ok(Command::OwnerCheckRelease(want)));
        assert!(parse(&words("owner-check-release r r.sig")).is_err());
        assert!(parse(&words("owner-check-release r r.sig --key k.pub --allow-older")).is_err());
    }

    #[test]
    fn serving_reads_every_flag() {
        let parsed = parse(&words("--machine simulated --dev --listen 127.0.0.1:8199 --listen 10.77.0.1:8088 --mode apply"));
        let Ok(Command::Serve(serve)) = parsed else { panic!("{parsed:?}") };
        assert_eq!(serve.machine, MachineKind::Simulated);
        assert!(serve.dev);
        assert_eq!(serve.listen, ["127.0.0.1:8199", "10.77.0.1:8088"]);
        assert_eq!(serve.mode.as_deref(), Some("apply"));
        let parsed = parse(&words("--helper /run/wick/helper.sock"));
        assert!(matches!(parsed, Ok(Command::Serve(Serve { helper: Some(_), .. }))), "{parsed:?}");
    }

    #[test]
    fn apply_kept_reads_the_settings_machine_mode_helper_and_stage_only() {
        let parsed = parse(&words("apply-kept --settings /etc/wick --machine simulated --mode apply --helper /run/wick/helper.sock"));
        let Ok(Command::ApplyKept(boot, stage)) = parsed else { panic!("{parsed:?}") };
        assert_eq!((boot.machine, boot.mode.as_deref()), (MachineKind::Simulated, Some("apply")));
        assert_eq!(boot.helper, Some(PathBuf::from("/run/wick/helper.sock")));
        assert_eq!(stage, Stage::Both, "by hand, without --stage, both stages run, firewall first");
        assert!(parse(&words("apply-kept --listen 127.0.0.1:1")).is_err(), "it serves nothing");
    }

    #[test]
    fn the_boot_stage_is_an_argument_the_unit_file_gives() {
        assert!(matches!(parse(&words("apply-kept --stage before-network")), Ok(Command::ApplyKept(_, Stage::BeforeNetwork))));
        assert!(matches!(parse(&words("apply-kept --stage after-network")), Ok(Command::ApplyKept(_, Stage::AfterNetwork))));
        assert!(parse(&words("apply-kept --stage sometime")).is_err_and(|e| e.contains("before-network or after-network")));
        assert!(parse(&words("--stage before-network")).is_err(), "only apply-kept has stages");
    }

    #[test]
    fn the_helper_takes_its_socket_group_and_state() {
        let parsed = parse(&words("helper --socket /run/wick/h.sock --group wick --state /var/lib/wick-helper"));
        let Ok(Command::Helper(options)) = parsed else { panic!("{parsed:?}") };
        assert_eq!((options.socket.to_str(), options.group.as_str()), (Some("/run/wick/h.sock"), "wick"));
        assert!(parse(&words("helper --listen 127.0.0.1:1")).is_err(), "it serves no pages");
        assert!(parse(&words("helper --settings /etc/wick")).is_err(), "it reads no settings folder");
        assert_eq!(
            parse(&words("reset --settings /etc/wick --state /var/lib/wick")),
            Ok(Command::Reset { settings: Some("/etc/wick".into()), state: Some("/var/lib/wick".into()) })
        );
        assert!(parse(&words("reset --yes")).is_err(), "no way round typing the word");
        let parsed = parse(&words("helper --set helper_requests_at_once=4"));
        assert!(matches!(&parsed, Ok(Command::Helper(o)) if o.tuning.get(&crate::helper::AT_ONCE) == 4), "{parsed:?}");
        assert!(parse(&words("helper --set helper_requests_at_once=1000")).is_err(), "out of range");
    }

    #[test]
    fn the_version_flag_is_known() {
        assert_eq!(parse(&words("--version")), Ok(Command::Version));
        assert_eq!(parse(&words("-V")), Ok(Command::Version));
        assert!(parse(&words("--version --dev")).is_err(), "nothing else with it");
    }

    #[test]
    fn wake_and_the_snapshot_take_exactly_their_words() {
        assert_eq!(
            parse(&words("wake 02:00:00:00:00:0d 10.77.0.255")),
            Ok(Command::Wake { mac: "02:00:00:00:00:0d".into(), broadcast: "10.77.0.255".into() })
        );
        assert!(parse(&words("wake 02:00:00:00:00:0d")).is_err());
        assert_eq!(parse(&words("usage-snapshot 12")), Ok(Command::UsageSnapshot { months: 12 }));
        assert!(parse(&words("usage-snapshot 0")).is_err());
        assert!(parse(&words("usage-snapshot 12 13")).is_err());
        assert_eq!(parse(&words("blocklist-build exact")), Ok(Command::ForAJob(words("blocklist-build exact"))));
        assert_eq!(parse(&words("blocklist-summary")), Ok(Command::ForAJob(words("blocklist-summary"))));
    }

    #[test]
    fn check_takes_the_settings_machine_and_helper_and_only_looks() {
        let parsed = parse(&words("check --settings /etc/wick --machine simulated --helper /run/wick/helper.sock"));
        let Ok(Command::Check(check)) = parsed else { panic!("{parsed:?}") };
        assert_eq!((check.machine, check.mode.as_deref()), (MachineKind::Simulated, Some("observe")));
        assert_eq!(check.settings, Some(PathBuf::from("/etc/wick")));
        assert!(parse(&words("check --mode apply")).is_err(), "the auto check never changes anything");
        assert!(parse(&words("check --listen 127.0.0.1:1")).is_err(), "it serves nothing");
        assert!(parse(&words("check --dev")).is_err());
    }

    #[test]
    fn install_alone_only_shows_the_plan_and_apply_takes_the_steps() {
        use crate::install::GuardWish;
        use crate::install::Wish;
        assert_eq!(parse(&words("install")), Ok(Command::Install(Wish { apply: false, first_guard: GuardWish::AsItIs, uninstall: None })));
        assert_eq!(
            parse(&words("install --apply")),
            Ok(Command::Install(Wish { apply: true, first_guard: GuardWish::AsItIs, uninstall: None }))
        );
        assert_eq!(
            parse(&words("install --apply --first-guard-off")),
            Ok(Command::Install(Wish { apply: true, first_guard: GuardWish::Off, uninstall: None }))
        );
        assert_eq!(
            parse(&words("install --first-guard-on")),
            Ok(Command::Install(Wish { apply: false, first_guard: GuardWish::On, uninstall: None }))
        );
        assert!(parse(&words("install --first-guard-on --first-guard-off")).is_err_and(|e| e.contains("not both")));
        let off = |erase| Command::Install(Wish { apply: true, uninstall: Some(crate::install::Uninstall { erase }), ..Wish::default() });
        assert_eq!(parse(&words("uninstall --apply")), Ok(off(false)));
        assert_eq!(parse(&words("uninstall --erase --apply")), Ok(off(true)));
        assert!(parse(&words("uninstall --first-guard-off")).is_err_and(|e| e.contains("wickd uninstall")));
        assert_eq!(
            parse(&words("install --first-guard-anyway --apply")),
            Ok(Command::Install(Wish { apply: true, first_guard: GuardWish::On, uninstall: None }))
        );
        assert!(parse(&words("install yes")).is_err_and(|e| e.contains("wickd install")));
        assert!(parse(&words("install --settings /etc/wick")).is_err(), "the places are the units' own");
        assert!(HELP.contains("wickd install [--apply] [--first-guard-on | --first-guard-off]"), "wickd --help names the command");
    }

    #[test]
    fn dev_without_the_simulated_machine_is_refused() {
        assert!(parse(&words("--dev")).is_err_and(|e| e.contains("only works with --machine simulated")));
    }

    #[test]
    fn unknown_words_are_errors() {
        assert!(parse(&words("--listne 127.0.0.1:1")).is_err());
        assert!(parse(&words("password --listen 127.0.0.1:1")).is_err());
    }

    #[test]
    fn subcommands_take_their_own_flags() {
        assert_eq!(parse(&words("password --settings /etc/wick")), Ok(Command::Password { settings: Some("/etc/wick".into()) }));
        assert_eq!(
            parse(&words("token --scope plan")),
            Ok(Command::Token { settings: None, scope: "plan".into(), name: "agent".into(), people: false })
        );
        assert_eq!(
            parse(&words("token")),
            Ok(Command::Token { settings: None, scope: "read".into(), name: "agent".into(), people: false }),
            "least power by default"
        );
        assert_eq!(
            parse(&words("token --name desk-agent --scope apply")),
            Ok(Command::Token { settings: None, scope: "apply".into(), name: "desk-agent".into(), people: false })
        );
    }

    /// K-1: `--people` lets the new token see who is at home; off unless said.
    #[test]
    fn a_token_sees_who_is_at_home_only_with_people() {
        assert_eq!(
            parse(&words("token --name family-helper --people")),
            Ok(Command::Token { settings: None, scope: "read".into(), name: "family-helper".into(), people: true })
        );
        assert!(parse(&words("--people")).is_err(), "only the token command takes it");
        assert!(
            HELP.contains("wickd token [--settings DIR] [--name NAME] [--scope read|plan|apply] [--people]"),
            "wickd --help names the flag"
        );
    }
}
