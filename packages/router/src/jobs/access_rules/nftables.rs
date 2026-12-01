//! The nftables way of keeping devices off the internet: wick's own table,
//! `table inet wick_access`.
//!
//! What it reads: the running ruleset and its own file (where its table
//! stands), the boot file, the router's clock (`timedatectl show`: is it set,
//! which time zone; and, when the zone is not UTC, `date +%z`: how far it
//! is from UTC now), the neighbour table (`ip -j neigh`: which devices are
//! online, and the hardware address behind each address), and who is
//! talking to an admin door right now (`ss`), so the plan can say when a rule
//! names the owner's own device.
//!
//! What it writes: `/etc/wick/nftables/wick_access.nft`, one `forward`
//! chain (policy accept: it only ever turns traffic away) with one rule per
//! rule and window piece, its days the kernel's (UTC on a router whose
//! battery clock keeps UTC) and its times the router's (see the job's
//! header, "Time zones"):
//!
//! ```text
//! ether saddr 02:00:00:00:00:0e meta day { "Sunday", ... } meta hour "21:00:00"-"23:59:59" reject with icmpx admin-prohibited
//! ```
//!
//! Matching the source hardware address covers IPv4 and IPv6 alike, and
//! every packet the device sends through the router, so conversations it
//! had open stop too. Packets to the router itself (input) and between
//! devices on the same network (bridged) never pass this chain.
//!
//! Sites kept from one device: for each line, two sets that forget an
//! address after a while (`set site_<name>_v4 { type ipv4_addr; flags
//! timeout; timeout 86400s; }`, and `_v6`), a rule
//! `ether saddr <MAC> ip daddr @site_<name>_v4 reject ...` for each family,
//! and this job's own drop-in for the home network's dnsmasq,
//! `/etc/NetworkManager/dnsmasq-shared.d/wick-access.conf`, with one line a
//! device: `nftset=/example.com/video.example/4#inet#wick_access#site_<name>_v4,6#inet#wick_access#site_<name>_v6`
//! (dnsmasq(8), `--nftset`: the addresses it answers for those domains, and
//! every name under them, go into the sets). dnsmasq reads drop-ins only
//! when it starts, so a change there restarts a network: only the one each
//! named device was last seen on (the neighbour table), the home network
//! for a device not seen (round-3 judging NW3-20). The drop-in names sites
//! and sets only, never a device, so moving a line to another device,
//! changing a window or a rule never restarts anything. NetworkManager
//! starts its dnsmasq only with the network, so a new site still drops
//! every device on that network for a few seconds; only a dnsmasq of
//! wick's own could restart alone.
//!
//! When some rule has a time window, the file also says which offset from
//! UTC it was written for (`# windows for offset +0100`), so the page can
//! tell when daylight saving made the windows an hour off.
//!
//! What Apply does: check a scratch copy with `nft -c -f`, load the file with
//! `nft -f` (one transaction, only this table); then, when the sites'
//! drop-in changes, write it and restart the networks of the devices it
//! is for (each one's dnsmasq reads it at start; the access points are
//! restarted to rejoin their bridges). Sites need a dnsmasq built with
//! `nftset` (`dnsmasq --version`): one without it would refuse the line
//! and stop. No rules and no sites: the table and its file are removed, and
//! the drop-in too. Every step is high impact: a rule cuts a device off.

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{clocks, notices, AccessRules, Clocks, Seen, Settings, SITE_SECONDS};
use crate::clock::UtcOffset;
use crate::net::{mac_text, parse_mac};
use crate::networks::{self, OtherNetwork};
use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::dnsmasq_build::{self, Build};
use crate::programs::nft::{self, NewChain, OwnTable, TableState};
use crate::programs::{date, hostapd, ip, iw, nmcli, ss, timedatectl};

/// This job's drop-in for the home network's dnsmasq: the sites' nftset
/// lines. Its own file, named exactly (one job never writes another's).
pub const SITES_FILE: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-access.conf";

/// The line in the table's file that says which offset its windows were
/// written for (`# windows for offset +0100`).
const OFFSET_LINE: &str = "# windows for offset ";

pub const TABLE: OwnTable =
    OwnTable { name: "wick_access", file: "/etc/wick/nftables/wick_access.nft", check_file: "/etc/wick/nftables/wick_access.check" };

pub const WAY: WayAbout = WayAbout {
    job: "access-rules",
    id: "nftables",
    title: "nftables: wick's own table",
    trade_off: "The kernel enforces the rules by itself, even while wickd is stopped, for IPv4 and IPv6 alike; a device that changes its hardware address escapes its rule, and times follow the router's clock and time zone.",
    reads: &[
        dnsmasq::READ_POOL_UNIT,
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        timedatectl::READ_SHOW,
        date::READ_UTC_OFFSET,
        ip::READ_NEIGHBOURS,
        ss::READ_SOCKETS,
        nmcli::READ_PROFILE,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_DROP_IN,
        networks::READ_NETWORK_LIST,
        dnsmasq_build::READ_VERSION,
    ],
    changes: &[
        Change::low(Allow::File { path: TABLE.check_file }, "writes the new rules to a scratch copy that nothing loads"),
        Change::low(Allow::Program { program: "nft", args: &["-c", "-f", TABLE.check_file] }, "checks the scratch copy without loading it; changes nothing"),
        Change::high(Allow::File { path: TABLE.file }, "writes the access rules, which load again at boot"),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", TABLE.file] },
            "replaces the access rules in one step: the devices named lose the internet in their windows",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["destroy", "table", "inet", TABLE.name] },
            "removes every access rule: every device may use the internet again",
        ),
        Change::high(
            Allow::File { path: SITES_FILE },
            "tells the home network's dnsmasq which sites' addresses to put in each device's set; read when the home network restarts",
        ),
        nmcli::BRING_UP,
        hostapd::RESTART,
        dnsmasq::RESTART_POOL_UNIT,
    ],
    needs: &[Need { thing: Thing::Program("nft"), why: "loads and reads the firewall's tables", install: "apt install nftables" }],
    source: file!(),
};

pub struct Nftables;

/// What only this way knows: its own table's state, the shared home
/// network (for the sites' drop-in), and that drop-in as it is now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub table: TableState,
    pub home: SharedHome,
    /// The sites' drop-in now: `Some(None)` when there is none, `None`
    /// when it could not be read.
    pub sites_file: Option<Option<String>>,
    /// The other shared networks (the guest's, each VLAN network's).
    pub others: Vec<OtherNetwork>,
    /// Which network each device was last seen on: its hardware address
    /// and the interface of its neighbour entry (`ip -j neigh`).
    pub seen_on: Vec<(String, String)>,
    /// What `dnsmasq --version` says it was built with.
    pub build: Option<Build>,
}

impl Way<AccessRules> for Nftables {
    type Own = ();
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = nft::table_looks(&TABLE);
        looks.extend([
            timedatectl::show(),
            ip::neighbours(),
            ss::sockets(),
            Look::file(SITES_FILE),
            networks::other_networks_look(),
            dnsmasq_build::version(),
        ]);
        looks.extend(dnsmasq::shared_home_looks(dnsmasq::DEFAULT_PROFILE));
        // Second round: a router that does not keep UTC also says how far
        // from UTC it is now.
        if seen.clock.as_ref().is_some_and(|c| !c.is_utc()) {
            looks.push(date::utc_offset());
        }
        looks
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let table = nft::see_table(&TABLE, answers);
        let mut seen = Seen {
            source: "nft -j list ruleset, timedatectl show, ip -j neigh, ss, the rules' own file and the sites' drop-in".into(),
            ruleset: table.ruleset.clone(),
            running: table.running(),
            drift: table.drift.clone(),
            at_boot: table.at_boot,
            notes: table.notes.clone(),
            written_for: table.file.as_deref().and_then(written_for),
            ..Seen::default()
        };
        let sites_file = match answers.get(&Look::file(SITES_FILE)) {
            Some(Answer::Text(text)) => Some(Some(text.clone())),
            Some(Answer::NoSuchFile) => Some(None),
            Some(Answer::Failed(why)) => {
                seen.notes.push(format!("{SITES_FILE} could not be read: {why}"));
                None
            }
            None => None,
        };
        let others = networks::see_other_networks(answers).unwrap_or_else(|why| {
            seen.notes.push(format!("{why} A change to the sites restarts the home network."));
            Vec::new()
        });
        let build = answers.text(&dnsmasq_build::version()).and_then(|text| dnsmasq_build::parse_version(text).ok());
        let home = dnsmasq::see_shared_home(answers, dnsmasq::DEFAULT_PROFILE);
        let mut facts = Facts { table, home, sites_file, others, build, ..Facts::default() };
        match answers.get(&timedatectl::show()) {
            Some(Answer::Text(text)) => match timedatectl::parse_show(text) {
                Ok(clock) => seen.clock = Some(clock),
                Err(why) => seen.notes.push(format!("The router's clock could not be read: {why}")),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("The router's clock could not be read: {why}")),
            _ => {}
        }
        match answers.get(&date::utc_offset()) {
            Some(Answer::Text(text)) => seen.utc_offset = date::parse_utc_offset(text),
            Some(Answer::Failed(why)) => seen.notes.push(format!("The router's offset from UTC could not be read: {why}")),
            _ => {}
        }
        let neighbours = match answers.text(&ip::neighbours()).map(ip::parse_neighbours) {
            Some(Ok(list)) => {
                seen.neighbours_read = true;
                list
            }
            Some(Err(why)) => {
                seen.notes.push(why);
                Vec::new()
            }
            None => Vec::new(),
        };
        let mac_of = |address: &str| {
            neighbours.iter().find(|n| n.dst == address).and_then(|n| n.lladdr.as_deref()).and_then(parse_mac).map(mac_text)
        };
        for n in &neighbours {
            let failed = n.state.iter().any(|s| s == "FAILED" || s == "INCOMPLETE");
            if let (false, Some(mac)) = (failed, n.lladdr.as_deref().and_then(parse_mac)) {
                seen.online.push((mac_text(mac), n.dst.clone()));
                facts.seen_on.push((mac_text(mac), n.dev.clone()));
            }
        }
        if let Some(text) = answers.text(&ss::sockets()) {
            seen.sockets_read = true;
            let sockets = ss::parse_sockets(text);
            let doors = ss::admin_doors(&sockets);
            for talk in ss::admin_conversations(&sockets, &doors) {
                if let Some(mac) = talk.peer.and_then(|p| mac_of(&p.to_string())) {
                    if !seen.admins.contains(&mac) {
                        seen.admins.push(mac);
                    }
                }
            }
        }
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.running
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems = nft::plan_problems(&TABLE, &facts.table);
        let wanted = sites_text(new);
        if facts.sites_file.is_none() {
            problems.push(Problem::about(
                "sites",
                format!("{SITES_FILE} could not be read, so whether it would change is not known. Nothing can be planned until it can."),
            ));
        } else if wanted.is_some() || facts.sites_file.as_ref().is_some_and(Option::is_some) {
            problems.extend(facts.home.problem().map(|why| Problem::about("sites", why)));
        }
        if wanted.is_some() && facts.sites_file.as_ref().is_some_and(|now| *now != wanted) {
            problems.extend(nftset_problem(facts.build.as_ref()));
        }
        problems
    }

    fn plan(&self, old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Plan {
        let mut steps = if new.rules.is_empty() && new.sites.is_empty() {
            nft::plan_unload(
                &TABLE,
                &facts.table,
                "Remove every access rule: the rules' table and its file",
                "Every device may use the internet again.",
            )
            .steps
        } else {
            let text = nft::table_text(&TABLE, "Access rules", &body(new, clocks(seen).unwrap_or(Clocks::UTC)));
            let mut notice =
                String::from("A device in a rule loses the internet at once during its window, conversations it had open included.");
            for said in notices(new, seen) {
                notice.push(' ');
                notice.push_str(&said);
            }
            nft::plan_load(&TABLE, &facts.table, &text, "Load the access rules (one step)", &notice).steps
        };
        steps.extend(sites_step(old, new, facts));
        Plan::new(steps)
    }
}

/// The offset a table's file says its windows were written for.
fn written_for(file: &str) -> Option<UtcOffset> {
    file.lines().find_map(|l| l.trim().strip_prefix(OFFSET_LINE)).and_then(|o| UtcOffset::parse(o.trim()))
}

/// `+0100`: an offset as `date +%z` prints it.
fn offset_word(offset: UtcOffset) -> String {
    let minutes = offset.minutes();
    format!("{}{:02}{:02}", if minutes < 0 { '-' } else { '+' }, minutes.abs() / 60, minutes.abs() % 60)
}

/// The sites' drop-in, or `None` when no device has sites. Every site is a
/// checked [`crate::net::DomainName`] and every set name comes from a
/// [`crate::firewall::Label`], so a line can hold nothing else.
pub fn sites_text(s: &Settings) -> Option<String> {
    if s.sites.is_empty() {
        return None;
    }
    let mut text = String::from(
        "# Written by wick-router (access rules). The addresses these sites answer with go into each device's set; change them on the Access rules page.\n",
    );
    for line in &s.sites {
        let sites: Vec<&str> = line.sites.iter().map(crate::net::DomainName::as_str).collect();
        text.push_str(&format!(
            "nftset=/{}/4#inet#{table}#{},6#inet#{table}#{}\n",
            sites.join("/"),
            line.set(false),
            line.set(true),
            table = TABLE.name
        ));
    }
    Some(text)
}

/// Why sites cannot be written for this dnsmasq, if they cannot: it was
/// built without `nftset`, and would refuse the drop-in's lines and stop
/// at its next start, taking the network's addresses and names with it;
/// or its build could not be read.
fn nftset_problem(build: Option<&Build>) -> Option<Problem> {
    match build {
        Some(build) if build.has("nftset") => None,
        Some(build) => Some(Problem::about(
            "sites",
            format!("dnsmasq {} was built without nftset, so it would refuse the sites' lines and stop at its next start.", build.version),
        )),
        None => Some(Problem::about(
            "sites",
            "dnsmasq --version could not be read, so it is not known whether this dnsmasq can fill the sites' sets (nftset).",
        )),
    }
}

/// The networks whose dnsmasq must read the sites again (round-3 judging
/// NW3-20): the ones the devices of the old and new site lines were last
/// seen on. A device not seen is taken to be at home. Returns whether the
/// home network is one of them, and the other networks that are.
fn networks_for_sites(old: &Settings, new: &Settings, facts: &Facts) -> (bool, Vec<OtherNetwork>) {
    let home_bridge = facts.home.bridge.as_deref();
    let mut home = false;
    let mut others: Vec<OtherNetwork> = Vec::new();
    for device in old.sites.iter().chain(&new.sites).map(|line| mac_text(line.device.bytes())) {
        let bridges: Vec<&str> = facts.seen_on.iter().filter(|(mac, _)| *mac == device).map(|(_, dev)| dev.as_str()).collect();
        let other = facts.others.iter().find(|o| bridges.contains(&o.bridge.as_str()));
        match other {
            Some(other) if !bridges.iter().any(|b| Some(*b) == home_bridge) => {
                if !others.contains(other) {
                    others.push(other.clone());
                }
            }
            _ => home = true,
        }
    }
    (home, others)
}

/// The step that writes (or removes) the sites' drop-in and restarts the
/// networks of the devices it is for, so their dnsmasq reads it; none when
/// it would not change.
fn sites_step(old: &Settings, new: &Settings, facts: &Facts) -> Option<Step> {
    let wanted = sites_text(new);
    let now = facts.sites_file.clone()?;
    if wanted == now {
        return None;
    }
    let (home, others) = networks_for_sites(old, new, facts);
    let networks = networks::some_networks_words(home, &others);
    let mut step = match &wanted {
        Some(text) => {
            Step::new(format!("Tell the name server the sites to catch, and restart {networks}")).run(Command::write_file(SITES_FILE, text))
        }
        None => Step::new(format!("Stop catching sites, and restart {networks}")).run(Command::remove_file(SITES_FILE)),
    };
    let restarts = networks::restart_networks(home.then_some(&facts.home), &others);
    for command in &restarts {
        step = step.run(command.clone());
    }
    for command in restarts {
        step = step.undo(command);
    }
    Some(step.notice(format!(
        "Only {networks} restarts, the network of the devices named, so its dnsmasq reads the sites: every device on it drops for a few seconds, and Wi-Fi devices too, because the access point is restarted to rejoin its bridge. A site is caught from its next lookup. Moving a line to another device, or changing a window, never restarts anything."
    )))
}

/// The inside of `table inet wick_access`, with each window on the
/// kernel's days, and each device's sites as two sets that forget.
fn body(s: &Settings, clocks: Clocks) -> String {
    let mut text = String::new();
    if s.rules.iter().any(|r| r.window.is_some()) {
        text.push_str(&format!("\t{OFFSET_LINE}{}\n", offset_word(clocks.local)));
    }
    let seconds = s.tuning.get(&SITE_SECONDS);
    for line in &s.sites {
        for (ipv6, kind) in [(false, "ipv4_addr"), (true, "ipv6_addr")] {
            text.push_str(&format!("\tset {} {{\n\t\ttype {kind}\n\t\tflags timeout\n\t\ttimeout {seconds}s\n\t}}\n", line.set(ipv6)));
        }
    }
    let mut forward = NewChain::new("forward", "type filter hook forward priority filter; policy accept");
    for rule in &s.rules {
        let why = format!("access rule {}: off the internet", rule.name);
        match &rule.window {
            None => forward.rule(&format!("ether saddr {} reject with icmpx admin-prohibited", rule.device), &why),
            Some(window) => {
                for piece in window.nft_pieces(clocks) {
                    forward.rule(&format!("ether saddr {} {piece} reject with icmpx admin-prohibited", rule.device), &why);
                }
            }
        }
    }
    for line in &s.sites {
        for (ip, ipv6) in [("ip", false), ("ip6", true)] {
            forward.rule(
                &format!("ether saddr {} {ip} daddr @{} reject with icmpx admin-prohibited", line.device, line.set(ipv6)),
                &format!("sites {}: kept from this device", line.name),
            );
        }
    }
    text.push_str(&forward.text());
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Command, Impact, Proposal};

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, rules: &str) -> Proposal {
        concept.propose(&[("rules".to_string(), rules.to_string())])
    }

    fn file_of(proposal: &Proposal) -> String {
        let written = proposal.plan().steps.iter().flat_map(|s| &s.commands).find_map(|c| match c {
            Command::WriteFile { path, content, .. } if path == TABLE.file => Some(content.clone()),
            _ => None,
        });
        written.unwrap_or_default()
    }

    #[test]
    fn a_bedtime_rule_becomes_two_time_matched_rejects_and_is_high_impact() {
        let proposal = propose(&adopted(), "bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(text.contains("type filter hook forward priority filter; policy accept;"));
        assert!(text.contains(
            "ether saddr 02:00:00:00:00:0e meta day { \"Monday\", \"Tuesday\", \"Wednesday\", \"Thursday\", \"Sunday\" } meta hour \"21:00:00\"-\"23:59:59\" reject with icmpx admin-prohibited comment \"access rule bedtime: off the internet\""
        ));
        assert!(text.contains("meta hour \"00:00:00\"-\"06:59:59\" reject"));
        assert_eq!(proposal.impact(), Impact::High);
        let notice = proposal.plan().steps[1].notice.clone().unwrap_or_default();
        assert!(notice.contains("Times are the router's clock (Etc/UTC): exactly as written"), "{notice}");
    }

    #[test]
    fn a_rule_for_the_owners_phone_says_so_in_the_plan() {
        let proposal = propose(&adopted(), "phone 02:00:00:00:00:0d always");
        let text = file_of(&proposal);
        assert!(text.contains("ether saddr 02:00:00:00:00:0d reject with icmpx admin-prohibited"));
        let notice = proposal.plan().steps[1].notice.clone().unwrap_or_default();
        assert!(notice.contains("talking to this page right now (rule \"phone\")"), "{notice}");
    }

    #[test]
    fn no_rules_and_no_table_means_nothing_to_run() {
        assert!(propose(&adopted(), "").plan().is_empty());
    }

    #[test]
    fn the_page_shows_who_is_online_and_what_a_rule_cannot_stop() {
        let concept = adopted();
        let proposal = propose(&concept, "phone 02:00:00:00:00:0d always");
        assert!(proposal.is_ready());
        let text = concept.page().labels().join("\n");
        assert!(text.contains("Etc/UTC, set from the network"));
        assert!(text.contains("Sites kept from one device are caught by name") && text.contains("its own encrypted DNS"));
        assert!(text.contains("private address"));
    }

    /// The simulated board, with the router's clock in another zone.
    fn adopted_in(zone: &str, offset: &str, local_rtc: bool) -> Concept {
        let board = Simulated::new();
        let clock =
            format!("Timezone={zone}\nLocalRTC={}\nCanNTP=yes\nNTP=yes\nNTPSynchronized=yes\n", if local_rtc { "yes" } else { "no" });
        let offset = offset.to_string();
        let mut answer = move |way: &WayAbout, look: &Look| {
            if look == &timedatectl::show() {
                Answer::Text(clock.clone())
            } else if look == &date::utc_offset() {
                Answer::Text(format!("{offset}\n"))
            } else {
                board.look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut answer);
        concept.look(&mut answer);
        concept
    }

    #[test]
    fn in_new_york_a_school_night_rule_is_loaded_on_the_next_utc_days() {
        let proposal = propose(&adopted_in("America/New_York", "-0500", false), "bedtime 02:00:00:00:00:0e mon-fri 21:00-07:00");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        let days = "meta day { \"Tuesday\", \"Wednesday\", \"Thursday\", \"Friday\", \"Saturday\" }";
        assert!(text.contains(&format!("{days} meta hour \"21:00:00\"-\"23:59:59\"")), "{text}");
        assert!(text.contains(&format!("{days} meta hour \"00:00:00\"-\"06:59:59\"")));
        let notice = proposal.plan().steps[1].notice.clone().unwrap_or_default();
        assert!(notice.contains("America/New_York, UTC-05:00 now") && notice.contains("judges the day in UTC"), "{notice}");
    }

    #[test]
    fn half_hour_zones_cut_a_window_where_utc_midnight_falls() {
        let proposal = propose(&adopted_in("Asia/Kolkata", "+0530", false), "late 02:00:00:00:00:0e sun 21:00-07:00");
        let text = file_of(&proposal);
        assert!(text.contains("meta day \"Sunday\" meta hour \"21:00:00\"-\"23:59:59\""), "{text}");
        assert!(
            text.contains("meta day \"Sunday\" meta hour \"00:00:00\"-\"05:29:59\""),
            "Monday 00:00-05:30 there is still Sunday in UTC"
        );
        assert!(text.contains("meta day \"Monday\" meta hour \"05:30:00\"-\"06:59:59\""));
    }

    #[test]
    fn a_battery_clock_on_local_time_makes_the_kernel_judge_local_days() {
        let proposal = propose(&adopted_in("America/St_Johns", "-0330", true), "x 02:00:00:00:00:0e mon 21:00-23:00");
        let text = file_of(&proposal);
        assert!(text.contains("meta day \"Monday\" meta hour \"21:00:00\"-\"22:59:59\""), "{text}");
    }

    #[test]
    fn a_zone_whose_offset_cannot_be_read_refuses_time_windows_but_not_always() {
        let concept = adopted_in("Europe/Berlin", "CET", false);
        let timed = propose(&concept, "x 02:00:00:00:00:0e mon 21:00-23:00");
        assert!(timed.problems().iter().any(|p| p.says.contains("offset from UTC (date +%z) could not be read")));
        assert!(propose(&concept, "x 02:00:00:00:00:0e always").is_ready());
    }

    #[test]
    fn sites_for_one_device_are_sets_dnsmasq_fills_and_a_reject_for_that_device_only() {
        let proposal = adopted().propose(&[("sites".to_string(), "homework 02:00:00:00:00:0e example.com video.example".to_string())]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(text.contains("\tset site_homework_v4 {\n\t\ttype ipv4_addr\n\t\tflags timeout\n\t\ttimeout 86400s\n\t}"), "{text}");
        assert!(text.contains("ether saddr 02:00:00:00:00:0e ip daddr @site_homework_v4 reject with icmpx admin-prohibited"));
        assert!(text.contains("ether saddr 02:00:00:00:00:0e ip6 daddr @site_homework_v6 reject with icmpx admin-prohibited"));
        let steps = &proposal.plan().steps;
        let last = steps.last().map(|s| s.commands.iter().map(Command::shown).collect::<Vec<_>>()).unwrap_or_default();
        assert!(last[0].starts_with("write /etc/NetworkManager/dnsmasq-shared.d/wick-access.conf"), "{last:?}");
        assert!(
            last[0].contains("nftset=/example.com/video.example/4#inet#wick_access#site_homework_v4,6#inet#wick_access#site_homework_v6")
        );
        assert!(last.iter().any(|c| c.starts_with("nmcli connection up")), "the home network restarts so dnsmasq reads it: {last:?}");
        let load = steps.iter().position(|s| s.commands.iter().any(|c| c.short().starts_with("nft -f"))).unwrap_or(usize::MAX);
        assert!(load < steps.len() - 1, "the sets exist before dnsmasq is told to fill them");
        assert_eq!(proposal.impact(), Impact::High);
        let page = adopted().page().labels().join("\n");
        assert!(page.contains("encrypted DNS") && page.contains("CDN"), "the limits are said");
    }

    /// The board with a guest network, a tablet seen on it and the sites'
    /// drop-in as given (synthetic).
    fn guest_board(sites_file: Option<&'static str>, version: Option<&'static str>) -> Concept {
        let answer = move |way: &WayAbout, look: &Look| match look {
            _ if look == &ip::neighbours() => Answer::Text(crate::programs::fixture("ip-neigh.json").replacen(
                '[',
                r#"[{"dst":"10.78.0.31","dev":"br-guest","lladdr":"02:00:00:00:00:31","state":["REACHABLE"]},"#,
                1,
            )),
            Look::File { path } if path == SITES_FILE => sites_file.map_or(Answer::NoSuchFile, |t| Answer::Text(t.into())),
            _ if look == &dnsmasq_build::version() && version.is_some() => Answer::Text(version.unwrap_or_default().into()),
            _ => dnsmasq::with_guest_network(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    fn sites(concept: &Concept, lines: &str) -> Proposal {
        concept.propose(&[("sites".to_string(), lines.to_string())])
    }

    /// NW3-20: only the network the device is on restarts; a device on
    /// the guest network never restarts the home network.
    #[test]
    fn sites_for_a_device_on_the_guest_network_restart_only_the_guest_network() {
        let proposal = sites(&guest_board(None, None), "tablet 02:00:00:00:00:31 video.example");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = proposal.plan().steps.last().cloned().unwrap_or_else(|| panic!("a sites step"));
        let restarts: Vec<String> = step.commands[1..].iter().map(Command::shown).collect();
        assert_eq!(restarts, ["nmcli connection up wick-net-guest", "systemctl restart hostapd@wlp3s0.service"]);
        assert!(step.says.ends_with("restart br-guest"), "{}", step.says);
        let home = sites(&guest_board(None, None), "homework 02:00:00:00:00:0d video.example");
        let step = home.plan().steps.last().cloned().unwrap_or_else(|| panic!("a sites step"));
        assert_eq!(step.commands[1].shown(), "nmcli connection up wick-lan", "a device seen at home restarts the home network only");
        assert!(!step.commands.iter().any(|c| c.shown().contains("wick-net-guest")));
    }

    #[test]
    fn moving_a_site_line_to_another_device_restarts_nothing() {
        let file = "# Written by wick-router (access rules). The addresses these sites answer with go into each device's set; change them on the Access rules page.\nnftset=/video.example/4#inet#wick_access#site_tablet_v4,6#inet#wick_access#site_tablet_v6\n";
        let moved = sites(&guest_board(Some(file), None), "tablet 02:00:00:00:00:0d video.example");
        assert!(moved.is_ready(), "{:?}", moved.problems());
        assert!(
            moved.plan().steps.iter().all(|s| s.commands.iter().all(|c| !c.shown().starts_with("nmcli"))),
            "the drop-in names sites and sets, never a device"
        );
    }

    #[test]
    fn sites_wait_for_a_dnsmasq_built_with_nftset() {
        let without = "Dnsmasq version 2.90\nCompile time options: IPv6 DHCP DHCPv6 no-nftset DNSSEC inotify\n";
        let refused = sites(&guest_board(None, Some(without)), "tablet 02:00:00:00:00:31 video.example");
        assert!(refused.problems().iter().any(|p| p.says.contains("built without nftset")), "{:?}", refused.problems());
    }

    #[test]
    fn after_daylight_saving_the_page_says_the_windows_are_an_hour_off() {
        let first = adopted_in("Europe/Berlin", "+0100", false);
        let proposal = propose(&first, "x 02:00:00:00:00:0e mon 21:00-23:00");
        let file = file_of(&proposal);
        assert!(file.contains("# windows for offset +0100"), "{file}");
        let summer = move |way: &WayAbout, look: &Look| {
            if look == &timedatectl::show() {
                Answer::Text("Timezone=Europe/Berlin\nLocalRTC=no\nCanNTP=yes\nNTP=yes\nNTPSynchronized=yes\n".into())
            } else if look == &date::utc_offset() {
                Answer::Text("+0200\n".into())
            } else if look == &Look::file(TABLE.file) {
                Answer::Text(file.clone())
            } else {
                Simulated::new().look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { summer.clone() });
        concept.look(&mut { summer.clone() });
        let typed = [("rules".to_string(), "x 02:00:00:00:00:0e mon 21:00-23:00".to_string())];
        let settings = concept.propose(&typed).settings().to_string();
        assert!(concept.load(&settings).is_ok());
        concept.look(&mut { summer });
        let page = concept.page().labels().join("\n");
        assert!(page.contains("The windows were written for UTC+01:00; the router's clock is UTC+02:00 now"), "{page}");
    }

    #[test]
    fn the_plan_runs_through_the_simulated_board() {
        let sim = Simulated::new();
        let proposal = propose(&adopted(), "bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00");
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(sim.run(&WAY, command).is_ok(), "{}", command.short());
        }
    }
}
