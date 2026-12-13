//! The Best channel card: the channel goal, the planner's recommendation
//! with the form that plans the move, this channel's place, and the
//! ranking table ([`super::channel_plan`] ranks; this file only says it).

use wick_core::{Action, ColumnName, Field, Node, Status};

use super::channel_plan::{self, Advice, Ranking};
use super::{band_label, fields, wait_words, Band, Seen, Settings, ABOUT};

/// The channel planner's card: the goal, the recommendation (with the form
/// that plans the move), this channel's place, and the ranking.
pub(super) fn card(s: &Settings, seen: &Seen) -> Vec<Node<Action>> {
    let mut card = vec![Node::anchor("channels"), Node::heading("Best channel")];
    let Some(ranking) = channel_plan::rank_seen(s, seen) else {
        card.push(Node::body(
            "The radio's rules (iw phy) could not be read, so which channels it may use is not known and none is compared.",
        ));
        return card;
    };
    card.push(Node::muted(format!(
        "Goal: {} (\"Channel goal\" in the settings). Each channel and width the radio may use gets points against it; fewer is better.",
        ranking.goal.word()
    )));
    match ranking.advice() {
        Advice::Stay => card.push(Node::row(vec![Node::badge("this channel is fine", Status::Ok), Node::body(ranking.says())])),
        Advice::Move { to, .. } => {
            card.push(Node::row(vec![Node::badge("a better channel exists", Status::Warning), Node::body(ranking.says())]));
            card.push(move_form(s, &to.block));
            card.push(Node::muted("Nothing moves until you apply that plan. The access point restarts on the new channel and every device joins again (a few seconds; a radar channel first listens for a minute or more, as the table says). Press Keep once you are back on the Wi-Fi; without Keep, or with Undo, the old channel comes back."));
        }
    }
    card.push(Node::body(match ranking.place() {
        Some(place) => format!(
            "This network's {} is number {place} of the {} the radio may use.",
            ranking.current.block.said(),
            ranking.best_first.len()
        ),
        None => {
            format!("This network's {} is not one the radio may start a network on now (its rules, iw phy).", ranking.current.block.said())
        }
    }));
    card.push(ranking_table(&ranking, &ranking.best_first, true));
    if !ranking.wider.is_empty() {
        card.push(Node::muted(format!(
            "Wider than wick sets today: the radio and the rules allow {} MHz here, scored the same way for comparison; wick writes up to {} MHz.",
            ranking.wider[0].block.width,
            channel_plan::WIDEST_SETTABLE_MHZ
        )));
        card.push(ranking_table(&ranking, &ranking.wider, false));
    }
    card.push(Node::muted(planner_sources(&ranking)));
    card
}

/// How many blocks the ranking table shows (the block in use is added
/// when it is further down).
const ROWS_SHOWN: usize = 10;

fn ranking_table(ranking: &Ranking, list: &[channel_plan::Candidate], with_current: bool) -> Node<Action> {
    let mut rows: Vec<(usize, &channel_plan::Candidate)> = list.iter().enumerate().take(ROWS_SHOWN).collect();
    if with_current && ranking.place().is_none_or(|p| p > ROWS_SHOWN) {
        let at = ranking.place().map_or(0, |p| p - 1);
        rows.push((at, &ranking.current));
    }
    let rows = rows
        .into_iter()
        .map(|(at, c)| {
            let mine = if c.block == ranking.current.block { " (this network)" } else { "" };
            let place = if with_current && ranking.place().is_none() && c.block == ranking.current.block {
                "-".into()
            } else {
                (at + 1).to_string()
            };
            vec![
                Node::body(place),
                Node::body(match c.block.band {
                    Band::Five => format!("{}{mine}", c.block.channel),
                    Band::TwoPointFour => format!("{} (2.4 GHz){mine}", c.block.channel),
                }),
                Node::body(format!("{} MHz", c.block.width)),
                Node::body(c.block.centre_mhz().map_or("unknown".into(), |f| format!("{f} MHz"))),
                Node::body(c.sharing.len().to_string()),
                Node::body(c.overlapping.len().to_string()),
                Node::body(channel_plan::share(c.busy_per_mille)),
                Node::body(channel_plan::dbm(c.noise_dbm)),
                Node::body(if c.radar { format!("yes: {} check", wait_words(c.radar_wait_seconds)) } else { "no".into() }),
                Node::body(channel_plan::whole(c.points.total()).to_string()),
                Node::body(channel_plan::expect(c)),
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("place", "rank"),
        ColumnName::new("channel", "primary channel"),
        ColumnName::new("width", "channel width"),
        ColumnName::new("centre", "centre frequency"),
        ColumnName::new("same channel", "co-channel BSSs"),
        ColumnName::new("overlapping", "overlapping BSSs"),
        ColumnName::new("busy", "busy time share"),
        ColumnName::new("noise", "noise floor"),
        ColumnName::new("radar", "DFS"),
        ColumnName::new("points", "cost"),
        ColumnName::new("what to expect", "effect"),
    ];
    Node::Table { columns, rows }
}

/// What the ranking was made from, in a sentence.
fn planner_sources(ranking: &Ranking) -> String {
    let heard = match ranking.heard {
        0 => "no networks heard (no survey the router still knows of)".to_string(),
        1 => "1 network heard in the last survey".to_string(),
        n => format!("{n} networks heard in the last survey"),
    };
    format!(
        "Made from: the radio's rules (iw phy: radar, the power each channel allows), how busy {} channels were when the radio last listened there and their noise (iw survey dump, read without disturbing anyone; on the channel in use, this network's own devices count too), and {heard}.",
        ranking.loads_counted
    )
}

/// The form that plans the move: the band, channel and width fields of
/// the settings form, filled with the recommendation. Sending it is the
/// same check, plan, apply and keep as typing them in the settings.
fn move_form(s: &Settings, to: &channel_plan::Block) -> Node<Action> {
    let mut fields: Vec<Field> = fields(s).into_iter().filter(|f| matches!(f.key.as_str(), "band" | "channel" | "width")).collect();
    for field in &mut fields {
        field.value = match field.key.as_str() {
            "band" => band_label(to.band).to_string(),
            "channel" => to.channel.to_string(),
            _ => to.width.to_string(),
        };
    }
    Node::Form { on_submit: Action::Propose { job: ABOUT.id.into() }, fields, submit: format!("Plan the move to {}", to.said()) }
}
