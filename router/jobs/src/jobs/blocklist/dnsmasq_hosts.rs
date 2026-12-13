//! The one way to run the blocklist today: a hosts file of blocked names in
//! wick's shared dnsmasq folder, which NetworkManager's dnsmasq reads.
//!
//! The files are `/etc/wick/dnsmasq/hosts.d/blocklist` (`0.0.0.0`, the
//! IPv4 answer) and `blocklist-ipv6` beside it (`::`, the IPv6 answer):
//! every blocked name is in both. Two files, not one, so each stays under
//! wickd's limit for one file (4 MiB) with the biggest list the page offers
//! (Phishing Army, about 147,000 names; round-4 UI-1). dnsmasq(8), `--hostsdir`:
//! new or changed files there are read automatically and records of changed
//! or removed files dropped, so a new list, a name allowed or a list turned
//! off takes effect without restarting anything: nobody drops.
//!
//! A hosts line may hold several names after its address (hosts(5)); the
//! build writes [`build::NAMES_PER_LINE`] per line. To verify on the board:
//! that dnsmasq 2.90 reads lines of that length in a hosts folder.
//!
//! **No list text in wickd** (round-4 S-1): wickd never reads a download or
//! the files it builds. A look asks `wickd blocklist-summary` for their
//! sizes, counts and fingerprints ([`build::summary`]), and a plan writes a
//! small recipe and runs `wickd blocklist-build`, each in a process of its
//! own ([`build`]).
//!
//! **Wildcard lists** (OISD, Hagezi: a name and everything under it) cannot
//! go in a hosts file, which matches exact names only. Their names go in a
//! drop-in of their own, `/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf`,
//! as `local=/<name>/<name>.../` lines: dnsmasq(8) answers a name in those
//! domains, and every name under them, from local data only, so "no such
//! place". dnsmasq reads drop-ins only when it starts, so a change there
//! restarts the home network (high impact: every device drops for a few
//! seconds). A wildcard name that would cover something the router needs,
//! or a name you allowed, is left out (blocking less, never the router's
//! own needs). The same drop-in holds `log-queries` while the owner counts
//! what is turned away ([`crate::programs::dnsmasq_log`]).
//!
//! **Exempt devices** skip the blocklist through a firewall table of this
//! job's own, `table inet wick_blocklist` ([`EXEMPT_TABLE`], architecture
//! A22): a name question an exempt device (by hardware address) sends to
//! the router itself (UDP or TCP 53, `fib daddr type local`) is sent on to
//! the server the owner named (`dnat ip to <server>`; over IPv6 `dnat ip6
//! to <server>` when the owner named an IPv6 server too, round-4 NET-2),
//! so it is answered from outside, unblocked. A server on a home network is
//! refused (round-4 NET-1): it would answer the device from its own
//! address, which the device did not ask. It never meets name lookup's forced
//! DNS (`table inet wick_names` turns around questions to *other* servers,
//! `fib daddr type != local`), and the gatekeeper's preset "Devices ask
//! only the router for names" lets it pass (its first destination was the
//! router). Checked with `nft -c -f`, loaded with `nft -f`; high impact.
//! The kernel forgets it at a restart; wickd's boot loads it again.
//!
//! **Pausing** (round-4 F-32) uses the same table: for a few minutes, every
//! device's questions to the router are sent on to the owner's server, by
//! rules that match only while the clock is before the pause's end (`meta
//! time < <seconds since 1970>`, nft(8)). So blocking comes back by itself,
//! with nothing left to run and nobody to remember it; "Block again now"
//! removes the rules sooner. The end is kept in the rules' comment, so the
//! page reads it back from the table's file. To verify on the board: that
//! nft 1.0.9 takes `meta time` with seconds since 1970 in a nat chain.
//!
//! What is read: the shared home network and wick's drop-in (the folders
//! must be on), the summary of the downloads in `/var/lib/wick-blocklist/`
//! and of the files built from them, when each download was made (`stat`),
//! the router's clock (`date -u`), the wildcard drop-in only while counting
//! is on (its names tell the blocklist's answers apart), name lookup's DNS-over-TLS
//! file (its servers are never blocked), the running firewall rules (this
//! job's table, and whether forced DNS and the gatekeeper's presets run;
//! they need root), and, while counting is on, dnsmasq's lines today.
//!
//! What Apply does:
//!
//! - **fetch** (when a chosen list has no download yet, or the owner asked):
//!   the first step, one `curl` per list (shown under Advanced), with the
//!   list's fixed address, HTTPS only, the size cap and the time limit
//!   from the parameters, into its download file. Low impact, and never
//!   undone: a download is only a cache the build reads, so Keep or undo
//!   leaves it. A download that fails is skipped (the journal says why)
//!   and the rest go on.
//! - **use**, in the same plan: write the recipe and run `wickd
//!   blocklist-build exact`, which reads every chosen download (one
//!   fetched by this plan without a fingerprint, so a failed one is
//!   skipped; when none of the chosen lists is there it fails, and the
//!   plan is undone: nothing changes), joins them, and writes the
//!   blocklist files from the lists and your own names, the allow list
//!   and the router's needs taken out (low impact: dnsmasq re-reads its
//!   hosts folder by itself, nobody drops, and nothing the router needs
//!   can be in them). Its undo puts the files back as they were. With no
//!   list and no name, the files are removed.
//! - the first time only, wick's shared folders are turned on: one
//!   high-impact step that restarts the home network
//!   ([`crate::programs::dnsmasq::turn_on_folders`]).
//! - **exemptions**: the exemption table written, checked and loaded, or
//!   removed when no device is listed (high impact).
//! - the download of a list that is no longer chosen is removed (low
//!   impact), so wickd does not read it at every look.
//! - **on Tailscale** (`answer_on_tailscale`): write or remove
//!   [`dnsmasq::TAILSCALE_DROP_IN`] (`interface=tailscale0`,
//!   `no-dhcp-interface=tailscale0`) and restart the home network, so its
//!   dnsmasq also answers on the board's tailnet address (high impact).
//!   Refused while another network is shared (its dnsmasq would read the
//!   same line and stop), while Tailscale has no 100.64.0.0/10 address on
//!   the router, and while the address pool's own dnsmasq answers the home.

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::build::{self, Mode, Part, Recipe, Source, Summary, HOSTS6_FILE, HOSTS_FILE, RECIPE_FILE, RESOLVED_FILE, WILDCARD_FILE};
use super::catalogue::{
    HAGEZI_DOH, HAGEZI_FAKE, HAGEZI_GAMBLING_MINI, HAGEZI_LIGHT, OISD_NSFW_SMALL, OISD_SMALL, PHISHING_ARMY, STEVENBLACK,
};
use super::{
    needed_names, Blocklist, Fetched, Matches, OwnList, Pause, Seen, Settings, CATALOGUE, FETCH_TIME, LARGEST_DOWNLOAD, MOST_NAMES,
    QUERY_LINES, TOP_NAMES,
};
use crate::net::Cidr;
use crate::networks::{self, OtherNetwork};
use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::nft::{self, Loaded, NewChain, OwnTable, TableState};
use crate::programs::{date, dnsmasq_log, fetch_pin, hostapd, ip, iw, nmcli, resolvectl, stat, wickd};

/// The tables of other jobs this way looks for in the running rules (read
/// only, never changed): name lookup's forced DNS and the gatekeeper's.
const FORCED_DNS_TABLE: &str = "wick_names";
const GATEKEEPER_TABLE: &str = crate::firewall::GUARD_TABLE;

/// This job's own firewall table: the exempt devices' questions sent on.
pub const EXEMPT_TABLE: OwnTable = OwnTable {
    name: "wick_blocklist",
    file: "/etc/wick/nftables/wick_blocklist.nft",
    check_file: "/etc/wick/nftables/wick_blocklist.check",
};

/// `wickd blocklist-summary`: the downloads and the files built from them,
/// in a few hundred bytes ([`build::summary`]).
/// It is told the ids of the owner's own lists (round-4 F-31).
const SUMMARY: Allow = Allow::Program { program: wickd::PATH, args: &["blocklist-summary", "…"] };

/// The look behind [`SUMMARY`].
pub fn summary_look(s: &Settings) -> Look {
    let own: Vec<String> = s.own_lists.iter().map(OwnList::id).collect();
    let mut args = vec!["blocklist-summary"];
    args.extend(own.iter().map(String::as_str));
    Look::command(wickd::PATH, &args)
}

/// The own lists' ids a summary look asks about, if it is one.
/// `wickd` could not be started because its program is not there: the
/// first answer on a machine wick was never installed on. Only that exact
/// failure, never another.
fn wickd_not_there(answer: Option<&Answer>) -> bool {
    match answer {
        Some(Answer::NoSuchFile) => true,
        Some(Answer::Failed(why)) => {
            why.starts_with(&format!("Could not start {}:", wickd::PATH)) && why.contains("No such file or directory")
        }
        _ => false,
    }
}

/// `stat` said the path is not there (exit 1, "No such file or
/// directory"), not that it could not look.
fn stat_says_missing(answer: Option<&Answer>) -> bool {
    matches!(answer, Some(Answer::NoSuchFile))
        || matches!(answer, Some(Answer::Failed(why)) if why.contains("(exit 1)") && why.contains("No such file or directory"))
}

/// The looks that tell a machine wick was never installed on (no wickd)
/// from one whose files cannot be read: the downloads folder and the
/// files dnsmasq would read.
fn fresh_looks() -> [Look; 4] {
    [stat::modified(build::DOWNLOADS), Look::file(HOSTS_FILE), Look::file(HOSTS6_FILE), Look::file(WILDCARD_FILE)]
}

/// Nothing of the blocklist is on this machine: wickd is not there, the
/// downloads folder is not there, and no file dnsmasq would read is
/// there. Any other answer (a file there, a refusal, no answer) is not
/// fresh.
fn fresh_machine(answers: &Answers) -> bool {
    let [folder, files @ ..] = fresh_looks();
    stat_says_missing(answers.get(&folder)) && files.iter().all(|f| matches!(answers.get(f), Some(Answer::NoSuchFile)))
}

pub fn summary_asks(look: &Look) -> Option<Vec<String>> {
    match look {
        Look::Command { program, args } if program == wickd::PATH && args.first().is_some_and(|a| a == "blocklist-summary") => {
            Some(args[1..].to_vec())
        }
        _ => None,
    }
}

/// The options of a fetch, then the download file and the address: one
/// catalogue list, or one of the owner's own.
fn fetch_args(s: &Settings, download: &str, url: &str) -> Vec<String> {
    let bytes = (s.tuning.get(&LARGEST_DOWNLOAD) * 1024).to_string();
    let seconds = s.tuning.get(&FETCH_TIME).to_string();
    let mut args: Vec<String> = FETCH.iter().map(|w| w.to_string()).collect();
    args.extend(["--create-dirs", "--max-filesize", &bytes, "--max-time", &seconds, "--output", download, url].map(String::from));
    args
}

/// `wickd blocklist-build <word>`: a build, or its undo.
fn build_command(word: &str) -> Command {
    Command::program(wickd::PATH, &["blocklist-build", word])
}

/// The options every fetch uses, in the order the declaration lists them.
/// `--disable` must come first (curl(1): then no curlrc file is read);
/// `--proto =https` allows HTTPS and nothing else; `--fail` makes an HTTP
/// error a failed step; `--max-filesize` stops a download at the size cap
/// even while it runs (curl 8.4.0 and later; noble has 8.5.0).
const FETCH: [&str; 7] = ["--disable", "--proto", "=https", "--tlsv1.2", "--fail", "--silent", "--show-error"];

/// One catalogue list's whole download command, as the declaration allows
/// it: the fixed options, the size and time caps (`?`: the numbers from the
/// parameters), the list's own download file and its own HTTPS address.
/// Written once here so every list's line reads the same; each use is one
/// low-impact [`Change`].
macro_rules! fetch {
    ($list:expr, $does:literal) => {
        Change::low(
            Allow::Program {
                program: "curl",
                args: &[
                    FETCH[0],
                    FETCH[1],
                    FETCH[2],
                    FETCH[3],
                    FETCH[4],
                    FETCH[5],
                    FETCH[6],
                    "--create-dirs",
                    "--max-filesize",
                    "?",
                    "--max-time",
                    "?",
                    "--output",
                    $list.download,
                    $list.url,
                ],
            },
            $does,
        )
    };
}

pub const WAY: WayAbout = WayAbout {
    job: "blocklist",
    id: "dnsmasq-hosts",
    title: "the home network's dnsmasq, a hosts file of blocked names",
    trade_off: "Every device at home is covered at once and nothing extra runs; it cannot see devices that use their own encrypted DNS or fixed addresses, a change to a wildcard list restarts the home network, and lists are fetched again only when the owner, or a schedule the owner approved, asks.",
    reads: &[
        dnsmasq::READ_POOL_UNIT,
        nmcli::READ_PROFILE,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_DROP_IN,
        dnsmasq::READ_TAILSCALE_DROP_IN,
        networks::READ_NETWORK_LIST,
        SUMMARY,
        Allow::File { path: RESOLVED_FILE },
        Allow::File { path: WILDCARD_FILE },
        Allow::File { path: RECIPE_FILE },
        resolvectl::READ_QUERY,
        Allow::Program { program: "stat", args: &["--format=%Y", "/var/lib/wick-blocklist/*.download"] },
        Allow::Program { program: "stat", args: &["--format=%Y", build::DOWNLOADS] },
        Allow::File { path: HOSTS_FILE },
        Allow::File { path: HOSTS6_FILE },
        date::READ_UTC_NOW,
        dnsmasq_log::READ_TODAY,
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        Allow::File { path: EXEMPT_TABLE.file },
    ],
    changes: &[
        fetch!(STEVENBLACK, "downloads StevenBlack's list into the downloads folder, a cache only the build reads"),
        fetch!(OISD_SMALL, "downloads OISD's small list into the downloads folder, a cache only the build reads"),
        fetch!(HAGEZI_LIGHT, "downloads Hagezi's Light list into the downloads folder, a cache only the build reads"),
        fetch!(PHISHING_ARMY, "downloads Phishing Army's list into the downloads folder, a cache only the build reads"),
        fetch!(HAGEZI_FAKE, "downloads Hagezi's Fake list into the downloads folder, a cache only the build reads"),
        fetch!(OISD_NSFW_SMALL, "downloads OISD's NSFW small list into the downloads folder, a cache only the build reads"),
        fetch!(HAGEZI_GAMBLING_MINI, "downloads Hagezi's Gambling mini list into the downloads folder, a cache only the build reads"),
        fetch!(HAGEZI_DOH, "downloads Hagezi's list of encrypted DNS servers into the downloads folder, a cache only the build reads"),
        // A list of the owner's own, by its address (round-4 F-31): checked
        // as an HTTPS address of a name on the internet before it gets here,
        // and only the owner may add one (an advanced field).
        Change::low(
            Allow::Program {
                program: "curl",
                args: &[
                    FETCH[0],
                    FETCH[1],
                    FETCH[2],
                    FETCH[3],
                    FETCH[4],
                    FETCH[5],
                    FETCH[6],
                    "--create-dirs",
                    "--max-filesize",
                    "?",
                    "--max-time",
                    "?",
                    "--resolve",
                    "?",
                    "--output",
                    "/var/lib/wick-blocklist/own-*.download",
                    "?",
                ],
            },
            "downloads a list you added by its address into the downloads folder, a cache only the build reads",
        ),
        Change::low(
            Allow::File { path: "/var/lib/wick-blocklist/*.download" },
            "removes a download nothing uses (its list was turned off)",
        ),
        // Only ever removed by a plan (the build writes them): every name
        // they held answers again, so an agent's removal waits (SEC-10).
        Change::high(Allow::File { path: HOSTS_FILE }, "removes the blocked names: every name the lists held answers again"),
        Change::high(Allow::File { path: HOSTS6_FILE }, "removes the same names for IPv6 questions"),
        Change::low(
            Allow::File { path: RECIPE_FILE },
            "writes the recipe the build reads (which downloads, your own names, the router's needs); nothing else reads it",
        ),
        Change::low(
            Allow::Program { program: wickd::PATH, args: &["blocklist-build", "exact"] },
            "writes the blocked names from the downloads, in a process of its own; dnsmasq re-reads them by itself and nobody drops",
        ),
        Change::high(
            Allow::Program { program: wickd::PATH, args: &["blocklist-build", build::EXACT_FEWER] },
            "writes the blocked names without a list now in use: the names only that list held answer again",
        ),
        Change::low(
            Allow::Program { program: wickd::PATH, args: &["blocklist-build", "restore-exact"] },
            "puts the blocked names back as they were before the last build",
        ),
        Change::high(
            Allow::Program { program: wickd::PATH, args: &["blocklist-build", "wildcard"] },
            "writes the names blocked with everything under them (and the diary switch, while counting), in a process of its own; dnsmasq reads them when the home network restarts",
        ),
        Change::high(
            Allow::Program { program: wickd::PATH, args: &["blocklist-build", "restore-wildcard"] },
            "puts the wildcard names back as they were before the last build; dnsmasq reads them when the home network restarts",
        ),
        Change::high(
            Allow::File { path: WILDCARD_FILE },
            "writes the names blocked with everything under them (and the diary switch, while counting); dnsmasq reads them when the home network restarts",
        ),
        dnsmasq::MAKE_HOSTS_DIR,
        dnsmasq::MAKE_DHCP_HOSTS_DIR,
        dnsmasq::WRITE_DROP_IN,
        dnsmasq::WRITE_TAILSCALE_DROP_IN,
        nmcli::BRING_UP,
        hostapd::RESTART,
        dnsmasq::RESTART_POOL_UNIT,
        Change::low(Allow::File { path: EXEMPT_TABLE.check_file }, "writes the exemption rules to a scratch copy that nothing loads"),
        Change::low(
            Allow::Program { program: "nft", args: &["-c", "-f", EXEMPT_TABLE.check_file] },
            "checks the scratch copy without loading it; changes nothing",
        ),
        Change::high(
            Allow::File { path: EXEMPT_TABLE.file },
            "writes the exemption rules, which load again at boot; a wrong rule sends a device's names elsewhere",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", EXEMPT_TABLE.file] },
            "loads the exemption rules: the listed devices' name questions go to the server you named",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["destroy", "table", "inet", EXEMPT_TABLE.name] },
            "removes the exemption rules: every device gets the blocklist again",
        ),
    ],
    needs: &[
        Need { thing: Thing::Program("curl"), why: "downloads the lists you choose", install: "apt install curl" },
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the home network's dnsmasq", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "answers the home network's name questions", install: "apt install dnsmasq-base" },
    ],
    source: file!(),
};

pub struct DnsmasqHosts;

/// This way's own setting: the home network's NetworkManager profile. Kept
/// in `blocklist.json` under `way_settings`; empty means `wick-lan`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub profile: String,
}

impl Own {
    fn profile(&self) -> &str {
        if self.profile.is_empty() {
            dnsmasq::DEFAULT_PROFILE
        } else {
            &self.profile
        }
    }
}

/// What only this way needs: the shared home network, the summary of the
/// downloads and the files built from them (counts and fingerprints, never
/// their text: round-4 S-1), and the DNS-over-TLS server names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub home: SharedHome,
    pub summary: Summary,
    pub dot_names: Vec<crate::net::DomainName>,
    /// The other shared networks: their dnsmasq reads the wildcard drop-in
    /// too, so a change restarts them as well (round-3 judging NW3-11).
    pub others: Vec<OtherNetwork>,
    /// The other shared networks could not be read (why): the exemption
    /// rules must name every network's bridge, so they wait.
    pub others_unread: Option<String>,
    /// This job's exemption table on the machine.
    pub exempt_table: TableState,
    /// The networks of every home bridge (the home network's and each other
    /// network's, IPv4 and IPv6 but not link-local): an exempt device's
    /// server may not be on one (round-4 NET-1).
    pub inside_networks: Vec<Cidr>,
    /// The lists in the recipe the exact names were last built from: one
    /// left out takes a protection away (round-5 SEC-10).
    pub in_use: Vec<String>,
    /// Each list of your own's site, and the addresses its name had when
    /// the router looked (round-5 SEC-15).
    pub own_sites: Vec<(String, Vec<std::net::IpAddr>)>,
    /// Every address on the router's own interfaces.
    pub router_addresses: Vec<std::net::IpAddr>,
    /// Every network the router is on: the inside networks, and the
    /// uplink's own (where the modem is), so no list comes from there.
    pub near_networks: Vec<Cidr>,
    /// The summary could not be asked because wickd is not on the machine
    /// (never installed): look whether anything of the blocklist is.
    pub wickd_not_there: bool,
}

impl Way<Blocklist> for DnsmasqHosts {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = dnsmasq::shared_home_looks(own.profile());
        looks.extend([summary_look(settings), Look::file(RESOLVED_FILE), Look::file(RECIPE_FILE), networks::other_networks_look()]);
        looks.extend(nft::table_looks(&EXEMPT_TABLE));
        looks.extend(settings.own_lists.iter().map(|l| resolvectl::query(l.host())));
        looks.push(date::utc_now());
        looks.push(Look::file(dnsmasq::TAILSCALE_DROP_IN));
        if facts.wickd_not_there {
            looks.extend(fresh_looks());
        }
        // Round two: when each download that is there was made, and, while
        // counting, today's lines.
        looks.extend(CATALOGUE.iter().filter(|l| seen.fetched(l.id).is_some()).map(|l| stat::modified(l.download)));
        if settings.count_turned_away {
            // Only while counting: the drop-in's names tell the blocklist's
            // answers in the diary apart from others'.
            looks.push(Look::file(WILDCARD_FILE));
            looks.push(dnsmasq_log::today(query_lines(settings)));
        }
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let home = dnsmasq::see_shared_home(answers, own.profile());
        let mut seen = Seen {
            source: format!("wick's dnsmasq folder and the downloads in /var/lib/wick-blocklist (profile {})", own.profile()),
            notes: home.notes.clone(),
            ..Seen::default()
        };
        let mut facts = Facts { home, ..Facts::default() };
        match networks::see_other_networks(answers) {
            Ok(others) => facts.others = others,
            Err(why) => {
                seen.notes.push(format!("{why} A change to the wildcard lists restarts only the home network."));
                facts.others_unread = Some(why);
            }
        }
        seen.files_read = true;
        let summary_answer = answers.get(&summary_look(settings));
        facts.wickd_not_there = wickd_not_there(summary_answer);
        match summary_answer {
            Some(Answer::Text(text)) => facts.summary = build::parse_summary(text),
            // A machine wick was never installed on: nothing downloaded,
            // nothing built, so nothing is blocked yet (known, not guessed).
            // (Notes show as "could not read", so none is added.)
            _ if facts.wickd_not_there && fresh_machine(answers) => {}
            Some(Answer::Failed(why)) => {
                seen.files_read = false;
                seen.notes.push(format!("The blocklist's summary (wickd blocklist-summary) could not be read: {why}"));
            }
            _ => seen.files_read = false,
        }
        let summary = &facts.summary;
        for (built, path) in [(&summary.exact, HOSTS_FILE), (&summary.exact6, HOSTS6_FILE), (&summary.wildcard, WILDCARD_FILE)] {
            if let build::Built::Unreadable(why) = built {
                seen.files_read = false;
                seen.notes.push(format!("{path} could not be read: {why}"));
            }
        }
        if summary.exact.is_present() || summary.wildcard.is_present() {
            seen.blocking = Some(summary.exact.names() + summary.wildcard.names());
        }
        seen.file_bytes = seen.files_read.then(|| summary.exact.bytes() + summary.exact6.bytes() + summary.wildcard.bytes());
        if let Some(text) = answers.text(&Look::file(RESOLVED_FILE)) {
            facts.dot_names = build::dot_names(text);
        }
        if let Some(recipe) = answers.text(&Look::file(RECIPE_FILE)).and_then(|t| serde_json::from_str::<Recipe>(t).ok()) {
            facts.in_use = recipe.exact.lists.into_iter().map(|l| l.id).collect();
        }
        seen.now = answers.text(&date::utc_now()).and_then(stat::seconds_since_1970);
        for list in CATALOGUE {
            let fetched = summary.download(list.id).map(|d| Fetched { count: d.count, refused: d.refused, bytes: d.bytes, hash: d.hash });
            if let Some((_, why)) = summary.unreadable.iter().find(|(id, _)| id == list.id) {
                seen.notes.push(format!("The download of {} could not be read: {why}", list.title));
                seen.unreadable.push(list.id);
            }
            if let Some(at) = answers.text(&stat::modified(list.download)).and_then(stat::parse_modified) {
                seen.downloaded_at.push((list.id, at));
            }
            seen.fetched.push((list.id, fetched));
        }
        for list in &settings.own_lists {
            let id = list.id();
            let fetched = summary.download(&id).map(|d| Fetched { count: d.count, refused: d.refused, bytes: d.bytes, hash: d.hash });
            if let Some((_, why)) = summary.unreadable.iter().find(|(unread, _)| *unread == id) {
                seen.notes.push(format!("The download of {} could not be read: {why}", list.url()));
            }
            seen.own_fetched.push((id, fetched));
        }
        seen.joined_exact = summary.joined_exact.clone();
        seen.joined_wildcard = summary.joined_wildcard.clone();
        seen.kept = summary.kept.clone();
        seen.kept_count = summary.kept_count;
        let wildcard_text = answers.text(&Look::file(WILDCARD_FILE));
        seen.turned_away = settings.count_turned_away.then(|| turned_away(settings, answers, wildcard_text));
        facts.inside_networks = inside_networks(&facts, answers);
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        facts.router_addresses = fetch_pin::addresses_of(&interfaces);
        seen.on_tailscale = dnsmasq::answers_on_tailscale(answers.get(&Look::file(dnsmasq::TAILSCALE_DROP_IN)));
        seen.tailscale_address = tailnet_address(&interfaces);
        facts.near_networks = facts.inside_networks.iter().copied().chain(fetch_pin::networks_of(&interfaces)).collect();
        for host in settings.own_lists.iter().map(OwnList::host) {
            let found = answers.text(&resolvectl::query(host)).map(resolvectl::parse_query).unwrap_or_default();
            if found.is_empty() {
                seen.notes
                    .push(format!("{host} has no address the router could find, so your list there is not fetched until it has one."));
            }
            facts.own_sites.push((host.to_string(), found));
        }
        facts.exempt_table = nft::see_table(&EXEMPT_TABLE, answers);
        seen.paused_until = facts.exempt_table.file.as_deref().and_then(paused_until_in);
        seen.exemptions_running = facts.exempt_table.running();
        if let Some(ruleset) = &facts.exempt_table.ruleset {
            seen.forced_dns =
                Some(ruleset.rules_of("inet", FORCED_DNS_TABLE).any(|r| r.comment.as_deref().is_some_and(|c| c.starts_with("forced DNS"))));
            seen.gatekeeper_shields = gatekeeper_shields(ruleset);
        }
        (seen, facts)
    }

    /// The only way: in use wherever NetworkManager runs the shared dnsmasq,
    /// or the address pool's own dnsmasq answers the home bridge (UI-35).
    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.home.shared || facts.home.answered_by_pool()
    }

    /// Nothing to read back from the file (it holds no choices): the lists
    /// start off, and the owner chooses.
    fn adopt(&self, _seen: &Seen, _facts: &Facts) -> (Settings, Own) {
        (Settings::default(), Own { profile: dnsmasq::DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems: Vec<Problem> = facts.home.problem_for_names_files().map(Problem::general).into_iter().collect();
        problems.extend(pool_problems(new, facts));
        // Never a plan from files that could not be read (round-2 board,
        // BD-05): what is blocked now, or what a download holds, is not known.
        if !seen.files_read {
            problems.push(Problem::general("The blocklist's own files could not be read, so what is blocked now is not known and a change could not be compared. Nothing can be planned until they can."));
        }
        problems.extend(exempt_problems(new, seen, facts));
        problems.extend(tailscale_problems(new, seen, facts));
        // A name not looked up yet, or with no answer, is simply not fetched.
        let looked = |l: &&OwnList| facts.own_sites.iter().any(|(host, found)| host == l.host() && !found.is_empty());
        for list in new.own_lists.iter().filter(looked) {
            if let Err(why) = own_site(facts, list) {
                problems.push(Problem::about("own_lists", why));
            }
        }
        for list in CATALOGUE.iter().filter(|l| !new.fetch_now && new.chose(l) && seen.unreadable.contains(&l.id)) {
            problems.push(Problem::about(
                list.key,
                format!("The download of {} could not be read, so what it holds is not known.", list.title),
            ));
        }
        if new.fetch_now || waiting(new, seen) {
            return problems;
        }
        for list in CATALOGUE.iter().filter(|l| new.chose(l)) {
            if seen.fetched(list.id).is_some_and(|f| f.count == 0) {
                problems.push(Problem::about(
                    list.key,
                    format!("The download of {} holds no names that could be read; fetch it again.", list.title),
                ));
            }
        }
        for list in new.own_lists.iter().filter(|l| seen.fetched(&l.id()).is_some_and(|f| f.count == 0)) {
            problems.push(Problem::about(
                "own_lists",
                format!(
                    "{} holds no names that could be read (hosts lines or one name a line); check the address, or fetch it again.",
                    list.url()
                ),
            ));
        }
        let (exact, wildcard) = (exact_counts(new, seen), wildcard_counts(new, seen));
        let count = exact.unique + wildcard.unique;
        let most = new.tuning.get(&MOST_NAMES);
        if count as i64 > most {
            problems.push(Problem::general(format!(
                "The chosen lists and your own names come to up to {count} unique names (exact: {}; wildcard: {}); this page writes at most {most} (Most blocked names). Choose fewer lists, or raise that limit.",
                exact.words(),
                wildcard.words()
            )));
        }
        problems
    }

    fn plan(&self, old: &Settings, new: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let mut steps: Vec<Step> = tailscale_step(new, seen, facts).into_iter().collect();
        // One Apply does it all (the owner's bug: two rounds, and the
        // downloads undone with the first one's keep window): the lists
        // still to fetch are downloaded first, in the same plan, and the
        // build steps below read them. A download that fails is skipped
        // and the rest go on; the build skips its list, and when no list
        // is there at all it fails, so nothing is changed.
        let fresh = fetch_step(new, seen, facts);
        let fresh_ids = fresh.as_ref().map(|(_, ids)| ids.clone()).unwrap_or_default();
        steps.extend(fresh.map(|(step, _)| step));
        let recipe = recipe(new, seen, facts, &fresh_ids);
        let recipe_text = serde_json::to_string_pretty(&recipe).unwrap_or_default();
        let built = &facts.summary;
        let exact_stamp = Some(build::stamp(&recipe.exact));
        let exact_wanted = !recipe.exact.lists.is_empty() || !recipe.exact.block.is_empty();
        let exact_changes = if exact_wanted {
            new.use_downloaded || built.exact.stamp() != exact_stamp || built.exact6.stamp() != exact_stamp
        } else {
            built.exact.is_present() || built.exact6.is_present()
        };
        // Only a real change restarts the home network: "use the downloaded
        // lists" rewrites the exact names (low impact) every time, but never
        // restarts for wildcard names that are already in place.
        let drop_in_wanted = !recipe.wildcard.lists.is_empty() || new.count_turned_away;
        let wildcard_changes =
            if drop_in_wanted { built.wildcard.stamp() != Some(build::stamp(&recipe.wildcard)) } else { built.wildcard.is_present() };
        // The pool's own dnsmasq reads wick's names folder itself: no
        // drop-in, no restart of NetworkManager's (UI-35).
        let mut folders_on = facts.home.ready() || facts.home.answered_by_pool();
        if wildcard_changes {
            steps.push(wildcard_step(
                wildcard_counts(new, seen),
                drop_in_wanted,
                &recipe_text,
                new.count_turned_away,
                facts,
                !folders_on && exact_wanted,
            ));
            folders_on = true;
        }
        match (exact_changes, exact_wanted) {
            (false, _) => {}
            (true, false) => {
                let mut step = Step::new("Stop blocking the exact names: remove them");
                for (built, path) in [(&built.exact, HOSTS_FILE), (&built.exact6, HOSTS6_FILE)] {
                    if built.is_present() {
                        step = step.run(Command::remove_file(path));
                    }
                }
                steps.push(step);
            }
            (true, true) => {
                if !folders_on {
                    steps.push(dnsmasq::turn_on_folders(&facts.home));
                }
                let says = exact_says(&recipe, new, seen);
                // A list in use left out takes a protection away (SEC-10).
                let fewer = facts.in_use.iter().any(|id| !recipe.exact.lists.iter().any(|l| &l.id == id));
                steps.push(
                    Step::new(says)
                        .run(Command::write_file(RECIPE_FILE, recipe_text.clone()))
                        .run(build_command(if fewer { build::EXACT_FEWER } else { Mode::Exact.word() }))
                        .undo(build_command("restore-exact")),
                );
            }
        }
        steps.extend(forget_unchosen(old, new, seen));
        steps.extend(exempt_steps(new, seen, facts));
        Plan::new(steps)
    }
}

/// What the pool's own dnsmasq cannot do for the blocklist (UI-35): it
/// reads wick's names folder, so exact names are blocked; names with
/// everything under them and the diary of turned-away names are lines of
/// NetworkManager's drop-in, which only its dnsmasq reads.
fn pool_problems(new: &Settings, facts: &Facts) -> Vec<Problem> {
    if !facts.home.answered_by_pool() {
        return Vec::new();
    }
    let bridge = facts.home.bridge.as_deref().unwrap_or("the home bridge");
    let why = format!("The home network ({bridge}) is out of NetworkManager's shared mode, and the address pool's own dnsmasq answers its names: it reads the exact names, not the names blocked with everything under them, nor the diary of turned-away names. Choose a hosts list instead, or put the home network back in shared mode.");
    let mut problems: Vec<Problem> =
        CATALOGUE.iter().filter(|l| new.chose(l) && l.matches == Matches::AndBelow).map(|l| Problem::about(l.key, why.clone())).collect();
    if new.count_turned_away {
        problems.push(Problem::about("count_turned_away", why));
    }
    problems
}

/// The `--resolve` pin for a list of your own, from the addresses its
/// name had at the last look; why not, when it has none or a wrong one.
fn own_site(facts: &Facts, list: &OwnList) -> Result<String, String> {
    let found = facts.own_sites.iter().find(|(host, _)| host == list.host()).map(|(_, a)| a.as_slice()).unwrap_or_default();
    list.pinned(found, &fetch_pin::Near { router: &facts.router_addresses, networks: &facts.near_networks, public: &[] })
}

/// What the build is asked for: the chosen downloads with the fingerprints
/// this look saw, your own names, and the router's needs.
fn recipe(s: &Settings, seen: &Seen, facts: &Facts, fresh: &[String]) -> Recipe {
    // Your own lists' sites stay reachable, so they can be fetched again.
    let mut needed = needed_names(&facts.dot_names);
    needed.extend(s.own_lists.iter().map(|l| l.host().to_string()));
    let allow: Vec<String> = s.allow.iter().map(|n| n.as_str().to_string()).collect();
    let most_names = u64::try_from(s.tuning.get(&MOST_NAMES)).unwrap_or(0);
    // A list this plan downloads has no fingerprint yet: the build reads
    // what the download left (`None`).
    let source = |id: String| -> Option<Source> {
        if fresh.contains(&id) {
            return Some(Source { id, hash: None });
        }
        seen.fetched(&id).map(|f| Source { hash: Some(f.hash), id })
    };
    let sources = |matches: Matches| -> Vec<Source> {
        s.chosen().filter(|l| l.matches == matches).filter_map(|l| source(l.id.to_string())).collect()
    };
    let own = s.own_lists.iter().filter_map(|l| source(l.id()));
    Recipe {
        exact: Part {
            lists: sources(Matches::Exactly).into_iter().chain(own).collect(),
            allow: allow.clone(),
            block: s.block.iter().map(|n| n.as_str().to_string()).collect(),
            needed: needed.clone(),
            most_names,
            counting: false,
        },
        wildcard: Part { lists: sources(Matches::AndBelow), allow, block: Vec::new(), needed, most_names, counting: s.count_turned_away },
    }
}

/// What one kind of file's lists come to: joined (each name once, and
/// for wildcard lists without the names a parent covers) when the summary
/// joined exactly the chosen downloads of that kind, else their sum (the
/// most it could be, until the next look joins them). `extra` are your own
/// names, counted as they are.
fn part_counts(ids: Vec<String>, joined: Option<&build::JoinedLists>, seen: &Seen, extra: usize) -> build::Counts {
    let mut wanted = ids;
    wanted.sort();
    let same = joined.is_some_and(|j| {
        let mut had = j.ids.clone();
        had.sort();
        had == wanted
    });
    let mut counts = match joined {
        Some(j) if same => j.counts,
        _ => {
            let sum = wanted.iter().map(|id| expected_names(id, seen)).sum();
            build::Counts { from_lists: sum, unique: sum, ..build::Counts::default() }
        }
    };
    counts.from_lists += extra;
    counts.unique += extra;
    counts
}

/// What the exact build step says it does, with the joined counts.
fn exact_says(recipe: &Recipe, s: &Settings, seen: &Seen) -> String {
    if recipe.exact.lists.is_empty() {
        return format!("Answer {} blocked names with nothing (0.0.0.0 and ::)", recipe.exact.block.len());
    }
    let counts = exact_counts(s, seen);
    format!(
        "Answer up to {} blocked names with nothing (0.0.0.0 and ::), less your allowed names and the router's needs ({})",
        counts.unique,
        counts.words()
    )
}

/// How many names a list holds: its download's count, or, before it is
/// downloaded, the catalogue's typical count (your own list: not known).
fn expected_names(id: &str, seen: &Seen) -> usize {
    match seen.fetched(id) {
        Some(f) => f.count,
        None => CATALOGUE.iter().find(|l| l.id == id).map_or(0, |l| l.typical_names as usize),
    }
}

/// The chosen ids of one kind: every one is downloaded, or downloaded by
/// the plan before its build.
fn fetched_ids(s: &Settings, _seen: &Seen, matches: Matches) -> Vec<String> {
    s.chosen().filter(|l| l.matches == matches).map(|l| l.id.to_string()).collect()
}

/// The most exact names the build could write: the chosen hosts and plain
/// lists' names and your own lists, joined, and your own names (some may
/// be allowed or needed).
fn exact_counts(s: &Settings, seen: &Seen) -> build::Counts {
    let mut ids = fetched_ids(s, seen, Matches::Exactly);
    ids.extend(s.own_lists.iter().map(OwnList::id));
    part_counts(ids, seen.joined_exact.as_ref(), seen, s.block.len())
}

/// The most wildcard names the build could write, joined.
fn wildcard_counts(s: &Settings, seen: &Seen) -> build::Counts {
    part_counts(fetched_ids(s, seen, Matches::AndBelow), seen.joined_wildcard.as_ref(), seen, 0)
}

/// The downloads this plan makes, as its first step, and the ids it
/// downloads: the chosen lists not downloaded yet (or all of them, when
/// the owner asked to fetch again). The step says in one sentence what
/// will be blocked; its `curl` lines are under Advanced. Each may fail
/// without failing the plan (the build skips that list), and none is
/// undone: a download is only a cache, nothing reads it but the build,
/// and Keep or undo leaves it for the next plan.
fn fetch_step(new: &Settings, seen: &Seen, facts: &Facts) -> Option<(Step, Vec<String>)> {
    let mut commands: Vec<Command> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut sites: Vec<String> = Vec::new();
    for list in CATALOGUE.iter().filter(|l| new.chose(l) && (new.fetch_now || seen.fetched(l.id).is_none())) {
        commands.push(Command::program_with("curl", fetch_args(new, list.download, list.url)));
        ids.push(list.id.to_string());
        sites.push(list.host.to_string());
    }
    // Only from the address checked at the last look (SEC-15): a list
    // added just now is looked up first, so its fetch waits.
    let pinned = |l: &OwnList| own_site(facts, l).ok();
    for (list, pin) in
        new.own_lists.iter().filter(|l| new.fetch_now || seen.fetched(&l.id()).is_none()).filter_map(|l| Some((l, pinned(l)?)))
    {
        let download = list.download();
        let mut args = fetch_args(new, &download, list.url());
        args.splice(args.len() - 3..args.len() - 3, ["--resolve".to_string(), pin]);
        commands.push(Command::program_with("curl", args));
        ids.push(list.id());
        sites.push(list.host().to_string());
    }
    if commands.is_empty() {
        return None;
    }
    let mut step = Step::new(blocks_sentence(new, seen)).advanced().notice(format!(
        "The router downloads {} from {}; each site learns the router's internet address. A list that cannot be downloaded is skipped (the journal says why) and the rest are used; if none can be, nothing is changed.",
        if commands.len() == 1 { "the list" } else { "the lists" },
        sites.join(", ")
    ));
    for command in commands {
        step = step.run_or_skip(command);
    }
    Some((step, ids))
}

/// What one Apply will block, in one sentence: the chosen lists, about
/// how many names (before joining, from each list's last download or the
/// catalogue's typical count), and how dnsmasq takes them up.
fn blocks_sentence(new: &Settings, seen: &Seen) -> String {
    let mut lists: Vec<String> = new.chosen().map(|l| l.title.to_string()).collect();
    let own = new.own_lists.len();
    if own > 0 {
        lists.push(format!("{own} list{} of your own", if own == 1 { "" } else { "s" }));
    }
    let names: usize = new.chosen().map(|l| expected_names(l.id, seen)).sum::<usize>()
        + new.own_lists.iter().map(|l| expected_names(&l.id(), seen)).sum::<usize>();
    let about = if names > 0 { format!(", about {names} names before joining") } else { String::new() };
    let wide = if new.chosen().any(|l| l.matches == Matches::AndBelow) {
        " (names blocked with everything under them are read when the home network restarts, a step below)"
    } else {
        ""
    };
    format!(
        "Block the names on {}{about}: download the lists, join them without repeats into the hosts file the home network's dnsmasq reads, and dnsmasq takes them up by itself, nobody drops{wide}",
        lists.join(", ")
    )
}

/// The downloads of lists that are no longer chosen, removed, so wickd
/// does not read them again at every look (round-4 research RQ-H4: look
/// answers are kept whole). Low impact: nothing reads a list that is not
/// chosen.
fn forget_unchosen(old: &Settings, s: &Settings, seen: &Seen) -> Vec<Step> {
    let mut steps: Vec<Step> = CATALOGUE
        .iter()
        .filter(|l| !s.chose(l) && seen.fetched(l.id).is_some())
        .map(|l| Step::new(format!("Remove the download of {}, which is no longer chosen", l.title)).run(Command::remove_file(l.download)))
        .collect();
    for list in old.own_lists.iter().filter(|l| !s.own_lists.contains(l) && seen.fetched(&l.id()).is_some()) {
        steps.push(
            Step::new(format!("Remove the download of your list {}, which is no longer listed", list.url()))
                .run(Command::remove_file(&list.download())),
        );
    }
    steps
}

/// How many of today's dnsmasq lines to read.
fn query_lines(s: &Settings) -> u32 {
    u32::try_from(s.tuning.get(&QUERY_LINES)).unwrap_or(20_000)
}

/// Today's count, from dnsmasq's lines: or why it is not known. Counting
/// starts only once the drop-in with `log-queries` is in place.
fn turned_away(s: &Settings, answers: &Answers, wildcard: Option<&str>) -> Result<dnsmasq_log::TurnedAway, String> {
    let diary_on = wildcard.is_some_and(|t| t.lines().any(|l| l.trim() == dnsmasq_log::LOG_QUERIES));
    if !diary_on {
        return Err("counting starts once Apply has turned on dnsmasq's diary (the home network restarts once)".into());
    }
    let below = wildcard.map(dnsmasq_log::local_names).unwrap_or_default();
    match answers.get(&dnsmasq_log::today(query_lines(s))) {
        Some(Answer::Text(text)) => {
            Ok(dnsmasq_log::turned_away(text, &[HOSTS_FILE, HOSTS6_FILE], &below, if s.top_names { TOP_NAMES } else { 0 }))
        }
        Some(Answer::Failed(why)) => {
            Err(format!("dnsmasq's lines in the journal could not be read (journalctl needs the systemd-journal or adm group): {why}"))
        }
        _ => Err("dnsmasq's lines in the journal were not read".into()),
    }
}

/// The gatekeeper's presets and turned-away address lists that run now,
/// from its rules' comments ("preset smb-stays-home: ...", "the list
/// spamhaus-drop is turned away"). Read from the running rules only: this
/// job never reads the gatekeeper's settings (A23).
fn gatekeeper_shields(ruleset: &nft::Ruleset) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for comment in ruleset.rules_of("inet", GATEKEEPER_TABLE).filter_map(|r| r.comment.as_deref()) {
        let shield = if let Some(rest) = comment.strip_prefix("preset ") {
            rest.split(':').next().map(|id| format!("preset {id}"))
        } else {
            comment
                .strip_prefix("the list ")
                .and_then(|rest| rest.strip_suffix(" is turned away"))
                .map(|name| format!("address list {name}"))
        };
        if let Some(shield) = shield.filter(|s| !found.contains(s)) {
            found.push(shield);
        }
    }
    found
}

/// The bridges the exemption rules name: the home bridge, then every other
/// network wick made, each once. Empty when the home bridge is not known.
fn inside_bridges(facts: &Facts) -> Vec<String> {
    facts.home.bridge.as_deref().map(|home| networks::inside_bridges(home, &facts.others)).unwrap_or_default()
}

/// The networks on the inside bridges: the home profile's address, and
/// every address `ip -j addr` shows on an inside bridge (IPv6 link-local
/// left out: no server is named there).
fn inside_networks(facts: &Facts, answers: &Answers) -> Vec<Cidr> {
    let mut networks: Vec<Cidr> = facts.home.home.iter().cloned().collect();
    let bridges = inside_bridges(facts);
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    for interface in interfaces.iter().filter(|i| bridges.contains(&i.ifname)) {
        for address in &interface.addr_info {
            match address.local.parse::<std::net::IpAddr>() {
                Ok(std::net::IpAddr::V6(v6)) if (v6.segments()[0] & 0xffc0) == 0xfe80 => {}
                Ok(ip) => networks.push(Cidr { address: ip, prefix: address.prefixlen }),
                Err(_) => {}
            }
        }
    }
    networks
}

/// The exemption table's file: exempt devices' questions to the router
/// itself, sent on to the owner's server. Every value came through a
/// checked type ([`crate::net::Mac`], [`std::net::Ipv4Addr`], interface
/// names read from NetworkManager).
pub fn exempt_text(s: &Settings, inside: &[String], pause: Option<u64>) -> String {
    let mut body = String::new();
    let Some(server) = s.exempt_server else { return nft::table_text(&EXEMPT_TABLE, "Blocklist", &body) };
    let inside = crate::firewall::nft_strings(inside);
    let mut chain = NewChain::new("prerouting", "type nat hook prerouting priority dstnat; policy accept");
    let servers = [("ipv4", "ip", Some(server.to_string())), ("ipv6", "ip6", s.exempt_server_ipv6.map(|a| a.to_string()))];
    let servers: Vec<(&str, &str, &String)> = servers.iter().filter_map(|(f, n, a)| a.as_ref().map(|a| (*f, *n, a))).collect();
    if !s.exempt.is_empty() {
        let devices = crate::firewall::nft_list(s.exempt.iter().map(|m| m.to_string()).collect());
        for (family, nat, server) in &servers {
            for protocol in ["udp", "tcp"] {
                chain.rule(
                    &format!(
                        "iifname {inside} ether saddr {devices} meta nfproto {family} {protocol} dport 53 fib daddr type local dnat {nat} to {server}"
                    ),
                    &format!("exempt devices skip the blocklist: their name questions ({protocol}, {family}) to the router go to {server}"),
                );
            }
        }
    }
    // Every device, until the clock passes `until`: then the rules match
    // nothing and blocking is back, with nothing left to run.
    if let Some(until) = pause {
        for (family, nat, server) in &servers {
            for protocol in ["udp", "tcp"] {
                chain.rule(
                    &format!(
                        "iifname {inside} meta nfproto {family} {protocol} dport 53 fib daddr type local meta time < {until} dnat {nat} to {server}"
                    ),
                    &format!("{PAUSED_UNTIL}{until}: every device's name questions ({protocol}, {family}) go to {server}"),
                );
            }
        }
    }
    if !chain.is_empty() {
        body.push_str(&chain.text());
    }
    nft::table_text(&EXEMPT_TABLE, "Blocklist", &body)
}

/// The start of a pause rule's comment, before the end in seconds since 1970.
const PAUSED_UNTIL: &str = "the blocklist is paused until ";

/// The end of the pause the table's file holds, read from its rules'
/// comments (this job's own file: nothing else writes it).
fn paused_until_in(file: &str) -> Option<u64> {
    file.lines().find_map(|line| {
        let after = line.split(PAUSED_UNTIL).nth(1)?;
        after.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
    })
}

/// When the pause the plan wants ends, if one is wanted: a new one from the
/// router's clock, none after "Block again now", else the one running (an
/// unrelated change leaves it as it is, even when its end has passed: the
/// rule then matches nothing, and rewriting it would be a change).
fn pause_until(s: &Settings, seen: &Seen) -> Option<u64> {
    match s.pause {
        Some(Pause::For(minutes)) => seen.now.map(|now| now + u64::from(minutes) * 60),
        Some(Pause::Resume) => None,
        None => seen.paused_until,
    }
}

/// Why the exemption rules cannot be planned now, if they cannot: only
/// when a device is listed or the table is there.
fn exempt_problems(s: &Settings, seen: &Seen, facts: &Facts) -> Vec<Problem> {
    let pausing = matches!(s.pause, Some(Pause::For(_)));
    if pausing && seen.now.is_none() {
        return vec![Problem::about("pause", "The router's clock could not be read, so the end of the pause cannot be set.")];
    }
    let wanted = !s.exempt.is_empty() || pausing;
    let mut problems = if wanted || facts.exempt_table.loaded != Loaded::Absent {
        nft::plan_problems(&EXEMPT_TABLE, &facts.exempt_table)
    } else {
        Vec::new()
    };
    if wanted {
        if let Some(why) = &facts.others_unread {
            problems.push(Problem::about(
                "exempt",
                format!("{why} The exemption rules must name every home network's bridge, so they wait until it can."),
            ));
        }
        if facts.home.bridge.is_none() {
            problems.push(Problem::about(
                if pausing { "pause" } else { "exempt" },
                "The home network's bridge is not known, so the exemption rules cannot name it.",
            ));
        }
        // A server at home would get the question with the device's own
        // address on it and answer the device straight back, from its own
        // address; the device asked the router, so it drops that answer.
        // Rewriting the sender too (hairpin NAT) would hide every exempt
        // device behind the router at that server, so it is refused instead.
        let servers = [
            ("exempt_server", s.exempt_server.map(std::net::IpAddr::V4)),
            ("exempt_server_ipv6", s.exempt_server_ipv6.map(std::net::IpAddr::V6)),
        ];
        for (key, server) in servers.into_iter().filter_map(|(key, server)| server.map(|a| (key, a))) {
            if let Some(network) = facts.inside_networks.iter().find(|n| n.contains(server)) {
                problems.push(Problem::about(
                    key,
                    format!(
                        "{server} is on a home network ({}/{}): it would answer the device straight back from its own address, and the device drops an answer it did not ask that address for. Name a server outside the home, like 9.9.9.9.",
                        network.address, network.prefix
                    ),
                ));
            }
        }
        // The rule rewrites only where a question goes: from a home with
        // only private IPv6 (ULA), it reaches the server from an address
        // nobody routes back (RFC 4193 section 4.1), and the gatekeeper
        // drops it on the way out (round-5 NET-18).
        if let (Some(server), false) = (s.exempt_server_ipv6, facts.inside_networks.iter().any(|n| provider_ipv6(n.address))) {
            problems.push(Problem::about(
                "exempt_server_ipv6",
                format!(
                    "The home networks have no IPv6 address from your internet provider, only private ones (fd00::/8) or none: an exempt device's IPv6 questions would reach {server} from a private address it cannot answer, so they would go unanswered. Leave this empty (those questions then get the lists), or name it once the IPv6 page gives the home a prefix from your provider."
                ),
            ));
        }
    }
    problems
}

/// Is this an address from the internet (global unicast, 2000::/3), which
/// a server outside can answer?
fn provider_ipv6(address: std::net::IpAddr) -> bool {
    matches!(address, std::net::IpAddr::V6(v6) if (v6.segments()[0] & 0xe000) == 0x2000)
}

/// The steps that put the exemption table as the settings want it.
fn exempt_steps(s: &Settings, seen: &Seen, facts: &Facts) -> Vec<Step> {
    let inside = inside_bridges(facts);
    let pause = pause_until(s, seen);
    if let (Some(Pause::For(minutes)), Some(until), Some(server), false) = (s.pause, pause, s.exempt_server, inside.is_empty()) {
        let notice = format!(
            "Nobody drops. For {minutes} minutes every device on {} gets its names from {server} instead of the router, unblocked, and local names (printer.home.arpa) do not answer. Blocking comes back by itself at {} UTC, with nothing left to run; \"Block again now\" ends it sooner.",
            inside.join(", "),
            clock_words(until)
        );
        let text = exempt_text(s, &inside, Some(until));
        return nft::plan_load(&EXEMPT_TABLE, &facts.exempt_table, &text, "Pause the blocklist (table inet wick_blocklist)", &notice).steps;
    }
    // An unrelated change keeps a pause's rules as they are, ended or not.
    let kept_pause = if s.pause.is_none() { pause } else { None };
    if s.exempt.is_empty() && s.pause.is_none() && seen.paused_until.is_some() {
        return Vec::new();
    }
    match (s.exempt.is_empty(), inside.is_empty()) {
        (false, false) => {
            let mut notice = format!(
                "Nobody drops. From now on, {} listed device(s) on {} get their names from {} instead of the router, unblocked.",
                s.exempt.len(),
                inside.join(", "),
                s.exempt_server.map_or("the server you named".to_string(), |a| a.to_string())
            );
            // The router may name itself as the IPv6 name server (RDNSS,
            // DHCPv6): say what happens to those questions (round-4 NET-2).
            match s.exempt_server_ipv6 {
                Some(six) => notice.push_str(&format!(" Their questions over IPv6 go to {six}.")),
                None => notice.push_str(" Their questions over IPv6 still get the lists: no IPv6 server is named."),
            }
            nft::plan_load(
                &EXEMPT_TABLE,
                &facts.exempt_table,
                &exempt_text(s, &inside, kept_pause),
                "Load the blocklist's exemptions (table inet wick_blocklist)",
                &notice,
            )
            .steps
        }
        (false, true) => Vec::new(),
        (true, _) if facts.exempt_table.loaded == Loaded::Absent => Vec::new(),
        (true, _) => {
            nft::plan_unload(
                &EXEMPT_TABLE,
                &facts.exempt_table,
                if s.pause == Some(Pause::Resume) {
                    "Block again now: remove the pause (table inet wick_blocklist)"
                } else {
                    "Remove the blocklist's exemptions (table inet wick_blocklist)"
                },
                "Nobody drops. Every device gets the blocklist again.",
            )
            .steps
        }
    }
}

/// A time of day from seconds since 1970, in UTC: `13:35`.
fn clock_words(seconds: u64) -> String {
    let day = seconds % 86_400;
    format!("{:02}:{:02}", day / 3600, day % 3600 / 60)
}

/// Is a chosen list still to be downloaded? Then this plan only fetches.
fn waiting(s: &Settings, seen: &Seen) -> bool {
    CATALOGUE.iter().any(|l| s.chose(l) && seen.fetched(l.id).is_none()) || s.own_lists.iter().any(|l| seen.fetched(&l.id()).is_none())
}

/// Tailscale's address space (RFC 6598 shared space, which Tailscale uses
/// for its tailnet addresses).
const TAILNET: Cidr = Cidr { address: std::net::IpAddr::V4(std::net::Ipv4Addr::new(100, 64, 0, 0)), prefix: 10 };

/// The router's own tailnet address: an IPv4 address in 100.64.0.0/10 on
/// `tailscale0`.
fn tailnet_address(interfaces: &[ip::Interface]) -> Option<std::net::Ipv4Addr> {
    interfaces
        .iter()
        .filter(|i| i.ifname == dnsmasq::TAILSCALE_INTERFACE)
        .flat_map(|i| &i.addr_info)
        .filter(|a| a.family == "inet")
        .filter_map(|a| a.local.parse::<std::net::Ipv4Addr>().ok())
        .find(|a| TAILNET.contains(std::net::IpAddr::V4(*a)))
}

/// Why the name server cannot answer on Tailscale now, if it cannot.
fn tailscale_problems(new: &Settings, seen: &Seen, facts: &Facts) -> Vec<Problem> {
    if !new.answer_on_tailscale || seen.on_tailscale == Some(true) {
        return Vec::new();
    }
    let problem = |says: String| Problem::about("answer_on_tailscale", says);
    let mut problems = Vec::new();
    if facts.home.answered_by_pool() {
        problems.push(problem("The address pool's own dnsmasq answers the home network's names, and only NetworkManager's reads the shared folder this uses. Hand the pool back to NetworkManager first.".into()));
    }
    if seen.on_tailscale.is_none() {
        problems.push(problem(format!("{} could not be read, so whether it is there is not known.", dnsmasq::TAILSCALE_DROP_IN)));
    }
    if let Some(why) = &facts.others_unread {
        problems.push(problem(format!(
            "The other networks could not be read ({why}), so whether another dnsmasq would read the same line is not known."
        )));
    }
    if !facts.others.is_empty() {
        problems.push(problem(format!(
            "Every network NetworkManager shares reads the same folder: {}'s dnsmasq would try to answer on Tailscale too and stop. Only while the home network is the only one.",
            networks::networks_words(&facts.others)
        )));
    }
    if seen.tailscale_address.is_none() {
        problems.push(problem(
            "Tailscale has no tailnet address (100.64.0.0/10) on the router now: log the router in to Tailscale first (Tunnel page)."
                .into(),
        ));
    }
    problems
}

/// Write or remove the Tailscale drop-in and restart the home network so
/// its dnsmasq reads it; `None` when it is already as wanted.
fn tailscale_step(new: &Settings, seen: &Seen, facts: &Facts) -> Option<Step> {
    let now = seen.on_tailscale?;
    if now == new.answer_on_tailscale {
        return None;
    }
    let restarts = networks::restart_every_network(&facts.home, &facts.others);
    let address = seen.tailscale_address.map_or("its Tailscale address".to_string(), |a| a.to_string());
    let (says, notice) = if new.answer_on_tailscale {
        (
            format!("Answer names on Tailscale too ({address}, tailscale0), and restart the home network ({}) so dnsmasq reads it", facts.home.profile),
            format!("Every device at home drops for a few seconds while its dnsmasq restarts. Then the router answers names at {address} for devices on your tailnet only, never on the uplink. Your step: in the Tailscale admin console (DNS), add {address} as a name server and turn on Override local DNS."),
        )
    } else {
        (
            format!("Stop answering names on Tailscale, and restart the home network ({})", facts.home.profile),
            "Every device at home drops for a few seconds. Tailnet devices that use the router for names stop getting answers: remove its address in the Tailscale admin console (DNS) too.".to_string(),
        )
    };
    let mut step = Step::new(says);
    if new.answer_on_tailscale {
        step = step
            .run(Command::write_file(dnsmasq::TAILSCALE_DROP_IN, dnsmasq::tailscale_drop_in()))
            .undo(Command::remove_file(dnsmasq::TAILSCALE_DROP_IN));
    } else {
        step = step
            .run(Command::remove_file(dnsmasq::TAILSCALE_DROP_IN))
            .undo(Command::write_file(dnsmasq::TAILSCALE_DROP_IN, dnsmasq::tailscale_drop_in()));
    }
    for command in &restarts {
        step = step.run(command.clone());
    }
    for command in restarts {
        step = step.undo(command);
    }
    Some(step.notice(notice))
}

/// The step that writes (or removes) the wildcard drop-in and restarts the
/// home network, and every other shared network (each one's dnsmasq reads
/// the drop-in, and only when it starts), so dnsmasq reads it; with
/// `folders`, it also turns on wick's shared folders, so each network
/// restarts once.
fn wildcard_step(counts: build::Counts, wanted: bool, recipe: &str, counting: bool, facts: &Facts, folders: bool) -> Step {
    let home: &SharedHome = &facts.home;
    let networks = networks::networks_words(&facts.others);
    let names = counts.unique;
    let says = match (names == 0, counting) {
        (true, false) => format!("Stop blocking names with everything under them, and restart {networks} ({})", home.profile),
        (true, true) => format!("Keep dnsmasq's diary of every question for counting, and restart {networks} ({})", home.profile),
        (false, _) => {
            format!(
                "Block up to {names} names and everything under them, and restart {networks} ({}) so dnsmasq reads them ({})",
                home.profile,
                counts.words()
            )
        }
    };
    let mut step = Step::new(says);
    if folders {
        for command in dnsmasq::folder_commands() {
            step = step.run(command);
        }
    }
    step = if wanted {
        step.run(Command::write_file(RECIPE_FILE, recipe)).run(build_command(Mode::Wildcard.word())).undo(build_command("restore-wildcard"))
    } else {
        step.run(Command::remove_file(WILDCARD_FILE))
    };
    let restarts = networks::restart_every_network(home, &facts.others);
    for command in &restarts {
        step = step.run(command.clone());
    }
    for command in restarts {
        step = step.undo(command);
    }
    let mut notice = format!("Every device on {networks} drops for a few seconds while its dnsmasq restarts to read the wildcard names, and Wi-Fi devices too, because the access point is restarted to rejoin its bridge.");
    if counting {
        notice.push_str(
            " While counting is on, dnsmasq writes every name question, and which device asked it, into the router's system journal.",
        );
    }
    step.notice(notice)
}

#[cfg(test)]
mod tests {
    use super::super::build::tests::Memory;
    use super::super::build::Files;
    use super::super::concept as this_job;
    use super::*;

    /// UI-42: the plan's "Done by" line names the program that does the
    /// work on a shared and on a routed home network alike: the home
    /// network's dnsmasq, never NetworkManager's alone.
    #[test]
    fn the_way_is_named_for_whichever_dnsmasq_answers_the_home() {
        assert!(!WAY.title.contains("NetworkManager"), "{}", WAY.title);
        assert!(WAY.title.starts_with("the home network's dnsmasq"), "{}", WAY.title);
    }
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::test_board::{adopted, Board};

    use wick_core::{Impact, Proposal};

    #[test]
    fn an_unreadable_blocklist_file_is_not_known_never_off_and_nothing_is_planned() {
        let recorded = Board::recorded();
        let board = |way: &WayAbout, look: &Look| {
            if summary_asks(look).is_some() {
                return Answer::Text("built exact unreadable Permission denied\nbuilt exact6 none\nbuilt wildcard none\nkept 0\n".into());
            }
            recorded.look(way, look)
        };
        let mut concept = this_job();
        concept.probe(&|_| true);
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        let page = concept.page().labels().join("\n");
        assert!(page.contains("not known: the blocklist's files could not be read") && !page.contains("off: no list is in use"), "{page}");
        let proposal = concept.propose(&[("block".to_string(), "ads.example.com".to_string())]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("what is blocked now is not known")), "{:?}", proposal.problems());
    }

    /// What a board wick was never installed on answers (the owner's
    /// board, observe mode): no wickd, no downloads folder, no files
    /// dnsmasq would read. `blocked_file` instead answers the hosts file
    /// with this.
    fn never_installed(hosts_file: Option<Answer>) -> impl Fn(&WayAbout, &Look) -> Answer {
        let recorded = Board::recorded();
        move |way: &WayAbout, look: &Look| {
            if summary_asks(look).is_some() {
                return Answer::Failed(format!("Could not start {}: No such file or directory (os error 2).", wickd::PATH));
            }
            if *look == stat::modified(build::DOWNLOADS) {
                return Answer::Failed(format!(
                    "`stat --format=%Y {0}` failed (exit 1): stat: cannot statx '{0}': No such file or directory",
                    build::DOWNLOADS
                ));
            }
            match look {
                Look::File { path } if path == HOSTS_FILE => hosts_file.clone().unwrap_or(Answer::NoSuchFile),
                Look::File { path } if path == HOSTS6_FILE || path == WILDCARD_FILE || path == RECIPE_FILE => Answer::NoSuchFile,
                _ => recorded.look(way, look),
            }
        }
    }

    /// The owner's bug (S19): on a fresh machine nothing is blocked yet and
    /// choosing StevenBlack plans its fetch.
    #[test]
    fn a_machine_wick_was_never_installed_on_blocks_nothing_and_plans_a_list() {
        let board = never_installed(None);
        let mut concept = this_job();
        concept.probe(&|_| true);
        concept.adopt(&mut { &board });
        concept.look(&mut { &board });
        let page = concept.page().labels().join("\n");
        assert!(
            page.contains("off: no list is in use")
                && !page.contains("the blocklist's files could not be read")
                && !page.contains("could not read"),
            "{page}"
        );
        let proposal = propose(&concept, &[("list_stevenblack", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let fetch = &proposal.plan().steps[0].commands[0];
        assert!(
            fetch.shown().starts_with("curl ") && fetch.shown().contains("/var/lib/wick-blocklist/stevenblack.download"),
            "{}",
            fetch.shown()
        );
    }

    /// Without wickd, a file that is there but cannot be read is still not
    /// known: no plan.
    #[test]
    fn without_wickd_a_file_there_but_unreadable_still_plans_nothing() {
        for answer in [
            Answer::Failed("Could not read /etc/wick/dnsmasq/hosts.d/blocklist: Permission denied.".into()),
            Answer::Text("0.0.0.0 ads.example.com\n".into()),
        ] {
            let board = never_installed(Some(answer));
            let mut concept = this_job();
            concept.probe(&|_| true);
            concept.adopt(&mut { &board });
            concept.look(&mut { &board });
            let page = concept.page().labels().join("\n");
            assert!(page.contains("not known: the blocklist's files could not be read"), "{page}");
            let proposal = propose(&concept, &[("list_stevenblack", "on")]);
            assert!(proposal.problems().iter().any(|p| p.says.contains("what is blocked now is not known")), "{:?}", proposal.problems());
        }
    }

    /// Only wickd's missing program counts; any other failure of the
    /// summary is never read as "nothing there".
    #[test]
    fn only_a_missing_wickd_and_a_missing_folder_read_as_fresh() {
        let missing = Answer::Failed(format!("Could not start {}: No such file or directory (os error 2).", wickd::PATH));
        assert!(wickd_not_there(Some(&missing)));
        assert!(!wickd_not_there(Some(&Answer::Failed(format!("Could not start {}: Permission denied (os error 13).", wickd::PATH)))));
        assert!(!wickd_not_there(Some(&Answer::Failed(
            "`/usr/local/bin/wickd blocklist-summary` failed (exit 1): No such file or directory".into()
        ))));
        assert!(!wickd_not_there(None));
        assert!(!stat_says_missing(Some(&Answer::Failed("`stat` failed (exit 1): stat: cannot statx 'x': Permission denied".into()))));
        assert!(!stat_says_missing(Some(&Answer::Text("1764547200\n".into()))));
    }

    /// A small list in StevenBlack's shape (synthetic: the board has not
    /// fetched one). It holds a name the router needs.
    const STEVENBLACK: &str = "# Title: StevenBlack/hosts\n127.0.0.1 localhost\n0.0.0.0 ads.example.com\n0.0.0.0 tracker.example.net\n0.0.0.0 ntp.ubuntu.com\n0.0.0.0 cdn.ads.example.org\n";

    const SB: &str = "/var/lib/wick-blocklist/stevenblack.download";
    const OISD_DL: &str = "/var/lib/wick-blocklist/oisd-small.download";

    /// Wick's folders on, and these files on the board (synthetic).
    fn files(list: &[(&str, &str)]) -> Memory {
        let files = Memory::with(list);
        files.0.borrow_mut().insert(dnsmasq::DROP_IN.to_string(), dnsmasq::drop_in());
        files
    }

    /// StevenBlack downloaded, wick's folders on.
    fn downloaded() -> Memory {
        files(&[(SB, STEVENBLACK)])
    }

    /// The board as recorded, with these files on it: the summary look is
    /// what `wickd blocklist-summary` would say of them.
    fn board(files: &Memory) -> Concept {
        board_over(files, &Board::recorded())
    }

    /// The job on `base`, with these files on it: the summary look is what
    /// `wickd blocklist-summary` would say of them as they are now.
    fn board_over(files: &Memory, base: &Board) -> Concept {
        let mut concept = this_job();
        concept.probe(&|thing| base.has(thing));
        concept.adopt(&mut |way, look| over(files, base, way, look));
        board_over_into(&mut concept, files, base);
        concept
    }

    /// The answer of [`board_over`]: the files first, then `base`.
    fn over(files: &Memory, base: &Board, way: &WayAbout, look: &Look) -> Answer {
        match look {
            _ if summary_asks(look).is_some() => Answer::Text(build::summary(files, &summary_asks(look).unwrap_or_default())),
            Look::File { path } => files.get(path).map_or_else(|| base.look(way, look), Answer::Text),
            _ => base.look(way, look),
        }
    }

    /// Run a plan on the files, the way the root helper would: files written
    /// and removed, and `wickd blocklist-build` run on them.
    fn apply(proposal: &Proposal, files: &Memory) {
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            let done = match command {
                Command::WriteFile { path, content, .. } => files.write(path, content),
                Command::RemoveFile { path } => files.remove(path),
                Command::Run { program, args, .. } if program == wickd::PATH => match args.get(1).map(String::as_str) {
                    Some("exact" | build::EXACT_FEWER) => build::build(Mode::Exact, files).map(|_| ()),
                    Some("wildcard") => build::build(Mode::Wildcard, files).map(|_| ()),
                    _ => Ok(()),
                },
                Command::Run { .. } => Ok(()),
            };
            assert!(done.is_ok(), "{}: {done:?}", command.shown());
        }
    }

    /// The board after a plan of these choices ran on these files.
    fn used(files: &Memory, typed: &[(&str, &str)]) -> Concept {
        let proposal = propose(&board(files), typed);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        apply(&proposal, files);
        board(files)
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    #[test]
    fn nothing_is_on_by_default() {
        let concept = adopted(this_job());
        assert!(concept.settings().contains("\"lists\": []"));
        assert!(concept.page().labels().join("\n").contains("off: no list is in use"));
        assert!(propose(&concept, &[]).plan().is_empty());
    }

    #[test]
    fn choosing_a_list_fetches_and_builds_it_in_one_plan_at_low_impact() {
        let proposal = propose(&adopted(this_job()), &[("list_stevenblack", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert!(step.says.starts_with("Block the names on StevenBlack unified hosts"), "{}", step.says);
        assert_eq!(
            step.commands[0].shown(),
            "curl --disable --proto =https --tlsv1.2 --fail --silent --show-error --create-dirs --max-filesize 4194304 --max-time 15 --output /var/lib/wick-blocklist/stevenblack.download https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts"
        );
        assert!(step.may_fail(0) && step.is_advanced(), "a failed download is skipped; the curl lines are under Advanced");
        assert!(step.undo.is_empty(), "a download is a cache: Keep or undo leaves it");
        assert_eq!(step.impact(), Impact::Low, "the fetch itself");
        let shown: Vec<String> = proposal.plan().steps.iter().flat_map(|s| &s.commands).map(Command::shown).collect();
        assert!(shown.iter().any(|c| c.ends_with("blocklist-build exact")), "the build runs in the same plan: {shown:?}");
        let small = propose(&adopted(this_job()), &[("list_oisd_small", "on")]);
        assert!(small.is_ready(), "{:?}", small.problems());
    }

    /// Round-4 F-31: a list of your own is fetched from its address, then
    /// used like the others (its names blocked exactly, its own site never),
    /// and its download goes when it is taken off.
    #[test]
    fn a_list_of_your_own_is_fetched_by_its_address_then_used_and_forgotten() {
        const ADDRESS: &str = "https://lists.example.org/ads.txt";
        const SITE: &[(&str, &str)] = &[("lists.example.org", "192.0.2.10")];
        let files = files(&[]);
        let mut concept = resolving(&files, SITE);
        let added = propose(&concept, &[("own_lists", ADDRESS)]);
        assert_eq!(added.impact(), Impact::High, "the router fetches from a site someone named: the owner's word");
        assert!(concept.load(added.settings()).is_ok(), "{:?}", added.problems());
        board_over_into(&mut concept, &files, &resolver(SITE));
        let fetch = propose(&concept, &[]);
        assert!(fetch.is_ready(), "{:?}", fetch.problems());
        let id = OwnList::parse(ADDRESS).map(|l| l.id()).unwrap_or_default();
        let download = format!("/var/lib/wick-blocklist/{id}.download");
        let curl = fetch.plan().steps[0].commands[0].shown();
        assert!(curl.starts_with("curl --disable --proto =https") && curl.ends_with(&format!("--output {download} {ADDRESS}")), "{curl}");
        files.0.borrow_mut().insert(download.clone(), "# mine\n0.0.0.0 ads.mine.example\nplain.mine.example\nlists.example.org\n".into());
        board_over_into(&mut concept, &files, &Board::recorded());
        assert!(concept.page().labels().join("\n").contains("3 names, 0 lines refused"), "the page shows your list's download");
        let use_it = propose(&concept, &[]);
        assert!(use_it.is_ready(), "{:?}", use_it.problems());
        apply(&use_it, &files);
        let four = files.get(HOSTS_FILE).unwrap_or_default();
        assert!(four.contains("0.0.0.0 ads.mine.example plain.mine.example\n"), "{four}");
        assert!(!four.contains("lists.example.org"), "its own site stays reachable, so it can be fetched again");
        let off = propose(&concept, &[("own_lists", "")]);
        let shown: Vec<String> = off.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        assert!(shown.contains(&format!("remove {download}")), "{shown:?}");
    }

    /// The recorded board, whose resolver answers each name with these
    /// addresses (synthetic).
    fn resolving(files: &Memory, answers: &[(&str, &str)]) -> Concept {
        board_over(files, &resolver(answers))
    }

    fn resolver(answers: &[(&str, &str)]) -> Board {
        answers.iter().fold(Board::recorded(), |board, (name, address)| {
            board.answer(
                crate::programs::resolvectl::query(name),
                format!("{name}: {address}                      -- link: wlx020000000a90\n"),
            )
        })
    }

    /// Round-5 SEC-15: a list of your own is fetched only from the public
    /// address its name had when the router looked, pinned with curl's
    /// `--resolve`, never from the router or a device at home.
    #[test]
    fn a_list_of_your_own_is_fetched_only_from_an_address_on_the_internet() {
        const ANSWERS: &[(&str, &str)] = &[
            ("lists.example.org", "192.0.2.10"),
            ("127.0.0.1.nip.io", "127.0.0.1"),
            ("192-168-1-1.sslip.io", "192.168.1.1"),
            ("home.example.net", "10.77.0.20"),
            ("wan.example.net", "192.168.10.212"),
            ("ula.example.net", "fd4a:7f13:c290::5"),
        ];
        let files = files(&[]);
        let first = propose(&resolving(&files, ANSWERS), &[("own_lists", "https://lists.example.org/ads.txt")]);
        assert!(first.is_ready() && first.plan().is_empty(), "the name is looked up before anything is fetched: {:?}", first.plan());
        let mut concept = resolving(&files, ANSWERS);
        assert!(concept.load(first.settings()).is_ok());
        board_over_into(&mut concept, &files, &resolver(ANSWERS));
        let fetch = propose(&concept, &[]);
        assert!(fetch.is_ready(), "{:?}", fetch.problems());
        let curl = fetch.plan().steps[0].commands[0].shown();
        assert!(curl.contains("--resolve lists.example.org:443:192.0.2.10 "), "{curl}");
        for (name, _) in &ANSWERS[1..] {
            let address = format!("https://{name}/x");
            let mut concept = resolving(&files, ANSWERS);
            let saved = propose(&concept, &[("own_lists", &address)]);
            assert!(concept.load(saved.settings()).is_ok(), "{:?}", saved.problems());
            board_over_into(&mut concept, &files, &resolver(ANSWERS));
            let refused = propose(&concept, &[]);
            let at_field = refused.problems().iter().any(|p| p.setting.as_deref() == Some("own_lists") && p.says.contains(name));
            assert!(at_field && !refused.is_ready(), "{name}: {:?}", refused.problems());
        }
    }

    /// Round-6, SEC-15's rest: a name that points at the uplink's own
    /// network (where the modem is) is refused as that, and a name with no
    /// answer is said on the page and not fetched.
    #[test]
    fn a_list_on_the_uplinks_network_is_refused_and_a_name_with_no_answer_is_said() {
        const ANSWERS: &[(&str, &str)] = &[("modem.example.net", "192.168.10.1")];
        let files = files(&[]);
        let looked = |address: &str| {
            let mut concept = resolving(&files, ANSWERS);
            let saved = propose(&concept, &[("own_lists", address)]);
            assert!(concept.load(saved.settings()).is_ok(), "{:?}", saved.problems());
            board_over_into(&mut concept, &files, &resolver(ANSWERS));
            concept
        };
        let modem = propose(&looked("https://modem.example.net/x"), &[]);
        let says: Vec<&str> = modem.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().any(|s| s.contains("192.168.10.1 (on a network the router is on, 192.168.10.")), "{says:?}");
        let silent = looked("https://silent.example.org/x");
        assert!(silent.page().labels().join("\n").contains("silent.example.org has no address the router could find"));
        let shown: Vec<String> = propose(&silent, &[]).plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        assert!(!shown.iter().any(|c| c.starts_with("curl ")), "{shown:?}");
    }

    #[test]
    fn only_an_https_address_of_a_name_on_the_internet_is_a_list_of_your_own() {
        for bad in [
            "http://lists.example.org/ads.txt",
            "https://192.0.2.10/ads.txt",
            "https://lists.example.org:8443/ads.txt",
            "https://user@lists.example.org/ads.txt",
            "https://nas.home.arpa/ads.txt",
            "https://printer.local/ads.txt",
            "https://Lists.Example.org/ads.txt",
            "https://lists.example.org/a b.txt",
            "-https://lists.example.org/ads.txt",
            "file:///etc/shadow",
        ] {
            let proposal = propose(&adopted(this_job()), &[("own_lists", bad)]);
            assert!(proposal.problems().iter().any(|p| p.setting.as_deref() == Some("own_lists")), "{bad}: {:?}", proposal.problems());
        }
        let long = format!("https://lists.example.org/{}", "a".repeat(300));
        assert!(OwnList::parse(&long).is_err());
        assert!(OwnList::parse("https://cdn.example.net/lists/ads.txt?v=2").is_ok());
    }

    /// Round-4 S-1: no list text in wickd's memory, in a look or in a plan.
    #[test]
    fn no_list_text_is_in_a_look_or_a_plan() {
        let big: String = (0..100_000).map(|i| format!("0.0.0.0 n{i}.example.com\n")).collect();
        let files = files(&[(SB, &big)]);
        let board = Board::recorded();
        let answer = |way: &WayAbout, look: &Look| match look {
            _ if summary_asks(look).is_some() => Answer::Text(build::summary(&files, &[])),
            Look::File { path } => files.get(path).map_or_else(|| board.look(way, look), Answer::Text),
            _ => board.look(way, look),
        };
        let mut concept = this_job();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer });
        let kept = concept.look(&mut { answer });
        let held: usize = kept.iter().map(|(_, a)| if let Answer::Text(t) = a { t.len() } else { 0 }).sum();
        assert!(kept.iter().all(|(_, a)| !matches!(a, Answer::Text(t) if t.contains("n99999.example.com"))), "a look holds a list");
        assert!(held < big.len() / 10, "the look holds {held} bytes for a {} byte list", big.len());
        let plan = propose(&concept, &[("list_stevenblack", "on")]);
        assert!(plan.is_ready(), "{:?}", plan.problems());
        let shown: String = plan.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        assert!(!shown.contains("n99999.example.com") && shown.len() < 4096, "the plan holds no list: {} bytes", shown.len());
        assert!(concept.page().labels().join("\n").contains("100000 names"), "the page still says what the list holds");
    }

    #[test]
    fn a_downloaded_list_is_written_without_the_routers_needs_and_the_allowed_names() {
        let files = downloaded();
        let proposal = propose(&board(&files), &[("list_stevenblack", "on"), ("allow", "ads.example.org"), ("block", "mine.example.com")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.plan().steps.len(), 1, "the folders are on already");
        let commands: Vec<String> = proposal.plan().steps[0].commands.iter().map(Command::shown).collect();
        assert!(commands[0].starts_with(&format!("write {RECIPE_FILE}")), "{}", commands[0]);
        assert_eq!(commands[1], "/usr/local/bin/wickd blocklist-build exact", "the build reads the lists, never wickd");
        assert!(!commands[0].contains("tracker.example.net"), "no list text in the plan: {}", commands[0]);
        apply(&proposal, &files);
        let four = files.get(HOSTS_FILE).unwrap_or_default();
        let six = files.get(HOSTS6_FILE).unwrap_or_default();
        assert!(four.contains("\n0.0.0.0 ads.example.com mine.example.com tracker.example.net\n"), "{four}");
        assert!(six.contains("\n:: ads.example.com mine.example.com tracker.example.net\n"), "{six}");
        assert!(
            !four.contains("ntp.ubuntu.com") && !four.contains("cdn.ads.example.org"),
            "needs and allowed names (with what is under them) never appear"
        );
        assert_eq!(proposal.impact(), Impact::High, "your own names are advanced: an agent's change waits for the owner (SEC-1)");
        let lists_only = propose(&board(&downloaded()), &[("list_stevenblack", "on")]);
        assert_eq!(lists_only.impact(), Impact::Low, "dnsmasq re-reads the file; nobody drops");
    }

    /// Round-4 SEC-1: an agent may refresh the lists by itself, but a name
    /// blocked for everyone, a name let through, or the exact names removed
    /// waits for the owner.
    #[test]
    fn blocking_or_allowing_a_name_is_high_impact_and_a_refresh_stays_low() {
        let files = downloaded();
        let concept = used(&files, &[("list_stevenblack", "on")]);
        for typed in [
            &[("list_stevenblack", "on"), ("block", "accounts.example.com")][..],
            &[("list_stevenblack", "on"), ("allow", "tracker.example.net")][..],
        ] {
            let proposal = propose(&concept, typed);
            assert!(proposal.is_ready(), "{:?}", proposal.problems());
            assert_eq!(proposal.impact(), Impact::High, "{typed:?}");
        }
        let refresh = propose(&concept, &[("list_stevenblack", "on"), ("use_downloaded", "on")]);
        assert_eq!(refresh.impact(), Impact::Low, "a schedule's same-shape refresh");
        let own_files = files_with_own_name();
        let mut own = board(&own_files);
        let blocked = propose(&own, &[("block", "ads.example.com")]);
        assert!(own.load(blocked.settings()).is_ok());
        let removed = propose(&own, &[("block", "")]);
        assert!(removed.plan().steps.iter().any(|s| s.says.starts_with("Stop blocking")), "{:?}", removed.plan());
        assert_eq!(removed.impact(), Impact::High, "removing the exact names waits for the owner");
    }

    /// The board after the owner blocked one name of their own.
    fn files_with_own_name() -> Memory {
        let files = files(&[]);
        let _ = used(&files, &[("block", "ads.example.com")]);
        files
    }

    /// A small list in OISD's wildcard shape (synthetic): each name stands
    /// for itself and everything under it. `ubuntu.com` would cover the
    /// router's time and update servers.
    const OISD: &str = "# Title: oisd small\ntracker.example\nads.example.org\nubuntu.com\ncdn.allowed.example\nallowed.example\n";

    /// The board with OISD downloaded.
    fn wildcard() -> Memory {
        files(&[(OISD_DL, OISD)])
    }

    const PHISHING_DL: &str = "/var/lib/wick-blocklist/phishing-army.download";
    const HAGEZI_LIGHT_DL: &str = "/var/lib/wick-blocklist/hagezi-light.download";

    /// Owner, 12-02 ("every bucket joins"): two lists holding the same
    /// name are joined, so the name is counted once, written once, and the
    /// plan and the page say how many were shared.
    #[test]
    fn two_lists_sharing_names_are_counted_and_written_once() {
        let files = files(&[
            (SB, "0.0.0.0 ads.shared.example\n0.0.0.0 only.steven.example\n0.0.0.0 track.shared.example\n"),
            (PHISHING_DL, "ads.shared.example\ntrack.shared.example\nonly.phish.example\n"),
        ]);
        let both = [("list_stevenblack", "on"), ("list_phishing_army", "on")];
        let proposal = propose(&board(&files), &both);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let says: Vec<&str> = proposal.plan().steps.iter().map(|s| s.says.as_str()).collect();
        let exact = says.iter().find(|s| s.starts_with("Answer up to")).copied().unwrap_or_default();
        assert!(
            exact.starts_with("Answer up to 4 blocked names")
                && exact.contains("6 names from the lists, 2 on more than one list (kept once)"),
            "{says:?}"
        );
        apply(&proposal, &files);
        let four = files.get(HOSTS_FILE).unwrap_or_default();
        assert_eq!(four.matches("ads.shared.example").count(), 1, "{four}");
        assert!(four.ends_with("\n0.0.0.0 ads.shared.example only.phish.example only.steven.example track.shared.example\n"), "{four}");
        let page = board(&files).page().labels().join("\n");
        assert!(
            page.contains("Exact lists joined")
                && page.contains("6 names from the lists, 2 on more than one list (kept once), 0 covered by a wildcard parent, 4 unique"),
            "{page}"
        );
    }

    /// A name a wildcard list already covers with its parent is left out:
    /// dnsmasq's `local=/parent/` answers for it (OISD's and Hagezi's
    /// wildcard meaning, [`Matches::AndBelow`]).
    #[test]
    fn a_wildcard_parent_drops_the_names_under_it() {
        let files = files(&[
            (OISD_DL, "ads.example.org\nx.ads.example.org\n"),
            (HAGEZI_LIGHT_DL, "y.x.ads.example.org\nads.example.org\nother.example.net\n"),
        ]);
        let proposal = propose(&board(&files), &[("list_oisd_small", "on"), ("list_hagezi_light", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0].says;
        assert!(
            step.starts_with("Block up to 2 names")
                && step.contains("5 names from the lists, 1 on more than one list (kept once), 2 covered by a wildcard parent, 2 unique"),
            "{step}"
        );
        apply(&proposal, &files);
        let drop_in = files.get(WILDCARD_FILE).unwrap_or_default();
        assert!(drop_in.ends_with("\nlocal=/ads.example.org/other.example.net/\n"), "{drop_in}");
    }

    /// Most blocked names is held against the unique names, not the
    /// lists' sum: two lists of 600 names sharing 500 come to 700.
    #[test]
    fn the_cap_applies_to_the_unique_names() {
        let list = |from: usize| -> String { (from..from + 600).map(|i| format!("n{i}.example.com\n")).collect() };
        let files = files(&[(SB, &list(0)), (PHISHING_DL, &list(100))]);
        let both = [("list_stevenblack", "on"), ("list_phishing_army", "on")];
        let fits = propose(&board(&files), &[both[0], both[1], ("most_blocked_names", "1000")]);
        assert!(fits.is_ready(), "1,200 from the lists but 700 unique fit 1,000: {:?}", fits.problems());
        apply(&fits, &files);
        assert_eq!(build::parse_summary(&build::summary(&files, &[])).exact.names(), 700);
        let more: String = (0..700).map(|i| format!("m{i}.example.com\n")).collect();
        files.0.borrow_mut().insert(HAGEZI_LIGHT_DL.into(), more);
        let refused = propose(&board(&files), &[both[0], both[1], ("list_hagezi_light", "on"), ("most_blocked_names", "1000")]);
        assert!(
            refused.problems().iter().any(|p| p.says.contains("come to up to 1400 unique names")
                && p.says.contains("exact: 1200 names from the lists, 500 on more than one list")),
            "{:?}",
            refused.problems()
        );
    }

    #[test]
    fn a_wildcard_list_blocks_each_name_and_everything_under_it_and_restarts_the_home_network() {
        let files = wildcard();
        let proposal = propose(&board(&files), &[("list_oisd_small", "on"), ("allow", "cdn.allowed.example")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let commands: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert!(commands[0].starts_with(&format!("write {RECIPE_FILE}")), "{}", commands[0]);
        assert_eq!(commands[1], "/usr/local/bin/wickd blocklist-build wildcard");
        assert_eq!(commands[2], "nmcli connection up wick-lan", "dnsmasq reads a drop-in only when it starts");
        assert_eq!(step.undo[0].shown(), "/usr/local/bin/wickd blocklist-build restore-wildcard");
        assert_eq!(proposal.impact(), Impact::High, "every device drops for a few seconds");
        assert!(proposal.plan().steps.iter().all(|s| s.commands.iter().all(|c| !c.shown().contains(HOSTS_FILE))), "no exact names chosen");
        apply(&proposal, &files);
        let drop_in = files.get(WILDCARD_FILE).unwrap_or_default();
        assert!(drop_in.contains("\nlocal=/ads.example.org/tracker.example/\n"), "{drop_in}");
        assert!(!drop_in.contains("ubuntu.com"), "it would cover the router's time and update servers");
        assert!(!drop_in.contains("allowed.example/"), "the allowed name wins over a name above it, and one below it");
        assert!(board(&wildcard()).page().labels().join("\n").contains("ubuntu.com"), "the page says which listed names the router keeps");
    }

    /// NW3-11: the guest network's dnsmasq reads the wildcard drop-in
    /// too, so a change restarts it as well.
    #[test]
    fn a_wildcard_change_restarts_the_guest_network_too() {
        let files = Memory::with(&[(OISD_DL, OISD)]);
        files.0.borrow_mut().insert(dnsmasq::DROP_IN.to_string(), dnsmasq::drop_in());
        let concept = board_over(&files, &Board::recorded().with_guest_network());
        let proposal = propose(&concept, &[("list_oisd_small", "on")]);
        let step = &proposal.plan().steps[0];
        let restarts: Vec<String> = step.commands[2..].iter().map(Command::shown).collect();
        assert_eq!(
            restarts,
            ["nmcli connection up wick-lan", "nmcli connection up wick-net-guest", "systemctl restart hostapd@wlp3s0.service"]
        );
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("the home network and br-guest")), "{:?}", step.notice);
    }

    #[test]
    fn wildcard_names_already_in_place_restart_nothing() {
        let files = wildcard();
        let concept = used(&files, &[("list_oisd_small", "on")]);
        assert!(propose(&concept, &[("list_oisd_small", "on")]).plan().is_empty());
        let again = propose(&concept, &[("list_oisd_small", "on"), ("use_downloaded", "on")]);
        assert!(again.plan().is_empty(), "using the downloads again never restarts for names already in place");
        let off = propose(&concept, &[("list_oisd_small", "off")]);
        assert_eq!(off.plan().steps[0].commands[0].shown(), format!("remove {WILDCARD_FILE}"));
    }

    #[test]
    fn using_the_same_lists_again_runs_nothing() {
        let files = downloaded();
        let proposal = propose(&used(&files, &[("list_stevenblack", "on")]), &[("list_stevenblack", "on")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty(), "{:?}", proposal.plan());
    }

    #[test]
    fn fetch_now_downloads_again_and_turning_every_list_off_removes_the_file() {
        let files = downloaded();
        let concept = used(&files, &[("list_stevenblack", "on")]);
        let proposal = propose(&concept, &[("list_stevenblack", "on"), ("fetch_now", "on")]);
        assert!(proposal.plan().steps[0].commands[0].shown().starts_with("curl --disable"));
        assert!(!proposal.settings().contains("fetch_now"), "the request is never stored");
        let off = propose(&concept, &[("list_stevenblack", "off")]);
        let removed: Vec<String> = off.plan().steps[0].commands.iter().map(Command::shown).collect();
        assert_eq!(removed, [format!("remove {HOSTS_FILE}"), format!("remove {HOSTS6_FILE}")]);
    }

    #[test]
    fn using_the_downloaded_lists_writes_the_file_even_when_it_looks_the_same() {
        let files = downloaded();
        let concept = used(&files, &[("list_stevenblack", "on")]);
        let proposal = propose(&concept, &[("list_stevenblack", "on"), ("use_downloaded", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.plan().steps.len(), 1);
        assert_eq!(proposal.plan().steps[0].commands[1].shown(), "/usr/local/bin/wickd blocklist-build exact");
        assert_eq!(proposal.impact(), Impact::Low, "a schedule may run it at night");
        assert!(!proposal.settings().contains("use_downloaded"), "the request is never stored");
        let both = propose(&concept, &[("list_stevenblack", "on"), ("use_downloaded", "on"), ("fetch_now", "on")]);
        assert!(both.problems().iter().any(|p| p.says.contains("one at a time")));
    }

    #[test]
    fn on_the_board_the_first_use_turns_the_folders_on_once() {
        let files = Memory::with(&[(SB, STEVENBLACK)]);
        let proposal = propose(&board(&files), &[("list_stevenblack", "on")]);
        let impacts: Vec<Impact> = proposal.plan().steps.iter().map(|s| s.impact()).collect();
        assert_eq!(impacts, [Impact::High, Impact::Low]);
    }

    #[test]
    fn too_many_names_is_a_problem_before_anything_runs() {
        let big: String = (0..1001).map(|i| format!("0.0.0.0 n{i}.example.com\n")).collect();
        let proposal = propose(
            &board(&files(&[(SB, &big)])),
            &[("list_stevenblack", "on"), ("most_blocked_names", "1000"), ("block", "a.example.com")],
        );
        assert!(
            proposal
                .problems()
                .iter()
                .any(|p| p.says.contains("come to up to 1002 unique names") && p.says.contains("writes at most 1000")),
            "{:?}",
            proposal.problems()
        );
    }

    #[test]
    fn the_file_packs_names_and_reads_like_hosts() {
        let names: Vec<String> = (0..9).map(|i| format!("n{i}.example.com")).collect();
        for (_, address) in build::HOSTS_FILES {
            let entries =
                dnsmasq::parse_hosts(&build::hosts_text(names.iter().map(String::as_str), address, "from recipe 0000000000000000"));
            assert_eq!(entries.len(), 2, "eight names on the first line, one on the second");
            assert_eq!(entries.iter().map(|(_, n)| n.len()).sum::<usize>(), 9);
        }
    }

    #[test]
    fn every_catalogue_lists_download_is_declared_word_for_word() {
        for list in CATALOGUE {
            let proposal = propose(&adopted(this_job()), &[(list.key, "on")]);
            assert!(proposal.is_ready(), "{}: {:?}", list.id, proposal.problems());
            let shown = proposal.plan().steps[0].commands[0].shown();
            assert!(shown.ends_with(&format!("--output {} {}", list.download, list.url)), "{shown}");
            assert_eq!(proposal.plan().steps[0].impact(), Impact::Low, "{}", list.id);
        }
    }

    /// A download in the list's own format, with its usual number of names
    /// at its usual length (synthetic: no list is fetched in a test).
    fn usual_download(list: &crate::jobs::blocklist::List) -> String {
        let names = list.typical_names as usize;
        let prefix = if list.id == "stevenblack" { "0.0.0.0 " } else { "" };
        let line = (list.typical_kib as usize * 1024 / names).saturating_sub(prefix.len() + 1);
        (0..names)
            .map(|i| {
                let head = format!("n{i}.");
                let pad = "x".repeat(line.saturating_sub(head.len() + ".example".len()).clamp(1, 60));
                format!("{prefix}{head}{pad}.example\n")
            })
            .collect()
    }

    /// Round-4 UI-1: with the shipped defaults, every list the page offers
    /// can be chosen on its own: it is fetched, and once fetched at its usual
    /// size it is used, and the plan holds no list text (S-1).
    #[test]
    fn with_the_defaults_every_offered_list_alone_is_fetched_and_then_used() {
        for list in CATALOGUE {
            let fetch = propose(&adopted(this_job()), &[(list.key, "on")]);
            assert!(fetch.is_ready(), "{}: {:?}", list.id, fetch.problems());
            let download = usual_download(list);
            let files = files(&[(list.download, &download)]);
            let used = propose(&board(&files), &[(list.key, "on")]);
            assert!(used.is_ready() && !used.plan().is_empty(), "{}: {:?}", list.id, used.problems());
            for command in used.plan().steps.iter().flat_map(|s| &s.commands) {
                if let Command::WriteFile { path, content, .. } = command {
                    assert!(content.len() < 4096, "{}: {path} is {} bytes", list.id, content.len());
                }
            }
            apply(&used, &files);
            let written = if list.matches == Matches::Exactly { HOSTS_FILE } else { WILDCARD_FILE };
            assert!(files.get(written).is_some(), "{}", list.id);
        }
    }

    /// Round-4 SEC-2: a list full of names under one the router needs is
    /// read with work that grows with its length, not its square, and only
    /// a few of those names are kept. With S-1 the reading is the
    /// summary's, in a process of its own. The work is counted (the
    /// comparisons between kept names, where the square was: a list
    /// searched again for every name), never timed, so a busy machine
    /// changes nothing (RUN-15: 10.1 s against a 10 s bound at a load of 130).
    #[test]
    fn a_list_full_of_names_the_router_needs_is_read_quickly_and_keeps_only_a_few() {
        const HALF: usize = 100_000;
        let read = |count: usize| {
            let hostile: String = (0..count).map(|i| format!("0.0.0.0 h{i}.tailscale.com\n")).collect();
            let files = files(&[(SB, &hostile)]);
            build::COMPARISONS.with(|c| c.set(0));
            let summary = build::parse_summary(&build::summary(&files, &[]));
            assert_eq!((summary.kept.len(), summary.kept_count), (super::super::KEPT_SHOWN, count));
            (build::COMPARISONS.with(std::cell::Cell::get), files)
        };
        let (half, _) = read(HALF);
        let (whole, files) = read(2 * HALF);
        // Twice the names: a little more than twice the comparisons (a
        // sorted set, n log n: 4,067,850 then 8,828,344); the square was
        // four times as many. Counted, so the same on any machine.
        assert!(whole * 2 <= half * 5, "{half} comparisons for {HALF} names, then {whole} for twice as many");
        let page = board(&files).page().labels().join("\n");
        assert!(page.contains(", and 199980 more."), "{}", page.lines().find(|l| l.contains("Kept reachable")).unwrap_or_default());
    }

    /// The board with counting on: the wildcard drop-in already holds the
    /// diary switch and two wildcard names, and today's lines are the
    /// synthetic fixture.
    fn counting(top: bool) -> Concept {
        let names = ["ads.example.org".to_string(), "tracker.example".to_string()];
        let files =
            files(&[(WILDCARD_FILE, &build::wildcard_text(names.iter().map(String::as_str), true, "from recipe 0000000000000000"))]);
        let today = crate::programs::fixture("journalctl-dnsmasq-today.txt");
        let base = Board::recorded().answer(dnsmasq_log::today(20_000), today);
        let mut concept = board_over(&files, &base);
        let on = propose(&concept, &[("count_turned_away", "on"), ("top_names", if top { "on" } else { "off" })]);
        let loaded = concept.load(on.settings());
        assert!(loaded.is_ok(), "{loaded:?} {:?}", on.problems());
        board_over_into(&mut concept, &files, &base);
        concept
    }

    /// Look again at the board with these files.
    fn board_over_into(concept: &mut Concept, files: &Memory, base: &Board) {
        concept.look(&mut |way, look| over(files, base, way, look));
    }

    #[test]
    fn counting_reads_todays_lines_and_shows_the_top_names_only_when_asked() {
        let page = counting(false).page().labels().join("\n");
        assert!(page.contains("Questions turned away today: 5."), "{page}");
        assert!(!page.contains("Turned away most today"), "{page}");
        let page = counting(true).page().labels().join("\n");
        assert!(page.contains("Turned away most today") && page.contains("x.tracker.example"), "{page}");
        assert!(!page.contains("10.77.0.23"), "never which device asked: {page}");
    }

    #[test]
    fn turning_counting_on_writes_the_diary_switch_and_restarts_the_home_network_with_a_privacy_notice() {
        let files = files(&[]);
        let proposal = propose(&board(&files), &[("count_turned_away", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("which device asked")), "{:?}", step.notice);
        assert_eq!(proposal.impact(), Impact::High);
        apply(&proposal, &files);
        let written = files.get(WILDCARD_FILE).unwrap_or_default();
        assert!(written.contains("\nlog-queries\n"), "{written}");
        let today =
            adopted(this_job()).metrics().into_iter().find(|m| m.id == "turned_away_today").map(|m| m.reading.text()).unwrap_or_default();
        assert!(today.starts_with("not known: counting is off"), "the count is never a zero while off: {today}");
    }

    /// Ad block everywhere through Tailscale on the recorded board (one
    /// home network, tailscale0 at 100.64.0.10): one high step that writes
    /// the drop-in and restarts the home network; undo removes it.
    #[test]
    fn answering_on_tailscale_writes_one_drop_in_and_restarts_the_home_network() {
        let proposal = propose(&adopted(this_job()), &[("answer_on_tailscale", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.impact(), Impact::High);
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert!(shown[0].starts_with(&format!("write {}:", dnsmasq::TAILSCALE_DROP_IN)), "{shown:?}");
        assert!(shown.contains(&"nmcli connection up wick-lan".to_string()), "{shown:?}");
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("100.64.0.10") && n.contains("Override local DNS")), "{:?}", step.notice);
        let Command::WriteFile { content, .. } = &step.commands[0] else { panic!("{shown:?}") };
        let lines: Vec<&str> = content.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(lines, ["interface=tailscale0", "no-dhcp-interface=tailscale0"]);
        assert!(!content.contains("wlx"), "never the uplink");
        assert_eq!(step.undo[0].shown(), format!("remove {}", dnsmasq::TAILSCALE_DROP_IN));
        assert!(wick_core::reach::refused_commands(&WAY, proposal.plan()).is_empty());
    }

    #[test]
    fn answering_on_tailscale_is_refused_beside_another_network_or_without_a_tailnet_address() {
        let says = |concept: &Concept| -> String {
            concept
                .propose(&[("answer_on_tailscale".to_string(), "on".to_string())])
                .problems()
                .iter()
                .map(|p| p.says.clone())
                .collect::<Vec<_>>()
                .join(" | ")
        };
        let guest = Board::recorded().with_guest_network().adopted(this_job());
        assert!(says(&guest).contains("Only while the home network is the only one"), "{}", says(&guest));
        let mut interfaces: Vec<serde_json::Value> = serde_json::from_str(&crate::programs::fixture("ip-addr.json")).unwrap_or_default();
        interfaces.retain(|i| i["ifname"] != "tailscale0");
        let offline = Board::recorded().answer(ip::addresses(), serde_json::to_string(&interfaces).unwrap_or_default()).adopted(this_job());
        assert!(says(&offline).contains("no tailnet address"), "{}", says(&offline));
    }

    #[test]
    fn a_tailscale_drop_in_in_place_is_shown_and_turning_it_off_removes_it() {
        let concept = Board::recorded().file(dnsmasq::TAILSCALE_DROP_IN, dnsmasq::tailscale_drop_in()).adopted(this_job());
        let page = concept.page().labels().join("\n");
        assert!(page.contains("answers on Tailscale") && page.contains("Custom: 100.64.0.10"), "{page}");
        let on = propose(&concept, &[("answer_on_tailscale", "on")]);
        assert!(on.plan().is_empty(), "already in place: {:?}", on.plan());
        let off = propose(&concept, &[("answer_on_tailscale", "off")]);
        assert_eq!(off.plan().steps[0].commands[0].shown(), format!("remove {}", dnsmasq::TAILSCALE_DROP_IN));
    }

    #[test]
    fn an_exempt_device_skips_the_blocklist_through_this_jobs_own_table() {
        let proposal = propose(&adopted(this_job()), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        let shown: Vec<String> = steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        assert!(shown.iter().any(|c| c == "nft -c -f /etc/wick/nftables/wick_blocklist.check"), "{shown:?}");
        let file = shown.iter().find(|c| c.starts_with("write /etc/wick/nftables/wick_blocklist.nft")).cloned().unwrap_or_default();
        assert!(file.contains("type nat hook prerouting priority dstnat; policy accept;"), "{file}");
        assert!(
            file.contains("ether saddr 02:00:00:00:00:0d meta nfproto ipv4 udp dport 53 fib daddr type local dnat ip to 9.9.9.9"),
            "{file}"
        );
        assert!(file.contains("iifname \"br-wick\"") || file.contains("\"br-wick\","), "the home bridge is named: {file}");
        assert_eq!(proposal.impact(), Impact::High, "a firewall table");
        assert!(!file.contains("type != local"), "only questions to the router itself: forced DNS keeps the rest");
    }

    /// The recorded board with this job's table file as given (and the
    /// running rules saying the table is loaded from it).
    fn with_table_file(file: String) -> Concept {
        let ruleset = serde_json::json!({ "nftables": [ { "table": { "family": "inet", "name": "wick_blocklist" } } ] }).to_string();
        Board::recorded().file(EXEMPT_TABLE.file, file).answer(nft::ruleset(), ruleset).adopted(this_job())
    }

    /// Round-4 F-32: a pause sends every device's questions on to the
    /// owner's server only until a time, so blocking comes back by itself;
    /// "Block again now" ends it sooner; an agent's pause waits for the owner.
    #[test]
    fn a_pause_ends_by_itself_at_its_time_and_block_again_now_ends_it_sooner() {
        let now = stat::seconds_since_1970("2026-12-01T00:35:58Z").unwrap_or_default();
        let paused = propose(&adopted(this_job()), &[("exempt_server", "9.9.9.9"), ("pause", "5")]);
        assert!(paused.is_ready(), "{:?}", paused.problems());
        assert_eq!(paused.impact(), Impact::High, "an agent's pause waits for the owner");
        let shown: Vec<String> = paused.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        let file = shown.iter().find(|c| c.starts_with("write /etc/wick/nftables/wick_blocklist.nft")).cloned().unwrap_or_default();
        let until = now + 300;
        assert!(
            file.contains(&format!("meta nfproto ipv4 udp dport 53 fib daddr type local meta time < {until} dnat ip to 9.9.9.9")),
            "{file}"
        );
        assert!(!file.contains("ether saddr"), "every device, not chosen ones: {file}");
        let notices: Vec<&str> = paused.plan().steps.iter().filter_map(|s| s.notice.as_deref()).collect();
        assert!(notices.iter().any(|n| n.contains("comes back by itself at 00:40 UTC")), "{notices:?}");
        assert!(!paused.settings().contains("pause"), "the request is never stored");

        let running = with_table_file(exempt_text(
            &Settings { exempt_server: "9.9.9.9".parse().ok(), ..Settings::default() },
            &["br-wick".into()],
            Some(until),
        ));
        let page = running.page().labels().join("\n");
        assert!(page.contains("paused") && page.contains("until 00:40 UTC"), "{page}");
        let unrelated = propose(&running, &[("exempt_server", "9.9.9.9"), ("count_turned_away", "on")]);
        assert!(unrelated.plan().steps.iter().all(|s| !s.says.contains("table inet wick_blocklist")), "{:?}", unrelated.plan());
        let resume = propose(&running, &[("exempt_server", "9.9.9.9"), ("pause", "resume")]);
        let shown: Vec<String> = resume.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        assert!(shown.iter().any(|c| c == "nft destroy table inet wick_blocklist"), "{shown:?}");
    }

    #[test]
    fn a_pause_needs_a_server_to_send_the_questions_to() {
        let proposal = propose(&adopted(this_job()), &[("pause", "30")]);
        assert!(proposal.problems().iter().any(|p| p.setting.as_deref() == Some("pause")), "{:?}", proposal.problems());
    }

    /// Round-4 NET-2: the router can be the IPv6 name server too, so an
    /// exemption covers IPv6 when an IPv6 server is named, and says so when
    /// it is not.
    #[test]
    fn an_exemption_covers_ipv6_with_an_ipv6_server_and_says_so_without_one() {
        let both = propose(
            &home_ipv6("2001:db8:5:1::1"),
            &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9"), ("exempt_server_ipv6", "2620:fe::fe")],
        );
        assert!(both.is_ready(), "{:?}", both.problems());
        let shown: Vec<String> = both.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        let file = shown.iter().find(|c| c.starts_with("write /etc/wick/nftables/wick_blocklist.nft")).cloned().unwrap_or_default();
        assert!(file.contains("meta nfproto ipv6 udp dport 53 fib daddr type local dnat ip6 to 2620:fe::fe"), "{file}");
        assert!(file.contains("meta nfproto ipv6 tcp dport 53 fib daddr type local dnat ip6 to 2620:fe::fe"), "{file}");
        let four = propose(&adopted(this_job()), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9")]);
        let notices: Vec<&str> = four.plan().steps.iter().filter_map(|s| s.notice.as_deref()).collect();
        assert!(notices.iter().any(|n| n.contains("over IPv6 still get the lists")), "{notices:?}");
        let bad = propose(
            &adopted(this_job()),
            &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9"), ("exempt_server_ipv6", "fe80::1")],
        );
        assert!(bad.problems().iter().any(|p| p.setting.as_deref() == Some("exempt_server_ipv6")), "{:?}", bad.problems());
    }

    /// The recorded board, with this address on the home bridge too (/64).
    fn home_ipv6(address: &str) -> Concept {
        let added = address.to_string();
        let base = Board::recorded().changing(ip::addresses(), move |text| {
            let mut interfaces: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
            for interface in interfaces.as_array_mut().into_iter().flatten().filter(|i| i["ifname"] == "br-wick") {
                let ours = serde_json::json!({ "family": "inet6", "local": added, "prefixlen": 64, "scope": "global" });
                interface["addr_info"].as_array_mut().into_iter().for_each(|a| a.push(ours.clone()));
            }
            interfaces.to_string()
        });
        board_over(&files(&[]), &base)
    }

    /// Round-5 NET-18: questions from a home with only its own (ULA)
    /// addresses, or none, cannot be answered by a server on the internet
    /// (RFC 4193 section 4.1), so an IPv6 server is refused there.
    #[test]
    fn an_ipv6_exempt_server_needs_addresses_from_the_provider() {
        let typed = [("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9"), ("exempt_server_ipv6", "2620:fe::fe")];
        for concept in [adopted(this_job()), home_ipv6("fd4a:7f13:c290::1")] {
            let refused = propose(&concept, &typed);
            let at_field =
                refused.problems().iter().any(|p| p.setting.as_deref() == Some("exempt_server_ipv6") && p.says.contains("private"));
            assert!(at_field && !refused.is_ready(), "{:?}", refused.problems());
        }
        let global = propose(&home_ipv6("2001:db8:5:1::1"), &typed);
        assert!(global.is_ready(), "{:?}", global.problems());
        let four = propose(&home_ipv6("fd4a:7f13:c290::1"), &typed[..2]);
        assert!(four.is_ready(), "without an IPv6 server nothing changes: {:?}", four.problems());
    }

    /// Round-4 NET-1: a server on the home network would answer the device
    /// from its own address, and the device drops that answer.
    #[test]
    fn an_exempt_name_server_at_home_is_refused() {
        let proposal = propose(&adopted(this_job()), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "10.77.0.5")]);
        let at_field =
            proposal.problems().iter().any(|p| p.setting.as_deref() == Some("exempt_server") && p.says.contains("on a home network"));
        assert!(at_field && !proposal.is_ready(), "{:?}", proposal.problems());
        let outside = propose(&adopted(this_job()), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "10.78.0.5")]);
        assert!(outside.is_ready(), "{:?}", outside.problems());
    }

    #[test]
    fn with_no_device_listed_the_table_is_removed_and_without_the_rules_nothing_is_planned() {
        let loaded = Facts {
            exempt_table: TableState {
                ruleset: Some(nft::Ruleset::default()),
                file: Some("x".into()),
                loaded: Loaded::Loaded,
                ..TableState::default()
            },
            ..Facts::default()
        };
        let steps = exempt_steps(&Settings::default(), &Seen::default(), &loaded);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].commands[0].shown(), "nft destroy table inet wick_blocklist");
        assert!(exempt_steps(&Settings::default(), &Seen::default(), &Facts::default()).is_empty(), "nothing there, nothing to do");
        let device = crate::net::Mac::parse("02:00:00:00:00:0d").unwrap_or_else(|e| panic!("{e}"));
        let wanted = Settings { exempt: vec![device], exempt_server: "9.9.9.9".parse().ok(), ..Settings::default() };
        assert!(exempt_problems(&wanted, &Seen::default(), &Facts::default()).iter().any(|p| p.says.contains("could not be read")));
    }

    #[test]
    fn the_shields_beside_the_blocklist_are_read_from_the_running_rules_only() {
        let json = serde_json::json!({ "nftables": [
            { "table": { "family": "inet", "name": "wick_gatekeeper" } },
            { "rule": { "family": "inet", "table": "wick_gatekeeper", "chain": "forward", "expr": [], "comment": "preset smb-stays-home: tcp dport { 139, 445 }" } },
            { "rule": { "family": "inet", "table": "wick_gatekeeper", "chain": "forward", "expr": [], "comment": "preset smb-stays-home: udp dport { 137, 138 }" } },
            { "rule": { "family": "inet", "table": "wick_gatekeeper", "chain": "forward", "expr": [], "comment": "the list spamhaus-drop is turned away" } },
            { "rule": { "family": "inet", "table": "wick_gatekeeper", "chain": "input", "expr": [], "comment": "the router talking to itself" } },
        ]});
        let ruleset = nft::parse_ruleset(&json.to_string()).unwrap_or_default();
        assert_eq!(gatekeeper_shields(&ruleset), ["preset smb-stays-home", "address list spamhaus-drop"]);
        let page = adopted(this_job()).page().labels().join("\n");
        assert!(page.contains("forced DNS off") && page.contains("none running"), "{page}");
        assert!(page.contains("DNS over HTTPS travels on door 443"), "the DoH limit is said plainly: {page}");
    }

    #[test]
    fn turning_a_list_off_removes_its_download_so_it_is_not_read_again() {
        let files = wildcard();
        let off = propose(&used(&files, &[("list_oisd_small", "on")]), &[("list_oisd_small", "off")]);
        let shown: Vec<String> = off.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        assert!(shown.contains(&"remove /var/lib/wick-blocklist/oisd-small.download".to_string()), "{shown:?}");
        let step = off.plan().steps.iter().find(|s| s.says.contains("no longer chosen")).unwrap_or_else(|| panic!("{shown:?}"));
        assert_eq!(step.impact(), Impact::Low);
    }

    /// Round-5 SEC-10 (the rest of SEC-1): a list in use turned off is a
    /// protection taken away, so an agent's change waits for the owner;
    /// turning one on and a refresh of the same lists stay low.
    #[test]
    fn turning_a_list_in_use_off_waits_for_the_owner_and_turning_one_on_does_not() {
        const ARMY: &str = "# Title: Phishing Army\nlogin-bank.example.com\n";
        let two = files(&[(SB, STEVENBLACK), (PHISHING_ARMY.download, ARMY)]);
        let both = used(&two, &[("list_stevenblack", "on"), ("list_phishing_army", "on")]);
        let army_off = propose(&both, &[("list_stevenblack", "on"), ("list_phishing_army", "off")]);
        assert!(army_off.is_ready(), "{:?}", army_off.problems());
        assert_eq!(army_off.impact(), Impact::High, "{:?}", army_off.plan());
        let all_off = propose(&both, &[("list_stevenblack", "off"), ("list_phishing_army", "off")]);
        assert_eq!(all_off.impact(), Impact::High, "{:?}", all_off.plan());
        let refresh = propose(&both, &[("list_stevenblack", "on"), ("list_phishing_army", "on"), ("use_downloaded", "on")]);
        assert_eq!(refresh.impact(), Impact::Low, "{:?}", refresh.plan());

        // Swapped in one Apply: the new list is downloaded and built in the
        // same plan, and as the list in use leaves it, it waits for the owner.
        let one = files(&[(PHISHING_ARMY.download, ARMY)]);
        let army = used(&one, &[("list_phishing_army", "on")]);
        let swap = propose(&army, &[("list_phishing_army", "off"), ("list_stevenblack", "on")]);
        assert!(swap.plan().steps[0].says.starts_with("Block the names on StevenBlack"), "{:?}", swap.plan());
        assert_eq!(swap.impact(), Impact::High, "Phishing Army's names leave the built file now: {:?}", swap.plan());
        one.0.borrow_mut().insert(SB.to_string(), STEVENBLACK.to_string());
        apply(&swap, &one);
        let after = propose(&board(&one), &[("list_stevenblack", "on"), ("use_downloaded", "on")]);
        assert_eq!(after.impact(), Impact::Low, "once built without it, a refresh is low again");
    }

    /// Not a gate, a measurement (round-4 research RQ-H4): what the
    /// blocklist costs in memory with lists of their usual sizes (synthetic
    /// names), held the way the server holds them: the look's answers kept,
    /// one copy for a page, the page drawn and a plan made. Pick the lists
    /// with `WICK_SHIELD_LISTS` (catalogue ids, comma-separated; empty for
    /// none) and run, one process per case:
    /// `WICK_SHIELD_LISTS=stevenblack,hagezi-light cargo test --release -p wick-router --lib -- --ignored memory_with --nocapture`.
    #[test]
    #[ignore]
    fn memory_with_lists_of_their_usual_size() {
        let rss_kib = || {
            let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output();
            out.ok().and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0)
        };
        let ids: Vec<String> =
            std::env::var("WICK_SHIELD_LISTS").unwrap_or_default().split(',').filter(|i| !i.is_empty()).map(String::from).collect();
        let texts: Vec<(&'static str, String)> = CATALOGUE
            .iter()
            .filter(|l| ids.iter().any(|i| i == l.id))
            .map(|l| {
                let names = (0..l.typical_names)
                    .map(|i| format!("n{i}.tracker{}.example{}", i % 997, if l.matches == Matches::Exactly { ".com" } else { "" }));
                let text: String = match l.matches {
                    Matches::Exactly if l.id == "stevenblack" => names.map(|n| format!("0.0.0.0 {n}\n")).collect(),
                    _ => names.map(|n| format!("{n}\n")).collect(),
                };
                (l.download, text)
            })
            .collect();
        // What `wickd blocklist-summary` prints of these downloads, made
        // before measuring: on the board it runs in a process of its own,
        // and wickd receives only these lines (round-4 S-1).
        let said = build::summary(&Memory::with(&texts.iter().map(|(p, t)| (*p, t.as_str())).collect::<Vec<_>>()), &[]);
        let before = rss_kib();
        let board = Board::recorded().file(dnsmasq::DROP_IN, dnsmasq::drop_in());
        let answer = |way: &WayAbout, look: &Look| match look {
            _ if summary_asks(look).is_some() => Answer::Text(said.clone()),
            _ => board.look(way, look),
        };
        let mut concept = this_job();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer });
        let typed: Vec<(String, String)> = ids
            .iter()
            .filter_map(|id| CATALOGUE.iter().find(|l| l.id == id))
            .map(|l| (l.key.to_string(), "on".to_string()))
            .chain([("most_list_text_kib".to_string(), "65536".to_string()), ("most_blocked_names".to_string(), "2000000".to_string())])
            .collect();
        let chosen = concept.propose(&typed);
        let _ = concept.load(chosen.settings());
        let kept = concept.look(&mut { answer });
        let after_look = rss_kib();
        let page_copy = kept.clone();
        let page = concept.page();
        let plan = concept.propose(&[]);
        let after_plan = rss_kib();
        let bytes: usize = texts.iter().map(|(_, t)| t.len()).sum();
        println!(
            "lists {:?}: {} KiB of list text; RSS {} KiB before, {} KiB after the look ({} KiB more), {} KiB after a page copy and a plan ({} KiB more); plan steps {}, page labels {}, copies {}",
            ids,
            bytes / 1024,
            before,
            after_look,
            after_look.saturating_sub(before),
            after_plan,
            after_plan.saturating_sub(before),
            plan.plan().steps.len(),
            page.labels().len(),
            page_copy.iter().count()
        );
    }
}
