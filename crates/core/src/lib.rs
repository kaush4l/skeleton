//! The renderer-neutral core: the one source of truth for every component
//! and for the theme.
//!
//! A component is plain Rust: a state struct, a `Msg` enum, an `update`
//! that applies a message, and a `view` that returns a [`Node`] tree. Front
//! ends (Dioxus, GPUI, the terminal) only translate a [`Node`] tree into
//! their own elements and send the `Msg` a button carries back to
//! [`App::update`]. None of them holds component logic.
//!
//! ```
//! use skeleton_core::{App, app::Msg, greeting};
//! let mut app = App::default();
//! app.update(Msg::Greeting(greeting::Msg::Increment));
//! assert_eq!(app.greeting.count, 1);
//! ```

pub mod app;
pub mod greeting;
pub mod node;
pub mod theme;

pub use app::App;
pub use node::{Gap, Node, TextRole};
pub use theme::{Rgb, Sizes, Theme, ThemeName};
