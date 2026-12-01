//! The monitor on the pages: how the network has been, and the auto check
//! (architecture A148: "the p99, or the drop in speed or service should be
//! visible in the UI").
//!
//! In plain words: the Status page gets two cards under "Waiting for you".
//! The first shows the last day as a timeline of outages, slowdowns and
//! speed drops, with every drop listed in words beside it (each row starts
//! with its lane's colour and word, as on the timeline), each check's
//! answer times as tiles (usual, 1 in 20, 1 in 100, slowest, no answer)
//! and the numbers a speed drop is judged on. The second shows what the auto check
//! found last, and a button to run it now. The Health checks page gets each
//! check's history drawn under its numbers.
//!
//! Pictures are drawn after the page: a view tree has no picture node, so a
//! page leaves an anchor (`picture-timeline`, `picture-check-<name>`,
//! `picture-numbers`) and [`with_pictures`] puts wickd's own SVG
//! (`pictures.rs`) right after it, once the page is drawn and the lifecycle
//! is no longer held. The SVG is made here from numbers and escaped words
//! only; nothing from a page or a request goes into it.
//!
//! | Route | Who | What it does |
//! |---|---|---|
//! | `POST /admin/auto-check` | the logged-in owner, with the form's CSRF token | run the auto check now, then show the Status page's auto check card |
//!
//! Locks: the cards and pictures are made from the monitor's own small
//! lock (`Wick::health`) and the reports' (`Wick::checks`), never under the
//! lifecycle, and nothing here asks the machine anything (research RQ-H2).
//!
//! Expert terms: post-render SVG injection at named anchors, PRG
//! (post/redirect/get) with 303 See Other.

use actix_web::http::header;
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use wick_core::history::History;
use wick_core::metric::Reading;
use wick_core::{Action, ColumnName, Node, Status};
use wick_router::monitoring::{self, drops, Event, Kind};

use crate::auto_check::{self, unix_now};
use crate::guard::{Guard, Visitor};
use crate::pictures;
use crate::Wick;

/// The most drops listed on the Status page (the timeline draws them all).
const EVENTS_LISTED: usize = 12;

/// The older auto check reports listed under the newest one.
const OLDER_REPORTS_LISTED: usize = 3;

/// What a picture's anchor looks like once drawn (`html.rs` draws an
/// anchor `x` as `<span id="section-x"></span>`).
const PICTURE_MARK: &str = "<span id=\"section-picture-";

type Form = web::Form<Vec<(String, String)>>;

pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/admin/auto-check", web::post().to(run_by_owner));
}

/// The owner's button: run the auto check now (one at a time), then show
/// the Status page's auto check card.
async fn run_by_owner(req: HttpRequest, wick: web::Data<Wick>, form: Form) -> HttpResponse {
    let visitor = req.extensions().get::<Visitor>().cloned();
    let refused = match visitor {
        Some(ref v @ Visitor::Owner { .. }) if Guard::csrf_ok(v, &form) => None,
        Some(Visitor::Owner { .. }) => Some(crate::pages::FORGED),
        _ => Some("Only the logged-in owner may run the auto check from this page."),
    };
    if let Some(says) = refused {
        return crate::pages::message_with(&wick, &req, actix_web::http::StatusCode::FORBIDDEN, "Refused", says).await;
    }
    let shared = wick.clone();
    let _ = web::block(move || auto_check::run_in_server(&shared, "the owner pressed the button")).await;
    HttpResponse::SeeOther().insert_header((header::LOCATION, "/#section-auto-check")).finish()
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Put the monitor's cards under the Status page's "Waiting for you".
pub fn after_waiting(screen: Node<Action>, cards: Vec<Node<Action>>) -> Node<Action> {
    match screen {
        Node::Column { gap, mut children } => {
            let at = children.len().min(2);
            children.splice(at..at, cards);
            Node::Column { gap, children }
        }
        other => {
            let mut children = vec![other];
            children.extend(cards);
            Node::column(children)
        }
    }
}

/// The Status page's two cards: how the network has been, and the auto
/// check. Made without the lifecycle.
pub fn status_cards(wick: &Wick) -> Vec<Node<Action>> {
    vec![how_it_has_been(wick, unix_now()), auto_check_card(wick)]
}

fn how_it_has_been(wick: &Wick, now: u64) -> Node<Action> {
    let monitor = lock(&wick.health);
    let rules = monitor.rules();
    let hours = rules.get(&drops::DAY_HOURS);
    let from = now.saturating_sub(hours * 3_600);
    let mut card = vec![
        Node::anchor("monitor"),
        Node::heading("How the network has been"),
        Node::muted(format!(
            "The last {hours} h (or since wickd started): outages (a check was down), slowdowns (answers took much longer than usual, or many tests got no answer) and speed drops (the uplink's signal or link rate fell well below usual). The monitor only watches; it changes nothing."
        )),
        Node::anchor("picture-timeline"),
    ];
    let mut events: Vec<&Event> = monitor.events().filter(|e| e.ended.unwrap_or(now) >= from).collect();
    events.reverse();
    if events.is_empty() {
        card.push(Node::row(vec![Node::badge("calm", Status::Ok), Node::body("No outage, slowdown or speed drop in this time.")]));
    }
    for event in events.iter().take(EVENTS_LISTED) {
        card.push(drop_row(event, now));
    }
    if events.len() > EVENTS_LISTED {
        card.push(Node::muted(format!("And {} older ones; the journal has every one.", events.len() - EVENTS_LISTED)));
    }
    let detail = rules.get(&drops::DETAIL_MINUTES);
    let timed = monitor.answer_times();
    if timed.is_empty() {
        card.push(Node::muted(
            "No armed check has answer times yet. Arm one on the Health checks page (for example: internet ping 1.1.1.1) and its p50, p95 and p99 show here.",
        ));
    }
    for (name, times) in timed {
        card.push(Node::body(format!("{name}, the last {detail} min:")));
        card.push(answer_time_tiles(&times.detail.summary(now.saturating_sub(detail * 60))));
    }
    for number in monitor.numbers() {
        let latest = number.history.latest().and_then(|s| s.value).map_or("not known".to_string(), |v| number.unit.reading(v).text());
        let usual = monitor.usual(&number.job, &number.id).map_or("still learning".to_string(), |r| format!("usually {}", r.text()));
        card.push(Node::body(format!("{} ({}): {latest} now, {usual}.", number.plain, number.job)));
    }
    card.push(Node::muted(format!(
        "The monitor's histories take at most {} of memory when full (24 bytes a reading); a restart of wickd starts them again.",
        Reading::Bytes(u64::try_from(monitor.bytes_at_fullest()).unwrap_or(u64::MAX)).text()
    )));
    card.push(Node::link(
        "Each check's history, drawn, on the Health checks page",
        Action::OpenSection { job: monitoring::HEALTH_CHECKS.into(), section: "how-it-has-been".into() },
    ));
    Node::card(card)
}

/// One drop in the list: its lane's colour first (a swatch drawn at the
/// mark, as on the timeline), a badge with the lane's word, coloured by
/// whether it is still going on, then the drop in words (UX-20).
fn drop_row(event: &Event, now: u64) -> Node<Action> {
    let status = match (event.kind, event.ended) {
        (_, Some(_)) => Status::Neutral,
        (Kind::Outage, None) => Status::Problem,
        (_, None) => Status::Warning,
    };
    let (word, _) = pictures::lane(event.kind);
    Node::row(vec![
        Node::anchor(&pictures::swatch_mark(event.kind)),
        Node::badge(word, status),
        Node::body(pictures::event_words(event, now)),
    ])
}

/// A check's answer times as tiles: the usual one, the slow tail, the
/// slowest, and the tests that got no answer (K-74). Times are in ms.
fn answer_time_tiles(summary: &wick_core::history::Summary) -> Node<Action> {
    let time = |value: Option<u64>| value.map_or_else(|| Reading::Unknown("no good answer yet".into()), Reading::Milliseconds);
    let missed = u64::try_from(summary.missed).unwrap_or(u64::MAX);
    Node::Metrics {
        items: vec![
            wick_core::Metric::new("p50", "Usual", "p50", time(summary.p50)),
            wick_core::Metric::new("p95", "1 in 20 takes", "p95", time(summary.p95)),
            wick_core::Metric::new("p99", "1 in 100 takes", "p99", time(summary.p99)),
            wick_core::Metric::new("max", "Slowest", "max", time(summary.highest)),
            wick_core::Metric::new("missed", "No answer", "lost tests", Reading::Count(missed)),
        ],
    }
}

fn auto_check_card(wick: &Wick) -> Node<Action> {
    let gap = lock(&wick.health).rules().get(&drops::AUTO_CHECK_GAP);
    let reports = lock(&wick.checks);
    let mut card = vec![
        Node::anchor("auto-check"),
        Node::heading("The auto check"),
        Node::body(format!(
            "One fixed list of read-only checks: the road out and the next router, names, the internet, the uplink's signal and link rate, addresses handed out, the Wi-Fi, and wickd itself. The monitor runs it when a drop starts (at most once every {gap} min); you can run it now, and wickd check runs it from a script. It changes nothing."
        )),
    ];
    if reports.is_running() {
        card.push(Node::row(vec![
            Node::badge("running", Status::Neutral),
            Node::body("The auto check is running now; reload in a few seconds."),
        ]));
    }
    let mut newest = reports.newest_first();
    match newest.next() {
        None => card.push(Node::muted("It has not run since wickd started.")),
        Some(report) => {
            card.push(Node::row(vec![
                Node::badge(monitoring::status_word(report.worst()), report.worst()),
                Node::body(format!("Ran at {} (UTC) because {}: {}.", report.at, report.why, report.summary())),
            ]));
            let columns = vec![ColumnName::new("what", "check"), ColumnName::new("found", "status"), ColumnName::new("says", "finding")];
            let rows = report
                .findings
                .iter()
                .map(|f| vec![Node::body(f.what), Node::badge(monitoring::status_word(f.status), f.status), Node::body(f.says.clone())])
                .collect();
            card.push(Node::Table { columns, rows });
        }
    }
    for older in newest.take(OLDER_REPORTS_LISTED) {
        card.push(Node::muted(format!("Ran at {} (UTC) because {}: {}.", older.at, older.why, older.summary())));
    }
    card.push(Node::button("Run the auto check now", Action::Admin { act: "auto-check".into() }, false));
    Node::card(card)
}

/// Draw wickd's pictures after the anchors a page left for them. A page
/// without such an anchor comes back as it was, untouched and without
/// taking any lock.
pub fn with_pictures(wick: &Wick, mut html: String) -> String {
    if !html.contains(PICTURE_MARK) {
        return html;
    }
    let names: Vec<String> = html
        .match_indices(PICTURE_MARK)
        .filter_map(|(at, _)| html[at + PICTURE_MARK.len()..].split('"').next().map(str::to_string))
        .collect();
    let (swatches, names): (Vec<String>, Vec<String>) = names.into_iter().partition(|name| name.starts_with(pictures::SWATCH));
    let (ours, jobs): (Vec<String>, Vec<String>) = names.into_iter().partition(|name| drawn_from_the_monitor(name));
    let mut drawn = monitors_pictures(wick, ours);
    // A job's picture may ask the machine (the channel map runs `iw`), so it
    // is drawn after the monitor's lock is let go: a slow answer must not
    // hold up the health tick or another page (K-41).
    drawn.extend(jobs.into_iter().filter_map(|job| {
        let svg = wick_router::registry::picture(&job, wick.machine.as_ref(), &wick.settings)?;
        Some((job, svg))
    }));
    for (name, svg) in drawn {
        let mark = format!("{PICTURE_MARK}{name}\"></span>");
        if let Some(at) = html.find(&mark) {
            html.insert_str(at + mark.len(), &svg);
        }
    }
    // A drop's swatch stands in place of its mark, so the row has no empty
    // first item (UX-20).
    for name in swatches {
        if let Some(swatch) = pictures::swatch(&name) {
            html = html.replacen(&format!("{PICTURE_MARK}{name}\"></span>"), &swatch, 1);
        }
    }
    html
}

/// Is this picture drawn from the monitor's own numbers (its histories and
/// drops), not by a job?
fn drawn_from_the_monitor(name: &str) -> bool {
    matches!(name, "timeline" | "numbers") || name.starts_with("check-")
}

/// The monitor's own pictures, drawn under its lock from numbers only: no
/// machine is asked here.
fn monitors_pictures(wick: &Wick, names: Vec<String>) -> Vec<(String, String)> {
    if names.is_empty() {
        return Vec::new();
    }
    let now = unix_now();
    let monitor = lock(&wick.health);
    let rules = monitor.rules();
    let day = now.saturating_sub(rules.get(&drops::DAY_HOURS) * 3_600);
    let detail = now.saturating_sub(rules.get(&drops::DETAIL_MINUTES) * 60);
    let lower = wick_core::history::Better::Lower;
    let ms = |v: u64| Reading::Milliseconds(v);
    let number = |n: &monitoring::Number| {
        let unit = n.unit;
        pictures::history_svg(&n.history, day, now, &format!("{}, the last day", n.plain), n.better, &|v| unit.reading(v))
    };
    let check = |check: &str| {
        let (_, times) = monitor.answer_times().into_iter().find(|(n, _)| *n == check)?;
        let hour: &History = &times.detail;
        Some(
            pictures::history_svg(hour, detail, now, &format!("{check}, every answer time"), lower, &ms)
                + &pictures::history_svg(&times.day, day, now, &format!("{check}, each step's p99, the last day"), lower, &ms),
        )
    };
    names
        .into_iter()
        .filter_map(|name| {
            let svg = match name.as_str() {
                "timeline" => pictures::timeline_svg(&monitor.events().collect::<Vec<_>>(), day, now),
                "numbers" => monitor.numbers().iter().map(number).collect(),
                other => check(other.strip_prefix("check-")?)?,
            };
            Some((name, svg))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_go_under_waiting_for_you() {
        let screen = Node::column(vec![Node::title("Status"), Node::card(vec![Node::heading("Waiting for you")]), Node::card(vec![])]);
        let Node::Column { children, .. } = after_waiting(screen, vec![Node::card(vec![Node::anchor("monitor")])]) else { panic!() };
        assert_eq!(children.len(), 4);
        assert!(children[2].card_with_anchor("monitor").is_some());
    }

    /// UX-20: a drop's row starts with its lane's colour, and its badge says
    /// the lane's word, so the list and the timeline name the same thing.
    #[test]
    fn a_drops_row_starts_with_its_lanes_colour_and_says_its_lanes_word() {
        let event = Event { kind: Kind::Slowdown, what: "internet".into(), started: 100, ended: None, says: "slow".into() };
        let Node::Row { children, .. } = drop_row(&event, 200) else { panic!("a row") };
        assert_eq!(children.first(), Some(&Node::anchor("picture-swatch-slowdown")), "the swatch's mark comes first");
        assert!(matches!(children.get(1), Some(Node::Badge { text, .. }) if text == "slow or lossy"), "{children:?}");
        let html = format!("<div>{PICTURE_MARK}swatch-slowdown-2\"></span> slow</div>");
        let (wick, folder) = crate::handler_tests::wick("monitor-swatch");
        assert_eq!(with_pictures(&wick, html), "<div><span class=\"swatch slowdown\" aria-hidden=\"true\"></span> slow</div>");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// K-74: each check's answer times are tiles (usual, 1 in 20, 1 in 100,
    /// highest, missed), not a sentence.
    #[test]
    fn a_checks_answer_times_are_tiles() {
        let summary = wick_core::history::Summary::of([Some(10), Some(12), Some(400), None]);
        let Node::Metrics { items } = answer_time_tiles(&summary) else { panic!("tiles") };
        let plain: Vec<&str> = items.iter().map(|m| m.plain.as_str()).collect();
        assert_eq!(plain, ["Usual", "1 in 20 takes", "1 in 100 takes", "Slowest", "No answer"]);
        assert_eq!(items[0].reading, Reading::Milliseconds(12));
        assert_eq!(items[4].reading, Reading::Count(1));
        let Node::Metrics { items } = answer_time_tiles(&wick_core::history::Summary::of([None])) else { panic!("tiles") };
        assert!(matches!(&items[0].reading, Reading::Unknown(_)), "no good answer yet is said, never a zero");
    }

    /// The simulated machine, whose first look waits until the test lets it
    /// go, saying when it has begun: a slow `iw`, held still.
    struct HeldLook {
        inner: wick_router::simulated::Simulated,
        began: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>,
        go: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
    }

    impl wick_router::machine::Machine for HeldLook {
        fn name(&self) -> &'static str {
            self.inner.name()
        }
        fn look(&self, asking: &wick_core::WayAbout, look: &wick_core::Look) -> wick_core::Answer {
            if let Some(began) = lock(&self.began).take() {
                let _ = began.send(());
                let _ = lock(&self.go).recv_timeout(std::time::Duration::from_secs(10));
            }
            self.inner.look(asking, look)
        }
        fn run(&self, asking: &wick_core::WayAbout, command: &wick_core::Command) -> Result<String, String> {
            self.inner.run(asking, command)
        }
        fn has(&self, thing: &wick_core::Thing) -> bool {
            self.inner.has(thing)
        }
    }

    /// K-41: the channel map asks the machine (`iw`); while it waits for the
    /// answer, the health tick and every other page may take the monitor's
    /// lock.
    #[test]
    fn the_monitors_lock_is_free_while_a_picture_asks_the_machine() {
        let (wick, folder) = crate::handler_tests::wick("monitor-held-look");
        let (began, has_begun) = std::sync::mpsc::channel();
        let (go, gone) = std::sync::mpsc::channel();
        let mut wick = wick.into_inner();
        let held = HeldLook {
            inner: wick_router::simulated::Simulated::new(),
            began: std::sync::Mutex::new(Some(began)),
            go: std::sync::Mutex::new(gone),
        };
        if let Some(own) = std::sync::Arc::get_mut(&mut wick) {
            own.machine = std::sync::Arc::new(held);
        }
        let shared = std::sync::Arc::clone(&wick);
        let page = format!("<p>{PICTURE_MARK}wifi-channel-map\"></span></p>");
        let drawing = std::thread::spawn(move || with_pictures(&shared, page));
        let asked = has_begun.recv_timeout(std::time::Duration::from_secs(10)).is_ok();
        let free = wick.health.try_lock().is_ok();
        let _ = go.send(());
        let drawn = drawing.join().unwrap_or_default();
        assert!(asked, "the channel map asks the machine");
        assert!(free, "the monitor's lock is not held while the machine answers");
        assert!(drawn.contains("<svg"), "and the map is still drawn: {drawn}");
        let _ = std::fs::remove_dir_all(folder);
    }
}
