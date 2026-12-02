//! The Status page's shape (UX-35): the four tiles under its title, the
//! cards kept open (what waits, how the network has been, a held guard),
//! every other card folded shut, and where the parts' cards go. Part of
//! the pages (`pages.rs`), which gathers what the page shows.

use wick_core::{About, Action, Node, Status};

/// Put the parts' cards (`Cards::status`) under the Status page's
/// "Waiting for you".
pub(super) fn after_waiting(screen: Node<Action>, cards: Vec<Node<Action>>) -> Node<Action> {
    match screen {
        Node::Column { gap, mut children } => {
            let at = children.len().min(2);
            children.splice(at..at, cards);
            Node::Column { gap, children }
        }
        other => {
            let mut children = vec![other];
            children.extend(cards);
            Node::column(children)
        }
    }
}

/// The Status page's four tiles (UX-35): the internet, Wi-Fi and devices,
/// each as its job's first card says it (that card's first badge), and how
/// many things wait for the owner. A home job the layout does not show
/// has no tile.
pub(super) fn status_tiles(states: &[(About, Node<Action>)], waiting: usize) -> Node<Action> {
    fn first_badge(node: &Node<Action>) -> Option<(&str, Status)> {
        match node {
            Node::Badge { text, status } => Some((text, *status)),
            Node::Card { children } | Node::Column { children, .. } | Node::Row { children, .. } => children.iter().find_map(first_badge),
            _ => None,
        }
    }
    let mut items = Vec::new();
    for (job, plain) in wick_router::layout::STATUS_TILES {
        let Some((about, (words, status))) = states.iter().find(|(a, _)| a.id == job).and_then(|(a, card)| Some((a, first_badge(card)?)))
        else {
            continue;
        };
        let good = match status {
            Status::Ok => Some(true),
            Status::Problem => Some(false),
            Status::Warning | Status::Neutral => None,
        };
        items.push(wick_core::Metric::new(job, plain, about.title, wick_core::Reading::State { words: words.to_string(), good }));
    }
    let count = u64::try_from(waiting).unwrap_or(u64::MAX);
    items.push(wick_core::Metric::new("waiting", "Waiting for you", "changes and plans", wick_core::Reading::Count(count)));
    Node::Metrics { items }
}

/// The cards the Status page keeps open: what waits, and how the network
/// has been. A card that starts with a badge (a held guard) stays open too.
const STATUS_OPEN: [&str; 2] = ["Waiting for you", "How the network has been"];

/// The Status page's order (UX-35): its title, the four tiles, then what
/// waits and how the network has been; every other card (the auto check,
/// how fast wickd answers, each home job, every page, the journal) is a
/// shut fold under its own first words, as a job page's reference parts are.
pub(super) fn status_tree(screen: Node<Action>, tiles: Node<Action>) -> Node<Action> {
    let Node::Column { gap, children } = screen else { return screen };
    let starts_with_badge = |card: &[Node<Action>]| matches!(card.first(), Some(Node::Row { children, .. }) if matches!(children.first(), Some(Node::Badge { .. })));
    let mut shown = Vec::with_capacity(children.len() + 1);
    let mut tiles = Some(tiles);
    for child in children {
        let summary = child.labels().first().map(|l| l.to_string()).unwrap_or_default();
        match child {
            Node::Card { children: card } if !STATUS_OPEN.contains(&summary.as_str()) && !starts_with_badge(&card) => {
                shown.push(Node::Fold { summary, children: vec![Node::Card { children: card }] });
            }
            other => shown.push(other),
        }
        // The tiles come right under the title.
        shown.extend(tiles.take_if(|_| shown.len() == 1));
    }
    Node::Column { gap, children: shown }
}

/// K-86: while the first guard is held and wick's gatekeeper does not run,
/// nothing of wick's guards the router at boot; the Status page says so
/// under "Waiting for you", with the one command that turns it on. (When
/// whether the gatekeeper runs cannot be told, the guard's own banner on
/// every page says that.)
pub(super) fn held_guard_card(held: bool, gatekeeper_runs: Result<bool, String>) -> Option<Node<Action>> {
    (held && gatekeeper_runs == Ok(false)).then(|| {
        Node::card(vec![Node::row(vec![
            Node::badge("first guard held", Status::Warning),
            Node::body(format!(
                "The first guard is held: nothing of wick's guards the router at boot. Turn it on with: {}",
                crate::install::TURN_ON
            )),
        ])])
    })
}
