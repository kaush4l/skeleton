//! Skins: the old products' looks, drawn over the same pages (A145).
//!
//! wick draws every page from page data, so the look is loosely coupled to
//! what a page says: a layout is an order (its menu) plus a skin (how the
//! frame looks). Two layouts name one:
//!
//! - `blue-tabs` (the Tabs layout): a black page with a header band, a row
//!   of tabs and a blue band of sub-tabs under it, a grey title bar, grey
//!   boxes with a blue legend, labels left and controls right, a help
//!   column on the right and a grey button bar under each form;
//! - `dark-bar` (the Side menu layout): a dark bar on top with the router's
//!   name, the menu (each section opens a list) and the state labels, white
//!   sections with headings below, plain tables, buttons coloured by what
//!   they do (go on, neutral, take back) and a light button bar.
//!
//! Each skin is one stylesheet in `skins/`, written from scratch by looking
//! at public screenshots and measuring colours and sizes: no CSS, image,
//! logo or text of another product is copied, and no product name or logo
//! is drawn (a test reads both files). The Simple layout has no skin and
//! keeps wick's own look; so does any page when its stylesheet does not
//! load. Nothing here needs JavaScript.
//!
//! What a skin adds to the frame, all from wick's own data:
//!
//! - [`Glance`]: the small box at the top with the router's name, the time,
//!   how long it has been switched on and the uplink's address: two small
//!   files and two `ip -j` answers, taken from what the machine said lately
//!   (the lifecycle's [`Said`], P-24) and read only when no look did so
//!   within `look_cache_seconds`. Each read is made as a job's active way
//!   that declared it (the machine refuses any read a way did not
//!   declare), so the server names no job (CD3-11): it asks for a read,
//!   and any way that may make it does;
//! - [`help_column`]: each setting's help, beside the form instead of under
//!   a "?" (the `blue-tabs` skin hides the "?" of the settings it lists);
//! - the menu inside the top bar (`dark-bar`, [`Skin::menu_on_top`]), where
//!   no section starts open: a section's list opens when it is chosen.

use std::sync::Arc;
use std::time::Duration;

use actix_web::{web, HttpResponse};
use wick_core::{Action, Allow, Answer, Field, Level, Look, Node, WayAbout};
use wick_router::layout::Layout;
use wick_router::programs::{hostname, ip, proc};

use crate::escape::escape;
use crate::lifecycle::{Asking, Lifecycle, Said};

/// A look drawn over a layout's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    /// Tabs with a blue band of sub-tabs, a help column (the Tabs layout).
    BlueTabs,
    /// A dark bar with the menu on top, white sections (the Side menu
    /// layout).
    DarkBar,
}

/// Every skin, in the order of `wick_router::layout::SKINS`.
pub const SKINS: [Skin; 2] = [Skin::BlueTabs, Skin::DarkBar];

impl Skin {
    /// The skin a layout names, if it names one the server draws.
    pub fn of(layout: &Layout) -> Option<Skin> {
        if !cfg!(feature = "skins") {
            return None;
        }
        let named = layout.skin.as_deref()?;
        SKINS.into_iter().find(|skin| skin.name() == named)
    }

    /// Its name in a layout file, its stylesheet's name and its class.
    pub fn name(self) -> &'static str {
        match self {
            Skin::BlueTabs => "blue-tabs",
            Skin::DarkBar => "dark-bar",
        }
    }

    /// The class on `<html>` that every rule of its stylesheet starts with.
    pub fn class(self) -> String {
        format!("skin-{}", self.name())
    }

    /// Where its stylesheet is served.
    pub fn href(self) -> String {
        format!("/skins/{}.css", self.name())
    }

    /// The stylesheet.
    pub fn css(self) -> &'static str {
        match self {
            Skin::BlueTabs => include_str!("skins/blue-tabs.css"),
            Skin::DarkBar => include_str!("skins/dark-bar.css"),
        }
    }

    /// Does this skin show each setting's help in a column beside the form?
    pub fn has_help_column(self) -> bool {
        self == Skin::BlueTabs
    }

    /// Does this skin draw the menu inside the top bar? Then no section
    /// starts open (an open one would cover the page); each opens when
    /// chosen.
    pub fn menu_on_top(self) -> bool {
        self == Skin::DarkBar
    }

    /// Does this skin draw an on and off setting as a pair of choices
    /// (Enable, Disable), as the old product did, instead of a checkbox
    /// (K-13)?
    pub fn toggle_as_pair(self) -> bool {
        self == Skin::BlueTabs
    }
}

/// The Skins add-on: the old products' looks. Without it every layout
/// keeps wick's own look ([`Skin::of`] finds none).
#[cfg(feature = "skins")]
pub const SKINS_ADDON: crate::addons::AddOn = crate::addons::AddOn {
    name: "skins",
    view: None,
    routes: |config| {
        config.route("/skins/{name}", web::get().to(stylesheet));
    },
};

/// `GET /skins/{name}.css`: a skin's stylesheet.
pub async fn stylesheet(name: web::Path<String>) -> HttpResponse {
    let wanted = name.into_inner();
    match SKINS.into_iter().find(|skin| format!("{}.css", skin.name()) == wanted) {
        Some(skin) => HttpResponse::Ok().content_type("text/css; charset=utf-8").body(skin.css()),
        None => crate::refused::bare_message(actix_web::http::StatusCode::NOT_FOUND, "Not found", "There is no such skin."),
    }
}

/// The router at a glance, for the box at the top of a skinned frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Glance {
    /// The router's own name (`/etc/hostname`), if it could be read.
    pub name: Option<String>,
    /// The time now, in UTC: "10:41 UTC".
    pub time: String,
    /// How long the router has been switched on, in words, if read.
    pub up: Option<String>,
    /// The uplink's IPv4 address with its prefix (`192.0.2.7/24`): the
    /// address on the interface the road to the internet leaves by.
    pub uplink: Option<String>,
}

/// What the glance reads as and from: the active ways, what the machine
/// said lately, and a page's terms for how fresh an answer must be.
pub struct GlanceReads {
    ways: Vec<WayAbout>,
    said: Arc<Said>,
    asking: Asking,
}

/// What the glance reads as and from, taken under the lifecycle, cheaply.
pub fn glance_ways(life: &Lifecycle, now: Duration) -> GlanceReads {
    let (said, asking) = life.said_for_a_page(now);
    GlanceReads { ways: life.concepts().iter().filter_map(|c| c.way()).collect(), said, asking }
}

/// Read the glance now, on `machine`. Each read is made as the first job's
/// active way that declared it; with no such way (or no answer) that line
/// says "unknown". Nothing is changed, and no job's look is started. At
/// most four reads of the machine, none when a look made them lately: the
/// page calls it after the lifecycle is let go, so other pages do not wait
/// for them (research RQ-H2).
pub fn glance_with(reads: &GlanceReads, machine: &dyn wick_router::machine::Machine) -> Glance {
    let read = |allow: &Allow, look: &Look| -> Option<String> {
        let way = reads.ways.iter().find(|way| way.reads.contains(allow))?;
        match reads.said.ask(machine, way, look, GLANCE, reads.asking).0.as_ref() {
            Answer::Text(text) => Some(text.clone()),
            _ => None,
        }
    };
    let name = read(&hostname::READ, &hostname::look()).and_then(|text| hostname::router_names(Some(&text)).into_iter().next());
    let up = read(&proc::READ_UPTIME, &proc::uptime()).as_deref().and_then(proc::parse_uptime).map(up_words);
    let uplink = uplink_address(read(&ip::READ_ROUTES_V4, &ip::routes_v4()), read(&ip::READ_ADDRESSES, &ip::addresses()));
    Glance { name, time: time_now(), up, uplink }
}

/// Who the glance's reads are asked for, in what the machine said lately.
const GLANCE: &str = "the glance";

/// The uplink's address from `ip -j -4 route` and `ip -j addr`: the first
/// IPv4 address on the interface of the main table's default route (the
/// same rule as A7).
fn uplink_address(routes: Option<String>, addresses: Option<String>) -> Option<String> {
    let routes = ip::parse_routes(&routes?, false).ok()?;
    let interface = ip::default_route(&routes)?.dev.clone()?;
    let interfaces = ip::parse_interfaces(&addresses?).ok()?;
    let found = interfaces.into_iter().find(|i| i.ifname == interface)?;
    found.addr_info.into_iter().find(|a| a.family == "inet").map(|a| format!("{}/{}", a.local, a.prefixlen))
}

/// "10:41 UTC", from this machine's clock.
fn time_now() -> String {
    let stamp = wick_router::journal::utc_timestamp(std::time::SystemTime::now());
    format!("{} UTC", stamp.get(11..16).unwrap_or("?"))
}

/// Seconds as "3 days 4 h 12 min", "4 h 12 min" or "12 min".
pub fn up_words(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds % 86_400 / 3600, seconds % 3600 / 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes} min"),
        (1, _) => format!("1 day {hours} h {minutes} min"),
        _ => format!("{days} days {hours} h {minutes} min"),
    }
}

/// Draw the glance: a short list of what and how much.
pub fn draw_glance(glance: &Glance, out: &mut String) {
    let unknown = "unknown".to_string();
    let rows = [
        ("Router name", glance.name.as_ref().unwrap_or(&unknown)),
        ("Time", &glance.time),
        ("Switched on for", glance.up.as_ref().unwrap_or(&unknown)),
        ("Uplink address", glance.uplink.as_ref().unwrap_or(&unknown)),
    ];
    out.push_str("<dl class=\"glance\" aria-label=\"This router now\">");
    for (index, (what, value)) in rows.iter().enumerate() {
        out.push_str(&format!("<div class=\"glance-{index}\"><dt>{what}</dt><dd>{}</dd></div>", escape(value)));
    }
    out.push_str("</dl>");
}

/// The help column: every basic setting on the page, its label and its
/// help, in the order the page shows them, with the way to the guide.
/// Advanced settings keep their own "?" under "Advanced details".
pub fn help_column(body: &Node<Action>, out: &mut String) {
    let mut fields = Vec::new();
    basic_fields(body, &mut fields);
    // The way to the guide: the page's own section, else the Learn
    // add-on's manual, else none (no dead link).
    let guide = if has_anchor(body, wick_core::screen::GUIDE_ANCHOR) {
        format!("<a href=\"#section-{}\">Guide</a>", wick_core::screen::GUIDE_ANCHOR)
    } else if crate::roles::View::Learn.built() {
        "<a href=\"/guide\">Guide</a>".to_string()
    } else {
        String::new()
    };
    out.push_str(&format!("<aside class=\"help-column\" aria-label=\"Help\"><div class=\"help-head\"><h2>Help</h2>{guide}</div>",));
    if fields.is_empty() {
        out.push_str("<p>This page has no settings to explain; the guide has more.</p>");
    } else {
        out.push_str("<dl>");
        for field in fields {
            out.push_str(&format!("<dt>{}:</dt><dd>{}</dd>", escape(&field.label), escape(&field.help)));
        }
        out.push_str("</dl>");
    }
    out.push_str("</aside>");
}

fn basic_fields<'a>(node: &'a Node<Action>, found: &mut Vec<&'a Field>) {
    match node {
        Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => {
            children.iter().for_each(|child| basic_fields(child, found));
        }
        Node::Form { fields, .. } => found.extend(fields.iter().filter(|f| f.level == Level::Basic)),
        _ => {}
    }
}

fn has_anchor(node: &Node<Action>, anchor: &str) -> bool {
    match node {
        Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => {
            children.iter().any(|child| has_anchor(child, anchor))
        }
        Node::Anchor { id } => id == anchor,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::FieldKind;

    /// BB-15 (4): an unknown skin is a page in the asker's shape, like
    /// every other refusal, not bare text.
    #[test]
    fn an_unknown_skin_is_a_page_not_plain_text() {
        let answer = actix_web::rt::System::new().block_on(stylesheet(web::Path::from("glitter.css".to_string())));
        assert_eq!(answer.status(), actix_web::http::StatusCode::NOT_FOUND);
        let kind = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        assert!(kind.starts_with("text/html"), "{kind}");
    }

    /// The names a skin must never draw or carry: the products whose looks
    /// the skins follow, and the projects they come from.
    const OTHER_PRODUCTS: &[&str] = &["dd-wrt", "ddwrt", "openwrt", "luci", "brainslayer", "bootstrap", "linksys"];

    fn layouts() -> Vec<Layout> {
        wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default()
    }

    #[cfg(feature = "skins")]
    #[test]
    fn each_layout_picks_its_skin_and_simple_keeps_wicks_look() {
        let picked: Vec<(String, Option<Skin>)> = layouts().iter().map(|l| (l.id.clone(), Skin::of(l))).collect();
        assert_eq!(
            picked,
            [("tabs".to_string(), Some(Skin::BlueTabs)), ("sidebar".to_string(), Some(Skin::DarkBar)), ("simple".to_string(), None)]
        );
    }

    #[test]
    fn every_skin_a_layout_may_name_is_drawn_here_and_no_other() {
        let names: Vec<&str> = SKINS.iter().map(|s| s.name()).collect();
        assert_eq!(names, wick_router::layout::SKINS);
    }

    #[test]
    fn no_skin_file_contains_another_products_name() {
        for skin in SKINS {
            let css = skin.css().to_lowercase();
            for name in OTHER_PRODUCTS {
                assert!(!css.contains(name), "{} names {name}", skin.name());
            }
            assert!(!css.contains("url("), "{} loads a file (an image or a font); skins draw only with CSS", skin.name());
        }
    }

    #[test]
    fn every_rule_of_a_skin_is_kept_to_its_own_pages() {
        for skin in SKINS {
            let class = format!(".{}", skin.class());
            let mut depth = 0;
            let mut selector = String::new();
            for c in strip_comments(skin.css()).chars() {
                match c {
                    '{' => {
                        let s = selector.trim();
                        // At the top level (or inside an @media / @supports),
                        // every selector list names the skin's class first.
                        if !s.starts_with('@') && !s.is_empty() {
                            for one in s.split(',') {
                                let one = one.trim();
                                assert!(
                                    one.starts_with(&class) || one.starts_with(&format!(":root{class}")),
                                    "{}: \"{one}\" is not kept to the skin",
                                    skin.name()
                                );
                            }
                        }
                        depth += 1;
                        selector.clear();
                    }
                    '}' => {
                        depth -= 1;
                        selector.clear();
                    }
                    ';' if depth == 0 => selector.clear(),
                    _ => selector.push(c),
                }
            }
            assert_eq!(depth, 0, "{}: braces do not match", skin.name());
        }
    }

    fn strip_comments(css: &str) -> String {
        let mut out = String::new();
        let mut rest = css;
        while let Some(start) = rest.find("/*") {
            out.push_str(&rest[..start]);
            rest = rest[start..].find("*/").map_or("", |end| &rest[start + end + 2..]);
        }
        out.push_str(rest);
        out
    }

    fn field(key: &str, level: Level) -> Field {
        let mut f =
            Field::new(key, &format!("Label of {key}"), "expert", &format!("Help for {key} <b>"), FieldKind::Text { max_len: 10 }, "");
        f.level = level;
        f
    }

    #[cfg(feature = "learn")]
    #[test]
    fn the_help_column_lists_the_basic_settings_in_order_escaped() {
        let form = |keys: &[(&str, Level)]| Node::Form {
            on_submit: Action::open("uplink"),
            fields: keys.iter().map(|(k, l)| field(k, *l)).collect(),
            submit: "Check".into(),
        };
        let body = Node::column(vec![
            Node::card(vec![form(&[("first", Level::Basic), ("deep", Level::Advanced)])]),
            Node::card(vec![form(&[("second", Level::Basic)])]),
        ]);
        let mut out = String::new();
        help_column(&body, &mut out);
        let first = out.find("Label of first").unwrap_or(usize::MAX);
        let second = out.find("Label of second").unwrap_or(0);
        assert!(first < second, "{out}");
        assert!(!out.contains("Label of deep"), "advanced settings keep their own help");
        assert!(out.contains("Help for first &lt;b&gt;"), "{out}");
        assert!(out.contains("href=\"/guide\""), "{out}");
    }

    #[test]
    fn a_page_without_settings_still_gets_a_help_column_that_says_so() {
        let mut out = String::new();
        help_column(&Node::column(vec![Node::anchor(wick_core::screen::GUIDE_ANCHOR)]), &mut out);
        assert!(out.contains("no settings to explain"), "{out}");
        assert!(out.contains("href=\"#section-learn\""), "{out}");
    }

    #[test]
    fn the_uplink_address_is_the_one_on_the_default_routes_interface() {
        let routes = r#"[{"dst":"default","gateway":"192.0.2.1","dev":"wan0","metric":600},{"dst":"default","gateway":"198.51.100.1","dev":"lte0","metric":700},{"dst":"10.77.0.0/24","dev":"br-wick"}]"#;
        let addresses = r#"[{"ifname":"br-wick","addr_info":[{"family":"inet","local":"10.77.0.1","prefixlen":24}]},{"ifname":"wan0","addr_info":[{"family":"inet6","local":"fe80::1","prefixlen":64},{"family":"inet","local":"192.0.2.7","prefixlen":24}]}]"#;
        assert_eq!(uplink_address(Some(routes.into()), Some(addresses.into())).as_deref(), Some("192.0.2.7/24"));
        assert_eq!(uplink_address(Some("[]".into()), Some(addresses.into())), None, "no road to the internet");
        assert_eq!(uplink_address(None, Some(addresses.into())), None);
    }

    #[test]
    fn the_glance_escapes_what_it_shows_and_says_unknown_for_what_it_could_not_read() {
        let glance = Glance { name: Some("<gw>".into()), time: "10:41 UTC".into(), up: None, uplink: None };
        let mut out = String::new();
        draw_glance(&glance, &mut out);
        assert!(out.contains("&lt;gw&gt;") && !out.contains("<gw>"), "{out}");
        assert_eq!(out.matches("<dd>unknown</dd>").count(), 2, "{out}");
    }

    #[test]
    fn uptime_reads_as_days_hours_and_minutes() {
        assert_eq!(up_words(59), "0 min");
        assert_eq!(up_words(75_816), "21 h 3 min");
        assert_eq!(up_words(90_000), "1 day 1 h 0 min");
        assert_eq!(up_words(3 * 86_400 + 600), "3 days 0 h 10 min");
    }
}
