//! The native-probes way of doing health checks: knock without helpers
//! where the standard library can, use a small program where it cannot.
//!
//! - TCP, HTTP and DNS checks are probes the machine does itself
//!   ([`wick_core::Probe`], `packages/router/src/probe.rs`): no program is
//!   started, each has the "Wait for an answer" time limit as one deadline
//!   for the whole test (a slow or chatty server cannot stretch it), and
//!   each reads at most a kilobyte back. They leave by the main routing
//!   table.
//! - HTTPS checks run curl (F-53): the build carries no TLS library, and
//!   the board has curl already. See [`https_look`] for each switch, what it
//!   trusts and what it never sends.
//! - Ping checks run `ping -n -c 1 -w <seconds> [-I <interface>] --
//!   <address>` (iputils, `programs/iputils.rs`, the same reader diagnostics
//!   uses): an ICMP socket needs a system call the standard library does not
//!   offer without `unsafe` code. `-I` binds the test to one uplink, so
//!   "is this uplink working?" is asked of that uplink and not of whichever
//!   road the main table picks (docs/standard.md O-01).
//! - Service checks run `systemctl show -p ActiveState --value
//!   <unit>.service`: up when systemd says `active`.
//!
//! What is read for the page: the armed list ([`super::ARMED`]) and the
//! results file ([`super::STATE`]). The probes themselves are asked by the
//! server's health tick, with this way's declaration, on its own clock; a
//! page view sends none.
//!
//! What Apply does: writes the armed list when it differs from the
//! settings, and not at all while nothing is armed and the settings arm no
//! check (high impact: it decides what the router tests and where it
//! sends tests). Undo: the applier puts the old list back (or removes it).
//! The health tick writes the results file through the machine with this
//! declaration too (rated low: nothing acts on it but pages and load
//! balancing).

use std::net::{IpAddr, SocketAddr};

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Probe, ProbeKind, Problem, Step, Thing, Way, WayAbout};

use super::{read_armed, read_state, Armed, Check, HealthChecks, Sample, Seen, Settings, Target, ARMED, STATE};
use crate::programs::{iputils, systemctl};

/// Is a program on the router running?
pub const READ_UNIT_STATE: Allow = Allow::Program { program: "systemctl", args: &["show", "-p", "ActiveState", "--value", "*.service"] };

/// What an HTTPS check prints: the status code, a space, and the seconds
/// to the first byte of the answer (curl's write-out variables; the page's
/// own length is not the server's speed, ARCH-27). Then the same again on
/// the error output, after [`HTTPS_MARK`], with curl's exit code: a failed
/// program's answer is its error lines, and a page over the cap still came
/// with its status (`%{stderr}` from curl 7.63, `%{exitcode}` from 7.75).
/// `\n` is curl's own word for a new line: no control character goes on
/// the command line.
const HTTPS_WRITE_OUT: &str = "%{http_code} %{time_starttransfer}%{stderr}\\nwick-status %{http_code} %{time_starttransfer} %{exitcode}\\n";

/// The word before the status on curl's error output.
const HTTPS_MARK: &str = "wick-status";

/// curl's exit code for a page larger than `--max-filesize` (curl(1), "63").
const CURL_FILE_TOO_BIG: &str = "63";

/// What an HTTPS check says it is, as the plain web probe does.
const HTTPS_USER_AGENT: &str = "wick-router-health-check";

/// An HTTPS check's words ([`https_look`]); each `?` is, in order, the
/// most bytes of the page it reads, the time limit, the pinned address and
/// the page.
const HTTPS_ARGS: &[&str] = &[
    "--disable",
    "--silent",
    "--show-error",
    "--globoff",
    "--output",
    "/dev/null",
    "--user-agent",
    HTTPS_USER_AGENT,
    "--write-out",
    HTTPS_WRITE_OUT,
    "--proto",
    "=https",
    "--max-filesize",
    "?",
    "--max-time",
    "?",
    "--resolve",
    "?",
    "?",
];

/// Ask a web server over HTTPS.
pub const READ_HTTPS: Allow = Allow::Program { program: "curl", args: HTTPS_ARGS };

pub const WAY: WayAbout = WayAbout {
    job: "health-checks",
    id: "native-probes",
    title: "Native probes",
    trade_off: "TCP, HTTP and DNS tests need no helper program and have exact time limits; they follow the main routing table. HTTPS, ping and service checks start a small program each time (curl, ping, systemctl): the build carries no TLS library.",
    reads: &[
        Allow::Probe(ProbeKind::Tcp),
        Allow::Probe(ProbeKind::Http),
        Allow::Probe(ProbeKind::Dns),
        iputils::READ_PING,
        iputils::READ_PING_THROUGH,
        READ_UNIT_STATE,
        READ_HTTPS,
    ],
    changes: &[
        Change::high(
            Allow::File { path: ARMED },
            "decides what the router tests and where it sends tests every few seconds; those places learn the router's address, and a list could map the home network",
        ),
        Change::low(
            Allow::File { path: STATE },
            "records the latest results; only pages and load balancing read them, and nothing is changed because of them",
        ),
    ],
    needs: &[
        Need { thing: Thing::Program("ping"), why: "sends ping checks", install: "apt install iputils-ping" },
        Need { thing: Thing::Program("systemctl"), why: "says whether a program on the router runs", install: "apt install systemd" },
    ],
    source: file!(),
};

pub struct Native;

/// What only this way needs: the armed list's text as it is now, to plan
/// nothing when it already matches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub armed_text: Option<String>,
}

impl Way<HealthChecks> for Native {
    type Own = ();
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        vec![Look::file(ARMED), Look::file(STATE)]
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let mut seen = Seen {
            source: format!("the armed list {ARMED} and the results file {STATE}, written by wickd's health tick"),
            ..Seen::default()
        };
        let mut facts = Facts::default();
        match answers.get(&Look::file(ARMED)) {
            Some(Answer::Text(text)) => {
                facts.armed_text = Some(text.clone());
                match read_armed(text) {
                    Ok(armed) => seen.armed = Some(armed),
                    Err(why) => seen.notes.push(why),
                }
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The armed list could not be read: {why}")),
            _ => {}
        }
        match answers.get(&Look::file(STATE)) {
            Some(Answer::Text(text)) => match read_state(text) {
                Ok(state) => seen.state = Some(state),
                Err(why) => seen.notes.push(why),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("The results could not be read: {why}")),
            _ => {}
        }
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, _facts: &Facts) -> bool {
        // The only way: whatever is armed is this way's.
        true
    }

    fn adopt(&self, seen: &Seen, _facts: &Facts) -> (Settings, ()) {
        let Some(armed) = &seen.armed else { return (Settings::default(), ()) };
        let mut settings = Settings { checks: armed.checks.clone(), ..Settings::default() };
        let pairs = [
            (&super::TEST_EVERY, armed.every_seconds),
            (&super::WAIT_FOR_ANSWER, armed.wait_seconds),
            (&super::HTTPS_PAGE_MOST, armed.https_page_kib),
            (&wick_core::health::DOWN_AFTER, u64::from(armed.down_after)),
            (&wick_core::health::UP_AFTER, u64::from(armed.up_after)),
            (&super::HISTORY_KEPT, u64::try_from(armed.history).unwrap_or(0)),
        ];
        for (parameter, value) in pairs {
            settings.tuning.set(parameter, i64::try_from(value).unwrap_or(i64::MAX));
        }
        for parameter in &super::drops::MONITOR_PARAMETERS {
            settings.tuning.set(parameter, armed.monitor.get(parameter));
        }
        (settings, ())
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &Facts) -> Vec<Problem> {
        // Every check the job accepts, this way can run.
        Vec::new()
    }

    fn plan(&self, old: &Settings, new: &Settings, _own: &(), _seen: &Seen, facts: &Facts) -> Plan {
        if nothing_asked(old, new, facts) {
            return Plan::empty();
        }
        let text = Armed::from_settings(new).text();
        if facts.armed_text.as_deref() == Some(text.as_str()) {
            return Plan::empty();
        }
        let checks = new.checks.len();
        let step = Step::new(format!("Arm {checks} health check(s) for wickd's health tick"))
            .run(Command::write_file(ARMED, text))
            .notice("From the next tick, the router sends these tests every interval. Nothing else changes.");
        Plan::new(vec![step])
    }
}

/// Nothing is asked (round-5 K-66): the form came back unchanged from a
/// router where nothing is armed, and it arms no check. Writing the armed
/// list then would be a step ("Arm 0 health check(s)") for nobody's change;
/// the first check the owner adds writes it. Settings with checks whose
/// list is gone from the machine are armed again, unchanged or not.
fn nothing_asked(old: &Settings, new: &Settings, facts: &Facts) -> bool {
    old == new && new.checks.is_empty() && facts.armed_text.is_none()
}

/// The question the health tick asks the machine for one check, with
/// "Wait for an answer" as its time limit and, over HTTPS, "Most of a page
/// an HTTPS check reads" as its cap.
pub fn probe_look(check: &Check, wait_seconds: u64, page_bytes: u64) -> Look {
    let timeout_ms = u32::try_from(wait_seconds.saturating_mul(1000)).unwrap_or(u32::MAX);
    match &check.target {
        Target::Ping { address, via } => iputils::ping_through(&address.to_string(), wait_seconds, via.as_deref()),
        Target::Tcp { address } => Look::Probe(Probe::Tcp { address: *address, timeout_ms }),
        Target::Http { address, host, path, tls: true, .. } => https_look(address, host, path, wait_seconds, page_bytes),
        Target::Http { address, host, path, tls: false, .. } => {
            Look::Probe(Probe::Http { address: *address, host: host.clone(), path: path.clone(), timeout_ms })
        }
        Target::Dns { server, name } => Look::Probe(Probe::Dns { server: *server, name: name.clone(), timeout_ms }),
        Target::Service { unit } => systemctl::active_state(unit),
    }
}

/// One HTTPS check, as curl asks it (curl(1), "curl - transfer a URL").
///
/// What it trusts: the system's certificates, because curl checks the
/// server's certificate chain and the name in it by default and no switch
/// here turns that off (`-k, --insecure` is never given; nor `--cacert`
/// or `--capath`); the host the line names, which is the name the
/// certificate must carry and the name sent in the TLS hello and the Host
/// header; and the address the line names, used instead of a name lookup
/// (`--resolve <host:port:addr>`: "Provide a custom address for a specific
/// host and port pair"), so the test asks the server the owner chose and
/// no lookup can move it. The time limit is "Wait for an answer"
/// (`-m, --max-time`: the most the whole operation may take).
///
/// What it never sends or reads: no curl file of settings (`-q, --disable`,
/// first: the curlrc file is not read); no cookie (`-b`), password (`-u`,
/// `-n`), header (`-H`) or body (`-d`): a plain GET; nothing in the clear
/// (`--proto =https`: only HTTPS may be used); no redirect followed (no
/// `-L, --location`, so a 3xx is the answer, judged as A166 says); no URL
/// globbing (`-g, --globoff`: brackets and braces in the path are plain
/// characters, so one line is one request). The body is thrown away
/// (`-o /dev/null`); `-s, --silent` with `-S, --show-error` leaves only a
/// failure's one line; `-w, --write-out` prints the status and the
/// seconds. curl runs with an empty environment (`linux.rs`), so no proxy
/// variable reaches it.
fn https_look(address: &SocketAddr, host: &str, path: &str, wait_seconds: u64, page_bytes: u64) -> Look {
    let port = address.port();
    let pinned = match address.ip() {
        IpAddr::V4(v4) => format!("{host}:{port}:{v4}"),
        IpAddr::V6(v6) => format!("{host}:{port}:[{v6}]"),
    };
    let url = format!("https://{host}:{port}{path}");
    let (bytes, seconds) = (page_bytes.to_string(), wait_seconds.to_string());
    let mut chosen = [bytes.as_str(), seconds.as_str(), pinned.as_str(), url.as_str()].into_iter();
    let args: Vec<&str> = HTTPS_ARGS.iter().map(|word| if *word == "?" { chosen.next().unwrap_or_default() } else { word }).collect();
    Look::command("curl", &args)
}

/// A page over the cap (ARCH-27): curl ended with exit 63, and its error
/// output holds the status and the time after [`HTTPS_MARK`]. They come
/// back as a passing answer prints them, so the check is judged by its
/// status (A166); any other failure stays a failure.
fn capped(why: &str) -> Option<String> {
    let words: Vec<&str> = why.rsplit_once(HTTPS_MARK)?.1.split_whitespace().collect();
    match words.as_slice() {
        [status, seconds, exit, ..] if *exit == CURL_FILE_TOO_BIG && status.parse::<u16>().is_ok() => Some(format!("{status} {seconds}")),
        _ => None,
    }
}

/// curl's `%{time_starttransfer}` (`0.042137` seconds) in whole milliseconds.
fn seconds_as_ms(word: &str) -> Option<u64> {
    let seconds: f64 = word.parse().ok().filter(|s: &f64| s.is_finite() && *s >= 0.0)?;
    // A test's time fits in u64 milliseconds; the cast only drops the fraction.
    Some((seconds * 1000.0).round() as u64)
}

/// The most a result's words may be.
const SAYS_MOST: usize = 120;

/// One answer as a result: passed or not, how long it took, what happened.
pub fn sample(check: &Check, answer: &Answer, at: &str) -> Sample {
    let words = |text: &str| -> String { text.chars().filter(|c| !c.is_control()).take(SAYS_MOST).collect() };
    let failed = |why: &str| Sample { at: at.into(), passed: false, ms: None, says: words(why) };
    let capped_page;
    let text = match answer {
        Answer::Text(text) => text.trim(),
        Answer::Failed(why) => match (&check.target, capped(why)) {
            (Target::Http { tls: true, .. }, Some(status_and_time)) => {
                capped_page = status_and_time;
                capped_page.as_str()
            }
            _ => return failed(why),
        },
        Answer::NoSuchFile => return failed("no answer"),
    };
    let fields: Vec<&str> = text.split_whitespace().collect();
    let number = |word: Option<&&str>| word.and_then(|w| w.parse::<u64>().ok());
    match &check.target {
        Target::Ping { .. } => match iputils::round_trip_ms(text) {
            Some(ms) => Sample { at: at.into(), passed: true, ms: Some(ms), says: format!("{ms} ms") },
            None => failed("ping answered, but its time could not be read"),
        },
        Target::Tcp { .. } => match number(fields.first()) {
            Some(ms) => Sample { at: at.into(), passed: true, ms: Some(ms), says: "the door is open".into() },
            None => failed("the answer could not be read"),
        },
        Target::Http { expect, tls, .. } => {
            let status = number(fields.first());
            let passed = status.is_some_and(|code| match expect {
                Some(expected) => code == u64::from(*expected),
                None => (200..300).contains(&code),
            });
            let says = match (status, expect) {
                (None, _) => "no status".to_string(),
                (Some(code), _) if passed => format!("status {code}"),
                (Some(code), Some(expected)) => format!("status {code}, not the {expected} expected"),
                (Some(code), None) => format!("status {code}, not a success (2xx)"),
            };
            // curl says seconds (`0.042137`); the probe, whole milliseconds.
            let ms = if *tls { fields.get(1).and_then(|w| seconds_as_ms(w)) } else { number(fields.get(1)) };
            Sample { at: at.into(), passed, ms, says }
        }
        Target::Dns { .. } => {
            let code = fields.first().copied().unwrap_or("no reply code");
            let passed = code == "NOERROR";
            Sample {
                at: at.into(),
                passed,
                ms: number(fields.get(2)),
                says: words(&format!("{code}, {} answer(s)", fields.get(1).unwrap_or(&"0"))),
            }
        }
        Target::Service { .. } => {
            let state = systemctl::state_word(text).unwrap_or("no state word");
            Sample { at: at.into(), passed: state == "active", ms: None, says: words(state) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::concept as this_job;
    use super::*;

    /// "Most of a page an HTTPS check reads" at its first value, in bytes.
    const PAGE: u64 = 64 * 1024;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::test_board::{adopted, Board};
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    fn check(line: &str) -> Check {
        super::super::parse_check(line).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn arming_checks_writes_the_armed_list_and_is_high_impact() {
        let proposal = propose(&adopted(this_job()), &[("checks", "internet ping 1.1.1.1\nwifi service hostapd@wlp3s0")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands.len(), 1);
        assert!(step.commands[0].shown().starts_with(&format!("write {ARMED}:")));
        assert!(step.commands[0].shown().contains("\"wifi service hostapd@wlp3s0.service\""));
        assert!(step.undo.is_empty(), "the applier puts the old list back itself");
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn an_armed_list_that_matches_the_settings_needs_nothing() {
        let board = Board::recorded();
        let settings = Settings { checks: vec![check("internet ping 1.1.1.1")], ..Settings::default() };
        let _ = board.run(&WAY, &Command::write_file(ARMED, Armed::from_settings(&settings).text()));
        let concept = board.adopted(this_job());
        assert!(concept.settings().contains("internet ping 1.1.1.1"), "the armed list is adopted");
        assert!(propose(&concept, &[("checks", "internet ping 1.1.1.1")]).plan().is_empty());
    }

    #[test]
    fn the_tick_asks_each_kind_of_check_its_own_question() {
        assert_eq!(
            probe_look(&check("u ping 192.168.8.1 via wlx020000000a90"), 4, PAGE).shown(),
            "ping -n -c 1 -w 4 -I wlx020000000a90 -- 192.168.8.1"
        );
        assert_eq!(probe_look(&check("s tcp 10.77.0.1:22"), 4, PAGE).shown(), "probe tcp 10.77.0.1:22");
        assert_eq!(
            probe_look(&check("w service hostapd@wlp3s0"), 4, PAGE).shown(),
            "systemctl show -p ActiveState --value hostapd@wlp3s0.service"
        );
        for line in [
            "u ping 192.168.8.1 via wlx020000000a90",
            "s tcp 10.77.0.1:22",
            "d dns 1.1.1.1 example.com",
            "h http 1.1.1.1:80 example.com /",
            "w service NetworkManager",
        ] {
            assert!(wick_core::reach::check_look(&WAY, &probe_look(&check(line), 4, PAGE)).is_ok(), "{line} is declared");
        }
    }

    #[test]
    fn the_simulated_board_answers_its_own_services_and_its_uplinks_router() {
        let board = Board::recorded();
        let at = "2026-12-01T00:35:58Z";
        for line in [
            "wifi service hostapd@wlp3s0",
            "nm service NetworkManager",
            "ts service tailscaled",
            "uplink ping 192.168.8.1",
            "dns-home dns 10.77.0.1 example.com",
        ] {
            let check = check(line);
            let result = sample(&check, &board.look(&WAY, &probe_look(&check, 4, PAGE)), at);
            assert!(result.passed, "{line}: {}", result.says);
        }
        let far = check("far tcp 1.1.1.1:443");
        assert!(!sample(&far, &board.look(&WAY, &probe_look(&far, 4, PAGE)), at).passed);
    }

    /// NET-4: behind a captive portal every plain web request is answered
    /// with a redirect to its sign-in page; a redirect is not "up".
    #[test]
    fn a_web_check_passes_on_success_or_the_answer_it_names_and_a_name_check_on_noerror() {
        let at = "x";
        let web = check("w http 1.1.1.1:80 example.com /");
        assert!(sample(&web, &Answer::Text("200 12".into()), at).passed);
        let portal = sample(&web, &Answer::Text("302 10".into()), at);
        assert!(!portal.passed, "a captive portal's redirect");
        assert_eq!(portal.says, "status 302, not a success (2xx)");
        assert!(!sample(&web, &Answer::Text("503 12".into()), at).passed);
        let exact = check("c http 172.217.0.0:80 connectivitycheck.gstatic.com /generate_204 expect 204");
        assert!(sample(&exact, &Answer::Text("204 9".into()), at).passed, "the uplink's own rule");
        assert!(!sample(&exact, &Answer::Text("200 9".into()), at).passed, "a page instead of no content: intercepted");
        let moved = check("m http 1.1.1.1:80 example.com expect 301");
        assert!(sample(&moved, &Answer::Text("301 9".into()), at).passed, "a site that always redirects, named");
        let dns = check("d dns 1.1.1.1 example.com");
        assert!(sample(&dns, &Answer::Text("NOERROR 1 9".into()), at).passed);
        assert!(!sample(&dns, &Answer::Text("SERVFAIL 0 9".into()), at).passed);
    }

    /// F-53: a web check over HTTPS is asked of curl, pinned to the
    /// address the line names, and passes by the same rule as plain HTTP
    /// (A166).
    #[test]
    fn a_web_check_over_https_asks_curl_at_the_named_address_and_reads_status_and_time() {
        let site = check("site https 93.184.215.14:443 example.com /health expect 204");
        assert_eq!(site.line(), "site https 93.184.215.14:443 example.com /health expect 204");
        let look = probe_look(&site, 4, PAGE);
        assert_eq!(
            look.shown(),
            "curl --disable --silent --show-error --globoff --output /dev/null --user-agent wick-router-health-check \
             --write-out %{http_code} %{time_starttransfer}%{stderr}\\nwick-status %{http_code} %{time_starttransfer} %{exitcode}\\n \
             --proto =https --max-filesize 65536 --max-time 4 \
             --resolve example.com:443:93.184.215.14 https://example.com:443/health"
        );
        assert!(wick_core::reach::check_look(&WAY, &look).is_ok(), "the HTTPS check is declared");
        let v6 = check("v6 https [2001:db8::1]:8443 example.com");
        assert!(probe_look(&v6, 4, PAGE).shown().ends_with("--resolve example.com:8443:[2001:db8::1] https://example.com:8443/"));
        let passed = sample(&site, &Answer::Text("204 0.042137".into()), "x");
        assert!(passed.passed && passed.ms == Some(42), "{passed:?}");
        let web = check("w https 93.184.215.14:443 example.com");
        assert_eq!(sample(&web, &Answer::Text("301 0.010".into()), "x").says, "status 301, not a success (2xx)");
        let refused =
            sample(&web, &Answer::Failed("curl: (60) SSL certificate problem: unable to get local issuer certificate".into()), "x");
        assert!(!refused.passed && refused.says.contains("certificate"), "{refused:?}");
    }

    /// ARCH-27: an HTTPS check reads at most "Most of a page an HTTPS check
    /// reads" (curl's `--max-filesize`) and times the first byte of the
    /// answer; a page over the cap (curl's exit 63) is judged by its status.
    #[test]
    fn an_https_check_reads_at_most_its_cap_and_times_the_first_byte() {
        let site = check("site https 93.184.215.14:443 example.com /big");
        let look = probe_look(&site, 4, PAGE).shown();
        assert!(look.contains(" --max-filesize 65536 ") && look.contains("%{time_starttransfer}"), "{look}");
        assert!(!look.chars().any(char::is_control), "curl's own \\n, never a new line on the command line: {look}");
        let capped = "`curl --write-out %{http_code} wick-status %{http_code} %{time_starttransfer} %{exitcode}` failed (exit 63): curl: (63) Maximum file size exceeded wick-status 200 0.031 63";
        let judged = sample(&site, &Answer::Failed(capped.into()), "x");
        assert!(judged.passed && judged.ms == Some(31) && judged.says == "status 200", "{judged:?}");
        let timed_out = "`curl ...` failed (exit 28): curl: (28) Operation timed out wick-status 000 4.001 28";
        let failed = sample(&site, &Answer::Failed(timed_out.into()), "x");
        assert!(!failed.passed && failed.says.contains("timed out"), "{failed:?}");
    }

    #[test]
    fn on_the_showcase_an_https_check_is_answered() {
        let site = check("site https 93.184.215.14:443 example.com /");
        let result = sample(&site, &Simulated::showcase().look(&WAY, &probe_look(&site, 4, PAGE)), "x");
        assert!(result.passed && result.ms == Some(12), "{result:?}");
    }

    /// What an HTTPS check never does: read a curl file of settings, skip
    /// the certificate's check, follow a redirect, speak anything but
    /// HTTPS, or send cookies, a password or a body.
    #[test]
    fn a_web_check_over_https_trusts_the_systems_certificates_and_sends_nothing_of_the_owners() {
        let Look::Command { program, args } = probe_look(&check("site https 93.184.215.14:443 example.com"), 4, PAGE) else {
            panic!("not a command")
        };
        assert_eq!((program.as_str(), args.first().map(String::as_str)), ("curl", Some("--disable")), "no curlrc is read");
        for never in [
            "-k",
            "--insecure",
            "--cacert",
            "--capath",
            "-L",
            "--location",
            "-b",
            "--cookie",
            "-u",
            "--user",
            "-n",
            "--netrc",
            "-d",
            "--data",
            "-x",
            "--proxy",
            "-H",
            "--header",
        ] {
            assert!(!args.iter().any(|a| a == never), "{never}");
        }
        assert!(args.windows(2).any(|w| w == ["--proto", "=https"]), "only HTTPS, so nothing is sent in the clear");
    }

    #[test]
    fn what_a_failure_says_cannot_forge_a_second_line() {
        let result = sample(&check("w service x"), &Answer::Failed("inactive\n2026-01-01 admin login ok".into()), "x");
        assert!(!result.says.contains('\n'));
    }
}
