//! The one way to do hosting today: names through NetworkManager's
//! dnsmasq, the public name through curl.
//!
//! **Names at home.** One file in wick's shared hosts folder,
//! `/etc/wick/dnsmasq/hosts.d/hosting`: for each service a comment line
//! that keeps its port (so the page can read it back), then
//! `<address> <name>.<domain> <name>`. dnsmasq re-reads the folder by itself,
//! so a new name is a low-impact write (nobody drops). The local domain is
//! the one name lookup answers for: read from name lookup's own file on the
//! machine (`domain=` in `wick-name-lookup.conf`), `home.arpa` without it.
//! Names name lookup already gives (its hosts file) are refused here, so the
//! two jobs never fight over one name (docs/architecture.md A23: jobs meet
//! on the machine, never in each other's settings).
//!
//! **The public name.** An update is one HTTPS request to the provider. The
//! token must never be on a command line (other users of the router could
//! read `/proc/<pid>/cmdline`), so the plan writes a curl configuration file
//! of mode 0600, `/etc/wick-hosting/ddns.curl`, holding the address and,
//! for every provider but DuckDNS, `user = "<user>:<token>"` (DuckDNS takes
//! the token in the address), and runs
//!
//! ```text
//! curl --disable --config /etc/wick-hosting/ddns.curl --proto =https --tlsv1.2 --ipv4 --resolve <server>:<port>:<address> --fail-with-body --silent --show-error --max-time <s> --create-dirs --output /var/lib/wick-hosting/ddns-answer.txt --write-out '%output{/var/lib/wick-hosting/ddns-status.txt}%{http_code}'
//! ```
//!
//! (the IPv6 record's request: `ddns6.curl`, `--ipv6`, `ddns6-answer.txt`,
//! `ddns6-status.txt`). `--disable` first, so no other curl configuration
//! is read; `--proto =https`, so nothing but HTTPS with its certificate
//! checked; `--resolve`, so the token goes only to the update server's
//! address the last look found and checked (round-6 K-85). An option in
//! the file beats the command line (an `output` line would send the answer
//! anywhere root may write), so the root helper writes only the lines this
//! way writes (`programs::curl::ddns_file_problem`), and the file lives in root's own
//! folder, `/etc/wick-hosting`, never inside `/etc/wick`, which wickd's
//! user owns and could swap (round-5 SEC-9). The helper runs curl with an
//! empty environment (no proxy, `CURL_HOME` or certificate variables). The answer
//! goes to a file the next look reads ("OK", "good", "KO"). The update is
//! rated high: it publishes the home's internet address under your name,
//! and undo cannot take that back (the name keeps pointing here until the
//! next update). With no provider, the configuration file is removed.
//!
//! **Reach from outside** is only looked at: the uplink's own address
//! (`ip -j addr` and the default route: a private address means another
//! router in front) and whether a mesh VPN interface (`tailscale0`) runs.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::provider::{read_answer, Family, Next, Provider};
use super::{duckdns_label, parse_service, Answered, Hosting, Seen, Service, Settings, UPDATE_SECONDS, WAIT_AFTER_TROUBLE};
use crate::net::{Cidr, DomainName};
use crate::programs::curl::{CONFIG_HEADER, USER_AGENT};
use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::fetch_pin::{self, Near, Refused};
use crate::programs::{date, hostapd, hostname, ip, iw, nft, nmcli, resolvectl, stat};

/// This job's file in wick's shared hosts folder.
const HOSTS_FILE: &str = "/etc/wick/dnsmasq/hosts.d/hosting";
/// Name lookup's files (another job's; read only), named once in
/// `programs/dnsmasq.rs`.
const NAME_LOOKUP_HOSTS: &str = dnsmasq::NAME_LOOKUP_HOSTS;
const NAME_LOOKUP_DROP_IN: &str = dnsmasq::NAME_LOOKUP_DROP_IN;
/// The curl configuration that holds the provider's address and token,
/// for the request over IPv4 (the A record). In root's own folder,
/// [`curl::DDNS_FOLDER`](crate::programs::curl::DDNS_FOLDER).
const CONFIG: &str = "/etc/wick-hosting/ddns.curl";
/// The same for the request over IPv6 (the AAAA record).
const CONFIG6: &str = "/etc/wick-hosting/ddns6.curl";
/// Where curl writes the provider's answer to each request.
const ANSWER: &str = "/var/lib/wick-hosting/ddns-answer.txt";
const ANSWER6: &str = "/var/lib/wick-hosting/ddns6-answer.txt";
/// Where curl writes the HTTP status of each answer (`--write-out
/// %output{<file>}%{http_code}`, curl 8.3 or newer): a provider that
/// refuses by status alone (deSEC's 401) has no word in its body to read
/// (round-5 K-69). An older curl writes no such file, and only the body is
/// read, as before.
const STATUS: &str = "/var/lib/wick-hosting/ddns-status.txt";
const STATUS6: &str = "/var/lib/wick-hosting/ddns6-status.txt";

/// Where a request's words hold the pin, `<server>:443:<address>`: the
/// address the update server's name had at the last look, checked
/// (round-6 K-85), so the token goes nowhere else.
const PIN: &str = "?";
/// Where they hold the time limit.
const SECONDS: &str = "?";

/// One update, word by word: only the curl file, HTTPS with TLS 1.2 or
/// newer, one address family, the server's checked address
/// ([`PIN`]), the body of an error kept (`--fail-with-body`) so its
/// answer word can be read.
const CURL_V4: &[&str] = &[
    "--disable",
    "--config",
    CONFIG,
    "--proto",
    "=https",
    "--tlsv1.2",
    "--ipv4",
    "--resolve",
    PIN,
    "--fail-with-body",
    "--silent",
    "--show-error",
    "--max-time",
    SECONDS,
    "--create-dirs",
    "--output",
    ANSWER,
    "--write-out",
    "%output{/var/lib/wick-hosting/ddns-status.txt}%{http_code}",
];
const CURL_V6: &[&str] = &[
    "--disable",
    "--config",
    CONFIG6,
    "--proto",
    "=https",
    "--tlsv1.2",
    "--ipv6",
    "--resolve",
    PIN,
    "--fail-with-body",
    "--silent",
    "--show-error",
    "--max-time",
    SECONDS,
    "--create-dirs",
    "--output",
    ANSWER6,
    "--write-out",
    "%output{/var/lib/wick-hosting/ddns6-status.txt}%{http_code}",
];

/// Each record's request: its family, curl file, words and answer file.
const REQUESTS: [(Family, &str, &[&str], &str); 2] = [(Family::V4, CONFIG, CURL_V4, ANSWER), (Family::V6, CONFIG6, CURL_V6, ANSWER6)];
/// Each request's status file, in [`REQUESTS`]' order.
const STATUSES: [&str; 2] = [STATUS, STATUS6];
/// The most of the provider's answer the page shows.
const ANSWER_SHOWN: usize = 80;
/// The mesh VPN interface on the board (Tailscale).
const MESH_VPN: &str = "tailscale0";

/// The file door forwarding writes its table to (A22, A23): its rules say
/// which doors are open, by their comments (`door <name>`). Named once in
/// `programs/nft.rs`.
const DOORS_FILE: &str = nft::DOORS.file;

/// How the gatekeeper names a door the owner opened on the router itself
/// (`gatekeeper/nftables.rs`, the `input` chain): read from the running
/// rules, a machine fact (A23), to know whether anything on the router can
/// answer the IPv6 record (round-5 NET-23).
const ROUTER_DOOR: &str = crate::firewall::OPENED_DOOR;

pub const WAY: WayAbout = WayAbout {
    job: "hosting",
    id: "nm-dnsmasq-curl",
    title: "NetworkManager's dnsmasq for names, curl for the public name",
    trade_off: "Names work at home with nothing extra running, and the public name needs only curl; the update runs when you apply (not by itself yet), and the provider learns your address.",
    reads: &[
        dnsmasq::READ_POOL_UNIT,
        nmcli::READ_PROFILE,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        iw::READ_DEVICES,
        resolvectl::READ_QUERY,
        dnsmasq::READ_DROP_IN,
        Allow::File { path: NAME_LOOKUP_HOSTS },
        Allow::File { path: NAME_LOOKUP_DROP_IN },
        Allow::File { path: DOORS_FILE },
        nft::READ_RULESET,
        Allow::File { path: ANSWER },
        Allow::File { path: ANSWER6 },
        Allow::File { path: STATUS },
        Allow::File { path: STATUS6 },
        Allow::Program { program: "stat", args: &["--format=%Y", ANSWER] },
        Allow::Program { program: "stat", args: &["--format=%Y", ANSWER6] },
        date::READ_UTC_NOW,
        Allow::File { path: crate::net::ADMIN_NAMES_FILE },
        hostname::READ,
    ],
    changes: &[
        Change::low(
            Allow::File { path: HOSTS_FILE },
            "writes the service names; dnsmasq re-reads them by itself and nobody drops (names are checked, and only answered at home)",
        ),
        Change::low(
            Allow::File { path: CONFIG },
            "keeps the provider's address and token for the update, readable by its owner only; nothing runs it until an update",
        ),
        Change::low(
            Allow::File { path: CONFIG6 },
            "keeps the provider's address and token for the IPv6 update, readable by its owner only; nothing runs it until an update",
        ),
        Change::high(
            Allow::Program { program: "curl", args: CURL_V4 },
            "tells the provider your home's internet address under your public name; anyone can look it up, and undo cannot take it back",
        ),
        Change::high(
            Allow::Program { program: "curl", args: CURL_V6 },
            "tells the provider the router's IPv6 address under your public name; anyone can look it up, and undo cannot take it back",
        ),
        dnsmasq::MAKE_HOSTS_DIR,
        dnsmasq::MAKE_DHCP_HOSTS_DIR,
        dnsmasq::WRITE_DROP_IN,
        nmcli::BRING_UP,
        hostapd::RESTART,
        dnsmasq::RESTART_POOL_UNIT,
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the home network's dnsmasq", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "answers the service names at home", install: "apt install dnsmasq-base" },
        Need { thing: Thing::Program("curl"), why: "sends the public name's update over HTTPS", install: "apt install curl" },
    ],
    source: file!(),
};

pub struct NmDnsmasqCurl;

/// This way's own setting: the home network's NetworkManager profile. Kept
/// in `hosting.json` under `way_settings`; empty means `wick-lan`.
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

/// What only this way needs: the shared home network, its own hosts file
/// and curl configuration as they are (the configuration holds the token;
/// facts are never shown or stored), and the local domain to write under.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub home: SharedHome,
    pub hosts: Option<String>,
    /// The two curl files as they are, the IPv4 request's then the IPv6's.
    pub configs: [Option<String>; 2],
    pub domain: Option<DomainName>,
    /// The doors the owner opened on the router itself, while wick's guard
    /// runs (`None`: it does not, so nothing of wick's turns knocks away).
    pub router_doors: Option<usize>,
    /// Each update server's name, and the addresses it had when the router
    /// looked (round-6 K-85).
    pub servers: Vec<(String, Vec<IpAddr>)>,
    /// The public name's addresses: the home's own public address, once
    /// the provider keeps it, which no token is sent to.
    pub public: Vec<IpAddr>,
    /// Every address on the router's interfaces, and every network they are on.
    pub router_addresses: Vec<IpAddr>,
    pub near_networks: Vec<Cidr>,
}

impl Way<Hosting> for NmDnsmasqCurl {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = dnsmasq::shared_home_looks(own.profile());
        looks.extend(names_to_look_up(settings).iter().map(|name| resolvectl::query(name)));
        looks.extend(
            [
                HOSTS_FILE,
                NAME_LOOKUP_HOSTS,
                NAME_LOOKUP_DROP_IN,
                CONFIG,
                CONFIG6,
                ANSWER,
                ANSWER6,
                STATUS,
                STATUS6,
                hostname::FILE,
                DOORS_FILE,
            ]
            .into_iter()
            .chain([crate::net::ADMIN_NAMES_FILE])
            .map(Look::file)
            .chain([ip::routes_v4(), nft::ruleset(), stat::modified(ANSWER), stat::modified(ANSWER6), date::utc_now()]),
        );
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let home = dnsmasq::see_shared_home(answers, own.profile());
        let mut seen = Seen {
            source: format!("wick's dnsmasq folder, name lookup's files, ip and the provider's last answer (profile {})", own.profile()),
            notes: home.notes.clone(),
            ..Seen::default()
        };
        let mut file = |path: &str| match answers.get(&Look::file(path)) {
            Some(Answer::Text(text)) => Some(text.clone()),
            Some(Answer::Failed(why)) => {
                seen.notes.push(format!("{path} could not be read: {why}"));
                None
            }
            _ => None,
        };
        let (hosts, configs) = (file(HOSTS_FILE), [file(CONFIG), file(CONFIG6)]);
        let (name_lookup_hosts, name_lookup_drop_in) = (file(NAME_LOOKUP_HOSTS), file(NAME_LOOKUP_DROP_IN));
        let domain = name_lookup_drop_in
            .as_deref()
            .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("domain=")))
            .and_then(|d| DomainName::parse(d).ok());
        seen.domain = domain.as_ref().map_or(dnsmasq::HOME_ARPA.to_string(), DomainName::to_string);
        seen.taken = name_lookup_hosts
            .as_deref()
            .map(dnsmasq::parse_hosts)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_, names)| names.last().map(DomainName::to_string))
            .collect();
        seen.router_names = hostname::router_names(answers.text(&hostname::look()));
        seen.admin_names = crate::net::admin_names(answers.text(&Look::file(crate::net::ADMIN_NAMES_FILE)));
        seen.answers = provider_answers(answers);
        uplink(answers, &mut seen);
        let router_doors = answers.text(&nft::ruleset()).and_then(|t| nft::parse_ruleset(t).ok()).and_then(|rules| {
            let doors = rules.rules_of("inet", crate::firewall::GUARD_TABLE).filter(|r| r.chain == "input");
            let opened = doors.filter(|r| r.comment.as_deref().is_some_and(|c| c.starts_with(ROUTER_DOOR))).count();
            crate::firewall::guards_inbound(&rules).then_some(opened)
        });
        let mut facts = Facts { home, hosts, configs, domain, router_doors, ..Facts::default() };
        see_servers(settings, answers, &mut seen, &mut facts);
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.home.shared
    }

    /// The services come back from the hosts file (its comment lines keep
    /// the ports). The public name and token are not read back: the token
    /// is never copied out of its file.
    fn adopt(&self, _seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let services = facts.hosts.as_deref().map(read_services).unwrap_or_default();
        (Settings { services, ..Settings::default() }, Own { profile: dnsmasq::DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems = Vec::new();
        if new.ipv6_record && facts.router_doors == Some(0) {
            problems.push(Problem::about(
                "ipv6_record",
                "The IPv6 record is the router's own IPv6 address, and the gatekeeper opens no door on the router, so nothing would answer there: home services are reached through IPv4 doors, and an IPv6 address does not pass through the router to a device. Leave the IPv6 record off, or open a door on the router (Gatekeeper, Doors open to the internet) for a service the router itself runs.",
            ));
        }
        problems.extend(stop_problems(new, seen, facts));
        problems.extend(server_problems(new, facts));
        if !new.services.is_empty() {
            problems.extend(facts.home.problem().map(Problem::general));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Plan {
        let mut steps = Vec::new();
        let hosts = hosts_text(&new.services, facts.domain.as_ref());
        let hosts_changes = facts.hosts.as_deref() != Some(hosts.as_str()) && !(facts.hosts.is_none() && new.services.is_empty());
        if hosts_changes {
            if !facts.home.ready() {
                steps.push(dnsmasq::turn_on_folders(&facts.home));
            }
            steps.push(Step::new("Write the service names into wick's dnsmasq folder").run(Command::write_file(HOSTS_FILE, hosts)));
        }
        for (index, request) in REQUESTS.iter().enumerate() {
            let on_machine = facts.configs.get(index).and_then(Option::as_deref);
            steps.extend(update_step(new, *request, on_machine, pin(new, request.0, facts).ok()));
        }
        Plan::new(steps)
    }
}

/// Would this request be sent with exactly the curl file already on the
/// machine? Then an answer that said stop (or wait) still holds for it.
fn sends_the_same(new: &Settings, family: Family, on_machine: Option<&str>) -> bool {
    let wanted = config_text(new, family);
    new.update_now && wanted.is_some() && wanted.as_deref() == on_machine
}

/// No request is sent again after an answer that says stop, until the
/// owner changes it; and none after the provider's own trouble until
/// "Wait after the provider's trouble" has passed (No-IP's and Dynu's
/// rules for clients).
fn stop_problems(new: &Settings, seen: &Seen, facts: &Facts) -> Vec<Problem> {
    let wait = u64::try_from(new.tuning.get(&WAIT_AFTER_TROUBLE)).unwrap_or(u64::MAX);
    let mut problems = Vec::new();
    for (index, (family, ..)) in REQUESTS.iter().enumerate() {
        let on_machine = facts.configs.get(index).and_then(Option::as_deref);
        let Some(last) = seen.answers.iter().find(|a| a.family == *family) else { continue };
        if !sends_the_same(new, *family, on_machine) {
            continue;
        }
        match (last.said.next, last.age_seconds) {
            (Next::Stop, _) => problems.push(Problem::about(
                "update_now",
                format!("The provider's last answer for the {} said stop ({}). Change the provider's settings first: the same request is never sent again.", family.record(), last.said.words),
            )),
            (Next::Wait, Some(age)) if age < wait => problems.push(Problem::about(
                "update_now",
                format!("The provider had trouble of its own {age} s ago; wick waits {wait} s (Wait after the provider's trouble) before it asks again."),
            )),
            (Next::Wait, None) => problems.push(Problem::about(
                "update_now",
                "The provider had trouble of its own, and how long ago could not be read, so wick does not ask again yet.",
            )),
            _ => {}
        }
    }
    problems
}

/// One record's update: its curl file written when it changed, and the
/// request run then, or when the owner asks; the file removed when the
/// record is no longer kept. Every provider kind shares this step; only
/// [`config_text`] differs.
fn update_step(new: &Settings, request: (Family, &str, &[&str], &str), on_machine: Option<&str>, pin: Option<String>) -> Option<Step> {
    let (family, config_path, words, _) = request;
    let (Some(config), Some(token)) = (config_text(new, family), &new.token) else {
        let forget = Step::new(format!("Forget the public name's {}: remove the provider's token from the router", family.record()));
        return on_machine.map(|_| forget.run(Command::remove_file(config_path)));
    };
    // Nothing is written or sent before the server's name was looked up
    // and checked (K-85): the next Apply after a look sends it.
    let pin = pin?;
    let config_changes = on_machine != Some(config.as_str());
    if !config_changes && !new.update_now {
        return None;
    }
    let mut step = Step::new(match family {
        Family::V4 => "Tell the provider your home's internet address".to_string(),
        Family::V6 => "Tell the provider the router's IPv6 address (a request over IPv6)".to_string(),
    });
    if config_changes {
        step = step.run(Command::write_file(config_path, config).hiding(token.reveal()));
    }
    let seconds = new.tuning.get(&UPDATE_SECONDS).to_string();
    let mut args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    for (after, value) in [("--resolve", pin), ("--max-time", seconds)] {
        if let Some(at) = args.iter().position(|w| w == after) {
            args[at + 1] = value;
        }
    }
    Some(step.run(Command::program_with("curl", args)).notice(
        "The provider learns your home's internet address and publishes it under your name. Undo cannot take that back: the name keeps pointing here until the next update.",
    ))
}

/// The provider's last answer to each request, with its age.
fn provider_answers(answers: &Answers) -> Vec<Answered> {
    let now = answers.text(&date::utc_now()).and_then(stat::seconds_since_1970);
    REQUESTS
        .iter()
        .zip(STATUSES)
        .filter_map(|((family, _, _, path), status)| {
            let text = answers.text(&Look::file(path))?;
            let status = answers.text(&Look::file(status)).and_then(|code| code.trim().parse().ok());
            let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
            let changed = answers.text(&stat::modified(path)).and_then(stat::parse_modified);
            let age_seconds = now.zip(changed).map(|(now, at)| now.saturating_sub(at));
            Some(Answered { family: *family, said: read_answer(first, status, ANSWER_SHOWN), age_seconds })
        })
        .collect()
}

/// The uplink's own address, whether it is private, and the mesh VPN.
fn uplink(answers: &Answers, seen: &mut Seen) {
    let routes = answers.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    let inet = |name: &str| {
        interfaces
            .iter()
            .find(|i| i.ifname == name)
            .and_then(|i| i.addr_info.iter().find(|a| a.family == "inet"))
            .and_then(|a| a.local.parse::<IpAddr>().ok())
    };
    if let Some(dev) = ip::default_route(&routes).and_then(|r| r.dev.as_deref()) {
        seen.uplink_address = inet(dev);
        seen.behind_another_router = seen.uplink_address.is_some_and(crate::address_plan::is_behind_another_nat);
    }
    seen.mesh_vpn = inet(MESH_VPN).map(|a| format!("{MESH_VPN}, {a}"));
    seen.wireguard = interfaces
        .iter()
        .filter(|i| i.ifname.starts_with("wg"))
        .filter_map(|i| inet(&i.ifname).map(|a| format!("{}, {a}", i.ifname)))
        .collect();
    seen.doors = answers.text(&Look::file(DOORS_FILE)).map(|text| {
        let mut names: Vec<String> = crate::programs::nft::comments_in(text)
            .into_iter()
            .filter_map(|c| c.strip_prefix("door ").map(|rest| rest.split(',').next().unwrap_or(rest).to_string()))
            .collect();
        names.dedup();
        names
    });
}

/// The hosts file: a header, then for each service its comment line and
/// its record. Every value is a checked type.
fn hosts_text(services: &[Service], domain: Option<&DomainName>) -> String {
    let domain = domain.map_or(dnsmasq::HOME_ARPA.to_string(), DomainName::to_string);
    let mut text = String::from("# Written by wick-router (hosting). Service names; change them on the Hosting page.\n");
    for service in services {
        let (Ok(full), Ok(bare)) = (DomainName::parse(&format!("{}.{domain}", service.name)), DomainName::parse(service.name.as_str()))
        else {
            continue;
        };
        text.push_str(&format!("# {} {} {}\n", service.name, service.address, service.port));
        text.push_str(&format!("{} {full} {bare}\n", service.address));
    }
    text
}

/// The services back from the comment lines of a hosts file this way wrote.
fn read_services(text: &str) -> Vec<Service> {
    text.lines().filter_map(|l| l.strip_prefix("# ")).filter_map(|l| parse_service(l).ok()).collect()
}

/// The curl configuration for one record's request: `url = "..."`, and
/// for every provider but DuckDNS `user = "<user>:<token>"` (HTTP Basic,
/// so the token is a password, never in the address). curl(1),
/// `--config`: one option per line, a value in double quotes. Every value
/// is a checked type without quotes, backslashes, spaces or new lines.
/// `None`: no such request (no provider, no token, or no IPv6 record).
fn config_text(s: &Settings, family: Family) -> Option<String> {
    let (url, user) = request(s, family)?;
    let token = s.token.as_ref()?.reveal();
    let user = user.map(|u| format!("user = \"{u}:{token}\"\n")).unwrap_or_default();
    Some(format!("{CONFIG_HEADER}\nurl = \"{url}\"\n{user}user-agent = \"{USER_AGENT}\"\n"))
}

/// One record's request: the address it goes to, and the user name it is
/// sent with (the token is its password). `None`: no such request.
fn request(s: &Settings, family: Family) -> Option<(String, Option<String>)> {
    let name = s.public_name.as_ref()?;
    let token = s.token.as_ref()?.reveal();
    let user = s.user_name.as_ref().map(|u| u.as_str().to_string());
    if family == Family::V6 && (!s.ipv6_record || s.provider.why_no_ipv6().is_some()) {
        return None;
    }
    let (url, user) = match (s.provider, family) {
        (Provider::None, _) => return None,
        (Provider::DuckDns, _) => (format!("https://www.duckdns.org/update?domains={}&token={token}", duckdns_label(name)?), None),
        // deSEC sets a family it is not told about from the connection, or
        // deletes it; so each request says what to do with the other one.
        (Provider::Desec, Family::V4) => {
            let other = if s.ipv6_record { "preserve" } else { "" };
            (format!("https://update.dedyn.io/?hostname={name}&myipv6={other}"), Some(name.to_string()))
        }
        (Provider::Desec, Family::V6) => (format!("https://update6.dedyn.io/?hostname={name}&myipv4=preserve"), Some(name.to_string())),
        (Provider::Dyndns2, _) => (format!("https://{}/nic/update?hostname={name}", s.update_server.as_ref()?), Some(user?)),
        (Provider::Custom, _) => (s.update_address.as_ref()?.for_name(name), Some(user?)),
    };
    Some((url, user))
}

/// The update server of one record's request, and its port: the name in
/// the address after `https://` (443 unless the owner's address says).
fn server(s: &Settings, family: Family) -> Option<(String, u16)> {
    let (url, _) = request(s, family)?;
    let rest = url.strip_prefix("https://")?;
    let place = &rest[..rest.find(['/', '?']).unwrap_or(rest.len())];
    match place.split_once(':') {
        Some((host, port)) => Some((host.to_string(), crate::net::parse_port(port).ok()?)),
        None => Some((place.to_string(), fetch_pin::HTTPS_PORT)),
    }
}

/// The names the look asks the router's resolver for: each request's
/// update server, and the public name (the home's own public address).
fn names_to_look_up(s: &Settings) -> Vec<String> {
    let mut names: Vec<String> = [Family::V4, Family::V6].into_iter().filter_map(|f| server(s, f)).map(|(host, _)| host).collect();
    names.extend(s.public_name.as_ref().filter(|_| !names.is_empty()).map(DomainName::to_string));
    names.dedup();
    names
}

/// What the look found for the update servers (round-6 K-85): their
/// addresses, the public name's, and the router's own addresses and
/// networks. A server whose name had no answer is said on the page.
fn see_servers(s: &Settings, answers: &Answers, seen: &mut Seen, facts: &mut Facts) {
    let found = |name: &str| answers.text(&resolvectl::query(name)).map(resolvectl::parse_query).unwrap_or_default();
    for name in names_to_look_up(s) {
        if s.public_name.as_ref().is_some_and(|p| p.as_str() == name) {
            facts.public = found(&name);
            continue;
        }
        let addresses = found(&name);
        if addresses.is_empty() {
            seen.notes.push(format!(
                "The update server {name} has no address the router could find, so no update is sent to it until it has one."
            ));
        }
        facts.servers.push((name, addresses));
    }
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    facts.router_addresses = fetch_pin::addresses_of(&interfaces);
    facts.near_networks = fetch_pin::networks_of(&interfaces);
}

/// curl's `--resolve` pin for one record's request: the update server's
/// address of that family from the last look, once every answer is
/// checked; why not, when the name was not looked up, had no answer of
/// that family, or points near the router.
fn pin(s: &Settings, family: Family, facts: &Facts) -> Result<String, Refused> {
    let (host, port) = server(s, family).ok_or(Refused::NoAnswer)?;
    let answers = facts.servers.iter().find(|(name, _)| *name == host).map(|(_, a)| a.as_slice()).unwrap_or_default();
    let near = Near { router: &facts.router_addresses, networks: &facts.near_networks, public: &facts.public };
    let fits = match family {
        Family::V4 => IpAddr::is_ipv4,
        Family::V6 => IpAddr::is_ipv6,
    };
    near.pin(&host, port, answers, fits)
}

/// An update server whose name points near the router is refused at its
/// field (round-6 K-85): the provider's token would go there. So is an
/// own update address whose server is not in small letters: the pin names
/// the server as it is written, and must match the address curl asks.
fn server_problems(s: &Settings, facts: &Facts) -> Vec<Problem> {
    let field = match s.provider {
        Provider::Dyndns2 => "update_server",
        Provider::Custom => "update_address",
        _ => "provider",
    };
    let mut problems = Vec::new();
    for family in [Family::V4, Family::V6] {
        let Some((host, _)) = server(s, family) else { continue };
        if host != host.to_ascii_lowercase() {
            problems.push(Problem::about(
                field,
                format!("Write the update server {host} in small letters: the router checks and pins the name as written."),
            ));
        } else if let Err(Refused::Near { address, why }) = pin(s, family, facts) {
            problems.push(Problem::about(field, format!(
                "The update server {host} points at {address} ({why}): the provider's token is sent only to an address on the internet, never to the router or a device at home."
            )));
        }
    }
    problems.dedup();
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    const TOKEN: &str = "0123abcd-4567-89ef-0123-456789abcdef";

    /// The board, with wick's folders on and name lookup's file giving
    /// `printer` (synthetic answers on top of the recordings).
    fn folders_on() -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == NAME_LOOKUP_HOSTS => Answer::Text("# x\n10.77.0.50 printer.home.arpa printer\n".into()),
            Look::File { path } if path == ANSWER => Answer::Text("OK".into()),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    #[test]
    fn a_service_name_is_one_low_impact_write_and_shows_where_to_open_it() {
        let concept = folders_on();
        let proposal = propose(&concept, &[("services", "photos 10.77.0.20 8080")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands[0].shown(), format!("write {HOSTS_FILE}:\n# Written by wick-router (hosting). Service names; change them on the Hosting page.\n# photos 10.77.0.20 8080\n10.77.0.20 photos.home.arpa photos\n"));
        assert_eq!(proposal.impact(), Impact::Low);
        let back = read_services(&hosts_text(&[parse_service("photos 10.77.0.20 8080").unwrap_or_else(|e| panic!("{e}"))], None));
        assert_eq!(back.len(), 1, "the port comes back from the comment line");
    }

    /// K-4, through the concept: wickd published `router` for its pages.
    #[test]
    fn a_name_wickds_pages_answer_to_is_refused() {
        let board = Simulated::new();
        let published = Command::write_file(crate::net::ADMIN_NAMES_FILE, "router.home.arpa\n");
        assert!(board.run(&WAY_THAT_PUBLISHES, &published).is_ok());
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        let proposal = propose(&concept, &[("services", "router 10.77.0.9 80")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("router's own pages")), "{:?}", proposal.problems());
    }

    /// wickd's own declaration for the file (server/src/listen.rs), so the
    /// simulated board takes the write.
    const WAY_THAT_PUBLISHES: WayAbout = WayAbout {
        job: "wickd",
        id: "admin-names",
        title: "test",
        trade_off: "",
        reads: &[],
        changes: &[wick_core::Change::low(Allow::File { path: crate::net::ADMIN_NAMES_FILE }, "publishes the names")],
        needs: &[],
        source: "",
    };

    #[test]
    fn a_name_name_lookup_gives_is_refused() {
        let proposal = propose(&folders_on(), &[("services", "printer 10.77.0.9 631")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("already a local name")));
    }

    #[test]
    fn the_token_goes_into_a_private_file_and_never_onto_the_command_line_or_the_page() {
        let typed = [("provider", "duckdns"), ("public_name", "myhome.duckdns.org"), ("token", TOKEN)];
        let concept = saved_then_looked(&Simulated::new(), &typed, &servers());
        let proposal = propose(&concept, &typed);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let write = &step.commands[0];
        assert!(write.holds_a_secret(), "a file holding a secret is written owner-only (0600)");
        assert!(write.shown().contains("url = \"https://www.duckdns.org/update?domains=myhome&token=(hidden)\""));
        let curl = step.commands[1].shown();
        assert_eq!(
            curl,
            "curl --disable --config /etc/wick-hosting/ddns.curl --proto =https --tlsv1.2 --ipv4 --resolve www.duckdns.org:443:192.0.2.11 --fail-with-body --silent --show-error --max-time 15 --create-dirs --output /var/lib/wick-hosting/ddns-answer.txt --write-out '%output{/var/lib/wick-hosting/ddns-status.txt}%{http_code}'"
        );
        for shown in step.commands.iter().map(|c| format!("{} {c:?} {}", c.shown(), c.short())) {
            assert!(!shown.contains(TOKEN));
        }
        assert!(!concept.page().labels().join("\n").contains(TOKEN));
        assert!(concept.fields().iter().all(|f| !f.value.contains(TOKEN)));
        assert!(!format!("{proposal:?}").contains(TOKEN));
        assert_eq!(proposal.impact(), Impact::High, "publishing the address is high impact");
    }

    #[test]
    fn desec_sends_the_token_as_the_password_in_the_file() {
        let s = Settings {
            provider: Provider::Desec,
            public_name: DomainName::parse("myhome.dedyn.io").ok(),
            token: super::super::Token::parse(TOKEN).ok(),
            ..Settings::default()
        };
        let text = config_text(&s, Family::V4).unwrap_or_default();
        assert!(text.contains("url = \"https://update.dedyn.io/?hostname=myhome.dedyn.io&myipv6=\"\nuser = \"myhome.dedyn.io:"));
        assert_eq!(config_text(&s, Family::V6), None, "no IPv6 record unless asked");
    }

    /// The board plus these answers (synthetic), keeping files the plan
    /// wrote on `board`.
    fn on(board: &Simulated, extra: &[(Look, Answer)]) -> Concept {
        let answer = |way: &WayAbout, look: &Look| match extra.iter().find(|(l, _)| l == look) {
            Some((_, answer)) => answer.clone(),
            None if look == &Look::file(dnsmasq::DROP_IN) => Answer::Text(dnsmasq::drop_in()),
            None => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    const DYNDNS2: [(&str, &str); 5] = [
        ("provider", "dyndns2"),
        ("update_server", "dynupdate.no-ip.com"),
        ("user_name", "me@example.net"),
        ("public_name", "myhome.example.net"),
        ("token", TOKEN),
    ];

    fn shown(proposal: &Proposal) -> String {
        proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect::<Vec<_>>().join("\n")
    }

    /// F-20: an IPv6 record is a second request over IPv6, and deSEC is told
    /// to keep the other family each time.
    #[test]
    fn an_ipv6_record_is_a_second_request_over_ipv6() {
        let typed = [("provider", "desec"), ("public_name", "myhome.dedyn.io"), ("token", TOKEN), ("ipv6_record", "on")];
        let proposal = planned(&Simulated::new(), &typed, &[]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.plan().steps.len(), 2);
        let all = shown(&proposal);
        assert!(all.contains("url = \"https://update.dedyn.io/?hostname=myhome.dedyn.io&myipv6=preserve\""), "{all}");
        assert!(all.contains("url = \"https://update6.dedyn.io/?hostname=myhome.dedyn.io&myipv4=preserve\""), "{all}");
        assert!(all.contains("curl --disable --config /etc/wick-hosting/ddns6.curl --proto =https --tlsv1.2 --ipv6 "), "{all}");
        assert!(!all.contains(TOKEN));
    }

    /// The running rules with wick's guard on, its input chain holding these
    /// rules (by comment).
    fn guarded_with(comments: &[&str]) -> Answer {
        let chain = |hook: &str| {
            format!(
                r#"{{"chain": {{"family": "inet", "table": "wick_gatekeeper", "name": "{hook}", "type": "filter", "hook": "{hook}", "prio": 0, "policy": "drop"}}}}"#
            )
        };
        let mut items = vec![r#"{"table": {"family": "inet", "name": "wick_gatekeeper"}}"#.to_string(), chain("input"), chain("forward")];
        for comment in comments {
            items.push(format!(
                r#"{{"rule": {{"family": "inet", "table": "wick_gatekeeper", "chain": "input", "expr": [{{"accept": null}}], "comment": "{comment}"}}}}"#
            ));
        }
        Answer::Text(format!(r#"{{"nftables": [{}]}}"#, items.join(",")))
    }

    /// NET-23: the IPv6 record is the router's own address. Behind wick's
    /// guard with no door opened on the router, nothing answers there over
    /// IPv6 (home services are reached through IPv4 doors), so the record
    /// is refused with the reason; with a door on the router it is sent.
    #[test]
    fn an_ipv6_record_is_refused_while_the_guard_opens_no_door_on_the_router() {
        let typed = [("provider", "desec"), ("public_name", "myhome.dedyn.io"), ("token", TOKEN), ("ipv6_record", "on")];
        let closed = planned(&Simulated::new(), &typed, &[(nft::ruleset(), guarded_with(&["strangers: closed"]))]);
        let says: Vec<&str> = closed.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().any(|s| s.contains("router's own IPv6 address") && s.contains("no door")), "{says:?}");
        let open = [(nft::ruleset(), guarded_with(&["a door you opened: tcp 443", "strangers: closed"]))];
        let proposal = planned(&Simulated::new(), &typed, &open);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let v4_only = planned(&Simulated::new(), &typed[..3], &[(nft::ruleset(), guarded_with(&[]))]);
        assert!(v4_only.is_ready(), "the IPv4 record needs no door on the router: {:?}", v4_only.problems());
    }

    #[test]
    fn duckdns_keeps_no_ipv6_record_and_says_why() {
        let typed = [("provider", "duckdns"), ("public_name", "myhome.duckdns.org"), ("token", TOKEN), ("ipv6_record", "on")];
        let proposal = propose(&on(&Simulated::new(), &[]), &typed);
        assert!(proposal.problems().iter().any(|p| p.says.contains("DuckDNS takes an IPv6 address only")));
    }

    /// F-20: a dyndns2 server, its user name and the token as the password.
    #[test]
    fn a_dyndns2_server_is_asked_at_nic_update_with_the_token_as_the_password() {
        let proposal = planned(&Simulated::new(), &DYNDNS2, &[]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let all = shown(&proposal);
        assert!(all.contains("url = \"https://dynupdate.no-ip.com/nic/update?hostname=myhome.example.net\"\nuser = \"me@example.net:(hidden)\"\nuser-agent = \"wick-router-hosting/1\""), "{all}");
        assert_eq!(proposal.impact(), Impact::High);
        let missing = propose(&on(&Simulated::new(), &[]), &DYNDNS2[..1]);
        let says: Vec<&str> = missing.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().any(|s| s.contains("dyndns2 server")) && says.iter().any(|s| s.contains("needs the user name")), "{says:?}");
    }

    /// F-20: the owner's own address, HTTPS only, the secret never in it.
    #[test]
    fn an_own_update_address_carries_the_name_and_never_the_secret() {
        let typed = [
            ("provider", "custom"),
            ("update_address", "https://dyn.example.net/update?host={name}"),
            ("user_name", "me"),
            ("public_name", "myhome.example.net"),
            ("token", TOKEN),
        ];
        let proposal = planned(&Simulated::new(), &typed, &[]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(shown(&proposal).contains("url = \"https://dyn.example.net/update?host=myhome.example.net\"\nuser = \"me:(hidden)\""));
        let mut leaking = typed;
        leaking[1] = ("update_address", "https://dyn.example.net/update?host={name}&x=0123abcd-4567-89ef-0123-456789abcdef");
        let refused = propose(&on(&Simulated::new(), &[]), &leaking);
        assert!(refused.problems().iter().any(|p| p.says.contains("holds the token")));
        assert!(refused.problems().iter().all(|p| !p.says.contains(TOKEN)), "a refusal never repeats the secret");
    }

    /// SEC-9: every curl file every provider writes passes the root
    /// helper's check, and lives in root's own folder.
    #[test]
    fn every_providers_curl_file_passes_the_helpers_check_in_roots_folder() {
        let custom = [
            ("provider", "custom"),
            ("update_address", "https://dyn.example.net/update?host={name}"),
            ("user_name", "me+home@example.net"),
            ("public_name", "myhome.example.net"),
            ("token", TOKEN),
        ];
        let typed: [&[(&str, &str)]; 4] = [
            &[("provider", "duckdns"), ("public_name", "myhome.duckdns.org"), ("token", TOKEN)],
            &[("provider", "desec"), ("public_name", "myhome.dedyn.io"), ("token", TOKEN), ("ipv6_record", "on")],
            &DYNDNS2,
            &custom,
        ];
        let mut files = 0;
        for typed in typed {
            let proposal = planned(&Simulated::new(), typed, &[]);
            assert!(proposal.is_ready(), "{typed:?}: {:?}", proposal.problems());
            for command in proposal.plan().steps.iter().flat_map(|s| s.commands.iter()) {
                if let Command::WriteFile { path, content, .. } = command {
                    if path.ends_with(".curl") {
                        assert!(path.starts_with(&format!("{}/", crate::programs::curl::DDNS_FOLDER)), "{path}");
                        assert_eq!(crate::programs::curl::ddns_file_problem(content), None, "{typed:?}");
                        files += 1;
                    }
                }
            }
        }
        assert_eq!(files, 5, "duckdns, deSEC's two, dyndns2 and an own address");
        assert!(!crate::programs::curl::DDNS_FOLDER.starts_with("/etc/wick/"), "never inside the folder wickd's user owns");
        assert!(CONFIG.starts_with(crate::programs::curl::DDNS_FOLDER) && CONFIG6.starts_with(crate::programs::curl::DDNS_FOLDER));
    }

    /// resolvectl's answer for each name (synthetic), as the board prints it.
    fn resolving(names: &[(&str, &str)]) -> Vec<(Look, Answer)> {
        let line = |name: &str, address: &str| format!("{name}: {address}                      -- link: wlx020000000a90\n");
        names.iter().map(|(name, address)| (crate::programs::resolvectl::query(name), Answer::Text(line(name, address)))).collect()
    }

    /// The settings these typed values make, saved, then one more look
    /// with these answers: the page as it is at the next Apply.
    fn saved_then_looked(board: &Simulated, typed: &[(&str, &str)], extra: &[(Look, Answer)]) -> Concept {
        let first = propose(&on(board, &[]), typed);
        let mut concept = on(board, extra);
        assert!(concept.load(first.settings()).is_ok(), "{:?}", first.problems());
        concept.look(&mut |way: &WayAbout, look: &Look| match extra.iter().find(|(l, _)| l == look) {
            Some((_, answer)) => answer.clone(),
            None if look == &Look::file(dnsmasq::DROP_IN) => Answer::Text(dnsmasq::drop_in()),
            None => board.look(way, look),
        });
        concept
    }

    /// Every update server's name, answered (synthetic), as the look after
    /// a save asks it.
    fn servers() -> Vec<(Look, Answer)> {
        resolving(&[
            ("dynupdate.no-ip.com", "192.0.2.10"),
            ("www.duckdns.org", "192.0.2.11"),
            ("update.dedyn.io", "192.0.2.12"),
            ("update6.dedyn.io", "2001:db8::12"),
            ("dyn.example.net", "192.0.2.13"),
        ])
    }

    /// The proposal these typed values make at the Apply after they were
    /// saved and their update servers looked up (K-85).
    fn planned(board: &Simulated, typed: &[(&str, &str)], extra: &[(Look, Answer)]) -> Proposal {
        let extra: Vec<(Look, Answer)> = extra.iter().cloned().chain(servers()).collect();
        propose(&saved_then_looked(board, typed, &extra), typed)
    }

    /// K-85: the update server's name is looked up first, and the token
    /// goes only to an address on the internet, pinned with `--resolve`:
    /// never the router, a network it is on, or the home's own public
    /// address (the public name's).
    #[test]
    fn the_token_goes_only_to_an_update_server_on_the_internet_pinned_there() {
        let names = resolving(&[
            ("dynupdate.no-ip.com", "192.0.2.10"),
            ("127.0.0.1.nip.io", "127.0.0.1"),
            ("myhome.example.net", "198.51.100.7"),
            ("home.example.net", "198.51.100.7"),
            ("modem.example.net", "192.168.10.1"),
        ]);
        let board = Simulated::new();
        let first = propose(&on(&board, &names), &DYNDNS2);
        assert!(first.is_ready() && !shown(&first).contains("curl "), "looked up before the token goes anywhere: {}", shown(&first));
        let second = propose(&saved_then_looked(&board, &DYNDNS2, &names), &[("update_now", "on")]);
        assert!(shown(&second).contains(" --resolve dynupdate.no-ip.com:443:192.0.2.10 "), "{}", shown(&second));
        for server in ["127.0.0.1.nip.io", "home.example.net", "modem.example.net"] {
            let mut typed = DYNDNS2;
            typed[1] = ("update_server", server);
            let refused = propose(&saved_then_looked(&board, &typed, &names), &[("update_now", "on")]);
            let at_field = refused.problems().iter().any(|p| p.setting.as_deref() == Some("update_server") && p.says.contains(server));
            assert!(at_field && !refused.is_ready(), "{server}: {:?}\n{}", refused.problems(), shown(&refused));
        }
        let mut silent = DYNDNS2;
        silent[1] = ("update_server", "silent.example.net");
        let looked = saved_then_looked(&board, &silent, &names);
        assert!(looked.page().labels().join("\n").contains("silent.example.net has no address the router could find"));
        assert!(!shown(&propose(&looked, &[("update_now", "on")])).contains("curl "), "a name with no answer gets no token");
        let custom = [
            ("provider", "custom"),
            ("update_address", "https://Dyn.Example.net/update?host={name}"),
            ("user_name", "me"),
            ("public_name", "myhome.example.net"),
            ("token", TOKEN),
        ];
        let upper = propose(&on(&board, &[]), &custom);
        assert!(upper.problems().iter().any(|p| p.setting.as_deref() == Some("update_address") && p.says.contains("small letters")));
    }

    /// F-20: after "badauth" the same request is never sent again; a
    /// changed token sends it.
    #[test]
    fn after_an_answer_that_says_stop_the_same_request_is_not_sent_again() {
        let board = Simulated::new();
        let first = planned(&board, &DYNDNS2, &[]);
        let (journal, pending) = (crate::journal::Journal::in_memory(), crate::applier::Pending::nowhere());
        let applied = crate::applier::apply(&board, &journal, &pending, "p-hosting", &WAY, first.plan());
        assert!(applied.is_ok(), "the curl file is written on the board");
        let said = [(Look::file(ANSWER), Answer::Text("badauth\n".into()))];
        let again = planned(&board, &[&DYNDNS2[..], &[("update_now", "on")]].concat(), &said);
        assert!(again.problems().iter().any(|p| p.says.contains("said stop (badauth")), "{:?}", again.problems());
        assert!(on(&board, &said).page().labels().join("\n").contains("user name or the token is wrong"));
        let mut fixed = DYNDNS2;
        fixed[4] = ("token", "another-token-1234");
        assert!(planned(&board, &[&fixed[..], &[("update_now", "on")]].concat(), &said).is_ready());
    }

    /// K-69: a refusal the provider gives by its HTTP status alone (deSEC's
    /// 401 for a wrong token, no dyndns2 word in the body) stops repeats
    /// too; a 429 or a 5xx asks to wait.
    #[test]
    fn a_refusal_by_status_alone_is_not_sent_again() {
        let board = Simulated::new();
        let first = planned(&board, &DYNDNS2, &[]);
        let (journal, pending) = (crate::journal::Journal::in_memory(), crate::applier::Pending::nowhere());
        assert!(crate::applier::apply(&board, &journal, &pending, "p-hosting", &WAY, first.plan()).is_ok());
        let curl = first.plan().steps.iter().flat_map(|s| s.commands.iter()).map(Command::shown).find(|c| c.starts_with("curl "));
        assert!(curl.is_some_and(|c| c.ends_with("--write-out '%output{/var/lib/wick-hosting/ddns-status.txt}%{http_code}'")));
        for (words, status) in [(CURL_V4, STATUS), (CURL_V6, STATUS6)] {
            assert!(words.contains(&format!("%output{{{status}}}%{{http_code}}").as_str()), "the status goes to {status}");
        }
        let said = [
            (Look::file(ANSWER), Answer::Text("{\"detail\": \"Invalid token.\"}\n".into())),
            (Look::file(STATUS), Answer::Text("401".into())),
        ];
        let again = planned(&board, &[&DYNDNS2[..], &[("update_now", "on")]].concat(), &said);
        assert!(again.problems().iter().any(|p| p.says.contains("said stop") && p.says.contains("HTTP 401")), "{:?}", again.problems());
        let busy = [(Look::file(ANSWER), Answer::Text("slow down\n".into())), (Look::file(STATUS), Answer::Text("429".into()))];
        let later = planned(&board, &[&DYNDNS2[..], &[("update_now", "on")]].concat(), &busy);
        assert!(later.problems().iter().any(|p| p.says.contains("trouble of its own")), "{:?}", later.problems());
    }

    /// F-20: after the provider's own trouble, wick waits.
    #[test]
    fn after_the_providers_trouble_wick_waits_before_it_asks_again() {
        let board = Simulated::new();
        let first = planned(&board, &DYNDNS2, &[]);
        let (journal, pending) = (crate::journal::Journal::in_memory(), crate::applier::Pending::nowhere());
        assert!(crate::applier::apply(&board, &journal, &pending, "p-hosting", &WAY, first.plan()).is_ok());
        let answered_at = |at: &str| {
            [
                (Look::file(ANSWER), Answer::Text("911\n".into())),
                (stat::modified(ANSWER), Answer::Text(format!("{at}\n"))),
                (date::utc_now(), Answer::Text("2026-12-01T00:35:58Z\n".into())),
            ]
        };
        let asking = [&DYNDNS2[..], &[("update_now", "on")]].concat();
        let now = stat::seconds_since_1970("2026-12-01T00:35:58Z").unwrap_or_default();
        let soon = planned(&board, &asking, &answered_at(&(now - 60).to_string()));
        assert!(soon.problems().iter().any(|p| p.says.contains("wick waits 1800 s")), "{:?}", soon.problems());
        assert!(planned(&board, &asking, &answered_at(&(now - 3_600).to_string())).is_ready());
    }

    #[test]
    fn the_board_is_behind_another_router_and_runs_a_mesh_vpn() {
        let text = folders_on().page().labels().join("\n");
        assert!(text.contains("192.168.10.212 is private") && text.contains("double NAT"));
        assert!(text.contains("tailscale0, 100.64.0.10"));
        assert!(text.contains("None open, and none could work") && text.contains("Running: tailscale0, 100.64.0.10"));
        assert!(text.contains("the tunnel is the way in") && text.contains("hosting update_now=on"));
    }

    /// K-82: the command shown at the head of this file is the IPv4
    /// request's, word for word.
    #[test]
    fn the_command_at_the_head_of_this_file_is_the_one_the_plan_runs() {
        let head = include_str!("nm_dnsmasq_curl.rs").lines().find_map(|l| l.strip_prefix("//! curl ")).unwrap_or_default();
        let words: Vec<String> = CURL_V4
            .iter()
            .zip(std::iter::once(&"").chain(CURL_V4.iter()))
            .map(|(word, before)| match *before {
                "--resolve" => "<server>:<port>:<address>".to_string(),
                "--max-time" => "<s>".to_string(),
                "--write-out" => format!("'{word}'"),
                _ => word.to_string(),
            })
            .collect();
        assert_eq!(head, words.join(" "));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&folders_on(), &[("services", "")]).plan().is_empty());
    }
}
