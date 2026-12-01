//! The root component every front end renders. It owns the theme token and
//! places child components; to show a new component everywhere, add it to
//! `App`, `Msg` and `view` here.

use crate::greeting::{self, Greeting};
use crate::node::{Gap, Node, TextRole};
use crate::theme::{Theme, ThemeName};

/// The window title and logical size the GUI front ends open with.
pub const TITLE: &str = "skeleton";
pub const WINDOW_SIZE: (f32, f32) = (640.0, 480.0);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub theme: ThemeName,
    pub greeting: Greeting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    ToggleTheme,
    Greeting(greeting::Msg),
}

impl App {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::ToggleTheme => self.theme = self.theme.toggled(),
            Msg::Greeting(m) => self.greeting.update(m),
        }
    }

    pub fn tokens(&self) -> &'static Theme {
        self.theme.tokens()
    }

    pub fn view(&self) -> Node<Msg> {
        let next = self.theme.toggled().label();
        Node::Column {
            gap: Gap::Md,
            children: vec![
                self.greeting.view().map(&Msg::Greeting),
                Node::Row {
                    gap: Gap::Sm,
                    children: vec![
                        Node::text(format!("theme: {}", self.theme.label()), TextRole::Muted),
                        Node::button(format!("Use {next}"), Msg::ToggleTheme, false),
                    ],
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_theme_switches_tokens() {
        let mut app = App::default();
        assert_eq!(app.tokens().name, ThemeName::Light);
        app.update(Msg::ToggleTheme);
        assert_eq!(app.tokens().name, ThemeName::Dark);
        assert_ne!(app.tokens().background, ThemeName::Light.tokens().background);
        assert_eq!(app.tokens().size, ThemeName::Light.tokens().size);
    }

    #[test]
    fn child_messages_route_through_map() {
        let mut app = App::default();
        let Node::Column { children, .. } = app.view() else { panic!() };
        let Node::Card { children: card } = &children[0] else { panic!() };
        let Node::Row { children: row, .. } = &card[2] else { panic!() };
        let Node::Button { on_press, .. } = row[0] else { panic!() };
        assert_eq!(on_press, Msg::Greeting(greeting::Msg::Increment));
        app.update(on_press);
        assert_eq!(app.greeting.count, 1);
    }
}
