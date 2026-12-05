//! Live: the one page a person reads in two seconds (the owner's request,
//! "exactly a live dashboard"): is the internet there and how fast, who at
//! home uses it now, how the router itself is, and what waits for the owner.
//!
//! In plain words: the page is drawn whole by the server, so it reads
//! without JavaScript as a snapshot. A small script (`live.js`, served as
//! `/live.js`, so the content security policy holds) then asks
//! `/api/live` again every few seconds and writes the new numbers into the
//! same places. The script's pace *is* `look_cache_seconds`: every
//! question goes through what the machine said lately (the lifecycle's
//! [`Said`]), so one update asks each thing at most once, and a question
//! another page asked within that time is not asked again (ARCH-17).
//!
//! | Route | What it does |
//! |---|---|
//! | `GET /live` | the page, read now (a snapshot without JavaScript) |
//! | `GET /api/live` | the same numbers as JSON, for the page's script |
//! | `GET /live.js` | the script |
//!
//! Who may: the logged-in owner only (the guard sends anyone else to the
//! login page, or answers 401 at `/api/live`; an agent's token is refused:
//! it has the jobs' own tools). What it changes: nothing. What it sends:
//! numbers, the names devices gave, and the uplink's interface name; never
//! a setting, so never a secret.
//!
//! Where each number comes from. The server names no job (CD3-11): it finds
//! a job by the numbers it measures, and reads what the jobs already read.
//!
//! - **Internet**: up or down is the number `internet` (the uplink's own
//!   check, as at its last look: the monitor looks once a minute); the
//!   uplink's name is the interface of the default route (`ip -j -4
//!   route`, as the glance reads it); the speed now is that interface's
//!   byte counters (`ip -j -s link`, the live graphs' and usage's reading)
//!   between two updates; the latency is the newest answer time of the
//!   first armed health check.
//! - **Devices now**: the job that measures `house_down` looks first
//!   (outside the lifecycle, as its own page does), and its page's device
//!   table is read as data (pages are data, `core::node`): each row's name,
//!   address, signal, got / sent, speed now and joined time. Its speed is
//!   its own: bytes between two station lists over the station's own
//!   joined seconds.
//! - **The router**: `/proc/uptime`, `/proc/loadavg`, `/proc/meminfo`,
//!   each read as a way that declared it; the number `hottest_temperature`
//!   at its job's last look; wickd's own resident memory.
//! - **Waiting for you**: the Status page's own lines.
//!
//! Expert terms: polling (`fetch`, `cache: no-store`) paused while the tab
//! is hidden (Page Visibility); `textContent` only, never HTML from the
//! answer; rate = difference of bytes x 8 / seconds between readings.

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use actix_web::{web, HttpMessage, HttpRequest, HttpResponse};
use serde::Serialize;
use wick_core::{Action, Allow, Answer, ColumnName, Metric, Node, Reading, WayAbout};
use wick_router::machine::Machine;
use wick_router::programs::{ip, proc};

use crate::guard::Visitor;
use crate::html::escape;
use crate::html::icons::Icon;
use crate::lifecycle::{Asking, Said};
use crate::wick::{lock, Wick};

/// The most device rows sent and drawn: the busiest ones. A house rarely
/// has more; past this the page says how many more there are.
pub const MOST_ROWS: usize = 32;

/// The fewest seconds between two updates, whatever `look_cache_seconds`
/// says (0 there means "read fresh every time", not "ask without pause").
const SLOWEST_FIRST: u64 = 1;

/// Who the live page's questions are asked for, in what the machine said.
const ASKER: &str = "the live page";

/// The number that names the job whose page lists the devices: the house's
/// download (`devices` measures it). A number's id is the same on every
/// page and in MCP, so it is how the server finds a job without naming it.
const HOUSE_GOT: &str = "house_down";

/// The number that counts what the blocklist turned away today; its job's
/// page lists the top names in a table whose column is [`TOP_TERM`].
const TURNED_AWAY: &str = "turned_away_today";
const TOP_TERM: &str = "qname";

/// The most top names the Dashboard shows.
const MOST_TOP: usize = 5;

/// The number that says whether the internet answers (the uplink's check).
const INTERNET: &str = "internet";

/// The number that says how strong the uplink's radio hears its network.
const UPLINK_SIGNAL: &str = "uplink_signal";

/// The Devices page's table, found by its columns' expert terms: the name,
/// the address, how it is joined, the signal, got / sent, the speed now,
/// the time joined. A test reads them on the simulated board.
const NAME_TERM: &str = "DHCP host name";
const ADDRESS_TERM: &str = "IP address";
const HOW_TERM: &str = "link";
const SIGNAL_TERM: &str = "RSSI";
const COUNTED_TERM: &str = "station tx / rx bytes";
const RATE_TERM: &str = "throughput";
const JOINED_TERM: &str = "connected time";
const MAC_TERM: &str = "MAC address";

/// How the Devices page says a device is not here now (only its address
/// is still lent), and that it gave no name.
const NOT_HERE_NOW: &str = "not seen now";
const NO_NAME: &str = "(no name given)";

/// The script, served as `/live.js`.
pub const SCRIPT: &str = include_str!("live.js");

pub fn routes(config: &mut web::ServiceConfig) {
    // What a speed needs from the update before, kept by each worker of
    // the web server: a speed over a longer stretch is still right.
    config
        .app_data(web::Data::new(Mutex::new(Memory::default())))
        .route("/live", web::get().to(show))
        .route("/api/live", web::get().to(json))
        .route("/live.js", web::get().to(script))
        .route("/dash.css", web::get().to(dash_style))
        .route("/favicon.svg", web::get().to(favicon));
}

/// The mark as the tab's icon: a lit dot with two rings of signal.
pub const FAVICON: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\"><rect width=\"32\" height=\"32\" rx=\"9\" fill=\"#a8325a\"/><g fill=\"none\" stroke=\"#fff\" stroke-width=\"2.2\" stroke-linecap=\"round\"><path d=\"M10 15a7 7 0 0 1 7 7\" opacity=\".9\"/><path d=\"M10 9a13 13 0 0 1 13 13\" opacity=\".6\"/></g><circle cx=\"10.5\" cy=\"21.5\" r=\"2.6\" fill=\"#fff\"/></svg>";

/// `GET /favicon.svg`: the tab's icon, for every visitor.
async fn favicon() -> HttpResponse {
    HttpResponse::Ok().content_type("image/svg+xml").insert_header(("cache-control", "max-age=86400")).body(FAVICON)
}

/// What the live page keeps between two updates, to make the uplink's
/// speed from two counts. The devices' speed is their job's own.
#[derive(Debug, Default)]
pub struct Memory {
    /// When read (since wickd started), which interface, bytes in and out.
    link: Option<(Duration, String, u64, u64)>,
    /// The uplink's speed from the last two different readings, bit/s.
    link_rate: Option<(u64, u64)>,
    /// Whether this worker had the internet's job look once: at start
    /// nothing has looked at it yet, and after that the monitor does,
    /// once a minute (its check reaches out to the internet, so not at
    /// every update).
    internet_looked: bool,
}

/// Everything the page shows, as text a person reads; `None` is "not
/// known", drawn as a dash.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Live {
    /// "10:41:03 UTC".
    pub at: String,
    /// Seconds between two updates.
    pub every: u64,
    /// Questions the machine was asked while this update was read (an
    /// answer reused is not asked again).
    pub asks: usize,
    pub internet: Internet,
    pub house: House,
    pub devices: Vec<Row>,
    /// Devices beyond [`MOST_ROWS`], not sent.
    pub more: usize,
    pub router: Router,
    pub shield: Shield,
    pub waiting: Waiting,
    /// The mode wickd runs in: "observe" or "apply".
    pub mode: String,
    /// The Dashboard's cards, each a thing with its state in one line
    /// ([`cards`]): what the page draws and the script rewrites.
    pub cards: Vec<Card>,
    /// What the health monitor saw in the last day, newest first: the
    /// Status page's own list (`verdict.rs`).
    pub incidents: Vec<crate::verdict::Incident>,
    /// The line at the top: internet, ad block, who is online.
    pub verdict: crate::verdict::Verdict,
}

/// What the blocklist turned away and how the health checks stand, each
/// read from its job's numbers at its last look (found by the number's id).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shield {
    /// Names the blocklist answers with nothing.
    pub blocked: Option<String>,
    /// Questions turned away since midnight (when counting is on).
    pub turned_away: Option<String>,
    /// Health checks up and down.
    pub checks_up: Option<String>,
    pub checks_down: Option<String>,
    /// The names turned away most today, with how many times, as the
    /// Blocklist's page lists them (empty unless it is asked to count).
    pub top: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Internet {
    /// "Up", "Down" or "Not checked yet".
    pub state: String,
    /// Good news, bad news, or not known.
    pub good: Option<bool>,
    /// What the uplink's check said, in its words.
    pub says: Option<String>,
    pub uplink: Option<String>,
    pub down: Option<String>,
    pub up: Option<String>,
    pub latency: Option<String>,
    /// The uplink's radio signal ("-46 dBm"), when the way in is a Wi-Fi.
    pub signal: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct House {
    /// Devices here now.
    pub count: usize,
    /// Of them, on the router's Wi-Fi, and not (on a cable).
    pub wifi: usize,
    pub wired: usize,
    pub down: Option<String>,
    pub up: Option<String>,
    pub got: Option<String>,
    pub sent: Option<String>,
}

/// One device: its name first.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Row {
    pub name: String,
    pub address: Option<String>,
    pub down: Option<String>,
    pub up: Option<String>,
    pub got: Option<String>,
    pub sent: Option<String>,
    /// "strong, -46 dBm"; `None` off the Wi-Fi.
    pub signal: Option<String>,
    pub joined: Option<String>,
    /// Not on the router's Wi-Fi: no station list counts it, so no speed
    /// comes here (the Usage page counts it, with root).
    pub cable: bool,
    /// The Devices page's own Pause and Wake buttons for this device, for
    /// the Home view (`views.rs`): each opens a plan, so never sent as JSON.
    #[serde(skip)]
    pub actions: Vec<(String, Action)>,
}

/// The device row's buttons the Home view offers a person: the Devices
/// page's own, found by their words.
const HOME_BUTTONS: [&str; 2] = ["Pause", "Wake"];

/// The buttons in a row's cells whose words are in [`HOME_BUTTONS`].
fn home_buttons(row: &[Node<Action>]) -> Vec<(String, Action)> {
    fn walk(node: &Node<Action>, out: &mut Vec<(String, Action)>) {
        match node {
            Node::Button { label, on_press, .. } if HOME_BUTTONS.contains(&label.as_str()) => out.push((label.clone(), on_press.clone())),
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => {
                children.iter().for_each(|c| walk(c, out))
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    row.iter().for_each(|cell| walk(cell, &mut out));
    out
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Router {
    /// The load over the last minute ("0.42").
    pub busy: Option<String>,
    /// In use: "38.2 % of 16.0 GB".
    pub memory: Option<String>,
    pub temperature: Option<String>,
    pub up: Option<String>,
    /// wickd's own resident memory.
    pub wickd: Option<String>,
    /// How many processors share the load (a load of 4 on 4 cores is full).
    pub cores: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Waiting {
    pub count: usize,
    /// The line the page shows ([`waiting_words`]).
    pub line: String,
}

/// `GET /live`: the page, read now.
async fn show(req: HttpRequest, wick: web::Data<Wick>, memory: web::Data<Mutex<Memory>>) -> HttpResponse {
    if !is_owner(&req) {
        return HttpResponse::Forbidden().content_type("text/plain; charset=utf-8").body("Only the logged-in owner may see the live page.");
    }
    let Ok(live) = web::block(move || gather(&wick, &memory)).await else {
        return HttpResponse::InternalServerError().content_type("text/plain; charset=utf-8").body("wickd could not finish the reading.");
    };
    let theme = crate::html::theme_of(&req);
    HttpResponse::Ok().content_type("text/html; charset=utf-8").body(page(&live, theme.as_deref(), crate::guard::role(&req)))
}

/// `GET /api/live`: the same, as JSON.
async fn json(req: HttpRequest, wick: web::Data<Wick>, memory: web::Data<Mutex<Memory>>) -> HttpResponse {
    if !is_owner(&req) {
        return HttpResponse::Forbidden().json(
            serde_json::json!({ "error": "The live numbers are for the owner's browser. An agent reads each job through its own tools." }),
        );
    }
    match web::block(move || gather(&wick, &memory)).await {
        Ok(live) => HttpResponse::Ok().json(live),
        Err(_) => HttpResponse::InternalServerError().json(serde_json::json!({ "error": "wickd could not finish the reading." })),
    }
}

/// `GET /dash.css`: the Dashboard's own stylesheet.
async fn dash_style() -> HttpResponse {
    HttpResponse::Ok().content_type("text/css; charset=utf-8").body(crate::html::dash_stylesheet())
}

async fn script() -> HttpResponse {
    HttpResponse::Ok().content_type("text/javascript; charset=utf-8").body(SCRIPT)
}

fn is_owner(req: &HttpRequest) -> bool {
    req.extensions().get::<Visitor>().is_some_and(|v| matches!(v, Visitor::Owner { .. }))
}

/// What one update reads with: the jobs' active ways (a read is made as a
/// way that declared it), what the machine said lately and on what terms,
/// and what the jobs found at their last looks.
pub struct Sources {
    pub ways: Vec<WayAbout>,
    pub said: Arc<Said>,
    pub asking: Asking,
    /// Every job's numbers at its last look.
    pub metrics: Vec<Metric>,
    /// The device list's page, after its job looked.
    pub devices_page: Option<Node<Action>>,
    /// The page of the job that counts what is turned away (its top names).
    pub blocked_page: Option<Node<Action>>,
    pub mode: String,
    /// The newest answer time of the first armed health check, in ms.
    pub latency_ms: Option<u64>,
    /// The Status page's "Waiting for you" lines.
    pub waiting: Vec<String>,
    /// wickd's own resident memory, in kB.
    pub wickd_kb: Option<u64>,
    pub every: u64,
    /// The health monitor's drops of the last day (`verdict.rs`).
    pub incidents: Vec<crate::verdict::Incident>,
    /// How many processors the router has.
    pub cores: Option<usize>,
}

/// Read one update: the device list's job looks first (outside the
/// lifecycle), then what is needed is copied from the lifecycle in one
/// short hold, then the rest is asked without holding it. One update at a
/// time per worker; a second waits and finds the answers kept.
pub fn gather(wick: &Wick, memory: &Mutex<Memory>) -> Live {
    let mut memory = lock(memory);
    let began = wick.now();
    let every = u64::try_from(wick.parameter(&crate::config::LOOK_CACHE)).unwrap_or(SLOWEST_FIRST).max(SLOWEST_FIRST);
    let job_measuring = |id: &str| wick.life().concepts().iter().find(|c| c.metrics().iter().any(|m| m.id == id)).map(|c| c.about().id);
    let device_job = job_measuring(HOUSE_GOT);
    if let Some(job) = device_job {
        wick.look_first(job);
    }
    let internet_job = (!memory.internet_looked).then(|| job_measuring(INTERNET)).flatten();
    memory.internet_looked = true;
    if let Some(job) = internet_job {
        wick.look_first(job);
    }
    let sources = {
        let mut life = wick.life();
        // Take the looks just made, as a job's page does: a look handed in
        // waits for its taker, and the next one starts only after.
        for job in device_job.iter().chain(internet_job.iter()) {
            let _ = life.look(job, wick.now());
        }
        let (said, asking) = life.said_for_a_page(wick.now());
        Sources {
            ways: life.concepts().iter().filter_map(|c| c.way()).collect(),
            said,
            asking,
            metrics: life.concepts().iter().flat_map(|c| c.metrics()).collect(),
            devices_page: device_job.and_then(|job| life.concept(job)).map(|c| c.page()),
            blocked_page: life.concepts().iter().find(|c| c.metrics().iter().any(|m| m.id == TURNED_AWAY)).map(|c| c.page()),
            mode: match life.mode() {
                crate::config::Mode::Apply => "apply",
                crate::config::Mode::Observe => "observe",
            }
            .into(),
            latency_ms: None,
            waiting: crate::pages::waiting_lines(&life, wick.now()),
            wickd_kb: crate::auto_check::own_memory_kb(),
            every,
            incidents: Vec::new(),
            cores: std::thread::available_parallelism().ok().map(std::num::NonZeroUsize::get),
        }
    };
    let (latency_ms, incidents) = {
        let monitor = lock(&wick.health);
        let day = monitor.rules().get(&wick_router::monitoring::drops::DAY_HOURS) * 3_600;
        let latency = monitor.answer_times().into_iter().find_map(|(_, times)| times.detail.latest().and_then(|s| s.value));
        (latency, crate::verdict::incidents(monitor.events(), crate::auto_check::unix_now(), day))
    };
    let said = Arc::clone(&sources.said);
    let mut live = read(Sources { latency_ms, incidents, ..sources }, wick.machine.as_ref(), &mut memory);
    live.asks = asked_since(&said, began, wick.now());
    live
}

/// How many questions the machine answered between `began` and `now`:
/// each answer kept in what the machine said is stamped with when it was
/// read, and one reused is not read again.
pub fn asked_since(said: &Said, began: Duration, now: Duration) -> usize {
    let window = now.saturating_sub(began);
    said.questions(now).iter().filter(|q| q.age <= window).count()
}

/// One update from `sources`, the uplink's speed made with what `memory`
/// kept from the update before. Every question goes through
/// `sources.said` on `machine`.
pub fn read(sources: Sources, machine: &dyn Machine, memory: &mut Memory) -> Live {
    let ask_as = |allow: &Allow, look: &wick_core::Look| -> Option<(String, Duration)> {
        let way = sources.ways.iter().find(|way| way.reads.contains(allow))?;
        let (answer, when) = sources.said.ask(machine, way, look, ASKER, sources.asking);
        match answer.as_ref() {
            Answer::Text(text) => Some((text.clone(), when)),
            _ => None,
        }
    };
    let number = |id: &str| sources.metrics.iter().find(|m| m.id == id).map(|m| &m.reading);

    // The internet.
    let uplink = ask_as(&ip::READ_ROUTES_V4, &ip::routes_v4())
        .and_then(|(t, _)| ip::parse_routes(&t, false).ok())
        .and_then(|routes| ip::default_route(&routes).and_then(|r| r.dev.clone()));
    let counted = ask_as(&ip::READ_LINK_STATS, &ip::link_stats()).and_then(|(text, when)| {
        let stats = ip::parse_link_stats(&text).ok()?;
        let link = stats.into_iter().find(|l| Some(&l.ifname) == uplink.as_ref())?;
        let counts = link.stats64?;
        Some((when, link.ifname, counts.rx.bytes, counts.tx.bytes))
    });
    memory.link_rate = counted.as_ref().and_then(|now| link_rate(memory.link.as_ref(), (now.0, &now.1, now.2, now.3), memory.link_rate));
    memory.link = counted;
    let mut internet = internet(number(INTERNET), uplink, memory.link_rate, sources.latency_ms);

    // The devices, busiest first.
    let mut rows = sources.devices_page.as_ref().map(device_rows).unwrap_or_default();
    rows.sort_by(|a, b| {
        let busy = |r: &Row| scaled(r.down.as_deref(), "bit/s").saturating_add(scaled(r.up.as_deref(), "bit/s"));
        let used = |r: &Row| scaled(r.got.as_deref(), "B").saturating_add(scaled(r.sent.as_deref(), "B"));
        busy(b).cmp(&busy(a)).then(used(b).cmp(&used(a))).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let known = |id: &str| number(id).filter(|r| !matches!(r, Reading::Unknown(_))).map(Reading::text);
    let counted_any = rows.iter().any(|r| r.got.is_some());
    internet.signal = number(UPLINK_SIGNAL).filter(|r| matches!(r, Reading::Dbm(_))).map(Reading::text);
    let wired = rows.iter().filter(|r| r.cable).count();
    let house = House {
        count: rows.len(),
        wifi: rows.len() - wired,
        wired,
        down: known("house_down_rate"),
        up: known("house_up_rate"),
        got: known(HOUSE_GOT).filter(|_| counted_any),
        sent: known("house_up").filter(|_| counted_any),
    };
    let more = rows.len().saturating_sub(MOST_ROWS);
    rows.truncate(MOST_ROWS);

    // The router itself.
    let up = ask_as(&proc::READ_UPTIME, &proc::uptime()).and_then(|(t, _)| proc::parse_uptime(&t));
    let load = ask_as(&proc::READ_LOAD, &proc::load()).and_then(|(t, _)| proc::parse_load(&t));
    let ram = ask_as(&proc::READ_MEMORY, &proc::memory()).and_then(|(t, _)| proc::parse_memory(&t));
    let router = Router {
        busy: load.map(|l| format!("{:.2}", l.averages[0])),
        memory: ram.filter(|m| m.total_kib > 0).map(|m| {
            let used = m.total_kib.saturating_sub(m.available_kib);
            format!("{} of {}", per_mille(used, m.total_kib), Reading::Bytes(m.total_kib.saturating_mul(1024)).text())
        }),
        temperature: number("hottest_temperature").filter(|r| matches!(r, Reading::MilliCelsius(_))).map(Reading::text),
        up: up.map(crate::look::up_words),
        wickd: sources.wickd_kb.map(|kb| Reading::Bytes(kb.saturating_mul(1024)).text()),
        cores: sources.cores,
    };

    let shield = Shield {
        blocked: known("names_blocked"),
        turned_away: known(TURNED_AWAY),
        checks_up: known("checks_up"),
        checks_down: known("checks_down"),
        top: sources.blocked_page.as_ref().map(top_names).unwrap_or_default(),
    };
    let waiting = Waiting { count: sources.waiting.len(), line: waiting_words(&sources.waiting) };
    let mut live = Live {
        at: clock_now(),
        every: sources.every,
        asks: 0,
        internet,
        house,
        devices: rows,
        more,
        router,
        shield,
        waiting,
        mode: sources.mode,
        cards: Vec::new(),
        incidents: sources.incidents,
        verdict: crate::verdict::Verdict::default(),
    };
    live.cards = cards(&live);
    live.verdict = crate::verdict::verdict(&crate::verdict::Facts {
        internet_good: live.internet.good,
        answers: live.internet.latency.is_some(),
        blocked: live.shield.blocked.as_deref(),
        devices: live.house.count,
        incidents: &live.incidents,
    });
    live
}

/// The top names of the Blocklist page's table, read as data: the first
/// [`MOST_TOP`] rows, each name with its count.
fn top_names(page: &Node<Action>) -> Vec<(String, String)> {
    fn find(node: &Node<Action>) -> Option<&Vec<Vec<Node<Action>>>> {
        match node {
            Node::Table { columns, rows } if columns.first().is_some_and(|c| c.expert == TOP_TERM) => Some(rows),
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } | Node::Fold { children, .. } => {
                children.iter().find_map(find)
            }
            _ => None,
        }
    }
    let Some(rows) = find(page) else { return Vec::new() };
    rows.iter().take(MOST_TOP).filter_map(|row| Some((words_of(row.first()?), row.get(1).map(words_of).unwrap_or_default()))).collect()
}

/// The device rows of the Devices page's table, read as data: each cell's
/// words, by its column's expert term. A device whose address is only
/// still lent is not here now and is left out.
fn device_rows(page: &Node<Action>) -> Vec<Row> {
    let Some((columns, rows)) = find_table(page) else { return Vec::new() };
    let at = |term: &str| columns.iter().position(|c| c.expert == term);
    let (name, address, how, signal, counted, rate, joined, mac) =
        (at(NAME_TERM), at(ADDRESS_TERM), at(HOW_TERM), at(SIGNAL_TERM), at(COUNTED_TERM), at(RATE_TERM), at(JOINED_TERM), at(MAC_TERM));
    let cell = |row: &[Node<Action>], column: Option<usize>| -> Option<String> {
        let words = words_of(row.get(column?)?);
        (!words.is_empty() && words != "-").then_some(words)
    };
    let pair = |words: Option<String>| -> (Option<String>, Option<String>) {
        match words.as_deref().and_then(|w| w.split_once(" / ")) {
            Some((first, second)) => (Some(first.to_string()), Some(second.to_string())),
            None => (None, None),
        }
    };
    rows.iter()
        .filter(|row| !cell(row, how).is_some_and(|h| h.starts_with(NOT_HERE_NOW)))
        .map(|row| {
            let (got, sent) = pair(cell(row, counted));
            let (down, up) = pair(cell(row, rate));
            let given = cell(row, name).filter(|n| n != NO_NAME);
            let signal = cell(row, signal);
            Row {
                name: friendly_name(given, cell(row, mac).as_deref(), cell(row, address).as_deref()),
                address: cell(row, address).map(|a| a.split(", ").next().unwrap_or_default().to_string()),
                down,
                up,
                got,
                sent,
                cable: signal.is_none(),
                signal,
                // "7 min 24 s (444 s)": the words before the seconds.
                joined: cell(row, joined).map(|j| j.split(" (").next().unwrap_or_default().to_string()),
                actions: home_buttons(row),
            }
        })
        .collect()
}

/// The first table on a page whose columns name a device's speed.
/// A table's columns and its rows of cells.
type Table<'a> = (&'a [ColumnName], &'a [Vec<Node<Action>>]);

fn find_table(node: &Node<Action>) -> Option<Table<'_>> {
    match node {
        Node::Table { columns, rows } if columns.iter().any(|c| c.expert == RATE_TERM) => Some((columns, rows)),
        Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => children.iter().find_map(find_table),
        _ => None,
    }
}

/// A cell's words, its parts joined by ", " ("strong, -46 dBm").
fn words_of(node: &Node<Action>) -> String {
    match node {
        Node::Text { text, .. } | Node::Badge { text, .. } | Node::Code { text } => text.clone(),
        Node::Link { label, .. } | Node::Button { label, .. } => label.clone(),
        Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => {
            children.iter().map(words_of).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ")
        }
        _ => String::new(),
    }
}

/// A number written by `Reading::text` back as a whole number of its unit
/// ("800.0 kbit/s" is 800,000), to sort by; 0 when it is not one.
fn scaled(text: Option<&str>, unit: &str) -> u64 {
    let Some((value, rest)) = text.and_then(|t| t.trim().split_once(' ')) else { return 0 };
    let Some(prefix) = rest.strip_suffix(unit) else { return 0 };
    let times: u64 = match prefix {
        "" => 1,
        "k" => 1_000,
        "M" => 1_000_000,
        "G" => 1_000_000_000,
        "T" => 1_000_000_000_000,
        _ => return 0,
    };
    let (whole, tenths) = value.split_once('.').unwrap_or((value, "0"));
    let whole: u64 = whole.parse().unwrap_or(0);
    let tenths: u64 = tenths.get(..1).and_then(|t| t.parse().ok()).unwrap_or(0);
    whole.saturating_mul(times).saturating_add(tenths.saturating_mul(times / 10))
}

/// The internet in a few words: the uplink's own check, its interface,
/// its speed now, the latency. No road out is down, whatever an older
/// check said.
fn internet(check: Option<&Reading>, uplink: Option<String>, rate: Option<(u64, u64)>, latency_ms: Option<u64>) -> Internet {
    let no_road = || ("Down", Some(false), "no road out: the router has no default route".to_string());
    let (state, good, says) = match check {
        _ if uplink.is_none() => no_road(),
        Some(Reading::State { words, good: Some(true) }) => ("Up", Some(true), words.clone()),
        Some(Reading::State { words, good: Some(false) }) => ("Down", Some(false), words.clone()),
        Some(Reading::Unknown(why)) => ("Not checked yet", None, why.clone()),
        _ => ("Not checked yet", None, "the uplink has not been looked at yet".to_string()),
    };
    Internet {
        state: state.to_string(),
        good,
        says: Some(says),
        uplink,
        down: rate.map(|(down, _)| Reading::BitsPerSecond(down).text()),
        up: rate.map(|(_, up)| Reading::BitsPerSecond(up).text()),
        latency: latency_ms.map(|ms| Reading::Milliseconds(ms).text()),
        signal: None,
    }
}

/// The uplink's speed between the reading kept and this one. The same
/// reading again (an answer reused) keeps the speed it had; a counter that
/// went back (the link restarted) or another interface has none.
fn link_rate(
    before: Option<&(Duration, String, u64, u64)>,
    now: (Duration, &str, u64, u64),
    had: Option<(u64, u64)>,
) -> Option<(u64, u64)> {
    let (then, name, received, sent) = before?;
    if name != now.1 {
        return None;
    }
    let seconds = now.0.saturating_sub(*then).as_secs_f64();
    if seconds <= 0.0 {
        return had;
    }
    let down = now.2.checked_sub(*received)?;
    let up = now.3.checked_sub(*sent)?;
    let per_second = |bytes: u64| (bytes as f64 * 8.0 / seconds).round() as u64;
    Some((per_second(down), per_second(up)))
}

/// "38.2 %".
fn per_mille(part: u64, whole: u64) -> String {
    let tenths = part.saturating_mul(1000) / whole.max(1);
    format!("{}.{} %", tenths / 10, tenths % 10)
}

/// The last two bytes of a hardware address, enough to tell two devices
/// with no name apart: "000d".
fn short_mac(mac: &str) -> String {
    let mac = mac.split(", ").next().unwrap_or_default();
    mac.rsplitn(3, ':').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("")
}

/// Host names a device may send that name nothing a person would know.
const EMPTY_NAMES: [&str; 3] = ["*", "localhost", "unknown"];

/// The name a person reads for a device, best first: the name it gave
/// with its address lease (DHCP host name), else "Device ·000d" from the
/// end of its hardware address, else "Device at 10.77.0.9". wickd keeps no
/// other name source (no mDNS listener, no vendor table), so none is asked.
fn friendly_name(given: Option<String>, mac: Option<&str>, address: Option<&str>) -> String {
    // The same filter as the Devices page (safe_name): no control, invisible
    // or direction-changing character reaches the JSON, so the page script,
    // which writes it by textContent, shows what a person would read (UI-2).
    let given = given
        .map(|n| wick_router::net::safe_name(&n).trim().to_string())
        .filter(|n| !n.is_empty() && !EMPTY_NAMES.contains(&n.to_ascii_lowercase().as_str()));
    if let Some(name) = given {
        return name;
    }
    let end = mac.map(short_mac).filter(|e| !e.is_empty());
    if let Some(end) = end {
        return format!("Device ·{end}");
    }
    match address.and_then(|a| a.split(", ").next()).filter(|a| !a.is_empty()) {
        Some(at) => format!("Device at {at}"),
        None => "Device".to_string(),
    }
}

/// "10:41:03 UTC", from this machine's clock.
fn clock_now() -> String {
    let stamp = wick_router::journal::utc_timestamp(std::time::SystemTime::now());
    format!("{} UTC", stamp.get(11..19).unwrap_or("?"))
}

/// "Nothing waits for you." or "2 things wait for you: <the first>".
pub fn waiting_words(lines: &[String]) -> String {
    match (lines.len(), lines.first()) {
        (_, None) => "Nothing waits for you.".to_string(),
        (1, Some(first)) => format!("1 thing waits for you: {first}"),
        (n, Some(first)) => format!("{n} things wait for you: {first}"),
    }
}

/// The Dashboard's groups, top to bottom, like rooms on floors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// The way in: Public Wi-Fi or a cable, its signal, speed and ping.
    Internet,
    /// What the router gives out: Wi-Fi, the wired ports, who is online.
    HomeNetwork,
    /// Ad block: on or off, what it turned away today, the top name.
    Privacy,
    /// The router itself: checks, what waits, load, heat, mode.
    Router,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Internet, Group::HomeNetwork, Group::Privacy, Group::Router];

    /// The header, in words (the stylesheet writes it in spaced capitals).
    pub fn label(self) -> &'static str {
        match self {
            Group::Internet => "Internet",
            Group::HomeNetwork => "Home network",
            Group::Privacy => "Privacy",
            Group::Router => "Router",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Group::Internet => "internet",
            Group::HomeNetwork => "home",
            Group::Privacy => "privacy",
            Group::Router => "router",
        }
    }
}

/// One thing the Dashboard shows as a card. Its title, icon, group and the
/// one place it opens are its own ([`Tile::title`] and the rest); its
/// state and line come from the update ([`cards`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tile {
    /// Is the internet there, and through which interface.
    WayIn,
    /// The uplink's speed now, down and up.
    Speed,
    /// How long the first armed health check's answer took.
    Ping,
    /// The uplink's radio signal (only when it is a Wi-Fi).
    Signal,
    /// How many devices are online now.
    Devices,
    /// Of them, on the router's Wi-Fi.
    Wifi,
    /// Of them, on a cable.
    Wired,
    /// Ad block: on with how many names, or off.
    AdBlock,
    /// Questions the blocklist turned away since midnight.
    BlockedToday,
    /// The name turned away most today.
    TopBlocked,
    /// The health checks, up and down.
    Health,
    /// What waits for the owner.
    Waiting,
    /// The load over the last minute and the memory in use.
    Load,
    /// The hottest sensor.
    Temperature,
    /// Observe or apply, and how long the router has been on.
    Mode,
}

impl Tile {
    /// Its title: what it is in plain words, the expert term beside a
    /// metaphor, so a power user finds the uplink and a family the way in.
    pub fn title(self) -> &'static str {
        match self {
            Tile::WayIn => "Way in (uplink)",
            Tile::Speed => "Speed now",
            Tile::Ping => "Answer time (ping)",
            Tile::Signal => "Router's own signal",
            Tile::Devices => "Devices online",
            Tile::Wifi => "On Wi-Fi",
            Tile::Wired => "On a cable",
            Tile::AdBlock => "Ad block",
            Tile::BlockedToday => "Blocked today",
            Tile::TopBlocked => "Top blocked",
            Tile::Health => "Health checks",
            Tile::Waiting => "Waiting for you",
            Tile::Load => "Router's work (load)",
            Tile::Temperature => "Temperature",
            Tile::Mode => "Mode",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tile::WayIn => Icon::Globe,
            Tile::Speed => Icon::Arrows,
            Tile::Ping => Icon::Pulse,
            Tile::Signal => Icon::Bars,
            Tile::Devices => Icon::Devices,
            Tile::Wifi => Icon::Wifi,
            Tile::Wired => Icon::Plug,
            Tile::AdBlock => Icon::Shield,
            Tile::BlockedToday => Icon::Blocked,
            Tile::TopBlocked => Icon::Ranked,
            Tile::Health => Icon::Heart,
            Tile::Waiting => Icon::Bell,
            Tile::Load => Icon::Gauge,
            Tile::Temperature => Icon::Thermometer,
            Tile::Mode => Icon::Eye,
        }
    }

    pub fn group(self) -> Group {
        match self {
            Tile::WayIn | Tile::Speed | Tile::Ping | Tile::Signal => Group::Internet,
            Tile::Devices | Tile::Wifi | Tile::Wired => Group::HomeNetwork,
            Tile::AdBlock | Tile::BlockedToday | Tile::TopBlocked => Group::Privacy,
            Tile::Health | Tile::Waiting | Tile::Load | Tile::Temperature | Tile::Mode => Group::Router,
        }
    }

    /// Where the card's one button goes, and what it says to a screen
    /// reader (each name is its own, so a list of links reads well). Only a
    /// link to the controls or a page: a change is made there, through its
    /// plan, never from the Dashboard. Every card leads somewhere.
    pub fn opens(self) -> (&'static str, &'static str) {
        match self {
            Tile::WayIn => ("/control#section-internet", "Internet controls"),
            Tile::Speed => ("/graphs", "Live speed of each connection"),
            Tile::Ping | Tile::Health => ("/c/health-checks", "Health checks"),
            Tile::Signal => ("/#section-monitor", "How the network has been"),
            Tile::Devices => ("/control#section-devices", "Devices controls"),
            Tile::Wifi => ("/control#section-home", "Wi-Fi controls"),
            Tile::Wired => ("/control#section-home", "Wired port controls"),
            Tile::AdBlock => ("/c/blocklist", "Ad block lists"),
            Tile::BlockedToday => ("/c/blocklist#section-report", "Ad block counting"),
            Tile::TopBlocked => ("/c/blocklist#section-report", "Names blocked most"),
            Tile::Waiting => ("/", "Status: what waits for you"),
            Tile::Load | Tile::Temperature => ("/#section-auto-check", "Router check-up"),
            Tile::Mode => ("/control#section-mode", "Mode: look-only or apply"),
        }
    }
}

pub use crate::verdict::Lit;

/// One card of one update.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Card {
    pub tile: Tile,
    pub lit: Lit,
    /// The one line under the title: the state in words.
    pub line: String,
    /// How full its bar is, 0 to 10, where a level means something (load,
    /// heat, signal); `None` is a full bar when on and none when off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// What the card shows when it is opened: its detail, line by line
    /// ([`details`]). The devices card opens the device list instead.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<Detail>,
}

/// One line of an opened card: what it is, and its value in words. Sent
/// as a pair (`["Ping", "23 ms"]`) to keep the update small.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Detail(pub String, pub String);

/// One detail line; a value not known is left out, not drawn as a dash.
fn detail(label: &str, value: Option<&str>) -> Option<Detail> {
    value.filter(|v| !v.is_empty()).map(|v| Detail(label.to_string(), v.to_string()))
}

/// What a card shows opened, from the whole update: only what its one
/// line has no room for. Pure, like [`cards`].
pub fn details(tile: Tile, live: &Live) -> Vec<Detail> {
    let (i, b, r) = (&live.internet, &live.shield, &live.router);
    let lines = match tile {
        Tile::WayIn => vec![detail("The uplink says", i.says.as_deref()), detail("Through", i.uplink.as_deref())],
        Tile::Speed => vec![detail("Down now", i.down.as_deref()), detail("Up now", i.up.as_deref())],
        Tile::Ping => vec![detail("Answer time", i.latency.as_deref())],
        Tile::Signal => vec![detail("Signal", i.signal.as_deref())],
        Tile::Devices | Tile::Waiting => Vec::new(),
        Tile::Wifi => return devices_on(live, false),
        Tile::Wired => return devices_on(live, true),
        Tile::AdBlock => vec![detail("Names on the list", b.blocked.as_deref())],
        Tile::BlockedToday => vec![detail("Turned away today", b.turned_away.as_deref())],
        Tile::TopBlocked => return b.top.iter().map(|(name, times)| Detail(name.clone(), format!("{times} times"))).collect(),
        Tile::Health => vec![detail("Up", b.checks_up.as_deref()), detail("Down", b.checks_down.as_deref())],
        Tile::Load => vec![detail("Last minute", r.busy.as_deref()), detail("Memory in use", r.memory.as_deref())],
        Tile::Temperature => vec![detail("Hottest sensor", r.temperature.as_deref())],
        Tile::Mode => vec![detail("Mode", Some(&live.mode)), detail("On for", r.up.as_deref().map(|u| u.split(" (").next().unwrap_or(u)))],
    };
    lines.into_iter().flatten().collect()
}

/// The devices on the router's Wi-Fi (or on a cable), each with its speed.
fn devices_on(live: &Live, cable: bool) -> Vec<Detail> {
    let speed = |row: &Row| match (&row.down, &row.up) {
        (Some(down), Some(up)) => format!("↓ {down} ↑ {up}"),
        _ => row.signal.clone().unwrap_or_else(|| "here".to_string()),
    };
    live.devices.iter().filter(|row| row.cable == cable).map(|row| Detail(row.name.clone(), speed(row))).collect()
}

/// The first number in `text` ("48.3 °C" is 48.3, "-46 dBm" is -46).
fn lead_number(text: &str) -> Option<f64> {
    text.split_whitespace().next()?.replace(',', "").parse().ok()
}

/// `value` on a 0 to 10 scale where `full` is 10.
fn level_of(value: f64, empty: f64, full: f64) -> u8 {
    (((value - empty) / (full - empty)) * 10.0).round().clamp(0.0, 10.0) as u8
}

/// "1 device", "3 devices".
fn devices_words(n: usize) -> String {
    if n == 1 {
        "1 device".to_string()
    } else {
        format!("{n} devices")
    }
}

/// One card, from its parts.
fn card(tile: Tile, lit: Lit, line: String, level: Option<u8>) -> Card {
    Card { tile, lit, line, level, more: Vec::new() }
}

/// Every card of one update, from what it read, section by section. Pure:
/// the same update gives the same cards (a test reads them).
pub fn cards(live: &Live) -> Vec<Card> {
    let mut out = internet_cards(live);
    out.extend(house_cards(&live.house));
    out.extend(shield_cards(&live.shield));
    out.push(match live.waiting.count {
        0 => card(Tile::Waiting, Lit::On, "Nothing to decide".into(), None),
        _ => card(Tile::Waiting, Lit::Warn, live.waiting.line.clone(), None),
    });
    out.extend(router_cards(&live.router, &live.mode));
    for card in &mut out {
        card.more = details(card.tile, live);
    }
    out
}

/// Is a drop of `kind` (its word) going on now, as the monitor sees it?
fn going_on(live: &Live, kind: &str) -> bool {
    live.incidents.iter().any(|i| i.ongoing() && i.kind == kind)
}

/// The way in: up or down, speed, ping and (on Wi-Fi) the signal. A drop
/// the monitor sees now colours the card it is about, whatever the last
/// reading said, so the cards never contradict the Status page.
fn internet_cards(live: &Live) -> Vec<Card> {
    let i = &live.internet;
    let outage = going_on(live, "outage");
    let mut out = vec![match i.good {
        _ if outage => card(Tile::WayIn, Lit::Fault, "Down now: see Status".into(), None),
        Some(true) => card(Tile::WayIn, Lit::On, format!("Up · {}", i.uplink.as_deref().unwrap_or("the way in")), None),
        Some(false) => card(Tile::WayIn, Lit::Fault, format!("Down · {}", i.says.as_deref().unwrap_or("no answer")), None),
        None if i.latency.is_some() => card(Tile::WayIn, Lit::On, "Up: health checks answer".into(), None),
        None => card(Tile::WayIn, Lit::Off, "Not checked: add a health check".into(), None),
    }];
    out.push(match (&i.down, &i.up) {
        (Some(down), Some(up)) => card(Tile::Speed, Lit::On, format!("↓ {down} · ↑ {up}"), None),
        _ => card(Tile::Speed, Lit::Off, "Measured from the next update".into(), None),
    });
    let slow = going_on(live, "slowdown");
    out.push(match i.latency.as_deref().and_then(|l| lead_number(l).map(|ms| (l, ms))) {
        Some((l, _)) if slow => card(Tile::Ping, Lit::Warn, format!("{l} now · slower than usual lately"), None),
        Some((l, ms)) if ms < 150.0 => card(Tile::Ping, Lit::On, format!("{l} · quick"), None),
        Some((l, ms)) if ms < 400.0 => card(Tile::Ping, Lit::Warn, format!("{l} · slow"), None),
        Some((l, _)) => card(Tile::Ping, Lit::Fault, format!("{l} · very slow"), None),
        None => card(Tile::Ping, Lit::Off, "No health check set up".into(), None),
    });
    if let Some((s, dbm)) = i.signal.as_deref().and_then(|s| lead_number(s).map(|d| (s, d))) {
        let level = Some(level_of(dbm, -95.0, -40.0));
        let dropped = going_on(live, "signal drop") || going_on(live, "link rate drop");
        out.push(match dbm {
            _ if dropped => card(Tile::Signal, Lit::Warn, format!("Weaker than usual · {s}"), level),
            d if d >= -67.0 => card(Tile::Signal, Lit::On, format!("Strong · {s}"), level),
            d if d >= -80.0 => card(Tile::Signal, Lit::Warn, format!("Fair · {s}"), level),
            _ => card(Tile::Signal, Lit::Fault, format!("Weak · {s}"), level),
        });
    }
    out
}

/// The home network: devices online, on Wi-Fi and on a cable.
fn house_cards(h: &House) -> Vec<Card> {
    let mut out = Vec::new();
    let house_speed = h.down.as_deref().map(|d| format!(" · ↓ {d}")).unwrap_or_default();
    out.push(match h.count {
        0 => card(Tile::Devices, Lit::Off, "No device online".into(), None),
        n => card(Tile::Devices, Lit::On, format!("{}{house_speed}", devices_words(n)), None),
    });
    out.push(match h.wifi {
        0 => card(Tile::Wifi, Lit::Off, "No device on Wi-Fi".into(), None),
        n => card(Tile::Wifi, Lit::On, format!("{} on Wi-Fi", devices_words(n)), None),
    });
    out.push(match h.wired {
        0 => card(Tile::Wired, Lit::Off, "No device on a cable".into(), None),
        n => card(Tile::Wired, Lit::On, format!("{} on a cable", devices_words(n)), None),
    });
    out
}

/// Ad block and the health checks. Ad block off is a warning: it is the
/// most important privacy fact on the page.
fn shield_cards(b: &Shield) -> Vec<Card> {
    let mut out = Vec::new();
    out.push(match b.blocked.as_deref().filter(|n| lead_number(n).is_some_and(|n| n > 0.0)) {
        Some(n) => card(Tile::AdBlock, Lit::On, format!("On · {n} names blocked"), None),
        None => card(Tile::AdBlock, Lit::Warn, "Off: ads and trackers get through".into(), None),
    });
    out.push(match &b.turned_away {
        Some(n) => card(Tile::BlockedToday, Lit::On, format!("{n} turned away"), None),
        None => card(Tile::BlockedToday, Lit::Off, "Not counted: switch counting on".into(), None),
    });
    out.push(match b.top.first() {
        Some((name, times)) => card(Tile::TopBlocked, Lit::On, format!("{name} · {times}"), None),
        None => card(Tile::TopBlocked, Lit::Off, "Nothing counted yet".into(), None),
    });

    let down = b.checks_down.as_deref().and_then(lead_number).unwrap_or(0.0);
    out.push(match (&b.checks_up, &b.checks_down) {
        (up, Some(d)) if down > 0.0 => card(Tile::Health, Lit::Fault, format!("{d} down · {} up", up.as_deref().unwrap_or("0")), None),
        (Some(up), _) => card(Tile::Health, Lit::On, format!("All {up} up"), None),
        _ => card(Tile::Health, Lit::Off, "None set up yet".into(), None),
    });
    out
}

/// How busy the router is, for each of its processors: 0.7 a core is
/// calm, up to 1 busy, above that work waits. With the cores not known,
/// one core is assumed (the strictest).
fn load_state(load: f64, cores: Option<usize>) -> (Lit, &'static str, f64) {
    let per_core = load / cores.unwrap_or(1).max(1) as f64;
    let (lit, word) = if per_core < 0.7 {
        (Lit::On, "Calm")
    } else if per_core <= 1.0 {
        (Lit::Warn, "Busy")
    } else {
        (Lit::Fault, "Overloaded")
    };
    (lit, word, per_core)
}

/// The router itself: load, temperature and the mode.
fn router_cards(r: &Router, mode: &str) -> Vec<Card> {
    let mut out = Vec::new();
    out.push(match r.busy.as_deref().and_then(lead_number) {
        Some(n) => {
            let (lit, word, per_core) = load_state(n, r.cores);
            let cores = r.cores.map(|c| format!(" on {c} cores")).unwrap_or_default();
            card(Tile::Load, lit, format!("{word} · {n:.2}{cores}"), Some(level_of(per_core, 0.0, 1.0)))
        }
        None => card(Tile::Load, Lit::Off, "Not read yet".into(), None),
    });
    out.push(match r.temperature.as_deref().and_then(|t| lead_number(t).map(|c| (t, c))) {
        Some((t, c)) => {
            let (lit, word) = if c < 70.0 {
                (Lit::On, "cool")
            } else if c < 85.0 {
                (Lit::Warn, "warm")
            } else {
                (Lit::Fault, "hot")
            };
            card(Tile::Temperature, lit, format!("{t} · {word}"), Some(level_of(c, 20.0, 90.0)))
        }
        None => card(Tile::Temperature, Lit::Off, "This router has no sensor".into(), None),
    });
    out.push(match mode {
        "apply" => card(Tile::Mode, Lit::On, "Apply: plans change the router".into(), None),
        _ => card(Tile::Mode, Lit::Off, "Look-only: plans are made, not run".into(), None),
    });
    out
}

/// The whole page, drawn from one update: the shell's side nav, the
/// verdict line and the recent problems, a legend of the colours, then the
/// groups of cards. Every card carries `data-tile`, and the script
/// rewrites its state and line in place; the device rows are rebuilt from
/// the list. Without the script it is a snapshot and says so.
pub fn page(live: &Live, theme: Option<&str>, role: Option<crate::roles::Role>) -> String {
    let script = format!(
        "<link rel=\"icon\" href=\"/favicon.svg\" type=\"image/svg+xml\"><link rel=\"stylesheet\" href=\"{}\"><script src=\"{}\" defer></script>",
        crate::assets::asset_url("/dash.css"),
        crate::assets::asset_url("/live.js")
    );
    let mut out = crate::html::bare_page_start("Dashboard", theme, &script, None);
    out.push_str("<a class=\"skip\" href=\"#main\">Skip to the page</a><div class=\"dash shell\">");
    crate::html::side_nav(role, "/live", None, &mut out);
    let _ = write!(
        out,
        "<main id=\"main\" class=\"live dash-main\" data-every=\"{}\"><header class=\"dash-head\"><h1>Dashboard</h1><p class=\"live-note\" id=\"live-note\">A snapshot read at <span data-live=\"at\">{}</span>. Reload the page to read again.</p><p class=\"sr-only\" id=\"live-state\" role=\"status\"></p></header>",
        live.every,
        escape(&live.at)
    );
    draw_verdict(live, role, &mut out);
    for group in Group::ALL {
        let _ = write!(
            out,
            "<section class=\"dash-group\" aria-labelledby=\"group-{id}\"><h2 class=\"dash-label\" id=\"group-{id}\">{}</h2><div class=\"dash-cards\">",
            group.label(),
            id = group.id()
        );
        for card in live.cards.iter().filter(|c| c.tile.group() == group) {
            draw_card(card, live, role, &mut out);
        }
        out.push_str("</div></section>");
    }
    // "Learn more" is drawn only when the Learn add-on is built in: without
    // it /learn is a 404 (UI-3).
    let learn = if crate::roles::View::Learn.built() {
        format!(" · <a href=\"{}\">How to read the Dashboard</a>", crate::roles::LEARN_DASHBOARD)
    } else {
        String::new()
    };
    let _ = write!(
        out,
        "<footer class=\"dash-foot\"><span data-live=\"asks\">{}</span> readings from the router this update{learn}</footer></main></div></body></html>",
        live.asks
    );
    out
}

/// The word a colour stands for, so a state is never told by colour alone.
pub fn lit_word(lit: Lit) -> &'static str {
    match lit {
        Lit::On => "OK",
        Lit::Warn => "Needs a look",
        Lit::Fault => "Problem",
        Lit::Off => "Off or not known",
    }
}

fn lit_name(lit: Lit) -> &'static str {
    match lit {
        Lit::On => "on",
        Lit::Off => "off",
        Lit::Warn => "warn",
        Lit::Fault => "fault",
    }
}

/// The verdict: one line (internet, ad block, who is online, problems of
/// the last day), each part a link; it is the page's one polite live
/// region, and the script rewrites it only when its words change. Then
/// the problems the monitor saw (the Status page's own list), and the
/// colours' legend.
fn draw_verdict(live: &Live, role: Option<crate::roles::Role>, out: &mut String) {
    let v = &live.verdict;
    let allowed = |path: &str| role.is_some_and(|r| crate::roles::may(r, &actix_web::http::Method::GET, path));
    let _ = write!(
        out,
        "<section class=\"verdict\" data-lit=\"{}\" aria-labelledby=\"verdict-title\"><h2 class=\"sr-only\" id=\"verdict-title\">In one line</h2><p class=\"verdict-line\" id=\"verdict-line\" role=\"status\" aria-live=\"polite\" data-line=\"{}\">",
        lit_name(v.lit),
        escape(&v.line)
    );
    for part in &v.parts {
        let word = lit_word(part.lit);
        if allowed(part.href) {
            let _ = write!(
                out,
                "<a class=\"chip\" data-lit=\"{}\" href=\"{}\" title=\"{word}\">{}</a>",
                lit_name(part.lit),
                part.href,
                escape(&part.words)
            );
        } else {
            let _ = write!(out, "<span class=\"chip\" data-lit=\"{}\" title=\"{word}\">{}</span>", lit_name(part.lit), escape(&part.words));
        }
    }
    out.push_str("</p><ol class=\"incidents\" id=\"incidents\" aria-label=\"Problems in the last day\">");
    for incident in live.incidents.iter().take(crate::verdict::INCIDENTS_SHOWN) {
        draw_incident(incident, out);
    }
    out.push_str("</ol>");
    if allowed(crate::html::STATUS_PATH) {
        out.push_str("<p class=\"dash-links\"><a href=\"/#section-monitor\">Every problem, with the timeline, on Status</a></p>");
    }
    out.push_str("<p class=\"legend\" aria-label=\"What the colours mean\">");
    for lit in [Lit::On, Lit::Warn, Lit::Fault, Lit::Off] {
        let _ = write!(out, "<span class=\"key\" data-lit=\"{}\">{}</span>", lit_name(lit), lit_word(lit));
    }
    out.push_str("</p></section>");
}

/// One problem: going on or over, what and when (the time in UTC, which
/// the script shows in the reader's own time), and what was read.
fn draw_incident(i: &crate::verdict::Incident, out: &mut String) {
    let (lit, state) = if i.ongoing() { ("fault", "Going on") } else { ("warn", "Over") };
    let stamp = |at: u64| wick_router::journal::utc_timestamp(std::time::UNIX_EPOCH + Duration::from_secs(at));
    let time = |at: u64| {
        let full = stamp(at);
        let short = full.get(11..16).unwrap_or(&full).to_string();
        format!("<time datetime=\"{}\" data-local>{short} UTC</time>", escape(&full))
    };
    let when = match i.ended {
        Some(end) => format!("from {} to {}", time(i.started), time(end)),
        None => format!("since {}", time(i.started)),
    };
    let _ = write!(
        out,
        "<li data-lit=\"{lit}\"><span class=\"chip\" data-lit=\"{lit}\">{state}</span> <span>{} of {} {when}: {}</span></li>",
        escape(i.kind),
        escape(&i.what),
        escape(&i.says)
    );
}

/// One card: its face (icon tile, title and state line), which the script
/// turns into a button that opens the card in place (without the script it
/// is plain text, not a button that does nothing), its one link (to a page
/// this role may open), its level bar, and what it shows opened. The
/// server draws the opened part visible, so the page without the script
/// still shows it; the script folds every card and opens one at a time.
fn draw_card(card: &Card, live: &Live, role: Option<crate::roles::Role>, out: &mut String) {
    let tile = card.tile;
    let name = serde_json::to_value(tile).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let lit = lit_name(card.lit);
    let level = card.level.map(|l| l.to_string()).unwrap_or_default();
    let _ = write!(
        out,
        "<article class=\"tile\" data-tile=\"{name}\" data-lit=\"{lit}\" data-level=\"{level}\" aria-labelledby=\"tile-{name}\"><div class=\"tile-face\" data-controls=\"more-{name}\"><span class=\"tile-icon\">{}</span><span class=\"tile-text\"><span class=\"tile-title\" id=\"tile-{name}\">{}</span><span class=\"tile-line\">{}</span><span class=\"sr-only tile-state\"> ({})</span></span></div>",
        tile.icon().svg(),
        tile.title(),
        escape(&card.line),
        lit_word(card.lit)
    );
    let allowed = |path: &str| role.is_some_and(|r| crate::roles::may(r, &actix_web::http::Method::GET, path));
    let (href, label) = tile.opens();
    let opens = allowed(href);
    if opens {
        let _ = write!(out, "<a class=\"tile-act\" href=\"{href}\" aria-label=\"{label}\" title=\"{label}\">{}</a>", Icon::Chevron.svg());
    }
    out.push_str("<span class=\"tile-level\" aria-hidden=\"true\"></span>");
    let _ = write!(out, "<div class=\"tile-more\" id=\"more-{name}\">");
    if tile == Tile::Devices {
        draw_devices(live, out);
    } else {
        draw_details(&card.more, out);
    }
    if opens {
        let _ = write!(out, "<p class=\"dash-links\"><a href=\"{href}\">Open {label}</a></p>");
    }
    out.push_str("</div></article>");
}

/// An opened card's lines, as a list of terms and values; with none, it
/// says the card's page has the rest.
fn draw_details(more: &[Detail], out: &mut String) {
    if more.is_empty() {
        out.push_str("<p class=\"live-empty\">Its page below has the rest.</p><dl class=\"tile-dl\" hidden></dl>");
        return;
    }
    out.push_str("<dl class=\"tile-dl\">");
    for line in more {
        let _ = write!(out, "<dt>{}</dt><dd>{}</dd>", escape(&line.0), escape(&line.1));
    }
    out.push_str("</dl>");
}

/// Who is online, busiest first: what the devices card shows opened.
fn draw_devices(live: &Live, out: &mut String) {
    out.push_str("<ol class=\"live-rows\" id=\"live-rows\">");
    for row in &live.devices {
        draw_row(row, out);
    }
    out.push_str("</ol>");
    if live.devices.is_empty() {
        out.push_str("<p class=\"live-empty\" id=\"live-empty\">No device is at home now.</p>");
    }
    let more = if live.more > 0 { format!("{} more, quieter, on the Devices page.", live.more) } else { String::new() };
    let _ = write!(out, "<p class=\"dash-links\"><span data-live=\"more\">{more}</span></p>");
}

/// A row's speed when no station list counts the device.
const CABLE_WORDS: &str = "on a cable: its speed is on Usage";

/// A row's speed before two updates were read.
const NEXT_WORDS: &str = "speed: measured at the next update";

/// One device's row: its name, its speed now, then the rest small.
fn draw_row(row: &Row, out: &mut String) {
    let speed = match (&row.down, &row.up) {
        (Some(down), Some(up)) => format!("↓ {} ↑ {}", escape(down), escape(up)),
        _ if row.cable => CABLE_WORDS.to_string(),
        _ => NEXT_WORDS.to_string(),
    };
    let mut rest = Vec::new();
    if let (Some(got), Some(sent)) = (&row.got, &row.sent) {
        rest.push(format!("got {}, sent {}", escape(got), escape(sent)));
    }
    if let Some(signal) = &row.signal {
        rest.push(escape(signal));
    }
    if let Some(joined) = &row.joined {
        rest.push(format!("joined {}", escape(joined)));
    }
    if let Some(address) = &row.address {
        rest.push(escape(address));
    }
    let _ = write!(
        out,
        "<li><span class=\"live-name\">{}</span><span class=\"live-speed\">{speed}</span><span class=\"live-meta\">{}</span></li>",
        escape(&row.name),
        rest.join(" · ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Instant;

    use actix_web::http::StatusCode;
    use actix_web::test::{call_service, init_service, read_body, TestRequest};
    use wick_core::{Command, Look, Thing};
    use wick_router::concept::Concept;
    use wick_router::programs::iw;
    use wick_router::simulated::Simulated;

    use crate::lifecycle::Fresh;

    /// The recorded board, its station list counting on: each time it is
    /// asked, the phone has got 1,000,000 bytes more and sent 100,000
    /// more, 10 s later (synthetic).
    struct BusyPhone {
        board: Simulated,
        asked: AtomicU64,
    }

    impl Machine for BusyPhone {
        fn name(&self) -> &'static str {
            self.board.name()
        }

        fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
            match self.board.look(asking, look) {
                Answer::Text(text) if *look == iw::stations("wlp3s0") => {
                    let n = self.asked.fetch_add(1, Ordering::Relaxed);
                    Answer::Text(
                        text.replace("tx bytes:\t106843693", &format!("tx bytes:\t{}", 106_843_693 + n * 1_000_000))
                            .replace("rx bytes:\t3222855", &format!("rx bytes:\t{}", 3_222_855 + n * 100_000))
                            .replace("connected time:\t394 seconds", &format!("connected time:\t{} seconds", 394 + n * 10)),
                    )
                }
                other => other,
            }
        }

        fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
            self.board.run(asking, command)
        }

        fn has(&self, thing: &Thing) -> bool {
            self.board.has(thing)
        }
    }

    fn busy_phone() -> BusyPhone {
        BusyPhone { board: Simulated::new(), asked: AtomicU64::new(0) }
    }

    /// Every job on `machine`, adopted and looked at as wickd first meets
    /// them; the device list's job looked at twice, so it has a speed.
    fn jobs_on(machine: &dyn Machine) -> Vec<Concept> {
        let mut ask = |way: &WayAbout, look: &Look| machine.look(way, look);
        let mut jobs: Vec<Concept> = wick_router::registry::all_ids().into_iter().filter_map(wick_router::registry::one).collect();
        for job in &mut jobs {
            job.probe(&|thing| machine.has(thing));
            job.adopt(&mut ask);
            job.look(&mut ask);
            if job.metrics().iter().any(|m| m.id == HOUSE_GOT) {
                job.look(&mut ask);
            }
        }
        jobs
    }

    fn sources(jobs: &[Concept], said: &Arc<Said>, now: Duration, fresh: Duration) -> Sources {
        Sources {
            ways: jobs.iter().filter_map(Concept::way).collect(),
            said: Arc::clone(said),
            asking: said.asking(now, Fresh::Within(fresh)),
            // The uplink's check and a heat sensor said first (synthetic).
            metrics: [
                Metric::new("internet", "", "", Reading::State { words: "works".into(), good: Some(true) }),
                Metric::new("hottest_temperature", "", "", Reading::MilliCelsius(48_312)),
            ]
            .into_iter()
            .chain(jobs.iter().flat_map(Concept::metrics))
            .collect(),
            devices_page: jobs.iter().find(|j| j.metrics().iter().any(|m| m.id == HOUSE_GOT)).map(Concept::page),
            blocked_page: Some(Node::Table {
                columns: vec![ColumnName::new("name", TOP_TERM), ColumnName::new("times", "answers")],
                rows: vec![vec![Node::code("ads.example"), Node::body("41")]],
            }),
            mode: "observe".into(),
            latency_ms: Some(23),
            waiting: vec!["Wi-Fi asks to change its channel.".into()],
            wickd_kb: Some(6_000),
            every: 2,
            incidents: Vec::new(),
            cores: Some(4),
        }
    }

    #[test]
    fn the_page_puts_each_device_name_first_with_its_speed_and_the_house_on_top() {
        let board = busy_phone();
        let jobs = jobs_on(&board);
        let said = Arc::new(Said::new(1 << 20));
        let live = read(sources(&jobs, &said, Duration::from_secs(10), Duration::ZERO), &board, &mut Memory::default());
        let phone = live.devices.first().cloned().unwrap_or_default();
        assert_eq!(phone.name, "pixel-9", "the name the lease gives, busiest first: {:?}", live.devices);
        // 1,000,000 bytes in 10 s is 800 kbit/s; 100,000 is 80 kbit/s.
        assert_eq!((phone.down.as_deref(), phone.up.as_deref()), (Some("800.0 kbit/s"), Some("80.0 kbit/s")));
        assert!(phone.got.as_deref().is_some_and(|g| g.ends_with(" MB")) && phone.sent.is_some(), "{phone:?}");
        assert_eq!(phone.signal.as_deref(), Some("strong, -46 dBm"));
        assert_eq!(phone.address.as_deref(), Some("10.77.0.203"));
        assert!(phone.joined.is_some() && !phone.cable);
        assert_eq!(live.house.down.as_deref(), Some("800.0 kbit/s"));
        let html = page(&live, None, Some(crate::roles::Role::Admin));
        let groups: Vec<usize> = ["INTERNET", "HOME NETWORK", "PRIVACY", "ROUTER"]
            .iter()
            .map(|g| html.to_uppercase().find(&format!(">{g}</H2>")).unwrap_or(usize::MAX))
            .collect();
        assert!(groups.windows(2).all(|w| w[0] < w[1] && w[1] != usize::MAX), "the four groups in order: {groups:?}");
        let cards = html.find("data-tile=\"devices\"").unwrap_or(usize::MAX);
        let name = html.find("<span class=\"live-name\">pixel-9</span>").unwrap_or(0);
        assert!(cards < name, "the cards on top, then who is online: {html}");
        assert!(html.contains("↓ 800.0 kbit/s ↑ 80.0 kbit/s"), "{html}");
        assert!(html.contains("48.3 °C · cool") && html.contains("23 ms · quick") && html.contains("Up · "), "{html}");
        assert!(html.contains("1 thing waits for you: Wi-Fi asks to change its channel."), "{html}");
        assert!(!html.contains("style=\"") && !html.contains("<script>"), "the content security policy allows neither");
        assert!(html.contains("A snapshot read at"), "without the script it says it is a snapshot");
        assert!(html.contains("ads.example · 41"), "the top blocked name: {html}");
        assert!(html.contains("Look-only: plans are made, not run"), "the mode: {html}");
        for area in ["internet", "devices", "home", "mode"] {
            assert!(html.contains(&format!("href=\"/control#section-{area}\"")), "each group links to its control: {area}");
        }
        for tile in &live.cards {
            assert!(html.contains(&format!("href=\"{}\"", tile.tile.opens().0)), "every card leads somewhere: {:?}", tile.tile);
        }
        assert!(html.contains("data-line=\"Internet OK · Ad block off · 1 device online\""), "the verdict: {html}");
        assert!(!html.contains("One way in"), "explanations live in Learn");
        assert_eq!(html.contains("How to read the Dashboard"), cfg!(feature = "learn"), "the link only where /learn exists");
        assert!(html.contains("aria-label=\"Views\"") && html.contains("aria-current=\"page\""), "the side nav: {html}");
        let developer = page(&live, None, Some(crate::roles::Role::Developer));
        assert!(!developer.contains("href=\"/control#"), "no button to a place this role may not open");
    }

    #[test]
    fn a_cards_state_is_in_its_words_as_well_as_its_colour() {
        let mut live = Live { mode: "observe".into(), ..Live::default() };
        live.internet = Internet { good: Some(false), says: Some("no answer from 1.1.1.1".into()), ..Internet::default() };
        live.router.temperature = Some("88.0 °C".into());
        live.router.busy = Some("2.10".into());
        live.router.cores = Some(3);
        live.shield.checks_up = Some("2".into());
        live.shield.checks_down = Some("1".into());
        let cards = cards(&live);
        let of = |tile: Tile| cards.iter().find(|c| c.tile == tile).cloned().unwrap_or_else(|| panic!("{tile:?} in {cards:?}"));
        assert_eq!((of(Tile::WayIn).lit, of(Tile::WayIn).line.as_str()), (Lit::Fault, "Down · no answer from 1.1.1.1"));
        assert_eq!((of(Tile::Temperature).lit, of(Tile::Temperature).line.as_str()), (Lit::Fault, "88.0 °C · hot"));
        assert_eq!((of(Tile::Load).lit, of(Tile::Load).level), (Lit::Warn, Some(7)), "2.1 on 3 cores is busy, not an alarm");
        assert_eq!(load_state(2.1, Some(16)).0, Lit::On, "the same load on 16 cores is calm");
        assert_eq!(load_state(2.1, None).0, Lit::Fault, "cores not known: one is assumed");
        assert_eq!(of(Tile::Health).line, "1 down · 2 up");
        assert_eq!((of(Tile::AdBlock).lit, of(Tile::AdBlock).line.as_str()), (Lit::Warn, "Off: ads and trackers get through"));
        assert_eq!((of(Tile::Mode).lit, of(Tile::Mode).line.as_str()), (Lit::Off, "Look-only: plans are made, not run"));
        assert!(!cards.iter().any(|c| c.tile == Tile::Signal), "no signal card on a cable");
        for card in &cards {
            assert!(!card.line.is_empty(), "every card says its state: {card:?}");
        }
    }

    #[test]
    fn a_device_whose_address_is_only_lent_is_not_here_now() {
        let board = Simulated::new();
        let jobs = jobs_on(&board);
        let said = Arc::new(Said::new(1 << 20));
        let live = read(sources(&jobs, &said, Duration::from_secs(10), Duration::ZERO), &board, &mut Memory::default());
        let names: Vec<&str> = live.devices.iter().map(|d| d.name.as_str()).collect();
        let page = jobs.iter().find(|j| j.metrics().iter().any(|m| m.id == HOUSE_GOT)).map(Concept::page);
        let listed = page.as_ref().and_then(find_table).map_or(0, |(_, rows)| rows.len());
        assert!(listed > names.len(), "the Devices page lists more than are here now: {names:?}");
        assert_eq!(live.house.count, names.len());
        // Every expert term the rows are read by is on the Devices page.
        let (columns, _) = page.as_ref().and_then(find_table).unwrap_or_default();
        for term in [NAME_TERM, ADDRESS_TERM, HOW_TERM, SIGNAL_TERM, COUNTED_TERM, RATE_TERM, JOINED_TERM, MAC_TERM] {
            assert!(columns.iter().any(|c| c.expert == term), "{term}");
        }
    }

    #[test]
    fn one_update_asks_each_question_once_and_a_second_within_the_reuse_asks_none() {
        let board = Simulated::new();
        let jobs = jobs_on(&board);
        let said = Arc::new(Said::new(1 << 20));
        let reuse = Duration::from_secs(2);
        let first = read(sources(&jobs, &said, Duration::from_secs(10), reuse), &board, &mut Memory::default());
        let asked = asked_since(&said, Duration::from_secs(10), Duration::from_secs(10));
        // The route, the counters and three /proc files.
        assert_eq!(asked, 5, "{first:?}");
        let _ = read(sources(&jobs, &said, Duration::from_secs(11), reuse), &board, &mut Memory::default());
        assert_eq!(asked_since(&said, Duration::from_secs(11), Duration::from_secs(11)), 0, "all reused");
        let _ = read(sources(&jobs, &said, Duration::from_secs(13), reuse), &board, &mut Memory::default());
        assert_eq!(asked_since(&said, Duration::from_secs(13), Duration::from_secs(13)), 5, "the next update asks once each");
    }

    #[test]
    fn a_speed_written_for_a_person_reads_back_to_sort_by() {
        for n in [0_u64, 999, 1_000, 80_000, 800_000, 12_345_678, 2_500_000_000] {
            let text = Reading::BitsPerSecond(n).text();
            let back = scaled(Some(&text), "bit/s");
            assert!(back <= n && n - back < n / 100 + 1, "{n} -> {text} -> {back}");
        }
        assert_eq!(scaled(Some("107.8 MB"), "B"), 107_800_000);
        assert_eq!(scaled(None, "B"), 0);
        assert_eq!(scaled(Some("soon"), "B"), 0);
    }

    #[test]
    fn the_uplinks_speed_is_two_counts_apart_and_a_reused_count_keeps_it() {
        let then = (Duration::from_secs(10), "wan0".to_string(), 1_000, 500);
        assert_eq!(link_rate(Some(&then), (Duration::from_secs(12), "wan0", 251_000, 25_500), None), Some((1_000_000, 100_000)));
        assert_eq!(link_rate(Some(&then), (Duration::from_secs(10), "wan0", 1_000, 500), Some((7, 8))), Some((7, 8)));
        assert_eq!(link_rate(Some(&then), (Duration::from_secs(12), "wan0", 10, 500), None), None, "the counter went back");
        assert_eq!(link_rate(Some(&then), (Duration::from_secs(12), "lte0", 9_000, 900), None), None, "another uplink");
        assert_eq!(link_rate(None, (Duration::from_secs(12), "wan0", 9_000, 900), None), None);
    }

    #[test]
    fn no_road_out_is_down_whatever_an_older_check_said() {
        let works = Reading::State { words: "works".into(), good: Some(true) };
        let shown = internet(Some(&works), None, None, None);
        assert_eq!((shown.state.as_str(), shown.good), ("Down", Some(false)));
        let shown = internet(None, Some("wan0".into()), None, None);
        assert_eq!((shown.state.as_str(), shown.good), ("Not checked yet", None));
    }

    #[test]
    fn a_device_with_no_name_is_told_apart_by_the_end_of_its_address() {
        assert_eq!(short_mac("02:00:00:00:00:0d"), "000d");
        assert_eq!(short_mac("02:00:00:00:00:0d, private"), "000d");
        // Synthetic addresses and names only.
        assert_eq!(friendly_name(Some("pixel-9".into()), Some("02:00:00:00:00:0d"), None), "pixel-9");
        assert_eq!(friendly_name(Some("*".into()), Some("02:00:00:00:00:0d"), None), "Device ·000d");
        assert_eq!(friendly_name(None, Some("02:00:00:00:00:0d, private"), None), "Device ·000d");
        assert_eq!(friendly_name(None, None, Some("10.77.0.9")), "Device at 10.77.0.9");
        assert_eq!(friendly_name(None, None, None), "Device");
        // UI-2: a name of nothing visible is no name; a bidi override is cut out.
        assert_eq!(friendly_name(Some("\u{200B}\u{200B}".into()), Some("02:00:00:00:00:0d"), None), "Device ·000d");
        assert_eq!(friendly_name(Some("pi\u{202E}xel".into()), None, None), "pixel");
        for name in [friendly_name(None, None, None), friendly_name(Some("localhost".into()), None, None)] {
            assert!(!name.to_lowercase().contains("unnamed"), "{name}");
        }
    }

    const HOST: &str = "127.0.0.1:8088";

    fn get(path: &str) -> TestRequest {
        TestRequest::get().uri(path).peer_addr(std::net::SocketAddr::from(([127, 0, 0, 1], 50_000))).insert_header(("host", HOST))
    }

    #[test]
    fn only_the_logged_in_owner_reads_it_and_the_json_carries_no_secret() {
        let (wick, folder) = crate::handler_tests::wick("live");
        let (cookie, csrf) = crate::handler_tests::owner(&wick);
        let session = cookie.split_once('=').map(|(_, s)| s.to_string()).unwrap_or_default();
        actix_web::rt::System::new().block_on(async move {
            let app = init_service(crate::app(wick, 64 * 1024)).await;
            let nobody = call_service(&app, get("/live").to_request()).await;
            assert_eq!(nobody.status(), StatusCode::SEE_OTHER, "to the login page");
            let nobody = call_service(&app, get("/api/live").to_request()).await;
            assert_eq!(nobody.status(), StatusCode::UNAUTHORIZED);
            let page = call_service(&app, get("/live").insert_header(("cookie", cookie.as_str())).to_request()).await;
            assert_eq!(page.status(), StatusCode::OK);
            let policy = page.headers().get("content-security-policy").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            assert!(policy.contains("connect-src 'self'") && policy.contains("script-src 'self'"), "{policy}");
            let page = String::from_utf8(read_body(page).await.to_vec()).unwrap_or_default();
            assert!(page.contains("pixel-9") && page.contains("/live.js") && page.contains("/dash.css?v="), "{page}");
            let answer = call_service(&app, get("/api/live").insert_header(("cookie", cookie.as_str())).to_request()).await;
            assert_eq!(answer.status(), StatusCode::OK);
            let body = String::from_utf8(read_body(answer).await.to_vec()).unwrap_or_default();
            assert!(body.contains("\"name\":\"pixel-9\"") && body.contains("\"asks\":"), "{body}");
            for secret in
                ["example-passphrase", "copper kettle", "wpa", "psk", "password", "token", "csrf", session.as_str(), csrf.as_str()]
            {
                assert!(!body.to_lowercase().contains(&secret.to_lowercase()), "the JSON carries {secret}: {body}");
            }
            let script = call_service(&app, get("/live.js").insert_header(("cookie", cookie.as_str())).to_request()).await;
            assert_eq!(script.status(), StatusCode::OK);
        });
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The cost, measured on the recorded board: one update's bytes, and
    /// how long an update takes to read and draw (said in the record).
    #[test]
    fn one_update_is_small_and_quick() {
        let board = busy_phone();
        let jobs = jobs_on(&board);
        let said = Arc::new(Said::new(1 << 20));
        let started = Instant::now();
        let live = read(sources(&jobs, &said, Duration::from_secs(10), Duration::ZERO), &board, &mut Memory::default());
        let html = page(&live, None, Some(crate::roles::Role::Admin));
        let took = started.elapsed();
        let json = serde_json::to_string(&live).unwrap_or_default();
        eprintln!("live: {} bytes of JSON, {} of page, {took:?} to read and draw", json.len(), html.len());
        // 2,048 before cards opened in place (2026-12-04); each card's
        // detail lines added about 200 bytes on the recorded board; the
        // verdict line and its parts about 400 more (2026-12-05).
        assert!(json.len() < 3_072, "{json}");
    }

    /// UI-5: a house of 13 devices (a phone each, a laptop, a TV, a few
    /// plugs) is the usual size, and the update is asked every 2 s, so its
    /// size is counted honestly: the one-device budget above plus what each
    /// further row costs. Every field a row can have is set, so this is the
    /// largest a row gets (a long name and an IPv6-sized address aside).
    #[test]
    fn an_update_for_a_house_of_thirteen_devices_stays_within_its_budget() {
        let board = busy_phone();
        let jobs = jobs_on(&board);
        let said = Arc::new(Said::new(1 << 20));
        let mut live = read(sources(&jobs, &said, Duration::from_secs(10), Duration::ZERO), &board, &mut Memory::default());
        let one = live.devices.first().cloned().unwrap_or_default();
        let alone = serde_json::to_string(&live).unwrap_or_default().len();
        live.devices = (0..13)
            .map(|n| Row { name: format!("living-room-device-{n:02}"), address: Some(format!("10.77.0.{}", 200 + n)), ..one.clone() })
            .collect();
        live.house.count = 13;
        live.cards = cards(&live);
        let json = serde_json::to_string(&live).unwrap_or_default();
        let per_row = (json.len() - alone) / 12;
        eprintln!(
            "live, 13 devices: {} bytes of JSON ({per_row} a further row), page {}",
            json.len(),
            page(&live, None, Some(crate::roles::Role::Admin)).len()
        );
        assert!(per_row < 300, "a row of a device costs {per_row} bytes: {json}");
        // Measured 5,304 bytes: about 2.2 KB for the house and its cards,
        // and 257 bytes for each row. Raised from the one-device 2,560 on
        // purpose; the payload is not trimmed, since every field is shown.
        assert!(json.len() < 6_000, "{} bytes: {json}", json.len());
    }

    /// UI-1, UI-5: the page's markup, read without its script: the note that
    /// is rewritten every 2 s is not a live region (only the quiet one is),
    /// a card's face is not a button that does nothing, the Dashboard's
    /// stylesheet comes after wick's own, and the head names the ground's
    /// colour for a phone's bars.
    #[test]
    fn the_page_without_its_script_has_no_dead_buttons_and_one_quiet_live_region() {
        let board = busy_phone();
        let jobs = jobs_on(&board);
        let said = Arc::new(Said::new(1 << 20));
        let live = read(sources(&jobs, &said, Duration::from_secs(10), Duration::ZERO), &board, &mut Memory::default());
        let html = page(&live, None, Some(crate::roles::Role::Admin));
        assert!(!html.contains("aria-expanded") && !html.contains("<button"), "no button the script has not made");
        assert!(html.contains("class=\"tile-face\" data-controls=\"more-devices\""), "{html}");
        assert!(html.contains("id=\"live-note\">") && html.contains("id=\"live-state\" role=\"status\""), "the note is not announced");
        assert!(html.contains("id=\"verdict-line\" role=\"status\" aria-live=\"polite\""), "the verdict is the polite summary");
        assert_eq!(html.matches("role=\"status\"").count(), 2, "the verdict, and the quiet one for the update's own state");
        let (style, dash) = (html.find("/style.css?v=").unwrap_or(usize::MAX), html.find("/dash.css?v=").unwrap_or(0));
        assert!(style < dash, "the Dashboard's look after wick's own");
        assert!(html.contains("name=\"theme-color\" content=\"#000000\" media=\"(prefers-color-scheme: dark)\""), "{html}");
        let script = SCRIPT;
        assert!(script.contains("announce('login'") && script.contains("announce('failed'"), "state changes are spoken, once each");
        assert!(script.contains("verdict.dataset.line !== v.line"), "the verdict is rewritten only when its words change");
    }

    /// The colour of a `#rrggbb` as its relative luminance (WCAG 2.2).
    fn luminance(hex: &str) -> f64 {
        let part = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).map(|v| f64::from(v) / 255.0).unwrap_or(0.0);
        let linear = |v: f64| if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * linear(part(1)) + 0.7152 * linear(part(3)) + 0.0722 * linear(part(5))
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The first value written after `token:` in the Dashboard's stylesheet.
    fn token(name: &str) -> String {
        let css = include_str!("dash.css");
        let after = css.split(&format!("{name}:")).nth(1).unwrap_or_default();
        after.split(';').next().unwrap_or_default().trim().to_string()
    }

    /// UI-4: the tab bar and rail are at least 80 % opaque in both themes
    /// (it was 6 % in the dark one), and the dimmest text on it reads at
    /// 4.5:1 over the brightest and darkest cards that scroll under it.
    #[test]
    fn the_nav_is_nearly_solid_and_its_text_reads() {
        let nav = token("--d-nav");
        let alphas: Vec<f64> =
            nav.split("rgb(").skip(1).filter_map(|c| c.split('/').nth(1)?.split(')').next()?.trim().parse().ok()).collect();
        assert_eq!(alphas.len(), 2, "one for each theme: {nav}");
        assert!(alphas.iter().all(|a| *a >= 0.8), "{nav}");
        // Over the worst backdrop (the darkest and the lightest card of each
        // theme) the bar's own colour is mixed with it at that opacity.
        let mix = |bar: [f64; 3], alpha: f64, back: [f64; 3]| {
            let c = |i: usize| (bar[i] * alpha + back[i] * (1.0 - alpha)).round() as u8;
            format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
        };
        let (dark_alpha, light_alpha) = (alphas[1], alphas[0]);
        for back in [[0.0, 0.0, 0.0], [253.0, 240.0, 244.0], [180.0, 35.0, 24.0]] {
            let bar = mix([26.0, 14.0, 21.0], dark_alpha, back);
            assert!(contrast("#d6b6c4", &bar) >= 4.5, "dark muted text over {back:?}: {bar}");
        }
        for back in [[255.0, 255.0, 255.0], [180.0, 35.0, 24.0], [176.0, 95.0, 0.0]] {
            let bar = mix([255.0, 255.0, 255.0], light_alpha, back);
            assert!(contrast("#6a4555", &bar) >= 4.5, "light muted text over {back:?}: {bar}");
        }
    }

    /// UI-5: the level bar's empty track is 3:1 against every card it sits
    /// on, in both themes (WCAG 1.4.11).
    #[test]
    fn the_level_bars_track_is_seen_on_every_card() {
        let track = token("--d-track");
        for (card, back) in [
            ("off, dark", "#191718"),
            ("on, dark", "#fdf0f4"),
            ("warn, dark", "#ffe7c2"),
            ("fault, dark", "#ffd9d5"),
            ("on, light", "#ffffff"),
            ("warn, light", "#fff3df"),
            ("fault, light", "#ffe9e7"),
        ] {
            assert!(contrast(&track, back) >= 3.0, "{card}: {track} on {back} is {:.2}", contrast(&track, back));
        }
    }
}
