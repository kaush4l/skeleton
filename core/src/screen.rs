//! The screens every job shares, built from the view tree.
//!
//! A job draws only its own facts ([`crate::Job::page`]). Everything around
//! them is the same for every job, so it is built once here:
//!
//! - [`job_screen`]: the title; how the job can be done (its ways, which
//!   one is active, what each needs and costs); the facts (with the numbers
//!   the job measures, [`metrics_card`], which the concept adds); the
//!   settings form (basic fields first, advanced ones and parameters
//!   below); every option explained ([`options_card`]: unit, default,
//!   range, what it does); what the active way may read and change on the
//!   machine (from its declaration, each change with its impact); what was
//!   read just now; and the job's chapter of the guide.
//! - [`proposal_screen`]: the problems, or the plan: each step's sentence,
//!   its impact and, under it, the exact commands and how they are undone;
//!   then what may be done with it ([`Offer`]: apply, approve, or why not).
//! - [`changes_card`]: what a plan changes, old to new: each setting
//!   ([`changed_fields`]) and each file it writes ([`file_changes`]), with
//!   every secret hidden.
//! - [`keep_banner`] and [`approval_banner`]: shown on every page while a
//!   change waits for Keep, or an agent's change waits for the owner;
//!   [`undone_banner`]: shown once after the keep window ran out and the
//!   change was undone, so nobody comes back to old settings without a word.
//! - [`lifecycle_screen`]: the whole flow, look to keep, for each stage
//!   which function in which file does it (the list itself is the server's,
//!   `server/src/places.rs`), and the server parameters in use.
//! - [`overview_screen`]: the first page, a status page: each chosen job's
//!   "now" card, what waits for the owner, every page by section, and the
//!   journal's newest lines.
//! - [`not_built_screen`] and [`message_screen`].
//!
//! These are plain functions from values to a [`Node`] tree, so they are
//! tested here and every renderer shows the same thing.

use serde::Serialize;

use crate::action::Action;
use crate::field::{Field, FieldKind, Level};
use crate::job::{About, Answer, Answers, Proposal, WayAbout, WayStatus};
use crate::keep::Stage;
use crate::metric::Metric;
use crate::node::{ColumnName, Node, Status, TextRole};
use crate::parameter::Parameter;
use crate::plan::{hide_secret_settings, setting_name, setting_of, Command, Impact, Plan, Step, HIDDEN};
use crate::reach::{Allow, Change};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// A job's page, in the order a visit needs it (UX-1): who it is and a row
/// of links to each part; then what it is doing now (the job's first card
/// of facts, and any warning before it); then the settings form; then the
/// numbers it measures. Everything else is reference, each part a shut fold
/// named by its heading: the job's other cards, how the job is done, every
/// option explained, its reach, what was read, and its guide. So the page
/// is a few screens long and the form is near its top; a part opens with a
/// click, or by itself when a link names an anchor inside it.
/// Each shared card starts with an anchor (`page-ways`, `page-settings`,
/// `page-reach`, `page-read`, `learn`), so the guide's contents can link to
/// a chapter (`/c/<job>#section-learn`) and the row can link to each part.
/// `state`: the rows of the state view this job reads and changes (the
/// server makes them, `server/src/state/page.rs`), a reference fold of its
/// own after its options; none, no fold.
pub fn job_screen(
    about: &About,
    ways: &[WayStatus],
    page: Node<Action>,
    fields: Vec<Field>,
    answers: &Answers,
    state: Vec<Node<Action>>,
) -> Node<Action> {
    let active = ways.iter().find(|w| w.active && w.missing.is_empty());
    let mut cards = Vec::new();
    let mut reference = Vec::new();
    match active {
        Some(_) => {
            let PageParts { lead, numbers, rest } = split_page(page);
            cards.extend(lead);
            if !fields.is_empty() {
                cards.push(Node::card(vec![
                    Node::anchor(SETTINGS_ANCHOR),
                    Node::heading("Change settings"),
                    Node::muted("Nothing runs yet. You will see the plan, with every command, before anything changes."),
                    Node::Form {
                        on_submit: Action::Propose { job: about.id.to_string() },
                        fields: fields.clone(),
                        submit: "Check and show the plan".into(),
                    },
                ]));
            }
            cards.extend(numbers);
            reference.extend(rest);
            reference.push(ways_card(ways));
        }
        None => {
            // What is missing is the page now: say it, and how to install it.
            cards.push(Node::card(vec![
                Node::badge("needs something", Status::Warning),
                Node::body("No way of doing this job can run on this machine yet: each needs something that is not installed (listed above). The rest of the router keeps working."),
            ]));
            cards.push(ways_card(ways));
        }
    }
    if !fields.is_empty() {
        reference.push(options_card(&fields, &[]));
    }
    if !state.is_empty() {
        let mut card = vec![Node::anchor(STATE_ANCHOR), Node::heading("Its state: what it reads and changes")];
        card.extend(state);
        reference.push(Node::card(card));
    }
    if let Some(way) = active {
        reference.push(declaration(&way.about));
    }
    reference.push(what_was_read(answers));
    if !about.guide.is_empty() {
        // The chapter itself is in the Learn view (`/guide/<job>`); the
        // page keeps one link to it.
        reference.push(Node::card(vec![
            Node::anchor(GUIDE_ANCHOR),
            Node::heading("Learn"),
            Node::Markdown { text: format!("[Learn more: the {} chapter](/guide/{})\n", about.title, about.id) },
        ]));
    }
    cards.extend(reference.into_iter().map(folded));
    let cards = Node::column(cards);
    let mut children = vec![header(about)];
    // "Change settings" lands on the form's first control, which a link to
    // a control's own id also focuses (P-4: the state first, the form one
    // tap away).
    let first = fields.iter().find(|f| f.level != Level::Advanced).or(fields.first()).map(|f| format!("{FIELD_ID_START}{}", f.key));
    children.extend(on_this_page(&cards).map(|row| aimed_at(row, first.as_deref())));
    children.push(cards);
    Node::column(children)
}

/// How a field's control is named on the page (`html::field`): a section
/// with this start is that control, so a link to it lands on it and
/// focuses it.
pub const FIELD_ID_START: &str = "f-";

/// The row of "On this page" with its link to the settings form aimed at
/// the form's first control, when there is one.
fn aimed_at(row: Node<Action>, control: Option<&str>) -> Node<Action> {
    let (Node::Row { gap, children }, Some(control)) = (&row, control) else { return row };
    let children = children
        .iter()
        .map(|child| match child {
            Node::Link { label, to: Action::ToSection { section } } if section == SETTINGS_ANCHOR => {
                Node::link(label, Action::to_section(control))
            }
            other => other.clone(),
        })
        .collect();
    Node::Row { gap: *gap, children }
}

/// A job's facts in three parts ([`split_page`]).
struct PageParts {
    /// Everything up to and including the first card with a heading (a
    /// warning before it stays with it).
    lead: Vec<Node<Action>>,
    /// The numbers it measures ([`metrics_card`], found by its anchor).
    numbers: Vec<Node<Action>>,
    /// The rest: reference.
    rest: Vec<Node<Action>>,
}

fn split_page(page: Node<Action>) -> PageParts {
    let mut flat = Vec::new();
    flatten(page, &mut flat);
    let (numbers, flat): (Vec<_>, Vec<_>) = flat.into_iter().partition(|n| n.anchors().first() == Some(&METRICS_ANCHOR));
    let lead_end = flat.iter().position(|n| heading_of(n).is_some()).map_or(flat.len(), |at| at + 1);
    let mut lead = flat;
    let rest = lead.split_off(lead_end);
    PageParts { lead, numbers, rest }
}

/// A column of cards, however deep, as the cards in it.
fn flatten(node: Node<Action>, into: &mut Vec<Node<Action>>) {
    match node {
        Node::Column { children, .. } => children.into_iter().for_each(|child| flatten(child, into)),
        other => into.push(other),
    }
}

/// A card's heading: its first heading, alone or in its first row.
fn heading_of(node: &Node<Action>) -> Option<&str> {
    let Node::Card { children } = node else { return None };
    children.iter().find_map(|child| match child {
        Node::Text { text, role: TextRole::Heading } => Some(text.as_str()),
        Node::Row { children, .. } => children.iter().find_map(|c| match c {
            Node::Text { text, role: TextRole::Heading } => Some(text.as_str()),
            _ => None,
        }),
        _ => None,
    })
}

/// A card as a shut fold named by its heading: the heading becomes the
/// fold's line, and the card, without it, is what opens. A fold inside the
/// card (every option's table) opens with the card. A card with no heading
/// stays a card.
fn folded(node: Node<Action>) -> Node<Action> {
    let Some(summary) = heading_of(&node).map(str::to_string) else { return node };
    let Node::Card { children } = node else { return node };
    let mut taken = false;
    let mut rest = Vec::new();
    for child in children {
        match child {
            Node::Text { role: TextRole::Heading, .. } if !taken => taken = true,
            Node::Row { gap, children } if !taken && children.iter().any(|c| matches!(c, Node::Text { role: TextRole::Heading, .. })) => {
                taken = true;
                let left: Vec<_> = children.into_iter().filter(|c| !matches!(c, Node::Text { role: TextRole::Heading, .. })).collect();
                if !left.is_empty() {
                    rest.push(Node::Row { gap, children: left });
                }
            }
            Node::Fold { children, .. } => rest.extend(children),
            other => rest.push(other),
        }
    }
    Node::Fold { summary, children: vec![Node::card(rest)] }
}

/// The anchor of the settings form on a job's page.
pub const SETTINGS_ANCHOR: &str = "page-settings";

/// The anchor of a job's state fold on its page.
pub const STATE_ANCHOR: &str = "page-state";

/// The anchor of a job's guide chapter on its page: the guide's contents
/// link to `/c/<job>#section-learn`.
pub const GUIDE_ANCHOR: &str = "learn";

/// The anchors every job's page has, whatever the job draws: a layout may
/// link to these too.
pub const SHARED_ANCHORS: &[&str] = &["page-ways", SETTINGS_ANCHOR, OPTIONS_ANCHOR, "page-reach", "page-read", GUIDE_ANCHOR];

/// The anchor of a job's metrics card ([`metrics_card`]).
pub const METRICS_ANCHOR: &str = "page-metrics";

/// The anchor of a job's options card ([`options_card`]).
pub const OPTIONS_ANCHOR: &str = "page-options";

/// The numbers a job measures now ([`crate::Job::metrics`]), as one card
/// with a compact grid. The concept puts it after the job's own facts, so
/// it is drawn from the same look as the page, never a second one.
pub fn metrics_card<M>(metrics: Vec<Metric>) -> Node<M> {
    Node::card(vec![
        Node::anchor(METRICS_ANCHOR),
        Node::heading("Numbers now"),
        Node::muted("Measured from what was read for the facts above. A number that could not be read says why, never zero."),
        Node::Metrics { items: metrics },
    ])
}

/// Every option of a job, as a card: what each does, its value now, its
/// default and what it may be, basic and advanced alike, folded under one
/// line so the page stays short. `fields` is the job's form as it is now
/// (the job's settings, its parameters, the way's own settings and
/// parameters); `other_ways` are the parameters of ways that are not doing
/// the job, by way title, shown at their defaults.
pub fn options_card<M>(fields: &[Field], other_ways: &[(&str, &[Parameter])]) -> Node<M> {
    let count = fields.len() + other_ways.iter().map(|(_, p)| p.len()).sum::<usize>();
    let noun = if count == 1 { "option" } else { "options" };
    Node::card(vec![
        Node::anchor(OPTIONS_ANCHOR),
        Node::heading("Every option"),
        Node::muted("Each setting this job has, from its code: what it does, its value now, its default and what it may be. Change them in the settings form."),
        Node::Fold { summary: format!("Show all {count} {noun}"), children: vec![options_table(fields, other_ways)] },
    ])
}

/// The options table: one row per option ([`options_card`]).
pub fn options_table<M>(fields: &[Field], other_ways: &[(&str, &[Parameter])]) -> Node<M> {
    let columns = vec![
        ColumnName::new("Option", "setting key"),
        ColumnName::new("What it does", "help"),
        ColumnName::new("Now", "current value"),
        ColumnName::new("Default", "default value"),
        ColumnName::new("May be", "type and range"),
        ColumnName::new("Where", "level"),
    ];
    let mut rows: Vec<Vec<Node<M>>> = fields.iter().map(|f| option_row(f, None)).collect();
    for (way, parameters) in other_ways {
        for parameter in *parameters {
            let field = parameter.field(parameter.default, Level::Advanced);
            rows.push(option_row(&field, Some(way)));
        }
    }
    Node::Table { columns, rows }
}

/// The most lines of a list setting the options table shows; the rest
/// are counted.
const LINES_SHOWN: usize = 3;

/// One option's row: its name and key, what it does (with its expert
/// term), its value now and its default (with the unit), what it may be,
/// and whether it is basic or advanced (and, for another way's own
/// parameter, which way).
fn option_row<M>(field: &Field, way: Option<&str>) -> Vec<Node<M>> {
    let unit = match &field.kind {
        FieldKind::Number { unit, .. } if !unit.is_empty() => format!(" {unit}"),
        _ => String::new(),
    };
    let now = match way {
        Some(_) => "not in use".to_string(),
        None => option_value(field, &field.value, &unit),
    };
    let default = field.default.as_deref().map_or_else(|| "none".to_string(), |d| option_value(field, d, &unit));
    let level = match (way, field.level) {
        (Some(way), _) => format!("advanced, only when {way} does the job"),
        (None, Level::Basic) => "basic".to_string(),
        (None, Level::Advanced) => "advanced".to_string(),
    };
    vec![
        Node::column(vec![Node::body(field.label.clone()), Node::muted(field.key.clone())]),
        Node::column(vec![Node::body(field.help.clone()), Node::muted(field.expert.clone())]),
        Node::body(now),
        Node::body(default),
        Node::body(may_be(&field.kind)),
        Node::badge(level, Status::Neutral),
    ]
}

/// A value of an option as a person reads it: a choice's words, a list's
/// first lines, a number with its unit; a secret never.
fn option_value(field: &Field, value: &str, unit: &str) -> String {
    match &field.kind {
        FieldKind::Secret { .. } => "secret, never shown".to_string(),
        FieldKind::Choice { options } => options.iter().find(|o| o.value == value).map_or(value.to_string(), |o| o.label.clone()),
        FieldKind::Lines { .. } => {
            let lines: Vec<&str> = value.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            match lines.len() {
                0 => "none".to_string(),
                n if n <= LINES_SHOWN => lines.join("; "),
                n => format!("{}; and {} more", lines[..LINES_SHOWN].join("; "), n - LINES_SHOWN),
            }
        }
        _ if value.is_empty() => "empty".to_string(),
        _ => format!("{value}{unit}"),
    }
}

/// What an option may be, from its kind: a range with its unit, the
/// choices, a length.
fn may_be(kind: &FieldKind) -> String {
    match kind {
        FieldKind::Text { max_len } => format!("text, at most {max_len} characters"),
        FieldKind::Secret { max_len } => format!("a secret, at most {max_len} characters"),
        FieldKind::Number { min, max, unit } => crate::field::number_words(*min, *max, unit),
        FieldKind::Choice { options } => {
            format!("one of: {}", options.iter().map(|o| o.label.as_str()).collect::<Vec<_>>().join(", "))
        }
        FieldKind::Toggle => "on or off".to_string(),
        FieldKind::Lines { example, max_lines } => {
            format!("one per line, at most {max_lines} lines of at most {} bytes, like: {example}", crate::field::LONGEST_LIST_LINE)
        }
    }
}

/// "On this page": one link per named section of a long page (an anchor
/// followed by a heading), so nobody scrolls through a whole page to find
/// one part. None for a page with fewer than two sections.
fn on_this_page(page: &Node<Action>) -> Option<Node<Action>> {
    // Several anchors before one heading (a menu item for each) lead to
    // one part of the page: it is named once, at the first (K-42). The
    // shut folds (the reference) are one chip, "More on this page", to the
    // first of them: a short row a thumb can read (UX-41).
    let parts: Vec<&Node<Action>> = match page {
        Node::Column { children, .. } => children.iter().collect(),
        other => vec![other],
    };
    let mut named: Vec<&str> = Vec::new();
    let mut links = vec![Node::muted(ON_THIS_PAGE)];
    let mut first_fold = None;
    for part in parts {
        if matches!(part, Node::Fold { .. }) {
            first_fold = first_fold.or_else(|| part.sections().first().map(|(id, _)| *id));
            continue;
        }
        for (id, heading) in part.sections() {
            if !named.iter().any(|seen| std::ptr::eq(*seen, heading)) {
                named.push(heading);
                links.push(Node::link(heading, Action::to_section(id)));
            }
        }
    }
    let shut = usize::from(first_fold.is_some());
    if let Some(id) = first_fold {
        links.push(Node::link(MORE_ON_THIS_PAGE, Action::to_section(id)));
    }
    (named.len() + shut >= 2).then(|| Node::row(links))
}

/// The chip that leads to a page's shut folds.
const MORE_ON_THIS_PAGE: &str = "More on this page";

/// What a plan page offers under the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Apply it; then Keep within this many seconds (the keep window).
    Apply { keep_seconds: u64 },
    /// An agent asked for it and it waits for the owner: approve and apply.
    Approve { keep_seconds: u64 },
    /// Apply is off, and why (another change in flight, a crash record...).
    Off(String),
    /// Apply is off because the router is in look-only (observe) mode: the
    /// owner may switch to apply mode from here, with a confirmation.
    Observe,
}

/// The owner's action that switches the router to apply mode (served by
/// wickd as `POST /admin/apply-mode`), and the one that switches back.
pub const APPLY_MODE_ACT: &str = "apply-mode";
pub const OBSERVE_MODE_ACT: &str = "observe-mode";

/// The form that switches the mode: one box to tick, so it is never done
/// by a stray press, and the button.
pub fn mode_switch_form(to_apply: bool) -> Node<Action> {
    let (act, says, button) = if to_apply {
        (
            APPLY_MODE_ACT,
            "I understand: applied plans change the router. Each change still waits for Keep and is undone if I don't keep it.",
            "Switch to apply mode",
        )
    } else {
        (OBSERVE_MODE_ACT, "I understand: plans will be made, but none will run until apply mode is back on.", "Switch to look-only mode")
    };
    Node::Form {
        on_submit: Action::Admin { act: act.into() },
        fields: vec![Field::new("confirm", says, "confirmation", "", FieldKind::Toggle, "off")],
        submit: button.into(),
    }
}

/// The reply to a settings change: problems, or the plan, and what may be
/// done with it.
pub fn proposal_screen(about: &About, proposal: &Proposal, plan_id: &str, offer: Offer) -> Node<Action> {
    let mut children = vec![Node::title(format!("Plan: {}", about.title))];
    if !proposal.is_ready() {
        children.push(problems_card(proposal));
        children.push(back_link(about));
        return Node::column(children);
    }
    let steps = &proposal.plan().steps;
    children.push(plan_summary(about, steps));
    // A plan of several steps is long: say where its button is (UX-35).
    if steps.len() > 1 && !matches!(offer, Offer::Off(_) | Offer::Observe) {
        children.push(Node::row(vec![
            Node::muted(format!("{} steps, then the button that runs them.", steps.len())),
            Node::link("Go to the button", Action::to_section(OFFER_ANCHOR)),
        ]));
    }
    if steps.is_empty() {
        children.push(Node::card(vec![
            Node::badge("nothing to run", Status::Ok),
            Node::body("Nothing on the machine needs to change. Applying only saves these settings."),
        ]));
    }
    if let Some(way) = proposal.way() {
        children.push(Node::muted(format!("Done by {}.", way.title)));
    }
    if !proposal.advanced_changes().is_empty() {
        children.push(Node::card(vec![
            Node::row(vec![Node::badge("high impact", Status::Warning), Node::heading("Changes advanced settings")]),
            Node::body(format!(
                "It changes {}: advanced settings, which decide how the job is done (its way) or the limits everything else is checked against (parameters and safety switches). An agent's change to them waits for the owner.",
                proposal.advanced_changes().join(", ")
            )),
        ]));
    }
    for (number, step) in steps.iter().enumerate() {
        children.push(step_card(number + 1, step));
    }
    children.push(offer_card(steps.is_empty(), plan_id, offer));
    children.push(back_link(about));
    Node::column(children)
}

/// The banner on every page while an applied change waits for Keep: one
/// line that floats (UX-26, UX-39): which change and how long is left, the
/// job's page, Keep and Undo now; then how long the keep window is and what
/// happens if nobody answers, said to screen readers (the line has no room
/// for it; the page draws the window as a bar that empties). It has no
/// heading, so it never comes before the page's own title in the heading
/// order.
pub fn keep_banner(seconds_left: u64, window: u64, title: &str, job: &str) -> Node<Action> {
    Node::card(vec![
        Node::row(vec![
            Node::body(format!("Keep the change to {title}? {seconds_left} s left")),
            Node::link(format!("Open {title}"), Action::open(job)),
            Node::button("Keep", Action::Keep, true),
            Node::button("Undo now", Action::Undo, false),
        ]),
        Node::muted(format!(
            "{KEEP_WINDOW_WORDS}{window} s. If nobody presses Keep before the time runs out, every step is undone and the machine goes back to how it was."
        )),
    ])
}

/// How the Keep banner says the window's length: the page reads the number
/// after these words to draw how much of the window is left.
pub const KEEP_WINDOW_WORDS: &str = "The keep window is ";

/// The banner shown once after a change was undone without anyone asking
/// (the keep window ran out, or wickd started again after a crash): which
/// change, when, why, and where to try again.
pub fn undone_banner(title: &str, job: &str, when: &str, why: &str) -> Node<Action> {
    Node::card(vec![
        Node::row(vec![Node::badge("change undone", Status::Warning), Node::body(format!("Your change to {title} was undone at {when}."))]),
        Node::body(format!("Why: {why}. The machine is back to how it was before, and the old settings stay.")),
        Node::row(vec![Node::link(format!("Try again on {title}"), Action::open(job))]),
    ])
}

/// The banner on every page while an agent's high-impact plan waits for the
/// owner: which agent (`who`, the MCP token's name) asks to change which
/// job. Approving applies it, with the usual time to keep or undo. Like the
/// keep banner it has no heading, so it never comes before the page's own
/// title in the heading order.
pub fn approval_banner(plan_id: &str, concept_title: &str, who: &str) -> Node<Action> {
    Node::card(vec![
        Node::row(vec![Node::badge("waiting for you", Status::Warning), Node::body(format!("{who} asks to change {concept_title}."))]),
        Node::body("It could cut someone off or open the router up, so it only runs if you approve it. Read the plan first."),
        Node::row(vec![
            Node::link("Read the plan", Action::OpenPlan { plan: plan_id.to_string() }),
            Node::button("Turn it down", Action::Decline { plan: plan_id.to_string() }, false),
        ]),
    ])
}

/// A card for settings that are saved but do nothing yet, because a switch
/// they depend on is off on the machine: the gatekeeper's rules (a country
/// block, a kill switch, a forward rule) while its table is not running
/// (docs/judging UI3-03), and another job's rules that need that table
/// (`FromWickd::needs_guard`), named by `which_rules`. `switch_title`
/// names what must run; `turn_on`
/// goes where it is turned on (the settings form below, on the job's own
/// page; the job's page, from a plan). Shown under a plan's title and
/// above the page of the job whose rules wait.
pub fn does_nothing_yet(switch_title: &str, which_rules: &str, turn_on: Action) -> Node<Action> {
    Node::card(vec![
        Node::row(vec![
            Node::badge("does nothing yet", Status::Warning),
            Node::body(format!("{switch_title} is not running on the machine, so {which_rules} do nothing until it runs.")),
        ]),
        Node::muted(
            "Saving keeps them, and they start working the moment it is on. Until then nothing is blocked, marked or logged by them.",
        ),
        Node::button(format!("Turn {switch_title} on"), turn_on, false),
    ])
}

/// What moving a job from one way to another means, above the plan's steps
/// (docs/judging UI3-11): what stops, what starts, and what you will
/// notice, from the steps' own words. A plan with no steps runs nothing:
/// the old way keeps running and only the saved settings change.
pub fn handover_card(from: &WayAbout, to: &WayAbout, steps: &[Step]) -> Node<Action> {
    let mut card = vec![Node::heading(format!("Moving this job from {} to {}", from.title, to.title))];
    if steps.is_empty() {
        card.push(Node::body(format!(
            "This plan runs nothing: {} keeps running as it is, and only the saved settings change to name {}.",
            from.title, to.title
        )));
    } else {
        card.push(Node::body(format!("What stops: {} no longer does this job; the steps below say what is turned off.", from.title)));
    }
    card.push(Node::body(format!("What starts: {}. {}", to.title, to.trade_off)));
    let notices: Vec<&str> = steps.iter().filter_map(|s| s.notice.as_deref()).collect();
    match notices.is_empty() {
        true => card.push(Node::body("What you will notice: no step says you will notice anything.")),
        false => card.push(Node::body(format!("What you will notice: {}", notices.join(" ")))),
    }
    Node::card(card)
}

/// The page of a job that is planned but not built yet. `elsewhere` pairs a
/// product with the menu where it keeps the same job:
/// `("DD-WRT", "Setup › Basic Setup")`.
pub fn not_built_screen(about: &About, elsewhere: &[(String, String)]) -> Node<Action> {
    let mut card = vec![
        Node::badge("not built yet", Status::Warning),
        Node::body("This job is planned but its code is not written yet, so this page cannot show or change anything."),
    ];
    if !elsewhere.is_empty() {
        card.push(Node::heading("Where other router software keeps it"));
        for (product, menu) in elsewhere {
            card.push(Node::body(format!("{product}: {menu}")));
        }
    }
    Node::column(vec![header(about), Node::card(card)])
}

/// The first page, a status page. `states` are the chosen jobs' "now"
/// cards, each with a link to its page; `waiting` says what waits for the
/// owner (a change to keep, an agent's plan); `sections` list every page,
/// by the layout's sections, each job once with its summary (a planned job
/// says it is not built yet); `recent` is the journal's newest lines,
/// newest first.
pub fn overview_screen(
    states: Vec<(About, Node<Action>)>,
    waiting: &[String],
    sections: &[(String, Vec<(About, bool)>)],
    recent: &[String],
) -> Node<Action> {
    let mut children = vec![Node::title("Status")];
    let mut pending = vec![Node::heading("Waiting for you")];
    if waiting.is_empty() {
        pending.push(Node::row(vec![
            Node::badge("nothing", Status::Ok),
            Node::body("No change waits for Keep, and no agent's plan waits for you."),
        ]));
    }
    for line in waiting {
        pending.push(Node::row(vec![Node::badge("waiting", Status::Warning), Node::body(line.clone())]));
    }
    children.push(Node::card(pending));
    for (about, state) in states {
        let mut card = vec![Node::row(vec![Node::link(about.title, Action::open(about.id)), Node::muted(about.summary)])];
        match state {
            Node::Card { children } => card.extend(children),
            other => card.push(other),
        }
        children.push(Node::card(card));
    }
    let mut every = vec![Node::heading("Every page")];
    for (section, concepts) in sections {
        every.push(Node::text(section.clone(), crate::node::TextRole::Muted));
        for (about, built) in concepts {
            let mut line = vec![Node::link(about.title, Action::open(about.id)), Node::body(about.summary)];
            if !*built {
                line.push(Node::badge("not built yet", Status::Neutral));
            }
            every.push(Node::row(line));
        }
    }
    children.push(Node::card(every));
    if !recent.is_empty() {
        children.push(Node::card(vec![Node::heading("Recent changes (the journal, newest first)"), Node::code(recent.join("\n"))]));
    }
    Node::column(children)
}

/// One setting a plan changes: its label, and its value before and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    pub label: String,
    pub before: String,
    pub after: String,
}

/// The settings that differ between the form before and after the change,
/// by label. A list shows the lines it gains and loses; a choice its
/// option's words; a secret never shows (its value is never in a field).
pub fn changed_fields(before: &[Field], after: &[Field]) -> Vec<Changed> {
    let mut changed = Vec::new();
    for new in after {
        let Some(old) = before.iter().find(|f| f.key == new.key) else { continue };
        if old.value == new.value || new.is_secret() || (new.empty_keeps && new.value.is_empty()) {
            continue;
        }
        let words = |field: &Field| match &field.kind {
            FieldKind::Choice { options } => {
                options.iter().find(|o| o.value == field.value).map_or(field.value.clone(), |o| o.label.clone())
            }
            _ if field.value.is_empty() => "(empty)".to_string(),
            _ => field.value.clone(),
        };
        if let FieldKind::Lines { .. } = new.kind {
            let (gone, added) = lines_changed(&old.value, &new.value);
            let list = |lines: &[String]| if lines.is_empty() { "(none)".to_string() } else { lines.join("; ") };
            changed.push(Changed {
                label: new.label.clone(),
                before: format!("lines taken out: {}", list(&gone)),
                after: format!("lines added: {}", list(&added)),
            });
        } else {
            changed.push(Changed { label: new.label.clone(), before: words(old), after: words(new) });
        }
    }
    changed
}

/// What one file a plan writes looks like before and after: the lines it
/// loses and the lines it gains (every secret hidden), or that the old
/// file was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    /// The file as it was, if this page read it: `None` when it was not.
    pub known: bool,
    pub gone: Vec<String>,
    pub added: Vec<String>,
}

/// The most changed lines one file shows; the rest are counted.
pub const MOST_CHANGED_LINES: usize = 60;

/// Each file the plan writes, compared with the file as it is now
/// (`before` gives the text this page read, or `None`). Lines are compared
/// as a list, not in order: a line that moved is not a change. The same as
/// [`file_changes_hiding`] with no secret values beyond the plan's own.
pub fn file_changes(plan: &Plan, before: &dyn Fn(&str) -> Option<String>) -> Vec<FileChange> {
    file_changes_hiding(plan, before, &[])
}

/// Each file the plan writes, compared with the file as it is now, with
/// every secret hidden on both sides, the old as well as the new (round-3
/// judging WB3-03, NW3-02; docs/standard.md E-02, F-06). A secret is
/// hidden when it is:
///
/// 1. any value the plan's commands mark secret (in any command, not only
///    this file's), or one of `also_hidden` (the job's secret settings,
///    old and new, which the server reads from its settings files);
/// 2. the value of a setting named like a secret, whatever the file
///    (`wpa_passphrase=`, `psk=`, `PrivateKey = `:
///    [`crate::plan::hide_secret_settings`]);
/// 3. in a file that holds a secret, the old value of a setting the new
///    file hides, or of a setting the new file no longer has (a removed
///    password line, or a waiting end's key).
///
/// When a hidden value changed, the setting shows as taken out and added
/// with "(hidden)", so the change itself is still seen.
pub fn file_changes_hiding(plan: &Plan, before: &dyn Fn(&str) -> Option<String>, also_hidden: &[String]) -> Vec<FileChange> {
    let secrets = secrets_of(plan, also_hidden);
    let hide = |text: &str| hide_secret_settings(&secrets.iter().fold(text.to_string(), |t, secret| t.replace(secret.as_str(), HIDDEN)));
    let mut files = Vec::new();
    for command in plan.steps.iter().flat_map(|s| &s.commands) {
        let Command::WriteFile { path, content, secrets: marked } = command else { continue };
        let Some(old) = before(path) else {
            files.push(FileChange { path: path.clone(), known: false, gone: Vec::new(), added: Vec::new() });
            continue;
        };
        let new = hide(content);
        let holds_a_secret = !marked.is_empty() || secrets.iter().any(|s| old.contains(s.as_str())) || new.contains(HIDDEN);
        let names = |text: &str, only_hidden: bool| -> Vec<String> {
            text.lines().filter(|l| !only_hidden || l.contains(HIDDEN)).filter_map(setting_of).map(setting_name).collect()
        };
        let (hidden_names, new_names) = (names(&new, true), names(&new, false));
        let old_shown: Vec<String> = old
            .lines()
            .map(|line| match setting_of(line) {
                Some(setting) if hidden_names.contains(&setting_name(setting)) => format!("{setting}{HIDDEN}"),
                Some(setting) if holds_a_secret && !new_names.contains(&setting_name(setting)) => format!("{setting}{HIDDEN}"),
                _ => hide(line),
            })
            .collect();
        let (mut gone, mut added) = lines_changed(&old_shown.join("\n"), &new);
        // A hidden value looks the same on both sides; say when it changed.
        for name in &hidden_names {
            let raw = |text: &str| {
                text.lines().filter(|l| setting_of(l).is_some_and(|s| setting_name(s) == *name)).map(str::to_string).collect::<Vec<_>>()
            };
            let (was, will) = (raw(&old), raw(content));
            if !was.is_empty() && was != will {
                let setting = was.first().and_then(|l| setting_of(l)).unwrap_or_default();
                gone.push(format!("{setting}{HIDDEN}"));
                added.push(format!("{setting}{HIDDEN} (new)"));
            }
        }
        files.push(FileChange { path: path.clone(), known: true, gone, added });
    }
    files
}

/// Every secret value to hide: what any command of the plan marks secret,
/// and `also_hidden`; longest first, so a secret that holds another is
/// hidden whole.
fn secrets_of(plan: &Plan, also_hidden: &[String]) -> Vec<String> {
    let marked = plan.steps.iter().flat_map(|s| s.commands.iter().chain(&s.undo)).flat_map(|c| match c {
        Command::Run { secrets, .. } | Command::WriteFile { secrets, .. } => secrets.clone(),
        Command::RemoveFile { .. } => Vec::new(),
    });
    let mut secrets: Vec<String> = marked.chain(also_hidden.iter().cloned()).filter(|s| !s.is_empty()).collect();
    secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    secrets.dedup();
    secrets
}

/// The lines `old` has and `new` lacks, and the other way round, each in
/// its file's order; a line that appears twice counts twice.
fn lines_changed(old: &str, new: &str) -> (Vec<String>, Vec<String>) {
    let mut left: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for line in new.lines() {
        *left.entry(line).or_default() += 1;
    }
    let mut gone = Vec::new();
    for line in old.lines() {
        match left.get_mut(line) {
            Some(count) if *count > 0 => *count -= 1,
            _ => gone.push(line.to_string()),
        }
    }
    let mut right: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for line in old.lines() {
        *right.entry(line).or_default() += 1;
    }
    let mut added = Vec::new();
    for line in new.lines() {
        match right.get_mut(line) {
            Some(count) if *count > 0 => *count -= 1,
            _ => added.push(line.to_string()),
        }
    }
    (gone, added)
}

/// "What changes": each setting old to new, then each file's lines taken
/// out (-) and added (+). Shown above the steps of a plan.
pub fn changes_card(settings: &[Changed], files: &[FileChange]) -> Node<Action> {
    let mut card = vec![Node::heading("What changes")];
    if settings.is_empty() && files.is_empty() {
        card.push(Node::muted("No setting on this page changes value, and no file is written."));
    }
    if !settings.is_empty() {
        let rows =
            settings.iter().map(|c| vec![Node::body(c.label.clone()), Node::code(c.before.clone()), Node::code(c.after.clone())]).collect();
        let columns = vec![
            ColumnName::new("setting", "field"),
            ColumnName::new("now", "old value").before(),
            ColumnName::new("after Apply", "new value").after(),
        ];
        card.push(Node::Table { columns, rows });
    }
    let unread: Vec<&str> = files.iter().filter(|f| !f.known).map(|f| f.path.as_str()).collect();
    if !unread.is_empty() {
        card.push(Node::muted(format!("Not read by this page, so the steps below show each whole: {}.", unread.join(", "))));
    }
    for file in files.iter().filter(|f| f.known) {
        if file.gone.is_empty() && file.added.is_empty() {
            card.push(Node::muted(format!("{}: written again, the same as now.", file.path)));
            continue;
        }
        let mut lines: Vec<String> =
            file.gone.iter().map(|l| format!("- {l}")).chain(file.added.iter().map(|l| format!("+ {l}"))).collect();
        let more = lines.len().saturating_sub(MOST_CHANGED_LINES);
        lines.truncate(MOST_CHANGED_LINES);
        if more > 0 {
            lines.push(format!("(and {more} more changed lines)"));
        }
        card.push(Node::muted(format!("{} (- taken out, + added):", file.path)));
        card.push(Node::code(lines.join("\n")));
    }
    Node::card(card)
}

/// Put a card under a screen's title (the plan's "What changes" above its
/// steps). A screen that is not a column gets the card after it.
pub fn under_title(screen: Node<Action>, card: Node<Action>) -> Node<Action> {
    match screen {
        Node::Column { gap, mut children } => {
            // After the title, and after the row of "On this page" when the
            // page has one: the way to every part stays in the first screen.
            let row = children.get(1).is_some_and(is_on_this_page);
            let at = usize::from(!children.is_empty()) + usize::from(row);
            children.insert(at, card);
            Node::Column { gap, children }
        }
        other => Node::column(vec![other, card]),
    }
}

/// Is this the row of links to a page's parts ([`on_this_page`])?
fn is_on_this_page(node: &Node<Action>) -> bool {
    matches!(node, Node::Row { children, .. } if matches!(children.first(), Some(Node::Text { text, .. }) if text == ON_THIS_PAGE))
}

/// The words before the row of links to a page's parts.
const ON_THIS_PAGE: &str = "On this page:";

/// A plain message: a refusal, a result, a failure.
pub fn message_screen(title: &str, says: &str, status: Status) -> Node<Action> {
    let word = match status {
        Status::Ok => "done",
        Status::Warning => "careful",
        Status::Problem => "not done",
        Status::Neutral => "note",
    };
    Node::column(vec![Node::title(title), Node::card(vec![Node::badge(word, status), Node::body(says)])])
}

/// One place in the code where a stage of the lifecycle happens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    pub stage: Stage,
    /// Who does it: "core", "server", "wireless-network (job)", "hostapd (way)".
    pub who: String,
    /// The function or method: `Way::plan`.
    pub code: String,
    /// The file, as `file!()` gives it.
    pub file: String,
}

impl Place {
    pub fn new(stage: Stage, who: &str, code: &str, file: &str) -> Place {
        Place { stage, who: who.to_string(), code: code.to_string(), file: file.to_string() }
    }
}

/// The whole lifecycle on one page. `places` lists where each stage happens
/// (core, the router package, the server, each job and its active way).
/// `now` is the stage a plan in flight has reached, if any. `parameters`
/// are the server parameters with the values in use.
pub fn lifecycle_screen(places: &[Place], now: Option<(Stage, String)>, parameters: &[(Parameter, i64)]) -> Node<Action> {
    let mut children = vec![
        Node::title("How a change happens"),
        Node::body("Every job follows the same six stages. Each card says what happens and which code does it, so you can follow a change through the whole program."),
    ];
    // The stages as a timeline (K-21): each one a step with its name, what
    // happens and the plan now at it; the code that does it is one shut
    // line, as is every parameter. Its anchor (`stage-…`) is what the
    // stylesheet draws the timeline by.
    for stage in Stage::ALL {
        let mut card = vec![Node::anchor(&format!("stage-{}", stage.name().to_lowercase().replace(' ', "-"))), Node::heading(stage.name())];
        if let Some((current, plan)) = &now {
            if *current == stage {
                card.push(Node::badge(format!("plan {plan} is here now"), Status::Warning));
            }
        }
        card.push(Node::body(stage.says()));
        let rows: Vec<Vec<Node<Action>>> = places
            .iter()
            .filter(|p| p.stage == stage)
            .map(|p| vec![Node::body(p.who.clone()), Node::code(p.code.clone()), Node::muted(p.file.clone())])
            .collect();
        if !rows.is_empty() {
            let columns = vec![ColumnName::new("who", "part"), ColumnName::new("what runs", "function"), ColumnName::new("where", "file")];
            let noun = if rows.len() == 1 { "place" } else { "places" };
            card.push(Node::Fold {
                summary: format!("The code that does it: {} {noun}", rows.len()),
                children: vec![Node::Table { columns, rows }],
            });
        }
        children.push(Node::card(card));
    }
    if !parameters.is_empty() {
        let rows: Vec<Vec<Node<Action>>> = parameters
            .iter()
            .map(|(p, value)| vec![Node::body(p.label), Node::code(p.key), Node::body(format!("{value} {}", p.unit)), Node::muted(p.help)])
            .collect();
        let columns = vec![
            ColumnName::new("parameter", "name"),
            ColumnName::new("key in wickd.json", "tuning key"),
            ColumnName::new("in use", "value"),
            ColumnName::new("what it does", "help"),
        ];
        children.push(Node::card(vec![
            Node::heading("Server parameters"),
            Node::muted("Set in wickd.json under \"tuning\" on the router; agents cannot change them."),
            Node::Fold {
                summary: format!("All {} parameters and the value in use", rows.len()),
                children: vec![Node::Table { columns, rows }],
            },
        ]));
    }
    Node::column(children)
}

/// A job page's head: its title, what it does in plain words, then the
/// expert's terms (program names, file formats) folded, so the first
/// line a family reads never names a tool.
fn header(about: &About) -> Node<Action> {
    Node::column(vec![
        Node::title(about.title),
        Node::body(about.summary),
        Node::Fold { summary: "Expert terms".into(), children: vec![Node::muted(about.expert)] },
    ])
}

fn back_link(about: &About) -> Node<Action> {
    Node::link(format!("Back to {}", about.title), Action::open(about.id))
}

/// How this job can be done: every way, its trade-off, what it needs, and
/// whether it is active or can run here.
fn ways_card(ways: &[WayStatus]) -> Node<Action> {
    let mut card = vec![Node::anchor("page-ways"), Node::heading("How this job is done")];
    if ways.len() > 1 {
        card.push(Node::muted(
            "One way does this job at a time: the one found running at first start (or the first that can run here). A way marked available is chosen under Way (Advanced details) and the job moves to it in one plan; a way marked not offered here is named below with why.",
        ));
    }
    for way in ways {
        let badge = match (way.active && way.missing.is_empty(), way.missing.is_empty()) {
            (true, _) => Node::badge("in use", Status::Ok),
            (false, true) if way.offered => Node::badge("available", Status::Neutral),
            (false, true) => Node::badge("not offered here", Status::Neutral),
            (false, false) => Node::badge("not installed here", Status::Warning),
        };
        card.push(Node::row(vec![Node::body(way.about.title), badge]));
        card.push(Node::muted(way.about.trade_off));
        for need in &way.missing {
            card.push(Node::row(vec![
                Node::body(format!("Needs {}: it {}. Install it with:", need.thing.shown(), need.why)),
                Node::code(need.install),
            ]));
        }
    }
    Node::card(card)
}

fn problems_card(proposal: &Proposal) -> Node<Action> {
    let mut card = vec![Node::heading("Problems: nothing can be applied until these are fixed")];
    for problem in proposal.problems() {
        let mut line = vec![Node::badge("problem", Status::Problem), Node::body(problem.says.clone())];
        if let Some(setting) = &problem.setting {
            line.push(Node::muted(format!("setting: {setting}")));
        }
        card.push(Node::row(line));
    }
    Node::card(card)
}

fn step_card(number: usize, step: &Step) -> Node<Action> {
    let impact = match step.impact() {
        Impact::Low => Node::badge("low impact", Status::Ok),
        Impact::High => Node::badge("high impact", Status::Warning),
    };
    let mut card = vec![Node::row(vec![Node::heading(format!("Step {number}: {}", step.says)), impact])];
    card.push(Node::muted(step.impact_words()));
    if let Some(notice) = &step.notice {
        card.push(Node::row(vec![Node::badge("you will notice", Status::Warning), Node::body(notice.clone())]));
    }
    // The commands and files are for an expert: folded, under one
    // summary that says how many (the plain words above say what it does).
    let mut advanced = well("Runs, in this order", shown_marked(step));
    let mut undo: Vec<String> = step.commands.iter().filter_map(put_back).collect();
    undo.extend(step.undo.iter().map(Command::shown));
    advanced.extend(well("Undo, if needed", if undo.is_empty() { "(nothing to undo)".to_string() } else { undo.join("\n\n") }));
    let count = step.commands.len();
    let summary = if count == 1 {
        "Advanced: the command it runs, and its undo".to_string()
    } else {
        format!("Advanced: the {count} commands it runs, and their undo")
    };
    card.push(Node::Fold { summary, children: advanced });
    Node::card(card)
}

/// A plan's first line, in plain words: how many steps, what a person
/// will notice, and that it can be undone (UX: summary before paths).
fn plan_summary(about: &About, steps: &[Step]) -> Node<Action> {
    let what = match steps.len() {
        0 => format!("Saves the settings of {}; nothing on the router changes.", about.title),
        1 => format!("One step changes {}: {}.", about.title, steps[0].says.trim_end_matches('.')),
        n => format!("{n} steps change {}.", about.title),
    };
    let noticed: Vec<&str> = steps.iter().filter_map(|s| s.notice.as_deref()).collect();
    let notice =
        if noticed.is_empty() { "You should not notice anything.".to_string() } else { format!("You will notice: {}", noticed.join(" ")) };
    let mut card = vec![Node::anchor("in-short"), Node::heading("In short"), Node::body(what), Node::body(notice)];
    if !steps.is_empty() {
        card.push(Node::muted("Every step is undone by itself unless you press Keep after Apply."));
    }
    Node::card(card)
}

/// The longest code a plan shows open, in lines: a longer one (a whole
/// file to write) is a shut fold that says how long it is (UX-35).
const LONGEST_OPEN_WELL: usize = 12;

/// Code under its name: open when short, a shut fold when long.
fn well(name: &str, code: String) -> Vec<Node<Action>> {
    let lines = code.lines().count();
    if lines > LONGEST_OPEN_WELL {
        vec![Node::Fold { summary: format!("{name}: {lines} lines"), children: vec![Node::code(code)] }]
    } else {
        vec![Node::muted(format!("{name}:")), Node::code(code)]
    }
}

/// The anchor of a plan's button card: the line at the top links to it.
const OFFER_ANCHOR: &str = "offer";

fn offer_card(save_only: bool, plan_id: &str, offer: Offer) -> Node<Action> {
    let plan = plan_id.to_string();
    let card = |mut children: Vec<Node<Action>>| {
        children.insert(0, Node::anchor(OFFER_ANCHOR));
        Node::card(children)
    };
    let keep_text = |seconds: u64| {
        format!("After Apply you have {seconds} seconds (the keep window) to press Keep. If you don't, every step is undone.")
    };
    match offer {
        Offer::Apply { .. } if save_only => card(vec![Node::button("Save these settings", Action::Apply { plan }, true)]),
        Offer::Apply { keep_seconds } => {
            card(vec![Node::body(keep_text(keep_seconds)), Node::button("Apply", Action::Apply { plan }, true)])
        }
        Offer::Approve { keep_seconds } => card(vec![
            Node::badge("waiting for you", Status::Warning),
            Node::body("An agent asked to apply this plan. It could cut someone off or open the router up, or it changes advanced settings, so it only runs if you approve it here."),
            Node::body(keep_text(keep_seconds)),
            Node::row(vec![
                Node::button("Approve and apply", Action::Approve { plan: plan.clone() }, true),
                Node::button("Turn it down", Action::Decline { plan }, false),
            ]),
        ]),
        Offer::Off(why) => card(vec![Node::badge("apply is off", Status::Warning), Node::body(why)]),
        Offer::Observe => card(vec![
            Node::badge("look-only mode", Status::Warning),
            Node::body("The router is in look-only mode (observe mode): plans are made, nothing changes. To run this plan, switch to apply mode, then press Apply here."),
            mode_switch_form(true),
        ]),
    }
}

/// "What this page may read and change on the machine", straight from the
/// active way's declaration, so the page documents the code behind it.
fn declaration(way: &WayAbout) -> Node<Action> {
    let list = |lines: Vec<String>| if lines.is_empty() { "(nothing)".to_string() } else { lines.join("\n") };
    Node::card(vec![
        Node::anchor("page-reach"),
        Node::heading("What this page may read and change on the machine"),
        Node::muted(format!(
            "Declared by the {} way in its code. Anything else is refused, by the server and again by the machine.",
            way.title
        )),
        Node::muted("Reads:"),
        Node::code(list(way.reads.iter().map(Allow::shown).collect())),
        Node::muted("Changes (only when a plan is applied), each with its impact:"),
        Node::code(list(way.changes.iter().map(Change::shown).collect())),
    ])
}

fn what_was_read(answers: &Answers) -> Node<Action> {
    let mut card = vec![Node::anchor("page-read"), Node::heading("What was read just now to draw this page")];
    for (look, answer) in answers.iter() {
        let badge = match answer {
            Answer::Text(_) => Node::badge("read", Status::Ok),
            Answer::NoSuchFile => Node::badge("no such file", Status::Neutral),
            Answer::Failed(_) => Node::badge("failed", Status::Problem),
        };
        card.push(Node::row(vec![Node::code(look.shown()), badge]));
        if let Answer::Failed(why) = answer {
            card.push(Node::muted(why.clone()));
        }
    }
    if answers.iter().next().is_none() {
        card.push(Node::muted("Nothing was read."));
    }
    Node::card(card)
}

/// A step's commands, each shown in full, and each one that may fail without
/// failing the step marked so.
fn shown_marked(step: &Step) -> String {
    let lines = step.commands.iter().enumerate().map(|(i, c)| {
        if step.may_fail(i) {
            format!("{}\n(if this fails, it is skipped and the rest go on)", c.shown())
        } else {
            c.shown()
        }
    });
    lines.collect::<Vec<_>>().join("\n\n")
}

/// The applier puts back every file a step overwrites or removes; say so
/// where the undo commands are listed.
fn put_back(command: &Command) -> Option<String> {
    match command {
        Command::WriteFile { path, .. } | Command::RemoveFile { path } => {
            Some(format!("put back the old {path} (or remove it, if there was none)"))
        }
        Command::Run { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::{Answer, Look};
    use crate::plan::{Plan, Problem};
    use crate::reach::{Need, Thing};

    const ABOUT: About = About::planned("test", "Test", "expert", "summary");
    const WAY: WayAbout = WayAbout {
        job: "test",
        id: "first",
        title: "First",
        trade_off: "fast but fragile",
        reads: &[],
        changes: &[
            Change::high(Allow::Program { program: "systemctl", args: &["restart", "*"] }, "restarts a service"),
            Change::high(Allow::File { path: "/etc/*.conf" }, "changes a service's settings"),
        ],
        needs: &[],
        source: file!(),
    };

    /// K-42: a card with several anchors before one heading (a menu item
    /// for each) is one part of the page, so "On this page" names it once,
    /// at its first anchor.
    #[test]
    fn on_this_page_names_a_heading_once_however_many_anchors_lead_to_it() {
        let page = Node::column(vec![
            Node::card(vec![
                Node::anchor("road"),
                Node::anchor("wan"),
                Node::anchor("dhcp"),
                Node::heading("The road to the internet now"),
            ]),
            Node::card(vec![Node::anchor("port"), Node::heading("The port")]),
        ]);
        let Some(Node::Row { children, .. }) = on_this_page(&page) else { panic!("two parts make a line") };
        let links: Vec<_> =
            children.iter().filter_map(|c| if let Node::Link { label, .. } = c { Some(label.as_str()) } else { None }).collect();
        assert_eq!(links, ["The road to the internet now", "The port"]);
    }

    fn ready() -> Proposal {
        let step = Step::new("Write the file")
            .run(Command::write_file("/etc/x.conf", "key=secret-value\n").hiding("secret-value"))
            .run(Command::program("systemctl", &["restart", "x"]))
            .undo(Command::program("systemctl", &["restart", "x"]))
            .notice("X drops for 5 s.");
        Proposal::from_way(WAY, "{}".into(), Plan::new(vec![step]))
    }

    fn text(node: &Node<Action>) -> String {
        node.labels().join("\n")
    }

    #[test]
    fn a_plan_shows_every_command_how_it_is_undone_and_its_impact() {
        let shown = text(&proposal_screen(&ABOUT, &ready(), "p-1", Offer::Apply { keep_seconds: 120 }));
        assert!(shown.contains("Step 1: Write the file"));
        assert!(shown.contains("systemctl restart x"));
        assert!(shown.contains("put back the old /etc/x.conf"));
        assert!(shown.contains("X drops for 5 s."));
        assert!(shown.contains("high impact"));
        assert!(shown.contains("Apply"));
    }

    /// UX-35: a long file in a plan is a shut fold that says its length,
    /// short code stays open, and a plan of several steps says where its
    /// button is, near its top.
    #[test]
    fn a_long_plan_folds_its_long_code_and_points_to_its_button() {
        let file: String = (1..=88).map(|n| format!("line {n}\n")).collect();
        let long = Step::new("Write the file").run(Command::write_file("/etc/x.conf", &file));
        let short = Step::new("Load it").run(Command::program("systemctl", &["restart", "x"]));
        let proposal = Proposal::from_way(WAY, "{}".into(), Plan::new(vec![long, short]));
        let page = proposal_screen(&ABOUT, &proposal, "p-1", Offer::Apply { keep_seconds: 90 });
        let shown = text(&page);
        assert!(shown.contains("Runs, in this order: 89 lines") || shown.contains("Runs, in this order: 90 lines"), "{shown}");
        assert!(shown.contains("Runs, in this order:\nsystemctl restart x"), "short code stays open: {shown}");
        assert!(shown.contains("2 steps, then the button that runs them.\nGo to the button"), "{shown}");
        assert!(page.anchors().contains(&OFFER_ANCHOR));
        let observe = text(&proposal_screen(&ABOUT, &proposal, "p-1", Offer::Off("observe mode".into())));
        assert!(!observe.contains("Go to the button"), "no button, no line");
    }

    #[test]
    fn the_plan_page_says_the_keep_window_in_use() {
        let shown = text(&proposal_screen(&ABOUT, &ready(), "p-1", Offer::Apply { keep_seconds: 120 }));
        assert!(shown.contains("120 seconds") && !shown.contains("90"));
    }

    #[test]
    fn an_agents_waiting_plan_offers_the_owner_approve() {
        let shown = text(&proposal_screen(&ABOUT, &ready(), "p-1", Offer::Approve { keep_seconds: 90 }));
        assert!(shown.contains("Approve and apply") && shown.contains("waiting for you"));
    }

    #[test]
    fn a_plan_never_shows_a_secret() {
        let shown = text(&proposal_screen(&ABOUT, &ready(), "p-1", Offer::Apply { keep_seconds: 120 }));
        assert!(!shown.contains("secret-value"));
        assert!(shown.contains("key=(hidden)"));
    }

    #[test]
    fn apply_is_replaced_by_the_reason_when_it_is_off() {
        let shown = text(&proposal_screen(&ABOUT, &ready(), "p-1", Offer::Off("wickd runs in observe mode.".into())));
        assert!(shown.contains("observe mode"));
        assert!(!shown.lines().any(|l| l == "Apply"));
    }

    #[test]
    fn problems_are_shown_and_nothing_can_be_applied() {
        let proposal = Proposal::new(String::new(), vec![Problem::about("channel", "Channel 14 is not allowed here.")], Plan::empty());
        let shown = text(&proposal_screen(&ABOUT, &proposal, "p-1", Offer::Apply { keep_seconds: 90 }));
        assert!(shown.contains("Channel 14 is not allowed here."));
        assert!(!shown.contains("Apply"));
    }

    #[test]
    fn a_failed_look_is_shown_with_its_reason() {
        let mut answers = Answers::new();
        answers.insert(Look::command("iw", &["dev"]), Answer::Failed("iw is not installed.".into()));
        let shown = text(&what_was_read(&answers));
        assert!(shown.contains("iw dev") && shown.contains("iw is not installed."));
    }

    #[test]
    fn the_ways_card_says_what_is_in_use_and_what_is_missing() {
        let need = Need { thing: Thing::Program("hostapd"), why: "runs the radio", install: "apt install hostapd" };
        let ways = vec![
            WayStatus { about: WAY, missing: vec![], active: true, hands_over: false, offered: false },
            WayStatus {
                about: WayAbout { id: "second", title: "Second", ..WAY },
                missing: vec![need],
                active: false,
                hands_over: false,
                offered: false,
            },
        ];
        let shown = text(&job_screen(&ABOUT, &ways, Node::body("facts"), Vec::new(), &Answers::new(), Vec::new()));
        assert!(shown.contains("in use") && shown.contains("fast but fragile"));
        assert!(shown.contains("not installed here") && shown.contains("apt install hostapd"));
        assert!(shown.contains("systemctl restart *  (high impact: restarts a service)"), "the declaration shows each change's impact");
    }

    /// UI3-02: an installed way the active one cannot hand the job to is
    /// not "available" (it cannot be chosen): it is "not offered here".
    #[test]
    fn a_way_that_cannot_be_chosen_is_badged_not_offered_here() {
        let third = WayAbout { id: "third", title: "Third", ..WAY };
        let second = WayAbout { id: "second", title: "Second", ..WAY };
        let ways = vec![
            WayStatus { about: WAY, missing: vec![], active: true, hands_over: true, offered: false },
            WayStatus { about: second, missing: vec![], active: false, hands_over: true, offered: true },
            WayStatus { about: third, missing: vec![], active: false, hands_over: false, offered: false },
        ];
        let Node::Card { children } = ways_card(&ways) else { panic!("not a card") };
        let rows: Vec<String> = children.iter().filter(|c| matches!(c, Node::Row { .. })).map(|r| r.labels().join(" | ")).collect();
        assert_eq!(rows[1..], ["Second | available".to_string(), "Third | not offered here".to_string()], "{rows:?}");
    }

    #[test]
    fn with_no_way_available_the_page_says_so_instead_of_breaking() {
        let need = Need { thing: Thing::Program("iw"), why: "reads the radio", install: "apt install iw" };
        let ways = vec![WayStatus { about: WAY, missing: vec![need], active: true, hands_over: false, offered: false }];
        let shown = text(&job_screen(&ABOUT, &ways, Node::body("facts"), Vec::new(), &Answers::new(), Vec::new()));
        assert!(shown.contains("needs something") && !shown.contains("facts"));
    }

    #[test]
    fn the_page_links_to_its_chapter_in_the_learn_view() {
        let about = About { guide: "# Wi-Fi\n\nA story.", ..ABOUT };
        let shown = text(&job_screen(&about, &[], Node::body("facts"), Vec::new(), &Answers::new(), Vec::new()));
        assert!(!shown.contains("A story.") && shown.contains(&format!("/guide/{}", about.id)), "{shown}");
    }

    #[test]
    fn the_lifecycle_shows_every_stage_where_a_plan_is_and_the_parameters() {
        let places = vec![Place::new(Stage::Keep, "core", "Keeper::handle", "core/src/keep.rs")];
        let shown = text(&lifecycle_screen(&places, Some((Stage::Keep, "p-7".into())), &[(crate::KEEP_WINDOW, 120)]));
        for stage in Stage::ALL {
            assert!(shown.contains(stage.name()));
        }
        assert!(shown.contains("plan p-7 is here now"));
        assert!(shown.contains("core/src/keep.rs"));
        assert!(shown.contains("120 seconds"));
    }

    #[test]
    fn a_planned_job_says_where_others_keep_it() {
        let shown = text(&not_built_screen(&ABOUT, &[("DD-WRT".into(), "Setup › Basic Setup".into())]));
        assert!(shown.contains("not built yet") && shown.contains("DD-WRT: Setup › Basic Setup"));
    }

    #[test]
    fn a_changed_setting_shows_its_old_and_new_value_and_a_choice_its_words() {
        let choice = |value: &str| {
            let options = vec![crate::field::Choice::new("149", "149 (5 GHz)"), crate::field::Choice::new("36", "36 (5 GHz)")];
            Field::new("channel", "Channel", "", "", FieldKind::Choice { options }, value)
        };
        let lines = |value: &str| Field::new("doors", "Doors", "", "", FieldKind::Lines { example: String::new(), max_lines: 9 }, value);
        let changed = changed_fields(&[choice("149"), lines("a\nb")], &[choice("36"), lines("b\nc")]);
        assert_eq!(changed[0], Changed { label: "Channel".into(), before: "149 (5 GHz)".into(), after: "36 (5 GHz)".into() });
        assert_eq!(changed[1].before, "lines taken out: a");
        assert_eq!(changed[1].after, "lines added: c");
        assert!(changed_fields(&[choice("36")], &[choice("36")]).is_empty());
    }

    /// K-37: a field whose help says "leave it empty to keep" what the
    /// machine has is not shown as changed to "(empty)" when it is emptied:
    /// nothing the person sees changes.
    #[test]
    fn an_emptied_field_that_keeps_what_is_there_is_no_change() {
        let name = |value: &str| Field::new("hostname", "The router's name", "", "", FieldKind::Text { max_len: 63 }, value);
        assert!(changed_fields(&[name("wick-board").empty_keeps()], &[name("").empty_keeps()]).is_empty());
        assert_eq!(changed_fields(&[name("wick-board")], &[name("")])[0].after, "(empty)");
    }

    #[test]
    fn a_file_change_lists_lines_taken_out_and_added() {
        let plan = Plan::new(vec![Step::new("Write").run(Command::write_file("/etc/x.conf", "a=1\nchannel=36\nb=2\n"))]);
        let files = file_changes(&plan, &|_| Some("a=1\nchannel=149\nb=2\n".to_string()));
        assert_eq!(files[0].gone, ["channel=149"]);
        assert_eq!(files[0].added, ["channel=36"]);
        let unread = file_changes(&plan, &|_| None);
        assert!(!unread[0].known);
    }

    #[test]
    fn an_old_password_never_shows_in_a_file_change() {
        let new = Command::write_file("/etc/x.conf", "ssid=Wick\nwpa_passphrase=new-secret\n").hiding("new-secret");
        let plan = Plan::new(vec![Step::new("Write").run(new)]);
        let files = file_changes(&plan, &|_| Some("ssid=Old\nwpa_passphrase=old-secret\n".to_string()));
        let shown = format!("{:?}", files);
        assert!(!shown.contains("old-secret") && !shown.contains("new-secret"), "{shown}");
        assert!(files[0].gone.contains(&"ssid=Old".to_string()));
        assert!(files[0].gone.iter().any(|l| l == "wpa_passphrase=(hidden)"), "a changed secret still shows that it changed: {shown}");
        let same = Command::write_file("/etc/x.conf", "wpa_passphrase=kept-secret\n").hiding("kept-secret");
        let unchanged = file_changes(&Plan::new(vec![Step::new("Write").run(same)]), &|_| Some("wpa_passphrase=kept-secret\n".to_string()));
        assert!(unchanged[0].gone.is_empty() && unchanged[0].added.is_empty());
    }

    /// Every way a secret could reach "What changes" (round-3 judging
    /// WB3-03, NW3-02): none of the secrets below may show, on either side.
    #[test]
    fn no_old_or_new_secret_ever_shows_in_a_file_change() {
        let shown = |plan: &Plan, old: &str, also: &[String]| format!("{:?}", file_changes_hiding(plan, &|_| Some(old.to_string()), also));
        let write =
            |path: &str, text: &str, secret: &str| Plan::new(vec![Step::new("Write").run(Command::write_file(path, text).hiding(secret))]);
        // Wi-Fi to Enterprise: the passphrase line goes away, a RADIUS secret comes.
        let enterprise =
            write("/etc/hostapd/wlp3s0.conf", "ssid=Home\nauth_server_shared_secret=radius-secret-16chars\n", "radius-secret-16chars");
        let seen = shown(&enterprise, "ssid=Home\nwpa_passphrase=old-wifi-password\n", &[]);
        assert!(!seen.contains("old-wifi-password") && !seen.contains("radius-secret"), "{seen}");
        assert!(seen.contains("wpa_passphrase=(hidden)"), "the removed setting still shows as removed: {seen}");
        // A waiting tunnel end: wg-quick's "Key = value", keys made on the machine.
        let end =
            write("/run/wick-tunnel/new-end.conf", "PrivateKey = bmV3LWtleQ\nPresharedKey = bmV3LXBzaw\nPublicKey = cHVi\n", "bmV3LWtleQ");
        let seen = shown(&end, "PrivateKey = b2xkLWtleQ\nPresharedKey = b2xkLXBzaw\nPublicKey = cHVi\n", &[]);
        assert!(!seen.contains("b2xkLWtleQ") && !seen.contains("b2xkLXBzaw") && !seen.contains("bmV3"), "{seen}");
        // A dynamic DNS address carrying its token, taken out of a file that holds a secret.
        let ddns = write("/etc/wick/hosting/ddns.conf", "user = \"me\"\npassword = \"new-token\"\n", "new-token");
        let seen = shown(&ddns, "url = \"https://dyn.example/update?token=old-ddns-token\"\n", &[]);
        assert!(!seen.contains("old-ddns-token"), "{seen}");
        // An open Wi-Fi uplink after a protected one: the new file holds no secret at all.
        let open =
            Plan::new(vec![Step::new("Write")
                .run(Command::write_file("/etc/NetworkManager/system-connections/up.nmconnection", "[wifi]\nssid=Cafe\n"))]);
        let seen = shown(&open, "[wifi]\nssid=Cafe\n[wifi-security]\nkey-mgmt=wpa-psk\npsk=old-cafe-password\n", &[]);
        assert!(!seen.contains("old-cafe-password"), "{seen}");
        // A secret the job keeps in its settings, in a line named like nothing secret.
        let plain = Plan::new(vec![Step::new("Write").run(Command::write_file("/etc/x.conf", "login=me\n"))]);
        let seen = shown(&plain, "login=me\nextra=settings-held-secret\n", &["settings-held-secret".to_string()]);
        assert!(!seen.contains("settings-held-secret"), "{seen}");
        // What is not secret still shows plainly.
        let channel = Plan::new(vec![Step::new("Write").run(Command::write_file("/etc/x.conf", "channel=36\n"))]);
        assert!(shown(&channel, "channel=149\n", &[]).contains("channel=149"));
    }

    #[test]
    fn the_changes_card_cuts_a_long_list_and_counts_the_rest() {
        let file = FileChange {
            path: "/etc/hosts".into(),
            known: true,
            gone: Vec::new(),
            added: (0..100).map(|n| format!("0.0.0.0 ad{n}.example")).collect(),
        };
        let shown = text(&changes_card(&[], &[file]));
        assert!(shown.contains("(and 40 more changed lines)"), "{shown}");
    }

    #[test]
    fn the_keep_banner_names_the_change_and_comes_without_a_heading() {
        let banner = keep_banner(84, 90, "Wireless network", "wireless-network");
        let shown = text(&banner);
        assert!(shown.contains("Keep the change to Wireless network? 84 s left") && shown.contains("Open Wireless network"));
        let Node::Card { children } = &banner else { panic!("not a card") };
        assert!(!children.iter().any(|c| matches!(c, Node::Text { role: crate::node::TextRole::Heading, .. })));
    }

    #[test]
    fn an_agents_banner_names_the_agent_and_comes_without_a_heading() {
        let banner = approval_banner("p-1", "Gatekeeper", "The agent \"home-bot\"");
        assert!(text(&banner).contains("The agent \"home-bot\" asks to change Gatekeeper."));
        let Node::Card { children } = &banner else { panic!("not a card") };
        let headings = |n: &Node<Action>| matches!(n, Node::Text { role: crate::node::TextRole::Heading, .. });
        assert!(!children.iter().any(|c| headings(c) || matches!(c, Node::Row { children, .. } if children.iter().any(headings))));
        assert!(format!("{banner:?}").contains("Decline { plan: \"p-1\" }"), "saying no is part of approving (UI3-06)");
        assert!(text(&banner).contains("Turn it down"));
    }

    #[test]
    fn rules_saved_while_their_switch_is_off_say_they_do_nothing_yet() {
        let shown = text(&does_nothing_yet("Gatekeeper", "the rules saved here", Action::open("gatekeeper")));
        assert!(shown.contains("does nothing yet") && shown.contains("Gatekeeper is not running on the machine"));
        assert!(shown.contains("Turn Gatekeeper on"));
    }

    #[test]
    fn turning_a_switch_on_is_a_button() {
        // The one thing to do on that card changes the router, so it is
        // drawn as a button, not as a line of underlined words (UX-19).
        let card = does_nothing_yet("Gatekeeper", "the rules saved here", Action::open("gatekeeper"));
        let Node::Card { children } = &card else { panic!("not a card") };
        assert!(children.iter().any(|c| matches!(c, Node::Button { label, primary: false, .. } if label == "Turn Gatekeeper on")));
        assert!(!children.iter().any(|c| matches!(c, Node::Link { .. })));
    }

    #[test]
    fn a_handover_says_what_stops_what_starts_and_what_you_will_notice() {
        let second = WayAbout { id: "second", title: "Second", trade_off: "slow but sturdy", ..WAY };
        let step = Step::new("Stop first, start second").notice("Devices drop for 2 s.");
        let shown = text(&handover_card(&WAY, &second, &[step]));
        assert!(shown.contains("Moving this job from First to Second"));
        assert!(shown.contains("What stops: First no longer does this job"));
        assert!(shown.contains("What starts: Second. slow but sturdy"));
        assert!(shown.contains("What you will notice: Devices drop for 2 s."));
        let nothing = text(&handover_card(&WAY, &second, &[]));
        assert!(nothing.contains("This plan runs nothing: First keeps running as it is"), "{nothing}");
    }

    #[test]
    fn a_plan_says_which_way_does_it_in_plain_words() {
        let shown = text(&proposal_screen(&ABOUT, &ready(), "p-1", Offer::Apply { keep_seconds: 120 }));
        assert!(shown.contains("Done by First.") && !shown.contains("Done the"));
    }

    #[test]
    fn files_the_page_did_not_read_are_named_on_one_line() {
        let unread = |path: &str| FileChange { path: path.into(), known: false, gone: Vec::new(), added: Vec::new() };
        let shown = text(&changes_card(&[], &[unread("/etc/a.conf"), unread("/etc/b.conf")]));
        assert_eq!(shown.matches("Not read by this page").count(), 1, "{shown}");
        assert!(shown.contains("/etc/a.conf, /etc/b.conf."));
    }

    #[test]
    fn a_job_page_links_to_each_of_its_parts_and_its_guide_has_an_anchor() {
        let about = About { guide: "# Test\n\nA story.", ..ABOUT };
        let ways = vec![WayStatus { about: WAY, missing: vec![], active: true, hands_over: false, offered: false }];
        let facts = Node::card(vec![Node::anchor("status"), Node::heading("Now")]);
        let fields = vec![Field::new("name", "Name", "n", "", FieldKind::Text { max_len: 8 }, "x")];
        let screen = job_screen(&about, &ways, facts, fields, &Answers::new(), Vec::new());
        let anchors = screen.anchors();
        for id in ["page-ways", "status", SETTINGS_ANCHOR, "page-reach", "page-read", GUIDE_ANCHOR] {
            assert!(anchors.contains(&id), "{id} missing: {anchors:?}");
        }
        let shown = text(&screen);
        assert!(
            shown.contains("On this page:\nNow\nChange settings\nMore on this page"),
            "the state, the form, then one chip for the reference (UX-41): {shown}"
        );
        assert!(!shown.contains("On this page:\nNow\nChange settings\nHow this job is done"), "no chip a fold");
    }

    #[test]
    fn an_undo_nobody_asked_for_is_told_with_which_change_when_and_why() {
        let shown =
            text(&undone_banner("Wireless network", "wireless-network", "2026-12-01T05:12:48Z", "nobody pressed Keep within 90 seconds"));
        assert!(shown.contains("Your change to Wireless network was undone at 2026-12-01T05:12:48Z."));
        assert!(shown.contains("nobody pressed Keep within 90 seconds") && shown.contains("Try again on Wireless network"));
    }

    #[test]
    fn the_first_page_shows_state_what_waits_and_every_page() {
        let state = Node::card(vec![Node::heading("The road to the internet now"), Node::badge("connected", Status::Ok)]);
        let sections = vec![("Setup".to_string(), vec![(ABOUT, true)])];
        let screen = overview_screen(vec![(ABOUT, state)], &["A change to Test waits for Keep: 80 s left.".to_string()], &sections, &[]);
        let shown = text(&screen);
        assert!(shown.starts_with("Status"));
        assert!(shown.contains("The road to the internet now") && shown.contains("80 s left") && shown.contains("Every page"));
        assert!(!shown.contains("built\n"), "no badge says built when every job is");
    }
    #[test]
    fn every_option_is_listed_with_its_unit_default_range_and_help() {
        let parameter = Parameter {
            key: "lease_seconds",
            label: "Lend an address for",
            help: "How long a device keeps its address.",
            unit: "seconds",
            default: 3600,
            min: 120,
            max: 86_400,
        };
        let fields = vec![
            Field::new("name", "Name", "SSID", "What phones see.", FieldKind::Text { max_len: 32 }, "Home"),
            Field::new("password", "Password", "WPA2 passphrase", "Never shown.", FieldKind::Secret { max_len: 63 }, "hunter2"),
            parameter.field(7200, Level::Advanced),
        ];
        let other = Parameter { key: "most_stations", label: "Most devices at once", ..parameter };
        let card: Node<Action> = options_card(&fields, &[("hostapd", &[other])]);
        let shown = text(&card);
        for words in [
            "Every option",
            "Show all 4 options",
            "lease_seconds",
            "How long a device keeps its address.",
            "7200 seconds",
            "3600 seconds",
            "a whole number from 120 to 86400 seconds",
            "advanced",
            "basic",
            "text, at most 32 characters",
            "secret, never shown",
            "most_stations",
            "not in use",
            "advanced, only when hostapd does the job",
        ] {
            assert!(shown.contains(words), "the options card says {words:?}:\n{shown}");
        }
        assert!(!shown.contains("hunter2"), "a secret never shows");
        assert_eq!(card.anchors(), [OPTIONS_ANCHOR]);
    }

    /// The visible parts of a job page in order, each by its first label:
    /// a card by its heading, a fold by its summary ("fold: ...").
    fn parts(screen: &Node<Action>) -> Vec<String> {
        let Node::Column { children, .. } = screen else { return Vec::new() };
        let Some(Node::Column { children: parts, .. }) = children.last() else { return Vec::new() };
        parts
            .iter()
            .map(|part| match part {
                Node::Fold { summary, .. } => format!("fold: {summary}"),
                other => other.labels().into_iter().find(|l| !l.is_empty()).unwrap_or_default().to_string(),
            })
            .collect()
    }

    fn inside_a_fold(node: &Node<Action>, wanted: &dyn Fn(&Node<Action>) -> bool, folded: bool) -> bool {
        match node {
            Node::Fold { children, .. } => children.iter().any(|c| inside_a_fold(c, wanted, true)),
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => {
                children.iter().any(|c| inside_a_fold(c, wanted, folded))
            }
            other => folded && wanted(other),
        }
    }

    /// UX-1: a job page says its one thing first: its first facts, then the
    /// form, then its numbers. Every other part (the job's other cards, how
    /// the job is done, every option, its reach, what was read, the guide)
    /// is a shut fold named by its heading, and still listed under "On this
    /// page".
    #[test]
    fn a_jobs_state_is_a_reference_fold_after_its_options() {
        let ways = vec![WayStatus { about: WAY, missing: vec![], active: true, hands_over: false, offered: false }];
        let facts = Node::column(vec![Node::card(vec![Node::anchor("status"), Node::heading("Now"), Node::body("up")])]);
        let fields = vec![Field::new("name", "Name", "n", "", FieldKind::Text { max_len: 8 }, "x")];
        let state = vec![Node::link("Address leases", Action::to_section("leases"))];
        let screen = job_screen(&ABOUT, &ways, facts.clone(), fields.clone(), &Answers::new(), state);
        let folds = parts(&screen);
        let at = folds.iter().position(|p| p == "fold: Its state: what it reads and changes");
        let options = folds.iter().position(|p| p == "fold: Every option");
        assert!(at.is_some() && options < at, "{folds:?}");
        assert!(screen.anchors().contains(&STATE_ANCHOR));
        let none = parts(&job_screen(&ABOUT, &ways, facts, fields, &Answers::new(), Vec::new()));
        assert!(!none.iter().any(|p| p.contains("Its state")), "no rows, no fold");
    }

    #[test]
    fn the_lifecycle_is_a_timeline_of_six_steps_with_their_code_folded() {
        // K-21: each stage a step known by its anchor, its name without a
        // number (the stylesheet counts), its code one shut line.
        let place = Place { stage: Stage::Check, who: "the job".into(), code: "Job::check".into(), file: "core/src/job.rs".into() };
        let screen = lifecycle_screen(&[place], Some((Stage::Check, "p-1".into())), &[]);
        let anchors = screen.anchors();
        for id in ["stage-look", "stage-choose", "stage-check", "stage-plan", "stage-apply", "stage-keep-or-undo"] {
            assert!(anchors.contains(&id), "{id}: {anchors:?}");
        }
        let shown = screen.labels().join("\n");
        assert!(shown.contains("Check\nplan p-1 is here now"), "{shown}");
        assert!(shown.contains("The code that does it: 1 place") && !shown.contains("1. Look"), "{shown}");
        assert!(inside_a_fold(&screen, &|n| matches!(n, Node::Table { .. }), false), "the code is folded");
    }

    #[test]
    fn change_settings_in_the_row_lands_on_the_forms_first_control() {
        let ways = vec![WayStatus { about: WAY, missing: vec![], active: true, hands_over: false, offered: false }];
        let facts = Node::column(vec![Node::card(vec![Node::anchor("status"), Node::heading("Now"), Node::body("up")])]);
        let fields = vec![
            Field::new("deep", "Deep", "d", "", FieldKind::Text { max_len: 8 }, "x").advanced(),
            Field::new("name", "Name", "n", "", FieldKind::Text { max_len: 8 }, "x"),
        ];
        let screen = job_screen(&ABOUT, &ways, facts, fields, &Answers::new(), Vec::new());
        let Node::Column { children, .. } = &screen else { panic!("a column") };
        let Some(Node::Row { children: links, .. }) = children.get(1) else { panic!("the row of parts second") };
        assert!(links.iter().any(|l| matches!(l, Node::Link { label, to: Action::ToSection { section } } if label == "Change settings" && section == "f-name")), "{links:?}");
        let warned = under_title(screen, Node::card(vec![Node::body("does nothing yet")]));
        let Node::Column { children, .. } = &warned else { panic!("a column") };
        assert!(is_on_this_page(&children[1]), "the row stays in the first screen, above a card put under the title");
    }

    #[test]
    fn a_job_page_leads_with_its_state_and_form_and_folds_the_reference() {
        let about = About { guide: "# Test\n\nA story.", ..ABOUT };
        let ways = vec![WayStatus { about: WAY, missing: vec![], active: true, hands_over: false, offered: false }];
        let facts = Node::column(vec![
            Node::card(vec![Node::anchor("status"), Node::heading("Now"), Node::body("up")]),
            Node::card(vec![Node::anchor("air"), Node::row(vec![Node::heading("The air around"), Node::badge("busy", Status::Warning)])]),
            metrics_card(vec![Metric::new("devices", "Devices", "hosts", crate::metric::Reading::Count(2))]),
        ]);
        let fields = vec![Field::new("name", "Name", "n", "", FieldKind::Text { max_len: 8 }, "x")];
        let screen = job_screen(&about, &ways, facts, fields, &Answers::new(), Vec::new());
        assert_eq!(
            parts(&screen),
            [
                "Now",
                "Change settings",
                "Numbers now",
                "fold: The air around",
                "fold: How this job is done",
                "fold: Every option",
                "fold: What this page may read and change on the machine",
                "fold: What was read just now to draw this page",
                "fold: Learn",
            ]
        );
        let sections: Vec<&str> = screen.sections().into_iter().map(|(_, heading)| heading).collect();
        for part in ["Now", "Change settings", "The air around", "How this job is done", "Learn"] {
            assert!(sections.contains(&part), "On this page lists {part}: {sections:?}");
        }
        assert!(text(&screen).contains("busy"), "a folded card keeps what it said beside its heading");
    }

    #[test]
    fn a_job_page_has_its_options_card_and_a_link_to_it() {
        let fields = vec![Field::new("name", "Name", "SSID", "", FieldKind::Text { max_len: 32 }, "Home")];
        let ways = vec![WayStatus { about: WAY, missing: vec![], active: true, hands_over: false, offered: false }];
        let metrics = metrics_card(vec![Metric::new("devices", "Devices", "hosts", crate::metric::Reading::Count(2))]);
        let screen = job_screen(&ABOUT, &ways, metrics, fields, &Answers::new(), Vec::new());
        assert!(screen.anchors().contains(&OPTIONS_ANCHOR) && screen.anchors().contains(&METRICS_ANCHOR));
        let sections: Vec<&str> = screen.sections().into_iter().map(|(id, _)| id).collect();
        assert!(sections.contains(&OPTIONS_ANCHOR) && sections.contains(&METRICS_ANCHOR), "{sections:?}");
    }
}
