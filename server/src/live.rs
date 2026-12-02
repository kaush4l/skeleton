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
        .route("/live.js", web::get().to(script));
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
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct House {
    /// Devices here now.
    pub count: usize,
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
        }
    };
    let latency_ms = lock(&wick.health).answer_times().into_iter().find_map(|(_, times)| times.detail.latest().and_then(|s| s.value));
    let said = Arc::clone(&sources.said);
    let mut live = read(Sources { latency_ms, ..sources }, wick.machine.as_ref(), &mut memory);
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
    let internet = internet(number(INTERNET), uplink, memory.link_rate, sources.latency_ms);

    // The devices, busiest first.
    let mut rows = sources.devices_page.as_ref().map(device_rows).unwrap_or_default();
    rows.sort_by(|a, b| {
        let busy = |r: &Row| scaled(r.down.as_deref(), "bit/s").saturating_add(scaled(r.up.as_deref(), "bit/s"));
        let used = |r: &Row| scaled(r.got.as_deref(), "B").saturating_add(scaled(r.sent.as_deref(), "B"));
        busy(b).cmp(&busy(a)).then(used(b).cmp(&used(a))).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let known = |id: &str| number(id).filter(|r| !matches!(r, Reading::Unknown(_))).map(Reading::text);
    let counted_any = rows.iter().any(|r| r.got.is_some());
    let house = House {
        count: rows.len(),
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
    };

    let shield = Shield {
        blocked: known("names_blocked"),
        turned_away: known(TURNED_AWAY),
        checks_up: known("checks_up"),
        checks_down: known("checks_down"),
        top: sources.blocked_page.as_ref().map(top_names).unwrap_or_default(),
    };
    let waiting = Waiting { count: sources.waiting.len(), line: waiting_words(&sources.waiting) };
    Live {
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
    }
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
                name: given.unwrap_or_else(|| format!("Unnamed ({})", short_mac(&cell(row, mac).unwrap_or_default()))),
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

/// The last two bytes of a hardware address, enough to tell two unnamed
/// devices apart: "00:0d".
fn short_mac(mac: &str) -> String {
    let mac = mac.split(", ").next().unwrap_or_default();
    mac.rsplitn(3, ':').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(":")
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

/// A value, or a dash for "not known".
fn or_dash(value: Option<&String>) -> String {
    value.map_or_else(|| "–".to_string(), |v| escape(v))
}

/// The whole page, drawn from one tick. Every place the script writes
/// into carries `data-live="<part>.<name>"`; the rows are rebuilt from the
/// list. Without the script it is a snapshot and says so.
pub fn page(live: &Live, theme: Option<&str>, role: Option<crate::roles::Role>) -> String {
    let script = format!("<script src=\"{}\" defer></script>", crate::assets::asset_url("/live.js"));
    let mut out = crate::html::bare_page_start("Dashboard", theme, &script, role);
    // `path` names a field of the JSON (`internet.uplink`), where the script writes.
    let cell = |path: &str, value: Option<&String>| format!("<dd data-live=\"{path}\">{}</dd>", or_dash(value));
    let _ = write!(
        out,
        "<div class=\"frame simple\"><main id=\"main\" class=\"live\" data-every=\"{}\"><h1>Dashboard</h1><p class=\"live-note\" id=\"live-note\" role=\"status\">A snapshot read at <span data-live=\"at\">{}</span>. Reload the page to read again.</p>",
        live.every,
        escape(&live.at)
    );

    // The internet.
    let i = &live.internet;
    let state_class = match i.good {
        Some(true) => "good",
        Some(false) => "bad",
        None => "unknown",
    };
    let _ = write!(
        out,
        "<section class=\"card live-part\" aria-labelledby=\"live-internet\"><h2 id=\"live-internet\">Internet</h2><p class=\"live-state {state_class}\" data-live=\"internet.state\" data-good=\"internet.good\">{}</p><p class=\"live-says\" data-live=\"internet.says\">{}</p><dl class=\"live-pairs\"><div><dt>Down now</dt>{}</div><div><dt>Up now</dt>{}</div><div><dt>Latency</dt>{}</div><div><dt>Uplink</dt>{}</div></dl><p class=\"muted\"><a href=\"/control#section-internet\">Internet controls</a></p></section>",
        escape(&i.state),
        or_dash(i.says.as_ref()),
        cell("internet.down", i.down.as_ref()),
        cell("internet.up", i.up.as_ref()),
        cell("internet.latency", i.latency.as_ref()),
        cell("internet.uplink", i.uplink.as_ref()),
    );

    // The devices, the house first.
    let h = &live.house;
    let _ = write!(
        out,
        "<section class=\"card live-part\" aria-labelledby=\"live-devices\"><h2 id=\"live-devices\">Devices now <span class=\"live-count\" data-live=\"house.count\">{}</span></h2><dl class=\"live-pairs live-house\" aria-label=\"The whole house\"><div><dt>House down</dt>{}</div><div><dt>House up</dt>{}</div><div><dt>Got</dt>{}</div><div><dt>Sent</dt>{}</div></dl><ol class=\"live-rows\" id=\"live-rows\">",
        h.count,
        cell("house.down", h.down.as_ref()),
        cell("house.up", h.up.as_ref()),
        cell("house.got", h.got.as_ref()),
        cell("house.sent", h.sent.as_ref()),
    );
    for row in &live.devices {
        draw_row(row, &mut out);
    }
    out.push_str("</ol>");
    if live.devices.is_empty() {
        out.push_str("<p class=\"live-empty\" id=\"live-empty\">No device is at home now.</p>");
    }
    let more = if live.more > 0 { format!("{} more, quieter, on the Devices page.", live.more) } else { String::new() };
    let _ = write!(out, "<p class=\"muted\"><span data-live=\"more\">{more}</span> <a href=\"/control#section-devices\">Devices controls</a> · <a href=\"/graphs\">Live speed of each connection</a></p></section>");

    // The router itself.
    let r = &live.router;
    let _ = write!(
        out,
        "<section class=\"card live-part\" aria-labelledby=\"live-router\"><h2 id=\"live-router\">Router</h2><dl class=\"live-pairs\"><div><dt>Busy (1 min load)</dt>{}</div><div><dt>Memory in use</dt>{}</div><div><dt>Temperature</dt>{}</div><div><dt>Switched on for</dt>{}</div><div><dt>wickd uses</dt>{}</div><div><dt>Mode</dt><dd data-live=\"mode\">{}</dd></div></dl><p class=\"muted\"><a href=\"/control#section-router\">System controls</a></p></section>",
        cell("router.busy", r.busy.as_ref()),
        cell("router.memory", r.memory.as_ref()),
        cell("router.temperature", r.temperature.as_ref()),
        cell("router.up", r.up.as_ref()),
        cell("router.wickd", r.wickd.as_ref()),
        escape(&live.mode),
    );

    // Blocked and health.
    let b = &live.shield;
    let _ = write!(
        out,
        "<section class=\"card live-part\" aria-labelledby=\"live-shield\"><h2 id=\"live-shield\">Ads blocked and health</h2><dl class=\"live-pairs\"><div><dt>Ads blocked today</dt>{}</div><div><dt>Names on the lists</dt>{}</div><div><dt>Health checks up</dt>{}</div><div><dt>Health checks down</dt>{}</div></dl><ol class=\"live-top\" id=\"live-top\" aria-label=\"Blocked most today\">",
        cell("shield.turned_away", b.turned_away.as_ref()),
        cell("shield.blocked", b.blocked.as_ref()),
        cell("shield.checks_up", b.checks_up.as_ref()),
        cell("shield.checks_down", b.checks_down.as_ref()),
    );
    for (name, times) in &b.top {
        let _ =
            write!(out, "<li><span class=\"live-name\">{}</span> <span class=\"live-meta\">{}</span></li>", escape(name), escape(times));
    }
    out.push_str("</ol><p class=\"muted\"><a href=\"/control#section-privacy\">Ad block controls</a> · <a href=\"/c/health-checks\">Health checks</a></p></section>");

    // What waits for the owner: one line, linked.
    let waiting = &live.waiting.line;
    let flag = if live.waiting.count > 0 { " waits" } else { "" };
    let _ = write!(out, "<p class=\"live-waiting{flag}\"><a href=\"/\" data-live=\"waiting.line\">{}</a></p>", escape(waiting));
    let _ = write!(
        out,
        "<p class=\"muted live-cost\"><span data-live=\"asks\">{}</span> questions asked · <a href=\"{}\">Learn more</a></p></main></div></body></html>",
        live.asks,
        crate::roles::LEARN_DASHBOARD
    );
    out
}

/// A row's speed when no station list counts the device.
const CABLE_WORDS: &str = "on a cable: its speed is on Usage";

/// A row's speed before two updates were read.
const NEXT_WORDS: &str = "speed from the next update";

/// One device's row: its name big, its speed now, then the rest small.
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
        let house = html.find("House down").unwrap_or(usize::MAX);
        let name = html.find("<span class=\"live-name\">pixel-9</span>").unwrap_or(0);
        assert!(house < name, "the house on top, then the rows: {html}");
        assert!(html.contains("↓ 800.0 kbit/s ↑ 80.0 kbit/s"), "{html}");
        assert!(html.contains("48.3 °C") && html.contains("23 ms") && html.contains(">Up<"), "{html}");
        assert!(html.contains("1 thing waits for you: Wi-Fi asks to change its channel."), "{html}");
        assert!(!html.contains("style=\"") && !html.contains("<script>"), "the content security policy allows neither");
        assert!(html.contains("A snapshot read at"), "without the script it says it is a snapshot");
        assert!(
            html.contains("<span class=\"live-name\">ads.example</span> <span class=\"live-meta\">41</span>"),
            "the top blocked names: {html}"
        );
        assert!(html.contains("data-live=\"mode\">observe<"), "the mode: {html}");
        for area in ["internet", "devices", "privacy", "router"] {
            assert!(html.contains(&format!("href=\"/control#section-{area}\"")), "each tile links to its control: {area}");
        }
        assert!(html.contains("Learn more") && !html.contains("One way in"), "explanations live in Learn");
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
    fn an_unnamed_device_is_told_apart_by_the_end_of_its_address() {
        assert_eq!(short_mac("02:00:00:00:00:0d"), "00:0d");
        assert_eq!(short_mac("02:00:00:00:00:0d, private"), "00:0d");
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
            assert!(page.contains("pixel-9") && page.contains("/live.js"), "{page}");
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
        assert!(json.len() < 2_048, "{json}");
    }
}
