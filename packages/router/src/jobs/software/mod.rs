//! The software job: which programs have fixes waiting, and installing them
//! when the owner says so.
//!
//! In plain words: the router runs many programs, and the people who write
//! them keep fixing mistakes, some of which would let a stranger in. This
//! page lists the programs that have a newer, fixed version waiting, marks
//! the ones that fix a security problem, says whether the router already
//! takes security fixes by itself every day (with a switch for it, adopted
//! from the machine at first start), and shows which version of
//! wickd (this program) runs. When you choose programs and press Apply,
//! the router fetches and installs the new versions. Nothing is upgraded
//! by itself from this page, and an upgrade cannot be taken back here.
//!
//! This file is the **job**: settings, form, checks and page. One way does
//! it, in its own file:
//!
//! - [`apt`]: Ubuntu's package tool, which checks the signature of every
//!   package against the keys of the package servers.
//!
//! Expert terms: Debian/Ubuntu package management (apt, dpkg), package
//! lists per suite (`noble-updates`, `noble-security`), automatic security
//! updates (unattended-upgrades, `APT::Periodic` settings), repository
//! signing keys (`Signed-By`, OpenPGP). The standard's criteria: M-06
//! (update authenticity), M-07 (the installed version shown), D-07 (an
//! upgrade is high impact, so an agent's waits for the owner).
//!
//! What is read: `apt list --upgradable`, Ubuntu's automatic-update switch
//! file and its list of package servers, every other package source (only
//! to find one that turns signature checks off), whether the automatic
//! updates and wick's own background upgrade are running, and when the
//! lists were last refreshed (see the way's file for the exact commands). The "what each
//! way needs" part lists the needs every built job's ways declare, from the
//! registry; it does not probe them (the server does, at start, and each
//! job's own page shows what is missing).
//!
//! What Apply does: "Check for new versions now" runs `apt-get update` in
//! the background (low impact: it downloads lists and installs nothing).
//! "Packages to upgrade" or "Upgrade everything listed" runs
//! `apt-get install --only-upgrade` for exactly those packages, in the
//! background (high impact: programs are replaced and may restart). Both
//! say on the command line that nothing unsigned may be fetched or
//! installed, and an upgrade is refused while any package source turns the
//! signature check off or cannot be read (standard M-06). There
//! is no undo for an upgrade: Undo and the end of the keep window do
//! nothing to it, and the page and the guide say so before Apply. The
//! requests are never stored: the settings file holds only the switch and
//! the parameters. The switch, "Security fixes install by themselves",
//! writes Ubuntu's own `20auto-upgrades` (high impact; undo puts the old
//! file back); it never runs an upgrade itself.

pub mod apt;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::journal::utc_timestamp;
use crate::programs::apt::{is_package_name, Package, Source, LONGEST_PACKAGE_NAME};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "software",
    title: "Software and updates",
    expert: "OS package updates (apt, unattended-upgrades), what each way needs, wickd's version",
    summary: "Which programs have fixes waiting, and installing them when you say so.",
    parameters: &[MOST_PER_UPGRADE, MOST_SHOWN],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/software.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const MOST_PER_UPGRADE: Parameter = Parameter {
    key: "most_packages_per_upgrade",
    label: "Most packages in one upgrade",
    help: "How many packages one upgrade may replace. Fewer at a time make it easier to see which one caused a problem.",
    unit: "packages",
    default: 64,
    min: 1,
    max: 2_000,
};

pub const MOST_SHOWN: Parameter = Parameter {
    key: "most_upgradable_shown",
    label: "Most waiting packages listed",
    help: "The page lists at most this many packages with a newer version; the rest are counted.",
    unit: "packages",
    default: 200,
    min: 10,
    max: 5_000,
};

pub struct Software;

/// The switch's three choices: as found (never changed), on, off.
const SWITCH: [(&str, &str); 3] =
    [("as-found", "As the router has it (not read)"), ("on", "On: every day, by themselves"), ("off", "Off: only what I upgrade here")];

fn switch_word(wanted: Option<bool>) -> &'static str {
    match wanted {
        None => "as-found",
        Some(true) => "on",
        Some(false) => "off",
    }
}

/// The package's install command, said wherever it is missing.
pub const INSTALL_AUTOMATIC: &str = "apt install unattended-upgrades";

/// A Debian package name, checked (see [`is_package_name`]): it can never
/// be an option or carry a second word onto a command line.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PackageName(String);

impl PackageName {
    pub fn parse(text: &str) -> Result<PackageName, String> {
        if is_package_name(text) {
            Ok(PackageName(text.to_string()))
        } else {
            Err(format!(
                "\"{text}\" is not a package name (lower-case letters, digits, + - and ., 2 to {LONGEST_PACKAGE_NAME} characters, starting with a letter or digit)."
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for PackageName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for PackageName {
    type Error = String;
    fn try_from(text: String) -> Result<PackageName, String> {
        PackageName::parse(&text)
    }
}

impl From<PackageName> for String {
    fn from(name: PackageName) -> String {
        name.0
    }
}

/// What the owner wants. Stored as `software.json`: only the parameters.
/// The three requests are for one plan and are never stored, so a saved
/// file can never ask for an upgrade again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Download fresh package lists now.
    #[serde(skip)]
    pub refresh: bool,
    /// Upgrade every package that has a newer version waiting.
    #[serde(skip)]
    pub upgrade_all: bool,
    /// Upgrade exactly these packages, in this order (line order).
    #[serde(skip)]
    pub upgrade: Vec<PackageName>,
    /// Update wickd itself from a signed release (parity.md 3.3 row 99). Refused while no
    /// release signing key is pinned.
    #[serde(skip)]
    pub update_wickd: bool,
    /// Security fixes install by themselves every day (Ubuntu's
    /// unattended-upgrades). `None`: as the router has it (it could not be
    /// read at first start); never changed then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security_by_itself: Option<bool>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Packages with a newer version waiting; `None` when the list could not
    /// be read.
    pub upgradable: Option<Vec<Package>>,
    /// Ubuntu's automatic updates: the lists are refreshed every day.
    pub lists_daily: Option<bool>,
    /// Ubuntu's automatic updates: security fixes install by themselves.
    pub security_by_itself: Option<bool>,
    /// The automatic-updates service is running.
    pub automatic_running: Option<bool>,
    /// The package that installs security fixes by itself is installed
    /// (`None`: dpkg could not be asked).
    pub automatic_installed: Option<bool>,
    /// wick's own background upgrade is still running (`None`: unknown).
    pub upgrade_running: Option<bool>,
    /// wick's own background list refresh is still running.
    pub refresh_running: Option<bool>,
    /// When the package lists last changed, seconds since 1970.
    pub lists_changed: Option<u64>,
    /// The package servers and the keys that sign them.
    pub sources: Vec<Source>,
    /// Every enabled package source, in any source file, that turns apt's
    /// signature check off ("file: server"); `None` when not every source
    /// file could be read, so nobody can tell.
    pub unchecked: Option<Vec<String>>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    fn waiting(&self) -> &[Package] {
        self.upgradable.as_deref().unwrap_or_default()
    }
}

impl Job for Software {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let most = usize::try_from(s.tuning.get(&MOST_PER_UPGRADE)).unwrap_or(0);
        let mut fields = vec![
            Field::new(
                "refresh",
                "Check for new versions now",
                "apt-get update (in the background)",
                "Download the newest lists of versions from Ubuntu's servers. Nothing is installed. Do this before choosing what to upgrade.",
                FieldKind::Toggle,
                "off",
            ),
            Field::new(
                "upgrade_all",
                "Upgrade everything listed",
                "apt-get install --only-upgrade <every listed package>",
                "Install the newer version of every package in the list above. Programs being replaced may restart.",
                FieldKind::Toggle,
                "off",
            ),
            Field::new(
                "upgrade",
                "Packages to upgrade",
                "apt-get install --only-upgrade <package>",
                "One package name per line, from the list above. Only packages that already have a newer version waiting can be chosen.",
                FieldKind::Lines { example: "openssl".into(), max_lines: most },
                "",
            ),
            Field::new(
                "security_by_itself",
                "Security fixes install by themselves",
                "unattended-upgrades (APT::Periodic::Unattended-Upgrade in 20auto-upgrades)",
                "Once a day, Ubuntu fetches the lists and installs security fixes by itself, without asking. A program being replaced may restart then. Off: only what you upgrade here is installed.",
                FieldKind::Choice { options: SWITCH.iter().map(|(value, label)| Choice::new(value, label)).collect() },
                switch_word(s.security_by_itself),
            ),
            Field::new(
                "update_wickd",
                "Update wickd itself",
                "signed self-update (Ed25519 release signature, pinned key)",
                "Fetch the newest wickd release, check its signature against the key built into this wickd, and install it with the old one kept. Refused until releases are signed.",
                FieldKind::Toggle,
                "off",
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        s.refresh = changes.get("refresh") == Some("on");
        s.upgrade_all = changes.get("upgrade_all") == Some("on");
        s.update_wickd = changes.get("update_wickd") == Some("on");
        match changes.get("security_by_itself") {
            Some("on") => s.security_by_itself = Some(true),
            Some("off") => s.security_by_itself = Some(false),
            Some(_) => s.security_by_itself = None,
            None => {}
        }
        if let Some(lines) = changes.get("upgrade") {
            s.upgrade.clear();
            for (number, line) in lines.lines().enumerate() {
                match PackageName::parse(line.trim()) {
                    Ok(name) => s.upgrade.push(name),
                    Err(why) => problems.push(Problem::about("upgrade", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = check_requests(settings, seen);
        problems.extend(check_switch(settings, seen));
        problems
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers software measures now: the fixes waiting (and how many are
/// security fixes), whether security fixes install by themselves, and the
/// package sources whose signatures nobody checks. A list that could not
/// be read is not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let no_list = || Reading::Unknown("apt's list of waiting fixes could not be read".into());
    let waiting = seen.upgradable.as_ref().map_or_else(no_list, |p| count(p.len()));
    let security = seen
        .upgradable
        .as_ref()
        .map_or_else(no_list, |p| count(p.iter().filter(|p| p.suites.iter().any(|s| s.ends_with("-security"))).count()));
    let by_itself = match seen.security_by_itself {
        Some(on) => Reading::State { words: if on { "yes" } else { "no" }.into(), good: Some(on) },
        None => Reading::Unknown("the automatic updates' settings could not be read".into()),
    };
    let unchecked = match &seen.unchecked {
        Some(list) => Reading::State { words: list.len().to_string(), good: Some(list.is_empty()) },
        None => Reading::Unknown("not every package source file could be read".into()),
    };
    vec![
        Metric::new("fixes_waiting", "Fixes waiting", "upgradable packages", waiting),
        Metric::new("security_fixes_waiting", "Security fixes waiting", "upgradable packages from a -security suite", security),
        Metric::new("security_by_itself", "Security fixes install by themselves", "unattended-upgrades", by_itself),
        Metric::new("sources_unchecked", "Sources nobody checks", "apt sources with the signature check off", unchecked),
    ]
}

/// The packages a plan would upgrade, in order: every waiting one, or the
/// ones the owner listed.
pub fn to_upgrade(s: &Settings, seen: &Seen) -> Vec<PackageName> {
    if s.upgrade_all {
        return seen.waiting().iter().filter_map(|p| PackageName::parse(&p.name).ok()).collect();
    }
    s.upgrade.clone()
}

fn check_requests(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    if s.update_wickd && crate::programs::wickd::RELEASE_SIGNING_KEY.is_none() {
        problems.push(Problem::about(
            "update_wickd",
            "wickd cannot update itself yet: no release signing key is built into this wickd, so a downloaded wickd could not be checked, and wick never installs a program it cannot check. Copy a new wickd onto the router by hand, as the guide says.",
        ));
    }
    let upgrading = s.upgrade_all || !s.upgrade.is_empty();
    if !upgrading && !s.refresh {
        return problems;
    }
    if upgrading && s.refresh {
        problems.push(Problem::about(
            "refresh",
            "Check for new versions and upgrade in two goes: both need apt's lock, and an upgrade should use lists you have seen.",
        ));
    }
    match (seen.upgrade_running, seen.refresh_running) {
        (Some(true), _) => problems
            .push(Problem::general("An upgrade started from this page is still running in the background; wait until it has finished.")),
        (_, Some(true)) => {
            problems.push(Problem::general("A check for new versions is still running in the background; wait until it has finished."))
        }
        (None, _) | (_, None) => problems
            .push(Problem::general("Whether an earlier upgrade or check is still running could not be read, so nothing new is started.")),
        _ => {}
    }
    if !upgrading {
        return problems;
    }
    let Some(waiting) = &seen.upgradable else {
        problems.push(Problem::about("upgrade", "The list of packages with a newer version could not be read, so none can be chosen."));
        return problems;
    };
    if s.upgrade_all && waiting.is_empty() {
        problems.push(Problem::about("upgrade_all", "No package has a newer version waiting. Check for new versions first."));
    }
    for (index, name) in s.upgrade.iter().enumerate() {
        if s.upgrade[..index].contains(name) {
            problems.push(Problem::about("upgrade", format!("Line {}: {name} is listed twice.", index + 1)));
        } else if !waiting.iter().any(|p| p.name == name.as_str()) {
            problems.push(Problem::about(
                "upgrade",
                format!(
                    "Line {}: {name} has no newer version waiting (it is not in the list above). Check for new versions, or fix the name.",
                    index + 1
                ),
            ));
        }
    }
    let count = to_upgrade(s, seen).len();
    let most = s.tuning.get(&MOST_PER_UPGRADE);
    if i64::try_from(count).unwrap_or(i64::MAX) > most {
        problems.push(Problem::about(
            "upgrade",
            format!("That is {count} packages; one upgrade may replace at most {most} (\"Most packages in one upgrade\"). Choose fewer."),
        ));
    }
    problems
}

/// The switch can be turned on only where the package that does the work
/// is installed; wick never installs it by itself.
fn check_switch(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let turning_on = s.security_by_itself == Some(true) && seen.security_by_itself != Some(true);
    match seen.automatic_installed {
        Some(false) if turning_on => vec![Problem::about(
            "security_by_itself",
            format!("Security fixes cannot install by themselves here: the unattended-upgrades package is not installed. Install it on the router first ({INSTALL_AUTOMATIC})."),
        )],
        None if turning_on => vec![Problem::about(
            "security_by_itself",
            "Whether the unattended-upgrades package is installed could not be read, so the switch is not turned on.",
        )],
        _ => Vec::new(),
    }
}

fn yes_no(value: Option<bool>, yes: &str, no: &str) -> String {
    match value {
        Some(true) => yes.to_string(),
        Some(false) => no.to_string(),
        None => "unknown".to_string(),
    }
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    Node::column(vec![updates_card(s, seen), wickd_card(), missing_card(), keys_card(seen), settings_card(seen)])
}

fn updates_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("updates")];
    match &seen.upgradable {
        None => {
            card.push(Node::heading("Updates waiting"));
            card.push(Node::row(vec![
                Node::badge("could not read", Status::Warning),
                Node::body("The list of waiting updates could not be read."),
            ]));
        }
        Some(waiting) => {
            let security = waiting.iter().filter(|p| p.security()).count();
            card.push(Node::heading(format!("Updates waiting ({})", waiting.len())));
            if waiting.is_empty() {
                card.push(Node::row(vec![
                    Node::badge("up to date", Status::Ok),
                    Node::body("Every package is at the newest version in the lists."),
                ]));
            } else if security > 0 {
                card.push(Node::row(vec![
                    Node::badge(format!("{security} security fixes"), Status::Warning),
                    Node::body("Some waiting versions fix security problems. Install them soon."),
                ]));
            }
            let limit = usize::try_from(s.tuning.get(&MOST_SHOWN)).unwrap_or(0);
            if !waiting.is_empty() {
                card.push(upgradable_table(&waiting[..waiting.len().min(limit)]));
            }
            if waiting.len() > limit {
                card.push(Node::muted(format!("{} more are not listed (see \"Most waiting packages listed\").", waiting.len() - limit)));
            }
        }
    }
    let refreshed = seen
        .lists_changed
        .and_then(|at| std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(at)))
        .map_or("unknown".to_string(), utc_timestamp);
    card.push(Node::muted(format!("The lists of versions last changed at {refreshed} (UTC). The list above is only as new as they are.")));
    for (running, says) in [
        (seen.upgrade_running, "An upgrade started from this page is running in the background."),
        (seen.refresh_running, "A check for new versions is running in the background."),
    ] {
        if running == Some(true) {
            card.push(Node::row(vec![Node::badge("running", Status::Neutral), Node::body(says)]));
        }
    }
    card.extend(by_themselves(seen));
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::card(card)
}

/// Whether security fixes install by themselves, and the package that does
/// it when it is missing (said as every job says a missing program).
fn by_themselves(seen: &Seen) -> Vec<Node<Action>> {
    let mut part = vec![Node::heading("Security fixes by themselves")];
    let automatic = match (seen.security_by_itself, seen.lists_daily) {
        (Some(true), Some(true)) => Node::row(vec![
            Node::badge("on", Status::Ok),
            Node::body("Ubuntu checks every day and installs security fixes by itself (unattended-upgrades)."),
        ]),
        (Some(false), _) | (_, Some(false)) => Node::row(vec![
            Node::badge("off", Status::Warning),
            Node::body("Security fixes are not installed by themselves; only what you upgrade here is."),
        ]),
        _ => Node::row(vec![
            Node::badge("unknown", Status::Warning),
            Node::body("Whether security fixes install by themselves could not be read."),
        ]),
    };
    part.push(automatic);
    if seen.automatic_installed == Some(false) {
        part.push(Node::row(vec![
            Node::badge("needs something", Status::Warning),
            Node::body(format!("The unattended-upgrades package is not installed, so the switch below cannot turn them on. Install it on the router: {INSTALL_AUTOMATIC}")),
        ]));
    }
    part.push(Node::muted(format!(
        "Lists refreshed daily: {}. Security fixes installed daily: {}. Its service: {}. Switch it with \"Security fixes install by themselves\" below.",
        yes_no(seen.lists_daily, "yes", "no"),
        yes_no(seen.security_by_itself, "yes", "no"),
        yes_no(seen.automatic_running, "running", "not running")
    )));
    part
}

fn upgradable_table(packages: &[Package]) -> Node<Action> {
    let columns = vec![
        ColumnName::new("program", "package"),
        ColumnName::new("now", "installed version"),
        ColumnName::new("new", "candidate version"),
        ColumnName::new("from", "suite"),
        ColumnName::new("fixes", "kind"),
    ];
    let rows = packages
        .iter()
        .map(|p| {
            let kind = if p.security() { Node::badge("security", Status::Warning) } else { Node::muted("other fixes") };
            vec![
                Node::code(p.name.clone()),
                Node::muted(p.from.clone().unwrap_or_else(|| "-".into())),
                Node::body(p.version.clone()),
                Node::muted(p.suites.join(", ")),
                kind,
            ]
        })
        .collect();
    Node::Table { columns, rows }
}

fn wickd_card() -> Node<Action> {
    let build = if cfg!(debug_assertions) { "a development (debug) build" } else { "a release build" };
    Node::card(vec![
        Node::anchor("wickd"),
        Node::heading("wickd, this program"),
        Node::body(format!(
            "Version {}, {build} for {} ({}).",
            crate::programs::wickd::version(),
            std::env::consts::ARCH,
            std::env::consts::OS
        )),
        Node::row(vec![
            Node::badge("self-update refused: releases are not signed yet", Status::Neutral),
            Node::body("wickd updates itself only from a release signed with the key built into it (standard M-05, M-06). No release signing key exists yet, so \"Update wickd itself\" is refused. Today a new wickd is copied onto the router by hand; the guide says how, and how the signed update will work."),
        ]),
    ])
}

/// What every built job's ways need installed, from their declarations.
fn missing_card() -> Node<Action> {
    let mut rows = Vec::new();
    for concept in crate::registry::built() {
        let job = concept.about();
        for way in concept.ways() {
            for need in way.about.needs {
                rows.push(vec![
                    Node::body(job.title),
                    Node::muted(way.about.title),
                    Node::body(format!("{}: it {}", need.thing.shown(), need.why)),
                    Node::code(need.install),
                ]);
            }
        }
    }
    let columns = vec![
        ColumnName::new("job", "job"),
        ColumnName::new("way", "implementation"),
        ColumnName::new("needs", "dependency"),
        ColumnName::new("how to install it", "install command"),
    ];
    Node::card(vec![
        Node::anchor("missing"),
        Node::heading("What each way needs"),
        Node::body("Every way of doing a job names the programs and files it needs. This list is read from those declarations; it does not test this machine."),
        Node::Table { columns, rows },
        Node::muted("Whether each one is installed here is shown on that job's own page, under \"How this job can be done\": wickd checks every need when it starts. Installing is done on the router itself, with the command shown."),
    ])
}

fn keys_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("repo-keys"), Node::heading("Where programs come from, and who signs them")];
    if seen.sources.is_empty() {
        card.push(Node::muted("No package servers were read from /etc/apt/sources.list.d/ubuntu.sources."));
    } else {
        let columns = vec![
            ColumnName::new("server", "URIs"),
            ColumnName::new("collections", "suites"),
            ColumnName::new("parts", "components"),
            ColumnName::new("signed by", "Signed-By key file"),
        ];
        let rows = seen
            .sources
            .iter()
            .map(|source| {
                let signed = if source.trusted {
                    Node::badge("signatures NOT checked (Trusted: yes)", Status::Problem)
                } else {
                    match &source.signed_by {
                        Some(key) => Node::code(key.clone()),
                        None => Node::muted("the keys in /etc/apt/trusted.gpg.d"),
                    }
                };
                let server = if source.enabled { source.uris.clone() } else { format!("{} (switched off)", source.uris) };
                vec![Node::code(server), Node::body(source.suites.clone()), Node::muted(source.components.clone()), signed]
            })
            .collect();
        card.push(Node::Table { columns, rows });
    }
    match &seen.unchecked {
        None => card.push(Node::row(vec![
            Node::badge("could not read", Status::Warning),
            Node::body("Not every package source could be read, so upgrades from this page are refused until they can."),
        ])),
        Some(unchecked) if !unchecked.is_empty() => {
            card.push(Node::row(vec![
                Node::badge("signatures NOT checked", Status::Problem),
                Node::body("apt would install from these without checking a signature, so upgrades from this page are refused:"),
            ]));
            card.push(Node::code(unchecked.join("\n")));
        }
        Some(_) => card
            .push(Node::muted("Every package source in /etc/apt/sources.list.d and /etc/apt/sources.list keeps apt's signature check on.")),
    }
    card.push(Node::muted(
        "apt checks every downloaded list against the server's key before it trusts any version in it, and refuses lists whose signature does not match; each apt-get this page starts also says so on its command line, whatever a file in /etc/apt/apt.conf.d says. The table lists Ubuntu's own servers.",
    ));
    Node::card(card)
}

fn settings_card(seen: &Seen) -> Node<Action> {
    let waiting = seen.waiting().len();
    Node::card(vec![
        Node::anchor("settings"),
        Node::heading("Choosing what to upgrade"),
        Node::body(format!(
            "Nothing is upgraded by itself from this page. Below, check for new versions, then choose packages (or every one of the {waiting} listed). You see the plan before anything runs."
        )),
        Node::row(vec![
            Node::badge("cannot be undone", Status::Warning),
            Node::body("wickd cannot put an older version back: Undo and the keep window do nothing to an upgrade."),
        ]),
    ])
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Software).way(apt::Apt).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("fixes_waiting"), Some(Reading::Count(_))), "{:?}", on_board("fixes_waiting"));
        assert!(matches!(on_board("security_fixes_waiting"), Some(Reading::Count(_))));
    }

    #[test]
    fn lists_nobody_could_read_are_not_known() {
        assert!(metrics(&Seen::default()).iter().all(|m| matches!(m.reading, Reading::Unknown(_))));
    }

    fn package(name: &str, suites: &[&str]) -> Package {
        Package {
            name: name.into(),
            suites: suites.iter().map(|s| s.to_string()).collect(),
            version: "2.0".into(),
            arch: "arm64".into(),
            from: Some("1.0".into()),
        }
    }

    fn seen() -> Seen {
        Seen {
            upgradable: Some(vec![package("openssl", &["noble-updates", "noble-security"]), package("systemd", &["noble-updates"])]),
            upgrade_running: Some(false),
            refresh_running: Some(false),
            ..Seen::default()
        }
    }

    fn asking(names: &[&str]) -> Settings {
        let upgrade = names.iter().filter_map(|n| PackageName::parse(n).ok()).collect();
        Settings { upgrade, ..Settings::default() }
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn updating_wickd_itself_is_refused_while_releases_are_not_signed() {
        let s = Settings { update_wickd: true, ..Settings::default() };
        let problems = check_requests(&s, &Seen::default());
        assert!(problems.iter().any(|p| p.says.contains("no release signing key")), "{problems:?}");
    }

    #[test]
    fn nothing_asked_is_never_a_problem() {
        assert!(check_requests(&Settings::default(), &Seen::default()).is_empty());
    }

    #[test]
    fn a_package_without_a_newer_version_is_refused_with_its_line() {
        assert!(says(&check_requests(&asking(&["openssl", "vim"]), &seen())).contains("Line 2: vim has no newer version waiting"));
        assert!(check_requests(&asking(&["openssl"]), &seen()).is_empty());
    }

    #[test]
    fn a_package_listed_twice_is_a_problem() {
        assert!(says(&check_requests(&asking(&["openssl", "openssl"]), &seen())).contains("Line 2: openssl is listed twice"));
    }

    #[test]
    fn checking_and_upgrading_at_once_is_refused() {
        let s = Settings { refresh: true, ..asking(&["openssl"]) };
        assert!(says(&check_requests(&s, &seen())).contains("in two goes"));
    }

    #[test]
    fn nothing_new_starts_while_an_upgrade_runs() {
        let busy = Seen { upgrade_running: Some(true), ..seen() };
        assert!(says(&check_requests(&asking(&["openssl"]), &busy)).contains("still running"));
        let refreshing = Seen { refresh_running: Some(true), ..seen() };
        assert!(says(&check_requests(&Settings { refresh: true, ..Settings::default() }, &refreshing)).contains("still running"));
    }

    #[test]
    fn when_nobody_can_tell_whether_an_upgrade_runs_nothing_starts() {
        let unknown = Seen { upgrade_running: None, ..seen() };
        assert!(says(&check_requests(&asking(&["openssl"]), &unknown)).contains("could not be read"));
    }

    #[test]
    fn without_the_list_nothing_can_be_chosen() {
        let blind = Seen { upgradable: None, ..seen() };
        assert!(says(&check_requests(&asking(&["openssl"]), &blind)).contains("could not be read, so none can be chosen"));
    }

    #[test]
    fn upgrading_everything_with_nothing_waiting_is_a_problem() {
        let current = Seen { upgradable: Some(Vec::new()), ..seen() };
        let s = Settings { upgrade_all: true, ..Settings::default() };
        assert!(says(&check_requests(&s, &current)).contains("No package has a newer version waiting"));
    }

    #[test]
    fn more_packages_than_the_parameter_allows_is_a_problem() {
        let mut s = Settings { upgrade_all: true, ..Settings::default() };
        s.tuning.set(&MOST_PER_UPGRADE, 1);
        assert!(says(&check_requests(&s, &seen())).contains("at most 1"));
    }

    #[test]
    fn upgrading_everything_means_every_listed_package_in_order() {
        let s = Settings { upgrade_all: true, ..Settings::default() };
        let names: Vec<String> = to_upgrade(&s, &seen()).iter().map(|n| n.to_string()).collect();
        assert_eq!(names, ["openssl", "systemd"]);
    }

    #[test]
    fn a_name_that_could_be_an_option_or_two_words_is_not_a_package_name() {
        for bad in ["-y", "--allow-unauthenticated", "openssl vim", "openssl;reboot", "../x", "OpenSSL"] {
            assert!(PackageName::parse(bad).is_err(), "{bad}");
        }
        assert!(serde_json::from_str::<PackageName>("\"-o\"").is_err(), "a hand-edited file goes through the same check");
    }

    #[test]
    fn the_requests_are_never_written_to_the_settings_file() {
        let s = Settings { refresh: true, upgrade_all: true, ..asking(&["openssl"]) };
        let text = serde_json::to_string(&s).unwrap_or_default();
        assert_eq!(text, "{\"tuning\":{}}");
    }
}
