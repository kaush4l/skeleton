//! The concepts page: every job this router does, on one page, with its
//! ways, every option it has and the numbers it measures.
//!
//! A job is a **concept** here: one issue the router solves for people
//! ("phones need a network to join"), with its plain name and its expert
//! name, the ways it can be done, its options and its numbers. This page
//! lists every one, grouped by what it looks after (the registry's
//! [`AREAS`]: the server keeps no list of job ids of its own), and reads
//! everything from the program itself: the registry's jobs, each job's
//! declaration (`About`), its settings form (`Concept::fields`, its
//! parameters and its way's own included), every way's parameters
//! (`Concept::every_way_parameters`) and its metrics (`Concept::metrics`).
//! Nothing here is typed by hand but the areas, so a new job can never be
//! missing: one that no area names is listed last, under "Not sorted yet",
//! and a test asks for it to be placed.
//!
//! Fast by default: the page asks the machine nothing. Each job's numbers
//! are from its latest look (its page, the status page, an agent's look),
//! or say they were not read yet. `?read=all` reads every job first, the
//! same way opening each page would (one job at a time, without holding
//! the lifecycle), for an owner who wants every number now.
//!
//! | Route | What it does |
//! |---|---|
//! | `GET /concepts` | every job: names, the issue, its ways, every option, its numbers, links to its page, its chapter and its code |
//! | `GET /concepts?read=all` | the same, after reading every job from the machine |

use actix_web::{web, HttpRequest, HttpResponse};
use wick_core::screen::options_table;
use wick_core::{Action, ColumnName, Node, Status, WayStatus};
use wick_router::concept::Concept;
use wick_router::registry::{Area, AREAS};

use crate::pages;
use crate::wick::Wick;

/// The area a job no entry of [`AREAS`] names is listed under, so it is
/// still on the page.
const NOT_SORTED: (&str, &str, &str) =
    ("area-not-sorted", "Not sorted yet", "Jobs no area names yet (the registry, packages/router/src/registry.rs, lists the areas).");

/// The query that reads every job before the page is drawn.
const READ_ALL: &str = "read=all";

pub fn routes(config: &mut web::ServiceConfig) {
    config.route("/concepts", web::get().to(page));
}

async fn page(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let read_all = req.query_string().split('&').any(|pair| pair == READ_ALL);
    let shared = wick.clone();
    let body = web::block(move || {
        if read_all {
            // One job at a time, each without holding the lifecycle, the
            // way each job's own page reads it.
            let ids: Vec<&'static str> = shared.pages.iter().map(|a| a.id).collect();
            for id in ids {
                shared.look_first(id);
            }
        }
        let life = shared.life();
        concepts_screen(life.concepts(), read_all)
    })
    .await;
    match body {
        Ok(body) => pages::show(&wick, &req, "Concepts", None, body).await,
        Err(_) => HttpResponse::InternalServerError().body("wickd could not finish that request."),
    }
}

/// The whole page, from the jobs as they are now. `read_all`: every job
/// was read just before.
pub fn concepts_screen(concepts: &[Concept], read_all: bool) -> Node<Action> {
    screen(concepts, read_all, AREAS)
}

fn screen(concepts: &[Concept], read_all: bool, sorting: &[Area]) -> Node<Action> {
    let mut intro = vec![
        Node::body(format!(
            "Every job this router does ({} of them), each one issue it solves for people. For each: its names, its ways, every option it has (basic and advanced) and the numbers it measures, all read from the program itself.",
            concepts.len()
        )),
        if read_all {
            Node::muted("Every job was read from the machine just now.")
        } else {
            Node::muted("Each job's numbers are from the last time it was read (its page, the status page or an agent's look); this page asks the machine nothing.")
        },
        Node::Markdown { text: format!("[Read every job now](/concepts?{READ_ALL}): the same as opening every page, one after the other.") },
    ];
    let mut areas: Vec<(&str, &str, &str, Vec<&Concept>)> =
        sorting.iter().map(|a| (a.anchor, a.name, a.says, in_order(concepts, a.jobs))).collect();
    let sorted: Vec<&str> = sorting.iter().flat_map(|a| a.jobs.iter().copied()).collect();
    let rest: Vec<&Concept> = concepts.iter().filter(|c| !sorted.contains(&c.about().id)).collect();
    if !rest.is_empty() {
        let (anchor, name, says) = NOT_SORTED;
        areas.push((anchor, name, says, rest));
    }
    areas.retain(|(_, _, _, jobs)| !jobs.is_empty());
    let mut contents = vec![Node::muted("Areas:")];
    contents.extend(areas.iter().map(|(anchor, name, _, jobs)| Node::link(format!("{name} ({})", jobs.len()), Action::to_section(anchor))));
    intro.push(Node::row(contents));
    let mut children = vec![Node::title("Concepts"), Node::card(intro)];
    for (anchor, name, says, jobs) in areas {
        let mut card = vec![Node::anchor(anchor), Node::heading(name), Node::muted(says)];
        card.extend(jobs.into_iter().map(concept_card));
        children.push(Node::card(card));
    }
    Node::column(children)
}

/// The concepts among `concepts` whose ids are in `ids`, in `ids`' order.
fn in_order<'a>(concepts: &'a [Concept], ids: &[&str]) -> Vec<&'a Concept> {
    ids.iter().filter_map(|id| concepts.iter().find(|c| c.about().id == *id)).collect()
}

/// One job, as a shut row named by its title (UX-35: 29 jobs open were 46
/// phone screens): inside, its expert name and the issue it solves, its
/// ways, its numbers, every option (folded), and where to read more. Its
/// anchor stays outside the fold, so a link to it lands on its row.
fn concept_card(concept: &Concept) -> Node<Action> {
    let about = concept.about();
    let ways = concept.ways();
    let mut card =
        vec![Node::muted(about.expert), Node::body(format!("The issue it solves: {}", about.summary)), Node::body(ways_line(&ways))];
    let metrics = concept.metrics();
    if metrics.is_empty() {
        card.push(Node::muted("Numbers: this job measures none yet."));
    } else {
        card.push(Node::Metrics { items: metrics });
    }
    let noun = if ways.len() == 1 { "way" } else { "ways" };
    card.push(Node::Fold {
        summary: format!("Its {} {noun}: where each runs and its trade-off", ways.len()),
        children: vec![Node::Table {
            columns: vec![
                ColumnName::new("Way", "implementation"),
                ColumnName::new("Here", "status"),
                ColumnName::new("Trade-off", "why choose it"),
            ],
            rows: ways.iter().map(way_row).collect(),
        }],
    });
    let fields = concept.fields();
    let active = concept.way().map(|w| w.id);
    let other_ways: Vec<(&str, &[wick_core::Parameter])> = concept
        .every_way_parameters()
        .into_iter()
        .filter(|(way, parameters)| Some(way.id) != active && !parameters.is_empty())
        .map(|(way, parameters)| (way.title, parameters))
        .collect();
    let count = fields.len() + other_ways.iter().map(|(_, p)| p.len()).sum::<usize>();
    if count == 0 {
        card.push(Node::muted("Options: none; this job has nothing to set."));
    } else {
        let noun = if count == 1 { "option" } else { "options" };
        card.push(Node::Fold {
            summary: format!("All {count} {noun} of {}", about.title),
            children: vec![options_table(&fields, &other_ways)],
        });
    }
    let code: Vec<String> = std::iter::once(about.source).chain(ways.iter().map(|w| w.about.source)).map(|f| format!("`{f}`")).collect();
    card.push(Node::Markdown {
        text: format!("[Open its page](/c/{id}) · [Its chapter of the manual](/guide/{id}) · Code: {}", code.join(", "), id = about.id),
    });
    Node::column(vec![Node::anchor(&format!("concept-{}", about.id)), Node::Fold { summary: about.title.to_string(), children: card }])
}

/// The ways in one sentence: which does the job here, which it can move
/// to, and which cannot run here.
fn ways_line(ways: &[WayStatus]) -> String {
    let titles = |pick: &dyn Fn(&WayStatus) -> bool| ways.iter().filter(|w| pick(w)).map(|w| w.about.title).collect::<Vec<_>>();
    let here = titles(&|w| w.active && w.missing.is_empty());
    let offered = titles(&|w| !w.active && w.offered);
    let cannot = titles(&|w| !w.missing.is_empty());
    let mut line = match here.first() {
        Some(way) => format!("Done here by {way}."),
        None => "No way of doing it can run here.".to_string(),
    };
    if !offered.is_empty() {
        line.push_str(&format!(" It can move to {}.", offered.join(" or ")));
    }
    if !cannot.is_empty() {
        line.push_str(&format!(" Cannot run here: {}.", cannot.join(", ")));
    }
    line
}

/// One way of a job: its name, whether it does the job here, can take it
/// over, or cannot run here (and what it needs), and its trade-off.
fn way_row(way: &WayStatus) -> Vec<Node<Action>> {
    let needs: Vec<String> = way.missing.iter().map(|n| n.thing.shown()).collect();
    let (words, status) = match (way.active, needs.is_empty(), way.offered) {
        (true, true, _) => ("does the job here".to_string(), Status::Ok),
        (true, false, _) => (format!("named, but cannot run here: needs {}", needs.join(" and ")), Status::Warning),
        (false, false, _) => (format!("cannot run here: needs {}", needs.join(" and ")), Status::Neutral),
        (false, true, true) => ("offered: the job can move to it".to_string(), Status::Neutral),
        (false, true, false) => ("could run here; not offered".to_string(), Status::Neutral),
    };
    vec![
        Node::column(vec![Node::body(way.about.title), Node::muted(way.about.id)]),
        Node::badge(words, status),
        Node::body(way.about.trade_off),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_router::registry;

    fn every_concept() -> Vec<Concept> {
        let mut concepts = registry::built();
        for concept in &mut concepts {
            concept.probe(&|_| true);
        }
        concepts
    }

    /// The page can never miss a concept: every registered job is on it,
    /// with its title, its expert name, every option of its form (every
    /// parameter and way parameter included) and every parameter of every
    /// one of its ways.
    #[test]
    fn every_registered_job_is_on_the_page_with_all_its_options() {
        let concepts = every_concept();
        let page = concepts_screen(&concepts, false);
        let labels = page.labels();
        for concept in &concepts {
            let about = concept.about();
            assert!(page.anchors().contains(&format!("concept-{}", about.id).as_str()), "{} has its card", about.id);
            assert!(labels.contains(&about.title) && labels.contains(&about.expert), "{} is named both ways", about.id);
            for field in concept.fields() {
                assert!(labels.contains(&field.key.as_str()), "{}: its option {} is listed", about.id, field.key);
            }
            for parameter in about.parameters {
                assert!(labels.contains(&parameter.key), "{}: its parameter {} is listed", about.id, parameter.key);
            }
            for (way, parameters) in concept.every_way_parameters() {
                for parameter in parameters {
                    assert!(labels.contains(&parameter.key), "{} ({}): its way's parameter {} is listed", about.id, way.id, parameter.key);
                }
            }
            for metric in concept.metrics() {
                assert!(labels.contains(&metric.plain.as_str()), "{}: its number {} is shown", about.id, metric.id);
            }
        }
    }

    #[test]
    fn each_job_is_a_shut_row_named_by_its_title() {
        let concepts = every_concept();
        let mut html = String::new();
        crate::html::node(&concepts_screen(&concepts, false), "t", &mut html);
        for concept in &concepts {
            let about = concept.about();
            let row = format!(
                "<span id=\"section-concept-{}\"></span><details class=\"fold\"><summary>{}</summary>",
                about.id,
                crate::html::escape(about.title)
            );
            assert!(html.contains(&row), "{} is a shut row after its anchor", about.id);
        }
        assert!(!html.contains("<details class=\"fold\" open"), "every job is shut");
    }

    #[test]
    fn a_job_no_area_names_is_still_listed() {
        let concepts = every_concept();
        assert!(!concepts_screen(&concepts, false).labels().contains(&NOT_SORTED.1), "every job is sorted today");
        let unsorted = screen(&concepts, false, &[]);
        assert!(unsorted.labels().contains(&NOT_SORTED.1));
        for concept in &concepts {
            assert!(unsorted.labels().contains(&concept.about().title), "{} is still listed", concept.about().id);
        }
    }

    /// Every metric drawn anywhere in a tree.
    fn drawn_metrics(node: &Node<Action>) -> Vec<wick_core::Metric> {
        match node {
            Node::Metrics { items } => items.clone(),
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } | Node::Fold { children, .. } => {
                children.iter().flat_map(drawn_metrics).collect()
            }
            _ => Vec::new(),
        }
    }

    #[test]
    fn numbers_not_read_yet_say_so_and_the_page_offers_to_read_them() {
        let concepts = every_concept();
        let page = concepts_screen(&concepts, false);
        let drawn = drawn_metrics(&page);
        assert!(drawn.len() >= 20, "most jobs measure something: {}", drawn.len());
        for metric in drawn {
            let wick_core::Reading::Unknown(why) = &metric.reading else { panic!("{} was never read, so it is not a number", metric.id) };
            assert!(why.contains("not read since wickd started"), "{why}");
        }
        assert!(crate::text::render(&page).contains("/concepts?read=all") || page_markdown(&page).contains("/concepts?read=all"));
    }

    fn page_markdown(node: &Node<Action>) -> String {
        match node {
            Node::Markdown { text } => text.clone(),
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } | Node::Fold { children, .. } => {
                children.iter().map(page_markdown).collect()
            }
            _ => String::new(),
        }
    }
    /// The page in every layout's frame: one h1 (the page's name), every id
    /// once, links to every job's page, chapter and code, and nothing that
    /// needs a script (the folds are `<details>`).
    #[cfg(feature = "learn")]
    #[test]
    fn the_page_is_accessible_in_every_layout() {
        use wick_router::machine::Machine;
        let board = wick_router::simulated::Simulated::new();
        let mut concepts = registry::built();
        for concept in &mut concepts {
            concept.probe(&|thing| board.has(thing));
            concept.adopt(&mut |way, look| board.look(way, look));
            concept.look(&mut |way, look| board.look(way, look));
        }
        let page = concepts_screen(&concepts, true);
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        assert_eq!(layouts.len(), 3);
        for layout in &layouts {
            let frame = crate::html::Frame {
                layout,
                layouts: &layouts,
                current: None,
                machine: "simulated",
                mode: crate::config::Mode::Observe,
                csrf: "t",
                logged_in: true,
                role: Some(crate::roles::Role::Admin),
                theme: "auto",
                glass: true,
                banners: Vec::new(),
                countdown: false,
                path: "/concepts",
                glance: None,
            };
            let html = crate::html::page("Concepts", &frame, &page);
            assert_eq!(html.matches("<h1").count(), 1, "{}: one h1", layout.id);
            let ids: Vec<&str> = html.split(" id=\"").skip(1).filter_map(|rest| rest.split('"').next()).collect();
            let mut unique = ids.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), ids.len(), "{}: every id once", layout.id);
            assert!(html.contains("href=\"/dev\""), "{}: the frame links to its view", layout.id);
            for concept in &concepts {
                let id = concept.about().id;
                assert!(html.contains(&format!("href=\"/c/{id}\"")), "{}: {id}'s page is linked", layout.id);
                assert!(html.contains(&format!("href=\"/guide/{id}\"")), "{}: {id}'s chapter is linked", layout.id);
                assert!(html.contains(concept.about().source), "{}: {id}'s code file is named", layout.id);
            }
            assert!(!html.contains("<script"), "{}: no script", layout.id);
        }
    }
    /// The plain default drawing of the two node kinds this page brought:
    /// a description list (name, expert term on hover and in small print,
    /// value with unit, good or bad as a class) and a `<details>` fold,
    /// every string escaped.
    #[test]
    fn metrics_and_folds_draw_as_plain_html() {
        let page: Node<Action> = Node::column(vec![
            Node::Metrics {
                items: vec![
                    wick_core::Metric::new(
                        "up",
                        "Up <now>",
                        "link state",
                        wick_core::Reading::State { words: "up".into(), good: Some(true) },
                    ),
                    wick_core::Metric::new("leases", "Leases", "DHCP", wick_core::Reading::Unknown("needs root".into())),
                ],
            },
            Node::Fold { summary: "All 2 options".into(), children: vec![Node::body("inside")] },
        ]);
        let mut html = String::new();
        crate::html::node(&page, "t", &mut html);
        assert!(html.contains("<dl class=\"metrics\"><div class=\"metric ok\"><dt title=\"Up &lt;now&gt;: link state\"><span class=\"name\">Up &lt;now&gt;</span> <small>link state</small></dt><dd>up</dd></div>"));
        assert!(html.contains("<div class=\"metric warning\">") && html.contains("<dd>not known: needs root</dd>"));
        assert!(
            html.contains("<details class=\"fold\"><summary>All 2 options</summary><div class=\"folded\"><p>inside</p></div></details>")
        );
    }
}
