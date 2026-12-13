//! The book (Learn add-on): a textbook on home networking, part by part,
//! where each concept the router has is taught in one section and that
//! section shows the router's own numbers for it, read now.
//!
//! In plain words: the chapters are files in `docs/learn/book/`, built
//! into the program only with the `learn` feature (the router image without
//! it carries none of them). A chapter is Markdown plus four directives:
//! `::: concept <job>` (this section teaches that job: an "In your router
//! now" box with its live numbers and a link to its panel), `::: live
//! <job>` (one more such box), `::: try` (a safe step to look at
//! something) and `::: quiz` (questions whose answers open with a click,
//! no script). The children's course (`docs/learn/NN-*.md`) is served too.
//!
//! For other views: [`lesson_for`] gives a concept's section of the book
//! (a "Learn about this" link), [`panel_for`] the place its live state is
//! shown. Both answer for every build: without the book, `lesson_for` says
//! there is none.
//!
//! Expert terms: literate documentation embedded at build time; a
//! server-side render of live state into prose (no client script).

use actix_web::{web, HttpRequest, HttpResponse};
use wick_core::{Action, Metric, Node};

use crate::wick::Wick;

/// The book's parts, in order.
pub const PARTS: &[&str] = &[
    "How the internet reaches your home",
    "Addresses",
    "Names",
    "Moving packets",
    "Security and privacy",
    "Keeping it healthy",
    "How this router is built",
];

/// One chapter: its address (`/learn/<slug>`), its part (an index into
/// [`PARTS`]) and its text.
pub struct Chapter {
    pub slug: &'static str,
    pub part: usize,
    pub text: &'static str,
}

/// Every chapter, in reading order (only with the Learn add-on).
#[cfg(feature = "learn")]
pub const CHAPTERS: &[Chapter] = &[
    Chapter { slug: "layers-and-links", part: 0, text: include_str!("../../docs/learn/book/01-layers-and-links.md") },
    Chapter { slug: "wi-fi", part: 0, text: include_str!("../../docs/learn/book/02-wi-fi.md") },
    Chapter { slug: "addresses", part: 1, text: include_str!("../../docs/learn/book/03-addresses.md") },
    Chapter { slug: "dhcp", part: 1, text: include_str!("../../docs/learn/book/04-dhcp.md") },
    Chapter { slug: "nat", part: 1, text: include_str!("../../docs/learn/book/05-nat.md") },
    Chapter { slug: "ipv6-addresses", part: 1, text: include_str!("../../docs/learn/book/06-ipv6.md") },
    Chapter { slug: "dns", part: 2, text: include_str!("../../docs/learn/book/07-dns.md") },
    Chapter { slug: "blocklists", part: 2, text: include_str!("../../docs/learn/book/08-blocklists.md") },
    Chapter { slug: "routing", part: 3, text: include_str!("../../docs/learn/book/09-routing.md") },
    Chapter { slug: "firewall", part: 3, text: include_str!("../../docs/learn/book/10-firewall.md") },
    Chapter { slug: "port-forwarding", part: 3, text: include_str!("../../docs/learn/book/11-port-forwarding.md") },
    Chapter { slug: "vpn", part: 3, text: include_str!("../../docs/learn/book/12-vpn.md") },
    Chapter { slug: "wi-fi-security", part: 4, text: include_str!("../../docs/learn/book/13-wi-fi-security.md") },
    Chapter { slug: "tls-and-admin", part: 4, text: include_str!("../../docs/learn/book/14-tls-and-admin.md") },
    Chapter { slug: "latency-and-bufferbloat", part: 5, text: include_str!("../../docs/learn/book/15-latency-and-bufferbloat.md") },
    Chapter { slug: "throughput-and-health", part: 5, text: include_str!("../../docs/learn/book/16-throughput-and-health.md") },
    Chapter { slug: "how-this-router-is-built", part: 6, text: include_str!("../../docs/learn/book/17-how-this-router-is-built.md") },
];
#[cfg(not(feature = "learn"))]
pub const CHAPTERS: &[Chapter] = &[];

/// The glossary: networking terms A to Z, then the words this router uses.
#[cfg(feature = "learn")]
const GLOSSARY: &str = include_str!("../../docs/learn/book/glossary.md");

/// The children's course, lesson by lesson: (number, text).
#[cfg(feature = "learn")]
const COURSE: &[(&str, &str)] = &[
    ("01-what-is-a-network", include_str!("../../docs/learn/01-what-is-a-network.md")),
    ("02-bits-bytes-packets", include_str!("../../docs/learn/02-bits-bytes-packets.md")),
    ("03-cables-and-radio-waves", include_str!("../../docs/learn/03-cables-and-radio-waves.md")),
    ("04-wi-fi", include_str!("../../docs/learn/04-wi-fi.md")),
    ("05-addresses", include_str!("../../docs/learn/05-addresses.md")),
    ("06-dhcp", include_str!("../../docs/learn/06-dhcp.md")),
    ("07-names-and-dns", include_str!("../../docs/learn/07-names-and-dns.md")),
    ("08-the-routers-job", include_str!("../../docs/learn/08-the-routers-job.md")),
    ("09-sharing-one-address", include_str!("../../docs/learn/09-sharing-one-address.md")),
    ("10-the-firewall", include_str!("../../docs/learn/10-the-firewall.md")),
    ("11-ipv6", include_str!("../../docs/learn/11-ipv6.md")),
    ("12-tunnels-and-vpns", include_str!("../../docs/learn/12-tunnels-and-vpns.md")),
    ("13-several-uplinks", include_str!("../../docs/learn/13-several-uplinks.md")),
    ("14-speed-and-fairness", include_str!("../../docs/learn/14-speed-and-fairness.md")),
    ("15-blocking-ads", include_str!("../../docs/learn/15-blocking-ads.md")),
    ("16-keeping-the-router-safe", include_str!("../../docs/learn/16-keeping-the-router-safe.md")),
    ("17-watching-the-network", include_str!("../../docs/learn/17-watching-the-network.md")),
    ("18-changing-things-safely", include_str!("../../docs/learn/18-changing-things-safely.md")),
];
#[cfg(feature = "learn")]
const COURSE_README: &str = include_str!("../../docs/learn/README.md");

/// Where a concept's live state is shown: its own page (`/c/<id>`), with
/// its numbers, settings and plans. (Which Dashboard tile shows a job is
/// the Dashboard's to say: `live::Tile::opens`.)
pub fn panel_for(concept: &str) -> String {
    format!("/c/{}", concept.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>())
}

/// The section of the book that teaches a concept (`/learn/<chapter>#section-<id>`),
/// or `None` when this build has no book or no section names it.
pub fn lesson_for(concept: &str) -> Option<String> {
    let marker = format!("::: concept {concept}\n");
    CHAPTERS.iter().find(|c| c.text.contains(&marker)).map(|c| format!("/learn/{}#section-{concept}", c.slug))
}

/// The book's routes, inside the Learn add-on.
#[cfg(feature = "learn")]
pub fn routes(config: &mut web::ServiceConfig) {
    config
        .route("/learn/glossary", web::get().to(glossary_page))
        .route("/learn/course", web::get().to(course_index))
        .route("/learn/course/{lesson}", web::get().to(course_page))
        .route("/learn/about/{concept}", web::get().to(about_concept))
        .route("/learn/{chapter}", web::get().to(chapter_page));
}

/// One section of a chapter: its heading, its anchor, the concept it
/// teaches (if any) and its text below the heading.
#[derive(Debug, Clone, PartialEq)]
pub struct Section<'a> {
    pub title: &'a str,
    pub anchor: String,
    pub concept: Option<&'a str>,
    pub body: &'a str,
}

/// A chapter split up: its title, its opening words, and its sections.
pub fn split(text: &str) -> (&str, &str, Vec<Section<'_>>) {
    let title = text.lines().next().and_then(|l| l.strip_prefix("# ")).unwrap_or("Chapter");
    let after_title = text.find('\n').map_or("", |n| &text[n + 1..]);
    let mut parts = after_title.split("\n## ");
    let intro = parts.next().unwrap_or("").trim();
    let sections = parts
        .map(|part| {
            let (heading, body) = part.split_once('\n').unwrap_or((part, ""));
            let concept = body.lines().find(|l| !l.trim().is_empty()).and_then(|l| l.trim().strip_prefix("::: concept ")).map(str::trim);
            Section { title: heading.trim(), anchor: anchor(heading), concept, body }
        })
        .collect();
    (title, intro, sections)
}

/// A heading as an anchor: lower case letters and digits joined by dashes.
pub fn anchor(heading: &str) -> String {
    let words: Vec<String> =
        heading.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    words.join("-")
}

/// Every concept a text shows live (`::: concept` and `::: live` lines).
pub fn live_ids(text: &str) -> Vec<&str> {
    let mut ids: Vec<&str> =
        text.lines().filter_map(|l| l.strip_prefix("::: concept ").or_else(|| l.strip_prefix("::: live "))).map(str::trim).collect();
    ids.dedup();
    ids
}

/// What a live box shows about one concept: its title and its numbers.
pub struct Now {
    pub title: String,
    pub metrics: Vec<Metric>,
}

/// One question of a quiz: the question, its choices (with which one is
/// right) and why.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Question {
    pub ask: String,
    pub choices: Vec<(bool, String)>,
    pub why: String,
}

/// The questions of a `::: quiz` block's lines.
pub fn questions(lines: &[&str]) -> Vec<Question> {
    let mut found: Vec<Question> = Vec::new();
    for line in lines.iter().map(|l| l.trim()) {
        if let Some(ask) = line.strip_prefix("? ") {
            found.push(Question { ask: ask.to_string(), ..Question::default() });
        } else if let Some(q) = found.last_mut() {
            if let Some(wrong) = line.strip_prefix("- ") {
                q.choices.push((false, wrong.to_string()));
            } else if let Some(right) = line.strip_prefix("+ ") {
                q.choices.push((true, right.to_string()));
            } else if let Some(why) = line.strip_prefix("= ") {
                q.why = why.to_string();
            }
        }
    }
    found
}

/// A quiz drawn as plain HTML: each question, its choices lettered, and
/// the answer folded under "Show the answer" (opens with no script).
fn quiz_card(questions: &[Question]) -> Node<Action> {
    let mut card = vec![Node::muted("Check yourself")];
    for (n, q) in questions.iter().enumerate() {
        let letters = ['A', 'B', 'C', 'D', 'E', 'F'];
        let choices: String = q.choices.iter().zip(letters).map(|((_, text), letter)| format!("- **{letter}.** {text}\n")).collect();
        let right = q.choices.iter().zip(letters).find(|((right, _), _)| *right).map(|((_, text), letter)| format!("{letter}. {text}"));
        card.push(Node::Markdown { text: format!("**{}. {}**\n\n{choices}", n + 1, q.ask) });
        let answer = format!("**{}** {}\n", right.unwrap_or_default(), q.why);
        card.push(Node::Fold {
            summary: format!("Show the answer to question {}", n + 1),
            children: vec![Node::Markdown { text: answer }],
        });
    }
    Node::card(card)
}

/// The "In your router now" box of one concept: its numbers as read now,
/// and links to where it lives (its page, its Dashboard tile, its
/// reference chapter).
fn live_card(id: &str, now: Option<&Now>) -> Node<Action> {
    let panel = panel_for(id);
    let title = now.map_or(id.to_string(), |n| n.title.clone());
    let mut card = vec![Node::muted("In your router now"), Node::body(title.clone())];
    match now {
        Some(n) if !n.metrics.is_empty() => card.push(Node::Metrics { items: n.metrics.clone() }),
        Some(_) => card.push(Node::muted("This part measures nothing yet; its page shows its settings and what it is doing.")),
        None => card.push(Node::muted("This part is not built into this router, so there is nothing to show.")),
    }
    let mut links = vec![format!("[Open the {title} panel]({panel})")];
    links.push(format!("[Every option, in the reference](/guide/{id})"));
    card.push(Node::Markdown { text: format!("{}\n", links.join(" · ")) });
    Node::card(card)
}

/// A section's text drawn: Markdown, with each directive as its box.
fn section_nodes(body: &str, now: &dyn Fn(&str) -> Option<Now>) -> Vec<Node<Action>> {
    let mut nodes = Vec::new();
    let mut words: Vec<&str> = Vec::new();
    let mut block: Option<(&str, Vec<&str>)> = None;
    let mut fenced = false;
    let flush = |words: &mut Vec<&str>, nodes: &mut Vec<Node<Action>>| {
        if words.iter().any(|w| !w.trim().is_empty()) {
            let text = words.iter().map(|w| w.strip_prefix("##").unwrap_or(w)).collect::<Vec<_>>().join("\n");
            nodes.push(Node::Markdown { text: format!("{text}\n") });
        }
        words.clear();
    };
    for line in body.lines() {
        if let Some((kind, lines)) = &mut block {
            if line.trim() == ":::" {
                nodes.push(match *kind {
                    "quiz" => quiz_card(&questions(lines)),
                    _ => Node::card(vec![Node::muted("Try it"), Node::Markdown { text: format!("{}\n", lines.join("\n")) }]),
                });
                block = None;
            } else {
                lines.push(line);
            }
            continue;
        }
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let id = line.strip_prefix("::: concept ").or_else(|| line.strip_prefix("::: live "));
        match (fenced, id, line.trim()) {
            (false, Some(id), _) => {
                flush(&mut words, &mut nodes);
                nodes.push(live_card(id.trim(), now(id.trim()).as_ref()));
            }
            (false, None, "::: quiz") | (false, None, "::: try") => {
                flush(&mut words, &mut nodes);
                block = Some((if line.trim() == "::: quiz" { "quiz" } else { "try" }, Vec::new()));
            }
            _ => words.push(line),
        }
    }
    flush(&mut words, &mut nodes);
    nodes
}

/// A whole chapter's page: its part, title and opening, "On this page",
/// each section (with its anchors), and the chapters before and after.
pub fn chapter_screen(at: usize, now: &dyn Fn(&str) -> Option<Now>) -> Node<Action> {
    let chapter = &CHAPTERS[at];
    let (title, intro, sections) = split(chapter.text);
    let part = PARTS.get(chapter.part).copied().unwrap_or("");
    let mut parts = vec![
        Node::Markdown { text: format!("[The book](/learn#section-book) · Part {}: {part} · Chapter {}\n", chapter.part + 1, at + 1) },
        Node::title(title),
        Node::Markdown { text: format!("{intro}\n") },
    ];
    let toc: String = sections.iter().map(|s| format!("- [{}](#section-{})\n", s.title, s.anchor)).collect();
    parts.push(Node::card(vec![Node::muted("On this page"), Node::Markdown { text: toc }]));
    for section in &sections {
        let mut card = vec![Node::anchor(&section.anchor)];
        if let Some(id) = section.concept {
            card.push(Node::anchor(id));
        }
        card.push(Node::heading(section.title));
        card.extend(section_nodes(section.body, now));
        parts.push(Node::card(card));
    }
    parts.push(Node::Markdown { text: neighbours(at) });
    Node::column(parts)
}

/// "Before" and "Next" links of a chapter.
fn neighbours(at: usize) -> String {
    let name = |c: &Chapter| split(c.text).0.to_string();
    let mut links = Vec::new();
    if let Some(before) = at.checked_sub(1).and_then(|i| CHAPTERS.get(i)) {
        links.push(format!("[Before: {}](/learn/{})", name(before), before.slug));
    }
    links.push("[Contents](/learn#section-book)".to_string());
    if let Some(next) = CHAPTERS.get(at + 1) {
        links.push(format!("[Next: {}](/learn/{})", name(next), next.slug));
    }
    format!("{}\n", links.join(" · "))
}

/// The book's contents, part by part, for the Learn page.
pub fn contents() -> String {
    let mut out = String::from("A textbook on home networks: each idea in plain words first, then the expert terms and the standards, a drawing, the numbers your router shows for it now, a safe thing to try and a few questions. Read it in order, or open any chapter.\n\n");
    for (n, part) in PARTS.iter().enumerate() {
        out.push_str(&format!("### Part {}: {part}\n\n", n + 1));
        for (i, chapter) in CHAPTERS.iter().enumerate().filter(|(_, c)| c.part == n) {
            out.push_str(&format!("{}. [{}](/learn/{})\n", i + 1, split(chapter.text).0, chapter.slug));
        }
        out.push('\n');
    }
    out.push_str("Also: [the glossary](/learn/glossary), networking terms A to Z, and [the course](/learn/course), the same ideas told for readers aged about 10 to 14.\n");
    out
}

/// What the live boxes of a text show, read now: each concept looked at
/// (a read, outside the lifecycle, as its own page does), then its
/// numbers taken.
#[cfg(feature = "learn")]
fn read_now(wick: &Wick, text: &str) -> Vec<(String, Now)> {
    let ids: Vec<String> = live_ids(text).into_iter().map(str::to_string).collect();
    for id in &ids {
        wick.look_first(id);
    }
    let life = wick.life();
    ids.into_iter()
        .filter_map(|id| {
            let concept = life.concepts().iter().find(|c| c.about().id == id)?;
            Some((id, Now { title: concept.about().title.to_string(), metrics: concept.metrics() }))
        })
        .collect()
}

/// `GET /learn/{chapter}`: one chapter, with its live numbers.
#[cfg(feature = "learn")]
async fn chapter_page(req: HttpRequest, wick: web::Data<Wick>, chapter: web::Path<String>) -> HttpResponse {
    let Some(at) = CHAPTERS.iter().position(|c| c.slug == chapter.as_str()) else {
        return not_found(&wick, &req).await;
    };
    let shared = wick.clone();
    let body = web::block(move || {
        let found = read_now(&shared, CHAPTERS[at].text);
        let now = |id: &str| found.iter().find(|(k, _)| k == id).map(|(_, n)| Now { title: n.title.clone(), metrics: n.metrics.clone() });
        chapter_screen(at, &now)
    })
    .await;
    let title = split(CHAPTERS[at].text).0;
    match body {
        Ok(body) => crate::pages::show(&wick, &req, title, None, body).await,
        Err(_) => HttpResponse::InternalServerError().body("The router could not finish that request."),
    }
}

/// `GET /guide/{page}`: a job's reference chapter (every option), with a
/// link to the section of the book that teaches it at its top; any other
/// guide page as the guide draws it. A job's panel links here.
#[cfg(feature = "learn")]
pub async fn guide_page(req: HttpRequest, wick: web::Data<Wick>, page: web::Path<String>) -> HttpResponse {
    let Some(about) = wick.pages.iter().find(|a| a.id == page.as_str() && !a.guide.is_empty()) else {
        return crate::pages::guide_page(req, wick, page).await;
    };
    let title = format!("{}: the guide", about.title);
    let lesson = lesson_for(about.id).map(|to| format!("[Learn about this: its lesson in the book]({to})\n")).unwrap_or_default();
    let body = Node::column(vec![
        Node::title(title.clone()),
        Node::card(vec![
            Node::row(vec![Node::muted(about.expert), Node::link(format!("Open the {} page", about.title), Action::open(about.id))]),
            Node::Markdown { text: lesson },
            Node::Markdown { text: about.guide.to_string() },
        ]),
    ]);
    crate::pages::show(&wick, &req, &title, None, body).await
}

/// The book's "no such page" answer.
#[cfg(feature = "learn")]
async fn not_found(wick: &web::Data<Wick>, req: &HttpRequest) -> HttpResponse {
    let says = "There is no such page in the book. The contents are on the Learn page.";
    crate::pages::message_with(wick, req, actix_web::http::StatusCode::NOT_FOUND, "Not found", says).await
}

/// `GET /learn/about/{concept}`: on to the section that teaches it (a
/// panel's "Learn about this"), or its reference chapter.
#[cfg(feature = "learn")]
async fn about_concept(concept: web::Path<String>) -> HttpResponse {
    let to = lesson_for(&concept).unwrap_or_else(|| panel_for(&concept).replacen("/c/", "/guide/", 1));
    HttpResponse::SeeOther().insert_header((actix_web::http::header::LOCATION, to)).finish()
}

/// The glossary's A to Z line, from its `### <letter>` headings.
fn letters(text: &str) -> String {
    let links: Vec<String> =
        text.lines().filter_map(|l| l.strip_prefix("### ")).map(|letter| format!("[{letter}](#{})", crate::html::slug(letter))).collect();
    format!("{}\n", links.join(" · "))
}

/// The glossary page: networking terms first, A to Z, then the router's
/// own words.
#[cfg(feature = "learn")]
pub fn glossary_screen() -> Node<Action> {
    let (title, intro, sections) = split(GLOSSARY);
    let mut parts = vec![Node::title(title), Node::Markdown { text: format!("{intro}\n") }];
    let toc: String = sections.iter().map(|s| format!("- [{}](#section-{})\n", s.title, s.anchor)).collect();
    parts.push(Node::card(vec![Node::muted("On this page"), Node::Markdown { text: toc }, Node::Markdown { text: letters(GLOSSARY) }]));
    for section in &sections {
        let text: String = section.body.lines().map(|l| l.strip_prefix("##").unwrap_or(l)).collect::<Vec<_>>().join("\n");
        parts.push(Node::card(vec![
            Node::anchor(&section.anchor),
            Node::heading(section.title),
            Node::Markdown { text: format!("{text}\n") },
        ]));
    }
    Node::column(parts)
}

#[cfg(feature = "learn")]
async fn glossary_page(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    crate::pages::show(&wick, &req, "Glossary", None, glossary_screen()).await
}

/// A lesson's file names in a text, made into this server's addresses.
#[cfg(feature = "learn")]
fn course_links(text: &str) -> String {
    let mut out = text.replace("[`GLOSSARY.md`](../../GLOSSARY.md)", "[the glossary](/learn/glossary)");
    for (name, _) in COURSE {
        out = out.replace(&format!("]({name}.md)"), &format!("](/learn/course/{name})"));
    }
    out
}

#[cfg(feature = "learn")]
async fn course_index(req: HttpRequest, wick: web::Data<Wick>) -> HttpResponse {
    let body = Node::column(vec![
        Node::Markdown { text: "[The book](/learn#section-book) · The course\n".into() },
        Node::title("Learn networking: the course"),
        Node::card(vec![Node::Markdown { text: course_links(COURSE_README.split_once('\n').map_or("", |(_, rest)| rest)) }]),
    ]);
    crate::pages::show(&wick, &req, "The course", None, body).await
}

/// `GET /learn/course/{lesson}`: one lesson of the course, with the
/// lessons before and after.
#[cfg(feature = "learn")]
async fn course_page(req: HttpRequest, wick: web::Data<Wick>, lesson: web::Path<String>) -> HttpResponse {
    let Some(at) = COURSE.iter().position(|(name, _)| *name == lesson.as_str() || name.starts_with(&format!("{}-", lesson.as_str())))
    else {
        return not_found(&wick, &req).await;
    };
    let (_, text) = COURSE[at];
    let title = text.lines().next().and_then(|l| l.strip_prefix("# ")).unwrap_or("Lesson");
    let rest = text.split_once('\n').map_or("", |(_, rest)| rest);
    let mut links = Vec::new();
    if let Some(i) = at.checked_sub(1) {
        links.push(format!("[Before](/learn/course/{})", COURSE[i].0));
    }
    links.push("[All lessons](/learn/course)".to_string());
    if let Some((next, _)) = COURSE.get(at + 1) {
        links.push(format!("[Next](/learn/course/{next})"));
    }
    let around = format!("{}\n", links.join(" · "));
    let body = Node::column(vec![
        Node::Markdown { text: format!("[The course](/learn/course) · Lesson {}\n", at + 1) },
        Node::title(title),
        Node::card(vec![Node::Markdown { text: course_links(rest) }]),
        Node::Markdown { text: around },
    ]);
    crate::pages::show(&wick, &req, title, None, body).await
}

#[cfg(test)]
mod tests {
    // The book is only in a build with the Learn add-on.
    #[cfg(feature = "learn")]
    mod learn {
        use super::super::*;

        fn html(node: &Node<Action>) -> String {
            let mut out = String::new();
            crate::html::draw(node, &mut crate::html::Pen::new("csrf"), &mut out);
            out
        }

        #[test]
        fn every_built_concept_has_a_lesson_with_its_live_box_and_a_quiz() {
            for concept in wick_router::registry::built() {
                let id = concept.about().id;
                let lesson = lesson_for(id).unwrap_or_else(|| panic!("{id} has no section of the book"));
                let slug = lesson.trim_start_matches("/learn/").split('#').next().unwrap_or_default();
                let Some(at) = CHAPTERS.iter().position(|c| c.slug == slug) else { panic!("{id}: no chapter {slug}") };
                let page = html(&chapter_screen(at, &|_| None));
                assert!(page.contains(&format!("id=\"section-{id}\"")), "{id}: its anchor");
                assert!(page.contains(&format!("href=\"/c/{id}\"")), "{id}: its panel is linked");
                let (_, _, sections) = split(CHAPTERS[at].text);
                let Some(section) = sections.iter().find(|s| s.concept == Some(id)) else { panic!("{id}: no section") };
                assert!((2..=3).contains(&questions(&quiz_lines(section.body)).len()), "{id}: 2 or 3 questions");
            }
        }

        fn quiz_lines(body: &str) -> Vec<&str> {
            let start = body.find("::: quiz\n").map_or(body.len(), |at| at + 9);
            body[start..].lines().take_while(|l| l.trim() != ":::").collect()
        }

        #[test]
        fn every_quiz_has_one_right_answer_and_a_reason() {
            for chapter in CHAPTERS {
                let mut rest = chapter.text;
                while let Some(at) = rest.find("::: quiz\n") {
                    let lines = quiz_lines(&rest[at..]);
                    for q in questions(&lines) {
                        assert_eq!(q.choices.iter().filter(|(right, _)| *right).count(), 1, "{}: {}", chapter.slug, q.ask);
                        assert!(q.choices.len() >= 2 && !q.why.is_empty(), "{}: {}", chapter.slug, q.ask);
                    }
                    rest = &rest[at + 9..];
                }
            }
        }

        #[test]
        fn every_diagram_is_drawn_and_no_tool_is_named() {
            for chapter in CHAPTERS {
                let page = html(&chapter_screen(CHAPTERS.iter().position(|c| c.slug == chapter.slug).unwrap_or(0), &|_| None));
                assert_eq!(
                    chapter.text.matches("```svg").count(),
                    page.matches("<figure class=\"diagram-wrap\"><svg").count(),
                    "{}: a diagram was refused",
                    chapter.slug
                );
                for tool in ["dnsmasq", "nftables", "iptables", "hostapd", "chrony", "NetworkManager", "systemd", "wickd", "/home/"] {
                    assert!(!chapter.text.contains(tool), "{}: names {tool}", chapter.slug);
                }
            }
        }

        #[test]
        fn the_glossary_puts_networking_terms_before_the_routers_words() {
            let page = html(&glossary_screen());
            let terms = page.find("Networking terms").unwrap_or(usize::MAX);
            let ours = page.find("Words this router uses").unwrap_or(0);
            assert!(terms < ours, "networking first");
            assert!(page.contains("href=\"#guide-a\""), "an A to Z line");
        }

        #[test]
        fn a_panel_is_its_page() {
            assert_eq!(panel_for("address-pool"), "/c/address-pool");
            assert_eq!(lesson_for("no-such-thing"), None);
        }
    }
}
