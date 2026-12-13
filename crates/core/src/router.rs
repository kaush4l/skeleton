//! The router's answers as the records the pages show. The router's server
//! (wickd, in `router/server`) answers in JSON; an object's file says which
//! route fills its place, and which part of the answer
//! (`- from: GET /api/live cards`). Here is only how one part becomes
//! records: no input or output, so the browser build and the tests run it
//! the same. What the machine knows that the answer does not (how far its
//! clock is from UTC) is given as a parameter.
//!
//! Each record's values are the object's (`ui/objects/<object>.md`). How a
//! thing stands is said by which value holds words (`good`, `attention`,
//! `quiet`, `trouble`), because a component picks an element's look by
//! the value it shows, never by a value's words.

use serde_json::Value;

use crate::{Record, plain};

/// Where a place is filled from: the route asked, and the part of its
/// answer the records are made from.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub route: String,
    /// A path into the answer, dots between: `shield.top`.
    pub part: String,
}

impl Source {
    /// A place's `from`, read: `GET /api/live cards`. Only GET is read.
    pub fn read(from: &str) -> Result<Source, String> {
        match from.split_whitespace().collect::<Vec<_>>()[..] {
            ["GET", route, part] if route.starts_with('/') => Ok(Source { route: route.to_string(), part: part.to_string() }),
            _ => Err(format!("{from}: a place is filled from `GET /some/route part`")),
        }
    }

    /// Its part of `answer`, or why it is not there.
    pub fn part_of<'a>(&self, answer: &'a Value) -> Result<&'a Value, String> {
        self.part
            .split('.')
            .try_fold(answer, |value, key| value.get(key).ok_or_else(|| format!("{}: the answer has no `{}`", self.route, self.part)))
    }
}

/// The records of `place`, from its part of the router's answer. A part
/// that is not the shape this place reads is an error that says so: the
/// app shows it, and keeps what it showed before. `offset` is how many
/// minutes the reader's clock is ahead of UTC: times are shown in theirs.
pub fn records(place: &str, part: &Value, offset: i32) -> Result<Vec<Record>, String> {
    match place {
        "verdict" => Ok(vec![verdict(part)]),
        "verdict-parts" => each(place, part, verdict_part),
        "readings" => Ok(vec![readings(part)]),
        "incidents" => each(place, part, |found| incident(found, offset)).map(|mut found| {
            found.truncate(INCIDENTS_SHOWN);
            found
        }),
        "tiles" => each(place, part, tile),
        "devices" => each(place, part, device),
        "blocklist" => each(place, part, turned_away),
        "mode" => Ok(vec![mode(part)]),
        "plans" => each(place, part, plan),
        "jobs" => each(place, part, job),
        other => Err(format!("{other}: no record is made from the router for this place")),
    }
}

/// The problems the Dashboard shows, newest first, as the router's own
/// did (router/server/src/verdict.rs); the rest are on its Status page.
const INCIDENTS_SHOWN: usize = 5;

/// One record per item of a list.
fn each(place: &str, part: &Value, one: impl Fn(&Value) -> Record) -> Result<Vec<Record>, String> {
    let items = part.as_array().ok_or_else(|| format!("{place}: the router's answer is not a list"))?;
    Ok(items.iter().map(one).collect())
}

/// A record from its id and its values; a value with no words is left out.
fn record(id: &str, values: &[(&str, String)]) -> Record {
    let values =
        values.iter().filter(|(_, words)| !words.trim().is_empty()).map(|(name, words)| (name.to_string(), words.clone())).collect();
    Record { id: id.to_string(), values }
}

/// The words at `key`, or none. The router draws speeds with arrows
/// ("↓ 2 Mbit/s"), which the app's font has no letters for: they are
/// spelled out.
fn words(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(words)) => spelled(words),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// `words` with the arrows written as words: "↓ 2 Mbit/s" is "down 2 Mbit/s".
fn spelled(words: &str) -> String {
    words.replace('↓', "down").replace('↑', "up")
}

/// One item of a list value: a comma would split it in two, so it becomes
/// a semicolon ("strong, -46 dBm" is one item).
fn item(words: &str) -> String {
    words.replace(',', ";")
}

/// How a thing stands, from the router's light, as the old Dashboard said
/// it in words beside its colour: the value that holds words names the
/// colour (a component picks the look by it), the words are the state.
fn standing(lit: &str) -> (&'static str, &'static str) {
    match lit {
        "on" => ("good", "OK"),
        "warn" => ("attention", "Needs a look"),
        "fault" => ("trouble", "Problem"),
        _ => ("quiet", "Off or not known"),
    }
}

/// `GET /api/live verdict`: the one line, lit as a whole. The value of its
/// colour holds the line, so the banner of that colour shows it.
fn verdict(part: &Value) -> Record {
    let (stands, _) = standing(&words(part, "lit"));
    record("verdict", &[("line", words(part, "line")), (stands, words(part, "line"))])
}

/// `GET /api/live verdict.parts`: one part of the line (the internet, the
/// ad block, who is online, the problems), lit on its own, and the page of
/// this app it leads to.
fn verdict_part(part: &Value) -> Record {
    let said = words(part, "words");
    let (stands, _) = standing(&words(part, "lit"));
    record(&plain(&said), &[("words", said.clone()), (stands, said.clone()), ("page", page_of(&words(part, "href")).to_string())])
}

/// The page of this app for a link of the router's own pages, as its
/// Dashboard's chips led: the blocklist and the devices to Household; the
/// monitor, and anything else, to Status, where every problem is.
fn page_of(href: &str) -> &'static str {
    match href {
        "/c/blocklist" => "household",
        address if address.starts_with("/control") => "household",
        _ => "status",
    }
}

/// `GET /api/live asks`: how many readings the router made for this
/// update, as the old Dashboard's footer said it.
fn readings(part: &Value) -> Record {
    let count = part.as_u64().unwrap_or_default();
    let unit = if count == 1 { "reading" } else { "readings" };
    record("readings", &[("line", format!("{count} {unit} from the router this update"))])
}

/// `GET /api/live incidents`: one problem the monitor saw, going on or
/// over, with what and when, in the reader's time (`offset` minutes from
/// UTC), as the old Dashboard's script showed it.
fn incident(found: &Value, offset: i32) -> Record {
    let started = found.get("started").and_then(Value::as_u64).unwrap_or_default();
    let ended = found.get("ended").and_then(Value::as_u64);
    let when = match ended {
        Some(end) => format!("from {} to {}", clock(started, offset), clock(end, offset)),
        None => format!("since {}", clock(started, offset)),
    };
    let line = format!("{} of {} {when}: {}", words(found, "kind"), words(found, "what"), words(found, "says"));
    let (stands, state) = if ended.is_some() { ("attention", "Over") } else { ("trouble", "Going on") };
    record(&format!("{}-{started}", plain(&words(found, "kind"))), &[("line", line), (stands, state.to_string())])
}

/// The time of day of `seconds` since 1970, `offset` minutes from UTC:
/// "23:05". `rem_euclid` keeps it within the day when the offset takes it
/// before midnight.
fn clock(seconds: u64, offset: i32) -> String {
    let of_day = (seconds as i64 + i64::from(offset) * 60).rem_euclid(86_400);
    format!("{:02}:{:02}", of_day / 3600, of_day % 3600 / 60)
}

/// The router's time of day ("10:41:03 UTC") in the reader's time,
/// `offset` minutes from UTC ("11:41:03"). Words that are not such a time
/// are shown as they came.
pub fn local_time(utc: &str, offset: i32) -> String {
    let Some(clock) = utc.strip_suffix(" UTC") else { return utc.to_string() };
    let parts: Vec<i64> = clock.split(':').filter_map(|part| part.parse().ok()).collect();
    let [hours, minutes, seconds] = parts[..] else { return utc.to_string() };
    let of_day = (hours * 3600 + minutes * 60 + seconds + i64::from(offset) * 60).rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", of_day / 3600, of_day % 3600 / 60, of_day % 60)
}

/// How the Dashboard shows one tile the router names, as the router's own
/// Dashboard did (router/server/src/live.rs, `Tile`): its title (the plain
/// words, the expert term beside them), its group, its icon (a name of the
/// `icon` element), and the page of this app it opens with the button's
/// words, when this app has one.
struct Shown {
    title: &'static str,
    group: &'static str,
    icon: &'static str,
    opens: Option<(&'static str, &'static str)>,
}

fn shown(id: &str) -> Shown {
    let one = |title, group, icon, opens| Shown { title, group, icon, opens };
    match id {
        "way_in" => one("Way in (uplink)", "internet", "globe", Some(("control", "Internet controls"))),
        "speed" => one("Speed now", "internet", "arrow-down-up", Some(("status", "Status"))),
        "ping" => one("Answer time (ping)", "internet", "activity", Some(("status", "Status"))),
        "signal" => one("Router's own signal", "internet", "chart-no-axes-column-increasing", Some(("status", "Status"))),
        "devices" => one("Devices online", "home", "monitor-smartphone", Some(("household", "Devices"))),
        "wifi" => one("On Wi-Fi", "home", "wifi", Some(("control", "Wi-Fi controls"))),
        "wired" => one("On a cable", "home", "plug", Some(("control", "Wired port controls"))),
        "ad_block" => one("Ad block", "privacy", "shield", Some(("household", "Ad block lists"))),
        "blocked_today" => one("Blocked today", "privacy", "ban", Some(("household", "Ad block counting"))),
        "top_blocked" => one("Top blocked", "privacy", "list-ordered", Some(("household", "Names blocked most"))),
        "health" => one("Health checks", "router", "heart-pulse", Some(("status", "Status"))),
        "waiting" => one("Waiting for you", "router", "bell", Some(("plans", "What waits for you"))),
        "load" => one("Router's work (load)", "router", "gauge", Some(("status", "Status"))),
        "temperature" => one("Temperature", "router", "thermometer", Some(("status", "Status"))),
        "mode" => one("Mode", "router", "eye", Some(("control", "Mode: look-only or apply"))),
        // A tile this app does not know yet still shows, in the router's
        // group, with the question-mark icon: a gap seen, not hidden.
        _ => one("", "router", "", None),
    }
}

/// `GET /api/live cards`: one card of the Dashboard. Its bar: the router's
/// level (0 to 10) as a percent; with none, full when it is lit, none when
/// it is off, as the old Dashboard drew it.
fn tile(card: &Value) -> Record {
    let id = words(card, "tile");
    let kind = shown(&id);
    let lit = words(card, "lit");
    let (stands, said) = standing(&lit);
    let pair =
        |pair: &Value| item(&spelled(&format!("{}: {}", pair[0].as_str().unwrap_or_default(), pair[1].as_str().unwrap_or_default())));
    let details: Vec<String> = card.get("more").and_then(Value::as_array).map(|more| more.iter().map(pair).collect()).unwrap_or_default();
    let level = match card.get("level").and_then(Value::as_u64) {
        Some(level) => (level.min(10) * 10).to_string(),
        None if lit != "off" => "100".to_string(),
        None => String::new(),
    };
    let title = if kind.title.is_empty() { tile_name(&id) } else { kind.title.to_string() };
    let (page, opens) = kind.opens.map_or((String::new(), String::new()), |(page, words)| (page.to_string(), words.to_string()));
    record(
        &plain(&id),
        &[
            ("name", title.clone()),
            ("line", words(card, "line")),
            ("state", said.to_string()),
            // The value of its colour holds its name: the card of that
            // colour shows, titled by it.
            (stands, title),
            ("group", kind.group.to_string()),
            ("icon", kind.icon.to_string()),
            ("level", level),
            ("details", details.join(", ")),
            ("page", page),
            ("opens", opens),
        ],
    )
}

/// A tile's name from its id, for one this app does not know: `new_thing`
/// is "New thing".
fn tile_name(id: &str) -> String {
    let spaced = id.replace('_', " ");
    let mut letters = spaced.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// `GET /api/live devices`: one device, named by its name (or address).
fn device(row: &Value) -> Record {
    let name = words(row, "name");
    let address = words(row, "address");
    let joined = if row.get("cable").and_then(Value::as_bool) == Some(true) { "cable" } else { "Wi-Fi" };
    let usage = match (words(row, "got"), words(row, "sent")) {
        (got, sent) if got.is_empty() && sent.is_empty() => String::new(),
        (got, sent) => format!("{} in · {} out", or_none(&got), or_none(&sent)),
    };
    let id = plain(if name.is_empty() { &address } else { &name });
    record(
        &id,
        &[("name", name), ("address", address), ("joined", joined.to_string()), ("signal", item(&words(row, "signal"))), ("usage", usage)],
    )
}

/// Words, or a dash when there are none.
fn or_none(words: &str) -> &str {
    if words.is_empty() { "–" } else { words }
}

/// `GET /api/live shield.top`: `["ads.example.net", "212"]`.
fn turned_away(pair: &Value) -> Record {
    let name = pair[0].as_str().unwrap_or_default().to_string();
    record(&plain(&name), &[("name", name.clone()), ("times", pair[1].as_str().unwrap_or_default().to_string())])
}

/// `GET /api/live mode`: "observe" or "apply".
fn mode(part: &Value) -> Record {
    let name = part.as_str().unwrap_or_default().to_string();
    let line = match name.as_str() {
        "observe" => "Look-only: plans are made, not run",
        "apply" => "Changes you apply run on the router",
        _ => "The router did not say",
    };
    record("mode", &[("name", name.clone()), ("line", line.to_string())])
}

/// `GET /api/plans plans`: a change waiting for the owner, or one applied
/// and waiting to be kept. Only the stage's buttons get words.
fn plan(plan: &Value) -> Record {
    let id = words(plan, "id");
    let applied = plan.get("applied").and_then(Value::as_bool) == Some(true);
    let high = plan.get("high").and_then(Value::as_bool) == Some(true);
    let (stage, apply, keep, undo) = match applied {
        true => (format!("Applied: undone by itself in {} s unless you keep it", words(plan, "seconds_left")), "", "Keep it", "Undo it"),
        false => ("Waiting for you".to_string(), "Apply", "", ""),
    };
    let high = if high && !applied { "High impact: the router asks for your password on its own page first" } else { "" };
    record(
        &id,
        &[
            ("title", words(plan, "title")),
            ("says", words(plan, "says")),
            ("stage", stage),
            ("high", high.to_string()),
            ("apply", apply.to_string()),
            ("keep", keep.to_string()),
            ("undo", undo.to_string()),
        ],
    )
}

/// `GET /api/jobs jobs`: one job, the way in use, and every way it has.
fn job(job: &Value) -> Record {
    let ways = job.get("ways").and_then(Value::as_array).cloned().unwrap_or_default();
    let active =
        ways.iter().find(|way| way.get("active").and_then(Value::as_bool) == Some(true)).map(|way| words(way, "title")).unwrap_or_default();
    let all: Vec<String> = ways.iter().map(|way| item(&words(way, "title"))).collect();
    record(
        &words(job, "id"),
        &[("title", words(job, "title")), ("summary", words(job, "summary")), ("way", active), ("ways", all.join(", "))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn values(record: &Record) -> Vec<(&str, &str)> {
        record.values.iter().map(|(name, words)| (name.as_str(), words.as_str())).collect()
    }

    #[test]
    fn a_from_names_a_route_and_a_part() {
        let source = Source::read("GET /api/live shield.top").unwrap();
        assert_eq!(source, Source { route: "/api/live".to_string(), part: "shield.top".to_string() });
        let answer = json!({ "shield": { "top": [["a.example", "3"]] } });
        assert_eq!(source.part_of(&answer).unwrap(), &json!([["a.example", "3"]]));
        assert!(source.part_of(&json!({})).unwrap_err().contains("no `shield.top`"));
        assert!(Source::read("POST /api/live x").is_err());
    }

    #[test]
    fn a_tile_says_how_it_stands_by_which_value_has_words() {
        let card =
            json!({ "tile": "way_in", "lit": "on", "line": "Up", "more": [["The uplink says", "fine, really"], ["Through", "eth0"]] });
        let others = [
            card,
            json!({ "tile": "speed", "lit": "off", "line": "Not yet" }),
            json!({ "tile": "load", "lit": "fault", "line": "Busy", "level": 9 }),
        ];
        let tiles = records("tiles", &json!(others), 0).unwrap();
        assert_eq!(tiles[0].id, "way-in");
        assert_eq!(
            values(&tiles[0]),
            [
                ("name", "Way in (uplink)"),
                ("line", "Up"),
                ("state", "OK"),
                ("good", "Way in (uplink)"),
                ("group", "internet"),
                ("icon", "globe"),
                ("level", "100"),
                ("details", "The uplink says: fine; really, Through: eth0"),
                ("page", "control"),
                ("opens", "Internet controls"),
            ]
        );
        assert_eq!(
            values(&tiles[1]),
            [
                ("name", "Speed now"),
                ("line", "Not yet"),
                ("state", "Off or not known"),
                ("quiet", "Speed now"),
                ("group", "internet"),
                ("icon", "arrow-down-up"),
                ("page", "status"),
                ("opens", "Status")
            ]
        );
        assert!(
            tiles[2].holds("state", "Problem") && tiles[2].some("trouble").is_some() && tiles[2].holds("level", "90"),
            "a fault is a problem, not quiet"
        );
    }

    #[test]
    fn the_verdict_its_parts_and_the_incidents_each_say_how_they_stand() {
        let part = json!({ "lit": "warn", "line": "Internet OK · Ad block off", "parts": [{ "lit": "on", "words": "Internet OK" }, { "lit": "warn", "words": "Ad block off" }] });
        let verdict = records("verdict", &part, 0).unwrap();
        assert_eq!(values(&verdict[0]), [("line", "Internet OK · Ad block off"), ("attention", "Internet OK · Ad block off")]);
        let parts = records("verdict-parts", &part["parts"], 0).unwrap();
        assert_eq!(values(&parts[1]), [("words", "Ad block off"), ("attention", "Ad block off"), ("page", "status")]);
        let led = json!([{ "lit": "on", "words": "Ads blocked", "href": "/c/blocklist" }, { "lit": "on", "words": "2 online", "href": "/control#section-devices" }]);
        let led = records("verdict-parts", &led, 0).unwrap();
        assert!(led[0].holds("page", "household") && led[1].holds("page", "household"), "the chips lead where the router's did");
        let incidents = json!([
            { "kind": "outage", "what": "uplink", "started": 3600 * 22 + 300, "ended": null, "says": "no answer" },
            { "kind": "slowdown", "what": "uplink", "started": 60, "ended": 120, "says": "slow" }
        ]);
        let incidents = records("incidents", &incidents, 60).unwrap();
        assert_eq!(values(&incidents[0]), [("line", "outage of uplink since 23:05: no answer"), ("trouble", "Going on")]);
        assert_eq!(values(&incidents[1]), [("line", "slowdown of uplink from 01:01 to 01:02: slow"), ("attention", "Over")]);
        // West of UTC, an early time falls on the day before.
        let early = records("incidents", &json!([{ "kind": "outage", "what": "uplink", "started": 60, "ended": null, "says": "x" }]), -120)
            .unwrap();
        assert!(early[0].holds("line", "outage of uplink since 22:01: x"));
        assert!(records("readings", &json!(7), 0).unwrap()[0].holds("line", "7 readings from the router this update"));
    }

    #[test]
    fn the_routers_time_is_shown_in_the_readers() {
        assert_eq!(local_time("10:41:03 UTC", 60), "11:41:03");
        assert_eq!(local_time("00:10:00 UTC", -30), "23:40:00");
        assert_eq!(local_time("soon", 60), "soon");
    }

    #[test]
    fn the_routers_arrows_are_spelled_out() {
        let tiles = records("tiles", &json!([{ "tile": "speed", "lit": "on", "line": "↓ 2 Mbit/s · ↑ 1 Mbit/s" }]), 0).unwrap();
        assert!(tiles[0].holds("line", "down 2 Mbit/s · up 1 Mbit/s"));
    }

    #[test]
    fn a_device_says_how_it_is_joined_and_what_it_moved() {
        let row = json!({ "name": "pixel-9", "address": "10.77.0.203", "got": "106.8 MB", "sent": null, "signal": "strong, -46 dBm", "cable": false });
        let device = &records("devices", &json!([row]), 0).unwrap()[0];
        assert_eq!(device.id, "pixel-9");
        assert_eq!(
            values(device),
            [
                ("name", "pixel-9"),
                ("address", "10.77.0.203"),
                ("joined", "Wi-Fi"),
                ("signal", "strong; -46 dBm"),
                ("usage", "106.8 MB in · – out")
            ]
        );
    }

    #[test]
    fn a_plan_gives_words_only_to_its_stages_buttons() {
        let waiting = json!({ "id": "p1", "title": "Ad block", "says": "Turn it on", "high": true, "applied": false });
        let applied = json!({ "id": "p2", "title": "Wi-Fi", "says": "New name", "applied": true, "seconds_left": 90 });
        let plans = records("plans", &json!([waiting, applied]), 0).unwrap();
        let has = |record: &Record, name: &str| record.values.iter().any(|(key, _)| key == name);
        assert!(has(&plans[0], "apply") && !has(&plans[0], "keep") && has(&plans[0], "high"));
        assert!(has(&plans[1], "keep") && !has(&plans[1], "apply") && !has(&plans[1], "high"));
        assert!(plans[1].values.iter().any(|(key, words)| key == "stage" && words.contains("90 s")));
    }

    #[test]
    fn the_mode_jobs_and_the_blocklist_read_their_parts() {
        assert_eq!(values(&records("mode", &json!("observe"), 0).unwrap()[0])[0], ("name", "observe"));
        let job = json!({ "id": "uplink", "title": "Uplink", "summary": "The way out.", "ways": [{ "title": "Cable", "active": false }, { "title": "Wi-Fi", "active": true }] });
        assert_eq!(values(&records("jobs", &json!([job]), 0).unwrap()[0])[2..], [("way", "Wi-Fi"), ("ways", "Cable, Wi-Fi")]);
        assert_eq!(
            values(&records("blocklist", &json!([["ads.example.net", "212"]]), 0).unwrap()[0]),
            [("name", "ads.example.net"), ("times", "212")]
        );
        assert!(records("tiles", &json!({}), 0).unwrap_err().contains("not a list"));
        assert!(records("nowhere", &json!([]), 0).is_err());
    }
}
