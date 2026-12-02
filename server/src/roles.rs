//! The roles a login may have and the four views of the pages: which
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
    /// A member of the household: Home only, and no forms.
    Household,
    /// Reads the Dashboard and the Developer console; no forms.
    Developer,
    /// The owner's login: every view, every form.
    Admin,
}

/// One of the four views in the top nav.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Dashboard,
    Home,
    Developer,
    Admin,
}

impl View {
    /// In the order the nav shows them.
    pub const ALL: [View; 4] = [View::Dashboard, View::Home, View::Developer, View::Admin];

    /// The view's own page.
    pub fn path(self) -> &'static str {
        match self {
            View::Dashboard => "/live",
            View::Home => "/household",
            View::Developer => "/dev",
            View::Admin => "/",
        }
    }

    /// Its word in the nav: at most nine letters, so a phone's tab holds it.
    pub fn label(self) -> &'static str {
        match self {
            View::Dashboard => "Dashboard",
            View::Home => "Home",
            View::Developer => "Developer",
            View::Admin => "Admin",
        }
    }

    /// The sign a phone's tab draws over the word (`sign-<name>` in the
    /// stylesheet).
    pub fn sign(self) -> &'static str {
        match self {
            View::Dashboard => "live",
            View::Home => "home",
            View::Developer => "state",
            View::Admin => "status",
        }
    }

    /// May `role` see this view?
    pub fn allows(self, role: Role) -> bool {
        match self {
            View::Dashboard | View::Developer => matches!(role, Role::Admin | Role::Developer),
            View::Home => matches!(role, Role::Admin | Role::Household),
            View::Admin => role == Role::Admin,
        }
    }
}

/// Which view an address belongs to. Anything not named belongs to Admin,
/// the strictest, so a page added later is kept from the other roles until
/// it is placed (deny by default).
pub fn view_of(path: &str) -> View {
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let under = |root: &str| path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'));
    if ["/live", "/api/live", "/graphs"].iter().any(|r| under(r)) {
        View::Dashboard
    } else if under("/household") {
        View::Home
    } else if ["/dev", "/state", "/concepts", "/lifecycle", "/guide", "/api/state", "/api/jobs", "/api/wickd"].iter().any(|r| under(r)) {
        View::Developer
    } else {
        View::Admin
    }
}

/// Addresses every login may use whatever its role: the files every page
/// loads, and logging out, the layout and theme picker.
fn for_every_login(path: &str) -> bool {
    matches!(path, "/style.css" | "/keep.js" | "/live.js" | "/login" | "/logout" | "/prefs") || path.starts_with("/skins/")
}

/// The views `role` may see, in the nav's order.
pub fn shown_to(role: Option<Role>) -> impl Iterator<Item = View> {
    View::ALL.into_iter().filter(move |v| role.is_some_and(|r| v.allows(r)))
}

/// Where the brand in the bar goes: the first view this role may see.
pub fn home_of(role: Option<Role>) -> &'static str {
    shown_to(role).next().map_or("/", View::path)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_belongs_to_one_view_and_unknown_ones_to_admin() {
        assert_eq!(view_of("/live"), View::Dashboard);
        assert_eq!(view_of("/api/live"), View::Dashboard);
        assert_eq!(view_of("/household"), View::Home);
        assert_eq!(view_of("/state/leases?x=1"), View::Developer);
        assert_eq!(view_of("/guide/glossary"), View::Developer);
        assert_eq!(view_of("/statement"), View::Admin, "a prefix is not a folder");
        assert_eq!(view_of("/c/blocklist"), View::Admin);
        assert_eq!(view_of("/something-new"), View::Admin, "deny by default");
    }

    #[test]
    fn the_admin_sees_every_view_and_the_others_only_theirs() {
        assert_eq!(shown_to(Some(Role::Admin)).count(), 4);
        assert_eq!(shown_to(Some(Role::Household)).collect::<Vec<_>>(), [View::Home]);
        assert_eq!(shown_to(Some(Role::Developer)).collect::<Vec<_>>(), [View::Dashboard, View::Developer]);
        assert_eq!(shown_to(None).count(), 0, "no role, no view");
        assert_eq!(home_of(Some(Role::Household)), "/household");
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
    }

    #[test]
    fn each_label_fits_a_phones_tab() {
        for view in View::ALL {
            assert!(view.label().chars().count() <= 9, "{view:?}");
        }
    }
}
