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
//! A hosts line may hold several names after its address (hosts(5)); this
//! way writes [`NAMES_PER_LINE`] per line, which keeps a list of 150,000
//! names under wickd's default limit for one file (4 MiB). To verify on the
//! board: that dnsmasq 2.90 reads lines of that length in a hosts folder.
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
//! must be on), each catalogue list's download in `/var/lib/wick-blocklist/`
//! and when it was made (`stat`), the router's clock (`date -u`), the
//! blocklist file now and its wildcard drop-in, name lookup's DNS-over-TLS
//! file (its servers are never blocked), the running firewall rules (this
//! job's table, and whether forced DNS and the gatekeeper's presets run;
//! they need root), and, while counting is on, dnsmasq's lines today.
//!
//! What Apply does:
//!
//! - **fetch** (when a chosen list has no download yet, or the owner asked):
//!   one step per list, `curl` with the list's fixed address, HTTPS only,
//!   the size cap and the time limit from the parameters, into its download
//!   file. Low impact: nothing reads that file yet. Undo removes it. The
//!   list in use stays as it was (last known good); the next plan reads the
//!   download, checks every line, and only then uses it.
//! - **use** (when every chosen list is downloaded): write the blocklist
//!   file from the lists and your own names, the allow list and the
//!   router's needs taken out (low impact: dnsmasq re-reads it, nobody
//!   drops, and nothing the router needs can be in it). With no list and no
//!   name, the file is removed.
//! - the first time only, wick's shared folders are turned on: one
//!   high-impact step that restarts the home network
//!   ([`crate::programs::dnsmasq::turn_on_folders`]).
//! - **exemptions**: the exemption table written, checked and loaded, or
//!   removed when no device is listed (high impact).
//! - the download of a list that is no longer chosen is removed (low
//!   impact), so wickd does not read it at every look.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::catalogue::{
    HAGEZI_DOH, HAGEZI_FAKE, HAGEZI_GAMBLING_MINI, HAGEZI_LIGHT, OISD_NSFW_SMALL, OISD_SMALL, PHISHING_ARMY, STEVENBLACK,
};
use super::{
    needed_names, read_list, within, Blocklist, Fetched, Matches, Pause, Seen, Settings, CATALOGUE, FETCH_TIME, KEPT_SHOWN,
    LARGEST_DOWNLOAD, MOST_NAMES, QUERY_LINES, TOP_NAMES,
};
use crate::net::{Cidr, DomainName};
use crate::programs::dnsmasq::{self, OtherNetwork, SharedHome};
use crate::programs::nft::{self, Loaded, NewChain, OwnTable, TableState};
use crate::programs::{date, dnsmasq_log, hostapd, ip, iw, nmcli, stat};

/// This job's file in wick's shared hosts folder: names blocked exactly,
/// answered `0.0.0.0`.
const HOSTS_FILE: &str = "/etc/wick/dnsmasq/hosts.d/blocklist";

/// The same names answered `::`, in a file of their own so each file stays
/// under wickd's limit for one file.
const HOSTS6_FILE: &str = "/etc/wick/dnsmasq/hosts.d/blocklist-ipv6";

/// Both hosts files with the address each answers.
const HOSTS_FILES: [(&str, &str); 2] = [(HOSTS_FILE, "0.0.0.0"), (HOSTS6_FILE, "::")];

/// This job's drop-in: names blocked with everything under them.
const WILDCARD_FILE: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf";

/// Name lookup's DNS-over-TLS file (another job's; read only, A23): the
/// names of its servers are never blocked.
const RESOLVED_FILE: &str = "/etc/systemd/resolved.conf.d/wick.conf";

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

/// How many names follow one address on a line of the blocklist file.
/// hosts(5) allows several; eight keeps the file small and the lines short.
const NAMES_PER_LINE: usize = 8;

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
    title: "NetworkManager's dnsmasq, a hosts file of blocked names",
    trade_off: "Every device at home is covered at once and nothing extra runs; it cannot see devices that use their own encrypted DNS or fixed addresses, a change to a wildcard list restarts the home network, and lists are fetched again only when the owner, or a schedule the owner approved, asks.",
    reads: &[
        dnsmasq::READ_POOL_UNIT,
        nmcli::READ_PROFILE,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_DROP_IN,
        dnsmasq::READ_NETWORK_LIST,
        Allow::File { path: "/var/lib/wick-blocklist/*.download" },
        Allow::File { path: RESOLVED_FILE },
        Allow::File { path: WILDCARD_FILE },
        Allow::Program { program: "stat", args: &["--format=%Y", "/var/lib/wick-blocklist/*.download"] },
        date::READ_UTC_NOW,
        dnsmasq_log::READ_TODAY,
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        Allow::File { path: EXEMPT_TABLE.file },
    ],
    changes: &[
        fetch!(STEVENBLACK, "downloads StevenBlack's list into a file nothing reads yet"),
        fetch!(OISD_SMALL, "downloads OISD's small list into a file nothing reads yet"),
        fetch!(HAGEZI_LIGHT, "downloads Hagezi's Light list into a file nothing reads yet"),
        fetch!(PHISHING_ARMY, "downloads Phishing Army's list into a file nothing reads yet"),
        fetch!(HAGEZI_FAKE, "downloads Hagezi's Fake list into a file nothing reads yet"),
        fetch!(OISD_NSFW_SMALL, "downloads OISD's NSFW small list into a file nothing reads yet"),
        fetch!(HAGEZI_GAMBLING_MINI, "downloads Hagezi's Gambling mini list into a file nothing reads yet"),
        fetch!(HAGEZI_DOH, "downloads Hagezi's list of encrypted DNS servers into a file nothing reads yet"),
        Change::low(
            Allow::File { path: "/var/lib/wick-blocklist/*.download" },
            "removes a download nothing uses (when a fetch is undone, or its list was turned off)",
        ),
        Change::low(
            Allow::File { path: HOSTS_FILE },
            "writes the blocked names; dnsmasq re-reads them by itself and nobody drops (the router's own needs and your allowed names are never in it)",
        ),
        Change::low(
            Allow::File { path: HOSTS6_FILE },
            "writes the same names for IPv6 questions; dnsmasq re-reads them by itself and nobody drops",
        ),
        Change::high(
            Allow::File { path: WILDCARD_FILE },
            "writes the names blocked with everything under them (and the diary switch, while counting); dnsmasq reads them when the home network restarts",
        ),
        dnsmasq::MAKE_HOSTS_DIR,
        dnsmasq::MAKE_DHCP_HOSTS_DIR,
        dnsmasq::WRITE_DROP_IN,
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

/// What only this way needs: the shared home network, the blocklist files
/// as they are (only size and a fingerprint: they can be megabytes), and
/// the DNS-over-TLS server names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub home: SharedHome,
    /// Each hosts file as it is (size and fingerprint), in [`HOSTS_FILES`]
    /// order; `None`: not there.
    pub live: [Option<(usize, u64)>; 2],
    /// The wildcard drop-in as it is (size and fingerprint).
    pub wildcard_live: Option<(usize, u64)>,
    pub dot_names: Vec<DomainName>,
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
}

impl Way<Blocklist> for DnsmasqHosts {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, own: &Own, seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = dnsmasq::shared_home_looks(own.profile());
        looks.extend([
            Look::file(HOSTS_FILE),
            Look::file(HOSTS6_FILE),
            Look::file(RESOLVED_FILE),
            Look::file(WILDCARD_FILE),
            dnsmasq::other_networks_look(),
        ]);
        looks.extend(CATALOGUE.iter().map(|list| Look::file(list.download)));
        looks.extend(nft::table_looks(&EXEMPT_TABLE));
        looks.push(date::utc_now());
        // Round two: when each download that is there was made, and, while
        // counting, today's lines.
        looks.extend(CATALOGUE.iter().filter(|l| seen.fetched(l.id).is_some()).map(|l| stat::modified(l.download)));
        if settings.count_turned_away {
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
        match dnsmasq::see_other_networks(answers) {
            Ok(others) => facts.others = others,
            Err(why) => {
                seen.notes.push(format!("{why} A change to the wildcard lists restarts only the home network."));
                facts.others_unread = Some(why);
            }
        }
        seen.files_read = true;
        let mut bytes = 0;
        for (index, (path, _)) in HOSTS_FILES.iter().enumerate() {
            match answers.get(&Look::file(path)) {
                Some(Answer::Text(text)) => {
                    facts.live[index] = Some(fingerprint(text));
                    bytes += text.len();
                    if *path == HOSTS_FILE {
                        seen.blocking =
                            Some(text.lines().filter(|l| l.starts_with("0.0.0.0 ")).map(|l| l.split_whitespace().count() - 1).sum());
                    }
                }
                Some(Answer::Failed(why)) => {
                    seen.files_read = false;
                    seen.notes.push(format!("{path} could not be read: {why}"));
                }
                _ => {}
            }
        }
        let mut wildcard_text = None;
        match answers.get(&Look::file(WILDCARD_FILE)) {
            Some(Answer::Text(text)) => {
                facts.wildcard_live = Some(fingerprint(text));
                bytes += text.len();
                let below = dnsmasq_log::local_names(text).len();
                seen.blocking = Some(seen.blocking.unwrap_or(0) + below);
                wildcard_text = Some(text.as_str());
            }
            Some(Answer::Failed(why)) => {
                seen.files_read = false;
                seen.notes.push(format!("{WILDCARD_FILE} could not be read: {why}"));
            }
            _ => {}
        }
        seen.file_bytes = seen.files_read.then_some(bytes);
        if let Some(text) = answers.text(&Look::file(RESOLVED_FILE)) {
            facts.dot_names = text
                .lines()
                .filter_map(|l| l.trim().strip_prefix("DNS="))
                .flat_map(str::split_whitespace)
                .filter_map(|word| word.split_once('#').and_then(|(_, name)| DomainName::parse(name).ok()))
                .collect();
        }
        seen.now = answers.text(&date::utc_now()).and_then(stat::seconds_since_1970);
        for list in CATALOGUE {
            let fetched = match answers.get(&Look::file(list.download)) {
                Some(Answer::Text(text)) => Some(read_list(text)),
                Some(Answer::Failed(why)) => {
                    seen.notes.push(format!("The download of {} could not be read: {why}", list.title));
                    seen.unreadable.push(list.id);
                    None
                }
                _ => None,
            };
            if let Some(at) = answers.text(&stat::modified(list.download)).and_then(stat::parse_modified) {
                seen.downloaded_at.push((list.id, at));
            }
            seen.fetched.push((list.id, fetched));
        }
        // A set, not a list searched again for every name: a hostile list of
        // names under a needed one cost 15 s a look (round-4 SEC-2). Only the
        // first few are kept for the page; the rest are counted.
        let needed_names = needed_names(&facts.dot_names);
        let (kept_count, kept) = {
            let mut kept: BTreeSet<&str> = BTreeSet::new();
            for (id, fetched) in &seen.fetched {
                let below = CATALOGUE.iter().any(|l| l.id == *id && l.matches == Matches::AndBelow);
                for name in fetched.iter().flat_map(|f| f.names.lines()) {
                    if needed_names.iter().any(|n| within(name, n) || (below && within(n, name))) {
                        kept.insert(name);
                    }
                }
            }
            (kept.len(), kept.into_iter().take(KEPT_SHOWN).map(String::from).collect())
        };
        seen.kept = kept;
        seen.kept_count = kept_count;
        seen.turned_away = settings.count_turned_away.then(|| turned_away(settings, answers, wildcard_text));
        facts.inside_networks = inside_networks(&facts, answers);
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

    /// The only way: in use wherever NetworkManager runs the shared dnsmasq.
    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.home.shared
    }

    /// Nothing to read back from the file (it holds no choices): the lists
    /// start off, and the owner chooses.
    fn adopt(&self, _seen: &Seen, _facts: &Facts) -> (Settings, Own) {
        (Settings::default(), Own { profile: dnsmasq::DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems: Vec<Problem> = facts.home.problem().map(Problem::general).into_iter().collect();
        // Never a plan from files that could not be read (round-2 board,
        // BD-05): what is blocked now, or what a download holds, is not known.
        if !seen.files_read {
            problems.push(Problem::general("The blocklist's own files could not be read, so what is blocked now is not known and a change could not be compared. Nothing can be planned until they can."));
        }
        problems.extend(exempt_problems(new, seen, facts));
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
        let count = blocked(new, seen, &facts.dot_names).len() + blocked_below(new, seen, &facts.dot_names).len();
        let most = new.tuning.get(&MOST_NAMES);
        if count as i64 > most {
            problems.push(Problem::general(format!(
                "The chosen lists and your own names come to {count} names; this page writes at most {most} (Most blocked names). Choose fewer lists, or raise that limit together with wickd's answer_limit_kib."
            )));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let mut steps = Vec::new();
        if new.fetch_now || waiting(new, seen) {
            let bytes = (new.tuning.get(&LARGEST_DOWNLOAD) * 1024).to_string();
            let seconds = new.tuning.get(&FETCH_TIME).to_string();
            for list in CATALOGUE.iter().filter(|l| new.chose(l) && (new.fetch_now || seen.fetched(l.id).is_none())) {
                let mut args: Vec<String> = FETCH.iter().map(|w| w.to_string()).collect();
                args.extend(
                    ["--create-dirs", "--max-filesize", &bytes, "--max-time", &seconds, "--output", list.download, list.url]
                        .map(String::from),
                );
                steps.push(
                    Step::new(format!("Download {} (nothing is blocked yet: blocking starts with the next check and Apply)", list.title))
                        .run(Command::program_with("curl", args))
                        .undo(Command::remove_file(list.download))
                        .notice(format!(
                            "The router downloads the list from {}; that site learns the router's internet address.",
                            list.host
                        )),
                );
            }
            steps.extend(forget_unchosen(new, seen));
            steps.extend(exempt_steps(new, seen, facts));
            return Plan::new(steps);
        }
        let names = blocked(new, seen, &facts.dot_names);
        let below = blocked_below(new, seen, &facts.dot_names);
        // Built once: the files can be megabytes (round-4 research RQ-H4).
        let hosts = (!names.is_empty()).then(|| HOSTS_FILES.map(|(_, address)| hosts_text(&names, address)));
        let exact_changes = match &hosts {
            None => facts.live.iter().any(Option::is_some),
            Some(texts) => new.use_downloaded || facts.live != [Some(fingerprint(&texts[0])), Some(fingerprint(&texts[1]))],
        };
        // Only a real change restarts the home network: "use the downloaded
        // lists" rewrites the exact names (low impact) every time, but never
        // restarts for wildcard names that are already in place.
        let drop_in_wanted = !below.is_empty() || new.count_turned_away;
        let wildcard_changes = if drop_in_wanted {
            facts.wildcard_live != Some(fingerprint(&wildcard_text(&below, new.count_turned_away)))
        } else {
            facts.wildcard_live.is_some()
        };
        let mut folders_on = facts.home.ready();
        if wildcard_changes {
            steps.push(wildcard_step(&below, new.count_turned_away, facts, !folders_on && !names.is_empty()));
            folders_on = true;
        }
        match (exact_changes, hosts) {
            (false, _) => {}
            (true, None) => {
                let mut step = Step::new("Stop blocking the exact names: remove them");
                for (index, (path, _)) in HOSTS_FILES.iter().enumerate() {
                    if facts.live[index].is_some() {
                        step = step.run(Command::remove_file(path));
                    }
                }
                steps.push(step);
            }
            (true, Some([four, six])) => {
                if !folders_on {
                    steps.push(dnsmasq::turn_on_folders(&facts.home));
                }
                steps.push(
                    Step::new(format!("Answer {} blocked names with nothing (0.0.0.0 and ::)", names.len()))
                        .run(Command::write_file(HOSTS_FILE, four))
                        .run(Command::write_file(HOSTS6_FILE, six)),
                );
            }
        }
        steps.extend(forget_unchosen(new, seen));
        steps.extend(exempt_steps(new, seen, facts));
        Plan::new(steps)
    }
}

/// The downloads of lists that are no longer chosen, removed, so wickd
/// does not read them again at every look (round-4 research RQ-H4: look
/// answers are kept whole). Low impact: nothing reads a list that is not
/// chosen.
fn forget_unchosen(s: &Settings, seen: &Seen) -> Vec<Step> {
    CATALOGUE
        .iter()
        .filter(|l| !s.chose(l) && seen.fetched(l.id).is_some())
        .map(|l| Step::new(format!("Remove the download of {}, which is no longer chosen", l.title)).run(Command::remove_file(l.download)))
        .collect()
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
    let Some(home) = &facts.home.bridge else { return Vec::new() };
    let mut inside = vec![home.clone()];
    for other in &facts.others {
        if !inside.contains(&other.bridge) {
            inside.push(other.bridge.clone());
        }
    }
    inside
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
    }
    problems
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
    CATALOGUE.iter().any(|l| s.chose(l) && seen.fetched(l.id).is_none())
}

/// The step that writes (or removes) the wildcard drop-in and restarts the
/// home network, and every other shared network (each one's dnsmasq reads
/// the drop-in, and only when it starts), so dnsmasq reads it; with
/// `folders`, it also turns on wick's shared folders, so each network
/// restarts once.
fn wildcard_step(below: &[&str], counting: bool, facts: &Facts, folders: bool) -> Step {
    let home: &SharedHome = &facts.home;
    let networks = dnsmasq::networks_words(&facts.others);
    let says = match (below.is_empty(), counting) {
        (true, false) => format!("Stop blocking names with everything under them, and restart {networks} ({})", home.profile),
        (true, true) => format!("Keep dnsmasq's diary of every question for counting, and restart {networks} ({})", home.profile),
        (false, _) => {
            format!(
                "Block {} names and everything under them, and restart {networks} ({}) so dnsmasq reads them",
                below.len(),
                home.profile
            )
        }
    };
    let mut step = Step::new(says);
    if folders {
        for command in dnsmasq::folder_commands() {
            step = step.run(command);
        }
    }
    step = if below.is_empty() && !counting {
        step.run(Command::remove_file(WILDCARD_FILE))
    } else {
        step.run(Command::write_file(WILDCARD_FILE, wildcard_text(below, counting)))
    };
    let restarts = dnsmasq::restart_every_network(home, &facts.others);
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

/// The names from the chosen wildcard lists ([`Matches::AndBelow`]), each
/// blocking everything under it: less any that is under an allowed name,
/// or that would cover an allowed name or something the router needs.
/// Sorted, each once.
fn blocked_below<'a>(s: &'a Settings, seen: &'a Seen, dot_names: &[DomainName]) -> Vec<&'a str> {
    let wildcard = CATALOGUE.iter().filter(|l| s.chose(l) && l.matches == Matches::AndBelow);
    let mut names: Vec<&str> = wildcard.filter_map(|l| seen.fetched(l.id)).flat_map(|f: &Fetched| f.names.lines()).collect();
    names.sort_unstable();
    names.dedup();
    // Every name here came through DomainName (read_list), so the checks
    // are plain text, with the router's needs read once.
    let needed = needed_names(dot_names);
    names.retain(|name| {
        let near = |other: &str| within(name, other) || within(other, name);
        !s.allow.iter().any(|allowed| near(allowed.as_str())) && !needed.iter().any(|n| near(n))
    });
    names
}

/// The wildcard drop-in: a header, then `local=/<name>/<name>.../` lines
/// with [`NAMES_PER_LINE`] names each (dnsmasq(8): `--local` takes several
/// domains, each covering every name under it), and `log-queries` while
/// the owner counts. Every name came through [`DomainName`], so a line can
/// hold nothing else.
fn wildcard_text(names: &[&str], counting: bool) -> String {
    let mut text = String::from(
        "# Written by wick-router (blocklist). Each name and every name under it gets no answer; change the lists on the Blocklist page.\n",
    );
    if counting {
        text.push_str("# The owner counts what is turned away: dnsmasq writes every question to the system journal.\n");
        text.push_str(dnsmasq_log::LOG_QUERIES);
        text.push('\n');
    }
    for chunk in names.chunks(NAMES_PER_LINE) {
        text.push_str("local=/");
        for name in chunk {
            text.push_str(name);
            text.push('/');
        }
        text.push('\n');
    }
    text
}

/// The names to block exactly: every chosen hosts list's and your own,
/// less the allowed ones (and everything under them) and the router's own
/// needs. Sorted, each once.
fn blocked<'a>(s: &'a Settings, seen: &'a Seen, dot_names: &[DomainName]) -> Vec<&'a str> {
    let exact = CATALOGUE.iter().filter(|l| s.chose(l) && l.matches == Matches::Exactly);
    let lists = exact.filter_map(|l| seen.fetched(l.id)).flat_map(|f: &Fetched| f.names.lines());
    let mut names: Vec<&str> = lists.chain(s.block.iter().map(DomainName::as_str)).collect();
    names.sort_unstable();
    names.dedup();
    let needed = needed_names(dot_names);
    names.retain(|name| !s.allow.iter().any(|allowed| within(name, allowed.as_str())) && !needed.iter().any(|n| within(name, n)));
    names
}

/// One blocklist file: a header, then lines of `address` (`0.0.0.0` or
/// `::`) with [`NAMES_PER_LINE`] names each. Every name came through
/// [`DomainName`].
fn hosts_text(names: &[&str], address: &str) -> String {
    let mut text =
        String::from("# Written by wick-router (blocklist). Each name is answered with nothing; change the lists on the Blocklist page.\n");
    for chunk in names.chunks(NAMES_PER_LINE) {
        text.push_str(address);
        for name in chunk {
            text.push(' ');
            text.push_str(name);
        }
        text.push('\n');
    }
    text
}

/// The size and a 64-bit FNV-1a hash of a text: enough to tell whether the
/// blocklist file would change, without keeping megabytes in memory. Not a
/// security check: a collision only means one rewrite is skipped, and the
/// live file is root's; nothing trusts this number to prove anything.
fn fingerprint(text: &str) -> (usize, u64) {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let hash = text.bytes().fold(OFFSET, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(PRIME));
    (text.len(), hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    #[test]
    fn an_unreadable_blocklist_file_is_not_known_never_off_and_nothing_is_planned() {
        let board = |way: &WayAbout, look: &Look| {
            if look == &Look::file(HOSTS_FILE) {
                return Answer::Failed("Permission denied".into());
            }
            Simulated::new().look(way, look)
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        let page = concept.page().labels().join("\n");
        assert!(page.contains("not known: the blocklist's files could not be read") && !page.contains("off: no list is in use"), "{page}");
        let proposal = concept.propose(&[("block".to_string(), "ads.example.com".to_string())]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("what is blocked now is not known")), "{:?}", proposal.problems());
    }

    /// A small list in StevenBlack's shape (synthetic: the board has not
    /// fetched one). It holds a name the router needs.
    const STEVENBLACK: &str = "# Title: StevenBlack/hosts\n127.0.0.1 localhost\n0.0.0.0 ads.example.com\n0.0.0.0 tracker.example.net\n0.0.0.0 ntp.ubuntu.com\n0.0.0.0 cdn.ads.example.org\n";

    /// The board, with wick's folders on and StevenBlack downloaded
    /// (synthetic answers on top of the recordings).
    fn downloaded(live: Option<[String; 2]>) -> Concept {
        with_download(STEVENBLACK.into(), live)
    }

    /// Both hosts files as the way writes them for these names.
    fn both_files(names: &[&str]) -> [String; 2] {
        HOSTS_FILES.map(|(_, address)| hosts_text(names, address))
    }

    fn with_download(download: String, live: Option<[String; 2]>) -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == "/var/lib/wick-blocklist/stevenblack.download" => Answer::Text(download.clone()),
            Look::File { path } if path == HOSTS_FILE => live.clone().map_or(Answer::NoSuchFile, |[four, _]| Answer::Text(four)),
            Look::File { path } if path == HOSTS6_FILE => live.clone().map_or(Answer::NoSuchFile, |[_, six]| Answer::Text(six)),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    #[test]
    fn nothing_is_on_by_default() {
        let concept = adopted();
        assert!(concept.settings().contains("\"lists\": []"));
        assert!(concept.page().labels().join("\n").contains("off: no list is in use"));
        assert!(propose(&concept, &[]).plan().is_empty());
    }

    #[test]
    fn choosing_a_list_first_fetches_it_with_fixed_options_at_low_impact() {
        let proposal = propose(&adopted(), &[("list_stevenblack", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(
            step.commands[0].shown(),
            "curl --disable --proto =https --tlsv1.2 --fail --silent --show-error --create-dirs --max-filesize 4194304 --max-time 15 --output /var/lib/wick-blocklist/stevenblack.download https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts"
        );
        assert_eq!(step.undo[0].shown(), "remove /var/lib/wick-blocklist/stevenblack.download");
        assert_eq!(proposal.plan().steps.len(), 1, "the list is used with the next Apply, once it was read and checked");
        assert_eq!(step.impact(), Impact::Low, "the fetch itself");
        let small = propose(&adopted(), &[("list_oisd_small", "on")]);
        assert!(small.is_ready() && small.impact() == Impact::Low, "a list that fits the default is low impact: {:?}", small.problems());
    }

    #[test]
    fn a_downloaded_list_is_written_without_the_routers_needs_and_the_allowed_names() {
        let proposal =
            propose(&downloaded(None), &[("list_stevenblack", "on"), ("allow", "ads.example.org"), ("block", "mine.example.com")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.plan().steps.len(), 1, "the folders are on already");
        let file = proposal.plan().steps[0].commands[0].shown();
        let six = proposal.plan().steps[0].commands[1].shown();
        assert!(file.contains("\n0.0.0.0 ads.example.com mine.example.com tracker.example.net\n"), "{file}");
        assert!(
            six.starts_with(&format!("write {HOSTS6_FILE}")) && six.contains("\n:: ads.example.com mine.example.com tracker.example.net\n"),
            "{six}"
        );
        assert!(
            !file.contains("ntp.ubuntu.com") && !file.contains("cdn.ads.example.org"),
            "needs and allowed names (with what is under them) never appear"
        );
        assert_eq!(proposal.impact(), Impact::High, "your own names are advanced: an agent's change waits for the owner (SEC-1)");
        let lists_only = propose(&downloaded(None), &[("list_stevenblack", "on")]);
        assert_eq!(lists_only.impact(), Impact::Low, "dnsmasq re-reads the file; nobody drops");
    }

    /// Round-4 SEC-1: an agent may refresh the lists by itself, but a name
    /// blocked for everyone, a name let through, or the exact names removed
    /// waits for the owner.
    #[test]
    fn blocking_or_allowing_a_name_is_high_impact_and_a_refresh_stays_low() {
        let live = both_files(&["ads.example.com", "cdn.ads.example.org", "tracker.example.net"]);
        let concept = downloaded(Some(live));
        for typed in [
            &[("list_stevenblack", "on"), ("block", "accounts.example.com")][..],
            &[("list_stevenblack", "on"), ("allow", "tracker.example.net")][..],
        ] {
            let proposal = propose(&concept, typed);
            assert!(proposal.is_ready(), "{:?}", proposal.problems());
            assert_eq!(proposal.impact(), Impact::High, "{typed:?}");
        }
        let mut own = downloaded(Some(both_files(&["ads.example.com"])));
        let blocked = propose(&own, &[("block", "ads.example.com")]);
        let loaded = own.load(blocked.settings());
        assert!(loaded.is_ok(), "{loaded:?}");
        let removed = propose(&own, &[("block", "")]);
        assert!(removed.plan().steps.iter().any(|s| s.says.starts_with("Stop blocking")), "{:?}", removed.plan());
        assert_eq!(removed.impact(), Impact::High, "removing the exact names waits for the owner");
        let refresh = propose(&downloaded(Some(both_files(&["ads.example.com"]))), &[("list_stevenblack", "on"), ("use_downloaded", "on")]);
        assert_eq!(refresh.impact(), Impact::Low, "a schedule's same-shape refresh");
    }

    /// A small list in OISD's wildcard shape (synthetic): each name stands
    /// for itself and everything under it. `ubuntu.com` would cover the
    /// router's time and update servers.
    const OISD: &str = "# Title: oisd small\ntracker.example\nads.example.org\nubuntu.com\ncdn.allowed.example\nallowed.example\n";

    /// The board with OISD downloaded, and the wildcard drop-in as given.
    fn wildcard(live: Option<String>) -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == "/var/lib/wick-blocklist/oisd-small.download" => Answer::Text(OISD.into()),
            Look::File { path } if path == WILDCARD_FILE => live.clone().map_or(Answer::NoSuchFile, Answer::Text),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    #[test]
    fn a_wildcard_list_blocks_each_name_and_everything_under_it_and_restarts_the_home_network() {
        let proposal = propose(&wildcard(None), &[("list_oisd_small", "on"), ("allow", "cdn.allowed.example")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let commands: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert!(commands[0].starts_with(&format!("write {WILDCARD_FILE}")), "{}", commands[0]);
        assert!(commands[0].contains("\nlocal=/ads.example.org/tracker.example/\n"), "{}", commands[0]);
        assert!(!commands[0].contains("ubuntu.com"), "it would cover the router's time and update servers");
        assert!(!commands[0].contains("allowed.example/"), "the allowed name wins over a name above it, and one below it");
        assert_eq!(commands[1], "nmcli connection up wick-lan", "dnsmasq reads a drop-in only when it starts");
        assert_eq!(proposal.impact(), Impact::High, "every device drops for a few seconds");
        assert!(proposal.plan().steps.iter().all(|s| s.commands.iter().all(|c| !c.shown().contains(HOSTS_FILE))), "no exact names chosen");
        assert!(wildcard(None).page().labels().join("\n").contains("ubuntu.com"), "the page says which listed names the router keeps");
    }

    /// NW3-11: the guest network's dnsmasq reads the wildcard drop-in
    /// too, so a change restarts it as well.
    #[test]
    fn a_wildcard_change_restarts_the_guest_network_too() {
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == "/var/lib/wick-blocklist/oisd-small.download" => Answer::Text(OISD.into()),
            Look::File { path } if path == WILDCARD_FILE => Answer::NoSuchFile,
            _ => dnsmasq::with_guest_network(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        let proposal = propose(&concept, &[("list_oisd_small", "on")]);
        let step = &proposal.plan().steps[0];
        let restarts: Vec<String> = step.commands[1..].iter().map(Command::shown).collect();
        assert_eq!(
            restarts,
            ["nmcli connection up wick-lan", "nmcli connection up wick-net-guest", "systemctl restart hostapd@wlp3s0.service"]
        );
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("the home network and br-guest")), "{:?}", step.notice);
    }

    #[test]
    fn wildcard_names_already_in_place_restart_nothing() {
        let live = wildcard_text(&["ads.example.org", "allowed.example", "cdn.allowed.example", "tracker.example"], false);
        let concept = wildcard(Some(live));
        assert!(propose(&concept, &[("list_oisd_small", "on")]).plan().is_empty());
        let again = propose(&concept, &[("list_oisd_small", "on"), ("use_downloaded", "on")]);
        assert!(again.plan().is_empty(), "using the downloads again never restarts for names already in place");
        let off = propose(&concept, &[("list_oisd_small", "off")]);
        assert_eq!(off.plan().steps[0].commands[0].shown(), format!("remove {WILDCARD_FILE}"));
    }

    #[test]
    fn using_the_same_lists_again_runs_nothing() {
        let live = both_files(&["ads.example.com", "cdn.ads.example.org", "tracker.example.net"]);
        let proposal = propose(&downloaded(Some(live)), &[("list_stevenblack", "on")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty(), "{:?}", proposal.plan());
    }

    #[test]
    fn fetch_now_downloads_again_and_turning_every_list_off_removes_the_file() {
        let concept = downloaded(Some(both_files(&["ads.example.com"])));
        let proposal = propose(&concept, &[("list_stevenblack", "on"), ("fetch_now", "on")]);
        assert!(proposal.plan().steps[0].commands[0].shown().starts_with("curl --disable"));
        assert!(!proposal.settings().contains("fetch_now"), "the request is never stored");
        let off = propose(&concept, &[("list_stevenblack", "off")]);
        let removed: Vec<String> = off.plan().steps[0].commands.iter().map(Command::shown).collect();
        assert_eq!(removed, [format!("remove {HOSTS_FILE}"), format!("remove {HOSTS6_FILE}")]);
    }

    #[test]
    fn using_the_downloaded_lists_writes_the_file_even_when_it_looks_the_same() {
        let live = both_files(&["ads.example.com", "cdn.ads.example.org", "tracker.example.net"]);
        let concept = downloaded(Some(live));
        let proposal = propose(&concept, &[("list_stevenblack", "on"), ("use_downloaded", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.plan().steps.len(), 1);
        assert!(proposal.plan().steps[0].commands[0].shown().starts_with(&format!("write {HOSTS_FILE}")));
        assert_eq!(proposal.impact(), Impact::Low, "a schedule may run it at night");
        assert!(!proposal.settings().contains("use_downloaded"), "the request is never stored");
        let both = propose(&concept, &[("list_stevenblack", "on"), ("use_downloaded", "on"), ("fetch_now", "on")]);
        assert!(both.problems().iter().any(|p| p.says.contains("one at a time")));
    }

    #[test]
    fn on_the_board_the_first_use_turns_the_folders_on_once() {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == "/var/lib/wick-blocklist/stevenblack.download" => Answer::Text(STEVENBLACK.into()),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        let proposal = propose(&concept, &[("list_stevenblack", "on")]);
        let impacts: Vec<Impact> = proposal.plan().steps.iter().map(|s| s.impact()).collect();
        assert_eq!(impacts, [Impact::High, Impact::Low]);
    }

    #[test]
    fn too_many_names_is_a_problem_before_anything_runs() {
        let big: String = (0..1001).map(|i| format!("0.0.0.0 n{i}.example.com\n")).collect();
        let proposal =
            propose(&with_download(big, None), &[("list_stevenblack", "on"), ("most_blocked_names", "1000"), ("block", "a.example.com")]);
        assert!(
            proposal.problems().iter().any(|p| p.says.contains("come to 1002 names; this page writes at most 1000")),
            "{:?}",
            proposal.problems()
        );
    }

    #[test]
    fn the_file_packs_names_and_reads_like_hosts() {
        let names: Vec<String> = (0..9).map(|i| format!("n{i}.example.com")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        for (_, address) in HOSTS_FILES {
            let entries = dnsmasq::parse_hosts(&hosts_text(&names, address));
            assert_eq!(entries.len(), 2, "eight names on the first line, one on the second");
            assert_eq!(entries.iter().map(|(_, n)| n.len()).sum::<usize>(), 9);
        }
    }

    #[test]
    fn every_catalogue_lists_download_is_declared_word_for_word() {
        for list in CATALOGUE {
            let proposal = propose(&adopted(), &[(list.key, "on")]);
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
    /// size it is used, with every file under wickd's limit for one file.
    #[test]
    fn with_the_defaults_every_offered_list_alone_is_fetched_and_then_used() {
        let limit = crate::machine::bytes_from_kib(crate::machine::ANSWER_LIMIT.default);
        for list in CATALOGUE {
            let fetch = propose(&adopted(), &[(list.key, "on")]);
            assert!(fetch.is_ready(), "{}: {:?}", list.id, fetch.problems());
            let download = usual_download(list);
            let board = Simulated::new();
            let answer = |way: &WayAbout, look: &Look| match look {
                Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
                Look::File { path } if path == list.download => Answer::Text(download.clone()),
                _ => board.look(way, look),
            };
            let mut concept = super::super::concept();
            concept.probe(&|thing| board.has(thing));
            concept.adopt(&mut { answer });
            concept.look(&mut { answer });
            let used = propose(&concept, &[(list.key, "on")]);
            assert!(used.is_ready() && !used.plan().is_empty(), "{}: {:?}", list.id, used.problems());
            for command in used.plan().steps.iter().flat_map(|s| &s.commands) {
                if let Command::WriteFile { path, content, .. } = command {
                    assert!(content.len() <= limit, "{}: {path} is {} bytes", list.id, content.len());
                }
            }
        }
    }

    /// Round-4 SEC-2: a list full of names under one the router needs is
    /// read in time that grows with its length, not its square, and only a
    /// few of those names are kept.
    #[test]
    fn a_list_full_of_names_the_router_needs_is_read_quickly_and_keeps_only_a_few() {
        let hostile: String = (0..200_000).map(|i| format!("0.0.0.0 h{i}.tailscale.com\n")).collect();
        let mut answers = Answers::default();
        answers.insert(Look::file(super::super::catalogue::STEVENBLACK.download), Answer::Text(hostile));
        let started = std::time::Instant::now();
        let (seen, _) = DnsmasqHosts.see(&Settings::default(), &Own::default(), &answers);
        let took = started.elapsed();
        // About 1 s in a debug build on the M4 Max run alone, most of it
        // reading the list, and a few seconds beside the other tests; the
        // square took 15 s in a release build at 160,000 names, minutes in
        // a debug one at 200,000. The bound leaves room for a busy machine,
        // not for a square.
        assert!(took < std::time::Duration::from_secs(10), "one look took {took:?}");
        assert_eq!((seen.kept.len(), seen.kept_count), (KEPT_SHOWN, 200_000));
        let page = super::super::draw_page(&Settings::default(), &seen).labels().join("\n");
        assert!(page.contains(", and 199980 more."), "{}", page.lines().find(|l| l.contains("Kept reachable")).unwrap_or_default());
    }

    /// The board with counting on: the wildcard drop-in already holds the
    /// diary switch and two wildcard names, and today's lines are the
    /// synthetic fixture.
    fn counting(top: bool) -> Concept {
        let board = Simulated::new();
        let live = wildcard_text(&["ads.example.org", "tracker.example"], true);
        let today = crate::programs::fixture("journalctl-dnsmasq-today.txt");
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == WILDCARD_FILE => Answer::Text(live.clone()),
            _ if look == &dnsmasq_log::today(20_000) => Answer::Text(today.clone()),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        let on = propose(&concept, &[("count_turned_away", "on"), ("top_names", if top { "on" } else { "off" })]);
        let loaded = concept.load(on.settings());
        assert!(loaded.is_ok(), "{loaded:?} {:?}", on.problems());
        concept.look(&mut { answer });
        concept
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
        let proposal = propose(&adopted(), &[("count_turned_away", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let written =
            step.commands.iter().map(Command::shown).find(|c| c.starts_with(&format!("write {WILDCARD_FILE}"))).unwrap_or_default();
        assert!(written.contains("\nlog-queries\n"), "{written}");
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("which device asked")), "{:?}", step.notice);
        assert_eq!(proposal.impact(), Impact::High);
        let today = adopted().metrics().into_iter().find(|m| m.id == "turned_away_today").map(|m| m.reading.text()).unwrap_or_default();
        assert!(today.starts_with("not known: counting is off"), "the count is never a zero while off: {today}");
    }

    #[test]
    fn an_exempt_device_skips_the_blocklist_through_this_jobs_own_table() {
        let proposal = propose(&adopted(), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9")]);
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
        let board = Simulated::new();
        let ruleset = serde_json::json!({ "nftables": [ { "table": { "family": "inet", "name": "wick_blocklist" } } ] }).to_string();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == EXEMPT_TABLE.file => Answer::Text(file.clone()),
            _ if look == &nft::ruleset() => Answer::Text(ruleset.clone()),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    /// Round-4 F-32: a pause sends every device's questions on to the
    /// owner's server only until a time, so blocking comes back by itself;
    /// "Block again now" ends it sooner; an agent's pause waits for the owner.
    #[test]
    fn a_pause_ends_by_itself_at_its_time_and_block_again_now_ends_it_sooner() {
        let now = stat::seconds_since_1970("2026-12-01T00:35:58Z").unwrap_or_default();
        let paused = propose(&adopted(), &[("exempt_server", "9.9.9.9"), ("pause", "5")]);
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
        let proposal = propose(&adopted(), &[("pause", "30")]);
        assert!(proposal.problems().iter().any(|p| p.setting.as_deref() == Some("pause")), "{:?}", proposal.problems());
    }

    /// Round-4 NET-2: the router can be the IPv6 name server too, so an
    /// exemption covers IPv6 when an IPv6 server is named, and says so when
    /// it is not.
    #[test]
    fn an_exemption_covers_ipv6_with_an_ipv6_server_and_says_so_without_one() {
        let both =
            propose(&adopted(), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9"), ("exempt_server_ipv6", "2620:fe::fe")]);
        assert!(both.is_ready(), "{:?}", both.problems());
        let shown: Vec<String> = both.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        let file = shown.iter().find(|c| c.starts_with("write /etc/wick/nftables/wick_blocklist.nft")).cloned().unwrap_or_default();
        assert!(file.contains("meta nfproto ipv6 udp dport 53 fib daddr type local dnat ip6 to 2620:fe::fe"), "{file}");
        assert!(file.contains("meta nfproto ipv6 tcp dport 53 fib daddr type local dnat ip6 to 2620:fe::fe"), "{file}");
        let four = propose(&adopted(), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9")]);
        let notices: Vec<&str> = four.plan().steps.iter().filter_map(|s| s.notice.as_deref()).collect();
        assert!(notices.iter().any(|n| n.contains("over IPv6 still get the lists")), "{notices:?}");
        let bad = propose(&adopted(), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "9.9.9.9"), ("exempt_server_ipv6", "fe80::1")]);
        assert!(bad.problems().iter().any(|p| p.setting.as_deref() == Some("exempt_server_ipv6")), "{:?}", bad.problems());
    }

    /// Round-4 NET-1: a server on the home network would answer the device
    /// from its own address, and the device drops that answer.
    #[test]
    fn an_exempt_name_server_at_home_is_refused() {
        let proposal = propose(&adopted(), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "10.77.0.5")]);
        let at_field =
            proposal.problems().iter().any(|p| p.setting.as_deref() == Some("exempt_server") && p.says.contains("on a home network"));
        assert!(at_field && !proposal.is_ready(), "{:?}", proposal.problems());
        let outside = propose(&adopted(), &[("exempt", "02:00:00:00:00:0d"), ("exempt_server", "10.78.0.5")]);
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
        let page = adopted().page().labels().join("\n");
        assert!(page.contains("forced DNS off") && page.contains("none running"), "{page}");
        assert!(page.contains("DNS over HTTPS travels on door 443"), "the DoH limit is said plainly: {page}");
    }

    #[test]
    fn turning_a_list_off_removes_its_download_so_it_is_not_read_again() {
        let live = wildcard_text(&["ads.example.org", "allowed.example", "cdn.allowed.example", "tracker.example"], false);
        let off = propose(&wildcard(Some(live)), &[("list_oisd_small", "off")]);
        let shown: Vec<String> = off.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        assert!(shown.contains(&"remove /var/lib/wick-blocklist/oisd-small.download".to_string()), "{shown:?}");
        let step = off.plan().steps.iter().find(|s| s.says.contains("no longer chosen")).unwrap_or_else(|| panic!("{shown:?}"));
        assert_eq!(step.impact(), Impact::Low);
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
        let before = rss_kib();
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } => match texts.iter().find(|(p, _)| p == path) {
                Some((_, text)) => Answer::Text(text.clone()),
                None => board.look(way, look),
            },
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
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
