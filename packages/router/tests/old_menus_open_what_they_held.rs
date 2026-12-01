//! An old menu item opens what the old page held, not more.
//!
//! DD-WRT's Security › Firewall is one form of fieldsets (Firewall
//! Protection, Block WAN Requests). Opening the Gatekeeper's whole page
//! instead put its state cards (is it on, what listens, the zones, the
//! running rules) before its settings, a page many times longer (the look
//! record, K-12). The item is a place page: the Gatekeeper's settings that
//! page showed, in its order, each part with a link to the whole page.

use wick_core::FieldKind;
use wick_router::layout::{self, Shows};
use wick_router::registry;

#[test]
fn tabs_security_firewall_shows_the_gatekeepers_settings_not_its_whole_page() {
    let jobs = registry::built();
    let known: Vec<&str> = jobs.iter().map(|c| c.about().id).collect();
    let layouts = layout::built_in(&known).unwrap_or_default();
    let tabs = layouts.iter().find(|l| l.id == "tabs");
    let firewall = tabs.and_then(|l| l.items().find(|(_, s, p)| s.label == "Security" && p.label == "Firewall")).map(|(_, _, p)| p);
    let Some(firewall) = firewall else { panic!("the Tabs layout has Security › Firewall") };
    assert!(firewall.is_place(), "Firewall is a place page, not a link to the Gatekeeper's whole page");
    let parts = firewall.parts();
    assert!(parts.iter().all(|p| p.job == "gatekeeper" && p.shows_on(firewall) == Shows::Settings && !p.fields.is_empty()));
    let gatekeeper = jobs.iter().find(|c| c.about().id == "gatekeeper").map(|c| c.fields()).unwrap_or_default();
    for key in parts.iter().flat_map(|p| p.fields.iter()) {
        let field = gatekeeper.iter().find(|f| &f.key == key);
        assert!(field.is_some_and(|f| !matches!(f.kind, FieldKind::Lines { .. })), "{key} is one of the Gatekeeper's switches");
    }
    let shown: Vec<&str> = parts.iter().flat_map(|p| p.fields.iter().map(String::as_str)).collect();
    assert!(shown.contains(&"on") && shown.contains(&"answer_pings"), "SPI Firewall and Block Anonymous WAN Requests are there");
}
