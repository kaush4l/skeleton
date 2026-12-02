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
//! job, built or planned, or name it in `hidden` (a kiosk or a kids'
//! layout that leaves jobs out of its menu on purpose; the status page
//! still lists them), and name nothing else; [`check`] refuses one that
//! does not, naming every job it misses. A file in the settings folder that
//! fails the check is skipped with a warning ([`with_extra`]); one that
//! replaces a built-in layout loads with a notice. What only the running
//! jobs can tell (a field key, a section's anchor, a word for a field) is
//! checked by [`mistakes`] once the jobs are loaded: each wrong one is
//! reported, never passed silently (docs/judging UI3-08). The built-in
//! layouts never fail either check (tests say so).
//!
//! Because the tabs and sidebar layouts follow DD-WRT and OpenWrt, they also
//! tell a not-yet-built page where those products keep the same job
//! ([`elsewhere`]).
//!
//! A layout may also name a `skin` (A145, "a layout is an order plus a
//! skin"): how the frame looks, from the short list [`SKINS`] the server
//! knows how to draw. `tabs.json` uses `blue-tabs` (the look of the old tabbed
//! pages), `sidebar.json` uses `dark-bar` (a dark bar on top, white sections
//! below). Without one, pages keep wick's own look. [`check`] refuses a skin
//! that is not on the list.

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

/// The skins a layout may name (`"skin": "blue-tabs"`). Each is one
/// stylesheet in the server (`server/src/skins/<name>.css`), written from
/// scratch, and the frame pieces that look needs.
pub const SKINS: &[&str] = &["blue-tabs", "dark-bar"];

/// The jobs the first page shows when a layout names none: is the internet
/// there, is the Wi-Fi on, who is connected, is the home network up, are
/// the checks passing, is the gatekeeper on.
pub const DEFAULT_HOME: &[&str] = &["uplink", "wireless-network", "devices", "home-network", "health-checks", "gatekeeper"];

/// The Status page's tiles (UX-35): a home job, and what its tile is
/// called. Each tile reads the job's first card; the server names no job.
pub const STATUS_TILES: [(&str, &str); 3] = [("uplink", "The internet"), ("wireless-network", "Wi-Fi"), ("devices", "Devices")];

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
    /// plain label, after the product's name (`follows`) or, without one,
    /// the layout's title.
    #[serde(default)]
    pub words: BTreeMap<String, String>,
    /// Jobs this layout leaves out of its menu on purpose (a kiosk or a
    /// kids' layout). They are still listed on the status page's "Every
    /// page" card, and their pages still open by address.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// How the frame looks: one of [`SKINS`], or none for wick's own look.
    #[serde(default)]
    pub skin: Option<String>,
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
    /// What this part shows, when it differs from the page's `shows`.
    pub shows: Option<Shows>,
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
    #[serde(default)]
    shows: Option<Shows>,
}

impl From<PartInFile> for Part {
    fn from(written: PartInFile) -> Part {
        match written {
            PartInFile::Job(job) => Part { job, label: None, section: None, fields: Vec::new(), shows: None },
            PartInFile::Whole(w) => Part { job: w.job, label: w.label, section: w.section, fields: w.fields, shows: w.shows },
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
    /// Only the card of the job's page that holds the part's `section`
    /// (DD-WRT's Management › "Language and Styles": the System page's
    /// "How these pages look"), with no form.
    Section,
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
        let own =
            Part { job: job.clone(), label: self.part.clone(), section: self.section.clone(), fields: self.fields.clone(), shows: None };
        std::iter::once(own).chain(self.also.iter().cloned()).collect()
    }

    /// Does this item hold this job?
    pub fn holds(&self, job: &str) -> bool {
        self.job.as_deref() == Some(job) || self.also.iter().any(|p| p.job == job)
    }
}

impl Part {
    /// What this part shows on its page: its own choice, or the page's.
    pub fn shows_on(&self, page: &Page) -> Shows {
        self.shows.unwrap_or(page.shows)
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
    /// the whole job (no section, UX-29); else the first that opens it at
    /// all; else the first that holds it.
    pub fn place_of(&self, job: &str, at: Option<usize>) -> Option<usize> {
        if let Some((_, page)) = at.and_then(|n| self.item(n)) {
            if page.holds(job) {
                return at;
            }
        }
        let opens = self
            .items()
            .find(|(_, _, p)| p.job.as_deref() == Some(job) && p.section.is_none())
            .or_else(|| self.items().find(|(_, _, p)| p.job.as_deref() == Some(job)));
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
            if part.shows_on(page) == Shows::Section && part.section.is_none() {
                return Err(format!("{place} shows only a section of {}, but names no section.", part.job));
            }
        }
    }
    if let Some(unknown) = layout.home.iter().find(|id| !known.contains(&id.as_str())) {
        return Err(format!("The layout {name} shows \"{unknown}\" on its first page, which is not a job here."));
    }
    if let Some(unknown) = layout.hidden.iter().find(|id| !known.contains(&id.as_str())) {
        return Err(format!("The layout {name} hides \"{unknown}\", which is not a job here."));
    }
    if let Some(skin) = layout.skin.as_deref().filter(|skin| !SKINS.contains(skin)) {
        return Err(format!("The layout {name} asks for the skin \"{skin}\"; the skins are {}.", quoted(SKINS)));
    }
    if let Some(key) = layout.words.keys().find(|key| !key.split_once('.').is_some_and(|(job, _)| known.contains(&job))) {
        return Err(format!("The layout {name} has a word for \"{key}\"; write it as <job>.<setting key>, for a job here."));
    }
    let reachable = layout.reachable();
    let missing: Vec<&str> = known.iter().copied().filter(|id| !reachable.contains(id) && !layout.hidden.iter().any(|h| h == id)).collect();
    if !missing.is_empty() {
        return Err(format!(
            "The layout {name} reaches no page for {}. Every layout reaches every job, or lists the ones it leaves out on purpose in \"hidden\": [...].",
            quoted(&missing)
        ));
    }
    Ok(())
}

/// `"a", "b" and "c"`.
fn quoted(ids: &[&str]) -> String {
    let words: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    match words.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => words.join(""),
    }
}

/// What a loaded job offers a layout to point at: its fields' keys and
/// the anchors its page draws.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    pub fields: Vec<String>,
    pub anchors: Vec<String>,
}

/// Every reference in a layout that the loaded jobs do not have, one
/// sentence each: a section that is not an anchor of its job's page (the
/// link would land nowhere), a field list naming no field of its job (the
/// part would show every field instead), and a word for a field its job
/// does not have (it would show nowhere). `offers` gives what a job
/// offers, or `None` for a job that is not built.
pub fn mistakes(layout: &Layout, offers: &dyn Fn(&str) -> Option<Offers>) -> Vec<String> {
    let name = &layout.id;
    let mut found = Vec::new();
    for (_, section, page) in layout.items() {
        for part in page.parts() {
            let place = format!("The layout {name}, \"{} › {}\"", section.label, page.label);
            let Some(offered) = offers(&part.job) else { continue };
            if let Some(anchor) = &part.section {
                if !offered.anchors.contains(anchor) {
                    found.push(format!("{place}: the {} page has no section \"{anchor}\", so the link lands at its top.", part.job));
                }
            }
            for key in part.fields.iter().filter(|key| !offered.fields.contains(key)) {
                found.push(format!("{place}: {} has no setting \"{key}\", so it is left out of that part.", part.job));
            }
        }
    }
    for key in layout.words.keys() {
        let Some((job, field)) = key.split_once('.') else { continue };
        if offers(job).is_some_and(|offered| !offered.fields.iter().any(|f| f == field)) {
            found.push(format!("The layout {name} has a word for \"{key}\", but {job} has no setting \"{field}\"."));
        }
    }
    for job in &layout.hidden {
        if layout.reachable().contains(&job.as_str()) {
            found.push(format!("The layout {name} hides \"{job}\", but its menu still reaches it."));
        }
    }
    found
}

/// The built-in layouts.
pub fn built_in(known: &[&str]) -> Result<Vec<Layout>, String> {
    BUILT_IN.iter().map(|(name, text)| parse(text, known).map_err(|e| format!("{name}.json: {e}"))).collect()
}

/// What reading an owner's layout file led to, with its sentence for the
/// owner: kept, replacing a layout, or skipped. The kind is the fact a page
/// acts on; the words are only shown (RQ-M5, RUN-20).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileNote {
    /// The file was used, in place of a built-in or an earlier layout.
    Replaces(String),
    /// The file was not used: it could not be read or did not check.
    Skipped(String),
}

impl FileNote {
    /// The sentence for the owner.
    pub fn says(&self) -> &str {
        match self {
            FileNote::Replaces(says) | FileNote::Skipped(says) => says,
        }
    }
}

/// The built-in layouts plus the owner's files (`(file name, text)`), each
/// checked. A file that fails is skipped, and the sentence saying why comes
/// back with the layouts, so one bad file never stops the admin pages. A
/// file whose id is a built-in one (or an earlier file's) replaces it, and
/// a sentence says so.
pub fn with_extra(mut layouts: Vec<Layout>, files: &[(String, String)], known: &[&str]) -> (Vec<Layout>, Vec<FileNote>) {
    let mut warnings = Vec::new();
    let built_in: Vec<String> = layouts.iter().map(|l| l.id.clone()).collect();
    let mut from_files: Vec<(String, String)> = Vec::new();
    for (file, text) in files {
        match parse(text, known) {
            Ok(extra) => {
                if let Some((_, earlier)) = from_files.iter().find(|(id, _)| *id == extra.id) {
                    warnings
                        .push(FileNote::Replaces(format!("The layout file {file} replaces the layout \"{}\" from {earlier}.", extra.id)));
                } else if built_in.contains(&extra.id) {
                    warnings.push(FileNote::Replaces(format!("The layout file {file} replaces the built-in layout \"{}\".", extra.id)));
                }
                from_files.retain(|(id, _)| *id != extra.id);
                from_files.push((extra.id.clone(), file.clone()));
                layouts.retain(|l| l.id != extra.id);
                layouts.push(extra);
            }
            Err(why) => warnings.push(FileNote::Skipped(format!("The layout file {file} was skipped: {why}"))),
        }
    }
    (layouts, warnings)
}

/// Is this layout one built into the program, unchanged?
pub fn is_built_in(layout: &Layout, known: &[&str]) -> bool {
    built_in(known).is_ok_and(|all| all.contains(layout))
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
    fn the_tabs_and_side_menu_layouts_name_their_skins_and_simple_keeps_wicks_look() {
        let layouts = built_in(&all_ids()).unwrap_or_default();
        let skins: Vec<(&str, Option<&str>)> = layouts.iter().map(|l| (l.id.as_str(), l.skin.as_deref())).collect();
        assert_eq!(skins, [("tabs", Some("blue-tabs")), ("sidebar", Some("dark-bar")), ("simple", None)]);
    }

    #[test]
    fn a_layout_asking_for_a_skin_nobody_drew_is_refused() {
        let mut layout = built_in(&all_ids()).unwrap_or_default().remove(0);
        layout.skin = Some("glitter".into());
        let refused = check(&layout, &all_ids());
        assert!(refused.as_ref().is_err_and(|why| why.contains("\"glitter\"") && why.contains("\"blue-tabs\"")), "{refused:?}");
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

    /// What each built job offers on the simulated board: its fields, and
    /// the anchors its page draws (with the owner's cards the server adds to
    /// the Admin access page, and the parts every job page has).
    fn simulated_offers() -> Vec<(String, Offers)> {
        let board = crate::simulated::Simulated::new();
        let mut concepts = crate::registry::built();
        let mut offers = Vec::new();
        for concept in &mut concepts {
            concept.probe(&|thing| board.has(thing));
            concept.adopt(&mut |way, look| board.look(way, look));
            concept.look(&mut |way, look| board.look(way, look));
            let mut drawn = concept.page();
            if concept.about().id == "admin-access" {
                let account = crate::jobs::admin_access::Account::default();
                drawn = wick_core::Node::column(vec![drawn, crate::jobs::admin_access::account_page(&account)]);
            }
            let mut anchors: Vec<String> = drawn.anchors().into_iter().map(str::to_string).collect();
            anchors.extend(wick_core::screen::SHARED_ANCHORS.iter().map(|a| a.to_string()));
            let fields = concept.fields().into_iter().map(|f| f.key).collect();
            offers.push((concept.about().id.to_string(), Offers { fields, anchors }));
        }
        offers
    }

    /// Every section a built-in layout links to is an anchor its job's page
    /// draws (or the link lands nowhere), every field list and word names a
    /// real field (or it would silently show nothing), and nothing hidden is
    /// in the menu: [`mistakes`] finds none.
    #[test]
    fn the_built_in_layouts_have_no_mistakes() {
        let offers = simulated_offers();
        let find = |job: &str| offers.iter().find(|(id, _)| id == job).map(|(_, o)| o.clone());
        let mut found = Vec::new();
        for layout in built_in(&all_ids()).unwrap_or_default() {
            found.extend(mistakes(&layout, &find));
        }
        assert!(found.is_empty(), "{} mistakes:\n{}", found.len(), found.join("\n"));
    }

    #[test]
    fn a_wrong_section_field_or_word_in_an_owners_layout_is_reported() {
        let text = r#"{"id":"bad","title":"Bad","frame":"simple","words":{"uplink.nothing":"Old name"},"sections":[{"label":"A","pages":[
            {"label":"D","job":"devices","section":"no-such-anchor","fields":["no_such_field"],"also":["road-map","uplink"]}]}]}"#;
        let layout = parse(text, &KNOWN).unwrap_or_else(|e| panic!("{e}"));
        let offers = |job: &str| Some(Offers { fields: vec![format!("{job}-field")], anchors: vec!["status".into()] });
        let found = mistakes(&layout, &offers);
        assert_eq!(found.len(), 3, "{found:#?}");
        assert!(found[0].contains("no section \"no-such-anchor\""));
        assert!(found[1].contains("no setting \"no_such_field\""));
        assert!(found[2].contains("word for \"uplink.nothing\""));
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
        assert!(matches!(&warnings[0], FileNote::Skipped(says) if says.contains("grid.json")), "{warnings:?}");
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

    /// UX-29: a job's page opened plainly belongs to the item that opens the
    /// whole job, not to one that opens a section of it ("Hardening presets").
    #[test]
    fn a_page_opened_plainly_belongs_to_the_item_for_the_whole_job() {
        let layouts = built_in(&all_ids()).unwrap_or_default();
        let simple = layouts.iter().find(|l| l.id == "simple").unwrap_or(&layouts[0]);
        let place = simple.place_of("gatekeeper", None).and_then(|n| simple.item(n)).map(|(_, p)| p.label.as_str());
        assert_eq!(place, Some("Gatekeeper (firewall)"));
    }

    #[test]
    fn a_layout_may_hide_jobs_on_purpose_and_a_missing_job_is_named_with_every_other() {
        let one = r#"{"id":"kiosk","title":"Kiosk","frame":"simple","sections":[{"label":"A","pages":[{"label":"D","job":"devices"}]}]}"#;
        let refused = parse(one, &KNOWN).err().unwrap_or_default();
        assert!(refused.contains("\"road-map\" and \"uplink\"") && refused.contains("\"hidden\""), "{refused}");
        let hiding = one.replace("\"sections\"", "\"hidden\":[\"road-map\",\"uplink\"],\"sections\"");
        let kiosk = parse(&hiding, &KNOWN);
        assert!(kiosk.as_ref().is_ok_and(|l| l.hidden == ["road-map", "uplink"]), "{kiosk:?}");
        let unknown = one.replace("\"sections\"", "\"hidden\":[\"road-map\",\"uplink\",\"fax\"],\"sections\"");
        assert!(parse(&unknown, &KNOWN).is_err_and(|e| e.contains("hides \"fax\"")));
    }

    #[test]
    fn a_hidden_job_the_menu_still_reaches_is_reported() {
        let text = r#"{"id":"x","title":"X","frame":"simple","hidden":["uplink"],"sections":[{"label":"A","pages":[{"label":"D","job":"devices","also":["road-map","uplink"]}]}]}"#;
        let layout = parse(text, &KNOWN).unwrap_or_else(|e| panic!("{e}"));
        let found = mistakes(&layout, &|_| Some(Offers::default()));
        assert!(found.iter().any(|m| m.contains("hides \"uplink\", but its menu still reaches it")), "{found:?}");
    }

    #[test]
    fn an_owners_file_that_replaces_a_built_in_layout_says_so() {
        let good = r#"{"id":"tabs","title":"Mine","frame":"simple","sections":[{"label":"A","pages":[{"label":"D","job":"devices","also":["road-map","uplink"]}]}]}"#;
        let built = vec![parse(good, &KNOWN).unwrap_or_else(|e| panic!("{e}"))];
        let files = vec![("mine.json".to_string(), good.replace("Mine", "Mine too"))];
        let (layouts, warnings) = with_extra(built, &files, &KNOWN);
        assert_eq!(layouts.len(), 1);
        assert_eq!(warnings, [FileNote::Replaces("The layout file mine.json replaces the built-in layout \"tabs\".".into())]);
    }

    #[test]
    fn a_part_may_show_only_its_section_and_must_then_name_one() {
        let text = r#"{"id":"x","title":"X","frame":"simple","sections":[{"label":"A","pages":[
            {"label":"D","job":"devices","also":["road-map",{"job":"uplink","label":"Look","section":"kind","shows":"section"}]}]}]}"#;
        let layout = parse(text, &KNOWN).unwrap_or_else(|e| panic!("{e}"));
        let page = &layout.sections[0].pages[0];
        assert_eq!(page.parts()[2].shows_on(page), Shows::Section);
        assert_eq!(page.parts()[0].shows_on(page), Shows::Settings);
        let without = text.replace(r#""section":"kind","#, "");
        assert!(parse(&without, &KNOWN).is_err_and(|e| e.contains("names no section")));
    }
}
