//! The PPPoE way of running the uplink: a login on the cable, through a
//! NetworkManager `pppoe` profile.
//!
//! In plain words: on many DSL and fibre lines the router must log in
//! before the provider lets anything through, with a name and a password
//! the provider gave you, like logging in to a website. The login runs over
//! the cable from the provider's box (a modem or a fibre box) into one of
//! the router's Ethernet ports.
//!
//! Expert terms: PPP over Ethernet (RFC 2516): discovery (PADI, PADO, PADR,
//! PADS), then a PPP session with PAP or CHAP authentication and IPCP for
//! the IPv4 address (IPv6CP, then SLAAC or DHCPv6, for IPv6). The PPPoE
//! header takes 8 bytes, so the largest packet is 1492 (RFC 2516 section
//! 7: the MRU "MUST NOT be negotiated to a larger size than 1492"; RFC
//! 4638's larger size is not offered). TCP sessions are kept under it by
//! the MSS clamp (address sharing's "Fix the packet size"). Often the
//! provider also wants a VLAN tag (7, 101...): the login then runs on the
//! tagged interface (`pppoe.parent=<port>.<id>`, [`port`](super::port)).
//!
//! NetworkManager 1.46: `connection.type=pppoe`, `pppoe.parent` (the
//! Ethernet port, or its tagged interface), `pppoe.username`,
//! `pppoe.password`; `ppp.mtu` and `ppp.mru` (0 means 1492 for PPPoE); with
//! a parent, `connection.interface-name` names the PPP interface
//! (`ppp0`). NetworkManager runs `pppd` for it (package `ppp`, which
//! NetworkManager only recommends): a declared need (nm-settings-nmcli(5),
//! "pppoe setting" and "ppp setting").
//!
//! The password is a secret: it is kept in `uplink.json` (owner-only) and
//! in the profile file (mode 0600), never on a command line, a page or in a
//! plan's text (docs/standard.md F-06, F-07). So, like the Wi-Fi client
//! way, this way writes the whole profile file, and when it adopted a
//! profile someone else made, the first change asks for the password once.
//!
//! Which profile: the one named in this way's own settings, or the active
//! PPPoE profile with the road to the internet; with none, a new one,
//! `wick-uplink-pppoe`, on the cable port the owner chooses (the first
//! Ethernet port that is not a phone, until they do). The board has no DSL
//! or fibre line, so this way is not in use there; its plans are tested
//! with hand-written answers.
//!
//! **Handing over** ([`Way::HANDOVER`], round-3 judging CD3-01, NW3-06,
//! UI3-02): the uplink's three ways pass the job between them. Choosing
//! PPPoE under Way (or under "WAN Connection Type" in the old layouts) on
//! a cable uplink is one plan: the cable's stop leaves its port only the
//! link (no address), then this way writes its profile on that port and
//! logs in. This way's own stop keeps its profile and password but takes
//! it down and stops it coming up by itself
//! ([`super::park_profile`]).
//!
//! What it reads: the profile list and device list (and each Ethernet
//! port's driver), the profile's plain fields and its PPPoE fields
//! (`pppoe.parent,pppoe.username,ppp.mtu`, never the password), the tagged
//! profile's file when there is one, the PPP device's addresses, `ip -j
//! addr`, the IPv4 and IPv6 routes, and the internet check when it is on.
//!
//! What Apply does, as one step: with a VLAN, write the tagged profile
//! (`wick-uplink-vlan`, no address of its own); write the whole PPPoE
//! profile file (owner-only, the password marked secret); `nmcli connection
//! reload`; bring the tagged profile up, then `nmcli --wait <s> connection
//! up <profile>`, which must log in and get an address within the time
//! limit or the step fails. Undo puts the old files back (the applier),
//! reloads, and brings the old profiles up again. High impact.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{
    Allow, Answer, Answers, Change, Changes, Command, Field, FieldKind, Look, Need, Parameter, Plan, Problem, Step, Thing, Tuning, Way,
    WayAbout,
};

use super::port::{self, MacChoice, VLAN_ID, VLAN_PROFILE};
use super::{
    check_look, default_route_devices, is_uuid, notice, see_interface, see_ports, see_tethers, settings_from_profile, tether_looks, Seen,
    Settings, Uplink, BRING_UP, JOIN_SECONDS, PROFILE_FIELDS, READ_DRIVER, READ_PROFILE, RELOAD,
};
use crate::net::IfName;
use crate::programs::keyfile::{self, Keyfile};
use crate::programs::nmcli::{self, is_safe_profile_name, Profile};
use crate::programs::{curl, ip};

/// NetworkManager's name for a PPPoE profile's type.
const PPPOE: &str = "pppoe";

/// The profile a new PPPoE uplink gets.
const NEW_PROFILE: &str = "wick-uplink-pppoe";

/// The PPP interface a new profile names (`connection.interface-name`).
const PPP_INTERFACE: &str = "ppp0";

/// The longest login name or password this page takes.
const LOGIN_MOST: usize = 128;

/// The PPPoE fields this way reads. Never the password: nmcli shows
/// secrets only with `-s`, which no way declares.
pub const PPPOE_FIELDS: &str = "pppoe.parent,pppoe.username,ppp.mtu";

pub const READ_PPPOE: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", PPPOE_FIELDS, "connection", "show", "*"] };

/// The largest packet of the PPPoE session: 1492 at most (RFC 2516,
/// section 7), and 1280 at least (RFC 8200, section 5).
pub const MTU: Parameter = Parameter {
    key: "mtu",
    label: "Largest packet (MTU)",
    help:
        "The largest packet the login session carries, in bytes. PPPoE takes 8 bytes of each 1500, so 1492 unless the provider says less.",
    unit: "bytes",
    default: 1_492,
    min: 1_280,
    max: 1_492,
};

pub const WAY: WayAbout = WayAbout {
    job: "uplink",
    id: "pppoe",
    title: "Login on the cable (PPPoE, NetworkManager)",
    trade_off: "The usual way onto DSL and many fibre lines: the router logs in with the provider's name and password (and its VLAN, if it has one); packets are 8 bytes smaller, each change rewrites the whole profile file and logs in again, and it needs pppd installed.",
    reads: &[
        nmcli::READ_LIST,
        nmcli::READ_DEVICE_LIST,
        nmcli::READ_DEVICE,
        READ_PROFILE,
        READ_PPPOE,
        READ_DRIVER,
        Allow::File { path: "/etc/NetworkManager/system-connections/wick-uplink-vlan.nmconnection" },
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        curl::READ_PROBE,
    ],
    changes: &[
        Change::high(
            Allow::File { path: "/etc/NetworkManager/system-connections/*.nmconnection" },
            "writes the uplink's profiles: the login name and password, the port, the VLAN and the packet size",
        ),
        Change::high(RELOAD, "makes NetworkManager read its profile files again; a new profile may log in at once"),
        Change::high(BRING_UP, "logs in again: the internet drops while the line logs in and gets an address"),
        Change::high(super::AUTOCONNECT, "stops the login's profile from coming up by itself when the uplink moves to another way, or lets it again on undo"),
        Change::high(super::TAKE_DOWN, "logs out of the line when the uplink moves to another way: the internet goes through the new one"),
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the login", install: "apt install network-manager" },
        Need { thing: Thing::Program("pppd"), why: "is the PPP program NetworkManager runs for the login", install: "apt install ppp" },
    ],
    source: file!(),
};

pub struct Pppoe;

/// The login name the provider gave: 1 to 128 visible characters, no
/// spaces (`name@provider.example`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LoginName(String);

impl LoginName {
    pub fn parse(text: &str) -> Result<LoginName, String> {
        let visible = text.bytes().all(|b| (0x21..0x7f).contains(&b));
        if text.is_empty() || text.len() > LOGIN_MOST || !visible {
            return Err(format!("The login name must be 1 to {LOGIN_MOST} plain characters without spaces, as the provider wrote it."));
        }
        Ok(LoginName(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for LoginName {
    type Error = String;
    fn try_from(text: String) -> Result<LoginName, String> {
        if text.is_empty() {
            Ok(LoginName::default())
        } else {
            LoginName::parse(&text)
        }
    }
}

impl From<LoginName> for String {
    fn from(name: LoginName) -> String {
        name.0
    }
}

/// The login password: 1 to 128 plain characters, not starting or ending
/// with a space. Empty means "not known". `{:?}` never shows it.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LoginPassword(String);

impl LoginPassword {
    pub fn parse(text: &str) -> Result<LoginPassword, String> {
        let plain = text.bytes().all(|b| (0x20..0x7f).contains(&b));
        if text.len() > LOGIN_MOST || !plain || text.starts_with(' ') || text.ends_with(' ') {
            return Err(format!("The login password must be 1 to {LOGIN_MOST} plain characters, not starting or ending with a space."));
        }
        Ok(LoginPassword(text.to_string()))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The password itself: only for the profile file, marked secret there.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for LoginPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() { "LoginPassword(not known)" } else { "LoginPassword((hidden))" })
    }
}

impl TryFrom<String> for LoginPassword {
    type Error = String;
    fn try_from(text: String) -> Result<LoginPassword, String> {
        LoginPassword::parse(&text)
    }
}

impl From<LoginPassword> for String {
    fn from(password: LoginPassword) -> String {
        password.0
    }
}

/// This way's own settings. Stored in `uplink.json` under `way_settings`
/// (owner-only: it holds the password).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    /// The NetworkManager profile (a new one is `wick-uplink-pppoe`).
    pub profile: String,
    /// The Ethernet port the line is on (`end0`): adopted from a running
    /// login, else the first Ethernet port that is not a phone; on the
    /// form as "Cable port of the line".
    #[serde(default, skip_serializing_if = "IfName::is_empty")]
    pub port: IfName,
    pub user: LoginName,
    /// Empty when wickd does not know it.
    pub password: LoginPassword,
    /// The owner typed a password in this change. Never stored.
    #[serde(skip)]
    pub password_typed: bool,
    /// The packet size and VLAN tag ([`MTU`], [`VLAN_ID`]).
    #[serde(default, skip_serializing_if = "Tuning::is_empty")]
    pub tuning: Tuning,
}

/// What only this way needs from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub profile: Option<Profile>,
    /// The PPP interface (`ppp0`).
    pub interface: Option<String>,
    /// The profile's plain fields and its PPPoE fields, as printed.
    pub fields: BTreeMap<String, String>,
    pub pppoe_fields: BTreeMap<String, String>,
    /// The tagged profile from the list and its file, when there is one.
    pub vlan_profile: Option<Profile>,
    pub vlan_file: Option<String>,
    pub has_default: bool,
}

impl Facts {
    fn get(&self, key: &str) -> String {
        self.pppoe_fields.get(key).map(|v| v.trim().to_string()).unwrap_or_default()
    }

    /// The packet size the profile holds now (0 there means 1492).
    fn mtu_now(&self) -> i64 {
        self.get("ppp.mtu").parse::<i64>().ok().filter(|m| *m > 0).unwrap_or(MTU.default)
    }
}

/// The profile this way drives: the one in its own settings, or the active
/// PPPoE profile with the road to the internet.
fn choose(own: &Own, profiles: &[Profile], defaults: &[String]) -> Option<Profile> {
    if !own.profile.is_empty() {
        return profiles.iter().find(|p| p.name == own.profile).cloned();
    }
    let mut found: Vec<&Profile> = profiles.iter().filter(|p| p.kind == PPPOE && p.active).collect();
    found.sort_by_key(|p| !p.device.as_ref().is_some_and(|d| defaults.contains(d)));
    found.first().map(|p| (*p).clone())
}

/// The parent the login runs on: the port, or its tagged interface.
fn parent(own: &Own) -> String {
    match u16::try_from(own.tuning.get(&VLAN_ID)).unwrap_or(0) {
        0 => own.port.to_string(),
        id => port::vlan_interface(own.port.as_str(), id),
    }
}

/// The cable port a new login goes on when none runs: the first Ethernet
/// port NetworkManager knows that is not a phone shared over USB.
fn first_cable_port(seen: &Seen) -> Option<IfName> {
    let phone = |port: &String| seen.phones.iter().any(|(p, _)| p == port);
    seen.ethernet_ports.iter().filter(|p| !phone(p)).find_map(|p| IfName::parse(p).ok())
}

impl Way<Uplink> for Pppoe {
    type Own = Own;
    type Facts = Facts;
    const PARAMETERS: &'static [Parameter] = &[MTU, VLAN_ID];
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks =
            vec![nmcli::list(), nmcli::device_list(), ip::addresses(), ip::routes_v4(), ip::routes_v6(), Look::file(&port::vlan_path())];
        looks.extend(tether_looks(seen));
        if let Some(profile) = &facts.profile {
            looks.push(nmcli::show(PROFILE_FIELDS, &profile.name));
            looks.push(nmcli::show(PPPOE_FIELDS, &profile.name));
        }
        if let Some(interface) = &facts.interface {
            looks.push(nmcli::device(interface));
            if settings.check_internet {
                looks.push(check_look(settings, interface));
            }
        }
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let mut seen =
            Seen { medium: "a login on the cable (PPPoE)".into(), source: "NetworkManager (nmcli) and ip".into(), ..Seen::default() };
        let mut facts = Facts::default();
        see_ports(&mut seen, answers);
        see_tethers(&mut seen, answers);
        let profiles = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
        facts.vlan_profile = profiles.iter().find(|p| p.name == VLAN_PROFILE).cloned();
        match answers.get(&Look::file(&port::vlan_path())) {
            Some(Answer::Text(text)) => facts.vlan_file = Some(text.clone()),
            Some(Answer::Failed(why)) => seen.notes.push(format!("{} could not be read: {why}", port::vlan_path())),
            _ => {}
        }
        let defaults = default_route_devices(answers);
        facts.profile = choose(own, &profiles, &defaults);
        let Some(profile) = facts.profile.clone() else {
            seen.notes.push("No PPPoE profile is active, so the router is not logged in to a line now.".to_string());
            return (seen, facts);
        };
        seen.profile = Some(profile.name.clone());
        facts.interface = profile.device.clone().filter(|d| profile.active && crate::net::is_interface_name(d));
        if let Some(interface) = facts.interface.clone() {
            facts.has_default = defaults.contains(&interface);
            see_interface(&mut seen, settings, &interface, answers);
        }
        for (look, into, what) in [
            (nmcli::show(PROFILE_FIELDS, &profile.name), &mut facts.fields, "profile"),
            (nmcli::show(PPPOE_FIELDS, &profile.name), &mut facts.pppoe_fields, "PPPoE settings"),
        ] {
            match answers.get(&look) {
                Some(Answer::Text(text)) => *into = nmcli::parse_fields(text),
                Some(Answer::Failed(why)) => seen.notes.push(format!("The {what} of {} could not be read: {why}", profile.name)),
                _ => {}
            }
        }
        seen.fixed = Some(false);
        let vlan = facts.vlan_file.as_deref().and_then(port::vlan_id_in);
        let row = |a: &str, b: &str, c: String| (a.to_string(), b.to_string(), c);
        let user = facts.get("pppoe.username");
        seen.port_rows = vec![
            row("Logs in on", "pppoe.parent", facts.get("pppoe.parent")),
            row("Provider VLAN", "802.1Q VLAN id", vlan.map_or("none".to_string(), |id| format!("{id} (profile {VLAN_PROFILE})"))),
            row("Largest packet", "PPP MTU and MRU, bytes", facts.mtu_now().to_string()),
            row("Login name", "pppoe.username", if user.is_empty() { "none".into() } else { wick_core::plan::shown(&user, LOGIN_MOST) }),
        ];
        (seen, facts)
    }

    fn tuning(own: &mut Own) -> Option<&mut Tuning> {
        Some(&mut own.tuning)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.profile.as_ref().is_some_and(|p| p.kind == PPPOE && p.active) && facts.has_default
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let parent = facts.get("pppoe.parent");
        let tagged = facts
            .vlan_file
            .as_deref()
            .filter(|file| port::key_in(file, "connection", "interface-name").as_deref() == Some(parent.as_str()));
        let port_name = match tagged {
            Some(file) => port::key_in(file, "vlan", "parent").unwrap_or_default(),
            None => parent.clone(),
        };
        let mut own = Own {
            profile: facts.profile.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
            port: IfName::parse(&port_name).ok().or_else(|| first_cable_port(seen)).unwrap_or_default(),
            user: LoginName::parse(&facts.get("pppoe.username")).unwrap_or_default(),
            ..Own::default()
        };
        own.tuning.set(&MTU, facts.mtu_now());
        own.tuning.set(&VLAN_ID, i64::from(tagged.and_then(port::vlan_id_in).unwrap_or(0)));
        (settings_from_profile(&facts.fields), own)
    }

    fn fields(&self, own: &Own) -> Vec<Field> {
        vec![
            Field::new(
                "pppoe_port",
                "Cable port of the line",
                "pppoe.parent: the Ethernet port (WAN port) the PPPoE session runs on",
                "The router's Ethernet port the provider's box (DSL modem or fibre box) is plugged into, like end0.",
                FieldKind::Text { max_len: crate::net::IFNAMSIZ_MOST },
                own.port.as_str(),
            ),
            Field::new(
                "pppoe_user",
                "Login name",
                "PPPoE user name (PAP/CHAP)",
                "The name the provider gave you for the line, exactly as written, often like name@provider.example.",
                FieldKind::Text { max_len: LOGIN_MOST },
                own.user.as_str(),
            ),
            Field::new(
                "pppoe_password",
                "Login password",
                "PPPoE password (secret)",
                "The line's password from the provider. Leave empty to keep the current one. It is kept only in this router's own files, readable by their owner alone.",
                FieldKind::Secret { max_len: LOGIN_MOST },
                "",
            ),
        ]
    }

    fn take(&self, own: &mut Own, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(port) = changes.get("pppoe_port").map(str::trim) {
            match IfName::parse(port) {
                Ok(port) => own.port = port,
                Err(why) => problems.push(Problem::about("pppoe_port", why)),
            }
        }
        if let Some(name) = changes.get("pppoe_user") {
            match LoginName::parse(name.trim()) {
                Ok(name) => own.user = name,
                Err(why) => problems.push(Problem::about("pppoe_user", why)),
            }
        }
        match changes.get("pppoe_password").filter(|p| !p.is_empty()).map(LoginPassword::parse) {
            Some(Ok(password)) => {
                own.password = password;
                own.password_typed = true;
            }
            Some(Err(why)) => problems.push(Problem::about("pppoe_password", why)),
            None => {}
        }
        problems
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems = Vec::new();
        if new.fixed {
            problems.push(Problem::about(
                "addressing",
                "A PPPoE line gets its address from the provider when it logs in (IPCP); choose Automatic.",
            ));
        }
        if own.port.is_empty() {
            problems.push(Problem::about("pppoe_port", "Choose the cable port the provider's box is plugged into, like end0."));
        } else if !seen.ethernet_ports.is_empty() && !seen.ethernet_ports.iter().any(|p| p == own.port.as_str()) {
            problems.push(Problem::about(
                "pppoe_port",
                format!("{} is not one of this router's Ethernet ports ({}).", own.port, seen.ethernet_ports.join(", ")),
            ));
        }
        let profile = facts.profile.as_ref().map_or(NEW_PROFILE.to_string(), |p| p.name.clone());
        if !is_safe_profile_name(&profile) {
            problems.push(Problem::general(format!(
                "The profile \"{profile}\" has a name this page does not put in a file name or on a command line (letters, digits, ., _, - and @ only)."
            )));
        }
        if let Some(p) = &facts.profile {
            if p.kind != PPPOE {
                problems.push(Problem::general(format!("The profile {} is not a PPPoE profile ({}).", p.name, p.kind)));
            }
            if p.filename.as_deref() != Some(keyfile::path(&p.name).as_str()) {
                problems.push(Problem::general(format!(
                    "The profile {} is not kept in {}, the one file this way writes. Change it in NetworkManager directly.",
                    p.name,
                    keyfile::path(&p.name)
                )));
            }
        }
        if facts.vlan_profile.is_some() && facts.vlan_file.is_none() {
            problems.push(Problem::general(format!(
                "A profile named {VLAN_PROFILE} exists, but not in {}, the one file this way writes; remove or rename it in NetworkManager first.",
                port::vlan_path()
            )));
        }
        if !problems.is_empty() || !rewrites(own, facts) {
            return problems;
        }
        if own.user.as_str().is_empty() {
            problems.push(Problem::about("pppoe_user", "Give the login name the provider gave you."));
        }
        if own.password.is_empty() {
            problems.push(Problem::about(
                "pppoe_password",
                format!("NetworkManager keeps the password of {profile} to itself, and this way writes the whole profile file: type the login password once to change this uplink."),
            ));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        if !rewrites(own, facts) {
            return Plan::empty();
        }
        let profile = facts.profile.as_ref().map_or(NEW_PROFILE.to_string(), |p| p.name.clone());
        let vlan = u16::try_from(own.tuning.get(&VLAN_ID)).unwrap_or(0);
        let interface = facts.fields.get("connection.interface-name").filter(|i| crate::net::is_interface_name(i)).cloned();
        let uuid = facts.fields.get("connection.uuid").filter(|u| is_uuid(u)).cloned();
        let Some(file) = profile_file(&profile, uuid.as_deref(), interface.as_deref().unwrap_or(PPP_INTERFACE), own) else {
            return Plan::empty();
        };
        let wait = new.tuning.get(&JOIN_SECONDS).to_string();
        let up = |name: &str| Command::program_with("nmcli", ["--wait", &wait, "connection", "up", name].map(String::from).to_vec());
        let reload = Command::program("nmcli", &["connection", "reload"]);
        let mut step = Step::new(format!("Log in on {} as {} (profile {profile}) and bring the uplink up", parent(own), own.user.as_str()));
        match (vlan, &facts.vlan_file) {
            (0, Some(_)) => step = step.run(Command::remove_file(&port::vlan_path())),
            (0, None) => {}
            (id, _) => {
                let Some(tag) = port::vlan_file(own.port.as_str(), id, None, None, 0, &MacChoice::default()) else { return Plan::empty() };
                step = step.run(Command::write_file(&port::vlan_path(), tag));
            }
        }
        let secret = own.password.expose();
        step = step.run(Command::write_file(&keyfile::path(&profile), file).hiding(secret).hiding(&keyfile::escape(secret)));
        step = step.run(reload.clone());
        if vlan > 0 {
            step = step.run(up(VLAN_PROFILE));
        }
        step = step.run(up(&profile)).undo(reload);
        if facts.vlan_profile.as_ref().is_some_and(|p| p.active) {
            step = step.undo(up(VLAN_PROFILE));
        }
        if facts.profile.as_ref().is_some_and(|p| p.active) {
            step = step.undo(up(&profile));
        }
        Plan::new(vec![step.notice(notice(seen))])
    }

    /// Hand the uplink to another way: log out and keep the profile, with
    /// its password, for a return ([`super::park_profile`]).
    fn stop(&self, settings: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Step> {
        facts.profile.as_ref().map(|p| super::park_profile(p, "the login on the cable", settings)).unwrap_or_default()
    }
}

/// Must the files be written? When what NetworkManager shows differs from
/// the wanted login, port, VLAN or packet size, when the owner typed a
/// password, or when there is no profile yet.
fn rewrites(own: &Own, facts: &Facts) -> bool {
    let vlan = u16::try_from(own.tuning.get(&VLAN_ID)).unwrap_or(0);
    let vlan_now = facts.vlan_file.as_deref().and_then(port::vlan_id_in).unwrap_or(0);
    let Some(_) = &facts.profile else { return !own.user.as_str().is_empty() };
    own.password_typed
        || facts.get("pppoe.username") != own.user.as_str()
        || facts.get("pppoe.parent") != parent(own)
        || facts.mtu_now() != own.tuning.get(&MTU)
        || vlan != vlan_now
}

/// The whole PPPoE profile file, from checked values only. An existing
/// profile keeps its id (`uuid`).
fn profile_file(profile: &str, uuid: Option<&str>, interface: &str, own: &Own) -> Option<String> {
    let mtu = own.tuning.get(&MTU).to_string();
    let mut file =
        Keyfile::new("Written by wick-router (uplink, PPPoE). Every value comes from a checked setting; the plan showed this whole file.")
            .group("connection")
            .set("id", profile);
    if let Some(uuid) = uuid {
        file = file.set("uuid", uuid);
    }
    file.set("type", PPPOE)
        .set("interface-name", interface)
        .set("autoconnect", "true")
        .group("pppoe")
        .set("parent", &parent(own))
        .set("username", own.user.as_str())
        .set("password", own.password.expose())
        .group("ppp")
        .set("mtu", &mtu)
        .set("mru", &mtu)
        .group("ethernet")
        .group("ipv4")
        .set("method", "auto")
        .group("ipv6")
        .set("method", "auto")
        .set("addr-gen-mode", "stable-privacy")
        .set(super::SEND_NO_HOSTNAME.0, super::SEND_NO_HOSTNAME.1)
        .render()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    /// WB3-18: the login's profile asks the provider for an IPv6 prefix
    /// without the router's name (IPv4 comes over PPP, with no DHCP).
    #[test]
    fn the_logins_profile_never_sends_the_routers_name_to_the_provider() {
        let file = profile_file("wick-uplink-pppoe", None, PPP_INTERFACE, &Own::default()).unwrap_or_default();
        assert!(file.contains("[ipv6]\nmethod=auto\naddr-gen-mode=stable-privacy\ndhcp-send-hostname=false\n"), "{file}");
    }

    const DSL_FILE: &str = "/etc/NetworkManager/system-connections/dsl.nmconnection";

    /// A router logged in over PPPoE on `end0` (hand-written answers; the
    /// board has no DSL line): profile `dsl` on `ppp0` holds the road out.
    fn dsl(way: &WayAbout, look: &Look) -> Answer {
        match look {
            _ if look == &nmcli::list() => Answer::Text(format!(
                "# synthetic\ndsl:00000000-0000-4000-8000-00000000000e:pppoe:ppp0:yes:{DSL_FILE}\nwick-lan:00000000-0000-4000-8000-000000000001:bridge:br-wick:yes:/etc/NetworkManager/system-connections/wick-lan.nmconnection\n"
            )),
            _ if look == &nmcli::show(PROFILE_FIELDS, "dsl") => Answer::Text(
                "# synthetic\nconnection.id:dsl\nconnection.uuid:00000000-0000-4000-8000-00000000000e\nconnection.type:pppoe\nconnection.interface-name:ppp0\nipv4.method:auto\nipv4.addresses:\nipv4.gateway:\nipv4.dns:\n".into(),
            ),
            _ if look == &nmcli::show(PPPOE_FIELDS, "dsl") => {
                Answer::Text("# synthetic\npppoe.parent:end0\npppoe.username:home123@isp.example\nppp.mtu:0\n".into())
            }
            _ if look == &nmcli::device("ppp0") => Answer::Text(
                "# synthetic\nGENERAL.STATE:100 (connected)\nGENERAL.CONNECTION:dsl\nIP4.ADDRESS[1]:203.0.113.45/32\nIP4.GATEWAY:203.0.113.1\nIP4.DNS[1]:203.0.113.53\n".into(),
            ),
            _ if look == &ip::routes_v4() => {
                Answer::Text(r#"[{"dst":"default","dev":"ppp0","protocol":"static","metric":50,"flags":[]},{"dst":"10.77.0.0/24","dev":"br-wick","protocol":"kernel","scope":"link","flags":[]}]"#.into())
            }
            _ => Simulated::new().look(way, look),
        }
    }

    fn adopted() -> Concept {
        let sim = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| sim.has(thing));
        concept.adopt(&mut dsl);
        concept.look(&mut dsl);
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    fn says(proposal: &Proposal) -> String {
        proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_running_pppoe_login_is_adopted_without_its_password() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("pppoe"));
        let settings = concept.settings();
        for expected in ["\"profile\": \"dsl\"", "\"port\": \"end0\"", "\"user\": \"home123@isp.example\"", "\"password\": \"\""] {
            assert!(settings.contains(expected), "{expected} in {settings}");
        }
        assert!(!settings.contains("\"mtu\""), "1492 is the default: {settings}");
        let page = concept.page().labels().join("\n");
        for expected in ["ppp0 (a login on the cable (PPPoE))", "203.0.113.45/32", "Logs in on", "1492", "home123@isp.example"] {
            assert!(page.contains(expected), "{expected} in {page}");
        }
    }

    #[test]
    fn changing_the_adopted_login_asks_for_its_password_once() {
        let proposal = propose(&adopted(), &[("mtu", "1480")]);
        assert!(says(&proposal).contains("type the login password once"), "{}", says(&proposal));
        assert!(propose(&adopted(), &[("check_internet", "on")]).plan().is_empty(), "nothing to rewrite, no password asked");
    }

    /// K-37: with a login password saved, sending the field empty keeps it:
    /// the form shows no change for it, and the rewritten profile hides it.
    #[test]
    fn an_empty_login_password_keeps_the_saved_one() {
        let mut concept = adopted();
        let saved = concept.settings().replace("\"password\": \"\"", "\"password\": \"kept-line-secret\"");
        concept.load(&saved).unwrap_or_else(|why| panic!("{why}"));
        let smaller = propose(&concept, &[("pppoe_password", ""), ("mtu", "1480")]);
        assert!(smaller.is_ready(), "the saved password is used, none asked: {}", says(&smaller));
        assert!(smaller.settings().contains("kept-line-secret"));
        let mut kept = super::super::concept();
        kept.load(smaller.settings()).unwrap_or_else(|why| panic!("{why}"));
        let labels: Vec<String> =
            wick_core::screen::changed_fields(&concept.fields(), &kept.fields()).into_iter().map(|r| r.label).collect();
        assert!(!labels.iter().any(|l| l == "Login password") && !labels.is_empty(), "{labels:?}");
        let written = smaller.plan().steps[0].commands[0].shown();
        assert!(written.contains("password=(hidden)") && !written.contains("kept-line-secret"), "{written}");
    }

    #[test]
    fn logging_in_writes_the_whole_profile_owner_only_and_never_shows_the_password() {
        let secret = "s3cretZq;pa\\wqrd";
        let proposal = propose(&adopted(), &[("pppoe_password", secret)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert!(shown[0].starts_with(&format!("write {DSL_FILE}:")), "{shown:?}");
        for line in [
            "type=pppoe",
            "interface-name=ppp0",
            "[pppoe]\nparent=end0\nusername=home123@isp.example\npassword=(hidden)",
            "[ppp]\nmtu=1492\nmru=1492",
            "[ipv4]\nmethod=auto",
        ] {
            assert!(shown[0].contains(line), "{line} in {}", shown[0]);
        }
        assert_eq!(shown[1..], ["nmcli connection reload", "nmcli --wait 15 connection up dsl"]);
        assert_eq!(
            step.undo.iter().map(Command::shown).collect::<Vec<_>>(),
            ["nmcli connection reload", "nmcli --wait 15 connection up dsl"]
        );
        assert!(step.commands[0].holds_a_secret(), "written owner-only");
        let everything = format!("{shown:?} {:?} {:?}", proposal.plan(), adopted().page().labels());
        assert!(!everything.contains("s3cretZq") && !everything.contains("wqrd"), "the password is never shown");
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_provider_vlan_puts_the_login_on_the_tagged_interface() {
        let proposal = propose(&adopted(), &[("pppoe_password", "line-pass"), ("vlan_id", "7")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert!(shown[0].contains("[vlan]\nparent=end0\nid=7") && shown[0].contains("[ipv4]\nmethod=disabled"), "{}", shown[0]);
        assert!(shown[1].contains("parent=end0.7"), "{}", shown[1]);
        assert_eq!(
            shown[2..],
            ["nmcli connection reload", "nmcli --wait 15 connection up wick-uplink-vlan", "nmcli --wait 15 connection up dsl"]
        );
    }

    #[test]
    fn a_fixed_address_and_a_packet_larger_than_pppoe_carries_are_refused() {
        let fixed = propose(&adopted(), &[("addressing", "fixed")]);
        assert!(says(&fixed).contains("PPPoE line gets its address from the provider"), "{}", says(&fixed));
        assert!(!propose(&adopted(), &[("mtu", "1500")]).is_ready(), "RFC 2516 section 7: at most 1492");
    }

    #[test]
    fn a_login_name_or_password_that_could_break_the_file_is_refused() {
        for bad in ["two words", "", &"x".repeat(129), "tab\there"] {
            assert!(LoginName::parse(bad).is_err(), "{bad:?}");
        }
        assert!(LoginPassword::parse(" lead").is_err() && LoginPassword::parse("line\nbreak").is_err());
        assert_eq!(format!("{:?}", LoginPassword::parse("hunter2").unwrap_or_default()), "LoginPassword((hidden))");
    }

    #[test]
    fn pppd_is_a_need_with_its_install_command() {
        assert!(WAY.needs.iter().any(|n| n.thing == Thing::Program("pppd") && n.install == "apt install ppp"));
    }

    #[test]
    fn the_plan_runs_through_the_simulated_board() {
        let sim = Simulated::new();
        let proposal = propose(&adopted(), &[("pppoe_password", "line-pass")]);
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(sim.run(&WAY, command).is_ok(), "{}", command.short());
        }
    }
}
