//! What a link, a button or a form on a page does when it is used.
//!
//! Pages are data (see [`crate::node`]). A link or button does not hold a web
//! address: it holds an [`Action`], and each renderer decides what that means
//! for it. The HTML renderer turns `Open` into a link and `Apply` into a small
//! form that posts to the server; a terminal renderer could turn them into
//! keys. That keeps concepts free of URLs.

use serde::Serialize;

/// One thing a person can do from a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Action {
    /// Go to a concept's page.
    Open { concept: String },
    /// Send a concept's settings form: check the changes and make a plan.
    Propose { concept: String },
    /// Show a plan again (an agent's plan waiting for the owner, say).
    OpenPlan { plan: String },
    /// Run a plan that was shown (only in apply mode).
    Apply { plan: String },
    /// The owner approves an agent's high-impact plan, which then runs.
    Approve { plan: String },
    /// Keep the change that was just applied.
    Keep,
    /// Undo the change that was just applied, now.
    Undo,
}

impl Action {
    pub fn open(concept: &str) -> Action {
        Action::Open { concept: concept.to_string() }
    }
}
