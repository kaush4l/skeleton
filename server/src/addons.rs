//! The add-ons: the parts of wickd a router can run without, each behind
//! its own Cargo feature (docs/addons.md says how to write one).
//!
//! In plain words: the shipped router image is the **base**, the family
//! Dashboard and the Control view (every setting, plan, keep and undo).
//! Everything else is an add-on: the Learn manual, the Developer console,
//! the household's Home view, the old products' skins, the DD-WRT import
//! and the MCP endpoint. An add-on that is not built is not here at all:
//! its routes are not registered, its nav pill is not drawn, and the
//! linker drops its code, so the binary is smaller.
//!
//! The seam is one value per add-on, an [`AddOn`]: its name, the view it
//! adds to the nav (if any) and one function that registers its routes.
//! `ADDONS` in main.rs (the top layer) lists the add-ons this build has,
//! picked by `#[cfg(feature)]`; main's tests check that the list, [`has`]
//! and [`View::built`] agree. Nothing else needs to know which add-ons
//! exist: the nav asks [`View::built`], a page's link asks [`has`].
//!
//! Expert terms: compile-time feature flags, a plugin registry, dead-code
//! elimination.

use actix_web::web;

use crate::roles::View;

/// One add-on: what it is called, the view it adds to the nav, and the
/// routes it serves.
#[derive(Clone, Copy, Debug)]
pub struct AddOn {
    /// Its Cargo feature's name.
    pub name: &'static str,
    /// The view whose pill it adds to the nav, or `None` when it adds
    /// routes only (the skins, the import, MCP).
    pub view: Option<View>,
    /// Registers its routes on the app.
    pub routes: fn(&mut web::ServiceConfig),
}

/// Every add-on's name and whether this build has it, from the Cargo
/// features alone, so any module may ask without naming the add-ons' own
/// modules.
const FEATURES: &[(&str, bool)] = &[
    ("learn", cfg!(feature = "learn")),
    ("developer", cfg!(feature = "developer")),
    ("household", cfg!(feature = "household")),
    ("skins", cfg!(feature = "skins")),
    ("ddwrt-import", cfg!(feature = "ddwrt-import")),
    ("mcp", cfg!(feature = "mcp")),
];

/// Registers the routes of every add-on in `built` (main.rs's list). An
/// entry the features do not name, or whose view is not built, is a
/// mistake in that list: it is said on stderr and skipped, never served
/// half-made.
pub fn routes(config: &mut web::ServiceConfig, built: &[AddOn]) {
    for addon in built {
        if !has(addon.name) || addon.view.is_some_and(|v| !v.built()) {
            eprintln!("wickd: the add-on {} is listed but its feature is off; it is not served", addon.name);
            continue;
        }
        (addon.routes)(config);
    }
}

/// Is the add-on called `name` built?
pub fn has(name: &str) -> bool {
    FEATURES.iter().any(|(n, on)| *n == name && *on)
}
