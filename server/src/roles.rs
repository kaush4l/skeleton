//! The roles a login may have and the five views of the pages: which
//! view an address belongs to, and which role may see it. Below every
//! other part of the server (it names none of them), so the guard, the
//! frame and the pages all read it; the door and the views' own pages are
//! in `views.rs`, which explains them.

use actix_web::http::Method;

/// What a login may see and do. Only [`Role::Admin`] is given today; the
/// others wait for a way to log in as them (P-1).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A member of the household: Home and Learn, and no forms.
    Household,
    /// Reads the Dashboard, Learn and the Developer console; no forms.
    Developer,
    /// The owner's login: every view, every form.
    Admin,
}

/// One of the five views in the top nav, by depth: the glance, the
/// controls, the manual, then the household's and the developer's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The important numbers at a glance; nothing to set.
    Dashboard,
    /// Every setting and action, grouped by area (admin only).
    Control,
    /// The manual: the guide, the concepts, the lifecycle, the course.
    Learn,
    Home,
    Developer,
}

impl View {
    /// In the order the nav shows them.
    pub const ALL: [View; 5] = [View::Dashboard, View::Control, View::Learn, View::Home, View::Developer];

    /// The view's own page.
    pub fn path(self) -> &'static str {
        match self {
            View::Dashboard => "/live",
            View::Control => "/control",
            View::Learn => "/learn",
            View::Home => "/household",
            View::Developer => "/dev",
        }
    }

    /// Its word in the nav: at most nine letters, so a phone's tab holds it.
    pub fn label(self) -> &'static str {
        match self {
            View::Dashboard => "Dashboard",
            View::Control => "Control",
            View::Learn => "Learn",
            View::Home => "Home",
            View::Developer => "Developer",
        }
    }

    /// The sign a phone's tab draws over the word (`sign-<name>` in the
    /// stylesheet).
    pub fn sign(self) -> &'static str {
        match self {
            View::Dashboard => "live",
            View::Control => "status",
            View::Learn => "guide",
            View::Home => "home",
            View::Developer => "state",
        }
    }

    /// Is this view in this build? Dashboard and Control are the base;
    /// each other view is its add-on's (Cargo features, `addons.rs`).
    pub fn built(self) -> bool {
        match self {
            View::Dashboard | View::Control => true,
            View::Learn => cfg!(feature = "learn"),
            View::Home => cfg!(feature = "household"),
            View::Developer => cfg!(feature = "developer"),
        }
    }

    /// May `role` see this view?
    pub fn allows(self, role: Role) -> bool {
        match self {
            View::Dashboard | View::Developer => matches!(role, Role::Admin | Role::Developer),
            View::Home => matches!(role, Role::Admin | Role::Household),
            View::Learn => true,
            View::Control => role == Role::Admin,
        }
    }
}

/// Which view an address belongs to. Anything not named belongs to Control,
/// the strictest, so a page added later is kept from the other roles until
/// it is placed (deny by default).
pub fn view_of(path: &str) -> View {
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let under = |root: &str| path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'));
    if ["/live", "/api/live", "/graphs"].iter().any(|r| under(r)) {
        View::Dashboard
    } else if under("/household") {
        View::Home
    } else if ["/learn", "/guide", "/concepts", "/lifecycle"].iter().any(|r| under(r)) {
        View::Learn
    } else if ["/dev", "/state", "/api/state", "/api/jobs", "/api/wickd"].iter().any(|r| under(r)) {
        View::Developer
    } else {
        View::Control
    }
}

/// Addresses every login may use whatever its role: the files every page
/// loads, and logging out, the layout and theme picker.
fn for_every_login(path: &str) -> bool {
    matches!(path, "/style.css" | "/dash.css" | "/keep.js" | "/live.js" | "/login" | "/logout" | "/prefs") || path.starts_with("/skins/")
}

/// The views `role` may see, in the nav's order: only those this build
/// has (`addons.rs`), so a missing add-on never shows a dead pill.
pub fn shown_to(role: Option<Role>) -> impl Iterator<Item = View> {
    View::ALL.into_iter().filter(move |v| v.built() && role.is_some_and(|r| v.allows(r)))
}

/// Where the brand in the bar goes: the first view this role may see
/// that is not the manual (a household's brand goes Home, not to Learn).
pub fn home_of(role: Option<Role>) -> &'static str {
    shown_to(role).find(|v| *v != View::Learn).map_or("/", View::path)
}

/// May a login with `role` send this request? A view it may not see is
/// refused, and so is every form but logging out and the picker unless the
/// login is an admin's.
pub fn may(role: Role, method: &Method, path: &str) -> bool {
    if role == Role::Admin || for_every_login(path) {
        return true;
    }
    (method == Method::GET || method == Method::HEAD) && view_of(path).allows(role)
}

/// Where each part of the other views reads more, in the Learn view.
pub const LEARN_DASHBOARD: &str = "/learn#section-dashboard";
pub const LEARN_CONTROL: &str = "/learn#section-control";
pub const LEARN_HOME: &str = "/learn#section-home";

/// The one "Learn more" line a page of another view keeps in place of
/// its explanations.
/// Without the Learn add-on there is nowhere to go, so it says nothing.
pub fn learn_more(to: &str) -> wick_core::Node<wick_core::Action> {
    if !View::Learn.built() {
        return wick_core::Node::Markdown { text: String::new() };
    }
    wick_core::Node::Markdown { text: format!("[Learn more]({to})\n") }
}

/// The Learn view's own nav, drawn at the top of each of its pages.
pub fn learn_nav() -> wick_core::Node<wick_core::Action> {
    let links = [
        ("Learn", "/learn"),
        ("Best setup", "/learn#section-best-setup"),
        ("Glossary", "/guide/glossary"),
        ("Concepts", "/concepts"),
        ("How a change happens", "/lifecycle"),
        ("The state", "/guide/the-state"),
        ("Course", "/guide/course"),
        ("Moving from DD-WRT", "/guide/moving-from-dd-wrt"),
    ];
    let text = links.iter().map(|(label, to)| format!("[{label}]({to})")).collect::<Vec<_>>().join(" · ");
    wick_core::Node::Markdown { text: format!("{text}\n") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_belongs_to_one_view_and_unknown_ones_to_control() {
        assert_eq!(view_of("/live"), View::Dashboard);
        assert_eq!(view_of("/api/live"), View::Dashboard);
        assert_eq!(view_of("/household"), View::Home);
        assert_eq!(view_of("/state/leases?x=1"), View::Developer);
        assert_eq!(view_of("/guide/glossary"), View::Learn);
        assert_eq!(view_of("/concepts"), View::Learn);
        assert_eq!(view_of("/learn"), View::Learn);
        assert_eq!(view_of("/statement"), View::Control, "a prefix is not a folder");
        assert_eq!(view_of("/c/blocklist"), View::Control);
        assert_eq!(view_of("/"), View::Control);
        assert_eq!(view_of("/something-new"), View::Control, "deny by default");
    }

    #[cfg(all(feature = "learn", feature = "household", feature = "developer"))]
    #[test]
    fn the_admin_sees_every_view_and_the_others_only_theirs() {
        assert_eq!(shown_to(Some(Role::Admin)).count(), 5);
        assert_eq!(shown_to(Some(Role::Household)).collect::<Vec<_>>(), [View::Learn, View::Home]);
        assert_eq!(shown_to(Some(Role::Developer)).collect::<Vec<_>>(), [View::Dashboard, View::Learn, View::Developer]);
        assert_eq!(shown_to(None).count(), 0, "no role, no view");
        assert_eq!(home_of(Some(Role::Household)), "/household");
        assert_eq!(home_of(Some(Role::Admin)), "/live");
    }

    #[test]
    fn only_an_admin_sends_forms_and_reaches_the_settings() {
        let get = Method::GET;
        assert!(may(Role::Admin, &Method::POST, "/c/blocklist"));
        assert!(!may(Role::Household, &get, "/c/blocklist"));
        assert!(!may(Role::Household, &Method::POST, "/c/access-rules"), "Pause is a plan the owner applies");
        assert!(may(Role::Household, &get, "/household") && !may(Role::Household, &get, "/live"));
        assert!(may(Role::Developer, &get, "/state") && !may(Role::Developer, &Method::POST, "/admin/password"));
        assert!(may(Role::Household, &Method::POST, "/logout"), "anyone may log out");
        assert!(may(Role::Household, &get, "/guide/glossary") && may(Role::Developer, &get, "/learn"), "Learn is open to every login");
        assert!(!may(Role::Developer, &get, "/control"), "Control is the admin's");
    }

    #[test]
    fn each_label_fits_a_phones_tab() {
        for view in View::ALL {
            assert!(view.label().chars().count() <= 9, "{view:?}");
        }
    }
}
