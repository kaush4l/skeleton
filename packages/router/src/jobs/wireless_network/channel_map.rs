//! The channel map: the Wi-Fi networks around, drawn as a picture.
//!
//! In plain words: the frequencies of the band in use run from left to
//! right, with each channel's number underneath. Every network the last
//! survey heard is a bar over the frequencies it sends on, as tall as it is
//! loud. This network's own block is marked, and so is the block the
//! channel planner would pick. Under the line, a thin strip shows how busy
//! each channel was. A table holds the same facts, for anyone who cannot
//! see the picture or prefers numbers; the page works without JavaScript.
//!
//! This file draws; it reads nothing. The job's page shows the table. The
//! picture waits for a way to reach a page: a page is a tree of nodes with
//! no picture among them, and the server may not reach into a job's module
//! to draw one (round-3 CD3-11). [`from_look`] is what such a page would
//! call: from the job's settings file and its latest look, the picture, the
//! table and the summary (docs/judging/swarm-wifi.md, "Needs from others").
//!
//! Expert terms: a spectrum occupancy chart (a Wi-Fi analyser's channel
//! graph: RSSI against frequency, each BSS as a trapezoid over its
//! bandwidth); SVG 1.1 with `role="img"`, `<title>` and `<desc>` (WAI-ARIA
//! Graphics); presentation attributes only, never a `style` attribute, so
//! the page's content security policy holds; colours from the text colour
//! (`currentColor`) and the live graphs' theme classes (`received`, `sent`),
//! so the light and dark themes both draw it. Every heard name is escaped:
//! it comes from the air, and anyone nearby chooses it.

use std::fmt::Write as _;

use wick_core::{Action, Answers, ColumnName, Node};

use super::channel_plan::{self, Advice, Block};
use super::{see_air, Band, Seen, Settings, CHANNELS_2_4, CHANNELS_5};
use crate::programs::iw::{self, channel_frequency, CHANNEL_MHZ};

/// The picture's size, in SVG units.
const WIDTH: u32 = 720;
const HEIGHT: u32 = 300;
/// Room for the dBm labels on the left, and around the plot.
const LEFT: u32 = 56;
const RIGHT: u32 = 12;
const TOP: u32 = 24;
/// The plot's floor, above the channel numbers and the busy strip.
const FLOOR: u32 = 220;
/// The busy strip's top and its tallest bar.
const STRIP_TOP: u32 = 246;
const STRIP_MOST: u32 = 24;
/// The loudest and faintest signal the picture shows, in dBm.
const LOUDEST_DBM: i32 = -30;
const FAINTEST_DBM: i32 = -100;
/// The dBm lines drawn across the plot.
const DBM_LINES: [i32; 4] = [-40, -60, -80, -100];
/// How many characters of a heard name the picture writes (the table has
/// it whole).
const NAME_DRAWN: usize = 16;
/// How many MHz a bar takes to rise at each edge.
const EDGE_MHZ: u32 = 2;
/// The size of every word in the picture: never under 12 px (UX-42).
const TYPE_PX: u32 = 12;
/// About how wide one letter is drawn at that size, to keep names and
/// channel numbers apart (K-54, UX-42).
const LETTER_PX: u32 = 7;
/// One line of a name: a name that would meet another moves down by this.
const LINE_PX: u32 = 14;

/// One network heard, as the map and its table show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    pub name: String,
    /// Its main channel's frequency, and the block it sends on.
    pub primary_mhz: u32,
    pub low_mhz: u32,
    pub high_mhz: u32,
    pub signal_dbm: Option<i32>,
    pub heard_ms_ago: Option<u64>,
}

impl Bar {
    pub fn width_mhz(&self) -> u32 {
        self.high_mhz - self.low_mhz
    }
}

/// One channel on the map: its number, centre and how busy it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    pub channel: u32,
    pub centre_mhz: u32,
    pub busy_per_mille: Option<u16>,
}

/// Everything the map draws, for one band.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Map {
    pub band: Band,
    /// The frequencies the picture spans.
    pub low_mhz: u32,
    pub high_mhz: u32,
    pub ticks: Vec<Tick>,
    /// The networks heard on this band, loudest first.
    pub bars: Vec<Bar>,
    /// This network's block, from its settings.
    pub ours: Block,
    /// The block the planner recommends moving to, if any.
    pub best: Option<Block>,
}

impl Map {
    /// The map of the band in use, from what the job's way saw.
    pub fn of(s: &Settings, seen: &Seen) -> Map {
        let channels: Vec<u32> = match s.band {
            Band::TwoPointFour => CHANNELS_2_4.collect(),
            Band::Five => CHANNELS_5.to_vec(),
        };
        let any = if s.band == Band::Five { 5180 } else { 2412 };
        let loads = seen.channel_load.as_deref().unwrap_or_default();
        let ticks: Vec<Tick> = channels
            .iter()
            .filter_map(|&channel| {
                let centre_mhz = channel_frequency(channel, any)?;
                let busy_per_mille = loads.iter().find(|l| l.frequency_mhz == centre_mhz).and_then(|l| l.busy_per_mille());
                Some(Tick { channel, centre_mhz, busy_per_mille })
            })
            .collect();
        let low_mhz = ticks.first().map_or(any, |t| t.centre_mhz) - CHANNEL_MHZ / 2;
        let high_mhz = ticks.last().map_or(any, |t| t.centre_mhz) + CHANNEL_MHZ / 2;
        let mut bars: Vec<Bar> = seen
            .survey
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter_map(|n| {
                let (low, high) = n.span_mhz()?;
                let primary_mhz = n.frequency_mhz?;
                (low_mhz..high_mhz).contains(&primary_mhz).then(|| Bar {
                    name: n.ssid.clone().unwrap_or_else(|| "(hidden)".into()),
                    primary_mhz,
                    low_mhz: low.max(low_mhz),
                    high_mhz: high.min(high_mhz),
                    signal_dbm: n.signal_dbm,
                    heard_ms_ago: n.heard_ms_ago,
                })
            })
            .collect();
        bars.sort_by_key(|b| std::cmp::Reverse(b.signal_dbm.unwrap_or(FAINTEST_DBM)));
        let best = channel_plan::rank_seen(s, seen).and_then(|r| match r.advice() {
            Advice::Move { to, .. } if to.block.band == s.band => Some(to.block),
            _ => None,
        });
        Map { band: s.band, low_mhz, high_mhz, ticks, bars, ours: Block { band: s.band, channel: s.channel, width: s.width }, best }
    }

    /// The map in a few sentences: the picture's description, and the
    /// first words of the page around it.
    pub fn says(&self) -> String {
        let band = match self.band {
            Band::TwoPointFour => "2.4 GHz",
            Band::Five => "5 GHz",
        };
        let heard = match self.bars.len() {
            0 => "No networks heard on this band (no survey the router still knows of).".to_string(),
            1 => "1 network heard.".to_string(),
            n => format!("{n} networks heard."),
        };
        let ours = match self.ours.span_mhz() {
            Some((low, high)) => format!(" This network: {}, {low} to {high} MHz.", self.ours.said()),
            None => format!(" This network: {}.", self.ours.said()),
        };
        let loudest = self
            .bars
            .first()
            .map_or(String::new(), |b| format!(" Loudest: {} at {} on {}.", b.name, channel_plan::dbm(b.signal_dbm), self.channels_of(b)));
        let best = self.best.map_or(String::new(), |b| format!(" The channel planner would move to {}.", b.said()));
        format!("The {band} band. {heard}{ours}{loudest}{best}")
    }

    /// "36 to 40", or "149": the channels a bar covers.
    pub fn channels_of(&self, bar: &Bar) -> String {
        let inside: Vec<u32> =
            self.ticks.iter().filter(|t| t.centre_mhz > bar.low_mhz && t.centre_mhz < bar.high_mhz).map(|t| t.channel).collect();
        match (inside.first(), inside.last()) {
            (Some(first), Some(last)) if first != last => format!("{first} to {last}"),
            (Some(only), _) => only.to_string(),
            _ => format!("{} MHz", bar.primary_mhz),
        }
    }

    /// Where a frequency is across the picture.
    fn x(&self, mhz: u32) -> u32 {
        let span = (self.high_mhz - self.low_mhz).max(1);
        LEFT + (mhz.clamp(self.low_mhz, self.high_mhz) - self.low_mhz) * (WIDTH - LEFT - RIGHT) / span
    }
}

/// Where a signal is up the picture: louder is higher.
fn y(dbm: i32) -> u32 {
    let clamped = dbm.clamp(FAINTEST_DBM, LOUDEST_DBM);
    let up = (clamped - FAINTEST_DBM).unsigned_abs() * (FLOOR - TOP) / (LOUDEST_DBM - FAINTEST_DBM).unsigned_abs();
    FLOOR - up
}

/// Text safe inside SVG (XML): the five characters that mean markup are
/// written as entities.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Where each bar's name is drawn (its text, the middle and the line), in
/// the bars' order (loudest first): over its bar, inside the chart, and
/// moved down a line at a time while it would meet a louder one's name,
/// so two networks on the same channels stay readable (K-54).
fn name_places(map: &Map) -> Vec<(String, u32, u32)> {
    let right = WIDTH - RIGHT;
    let mut placed: Vec<(u32, u32, u32)> = Vec::new();
    let mut places = Vec::new();
    for bar in &map.bars {
        let name: String = bar.name.chars().take(NAME_DRAWN).collect();
        let half = u32::try_from(name.chars().count()).unwrap_or(0) * LETTER_PX / 2;
        let middle = (map.x(bar.low_mhz) + map.x(bar.high_mhz)) / 2;
        let x = middle.clamp(LEFT + half, right.saturating_sub(half).max(LEFT + half));
        let mut at = y(bar.signal_dbm.unwrap_or(LOUDEST_DBM)).saturating_sub(4).max(TOP + 10);
        let meets = |at: u32, placed: &[(u32, u32, u32)]| {
            placed.iter().any(|&(other_x, other_at, other_half)| x.abs_diff(other_x) < half + other_half && at.abs_diff(other_at) < LINE_PX)
        };
        while meets(at, &placed) && at + LINE_PX < FLOOR {
            at += LINE_PX;
        }
        placed.push((x, at, half));
        places.push((name, x, at));
    }
    places
}

/// The picture: an `<svg>` element to put inside a page.
pub fn svg(map: &Map) -> String {
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" class=\"graph channel-map\" role=\"img\" aria-labelledby=\"channel-map-title channel-map-desc\"><title id=\"channel-map-title\">Channel map, {}</title><desc id=\"channel-map-desc\">{}</desc>",
        match map.band {
            Band::TwoPointFour => "2.4 GHz",
            Band::Five => "5 GHz",
        },
        escape(&map.says())
    );
    let right = WIDTH - RIGHT;
    for dbm in DBM_LINES {
        let at = y(dbm);
        let _ = write!(
            out,
            "<line x1=\"{LEFT}\" y1=\"{at}\" x2=\"{right}\" y2=\"{at}\" stroke=\"currentColor\" stroke-opacity=\"0.2\"/><text x=\"{}\" y=\"{}\" font-size=\"{TYPE_PX}\" fill=\"currentColor\" text-anchor=\"end\">{dbm} dBm</text>",
            LEFT - 4,
            at + 3
        );
    }
    // This network's block: a shaded column, outlined in the "sent" colour.
    if let Some((low, high)) = map.ours.span_mhz() {
        let (x1, x2) = (map.x(low), map.x(high));
        let _ = write!(
            out,
            "<rect x=\"{x1}\" y=\"{TOP}\" width=\"{}\" height=\"{}\" fill=\"currentColor\" fill-opacity=\"0.08\" class=\"sent\" stroke-width=\"2\"/><text x=\"{}\" y=\"{}\" font-size=\"{TYPE_PX}\" fill=\"currentColor\" text-anchor=\"middle\">this network</text>",
            x2 - x1,
            FLOOR - TOP,
            (x1 + x2) / 2,
            TOP - 6
        );
    }
    if let Some((low, high)) = map.best.and_then(|b| b.span_mhz()) {
        let (x1, x2) = (map.x(low), map.x(high));
        let _ = write!(
            out,
            "<rect x=\"{x1}\" y=\"{TOP}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"currentColor\" stroke-dasharray=\"6 4\" stroke-width=\"2\"/><text x=\"{}\" y=\"{}\" font-size=\"{TYPE_PX}\" fill=\"currentColor\" text-anchor=\"middle\">best</text>",
            x2 - x1,
            FLOOR - TOP,
            (x1 + x2) / 2,
            TOP - 6
        );
    }
    let places = name_places(map);
    // Quietest first, so the loudest bars are drawn on top.
    for (bar, (name, x, at)) in map.bars.iter().zip(places).rev() {
        let top = y(bar.signal_dbm.unwrap_or(LOUDEST_DBM));
        let (x1, x2) = (map.x(bar.low_mhz), map.x(bar.high_mhz));
        let edge = map.x(bar.low_mhz + EDGE_MHZ) - x1;
        let _ = write!(
            out,
            "<path d=\"M{x1} {FLOOR} L{} {top} L{} {top} L{x2} {FLOOR}\" fill=\"currentColor\" fill-opacity=\"0.12\" class=\"received\" stroke-width=\"1.5\"/><text x=\"{x}\" y=\"{at}\" font-size=\"{TYPE_PX}\" fill=\"currentColor\" text-anchor=\"middle\">{}</text>",
            x1 + edge,
            x2.saturating_sub(edge),
            escape(&name)
        );
    }
    if map.bars.is_empty() {
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" font-size=\"{TYPE_PX}\" fill=\"currentColor\" text-anchor=\"middle\">No networks heard: survey the air on the Wireless network page.</text>",
            (LEFT + right) / 2,
            (TOP + FLOOR) / 2
        );
    }
    let _ = write!(out, "<line x1=\"{LEFT}\" y1=\"{FLOOR}\" x2=\"{right}\" y2=\"{FLOOR}\" stroke=\"currentColor\"/>");
    ticks(map, &mut out);
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" font-size=\"{TYPE_PX}\" fill=\"currentColor\" text-anchor=\"end\">busy</text><text x=\"{right}\" y=\"{}\" font-size=\"{TYPE_PX}\" fill=\"currentColor\" text-anchor=\"end\">channel (MHz from {} to {})</text></svg>",
        LEFT - 4,
        STRIP_TOP + STRIP_MOST,
        HEIGHT - 2,
        map.low_mhz,
        map.high_mhz
    );
    out
}

/// The channels along the floor: each one's tick and its busy bar, and its
/// number where it meets no other (UX-42).
fn ticks(map: &Map, out: &mut String) {
    // A channel's number is written where it meets no other (at 12 px the
    // 5 GHz numbers, 4 channels apart, would run together); its tick always.
    let mut written_to = 0;
    for tick in &map.ticks {
        let at = map.x(tick.centre_mhz);
        let half = LETTER_PX * u32::try_from(tick.channel.to_string().len()).unwrap_or(3) / 2;
        let _ = write!(out, "<line x1=\"{at}\" y1=\"{FLOOR}\" x2=\"{at}\" y2=\"{}\" stroke=\"currentColor\"/>", FLOOR + 4);
        if at.saturating_sub(half) >= written_to + LETTER_PX / 2 {
            let _ = write!(
                out,
                "<text x=\"{at}\" y=\"{}\" font-size=\"{TYPE_PX}\" fill=\"currentColor\" text-anchor=\"middle\">{}</text>",
                FLOOR + 16,
                tick.channel
            );
            written_to = at + half;
        }
        if let Some(busy) = tick.busy_per_mille {
            let tall = (u32::from(busy) * STRIP_MOST / 1000).max(1);
            let half = map.x(tick.centre_mhz + CHANNEL_MHZ / 2 - 2) - at;
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{tall}\" fill=\"currentColor\" fill-opacity=\"0.5\"/>",
                at.saturating_sub(half),
                STRIP_TOP + STRIP_MOST - tall,
                half * 2
            );
        }
    }
}

/// The same facts as the picture, as a table: every network heard on this
/// band, loudest first.
pub fn table(map: &Map) -> Node<Action> {
    let rows = map
        .bars
        .iter()
        .map(|bar| {
            let main =
                map.ticks.iter().find(|t| t.centre_mhz == bar.primary_mhz).map_or(bar.primary_mhz.to_string(), |t| t.channel.to_string());
            vec![
                Node::body(bar.name.clone()),
                Node::body(main),
                Node::body(format!("{} ({} MHz)", map.channels_of(bar), bar.width_mhz())),
                Node::body(format!("{} to {} MHz", bar.low_mhz, bar.high_mhz)),
                Node::body(channel_plan::dbm(bar.signal_dbm)),
                Node::body(bar.heard_ms_ago.map_or("unknown".into(), |ms| format!("{} s ago", ms / 1000))),
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("network", "SSID"),
        ColumnName::new("main channel", "primary channel"),
        ColumnName::new("channels it uses", "bonded block"),
        ColumnName::new("frequencies", "occupied span"),
        ColumnName::new("how loud", "signal (RSSI)"),
        ColumnName::new("heard", "last seen"),
    ];
    Node::Table { columns, rows }
}

/// What a page of the channel map draws: the picture, the table and the
/// summary, from the job's settings file and the answers of its latest
/// look (the same questions every way asks). `None` when the settings
/// file cannot be read or names no radio.
pub fn from_look(settings_file: &str, answers: &Answers) -> Option<(String, Node<Action>, String)> {
    let file: serde_json::Value = serde_json::from_str(settings_file).ok()?;
    let settings: Settings = serde_json::from_value(file.get("settings")?.clone()).ok()?;
    let interface = Some(settings.interface.clone()).filter(|i| crate::net::is_interface_name(i))?;
    let radio = super::radio_rules(&settings, &Seen::default(), answers.text(&iw::devices()), answers.text(&iw::radios()));
    let mut seen = Seen { radio, ..Seen::default() };
    see_air(&mut seen, &interface, answers);
    let map = Map::of(&settings, &seen);
    Some((svg(&map), table(&map), map.says()))
}

#[cfg(test)]
mod tests {
    use super::super::board_air;
    use super::*;
    use crate::programs::iw::Neighbour;

    #[test]
    fn the_map_draws_every_network_on_the_band_with_this_network_marked() {
        let (s, seen) = board_air();
        let map = Map::of(&s, &seen);
        let names: Vec<&str> = map.bars.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Hotel-Guest", "Hotel-Staff", "Hotel-Guest", "(hidden)", "Cafe"], "5 GHz only, loudest first");
        assert_eq!((map.low_mhz, map.high_mhz), (5170, 5835), "channel 36 to 165");
        assert_eq!(map.best, None, "the board's channel is the best for a balance");
        let picture = svg(&map);
        assert!(picture.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\"") && picture.ends_with("</svg>"));
        assert!(picture.contains("role=\"img\" aria-labelledby=\"channel-map-title channel-map-desc\""));
        assert!(picture.contains("<title id=\"channel-map-title\">Channel map, 5 GHz</title>"));
        assert!(
            picture.contains("This network: channel 149 at 80 MHz, 5735 to 5815 MHz. Loudest: Hotel-Guest at -63 dBm on 36 to 40."),
            "{picture}"
        );
        assert!(picture.contains(">this network</text>") && !picture.contains(">best</text>"));
        assert_eq!(picture.matches("<path ").count(), 5, "one bar per network");
        assert!(!picture.contains("style=") && !picture.contains("<script"), "no inline style or script: the page's CSP holds");
        for label in [">36</text>", ">149</text>", ">165</text>", ">-60 dBm</text>"] {
            assert!(picture.contains(label), "{label}");
        }
    }

    #[test]
    fn the_table_holds_the_same_networks_as_the_picture() {
        let (s, seen) = board_air();
        let map = Map::of(&s, &seen);
        let Node::Table { rows, .. } = table(&map) else { panic!("a table") };
        assert_eq!(rows.len(), map.bars.len());
        let first: Vec<String> = rows[0].iter().flat_map(|cell| cell.labels()).map(str::to_string).collect();
        assert_eq!(first, ["Hotel-Guest", "40", "36 to 40 (40 MHz)", "5170 to 5210 MHz", "-63 dBm", "0 s ago"]);
    }

    #[test]
    fn the_planners_best_block_is_marked_when_it_recommends_a_move() {
        let (mut s, seen) = board_air();
        s.goal = channel_plan::Goal::Stability;
        let map = Map::of(&s, &seen);
        assert_eq!(map.best, Some(Block { band: Band::Five, channel: 157, width: 20 }));
        let picture = svg(&map);
        assert!(picture.contains(">best</text>") && picture.contains("stroke-dasharray=\"6 4\""));
        assert!(map.says().ends_with("The channel planner would move to channel 157 at 20 MHz."));
    }

    #[test]
    fn a_name_from_the_air_is_escaped_in_the_picture() {
        let (s, mut seen) = board_air();
        let hostile =
            Neighbour { ssid: Some("<script>&\"'".into()), frequency_mhz: Some(5500), signal_dbm: Some(-40), ..Neighbour::default() };
        seen.survey = Some(vec![hostile]);
        let picture = svg(&Map::of(&s, &seen));
        assert!(!picture.contains("<script"));
        assert!(picture.contains("&lt;script&gt;&amp;&quot;&#39;"), "{picture}");
    }

    #[test]
    fn with_nothing_heard_the_picture_says_how_to_hear() {
        let (s, mut seen) = board_air();
        seen.survey = None;
        let map = Map::of(&s, &seen);
        let picture = svg(&map);
        assert!(picture.contains("No networks heard: survey the air"));
        assert!(picture.matches("<rect ").count() > 20, "the busy strip still shows each channel's busy time");
        assert!(map.says().starts_with("The 5 GHz band. No networks heard on this band"));
    }

    #[test]
    fn it_is_drawn_from_the_settings_file_and_the_latest_look() {
        let board = crate::simulated::test_board::Board::recorded();
        let mut concept = board.adopted(super::super::concept());
        let answers = board.look_again(&mut concept);
        let Some((picture, Node::Table { rows, .. }, says)) = from_look(&concept.settings(), &answers) else { panic!("drawn") };
        assert!(picture.contains("Hotel-Staff") && rows.len() == 5);
        assert!(says.contains("This network: channel 149 at 80 MHz"), "{says}");
        assert_eq!(from_look("not json", &answers), None);
    }

    /// UX-42: no word in the picture is under 12 px, and no two channel
    /// numbers meet (at that size the 5 GHz ones are written where there is
    /// room; every channel keeps its tick).
    #[test]
    fn every_word_is_12_px_and_no_two_channel_numbers_meet() {
        let (s, seen) = board_air();
        let picture = svg(&Map::of(&s, &seen));
        for size in picture.split("font-size=\"").skip(1).filter_map(|v| v.split('"').next()) {
            assert_eq!(size, "12", "{picture}");
        }
        let numbers: Vec<(i64, i64)> = picture
            .split("<text ")
            .skip(1)
            .filter_map(|t| {
                let (attributes, rest) = t.split_once('>')?;
                let label = rest.split('<').next()?;
                label.parse::<u32>().ok()?;
                let x: i64 = attributes.split("x=\"").nth(1)?.split('"').next()?.parse().ok()?;
                let half = i64::try_from(label.len()).ok()? * i64::from(LETTER_PX) / 2;
                Some((x - half, x + half))
            })
            .collect();
        assert!(numbers.len() >= 8, "{numbers:?}");
        for pair in numbers.windows(2) {
            assert!(pair[0].1 <= pair[1].0, "two channel numbers meet: {pair:?}");
        }
    }

    /// K-54: two loud names on the same channels are drawn apart, not on
    /// top of each other. Each name's box is its width at about 6 px a
    /// letter and one line of 10 px type; no two boxes may meet.
    #[test]
    fn no_two_names_on_the_map_are_drawn_on_top_of_each_other() {
        let (s, seen) = board_air();
        let picture = svg(&Map::of(&s, &seen));
        let names = ["Hotel-Guest", "Hotel-Staff", "(hidden)", "Cafe"];
        let mut boxes: Vec<(String, i64, i64, i64)> = Vec::new();
        for text in picture.split("<text ").skip(1) {
            let Some((attributes, rest)) = text.split_once('>') else { continue };
            let label = rest.split('<').next().unwrap_or_default();
            if !names.contains(&label) {
                continue;
            }
            let number = |key: &str| -> i64 {
                attributes.split(&format!("{key}=\"")).nth(1).and_then(|v| v.split('"').next()).and_then(|v| v.parse().ok()).unwrap_or(-1)
            };
            let width = i64::try_from(label.chars().count()).unwrap_or(0) * i64::from(LETTER_PX);
            boxes.push((label.to_string(), number("x") - width / 2, number("y"), width));
        }
        assert_eq!(boxes.len(), 5, "{boxes:?}");
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                let apart_across = a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1;
                let apart_up = (a.2 - b.2).abs() >= i64::from(LINE_PX);
                assert!(apart_across || apart_up, "{} and {} meet: {boxes:?}", a.0, b.0);
            }
        }
    }
}
