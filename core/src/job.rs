//! Jobs, ways, and what crosses between them and the server.
//!
//! A router does a few dozen jobs. Each **job** solves one issue for people
//! ("phones need a Wi-Fi network to join"). A job can be done in more than
//! one **way** ("hostapd runs the radio", or "NetworkManager's hotspot runs
//! the radio"). The job is written once: its settings, its checks, its page,
//! its guide. Each way supplies only what differs: what it needs installed,
//! what it may read and change, how it looks at the machine, and the plan
//! that makes the machine match the settings.
//!
//! - [`Job`]: what a job writer implements. Settings and seen state are the
//!   job's own types, shared by all its ways.
//! - [`Way`]: what a way writer implements, for one job. A way may also have
//!   settings and facts of its own ([`Way::Own`], [`Way::Facts`]) that the
//!   job never sees, and may take part in **handovers**: moving the job to
//!   another way of the same job in one plan, the old way's stop steps then
//!   the new way's start ([`Way::HANDOVER`], [`Way::stop`], [`Way::start`],
//!   [`Proposal::handover`]).
//!
//! The server never holds a job directly. It holds a **concept**
//! (`wick_router::Concept`): one job together with its ways, its current
//! settings and its latest look, which keeps the rules for every job (only
//! declared looks, only declared commands, typed values checked before the
//! job sees them, no secret on a command line, a plan with problems cannot
//! run). It lives in `wick-router` because it stores settings as JSON.
//!
//! The values that cross the edge: [`About`] (the job's declaration),
//! [`WayAbout`] (a way's declaration), [`Look`] and [`Answers`] (questions
//! for the machine and its replies), [`Changes`] (typed settings, checked for
//! shape), [`Proposal`] (problems, or a plan).

use std::collections::BTreeMap;
use std::fmt;
use std::net::SocketAddr;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::action::Action;
use crate::field::Field;
use crate::node::Node;
use crate::parameter::{Parameter, Tuning};
use crate::plan::{shown, Impact, Plan, Problem, Step, ECHO_MOST};
use crate::reach::{Allow, Change, Need};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// How many times a way may ask for more after seeing answers.
pub const LOOK_ROUNDS: usize = 3;

/// One job a router does, written once for all the ways it can be done.
///
/// # Why the interfaces have this shape
///
/// The server must show, change, plan and apply *any* job, done in *any*
/// way, without knowing which. So it holds a `Concept` (one concrete type,
/// in `wick-router`) and job writers implement two small traits behind it:
///
/// 1. **Job and way are split by what changes.** What the owner wants, what
///    is wrong with it, and how it is shown do not depend on the program
///    that does the work; they are the [`Job`]. Reading the machine and
///    changing it do; they are the [`Way`]. Whatever only one way needs (the
///    bridge hostapd joins the radio to, the hostapd file as it is now) lives
///    in that way's own types, [`Way::Own`] and [`Way::Facts`], which the job
///    never names, and so do the numbers only it is tuned by
///    ([`Way::PARAMETERS`]). So a new way is a new file and one line in the
///    job's `concept()`, never a change to the job's types.
/// 2. **Nobody does input or output.** A way says what it wants to read
///    ([`Way::looks`]) and is handed the answers ([`Way::see`]). So jobs and
///    ways are pure functions of recorded text, tested against fixtures from
///    the board, and every page can list exactly what was read to draw it.
/// 3. **Apply, keep and undo are not here.** They are the same for every
///    job: run the plan's steps, wait for Keep, undo newest first. They live
///    once in the applier and in [`crate::keep`]. A way's whole say over the
///    machine is the [`Plan`] it returns, which a person reads before it
///    runs, and which is refused if it holds a command the way did not
///    declare in its [`WayAbout`] ([`Proposal::from_way`]). The way does not
///    rate its steps either: core rates each step from the declaration.
/// 4. **Settings cross the edge as text.** The server stores a job's
///    settings as a JSON file and changes them as `key = value` pairs; only
///    the job knows their type. That is what lets one server hold a list of
///    jobs with different settings.
/// 5. **Changing works on a copy.** Proposing never changes the concept. New
///    settings arrive only after the owner kept them.
/// 6. **Every stage has a function to point at.** [`Job::fields`],
///    [`Job::take`], [`Job::check`], [`Way::check`] and [`Way::plan`] have no
///    default: a job with nothing to set writes an empty form, and a way that
///    changes nothing writes an empty plan. Then the lifecycle view
///    (`/lifecycle`, `docs/lifecycle.md`) names a real function in a real
///    file for every stage of every job, and a test proves it.
pub trait Job: Send + Sync + 'static {
    /// What the owner wants. Stored as `<job id>.json`. May hold secrets.
    type Settings: Clone + Default + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static;
    /// What the machine is doing, as this job sees it. Every way fills the
    /// same facts, each from its own source. Never stored.
    type Seen: Default + Send + Sync + 'static;

    /// The job's declaration: who it is, its parameters, its guide.
    fn about(&self) -> About;

    /// The facts part of the page. The concept adds the title, the ways,
    /// the form, the declaration and the guide around it.
    fn page(&self, settings: &Self::Settings, seen: &Self::Seen) -> Node<Action>;

    /// The settings form (parameters included). Empty for a job with
    /// nothing to set.
    fn fields(&self, settings: &Self::Settings) -> Vec<Field>;

    /// Put checked changes into settings. Returns problems for values that
    /// have the right shape but cannot be read (a list line with a typo).
    fn take(&self, settings: &mut Self::Settings, changes: &Changes) -> Vec<Problem>;

    /// Why these settings cannot be applied, in plain sentences.
    fn check(&self, settings: &Self::Settings, seen: &Self::Seen) -> Vec<Problem>;

    /// Problems with settings read from a file someone may have edited by
    /// hand (a parameter out of range). Any problem refuses the file.
    fn check_file(&self, _settings: &Self::Settings) -> Vec<Problem> {
        Vec::new()
    }

    /// The numbers this job measures now (devices joined, bytes sent, names
    /// turned away), for its metrics card, the concepts page and MCP. A
    /// number it could not read is [`crate::metric::Reading::Unknown`], never
    /// a zero. Empty for a job that measures nothing.
    fn metrics(&self, _settings: &Self::Settings, _seen: &Self::Seen) -> Vec<crate::metric::Metric> {
        Vec::new()
    }
}

/// One way to do a job: a program that does the work, and how to drive it.
///
/// `own` is this way's own settings and `facts` what it alone needs to know
/// from the machine (see [`Way::Own`], [`Way::Facts`]); a way with neither
/// sets both types to `()` and ignores them.
pub trait Way<J: Job>: Send + Sync + 'static {
    /// Settings only this way has (the hostapd way: the bridge hostapd puts
    /// the radio in). Stored in the job's settings file beside the job's
    /// settings, as `"way_settings"`; the job never sees them. Adopted with
    /// [`Way::adopt`]; on the form only if the way gives [`Way::fields`].
    type Own: Clone + Default + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static;
    /// Facts only this way needs for planning (the hostapd way: its file as
    /// it is now). Made by [`Way::see`] on every look; never stored.
    type Facts: Default + Send + Sync + 'static;

    /// The way's declaration: what it needs, may read and may change.
    fn about(&self) -> WayAbout;

    /// What to read from the machine. Asked again after each [`Way::see`],
    /// with what was seen so far, so a way may ask for more once it knows
    /// more (at most [`LOOK_ROUNDS`] rounds).
    fn looks(&self, settings: &J::Settings, own: &Self::Own, seen: &J::Seen, facts: &Self::Facts) -> Vec<Look>;

    /// Turn every answer so far into the job's facts and this way's own. A
    /// failed look must not crash a way; it shows what it could not see
    /// instead.
    fn see(&self, settings: &J::Settings, own: &Self::Own, answers: &Answers) -> (J::Seen, Self::Facts);

    /// The numbers that tune this way alone, declared as data like the rest
    /// of its declaration (the hostapd way: how many devices may join at
    /// once). The job never sees them: another way of the same job may have
    /// other numbers, or none. The concept draws them under "Advanced
    /// details" after the job's own, takes and checks them like a job's (a
    /// hand-edited file with a value out of range does not load), and rates
    /// a change to one as high impact. Their values live in the way's own
    /// settings, where [`Way::tuning`] finds them. Most ways have none.
    const PARAMETERS: &'static [Parameter] = &[];

    /// Where this way's own settings keep the values of
    /// [`Way::PARAMETERS`]: a way with parameters keeps a [`Tuning`] in its
    /// `Own` and returns it here. The concept does the rest.
    fn tuning(_own: &mut Self::Own) -> Option<&mut Tuning> {
        None
    }

    /// Is this way the one doing the job on the machine now? Used the first
    /// time, to adopt the way that is already running, and after a settings
    /// file was loaded, to see that it names the way that runs.
    ///
    /// Say yes only for what this way's own program shows it is doing ("my
    /// profile is up"), never for "the other way is not running": two ways
    /// of one job must never both say yes on the same machine, or a third
    /// way could not be added without changing them. The concept warns on
    /// the page when two do.
    fn in_use(&self, _seen: &J::Seen, _facts: &Self::Facts) -> bool {
        false
    }

    /// Can this way do the job on this machine, beyond what its needs
    /// say (a kernel module, a program's version), by what it saw? Only a
    /// claim about this way itself, never about another. Used the first
    /// time, when no way is running: the first available way that says
    /// yes is adopted, so a kernel without CAKE starts on the queue it has
    /// (round-3 judging, CD3-09). Most ways: yes.
    fn runs_here(&self, _seen: &J::Seen, _facts: &Self::Facts) -> bool {
        true
    }

    /// Settings (the job's and this way's own) from what is running, so
    /// nothing changes until the owner changes it. With nothing running,
    /// the defaults.
    fn adopt(&self, _seen: &J::Seen, _facts: &Self::Facts) -> (J::Settings, Self::Own) {
        (J::Settings::default(), Self::Own::default())
    }

    /// Form fields for this way's own settings, shown after the job's. Their
    /// keys must differ from the job's (a registry test checks).
    fn fields(&self, _own: &Self::Own) -> Vec<Field> {
        Vec::new()
    }

    /// Put checked changes into this way's own settings.
    fn take(&self, _own: &mut Self::Own, _changes: &Changes) -> Vec<Problem> {
        Vec::new()
    }

    /// Fill in what this way makes for the owner's new entries from what it
    /// read on the machine (a new tunnel end's public key, from fresh random
    /// bytes), after the owner's changes are taken and before they are
    /// checked, so the settings file records it. Its secret half never
    /// enters `own`: the plan makes it again from the same facts. Most ways
    /// make nothing.
    fn make(&self, _own: &mut Self::Own, _facts: &Self::Facts) {}

    /// What this way cannot do that the job allows ("NetworkManager's
    /// hotspot picks the channel width itself"). Empty when it can do
    /// everything.
    fn check(&self, old: &J::Settings, new: &J::Settings, own: &Self::Own, seen: &J::Seen, facts: &Self::Facts) -> Vec<Problem>;

    /// The steps that would take the machine from `old` to `new`. Empty when
    /// nothing on the machine needs to change (or the way changes nothing).
    fn plan(&self, old: &J::Settings, new: &J::Settings, own: &Self::Own, seen: &J::Seen, facts: &Self::Facts) -> Plan;

    /// Does this way take part in **handovers** (architecture O6)? A job
    /// offers to move from one way to another only when both say yes; the
    /// concept then writes one plan: the old way's [`Way::stop`] steps, run
    /// with the old way's declaration, then the new way's [`Way::start`]
    /// steps, with the new way's. It is one high-impact plan with the keep
    /// window: without Keep, undo puts the old way back, newest step first.
    /// Declared as data, like the rest of the declaration. Every job with
    /// two ways or more should let the owner move between them; a way that
    /// says no says why in [`Way::WHY_NO_HANDOVER`].
    const HANDOVER: bool = false;

    /// Why this way takes no part in handovers, in one plain sentence the
    /// job's page shows beside it ("moving the radio between the two
    /// programs needs a restart the board cannot undo"). Empty for a way
    /// that hands over, or one nobody has written a handover for yet (the
    /// page then says that).
    const WHY_NO_HANDOVER: &'static str = "";

    /// The first half of a handover away from this way: the steps that take
    /// this way's own work off the machine (its own files removed, the
    /// programs that read them restarted), so another way can do the job.
    /// Work both ways share (a file both write) is left for the new way's
    /// start to rewrite. Built from what this way saw on the machine, like
    /// a plan (docs/writing-a-job.md section 10, rule 5), so its undo puts
    /// back exactly what was there. Empty when nothing of its own is there.
    /// A way that leaves its program running on purpose (Tailscale may be
    /// the owner's own way in) returns one step that runs nothing and says
    /// so, so the plan tells the owner what happens to the old way.
    /// Asked only when [`Way::HANDOVER`] is true.
    fn stop(&self, _settings: &J::Settings, _own: &Self::Own, _seen: &J::Seen, _facts: &Self::Facts) -> Vec<Step> {
        Vec::new()
    }

    /// The second half of a handover to this way: the steps that start it
    /// doing the job from what the old way left. `old` are the job's
    /// settings as kept, `new` the job's settings it starts with, `own`
    /// this way's own settings (adopted from what it saw on the machine,
    /// then the owner's changes), `seen` and `facts` its own look, made
    /// before the old way's stop steps run. By default its usual
    /// [`Way::plan`]: a plan compares the wanted settings with what is on
    /// the machine, not with `old`, so it starts the way from whatever is
    /// there. Write this only when the way must plan as if the old way had
    /// already stopped. It may refuse, with the reasons, when what it saw
    /// cannot carry the job across (the address pool: leases it could not
    /// read); its [`Way::check`] has already passed. A handover whose stop
    /// and start run no command at all is refused by the concept unless
    /// this way already does the job on the machine: it would only rename
    /// the way in the settings file.
    fn start(
        &self,
        old: &J::Settings,
        new: &J::Settings,
        own: &Self::Own,
        seen: &J::Seen,
        facts: &Self::Facts,
    ) -> Result<Plan, Vec<Problem>> {
        Ok(self.plan(old, new, own, seen, facts))
    }
}

/// A job's declaration. Plain words first; the expert term beside them.
/// Written once, as a `const` at the top of each job file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct About {
    /// Stable id, used in addresses and file names: `wireless-network`.
    pub id: &'static str,
    /// Plain title: "Wireless network".
    pub title: &'static str,
    /// The expert term: "Wi-Fi access point (IEEE 802.11)".
    pub expert: &'static str,
    /// The issue it solves, in one line.
    pub summary: &'static str,
    /// The numbers that tune it.
    pub parameters: &'static [Parameter],
    /// Its chapter of the manual (Markdown), built into the program and
    /// shown on its page.
    #[serde(skip)]
    pub guide: &'static str,
    /// The file the job is written in (`file!()`), for the lifecycle view.
    pub source: &'static str,
    /// What the job asks of wickd beyond the lifecycle every job shares
    /// (most jobs: [`FromWickd::NOTHING`]).
    pub wickd: FromWickd,
}

impl About {
    /// A job that is planned but not built: a name and nothing else.
    pub const fn planned(id: &'static str, title: &'static str, expert: &'static str, summary: &'static str) -> About {
        About { id, title, expert, summary, parameters: &[], guide: "", source: "", wickd: FromWickd::NOTHING }
    }
}

/// What a job asks of wickd beyond the lifecycle every job shares.
///
/// In plain words: a few jobs need the server to do one more thing for
/// them: put their work back after a restart, show a card of facts only
/// wickd knows on their page, or do something once their plan is kept. The
/// job says so here, in its own declaration, and the server reads it from
/// there. The server keeps no list of job names of its own, so a new job
/// that follows `docs/writing-a-job.md` needs no change in the server
/// (round-2 judging, CD-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct FromWickd {
    /// What a restart does to the job's work, and so what wickd does at
    /// boot.
    pub at_restart: AtRestart,
    /// A card of facts only wickd knows, drawn after the job's own page.
    pub card: Option<WickdCard>,
    /// What wickd does once the job's plan is kept, besides saving its
    /// settings.
    pub after_keep: AfterKeep,
    /// Which of the job's rules work only while the router's guard (the
    /// job whose `at_restart` is [`AtRestart::Guard`]) runs on the
    /// machine, in a few words ("rules that match mark road 1 to 7"), or
    /// `None`. While the guard's table is not loaded, the job's page and
    /// its plans say these rules do nothing yet, with a link to turn the
    /// guard on (round-3 judging UI3-03).
    pub needs_guard: Option<&'static str>,
}

impl FromWickd {
    /// Nothing more than the lifecycle: what most jobs ask.
    pub const NOTHING: FromWickd =
        FromWickd { at_restart: AtRestart::Kept, card: None, after_keep: AfterKeep::SaveSettings, needs_guard: None };
}

/// What a restart does to a job's work. Read by `wickd apply-kept`
/// (`server/src/boot.rs`), which runs twice at boot: once before the
/// network comes up (firewall tables), once after it is up (the rest).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum AtRestart {
    /// The work lives in files programs read by themselves (a
    /// NetworkManager profile, a dnsmasq drop-in, a systemd timer): a
    /// restart keeps it, and nothing needs putting back.
    Kept,
    /// The router's own guard: one firewall table in the kernel. Every
    /// boot starts with the install's first guard (`first_guard`, loaded
    /// as root from `first_guard_file` by `wick-first-guard.service`,
    /// before the network); `wickd apply-kept` then loads the kept file
    /// over it. If there is no kept file, or it will not load, the first
    /// guard stays (and is loaded again from `first_guard_file`), so the
    /// router never comes up open (docs/standard.md B-02; round-3 WB3-01,
    /// WB3-02).
    Guard {
        /// The kept table file (`/etc/wick/nftables/wick_gatekeeper.nft`).
        table_file: &'static str,
        /// The first guard's root-owned file, which the install put
        /// outside every folder wick may write (`/usr/lib/wick/first-guard.nft`);
        /// only ever loaded, never written by wick.
        first_guard_file: &'static str,
        /// The first guard: the whole file, the same table's name.
        #[serde(skip)]
        first_guard: &'static str,
    },
    /// One firewall table in the kernel, loaded again from its kept file at
    /// boot, after the guard and before the network comes up.
    FirewallTable {
        /// The kept table file (`/etc/wick/nftables/wick_doors.nft`).
        table_file: &'static str,
    },
    /// Other work in the kernel, or a unit that may not start by itself
    /// (roads, queues, the access point): put back once the network is up,
    /// by planning from the kept settings and applying what differs.
    PlannedAgain {
        /// What a restart wipes, in a few words.
        why: &'static str,
        /// Also put back while wickd runs: its work can vanish without a
        /// restart (a PPPoE login makes `ppp0` again, and the kernel
        /// forgets the queues on the old one). wickd then plans from the
        /// kept settings once a minute and, when the plan is not empty,
        /// applies and keeps it as it does at boot (`server/src/boot.rs`
        /// `put_back_watched`). Most jobs: `false`.
        watched: bool,
    },
}

/// A card of facts only wickd knows, which a job's page shows after the
/// job's own facts. The job draws nothing of it; wickd hands it in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum WickdCard {
    /// The owner's logins, sessions and agent tokens.
    Logins,
    /// The journal's hash chain, checked over every kept file.
    JournalChain,
    /// What each timetable line was approved to run, and what ran.
    TimetableApprovals,
    /// Download links for the kept copies, and the way to bring one back
    /// from a file (wickd's own routes, `/backups`).
    BackupFiles,
    /// A new tunnel end's config, which wickd shows once after the
    /// password, with its QR code, then removes (`/tunnel/new-end`).
    NewTunnelEnd,
}

/// What wickd does once a job's plan is kept, besides saving its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum AfterKeep {
    /// Only save the job's settings: what every job asks.
    SaveSettings,
    /// The plan was a timetable: keep what each line was approved to run,
    /// worked out when the plan was made.
    StoreTimetableApprovals,
}

/// A way's declaration: what it is, what it costs, what it may touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct WayAbout {
    /// The job it does: `wireless-network`.
    pub job: &'static str,
    /// Stable id within the job: `hostapd`.
    pub id: &'static str,
    /// Plain name: "hostapd".
    pub title: &'static str,
    /// The trade-off, in one line: why pick this way over another.
    pub trade_off: &'static str,
    /// Programs and files it reads to see what the machine is doing.
    pub reads: &'static [Allow],
    /// Programs it runs and files it writes when a plan is applied, each
    /// with its impact. A step's impact is worked out from these.
    pub changes: &'static [Change],
    /// What must be installed for it to work.
    pub needs: &'static [Need],
    /// The file the way is written in (`file!()`).
    pub source: &'static str,
}

/// A way as one job has it: its declaration, and whether it can run here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WayStatus {
    pub about: WayAbout,
    /// Needs that are not installed on this machine. Empty: available.
    pub missing: Vec<Need>,
    /// The way doing the job now.
    pub active: bool,
    /// The way takes part in handovers ([`Way::HANDOVER`]).
    pub hands_over: bool,
    /// The active way can hand the job to this one now: it is a choice
    /// under Way on the job's form. An available way that is not offered
    /// is badged "not offered here" (round-3 UI3-02).
    pub offered: bool,
}

/// One read-only question for the machine.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Look {
    /// Run a read-only program and read what it prints.
    Command { program: String, args: Vec<String> },
    /// Read a file.
    File { path: String },
    /// A small test the machine does itself, without starting a program
    /// (a health check): see [`Probe`].
    Probe(Probe),
}

/// A small network test the machine does itself: no program is started,
/// nothing is changed, and each test has its own time limit. Health checks
/// ask these again and again; the answer is how long it took, or why it
/// failed.
///
/// Every target comes from the owner's checked settings, and the machine
/// checks its shape again ([`Probe::well_formed`]) before it sends a byte.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Probe {
    /// Open a TCP connection to `address`, then close it at once (is the
    /// door open?). Answer: the milliseconds it took.
    Tcp { address: SocketAddr, timeout_ms: u32 },
    /// Ask the web server at `address` for `path` with `Host: host`, over
    /// plain HTTP/1.1, and read only the status line (does the shop answer?).
    /// Answer: the status code and the milliseconds.
    Http { address: SocketAddr, host: String, path: String, timeout_ms: u32 },
    /// Ask the name server at `server` for the address (A record) of `name`
    /// (does the phone book answer?). Answer: the reply code, how many
    /// answers, and the milliseconds.
    Dns { server: SocketAddr, name: String, timeout_ms: u32 },
}

/// The kinds of [`Probe`], as a way declares them (`Allow::Probe`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum ProbeKind {
    Tcp,
    Http,
    Dns,
}

/// The longest name or host a probe carries (RFC 1035: 253 characters).
pub const PROBE_NAME_MOST: usize = 253;

/// The longest path an HTTP probe asks for.
pub const PROBE_PATH_MOST: usize = 256;

impl Probe {
    pub fn kind(&self) -> ProbeKind {
        match self {
            Probe::Tcp { .. } => ProbeKind::Tcp,
            Probe::Http { .. } => ProbeKind::Http,
            Probe::Dns { .. } => ProbeKind::Dns,
        }
    }

    /// The time limit, in milliseconds.
    pub fn timeout_ms(&self) -> u32 {
        match self {
            Probe::Tcp { timeout_ms, .. } | Probe::Http { timeout_ms, .. } | Probe::Dns { timeout_ms, .. } => *timeout_ms,
        }
    }

    /// Can this probe go out as it is? A real address and port (never
    /// "every address" or port 0), a time limit, and a name or path that can
    /// never become a second header or a second question: DNS letters,
    /// digits, `-` and `.` only; a path of visible characters starting with
    /// `/`. Both machines refuse a probe that is not.
    pub fn well_formed(&self) -> bool {
        let address_ok = |a: &SocketAddr| !a.ip().is_unspecified() && a.port() != 0;
        let name_ok = |n: &str| {
            !n.is_empty()
                && n.len() <= PROBE_NAME_MOST
                && !n.starts_with(['-', '.'])
                && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        };
        let path_ok = |p: &str| p.starts_with('/') && p.len() <= PROBE_PATH_MOST && p.chars().all(|c| c.is_ascii_graphic());
        self.timeout_ms() > 0
            && match self {
                Probe::Tcp { address, .. } => address_ok(address),
                Probe::Http { address, host, path, .. } => address_ok(address) && name_ok(host) && path_ok(path),
                Probe::Dns { server, name, .. } => address_ok(server) && name_ok(name),
            }
    }

    /// As a person reads it: `probe http 93.184.215.14:80 example.com /`.
    pub fn shown(&self) -> String {
        match self {
            Probe::Tcp { address, .. } => format!("probe tcp {address}"),
            Probe::Http { address, host, path, .. } => format!("probe http {address} {host} {path}"),
            Probe::Dns { server, name, .. } => format!("probe dns {server} {name}"),
        }
    }
}

impl Look {
    pub fn command(program: &str, args: &[&str]) -> Look {
        Look::Command { program: program.to_string(), args: args.iter().map(|a| a.to_string()).collect() }
    }

    pub fn file(path: &str) -> Look {
        Look::File { path: path.to_string() }
    }

    /// As a person reads it: `ip -j neigh`, or `read /etc/hostapd/wlp3s0.conf`.
    pub fn shown(&self) -> String {
        match self {
            Look::Command { program, args } => std::iter::once(program).chain(args).cloned().collect::<Vec<_>>().join(" "),
            Look::File { path } => format!("read {path}"),
            Look::Probe(probe) => probe.shown(),
        }
    }
}

/// What the machine said to one [`Look`].
#[derive(Clone, PartialEq, Eq)]
pub enum Answer {
    /// The program's output, or the file's content.
    Text(String),
    /// The file does not exist (a fact, not a failure).
    NoSuchFile,
    /// It could not be answered, and why, in a sentence.
    Failed(String),
}

/// Answers may hold secrets (a hostapd file holds the Wi-Fi password), so
/// `{:?}` shows only their size.
impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Answer::NoSuchFile => f.write_str("NoSuchFile"),
            Answer::Failed(why) => write!(f, "Failed({why})"),
        }
    }
}

/// Every answer from one look, by question.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answers {
    answers: BTreeMap<Look, Answer>,
}

impl Answers {
    pub fn new() -> Answers {
        Answers::default()
    }

    pub fn insert(&mut self, look: Look, answer: Answer) {
        self.answers.insert(look, answer);
    }

    /// The text answer to a look, if it was asked and answered.
    pub fn text(&self, look: &Look) -> Option<&str> {
        match self.answers.get(look) {
            Some(Answer::Text(text)) => Some(text),
            _ => None,
        }
    }

    pub fn get(&self, look: &Look) -> Option<&Answer> {
        self.answers.get(look)
    }

    pub fn has(&self, look: &Look) -> bool {
        self.answers.contains_key(look)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Look, &Answer)> {
        self.answers.iter()
    }
}

/// Settings the owner wants to change, as `key = value`, each one already
/// checked against its field (known key, right shape, bounded length).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Changes {
    values: BTreeMap<String, String>,
}

impl Changes {
    /// Check typed pairs against the fields. Unknown keys and badly shaped
    /// values are problems. When a key comes twice the last one wins (that is
    /// how an HTML checkbox says "on" after its hidden "off"). An empty
    /// secret means "keep the current one" and is left out.
    pub fn check(typed: &[(String, String)], fields: &[Field]) -> Result<Changes, Vec<Problem>> {
        let mut values = BTreeMap::new();
        let mut problems = Vec::new();
        for (key, value) in typed {
            let Some(field) = fields.iter().find(|f| &f.key == key) else {
                problems.push(Problem::general(format!("There is no setting called \"{}\" here.", shown(key, ECHO_MOST))));
                continue;
            };
            if field.is_secret() && value.is_empty() {
                values.remove(key);
                continue;
            }
            match field.accept(value) {
                Ok(tidy) => {
                    values.insert(key.clone(), tidy);
                }
                Err(problem) => problems.push(problem),
            }
        }
        if problems.is_empty() {
            Ok(Changes { values })
        } else {
            Err(problems)
        }
    }

    /// The new value for a setting, if the owner gave one.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// A list setting (one entry per line), each line read with `read`:
    /// `None` when the owner did not change it, else every entry, or one
    /// problem per line that does not read, saying which line ("Line 2:
    /// ..."). Blank lines were already dropped by the field, so the numbers
    /// count the lines the owner sees.
    pub fn lines<T>(&self, key: &str, read: impl Fn(&str) -> Result<T, String>) -> Option<Result<Vec<T>, Vec<Problem>>> {
        let text = self.get(key)?;
        let mut entries = Vec::new();
        let mut problems = Vec::new();
        for (number, line) in text.lines().enumerate() {
            match read(line) {
                Ok(entry) => entries.push(entry),
                Err(why) => problems.push(Problem::about(key, format!("Line {}: {why}", number + 1))),
            }
        }
        Some(if problems.is_empty() { Ok(entries) } else { Err(problems) })
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// Changes may hold a new password, so `{:?}` shows only the keys.
impl fmt::Debug for Changes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.values.keys()).finish()
    }
}

/// A reply to changes: what is wrong, or what would run, and in which way.
///
/// The rule "a plan with problems cannot be applied" is kept here, by
/// construction: a proposal with problems has an empty plan and no settings.
/// So is the rule that a step's impact comes from the way's declaration
/// ([`Proposal::from_way`]).
#[derive(Clone, PartialEq, Eq)]
pub struct Proposal {
    settings: String,
    problems: Vec<Problem>,
    plan: Plan,
    way: Option<WayAbout>,
    /// Advanced settings (parameters and safety switches) this proposal
    /// changes, by label. Changing them is high impact even when nothing
    /// runs: an agent must not loosen the limits that hold it.
    guarded: Vec<String>,
}

impl Proposal {
    /// `settings` is the text of the settings file the plan leads to.
    pub fn new(settings: String, problems: Vec<Problem>, plan: Plan) -> Proposal {
        if problems.is_empty() {
            Proposal { settings, problems, plan, way: None, guarded: Vec::new() }
        } else {
            Proposal { settings: String::new(), problems, plan: Plan::empty(), way: None, guarded: Vec::new() }
        }
    }

    /// A ready proposal from one way: its new settings file and its plan.
    /// Problems found in the plan's commands (see
    /// [`crate::reach::refused_commands`]) turn it into a refusal. Each
    /// step's impact is set here, from the declaration: the highest impact
    /// of every command it runs and every undo command.
    pub fn from_way(way: WayAbout, settings: String, plan: Plan) -> Proposal {
        let (steps, refused) = rated(&way, plan.steps);
        let mut proposal = Proposal::new(settings, refused, Plan::new(steps));
        if proposal.is_ready() {
            proposal.way = Some(way);
        }
        proposal
    }

    /// A ready proposal that hands the job from one way to another
    /// ([`Way::HANDOVER`]): the old way's `stop` steps first, each marked
    /// with the old way ([`Step::way`]) so the applier runs and undoes it
    /// with that declaration, then the new way's `start` steps. Each half
    /// is checked and rated against its own way's declaration, so neither
    /// way may run a command only the other declared. The proposal names
    /// the new way: its settings file names the new way, and the plan runs
    /// as the new way except for the marked steps. Undo runs newest first,
    /// so it takes the new way's work off before it puts the old way's back.
    pub fn handover(old: WayAbout, new: WayAbout, settings: String, stop: Vec<Step>, start: Plan) -> Proposal {
        let (mut stopping, mut refused) = rated(&old, stop);
        for step in &mut stopping {
            step.way = Some(Box::new(old));
            step.says = format!("Old way ({}): {}", old.title, step.says);
        }
        let (mut starting, more) = rated(&new, start.steps);
        for step in &mut starting {
            step.says = format!("New way ({}): {}", new.title, step.says);
        }
        refused.extend(more);
        stopping.extend(starting);
        let mut proposal = Proposal::new(settings, refused, Plan::new(stopping));
        if proposal.is_ready() {
            proposal.way = Some(new);
        }
        proposal
    }

    /// Say which advanced settings (parameters, safety switches) this
    /// proposal changes, by label. Any makes it high impact.
    pub fn changing_advanced(mut self, labels: Vec<String>) -> Proposal {
        if self.is_ready() {
            self.guarded = labels;
        }
        self
    }

    /// The advanced settings this proposal changes, by label.
    pub fn advanced_changes(&self) -> &[String] {
        &self.guarded
    }

    /// How much harm applying it could do: its riskiest step, and high when
    /// it changes an advanced setting.
    pub fn impact(&self) -> Impact {
        if self.guarded.is_empty() {
            self.plan.impact()
        } else {
            Impact::High
        }
    }

    /// A proposal that cannot go ahead, for one reason.
    pub fn refused(problem: Problem) -> Proposal {
        Proposal::new(String::new(), vec![problem], Plan::empty())
    }

    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The way whose plan this is: the machine runs it with that way's
    /// declaration.
    pub fn way(&self) -> Option<&WayAbout> {
        self.way.as_ref()
    }

    /// The settings file text this proposal leads to. May hold secrets:
    /// for the settings file only, never for a page or a log.
    pub fn settings(&self) -> &str {
        &self.settings
    }

    /// No problems: it may be applied (or saved, if the plan is empty).
    pub fn is_ready(&self) -> bool {
        self.problems.is_empty()
    }
}

/// Check every command of these steps (and their undo) against one way's
/// declaration, and rate each step from it: the highest impact of every
/// command it runs and every undo command. Problems for commands the way
/// did not declare, or a secret on a command line.
fn rated(way: &WayAbout, steps: Vec<Step>) -> (Vec<Step>, Vec<Problem>) {
    let mut plan = Plan::new(steps);
    let refused = crate::reach::refused_commands(way, &plan);
    for step in &mut plan.steps {
        let everything = step.commands.iter().chain(&step.undo);
        step.impact = everything.map(|c| crate::reach::impact_of(way, c)).max().unwrap_or(Impact::Low);
    }
    (plan.steps, refused)
}

/// The settings text may hold a password, so `{:?}` leaves it out.
impl fmt::Debug for Proposal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Proposal").field("problems", &self.problems).field("plan", &self.plan).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldKind;
    use crate::plan::{Command, Step};

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn fields() -> Vec<Field> {
        vec![
            Field::new("name", "Name", "n", "", FieldKind::Text { max_len: 8 }, ""),
            Field::new("password", "Password", "p", "", FieldKind::Secret { max_len: 63 }, ""),
            Field::new("hidden", "Hidden", "h", "", FieldKind::Toggle, "off"),
        ]
    }

    #[test]
    fn a_probe_that_could_carry_a_second_header_or_question_is_not_well_formed() {
        let at = |text: &str| text.parse::<SocketAddr>().unwrap_or_else(|_| SocketAddr::from(([0, 0, 0, 0], 0)));
        let http = |host: &str, path: &str| Probe::Http {
            address: at("93.184.215.14:80"),
            host: host.into(),
            path: path.into(),
            timeout_ms: 4000,
        };
        assert!(http("example.com", "/").well_formed());
        assert!(!http("example.com\r\nX: y", "/").well_formed());
        assert!(!http("example.com", "/ HTTP/1.0\r\n").well_formed());
        assert!(!http("example.com", "no-slash").well_formed());
        assert!(!Probe::Tcp { address: at("0.0.0.0:22"), timeout_ms: 4000 }.well_formed(), "never every address");
        assert!(!Probe::Tcp { address: at("10.77.0.1:0"), timeout_ms: 4000 }.well_formed(), "never port 0");
        assert!(!Probe::Dns { server: at("1.1.1.1:53"), name: "-x".into(), timeout_ms: 4000 }.well_formed());
        assert!(!Probe::Tcp { address: at("10.77.0.1:53"), timeout_ms: 0 }.well_formed(), "a probe needs a time limit");
    }

    #[test]
    fn an_unknown_setting_is_a_problem() {
        let problems = Changes::check(&pairs(&[("colour", "red")]), &fields()).err().unwrap_or_default();
        assert!(problems[0].says.contains("no setting called \"colour\""));
    }

    #[test]
    fn the_last_value_of_a_repeated_key_wins() {
        let changes = Changes::check(&pairs(&[("hidden", "off"), ("hidden", "on")]), &fields()).unwrap_or_default();
        assert_eq!(changes.get("hidden"), Some("on"));
    }

    #[test]
    fn debug_never_shows_a_new_password() {
        let changes = Changes::check(&pairs(&[("password", "hunter2hunter2")]), &fields()).unwrap_or_default();
        assert!(!format!("{changes:?}").contains("hunter2"));
    }

    #[test]
    fn an_empty_secret_keeps_the_current_one() {
        let changes = Changes::check(&pairs(&[("password", "")]), &fields()).unwrap_or_default();
        assert_eq!(changes.get("password"), None);
    }

    #[test]
    fn a_proposal_with_problems_carries_no_plan_and_no_settings() {
        let plan = Plan::new(vec![Step::new("do it").run(Command::program("true", &[]))]);
        let p = Proposal::new("{\"password\":\"x\"}".into(), vec![Problem::general("no")], plan);
        assert!(p.plan().is_empty() && p.settings().is_empty() && !p.is_ready());
    }

    #[test]
    fn a_proposal_from_a_way_with_an_undeclared_command_is_refused() {
        let ok = Plan::new(vec![Step::new("restart").run(Command::program("systemctl", &["restart", "x"]))]);
        assert_eq!(Proposal::from_way(WAY, "{}".into(), ok).way().map(|w| w.id), Some("test"));
        let bad = Plan::new(vec![Step::new("stop").run(Command::program("systemctl", &["stop", "ssh"]))]);
        let refused = Proposal::from_way(WAY, "{}".into(), bad);
        assert!(!refused.is_ready() && refused.way().is_none());
    }

    const WAY: WayAbout = WayAbout {
        job: "test",
        id: "test",
        title: "test",
        trade_off: "",
        reads: &[],
        changes: &[
            Change::high(Allow::Program { program: "systemctl", args: &["restart", "*"] }, "restarts a service"),
            Change::low(Allow::Program { program: "systemctl", args: &["reload", "*"] }, "re-reads a list"),
        ],
        needs: &[],
        source: "",
    };

    #[test]
    fn a_steps_impact_is_the_highest_of_its_commands_and_its_undo() {
        let reload = || Command::program("systemctl", &["reload", "pool"]);
        let restart = || Command::program("systemctl", &["restart", "pool"]);
        let gentle = Step::new("re-read").run(reload()).undo(reload());
        let rough_undo = Step::new("re-read, undo restarts").run(reload()).undo(restart());
        let proposal = Proposal::from_way(WAY, "{}".into(), Plan::new(vec![gentle, rough_undo]));
        let impacts: Vec<Impact> = proposal.plan().steps.iter().map(Step::impact).collect();
        assert_eq!(impacts, [Impact::Low, Impact::High]);
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_way_cannot_lower_a_steps_impact_itself() {
        let mut step = Step::new("restart").run(Command::program("systemctl", &["restart", "pool"]));
        step.impact = Impact::Low;
        let proposal = Proposal::from_way(WAY, "{}".into(), Plan::new(vec![step]));
        assert_eq!(proposal.plan().steps[0].impact(), Impact::High);
    }

    const OTHER: WayAbout = WayAbout {
        id: "other",
        changes: &[Change::low(Allow::Program { program: "systemctl", args: &["reload", "*"] }, "re-reads a list")],
        ..WAY
    };

    #[test]
    fn a_handover_runs_the_old_ways_steps_as_the_old_way_and_checks_each_half_against_its_own_declaration() {
        let stop = vec![Step::new("stop the old").run(Command::program("systemctl", &["reload", "old"]))];
        let start = Plan::new(vec![Step::new("start the new").run(Command::program("systemctl", &["restart", "new"]))]);
        let proposal = Proposal::handover(OTHER, WAY, "{}".into(), stop, start);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.way().map(|w| w.id), Some("test"), "the plan names the new way");
        let ways: Vec<Option<&str>> = proposal.plan().steps.iter().map(|s| s.way().map(|w| w.id)).collect();
        assert_eq!(ways, [Some("other"), None], "the old way's steps run as the old way, the new way's as the plan's way");
        let impacts: Vec<Impact> = proposal.plan().steps.iter().map(Step::impact).collect();
        assert_eq!(impacts, [Impact::Low, Impact::High], "each half is rated by its own declaration");
        let borrowed = vec![Step::new("stop the old with the new's command").run(Command::program("systemctl", &["restart", "old"]))];
        let refused = Proposal::handover(OTHER, WAY, "{}".into(), borrowed, Plan::empty());
        assert!(!refused.is_ready(), "the old way may not run what only the new way declared");
    }

    #[test]
    fn changing_an_advanced_setting_is_high_impact_even_when_nothing_runs() {
        let proposal = Proposal::from_way(WAY, "{}".into(), Plan::empty());
        assert_eq!(proposal.impact(), Impact::Low);
        let guarded = proposal.changing_advanced(vec!["Allow changing the road to the internet".into()]);
        assert_eq!(guarded.impact(), Impact::High);
    }
}
