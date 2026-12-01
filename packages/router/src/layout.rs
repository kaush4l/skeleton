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
//! A layout says nothing about behaviour: sections, labels, order, and which
//! frame shape draws them. A new layout is a new JSON file (in
//! `packages/router/layouts/`, or `<settings folder>/layouts/`), no Rust.
//! Every layout must list every job, built or planned, and nothing else;
//! [`check`] refuses one that does not.
//!
//! Because the tabs and sidebar layouts follow DD-WRT and OpenWrt, they also
//! tell a not-yet-built page where those products keep the same job
//! ([`elsewhere`]).

use serde::Deserialize;

/// The built-in layouts, built into the program.
const BUILT_IN: &[(&str, &str)] = &[
    ("tabs", include_str!("../layouts/tabs.json")),
    ("sidebar", include_str!("../layouts/sidebar.json")),
    ("simple", include_str!("../layouts/simple.json")),
];

/// The most a layout file may be.
pub const LONGEST_LAYOUT: u64 = 256 * 1024;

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
/// page) or says why that item is not planned (`not_planned`), never both.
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
    /// Other jobs the old page also held, in the order it showed them.
    #[serde(default)]
    pub also: Vec<String>,
    /// Why this old menu item has no job here (from docs/parity.md).
    #[serde(default)]
    pub not_planned: Option<String>,
}

impl Layout {
    /// The section a job is in (its first one), for opening the right tab.
    pub fn section_of(&self, job: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.pages.iter().any(|p| p.job.as_deref() == Some(job)))
    }

    /// Every menu item, numbered in order (the number is the item's address
    /// for "not planned" pages).
    pub fn items(&self) -> impl Iterator<Item = (usize, &Section, &Page)> {
        self.sections.iter().flat_map(|s| s.pages.iter().map(move |p| (s, p))).enumerate().map(|(n, (s, p))| (n, s, p))
    }
}

/// Read one layout from JSON and check it against the known jobs.
pub fn parse(text: &str, known: &[&str]) -> Result<Layout, String> {
    let layout: Layout = serde_json::from_str(text).map_err(|e| format!("The layout could not be read: {e}."))?;
    check(&layout, known)?;
    Ok(layout)
}

/// Every known job listed, nothing unknown, a plain id.
pub fn check(layout: &Layout, known: &[&str]) -> Result<(), String> {
    if layout.id.is_empty() || !layout.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(format!("The layout id \"{}\" must be lower-case letters, digits and -.", layout.id));
    }
    for (_, section, page) in layout.items() {
        match (&page.job, &page.not_planned) {
            (Some(_), None) | (None, Some(_)) => {}
            _ => {
                let says = format!(
                    "The layout {} item \"{} › {}\" must name a job or say why it is not planned, not both.",
                    layout.id, section.label, page.label
                );
                return Err(says);
            }
        }
    }
    let listed: Vec<&str> =
        layout.items().flat_map(|(_, _, p)| p.job.iter().chain(p.also.iter()).map(String::as_str).collect::<Vec<_>>()).collect();
    if let Some(unknown) = listed.iter().find(|id| !known.contains(id)) {
        return Err(format!("The layout {} lists \"{unknown}\", which is not a job here.", layout.id));
    }
    if let Some(missing) = known.iter().find(|id| !listed.contains(id)) {
        return Err(format!("The layout {} does not list \"{missing}\"; every layout lists every job.", layout.id));
    }
    Ok(())
}

/// The built-in layouts.
pub fn built_in(known: &[&str]) -> Result<Vec<Layout>, String> {
    BUILT_IN.iter().map(|(name, text)| parse(text, known).map_err(|e| format!("{name}.json: {e}"))).collect()
}

/// Where the products the layouts follow keep this job:
/// `("DD-WRT", "Setup › Basic Setup")`.
pub fn elsewhere(layouts: &[Layout], job: &str) -> Vec<(String, String)> {
    let mut places = Vec::new();
    for layout in layouts {
        let Some(product) = &layout.follows else { continue };
        for (_, section, page) in layout.items() {
            let here = page.job.as_deref() == Some(job) || page.also.iter().any(|a| a == job);
            if here {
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
    fn every_built_in_layout_lists_every_job() {
        let layouts = built_in(&all_ids());
        assert!(layouts.as_ref().is_ok_and(|l| l.len() == 3), "{layouts:?}");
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
                let (Some(job), Some(anchor)) = (&page.job, &page.section) else { continue };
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
        assert!(missing.is_empty(), "{} links land nowhere:\n{}", missing.len(), missing.join("\n"));
    }

    #[test]
    fn a_layout_that_forgets_a_job_or_invents_one_is_refused() {
        let known = ["devices", "road-map"];
        let one = r#"{"id":"x","title":"X","frame":"simple","sections":[{"label":"A","pages":[{"job":"devices","label":"D"}]}]}"#;
        let both = one.replace(r#""label":"D""#, r#""label":"D","not_planned":"why""#);
        assert!(parse(&both, &known).is_err_and(|e| e.contains("not both")));
        assert!(parse(one, &known).is_err_and(|e| e.contains("does not list \"road-map\"")));
        let extra = one.replace("devices", "mystery");
        assert!(parse(&extra, &known).is_err_and(|e| e.contains("\"mystery\"")));
        let unknown_key = one.replace("\"title\"", "\"script\":\"x\",\"title\"");
        assert!(parse(&unknown_key, &known).is_err());
    }
}
