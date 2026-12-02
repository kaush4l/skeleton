//! wick-core: the shape every router job shares.
//!
//! A router does a few dozen jobs: hand out addresses, look up names, keep
//! strangers out. Each is a **job** (see `GLOSSARY.md`), and each can be done
//! in one or more **ways**. This crate says what every job and way looks
//! like, and keeps the rules every one of them follows, so the server can
//! show, change, plan and apply any of them without knowing which:
//!
//! - [`job`]: the [`Job`] and [`Way`] traits (a job is written once; each
//!   way is one program that can do it), and what crosses their edge
//!   ([`About`], [`WayAbout`], [`Look`], [`Answers`], [`Changes`],
//!   [`Proposal`]).
//! - [`reach`]: what a way may read and change on the machine, how much
//!   harm each change could do, and what it needs installed, declared as
//!   data and enforced.
//! - [`field`]: one line of a settings form, basic or advanced.
//! - [`parameter`]: every number that tunes behaviour, named and explained.
//! - [`plan`]: [`Problem`], [`Plan`], [`Step`] and [`Command`]: what would run.
//! - [`keep`]: the six lifecycle [`Stage`]s, and the apply -> keep -> undo
//!   rules with the keep window's deadline.
//! - [`health`]: when a repeated test turns "up" or "down".
//! - [`history`]: the last readings of one number, and how they went: the
//!   usual value and the bad moments (p50, p95, p99) ([`History`], [`Summary`]).
//! - [`metric`]: one number a job measures now, named plainly and expertly,
//!   with its unit ([`Metric`], [`Reading`]).
//! - [`node`], [`action`], [`screen`]: pages as data (a view tree) that a
//!   renderer turns into HTML or text.
//! - [`theme`]: the colours and sizes every renderer reads.
//!
//! Core never reads a file, runs a program or looks at a clock. Whoever calls
//! it passes those things in, which is why every rule here is tested with
//! plain values.

pub mod action;
pub mod declare;
pub mod field;
pub mod health;
pub mod history;
pub mod job;
pub mod keep;
pub mod metric;
pub mod node;
pub mod parameter;
pub mod plan;
pub mod reach;
pub mod screen;
pub mod state;
pub mod theme;

pub use action::Action;
pub use field::{Choice, Field, FieldKind, Level};
pub use health::{Health, UpDownRule, Verdict};
pub use history::{Better, History, Sample, Summary, Tail};
pub use job::{
    About, AfterKeep, Answer, Answers, AtRestart, Changes, FromWickd, Job, Look, Probe, ProbeKind, Proposal, Way, WayAbout, WayStatus,
    WickdCard, LOOK_ROUNDS,
};
pub use keep::{Event, KeepState, Keeper, Order, Stage, UndoReason, KEEP_WINDOW};
pub use metric::{Metric, Reading};
pub use node::ColumnKind;
pub use node::{ColumnName, Gap, Node, Status, TextRole};
pub use parameter::{Parameter, Tuning};
pub use plan::{Command, Impact, Plan, Problem, Step};
pub use reach::{Allow, Change, Need, Thing};
pub use screen::{Offer, Place};
pub use theme::{Rgb, Sizes, Theme, ThemeName};
