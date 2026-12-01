//! Layouts: how the pages are arranged into a menu. Data only.
//!
//! The same job pages can be arranged in different ways, so people coming
//! from other router software find things where they expect them:
//!
//! - `tabs.json`: tabs along the top, DD-WRT's tab tree in DD-WRT's order
//!   (Setup, Wireless, Services, Security, Access Restrictions, NAT / QoS,
//!   Administration, Status), every sub-tab with DD-WRT's own name;
//! - `sidebar.json`: a side menu, OpenWrt LuCI's menu tree in LuCI's order
//!   (Status, System, Services, Network, VPN, Statistics);
//! - `simple.json`: the few pages most people need, grouped by what they
//!   are for.
//!
//! The two old-UI layouts follow `docs/parity.md` part 2 item by item: each
//! old menu item lands on our job page (and the section in it), or, when we
//! do not plan that job, on an honest page that says why.
//!
//! An old page often held several jobs (DD-WRT's Basic Setup holds the
//! uplink, the router's address, the address pool, the name servers and the
//! clock). Such an item lists the other jobs in `also`, in the order the old
//! page showed them, each with the old page's own words for it. The server
//! draws that item as one page with every part in order (a "place"), and
//! every part links to its job's whole page.
//!
//! How far a layout goes (decided in round 2, `docs/judging/round2-fixes-ui.md`):
//! a layout chooses the menu (sections, items, their order and labels),
//! which jobs an old page held and which of their fields it showed first,
//! whether that page shows the jobs' settings or their state, the jobs on
//! the first page (`home`), and the old product's names for fields
//! (`words`). It does not change what a job's page draws, how a change is
//! checked or planned, or the frame's shape (`tabs`, `sidebar`, `simple`:
//! the renderer must know how to draw each one).
//!
//! A new layout is a new JSON file (in `packages/router/layouts/`, or
//! `<settings folder>/layouts/`), no Rust. Every layout must reach every
//! job, built or planned, and name nothing else; [`check`] refuses one that
//! does not. A file in the settings folder that fails the check is skipped
//! with a warning ([`with_extra`]); the built-in ones never fail (a test
//! says so).
//!
//! Because the tabs and sidebar layouts follow DD-WRT and OpenWrt, they also
//! tell a not-yet-built page where those products keep the same job
//! ([`elsewhere`]).

use std::collections::BTreeMap;

use serde::Deserialize;

/// The built-in layouts, built into the program.
const BUILT_IN: &[(&str, &str)] = &[
    ("tabs", include_str!("../layouts/tabs.json")),
    ("sidebar", include_str!("../layouts/sidebar.json")),
    ("simple", include_str!("../layouts/simple.json")),
];

/// The most a layout file may be.
pub const LONGEST_LAYOUT: u64 = 256 * 1024;

/// The jobs the first page shows when a layout names none: is the internet
/// there, is the Wi-Fi on, who is connected, is the home network up, are
/// the checks passing, is the gatekeeper on.
pub const DEFAULT_HOME: &[&str] = &["uplink", "wireless-network", "devices", "home-network", "health-checks", "gatekeeper"];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// Short name, used in the layout picker: `tabs`.
    pub id: String,
    /// What the picker shows: "Tabs (DD-WRT order)".
    pub title: String,
    /// Which frame draws it.
    pub frame: Frame,
    /// The product whose menus it follows, if any: "DD-WRT".
    #[serde(default)]
    pub follows: Option<String>,
    /// The jobs whose state the first page shows, in order. Empty: the
    /// [`DEFAULT_HOME`] list.
    #[serde(default)]
    pub home: Vec<String>,
    /// The old product's names for fields, by `job.key`:
    /// `"uplink.method": "WAN Connection Type"`. Pages show them beside the
    /// plain label.
    #[serde(default)]
    pub words: BTreeMap<String, String>,
    pub sections: Vec<Section>,
}

/// The shape of the frame around a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Frame {
    /// A row of tabs, with the open tab's pages as sub-tabs below.
    Tabs,
    /// A menu down the side, every section open.
    Sidebar,
    /// A short list of links at the top.
    Simple,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub label: String,
    pub pages: Vec<Page>,
}

/// One menu item. It leads to a job (`job`, maybe a `section` of its
/// page, maybe with other jobs the old page also held) or says why that
/// item is not planned (`not_planned`), never both.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    /// The menu label: DD-WRT's or OpenWrt's own name in those layouts.
    pub label: String,
    /// The job it opens: `wireless-network`.
    #[serde(default)]
    pub job: Option<String>,
    /// The section of that job's page: `pool` (a link anchor).
    #[serde(default)]
    pub section: Option<String>,
    /// The old page's own words for this job's part of it, when it held
    /// several jobs: "WAN Setup".
    #[serde(default)]
    pub part: Option<String>,
    /// Which of this job's fields the old page showed, by key, in order.
    /// Empty: all of them.
    #[serde(default)]
    pub fields: Vec<String>,
    /// Other jobs the old page also held, in the order it showed them.
    #[serde(default)]
    pub also: Vec<Part>,
    /// What a page that holds several jobs shows of each.
    #[serde(default)]
    pub shows: Shows,
    /// Why this old menu item has no job here (from docs/parity.md).
    #[serde(default)]
    pub not_planned: Option<String>,
}

/// One job on an old page that held several: the job, the old page's
/// words for it, the section of the job's page it was about, and which
/// fields it showed. In a file, a plain job id is enough: `"name-lookup"`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "PartInFile")]
pub struct Part {
    pub job: String,
    /// The old page's words: "Static DNS". None: the job's own title.
    pub label: Option<String>,
    /// The section of the job's page: `upstream`.
    pub section: Option<String>,
    /// Which fields the old page showed, by key. Empty: all of them.
    pub fields: Vec<String>,
}

/// A part as a file may write it: a job id, or the whole part.
#[derive(Deserialize)]
#[serde(untagged)]
enum PartInFile {
    Job(String),
    Whole(WholePart),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WholePart {
    job: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    section: Option<String>,
    #[serde(default)]
    fields: Vec<String>,
}

impl From<PartInFile> for Part {
    fn from(written: PartInFile) -> Part {
        match written {
            PartInFile::Job(job) => Part { job, label: None, section: None, fields: Vec::new() },
            PartInFile::Whole(w) => Part { job: w.job, label: w.label, section: w.section, fields: w.fields },
        }
    }
}

/// What a page that holds several jobs shows of each part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shows {
    /// Each job's settings form (DD-WRT's Basic Setup, LuCI's Interfaces).
    #[default]
    Settings,
    /// Each job's state now, its first card (LuCI's Status › Overview).
    State,
}

impl Page {
    /// Does this item hold more than one job (a place page)?
    pub fn is_place(&self) -> bool {
        self.job.is_some() && !self.also.is_empty()
    }

    /// Every job this item holds, in the old page's order: its own job
    /// first, then `also`.
    pub fn parts(&self) -> Vec<Part> {
        let Some(job) = &self.job else { return Vec::new() };
        let own = Part { job: job.clone(), label: self.part.clone(), section: self.section.clone(), fields: self.fields.clone() };
        std::iter::once(own).chain(self.also.iter().cloned()).collect()
    }

    /// Does this item hold this job?
    pub fn holds(&self, job: &str) -> bool {
        self.job.as_deref() == Some(job) || self.also.iter().any(|p| p.job == job)
    }
}

impl Layout {
    /// Every menu item, numbered in order (the number is the item's address
    /// in links: `/old/<layout>/<number>`, `?at=<number>`).
    pub fn items(&self) -> impl Iterator<Item = (usize, &Section, &Page)> {
        self.sections.iter().flat_map(|s| s.pages.iter().map(move |p| (s, p))).enumerate().map(|(n, (s, p))| (n, s, p))
    }

    /// Menu item number `n`.
    pub fn item(&self, n: usize) -> Option<(&Section, &Page)> {
        self.items().find(|(number, _, _)| *number == n).map(|(_, s, p)| (s, p))
    }

    /// Which menu item a job's page belongs to: the item the visitor came
    /// from (`at`), when it holds this job; else the first item that opens
    /// the job; else the first that holds it.
    pub fn place_of(&self, job: &str, at: Option<usize>) -> Option<usize> {
        if let Some((_, page)) = at.and_then(|n| self.item(n)) {
            if page.holds(job) {
                return at;
            }
        }
        let opens = self.items().find(|(_, _, p)| p.job.as_deref() == Some(job));
        opens.or_else(|| self.items().find(|(_, _, p)| p.holds(job))).map(|(n, _, _)| n)
    }

    /// Every job a drawn menu reaches: each item's job, and every job a
    /// place page holds (each part links to its job's whole page).
    pub fn reachable(&self) -> Vec<&str> {
        let mut jobs: Vec<&str> = Vec::new();
        for (_, _, page) in self.items() {
            let held = page.job.iter().map(String::as_str).chain(page.also.iter().map(|p| p.job.as_str()));
            for job in held {
                if !jobs.contains(&job) {
                    jobs.push(job);
                }
            }
        }
        jobs
    }

    /// The jobs the first page shows.
    pub fn home_jobs(&self) -> Vec<&str> {
        if self.home.is_empty() {
            DEFAULT_HOME.to_vec()
        } else {
            self.home.iter().map(String::as_str).collect()
        }
    }

    /// The old product's name for a field, if this layout gives one.
    pub fn word(&self, job: &str, key: &str) -> Option<&str> {
        self.words.get(&format!("{job}.{key}")).map(String::as_str)
    }

    /// How many old menu items lead nowhere here (not planned).
    pub fn not_planned_count(&self) -> usize {
        self.items().filter(|(_, _, p)| p.not_planned.is_some()).count()
    }
}

/// Read one layout from JSON and check it against the known jobs.
pub fn parse(text: &str, known: &[&str]) -> Result<Layout, String> {
    let layout: Layout = serde_json::from_str(text).map_err(|e| format!("The layout could not be read: {e}."))?;
    check(&layout, known)?;
    Ok(layout)
}

/// A plain id; each item a job or a reason; nothing unknown; every known
/// job reachable from the drawn menu.
pub fn check(layout: &Layout, known: &[&str]) -> Result<(), String> {
    let name = &layout.id;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(format!("The layout id \"{name}\" must be lower-case letters, digits and -."));
    }
    for (_, section, page) in layout.items() {
        let place = format!("The layout {name} item \"{} › {}\"", section.label, page.label);
        match (&page.job, &page.not_planned) {
            (Some(_), None) => {}
            (None, Some(_)) if page.also.is_empty() && page.part.is_none() && page.fields.is_empty() => {}
            (None, Some(_)) => return Err(format!("{place} is not planned, so it cannot hold jobs, parts or fields.")),
            _ => return Err(format!("{place} must name a job or say why it is not planned, not both.")),
        }
        let parts = page.parts();
        for (index, part) in parts.iter().enumerate() {
            if !known.contains(&part.job.as_str()) {
                return Err(format!("The layout {name} lists \"{}\", which is not a job here.", part.job));
            }
            if parts[..index].iter().any(|earlier| earlier.job == part.job && earlier.section == part.section) {
                return Err(format!("{place} holds {} twice.", part.job));
            }
        }
    }
    if let Some(unknown) = layout.home.iter().find(|id| !known.contains(&id.as_str())) {
        return Err(format!("The layout {name} shows \"{unknown}\" on its first page, which is not a job here."));
    }
    if let Some(key) = layout.words.keys().find(|key| !key.split_once('.').is_some_and(|(job, _)| known.contains(&job))) {
        return Err(format!("The layout {name} has a word for \"{key}\"; write it as <job>.<setting key>, for a job here."));
    }
    let reachable = layout.reachable();
    if let Some(missing) = known.iter().find(|id| !reachable.contains(id)) {
        return Err(format!("The layout {name} reaches no page for \"{missing}\"; every layout reaches every job."));
    }
    Ok(())
}

/// The built-in layouts.
pub fn built_in(known: &[&str]) -> Result<Vec<Layout>, String> {
    BUILT_IN.iter().map(|(name, text)| parse(text, known).map_err(|e| format!("{name}.json: {e}"))).collect()
}

/// The built-in layouts plus the owner's files (`(file name, text)`), each
/// checked. A file that fails is skipped, and the sentence saying why comes
/// back with the layouts, so one bad file never stops the admin pages. A
/// file whose id is a built-in one replaces it.
pub fn with_extra(mut layouts: Vec<Layout>, files: &[(String, String)], known: &[&str]) -> (Vec<Layout>, Vec<String>) {
    let mut warnings = Vec::new();
    for (file, text) in files {
        match parse(text, known) {
            Ok(extra) => {
                layouts.retain(|l| l.id != extra.id);
                layouts.push(extra);
            }
            Err(why) => warnings.push(format!("The layout file {file} was skipped: {why}")),
        }
    }
    (layouts, warnings)
}

/// Where the products the layouts follow keep this job:
/// `("DD-WRT", "Setup › Basic Setup")`.
pub fn elsewhere(layouts: &[Layout], job: &str) -> Vec<(String, String)> {
    let mut places = Vec::new();
    for layout in layouts {
        let Some(product) = &layout.follows else { continue };
        for (_, section, page) in layout.items() {
            if page.holds(job) {
                places.push((product.clone(), format!("{} › {}", section.label, page.label)));
            }
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::Machine;
    use crate::registry::all_ids;

    #[test]
    fn every_built_in_layout_reaches_every_job() {
        let layouts = built_in(&all_ids());
        assert!(layouts.as_ref().is_ok_and(|l| l.len() == 3), "{layouts:?}");
        for layout in layouts.unwrap_or_default() {
            assert_eq!(layout.reachable().len(), all_ids().len(), "{}", layout.id);
        }
    }

    #[test]
    fn the_tabs_follow_dd_wrts_order() {
        let layouts = built_in(&all_ids()).unwrap_or_default();
        let tabs: Vec<&str> = layouts[0].sections.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(tabs, ["Setup", "Wireless", "Services", "Security", "Access Restrictions", "NAT / QoS", "Administration", "Status"]);
        let sidebar: Vec<&str> = layouts[1].sections.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(sidebar, ["Status", "System", "Services", "Network", "VPN", "Statistics"]);
    }

    #[test]
    fn a_planned_job_learns_where_dd_wrt_and_openwrt_keep_it() {
        let layouts = built_in(&all_ids()).unwrap_or_default();
        let places = elsewhere(&layouts, "door-forwarding");
        assert!(places.iter().any(|(p, m)| p == "DD-WRT" && m.starts_with("NAT / QoS")));
        assert!(places.iter().any(|(p, m)| p == "OpenWrt" && m.contains("Port Forwards")));
    }

    #[test]
    fn not_planned_items_keep_their_place_with_a_reason() {
        let layouts = built_in(&all_ids()).unwrap_or_default();
        let superchannel = layouts[0].items().find(|(_, _, p)| p.label == "SuperChannel");
        assert!(superchannel.is_some_and(|(_, _, p)| p.not_planned.as_deref().is_some_and(|why| !why.is_empty())));
    }

    /// Every menu item that names a section links to `/c/<job>#section-<id>`:
    /// the job must be built, and its page, as the simulated board shows
    /// it, must draw that anchor (`Node::Anchor`), or the link lands
    /// nowhere.
    #[test]
    fn every_section_a_layout_links_to_is_an_anchor_its_job_page_draws() {
        let board = crate::simulated::Simulated::new();
        let mut concepts = crate::registry::built();
        for concept in &mut concepts {
            concept.probe(&|thing| board.has(thing));
            concept.adopt(&mut |way, look| board.look(way, look));
            concept.look(&mut |way, look| board.look(way, look));
        }
        let mut missing = Vec::new();
        for layout in built_in(&all_ids()).unwrap_or_default() {
            for (_, section, page) in layout.items() {
                for part in page.parts() {
                    let (job, Some(anchor)) = (&part.job, &part.section) else { continue };
                    let Some(concept) = concepts.iter().find(|c| c.about().id == job) else {
                        missing.push(format!("{} › {} › {}: {job} is not a built job", layout.id, section.label, page.label));
                        continue;
                    };
                    let mut drawn = concept.page();
                    if job == "admin-access" {
                        // The server adds the owner's cards (password, tokens,
                        // logins) to this one page, from facts only it has.
                        let account = crate::jobs::admin_access::Account::default();
                        drawn = wick_core::Node::column(vec![drawn, crate::jobs::admin_access::account_page(&account)]);
                    }
                    if !drawn.anchors().contains(&anchor.as_str()) {
                        missing.push(format!("{} › {} › {}: {job} draws no #section-{anchor}", layout.id, section.label, page.label));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{} links land nowhere:\n{}", missing.len(), missing.join("\n"));
    }

    #[test]
    fn a_layout_that_forgets_a_job_or_invents_one_is_refused() {
        let known = ["devices", "road-map"];
        let one = r#"{"id":"x","title":"X","frame":"simple","sections":[{"label":"A","pages":[{"job":"devices","label":"D"}]}]}"#;
        let both = one.replace(r#""label":"D""#, r#""label":"D","not_planned":"why""#);
        assert!(parse(&both, &known).is_err_and(|e| e.contains("not both")));
        assert!(parse(one, &known).is_err_and(|e| e.contains("reaches no page for \"road-map\"")));
        let extra = one.replace("devices", "mystery");
        assert!(parse(&extra, &known).is_err_and(|e| e.contains("\"mystery\"")));
        let unknown_key = one.replace("\"title\"", "\"script\":\"x\",\"title\"");
        assert!(parse(&unknown_key, &known).is_err());
    }

    const KNOWN: [&str; 3] = ["devices", "road-map", "uplink"];

    #[test]
    fn a_job_held_by_an_old_page_is_reached_through_that_page() {
        let text = r#"{"id":"kids","title":"Kids","frame":"sidebar","sections":[{"label":"A","pages":[
            {"label":"Everything","job":"devices","also":["road-map",{"job":"uplink","label":"WAN","section":"kind","fields":["method"]}]}]}]}"#;
        let layout = parse(text, &KNOWN);
        assert!(layout.as_ref().is_ok(), "{layout:?}");
        let layout = layout.unwrap_or_else(|_| unreachable!());
        let parts = layout.sections[0].pages[0].parts();
        assert_eq!(parts.iter().map(|p| p.job.as_str()).collect::<Vec<_>>(), ["devices", "road-map", "uplink"]);
        assert_eq!(parts[2].label.as_deref(), Some("WAN"));
        assert_eq!(parts[2].fields, ["method"]);
        assert!(layout.sections[0].pages[0].is_place());
    }

    #[test]
    fn a_not_planned_item_cannot_hold_jobs() {
        let text = r#"{"id":"x","title":"X","frame":"simple","sections":[{"label":"A","pages":[
            {"label":"D","job":"devices","also":["road-map","uplink"]},{"label":"Fax","not_planned":"no fax","also":["uplink"]}]}]}"#;
        assert!(parse(text, &KNOWN).is_err_and(|e| e.contains("cannot hold jobs")));
    }

    #[test]
    fn a_word_or_a_home_job_for_an_unknown_job_is_refused() {
        let one = r#"{"id":"x","title":"X","frame":"simple","sections":[{"label":"A","pages":[{"label":"D","job":"devices","also":["road-map","uplink"]}]}]}"#;
        let word = one.replace("\"sections\"", "\"words\":{\"fax.speed\":\"Baud\"},\"sections\"");
        assert!(parse(&word, &KNOWN).is_err_and(|e| e.contains("fax.speed")));
        let home = one.replace("\"sections\"", "\"home\":[\"fax\"],\"sections\"");
        assert!(parse(&home, &KNOWN).is_err_and(|e| e.contains("first page")));
        let good = one.replace("\"sections\"", "\"words\":{\"uplink.method\":\"WAN Connection Type\"},\"sections\"");
        assert!(parse(&good, &KNOWN).is_ok_and(|l| l.word("uplink", "method") == Some("WAN Connection Type")));
    }

    #[test]
    fn a_bad_layout_file_is_skipped_with_a_warning_and_a_good_one_is_added() {
        let good = r#"{"id":"mine","title":"Mine","frame":"simple","sections":[{"label":"A","pages":[{"label":"D","job":"devices","also":["road-map","uplink"]}]}]}"#;
        let grid = good.replace("simple", "grid").replace("mine", "grid");
        let files = vec![("mine.json".to_string(), good.to_string()), ("grid.json".to_string(), grid)];
        let (layouts, warnings) = with_extra(Vec::new(), &files, &KNOWN);
        assert_eq!(layouts.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["mine"]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("grid.json was skipped"), "{warnings:?}");
    }

    #[test]
    fn a_page_belongs_to_the_menu_item_the_visitor_came_from() {
        let layouts = built_in(&all_ids()).unwrap_or_default();
        let tabs = &layouts[0];
        let clone = tabs.items().find(|(_, _, p)| p.label == "MAC Address Clone").map(|(n, _, _)| n);
        assert_eq!(tabs.place_of("uplink", clone), clone, "came from MAC Address Clone");
        let first = tabs.items().find(|(_, _, p)| p.job.as_deref() == Some("uplink")).map(|(n, _, _)| n);
        assert_eq!(tabs.place_of("uplink", None), first);
        assert_eq!(tabs.place_of("uplink", Some(9999)), first, "a stale item number is ignored");
    }

    /// A word or a field list that names no field would silently show
    /// nothing; every one in the built-in layouts names a real field.
    #[test]
    fn every_word_and_field_a_built_in_layout_names_is_a_real_field() {
        let board = crate::simulated::Simulated::new();
        let mut concepts = crate::registry::built();
        for concept in &mut concepts {
            concept.probe(&|thing| board.has(thing));
            concept.adopt(&mut |way, look| board.look(way, look));
        }
        let has = |job: &str, key: &str| concepts.iter().any(|c| c.about().id == job && c.fields().iter().any(|f| f.key == key));
        let mut wrong = Vec::new();
        for layout in built_in(&all_ids()).unwrap_or_default() {
            for key in layout.words.keys() {
                let (job, field) = key.split_once('.').unwrap_or_default();
                if !has(job, field) {
                    wrong.push(format!("{}: word {key}", layout.id));
                }
            }
            for (_, _, page) in layout.items() {
                for part in page.parts() {
                    wrong.extend(
                        part.fields.iter().filter(|f| !has(&part.job, f)).map(|f| format!("{}: {} field {f}", layout.id, page.label)),
                    );
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
