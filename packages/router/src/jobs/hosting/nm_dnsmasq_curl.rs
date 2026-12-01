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
//! of mode 0600, `/etc/wick/hosting/ddns.curl`, holding the address (and,
//! for deSEC, the user and token), and runs
//!
//! ```text
//! curl --disable --config /etc/wick/hosting/ddns.curl --proto =https --tlsv1.2 --fail --silent --show-error --max-time <s> --create-dirs --output /var/lib/wick-hosting/ddns-answer.txt
//! ```
//!
//! `--disable` first, so no other curl configuration is read; `--proto
//! =https`, so nothing but HTTPS with its certificate checked. The answer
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

use super::{duckdns_label, parse_service, Hosting, Provider, Seen, Service, Settings, UPDATE_SECONDS};
use crate::net::DomainName;
use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::{hostapd, hostname, ip, iw, nft, nmcli};

/// This job's file in wick's shared hosts folder.
const HOSTS_FILE: &str = "/etc/wick/dnsmasq/hosts.d/hosting";
/// Name lookup's files (another job's; read only), named once in
/// `programs/dnsmasq.rs`.
const NAME_LOOKUP_HOSTS: &str = dnsmasq::NAME_LOOKUP_HOSTS;
const NAME_LOOKUP_DROP_IN: &str = dnsmasq::NAME_LOOKUP_DROP_IN;
/// The curl configuration that holds the provider's address and token.
const CONFIG: &str = "/etc/wick/hosting/ddns.curl";
/// Where curl writes the provider's answer.
const ANSWER: &str = "/var/lib/wick-hosting/ddns-answer.txt";
/// The most of the provider's answer the page shows.
const ANSWER_SHOWN: usize = 80;
/// The mesh VPN interface on the board (Tailscale).
const MESH_VPN: &str = "tailscale0";

/// The file door forwarding writes its table to (A22, A23): its rules say
/// which doors are open, by their comments (`door <name>`). Named once in
/// `programs/nft.rs`.
const DOORS_FILE: &str = nft::DOORS.file;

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
        dnsmasq::READ_DROP_IN,
        Allow::File { path: NAME_LOOKUP_HOSTS },
        Allow::File { path: NAME_LOOKUP_DROP_IN },
        Allow::File { path: DOORS_FILE },
        Allow::File { path: ANSWER },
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
        Change::high(
            Allow::Program {
                program: "curl",
                args: &[
                    "--disable",
                    "--config",
                    CONFIG,
                    "--proto",
                    "=https",
                    "--tlsv1.2",
                    "--fail",
                    "--silent",
                    "--show-error",
                    "--max-time",
                    "?",
                    "--create-dirs",
                    "--output",
                    ANSWER,
                ],
            },
            "tells the provider your home's internet address under your public name; anyone can look it up, and undo cannot take it back",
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
    pub config: Option<String>,
    pub domain: Option<DomainName>,
}

impl Way<Hosting> for NmDnsmasqCurl {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = dnsmasq::shared_home_looks(own.profile());
        looks.extend(
            [HOSTS_FILE, NAME_LOOKUP_HOSTS, NAME_LOOKUP_DROP_IN, CONFIG, ANSWER, hostname::FILE, DOORS_FILE, crate::net::ADMIN_NAMES_FILE]
                .into_iter()
                .map(Look::file)
                .chain([ip::routes_v4()]),
        );
        looks
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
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
        let (hosts, config, answer) = (file(HOSTS_FILE), file(CONFIG), file(ANSWER));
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
        seen.provider_said = answer.map(|t| wick_core::plan::shown(t.lines().next().unwrap_or_default(), ANSWER_SHOWN));
        uplink(answers, &mut seen);
        (seen, Facts { home, hosts, config, domain })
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

    fn check(&self, _old: &Settings, new: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        if new.services.is_empty() {
            return Vec::new();
        }
        facts.home.problem().map(Problem::general).into_iter().collect()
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
        match (config_text(new), &new.token) {
            (Some(config), Some(token)) => {
                let config_changes = facts.config.as_deref() != Some(config.as_str());
                if config_changes || new.update_now {
                    let mut step = Step::new("Tell the provider your home's internet address");
                    if config_changes {
                        step = step.run(Command::write_file(CONFIG, config).hiding(token.reveal()));
                    }
                    let seconds = new.tuning.get(&UPDATE_SECONDS).to_string();
                    let args = [
                        "--disable",
                        "--config",
                        CONFIG,
                        "--proto",
                        "=https",
                        "--tlsv1.2",
                        "--fail",
                        "--silent",
                        "--show-error",
                        "--max-time",
                        &seconds,
                        "--create-dirs",
                        "--output",
                        ANSWER,
                    ];
                    steps.push(step.run(Command::program("curl", &args)).notice(
                        "The provider learns your home's internet address and publishes it under your name. Undo cannot take that back: the name keeps pointing here until the next update.",
                    ));
                }
            }
            _ if facts.config.is_some() => {
                steps.push(
                    Step::new("Forget the public name: remove the provider's token from the router").run(Command::remove_file(CONFIG)),
                );
            }
            _ => {}
        }
        Plan::new(steps)
    }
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

/// The curl configuration for the chosen provider: `url = "..."` (and
/// `user = "..."` for deSEC). curl(1), `--config`: one option per line,
/// a value in double quotes. The name and token are checked types without
/// quotes, backslashes, spaces or new lines.
fn config_text(s: &Settings) -> Option<String> {
    let name = s.public_name.as_ref()?;
    let token = s.token.as_ref()?.reveal();
    let header = "# Written by wick-router (hosting). Holds the provider's token: owner-only, never shown.";
    match s.provider {
        Provider::None => None,
        Provider::DuckDns => {
            let label = duckdns_label(name)?;
            Some(format!("{header}\nurl = \"https://www.duckdns.org/update?domains={label}&token={token}\"\n"))
        }
        Provider::Desec => Some(format!("{header}\nurl = \"https://update.dedyn.io/?hostname={name}\"\nuser = \"{name}:{token}\"\n")),
    }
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
        let concept = folders_on();
        let proposal = propose(&concept, &[("provider", "duckdns"), ("public_name", "myhome.duckdns.org"), ("token", TOKEN)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let write = &step.commands[0];
        assert!(write.holds_a_secret(), "a file holding a secret is written owner-only (0600)");
        assert!(write.shown().contains("url = \"https://www.duckdns.org/update?domains=myhome&token=(hidden)\""));
        let curl = step.commands[1].shown();
        assert_eq!(
            curl,
            "curl --disable --config /etc/wick/hosting/ddns.curl --proto =https --tlsv1.2 --fail --silent --show-error --max-time 15 --create-dirs --output /var/lib/wick-hosting/ddns-answer.txt"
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
        let text = config_text(&s).unwrap_or_default();
        assert!(text.contains("url = \"https://update.dedyn.io/?hostname=myhome.dedyn.io\"\nuser = \"myhome.dedyn.io:"));
    }

    #[test]
    fn the_board_is_behind_another_router_and_runs_a_mesh_vpn() {
        let text = folders_on().page().labels().join("\n");
        assert!(text.contains("192.168.10.212 is private") && text.contains("double NAT"));
        assert!(text.contains("tailscale0, 100.64.0.10"));
        assert!(text.contains("None open, and none could work") && text.contains("Running: tailscale0, 100.64.0.10"));
        assert!(text.contains("the tunnel is the way in") && text.contains("hosting update_now=on"));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&folders_on(), &[("services", "")]).plan().is_empty());
    }
}
