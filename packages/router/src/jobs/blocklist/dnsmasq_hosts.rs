//! The one way to run the blocklist today: a hosts file of blocked names in
//! wick's shared dnsmasq folder, which NetworkManager's dnsmasq reads.
//!
//! The file is `/etc/wick/dnsmasq/hosts.d/blocklist`. Each blocked name is
//! answered with `0.0.0.0` (IPv4) and `::` (IPv6). dnsmasq(8), `--hostsdir`:
//! new or changed files there are read automatically and records of changed
//! or removed files dropped, so a new list, a name allowed or a list turned
//! off takes effect without restarting anything: nobody drops.
//!
//! A hosts line may hold several names after its address (hosts(5)); this
//! way writes [`NAMES_PER_LINE`] per line, which keeps a list of 80,000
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
//! own needs).
//!
//! What is read: the shared home network and wick's drop-in (the folders
//! must be on), each chosen list's download in `/var/lib/wick-blocklist/`,
//! the blocklist file now, and name lookup's DNS-over-TLS file (its servers
//! are never blocked).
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

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{
    covers_router_needs, read_list, router_needs, Blocklist, Fetched, Matches, Seen, Settings, CATALOGUE, FETCH_TIME, LARGEST_DOWNLOAD,
    MOST_NAMES,
};
use super::{HAGEZI_LIGHT_URL, OISD_SMALL_URL, STEVENBLACK_URL};
use crate::net::DomainName;
use crate::programs::dnsmasq::{self, OtherNetwork, SharedHome};
use crate::programs::{hostapd, ip, iw, nmcli};

/// This job's file in wick's shared hosts folder: names blocked exactly.
const HOSTS_FILE: &str = "/etc/wick/dnsmasq/hosts.d/blocklist";

/// This job's drop-in: names blocked with everything under them.
const WILDCARD_FILE: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-blocklist.conf";

/// Name lookup's DNS-over-TLS file (another job's; read only, A23): the
/// names of its servers are never blocked.
const RESOLVED_FILE: &str = "/etc/systemd/resolved.conf.d/wick.conf";

/// How many names follow one address on a line of the blocklist file.
/// hosts(5) allows several; eight keeps the file small and the lines short.
const NAMES_PER_LINE: usize = 8;

/// The options every fetch uses, in the order the declaration lists them.
/// `--disable` must come first (curl(1): then no curlrc file is read);
/// `--proto =https` allows HTTPS and nothing else; `--fail` makes an HTTP
/// error a failed step; `--max-filesize` stops a download at the size cap
/// even while it runs (curl 8.4.0 and later; noble has 8.5.0).
const FETCH: [&str; 7] = ["--disable", "--proto", "=https", "--tlsv1.2", "--fail", "--silent", "--show-error"];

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
    ],
    changes: &[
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
                    "/var/lib/wick-blocklist/stevenblack.download",
                    STEVENBLACK_URL,
                ],
            },
            "downloads StevenBlack's list into a file nothing reads yet",
        ),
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
                    "/var/lib/wick-blocklist/oisd-small.download",
                    OISD_SMALL_URL,
                ],
            },
            "downloads OISD's small list into a file nothing reads yet",
        ),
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
                    "/var/lib/wick-blocklist/hagezi-light.download",
                    HAGEZI_LIGHT_URL,
                ],
            },
            "downloads Hagezi's Light list into a file nothing reads yet",
        ),
        Change::low(
            Allow::File { path: "/var/lib/wick-blocklist/*.download" },
            "removes a download nothing uses yet (when a fetch is undone)",
        ),
        Change::low(
            Allow::File { path: HOSTS_FILE },
            "writes the blocked names; dnsmasq re-reads them by itself and nobody drops (the router's own needs and your allowed names are never in it)",
        ),
        Change::high(
            Allow::File { path: WILDCARD_FILE },
            "writes the names blocked with everything under them; dnsmasq reads them when the home network restarts",
        ),
        dnsmasq::MAKE_HOSTS_DIR,
        dnsmasq::MAKE_DHCP_HOSTS_DIR,
        dnsmasq::WRITE_DROP_IN,
        nmcli::BRING_UP,
        hostapd::RESTART,
        dnsmasq::RESTART_POOL_UNIT,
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

/// What only this way needs: the shared home network, the blocklist file
/// as it is (only its size and a fingerprint: it can be megabytes), and
/// the DNS-over-TLS server names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub home: SharedHome,
    pub live: Option<(usize, u64)>,
    /// The wildcard drop-in as it is (size and fingerprint).
    pub wildcard_live: Option<(usize, u64)>,
    pub dot_names: Vec<DomainName>,
    /// The other shared networks: their dnsmasq reads the wildcard drop-in
    /// too, so a change restarts them as well (round-3 judging NW3-11).
    pub others: Vec<OtherNetwork>,
}

impl Way<Blocklist> for DnsmasqHosts {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = dnsmasq::shared_home_looks(own.profile());
        looks.extend([Look::file(HOSTS_FILE), Look::file(RESOLVED_FILE), Look::file(WILDCARD_FILE), dnsmasq::other_networks_look()]);
        looks.extend(CATALOGUE.iter().map(|list| Look::file(list.download)));
        looks
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let home = dnsmasq::see_shared_home(answers, own.profile());
        let mut seen = Seen {
            source: format!("wick's dnsmasq folder and the downloads in /var/lib/wick-blocklist (profile {})", own.profile()),
            notes: home.notes.clone(),
            ..Seen::default()
        };
        let mut facts = Facts { home, ..Facts::default() };
        match dnsmasq::see_other_networks(answers) {
            Ok(others) => facts.others = others,
            Err(why) => seen.notes.push(format!("{why} A change to the wildcard lists restarts only the home network.")),
        }
        seen.files_read = true;
        match answers.get(&Look::file(HOSTS_FILE)) {
            Some(Answer::Text(text)) => {
                facts.live = Some(fingerprint(text));
                seen.blocking = Some(text.lines().filter(|l| l.starts_with("0.0.0.0 ")).map(|l| l.split_whitespace().count() - 1).sum());
            }
            Some(Answer::Failed(why)) => {
                seen.files_read = false;
                seen.notes.push(format!("{HOSTS_FILE} could not be read: {why}"));
            }
            _ => {}
        }
        match answers.get(&Look::file(WILDCARD_FILE)) {
            Some(Answer::Text(text)) => {
                facts.wildcard_live = Some(fingerprint(text));
                let below: usize =
                    text.lines().filter_map(|l| l.strip_prefix("local=/")).map(|l| l.split('/').filter(|n| !n.is_empty()).count()).sum();
                seen.blocking = Some(seen.blocking.unwrap_or(0) + below);
            }
            Some(Answer::Failed(why)) => {
                seen.files_read = false;
                seen.notes.push(format!("{WILDCARD_FILE} could not be read: {why}"));
            }
            _ => {}
        }
        if let Some(text) = answers.text(&Look::file(RESOLVED_FILE)) {
            facts.dot_names = text
                .lines()
                .filter_map(|l| l.trim().strip_prefix("DNS="))
                .flat_map(str::split_whitespace)
                .filter_map(|word| word.split_once('#').and_then(|(_, name)| DomainName::parse(name).ok()))
                .collect();
        }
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
            seen.fetched.push((list.id, fetched));
        }
        let mut kept: Vec<String> = Vec::new();
        for (id, fetched) in &seen.fetched {
            let below = CATALOGUE.iter().any(|l| l.id == *id && l.matches == Matches::AndBelow);
            for name in fetched.iter().flat_map(|f| f.names.lines()) {
                let needed = DomainName::parse(name).is_ok_and(|n| {
                    if below {
                        covers_router_needs(&n, &facts.dot_names)
                    } else {
                        router_needs(&n, &facts.dot_names)
                    }
                });
                if needed && !kept.iter().any(|k| k == name) {
                    kept.push(name.to_string());
                }
            }
        }
        seen.kept = kept;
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
                    Step::new(format!("Download {} (it is used with the next Apply)", list.title))
                        .run(Command::program_with("curl", args))
                        .undo(Command::remove_file(list.download))
                        .notice(format!(
                            "The router downloads the list from {}; that site learns the router's internet address.",
                            list.host
                        )),
                );
            }
            return Plan::new(steps);
        }
        let names = blocked(new, seen, &facts.dot_names);
        let below = blocked_below(new, seen, &facts.dot_names);
        let exact_changes = if names.is_empty() {
            facts.live.is_some()
        } else {
            new.use_downloaded || facts.live != Some(fingerprint(&hosts_text(&names)))
        };
        // Only a real change restarts the home network: "use the downloaded
        // lists" rewrites the exact names (low impact) every time, but never
        // restarts for wildcard names that are already in place.
        let wildcard_changes =
            if below.is_empty() { facts.wildcard_live.is_some() } else { facts.wildcard_live != Some(fingerprint(&wildcard_text(&below))) };
        let mut folders_on = facts.home.ready();
        if wildcard_changes {
            steps.push(wildcard_step(&below, facts, !folders_on && !names.is_empty()));
            folders_on = true;
        }
        if exact_changes && names.is_empty() {
            steps.push(Step::new("Stop blocking the exact names: remove them").run(Command::remove_file(HOSTS_FILE)));
        } else if exact_changes {
            if !folders_on {
                steps.push(dnsmasq::turn_on_folders(&facts.home));
            }
            steps.push(
                Step::new(format!("Answer {} blocked names with nothing (0.0.0.0 and ::)", names.len()))
                    .run(Command::write_file(HOSTS_FILE, hosts_text(&names))),
            );
        }
        Plan::new(steps)
    }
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
fn wildcard_step(below: &[&str], facts: &Facts, folders: bool) -> Step {
    let home: &SharedHome = &facts.home;
    let networks = dnsmasq::networks_words(&facts.others);
    let says = if below.is_empty() {
        format!("Stop blocking names with everything under them, and restart {networks} ({})", home.profile)
    } else {
        format!("Block {} names and everything under them, and restart {networks} ({}) so dnsmasq reads them", below.len(), home.profile)
    };
    let mut step = Step::new(says);
    if folders {
        for command in dnsmasq::folder_commands() {
            step = step.run(command);
        }
    }
    step = if below.is_empty() {
        step.run(Command::remove_file(WILDCARD_FILE))
    } else {
        step.run(Command::write_file(WILDCARD_FILE, wildcard_text(below)))
    };
    let restarts = dnsmasq::restart_every_network(home, &facts.others);
    for command in &restarts {
        step = step.run(command.clone());
    }
    for command in restarts {
        step = step.undo(command);
    }
    step.notice(format!("Every device on {networks} drops for a few seconds while its dnsmasq restarts to read the wildcard names, and Wi-Fi devices too, because the access point is restarted to rejoin its bridge."))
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
    names.retain(|name| match DomainName::parse(name) {
        Ok(name) => {
            let near_allowed = s.allow.iter().any(|allowed| name.is_within(allowed) || allowed.is_within(&name));
            !near_allowed && !covers_router_needs(&name, dot_names)
        }
        Err(_) => false,
    });
    names
}

/// The wildcard drop-in: a header, then `local=/<name>/<name>.../` lines
/// with [`NAMES_PER_LINE`] names each (dnsmasq(8): `--local` takes several
/// domains, each covering every name under it). Every name came through
/// [`DomainName`], so a line can hold nothing else.
fn wildcard_text(names: &[&str]) -> String {
    let mut text = String::from(
        "# Written by wick-router (blocklist). Each name and every name under it gets no answer; change the lists on the Blocklist page.\n",
    );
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
    names.retain(|name| match DomainName::parse(name) {
        Ok(name) => !s.allow.iter().any(|allowed| name.is_within(allowed)) && !router_needs(&name, dot_names),
        Err(_) => false,
    });
    names
}

/// The blocklist file: a header, then `0.0.0.0` lines and `::` lines with
/// [`NAMES_PER_LINE`] names each. Every name came through [`DomainName`].
fn hosts_text(names: &[&str]) -> String {
    let mut text =
        String::from("# Written by wick-router (blocklist). Each name is answered with nothing; change the lists on the Blocklist page.\n");
    for address in ["0.0.0.0", "::"] {
        for chunk in names.chunks(NAMES_PER_LINE) {
            text.push_str(address);
            for name in chunk {
                text.push(' ');
                text.push_str(name);
            }
            text.push('\n');
        }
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
    fn downloaded(live: Option<String>) -> Concept {
        with_download(STEVENBLACK.into(), live)
    }

    fn with_download(download: String, live: Option<String>) -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == "/var/lib/wick-blocklist/stevenblack.download" => Answer::Text(download.clone()),
            Look::File { path } if path == HOSTS_FILE => live.clone().map_or(Answer::NoSuchFile, Answer::Text),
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
        assert_eq!(proposal.impact(), Impact::Low);
    }

    #[test]
    fn a_downloaded_list_is_written_without_the_routers_needs_and_the_allowed_names() {
        let proposal =
            propose(&downloaded(None), &[("list_stevenblack", "on"), ("allow", "ads.example.org"), ("block", "mine.example.com")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.plan().steps.len(), 1, "the folders are on already");
        let file = proposal.plan().steps[0].commands[0].shown();
        assert!(
            file.contains(
                "\n0.0.0.0 ads.example.com mine.example.com tracker.example.net\n:: ads.example.com mine.example.com tracker.example.net\n"
            ),
            "{file}"
        );
        assert!(
            !file.contains("ntp.ubuntu.com") && !file.contains("cdn.ads.example.org"),
            "needs and allowed names (with what is under them) never appear"
        );
        assert_eq!(proposal.impact(), Impact::Low, "dnsmasq re-reads the file; nobody drops");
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
        let live = wildcard_text(&["ads.example.org", "allowed.example", "cdn.allowed.example", "tracker.example"]);
        let concept = wildcard(Some(live));
        assert!(propose(&concept, &[("list_oisd_small", "on")]).plan().is_empty());
        let again = propose(&concept, &[("list_oisd_small", "on"), ("use_downloaded", "on")]);
        assert!(again.plan().is_empty(), "using the downloads again never restarts for names already in place");
        let off = propose(&concept, &[("list_oisd_small", "off")]);
        assert_eq!(off.plan().steps[0].commands[0].shown(), format!("remove {WILDCARD_FILE}"));
    }

    #[test]
    fn using_the_same_lists_again_runs_nothing() {
        let live = hosts_text(&["ads.example.com", "cdn.ads.example.org", "tracker.example.net"]);
        let proposal = propose(&downloaded(Some(live)), &[("list_stevenblack", "on")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty(), "{:?}", proposal.plan());
    }

    #[test]
    fn fetch_now_downloads_again_and_turning_every_list_off_removes_the_file() {
        let concept = downloaded(Some("# x\n0.0.0.0 ads.example.com\n".into()));
        let proposal = propose(&concept, &[("list_stevenblack", "on"), ("fetch_now", "on")]);
        assert!(proposal.plan().steps[0].commands[0].shown().starts_with("curl --disable"));
        assert!(!proposal.settings().contains("fetch_now"), "the request is never stored");
        let off = propose(&concept, &[("list_stevenblack", "off")]);
        assert_eq!(off.plan().steps[0].commands[0].shown(), format!("remove {HOSTS_FILE}"));
    }

    #[test]
    fn using_the_downloaded_lists_writes_the_file_even_when_it_looks_the_same() {
        let live = hosts_text(&["ads.example.com", "cdn.ads.example.org", "tracker.example.net"]);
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
        let text = hosts_text(&names);
        let entries = dnsmasq::parse_hosts(&text);
        assert_eq!(entries.len(), 4, "two lines for each address");
        assert_eq!(entries.iter().map(|(_, n)| n.len()).sum::<usize>(), 18);
    }
}
