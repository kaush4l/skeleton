//! The hosting job: give a service at home a name, and maybe a public one.
//!
//! In plain words: a photo server or a game server at home lives at an
//! address like 10.77.0.20 and a door (a port) like 8080. Nobody remembers
//! that. This page gives it a name the whole home can use
//! (`photos.home.arpa`), shown as the address to open. It can also keep a
//! **public name** (like `myhome.duckdns.org`) pointing at your home's
//! internet address, which changes from time to time: that is dynamic DNS.
//! Reaching the service from outside is a separate choice with real costs:
//! a door open to everyone (door forwarding), or a private tunnel only your
//! own devices can use. This page compares them; it opens nothing itself.
//!
//! Expert terms: local A/AAAA records under `home.arpa` (RFC 8375) in a
//! hosts file dnsmasq reads; dynamic DNS through a provider's HTTPS update
//! API (DuckDNS, deSEC; the standard alternative is DNS UPDATE, RFC 2136,
//! with TSIG, RFC 8945, not offered yet); double NAT detection (a private
//! RFC 1918 or shared RFC 6598 uplink address); docs/standard.md O-07, O-08,
//! F-04, F-06, F-07, K-03.
//!
//! The provider's token is a secret: it is stored in `hosting.json`
//! (owner-only), written only into a curl configuration file of mode 0600,
//! and never put on a command line, in a page, in the journal or in an MCP
//! answer. `{:?}` shows "(hidden)".
//!
//! An update runs when the owner applies with "Send an update now"
//! (`update_now`, a request that is never stored). To repeat it, the
//! Schedules page runs that same request at set times (a timetable line
//! like `ddns daily 06:00 hosting update_now=on`); the page says so. There
//! is no update on an address change and no back off: each scheduled run is
//! one request. Reaching a service from outside is the Door forwarding page
//! (a door open to everyone) or the Tunnel page (only your own devices);
//! this page only reads what they left on the machine, the doors' file
//! (`programs::nft::DOORS`) and the running tunnels, and compares the two
//! (A23: jobs meet on the machine, never in each other's settings).

pub mod nm_dnsmasq_curl;

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::net::{DomainName, HostName};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "hosting",
    title: "Hosting",
    expert: "local service names (home.arpa A/AAAA records), dynamic DNS over HTTPS (DuckDNS, deSEC), reach from outside compared",
    summary: "Give a service at home a name and a way to reach it.",
    parameters: &[MOST_SERVICES, UPDATE_SECONDS],
    guide: include_str!("../../../../../docs/manual/hosting.md"),
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const MOST_SERVICES: Parameter = Parameter {
    key: "most_services",
    label: "Most services",
    help: "How many named services the list may hold.",
    unit: "services",
    default: 64,
    min: 1,
    max: 1_024,
};

pub const UPDATE_SECONDS: Parameter = Parameter {
    key: "update_seconds",
    label: "Longest an update may take",
    help:
        "A public-name update still running after this long is stopped. wickd's own command time limit (20 s unless changed) also applies.",
    unit: "seconds",
    default: 15,
    min: 5,
    max: 120,
};

/// The shortest and longest token this page takes.
const TOKEN_LENGTH: std::ops::RangeInclusive<usize> = 8..=128;

pub struct Hosting;

/// What the owner wants. Stored as `hosting.json` (owner-only: it holds the
/// provider's token).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub services: Vec<Service>,
    pub provider: Provider,
    /// The public name the provider keeps pointing home.
    pub public_name: Option<DomainName>,
    pub token: Option<Token>,
    /// A request, not a setting: send an update in this plan. Never stored.
    #[serde(skip)]
    pub update_now: bool,
    #[serde(default)]
    pub tuning: Tuning,
}

/// A service at home: `photos` at `10.77.0.20`, door `8080`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub name: HostName,
    pub address: IpAddr,
    pub port: u16,
}

/// Who keeps the public name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    /// No public name.
    #[default]
    None,
    /// DuckDNS: `<name>.duckdns.org`, updated with
    /// `https://www.duckdns.org/update?domains=<name>&token=<token>`; it
    /// answers `OK` or `KO`.
    DuckDns,
    /// deSEC: any name it serves (`<name>.dedyn.io` is free), updated with
    /// `https://update.dedyn.io/?hostname=<name>` and the token as the
    /// password; it answers `good`.
    Desec,
}

impl Provider {
    const ALL: [Provider; 3] = [Provider::None, Provider::DuckDns, Provider::Desec];

    pub fn word(self) -> &'static str {
        match self {
            Provider::None => "none",
            Provider::DuckDns => "duckdns",
            Provider::Desec => "desec",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Provider::None => "No public name",
            Provider::DuckDns => "DuckDNS (name.duckdns.org)",
            Provider::Desec => "deSEC (name.dedyn.io, or your own domain there)",
        }
    }
}

/// A provider's update token: 8 to 128 of the characters a web address
/// carries as they are (RFC 3986 "unreserved": letters, digits, `-`, `.`,
/// `_`, `~`), so it can never break out of the curl file it is written into.
/// It is never shown: `{:?}` and every page print "(hidden)".
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Token(String);

impl Token {
    pub fn parse(text: &str) -> Result<Token, String> {
        let unreserved = |c: char| c.is_ascii_alphanumeric() || "-._~".contains(c);
        if !TOKEN_LENGTH.contains(&text.len()) || !text.chars().all(unreserved) {
            return Err(format!(
                "The token must be {} to {} letters, digits, -, ., _ or ~, as the provider gave it.",
                TOKEN_LENGTH.start(),
                TOKEN_LENGTH.end()
            ));
        }
        Ok(Token(text.to_string()))
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(wick_core::plan::HIDDEN)
    }
}

impl TryFrom<String> for Token {
    type Error = String;
    fn try_from(text: String) -> Result<Token, String> {
        Token::parse(&text)
    }
}

impl From<Token> for String {
    fn from(token: Token) -> String {
        token.0
    }
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The local domain name lookup answers for (`home.arpa` unless its file
    /// says otherwise).
    pub domain: String,
    /// Names name lookup already gives (its own file, read only).
    pub taken: Vec<String>,
    /// The router's own names.
    pub router_names: Vec<String>,
    /// The names wickd's own pages answer to, as wickd published them at
    /// start ([`crate::net::ADMIN_NAMES_FILE`]); none when it wrote no file.
    pub admin_names: Vec<String>,
    /// The uplink's own address, and whether it is private (another router
    /// in front: double NAT).
    pub uplink_address: Option<IpAddr>,
    pub behind_another_router: bool,
    /// A mesh VPN (Tailscale) interface with an address.
    pub mesh_vpn: Option<String>,
    /// WireGuard tunnels with an address (`wg0, 10.8.0.1`), as the tunnel
    /// job leaves them on the machine.
    pub wireguard: Vec<String>,
    /// The doors door forwarding opened (its table's file, A23): their
    /// names. `None`: it has written no table.
    pub doors: Option<Vec<String>>,
    /// The provider's last answer, cleaned and cut short.
    pub provider_said: Option<String>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for Hosting {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let most = usize::try_from(s.tuning.get(&MOST_SERVICES)).unwrap_or(0);
        let mut fields = vec![
            Field::new(
                "services",
                "Services at home",
                "local A/AAAA records (hosts file), with the service's port",
                "One per line: a name, the device's address and the service's door (port). The name works at home only.",
                FieldKind::Lines { example: "photos 10.77.0.20 8080".into(), max_lines: most },
                s.services.iter().map(|v| format!("{} {} {}", v.name, v.address, v.port)).collect::<Vec<_>>().join("\n"),
            ),
            Field::new(
                "provider",
                "Public name provider",
                "dynamic DNS service (HTTPS update API)",
                "Who keeps a public name pointing at your home's internet address. The provider learns your address each time it is updated.",
                FieldKind::Choice { options: Provider::ALL.iter().map(|p| Choice::new(p.word(), p.label())).collect() },
                s.provider.word(),
            ),
            Field::new(
                "public_name",
                "Public name",
                "dynamic DNS host name",
                "The whole name, like myhome.duckdns.org or myhome.dedyn.io.",
                FieldKind::Text { max_len: crate::net::NAME_MOST },
                s.public_name.as_ref().map(DomainName::to_string).unwrap_or_default(),
            ),
            Field::new(
                "token",
                "Provider token",
                "update token (secret; kept in a 0600 file, never on a command line)",
                "The token the provider gave you. Leave empty to keep the one saved.",
                FieldKind::Secret { max_len: *TOKEN_LENGTH.end() },
                "",
            ),
            Field::new(
                "update_now",
                "Send an update now",
                "dynamic DNS update (one request; a schedule can repeat it)",
                "Tells the provider your home's address in this plan.",
                FieldKind::Toggle,
                "off",
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        match changes.lines("services", parse_service) {
            Some(Ok(list)) => s.services = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        if let Some(provider) = changes.get("provider").and_then(|w| Provider::ALL.into_iter().find(|p| p.word() == w)) {
            s.provider = provider;
        }
        match changes.get("public_name").map(str::trim) {
            None => {}
            Some("") => s.public_name = None,
            Some(text) => match DomainName::parse(text) {
                Ok(name) => s.public_name = Some(name),
                Err(why) => problems.push(Problem::about("public_name", why)),
            },
        }
        if let Some(text) = changes.get("token") {
            match Token::parse(text) {
                Ok(token) => s.token = Some(token),
                // The text is never repeated: it may be the secret.
                Err(why) => problems.push(Problem::about("token", why)),
            }
        }
        s.update_now = changes.get("update_now") == Some("on");
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check_settings(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// The numbers hosting measures now: the services named at home, the
/// names name lookup already gives, the doors open from the internet,
/// whether another router stands in front (double NAT), and the private
/// roads in (a mesh VPN, WireGuard).
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let in_front = match seen.uplink_address {
        Some(_) => Reading::State {
            words: if seen.behind_another_router { "yes: the uplink's address is private" } else { "no" }.into(),
            good: Some(!seen.behind_another_router),
        },
        None => Reading::Unknown("the uplink's address was not read".into()),
    };
    let doors = match &seen.doors {
        Some(doors) => count(doors.len()),
        None => Reading::Count(0),
    };
    vec![
        Metric::new("services_named", "Services named at home", "local DNS records for home services", count(s.services.len())),
        Metric::new("names_taken", "Names already given", "local DNS names (name lookup's file)", count(seen.taken.len())),
        Metric::new("doors_open", "Doors open from the internet", "port forwards (door forwarding's table)", doors),
        Metric::new("behind_another_router", "Another router in front", "double NAT", in_front),
        Metric::new(
            "private_roads_in",
            "Private roads in",
            "mesh VPN and WireGuard interfaces with an address",
            count(usize::from(seen.mesh_vpn.is_some()) + seen.wireguard.len()),
        ),
    ]
}

/// `photos 10.77.0.20 8080`.
fn parse_service(line: &str) -> Result<Service, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, address, port] = words.as_slice() else {
        return Err("write a name, an address and a port, separated by spaces.".into());
    };
    let name = HostName::parse(name)?;
    let address = address.parse::<IpAddr>().map_err(|_| format!("\"{address}\" is not an address like 10.77.0.20."))?;
    let port = port.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(|| format!("\"{port}\" is not a port from 1 to 65535."))?;
    Ok(Service { name, address, port })
}

fn check_settings(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    if s.services.len() as i64 > s.tuning.get(&MOST_SERVICES) {
        problems.push(Problem::about("services", format!("At most {} services (Most services).", s.tuning.get(&MOST_SERVICES))));
    }
    for (index, service) in s.services.iter().enumerate() {
        let name = service.name.as_str();
        if s.services[..index].iter().any(|other| other.name == service.name) {
            problems.push(Problem::about("services", format!("The name {name} is listed twice.")));
        }
        if seen.taken.iter().any(|t| t == name) {
            problems.push(Problem::about("services", format!("{name} is already a local name on the Name lookup page; use another name.")));
        }
        if seen.router_names.iter().any(|own| own.eq_ignore_ascii_case(name)) {
            problems.push(Problem::about("services", format!("{name} is the router's own name.")));
        }
        if is_an_admin_name(&seen.admin_names, name, &seen.domain) {
            problems.push(Problem::about(
                "services",
                format!(
                    "{name} is a name you use for the router's own pages (hostnames in wickd.json); pointing it anywhere else could send your password to a look-alike page."
                ),
            ));
        }
        let broadcast = matches!(service.address, IpAddr::V4(a) if a.is_broadcast());
        if service.address.is_unspecified() || service.address.is_multicast() || service.address.is_loopback() || broadcast {
            problems.push(Problem::about("services", format!("{} is not one device's address.", service.address)));
        }
    }
    if s.provider != Provider::None {
        match &s.public_name {
            None => problems.push(Problem::about("public_name", "Say which public name the provider keeps.")),
            Some(name) if s.provider == Provider::DuckDns && duckdns_label(name).is_none() => problems.push(Problem::about(
                "public_name",
                format!("{name} is not a DuckDNS name: write one name under duckdns.org, like myhome.duckdns.org."),
            )),
            Some(name) if name.labels() < 2 => {
                problems.push(Problem::about("public_name", format!("{name} is not a whole name, like myhome.dedyn.io.")))
            }
            Some(_) => {}
        }
        if s.token.is_none() {
            problems.push(Problem::about("token", "The provider's token is needed to update the name."));
        }
    }
    if s.update_now && s.provider == Provider::None {
        problems.push(Problem::about("update_now", "Choose a public name provider first."));
    }
    problems
}

/// Is `name` (alone, or under the local `domain`) one of the names wickd's
/// own pages answer to? The same rule name lookup keeps for its local
/// names (architecture A43). It belongs beside [`crate::net::admin_names`],
/// so both jobs call one function: until it moves there (the move is asked
/// of the name lookup lane in docs/judging/b3-links.md), it is here, two
/// lines long.
fn is_an_admin_name(admin_names: &[String], name: &str, domain: &str) -> bool {
    let with_domain = format!("{name}.{domain}").to_ascii_lowercase();
    admin_names.iter().any(|admin| admin.eq_ignore_ascii_case(name) || *admin == with_domain)
}

/// `myhome` from `myhome.duckdns.org`; `None` for any other shape.
pub fn duckdns_label(name: &DomainName) -> Option<&str> {
    name.as_str().strip_suffix(".duckdns.org").filter(|label| !label.contains('.'))
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut local = vec![Node::heading("Services at home")];
    if s.services.is_empty() {
        local.push(Node::muted("None yet. Name a service below: a name, its device's address and its port."));
    } else {
        let rows = s
            .services
            .iter()
            .map(|v| {
                let host = match v.address {
                    IpAddr::V6(a) => format!("[{a}]"),
                    IpAddr::V4(a) => a.to_string(),
                };
                vec![Node::code(format!("http://{}.{}:{}/", v.name, seen.domain, v.port)), Node::body(format!("{host}:{}", v.port))]
            })
            .collect();
        let columns = vec![ColumnName::new("open at home", "URL"), ColumnName::new("device and door", "address:port")];
        local.push(Node::Table { columns, rows });
        local.push(Node::muted("Type the address into a browser at home. (Most services speak http; use https:// if yours does.)"));
        local.push(Node::muted(GUESTS_SEE_THE_NAMES));
    }
    let said = seen.provider_said.clone().unwrap_or_else(|| "nothing yet".into());
    let public = match (&s.provider, &s.public_name) {
        (Provider::None, _) | (_, None) => Node::muted("No public name. Choose a provider below if you want one."),
        (provider, Some(name)) => Node::body(format!("{name}, kept by {} (token hidden). Last answer: {said}.", provider.label())),
    };
    let public = vec![
        Node::anchor("public-name"),
        Node::heading("Public name"),
        public,
        Node::body("To keep the name up to date by itself, give the Schedules page a line like \"ddns daily 06:00 hosting update_now=on\": each run sends one update, the same plan every time."),
        Node::link("Schedules", Action::open("schedules")),
    ];
    let address = match (seen.uplink_address, seen.behind_another_router) {
        (Some(a), true) => format!("The uplink's address {a} is private: another router shares one internet address, so a door from outside cannot reach you here (double NAT)."),
        (Some(a), false) => format!("The uplink's address {a} is public: a door from outside could reach a device at home."),
        (None, _) => "The uplink's address could not be read.".to_string(),
    };
    let mut tunnels: Vec<String> = seen.mesh_vpn.iter().cloned().collect();
    tunnels.extend(seen.wireguard.iter().cloned());
    let tunnel = if tunnels.is_empty() {
        "No tunnel is running: the Tunnel page makes one (WireGuard or Tailscale).".to_string()
    } else {
        format!("Running: {}. Your own devices reach home through it, with no door open.", tunnels.join("; "))
    };
    let (door_badge, door_says) = match (&seen.doors, seen.behind_another_router) {
        (Some(doors), true) if !doors.is_empty() => (
            Node::badge("cannot work here", Status::Warning),
            format!(
                "Door forwarding has {} open ({}), but another router in front takes the knocks first (double NAT): they never arrive.",
                doors.len(),
                doors.join(", ")
            ),
        ),
        (Some(doors), false) if !doors.is_empty() => (
            Node::badge("open", Status::Warning),
            format!(
                "Door forwarding has {} open ({}): anyone on the internet can knock there; scanners will.",
                doors.len(),
                doors.join(", ")
            ),
        ),
        (_, true) => (
            Node::badge("cannot work here", Status::Neutral),
            "None open, and none could work: another router in front shares one internet address (double NAT).".to_string(),
        ),
        _ => (
            Node::badge("none open", Status::Neutral),
            "None open. Door forwarding opens one; anyone on the internet can then knock, and scanners will.".to_string(),
        ),
    };
    let rows = vec![
        vec![Node::body("A door open to everyone"), Node::muted("port forwarding (DNAT)"), door_badge, Node::body(door_says)],
        vec![
            Node::body("A private tunnel"),
            Node::muted("VPN (WireGuard, Tailscale)"),
            if tunnels.is_empty() { Node::badge("none running", Status::Neutral) } else { Node::badge("running", Status::Ok) },
            Node::body(format!("Only your own devices get in. {tunnel}")),
        ],
    ];
    let columns = vec![
        ColumnName::new("how", "method"),
        ColumnName::new("expert term", "term"),
        ColumnName::new("here", "status"),
        ColumnName::new("what it costs", "trade-off"),
    ];
    let mut outside = vec![Node::heading("Reach from outside"), Node::body(address), Node::Table { columns, rows }];
    let no_door_works = seen.behind_another_router || seen.doors.as_ref().is_none_or(Vec::is_empty);
    if no_door_works && !tunnels.is_empty() {
        outside.push(Node::body("Here, the tunnel is the way in: it works behind another router, and only your own devices can use it."));
    }
    outside.push(Node::row(vec![
        Node::link("Door forwarding", Action::open("door-forwarding")),
        Node::link("Tunnel", Action::open("tunnel")),
    ]));
    outside.push(Node::muted("This page never opens a door, and never publishes the router's own settings page."));
    let mut facts = vec![Node::muted(format!("Read from: {}.", seen.source))];
    for note in &seen.notes {
        facts.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let not_here = Node::not_here(&[
        (
            "certificates",
            "Certificates for a service at home (ACME, Let's Encrypt): later. It needs a public name and an open door, or a DNS provider's token; the admin page itself is reached over Tailscale instead.",
        ),
        (
            "reverse-proxy",
            "One front door that passes web requests to services at home by name (a reverse proxy, caddy or nginx): later; neither program is on the board.",
        ),
    ]);
    Node::column(vec![Node::card(local), Node::card(public), Node::card(outside), Node::card(facts), not_here])
}

/// Every network NetworkManager shares hands its dnsmasq one folder, so
/// the names this job writes in `hosts.d` are answered on the guest network
/// too (round-3 NW3-11; the guest network's page says the same).
pub const GUESTS_SEE_THE_NAMES: &str = "Guests can look these names up too: the guest network's name server reads the same folder as the home network's (NetworkManager gives every shared network's dnsmasq one). The guest wall still drops every connection from a guest to a home device.";

/// The concept: this job with its way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Hosting).way(nm_dnsmasq_curl::NmDnsmasqCurl).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::on_the_board(concept());
        assert!(matches!(on_board("behind_another_router"), Some(Reading::State { good: Some(_), .. })));
        assert_eq!(on_board("services_named"), Some(Reading::Count(0)));
    }

    #[test]
    fn an_uplink_address_nobody_read_says_so() {
        let metrics = metrics(&Settings::default(), &Seen::default());
        assert!(metrics.iter().any(|m| m.id == "behind_another_router" && matches!(m.reading, Reading::Unknown(_))));
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    fn seen() -> Seen {
        Seen { domain: "home.arpa".into(), taken: vec!["printer".into()], router_names: vec!["wick-board".into()], ..Seen::default() }
    }

    #[test]
    fn a_service_line_is_a_name_an_address_and_a_port() {
        assert!(parse_service("photos 10.77.0.20 8080").is_ok());
        for bad in [
            "photos 10.77.0.20",
            "photos 10.77.0.20 0",
            "photos 10.77.0.20 70000",
            "-x 10.77.0.20 80",
            "wpad 10.77.0.20 80",
            "a.b 10.77.0.20 80",
        ] {
            assert!(parse_service(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_name_name_lookup_or_the_router_already_has_is_refused() {
        let services = ["printer 10.77.0.9 631", "Wick-Board 10.77.0.1 80", "photos 10.77.0.20 80", "photos 10.77.0.21 80"];
        let s = Settings { services: services.iter().filter_map(|l| parse_service(l).ok()).collect(), ..Settings::default() };
        let all = says(&check_settings(&s, &seen()));
        assert!(all.contains("already a local name") && all.contains("router's own name") && all.contains("photos is listed twice"));
    }

    /// K-4: the rule name lookup keeps (architecture A43), here too.
    #[test]
    fn a_service_may_not_take_a_name_the_owner_uses_for_the_routers_pages() {
        let seen = Seen { admin_names: vec!["router.home.arpa".into(), "wick".into()], ..seen() };
        for line in ["router 10.77.0.66 80", "Wick 10.77.0.66 80"] {
            let s = Settings { services: parse_service(line).into_iter().collect(), ..Settings::default() };
            let all = says(&check_settings(&s, &seen));
            assert!(all.contains("a name you use for the router's own pages"), "{line}: {all}");
        }
        let s = Settings { services: parse_service("photos 10.77.0.20 80").into_iter().collect(), ..Settings::default() };
        assert!(check_settings(&s, &seen).is_empty());
    }

    /// NW3-11: the page says guests can look the names up.
    #[test]
    fn the_page_says_guests_can_look_the_names_up_but_never_reach_them() {
        let s = Settings { services: parse_service("photos 10.77.0.20 8080").into_iter().collect(), ..Settings::default() };
        let page = draw_page(&s, &Seen::default()).labels().join("\n");
        assert!(page.contains("Guests can look these names up too") && page.contains("still drops every connection"), "{page}");
    }

    #[test]
    fn a_duckdns_name_must_be_one_name_under_duckdns_org() {
        let name = |t: &str| DomainName::parse(t).ok();
        let token = Token::parse("0123abcd-4567-89ef-0123-456789abcdef").ok();
        let s = Settings { provider: Provider::DuckDns, public_name: name("a.b.duckdns.org"), token: token.clone(), ..Settings::default() };
        assert!(says(&check_settings(&s, &seen())).contains("not a DuckDNS name"));
        let s = Settings { public_name: name("myhome.duckdns.org"), ..s };
        assert!(check_settings(&s, &seen()).is_empty());
        let s = Settings { token: None, ..s };
        assert!(says(&check_settings(&s, &seen())).contains("token is needed"));
    }

    #[test]
    fn a_token_is_strict_and_never_shown() {
        let token = Token::parse("i-T3b1h_OI-H9ab8tRS98stGtURe").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(format!("{token:?}"), "(hidden)");
        let s = Settings { token: Some(token), ..Settings::default() };
        assert!(!format!("{s:?}").contains("i-T3b1h"));
        for bad in ["short", "has space in it", "quote\"breaks", "back\\slash00", "new\nline-token", &"x".repeat(129)] {
            assert!(Token::parse(bad).is_err(), "{bad:?}");
        }
        assert!(Token::parse("quote\"breaks").is_err_and(|e| !e.contains("quote")), "a refusal never repeats the text");
    }
}
