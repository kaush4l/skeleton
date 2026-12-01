//! What a link, a button or a form on a page does when it is used.
//!
//! Pages are data (see [`crate::node`]). A link or button does not hold a web
//! address: it holds an [`Action`], and each renderer decides what that means
//! for it. The HTML renderer turns `Open` into a link and `Apply` into a small
//! form that posts to the server; a terminal renderer could turn them into
//! keys. That keeps jobs free of URLs.

use serde::Serialize;

/// One thing a person can do from a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Action {
    /// Go to a job's page.
    Open { job: String },
    /// Go to one section of a job's page (`fixed` on the Address pool): a
    /// fixed word from the code, the same as the page's anchor.
    OpenSection { job: String, section: String },
    /// Move to a section of the page being read (`learn`), without asking
    /// the server again: the "On this page" links under a job's title.
    ToSection { section: String },
    /// Move to one setting's input on the page being read, by the field's
    /// key: the "at <setting>" link beside a problem. Nothing is sent, so
    /// what the owner typed stays in the form.
    ToField { key: String },
    /// Send a job's settings form: check the changes and make a plan.
    Propose { job: String },
    /// Show a plan again (an agent's plan waiting for the owner, say).
    OpenPlan { plan: String },
    /// Run a plan that was shown (only in apply mode).
    Apply { plan: String },
    /// The owner approves an agent's high-impact plan, which then runs.
    Approve { plan: String },
    /// The owner turns down an agent's waiting plan: it is dropped and
    /// journaled, and nothing runs (round-3 UI3-06).
    Decline { plan: String },
    /// Keep the change that was just applied.
    Keep,
    /// Undo the change that was just applied, now.
    Undo,
    /// Something only the logged-in owner may do to wickd's own admin
    /// surface, outside any job's plan: change the admin password, make or
    /// revoke an MCP token, sign out everywhere (`act` names which). Never
    /// offered to an agent; the server checks the password again where it
    /// matters.
    Admin { act: String },
    /// Open a job's page with one line suggested for one of its list
    /// settings, for the owner to read, check and apply like any change
    /// ("pause this device" on the Devices page opens Access rules with the
    /// device's line added). Nothing changes until the owner sends the form:
    /// one job never changes another job's settings.
    Suggest { job: String, key: String, line: String },
}

impl Action {
    pub fn open(job: &str) -> Action {
        Action::Open { job: job.to_string() }
    }

    /// Open `job` with `line` suggested for its list setting `key`.
    pub fn suggest(job: &str, key: &str, line: &str) -> Action {
        Action::Suggest { job: job.to_string(), key: key.to_string(), line: line.to_string() }
    }

    /// Move to the section `section` of the page being read.
    pub fn to_section(section: &str) -> Action {
        Action::ToSection { section: section.to_string() }
    }
}
