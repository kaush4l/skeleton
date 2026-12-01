//! The screens every job shares, built from the view tree.
//!
//! A job draws only its own facts ([`crate::Job::page`]). Everything around
//! them is the same for every job, so it is built once here:
//!
//! - [`job_screen`]: the title; how the job can be done (its ways, which
//!   one is active, what each needs and costs); the facts; the settings form
//!   (basic fields first, advanced ones and parameters below); what the
//!   active way may read and change on the machine (from its declaration,
//!   each change with its impact); what was read just now; and the job's
//!   chapter of the guide.
//! - [`proposal_screen`]: the problems, or the plan: each step's sentence,
//!   its impact and, under it, the exact commands and how they are undone;
//!   then what may be done with it ([`Offer`]: apply, approve, or why not).
//! - [`keep_banner`] and [`approval_banner`]: shown on every page while a
//!   change waits for Keep, or an agent's change waits for the owner.
//! - [`lifecycle_screen`]: the whole flow, look to keep, for each stage
//!   which function in which file does it (the list itself is the server's,
//!   `server/src/places.rs`), and the server parameters in use.
//! - [`not_built_screen`], [`overview_screen`] and [`message_screen`].
//!
//! These are plain functions from values to a [`Node`] tree, so they are
//! tested here and every renderer shows the same thing.

use serde::Serialize;

use crate::action::Action;
use crate::field::Field;
use crate::job::{About, Answer, Answers, Proposal, WayAbout, WayStatus};
use crate::keep::Stage;
use crate::node::{ColumnName, Node, Status};
use crate::parameter::Parameter;
use crate::plan::{Command, Impact, Step};
use crate::reach::{Allow, Change};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// A job's page: who it is, its ways, what it sees, its form, its reach,
/// what was read, and its guide.
pub fn job_screen(about: &About, ways: &[WayStatus], page: Node<Action>, fields: Vec<Field>, answers: &Answers) -> Node<Action> {
    let active = ways.iter().find(|w| w.active && w.missing.is_empty());
    let mut children = vec![header(about), ways_card(ways)];
    match active {
        Some(_) => children.push(page),
        None => children.push(Node::card(vec![
            Node::badge("needs something", Status::Warning),
            Node::body("No way of doing this job can run on this machine yet: each needs something that is not installed (listed above). The rest of the router keeps working."),
        ])),
    }
    if active.is_some() && !fields.is_empty() {
        children.push(Node::card(vec![
            Node::heading("Change settings"),
            Node::muted("Nothing runs yet. You will see the plan, with every command, before anything changes."),
            Node::Form { on_submit: Action::Propose { job: about.id.to_string() }, fields, submit: "Check and show the plan".into() },
        ]));
    }
    if let Some(way) = active {
        children.push(declaration(&way.about));
    }
    children.push(what_was_read(answers));
    if !about.guide.is_empty() {
        children.push(Node::card(vec![Node::heading("Learn: the guide for this page"), Node::Markdown { text: about.guide.to_string() }]));
    }
    Node::column(children)
}

/// What a plan page offers under the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Apply it; then Keep within this many seconds (the keep window).
    Apply { keep_seconds: u64 },
    /// An agent asked for it and it waits for the owner: approve and apply.
    Approve { keep_seconds: u64 },
    /// Apply is off, and why (observe mode, another change in flight...).
    Off(String),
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
    if steps.is_empty() {
        children.push(Node::card(vec![
            Node::badge("nothing to run", Status::Ok),
            Node::body("Nothing on the machine needs to change. Applying only saves these settings."),
        ]));
    }
    if let Some(way) = proposal.way() {
        children.push(Node::muted(format!("Done the {} way.", way.title)));
    }
    if !proposal.advanced_changes().is_empty() {
        children.push(Node::card(vec![
            Node::row(vec![Node::badge("high impact", Status::Warning), Node::heading("Changes advanced settings")]),
            Node::body(format!(
                "It changes {}. Parameters and safety switches hold the limits everything else is checked against, so an agent's change to them waits for the owner.",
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

/// The banner on every page while an applied change waits for Keep.
pub fn keep_banner(seconds_left: u64) -> Node<Action> {
    Node::card(vec![
        Node::row(vec![Node::badge("changes applied", Status::Warning), Node::heading(format!("Keep them? {seconds_left} s left"))]),
        Node::body("If nobody presses Keep before the time runs out, every step is undone and the machine goes back to how it was."),
        Node::row(vec![Node::button("Keep", Action::Keep, true), Node::button("Undo now", Action::Undo, false)]),
    ])
}

/// The banner on every page while an agent's high-impact plan waits for the
/// owner. Approving applies it, with the usual time to keep or undo.
pub fn approval_banner(plan_id: &str, concept_title: &str, who: &str) -> Node<Action> {
    Node::card(vec![
        Node::row(vec![Node::badge("waiting for you", Status::Warning), Node::heading(format!("{who} asks to change {concept_title}"))]),
        Node::body("It could cut someone off or open the router up, so it only runs if you approve it. Read the plan first."),
        Node::row(vec![Node::link("Read the plan", Action::OpenPlan { plan: plan_id.to_string() })]),
    ])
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

/// The first page: every section of the layout, each job with its summary
/// and whether it is built. `recent` is the newest journal lines.
pub fn overview_screen(sections: &[(String, Vec<(About, bool)>)], recent: &[String]) -> Node<Action> {
    let mut children = vec![Node::title("Overview")];
    for (section, concepts) in sections {
        let mut card = vec![Node::heading(section.clone())];
        for (about, built) in concepts {
            let badge = if *built { Node::badge("built", Status::Ok) } else { Node::badge("not built yet", Status::Neutral) };
            card.push(Node::row(vec![Node::link(about.title, Action::open(about.id)), badge]));
            card.push(Node::muted(about.summary));
        }
        children.push(Node::card(card));
    }
    if !recent.is_empty() {
        children.push(Node::card(vec![Node::heading("Recent changes (the journal)"), Node::code(recent.join("\n"))]));
    }
    Node::column(children)
}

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
    for (number, stage) in Stage::ALL.iter().enumerate() {
        let mut card = vec![Node::heading(format!("{}. {}", number + 1, stage.name()))];
        if let Some((current, plan)) = &now {
            if current == stage {
                card.push(Node::badge(format!("plan {plan} is here now"), Status::Warning));
            }
        }
        card.push(Node::body(stage.says()));
        let rows: Vec<Vec<Node<Action>>> = places
            .iter()
            .filter(|p| p.stage == *stage)
            .map(|p| vec![Node::body(p.who.clone()), Node::code(p.code.clone()), Node::muted(p.file.clone())])
            .collect();
        if !rows.is_empty() {
            let columns = vec![ColumnName::new("who", "part"), ColumnName::new("what runs", "function"), ColumnName::new("where", "file")];
            card.push(Node::Table { columns, rows });
        }
        children.push(Node::card(card));
    }
    if !parameters.is_empty() {
        let rows = parameters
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
            Node::Table { columns, rows },
        ]));
    }
    Node::column(children)
}

fn header(about: &About) -> Node<Action> {
    Node::column(vec![Node::title(about.title), Node::muted(about.expert), Node::body(about.summary)])
}

fn back_link(about: &About) -> Node<Action> {
    Node::link(format!("Back to {}", about.title), Action::open(about.id))
}

/// How this job can be done: every way, its trade-off, what it needs, and
/// whether it is active or can run here.
fn ways_card(ways: &[WayStatus]) -> Node<Action> {
    let mut card = vec![Node::heading("How this job is done")];
    for way in ways {
        let badge = match (way.active && way.missing.is_empty(), way.missing.is_empty()) {
            (true, _) => Node::badge("in use", Status::Ok),
            (false, true) => Node::badge("available", Status::Neutral),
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
    card.push(Node::muted(step.impact().says()));
    if let Some(notice) = &step.notice {
        card.push(Node::row(vec![Node::badge("you will notice", Status::Warning), Node::body(notice.clone())]));
    }
    card.push(Node::muted("Runs, in this order:"));
    card.push(Node::code(shown(&step.commands)));
    card.push(Node::muted("Undo, if needed:"));
    let mut undo: Vec<String> = step.commands.iter().filter_map(put_back).collect();
    undo.extend(step.undo.iter().map(Command::shown));
    card.push(Node::code(if undo.is_empty() { "(nothing to undo)".to_string() } else { undo.join("\n\n") }));
    Node::card(card)
}

fn offer_card(save_only: bool, plan_id: &str, offer: Offer) -> Node<Action> {
    let plan = plan_id.to_string();
    let keep_text = |seconds: u64| {
        format!("After Apply you have {seconds} seconds (the keep window) to press Keep. If you don't, every step is undone.")
    };
    match offer {
        Offer::Apply { .. } if save_only => Node::card(vec![Node::button("Save these settings", Action::Apply { plan }, true)]),
        Offer::Apply { keep_seconds } => {
            Node::card(vec![Node::body(keep_text(keep_seconds)), Node::button("Apply", Action::Apply { plan }, true)])
        }
        Offer::Approve { keep_seconds } => Node::card(vec![
            Node::badge("waiting for you", Status::Warning),
            Node::body("An agent asked to apply this plan. It could cut someone off or open the router up, or it changes advanced settings, so it only runs if you approve it here."),
            Node::body(keep_text(keep_seconds)),
            Node::button("Approve and apply", Action::Approve { plan }, true),
        ]),
        Offer::Off(why) => Node::card(vec![Node::badge("apply is off", Status::Warning), Node::body(why)]),
    }
}

/// "What this page may read and change on the machine", straight from the
/// active way's declaration, so the page documents the code behind it.
fn declaration(way: &WayAbout) -> Node<Action> {
    let list = |lines: Vec<String>| if lines.is_empty() { "(nothing)".to_string() } else { lines.join("\n") };
    Node::card(vec![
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
    let mut card = vec![Node::heading("What was read just now to draw this page")];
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

fn shown(commands: &[Command]) -> String {
    commands.iter().map(Command::shown).collect::<Vec<_>>().join("\n\n")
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
            WayStatus { about: WAY, missing: vec![], active: true },
            WayStatus { about: WayAbout { id: "second", title: "Second", ..WAY }, missing: vec![need], active: false },
        ];
        let shown = text(&job_screen(&ABOUT, &ways, Node::body("facts"), Vec::new(), &Answers::new()));
        assert!(shown.contains("in use") && shown.contains("fast but fragile"));
        assert!(shown.contains("not installed here") && shown.contains("apt install hostapd"));
        assert!(shown.contains("systemctl restart *  (high impact: restarts a service)"), "the declaration shows each change's impact");
    }

    #[test]
    fn with_no_way_available_the_page_says_so_instead_of_breaking() {
        let need = Need { thing: Thing::Program("iw"), why: "reads the radio", install: "apt install iw" };
        let ways = vec![WayStatus { about: WAY, missing: vec![need], active: true }];
        let shown = text(&job_screen(&ABOUT, &ways, Node::body("facts"), Vec::new(), &Answers::new()));
        assert!(shown.contains("needs something") && !shown.contains("facts"));
    }

    #[test]
    fn the_guide_is_on_the_page() {
        let about = About { guide: "# Wi-Fi\n\nA story.", ..ABOUT };
        let shown = text(&job_screen(&about, &[], Node::body("facts"), Vec::new(), &Answers::new()));
        assert!(shown.contains("A story."));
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
}
