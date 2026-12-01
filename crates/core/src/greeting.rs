//! The hello-world component: a card with a title, a count and two buttons.

use crate::node::{Gap, Node, TextRole};

#[derive(Clone, Debug, PartialEq)]
pub struct Greeting {
    pub name: String,
    pub count: u32,
}

impl Default for Greeting {
    fn default() -> Self {
        Greeting { name: "skeleton".into(), count: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    Increment,
    Reset,
}

impl Greeting {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Increment => self.count = self.count.saturating_add(1),
            Msg::Reset => self.count = 0,
        }
    }

    pub fn view(&self) -> Node<Msg> {
        let times = if self.count == 1 { "time" } else { "times" };
        Node::Card {
            children: vec![
                Node::text(format!("Hello, {}!", self.name), TextRole::Title),
                Node::text(format!("Clicked {} {times}", self.count), TextRole::Body),
                Node::Row {
                    gap: Gap::Sm,
                    children: vec![Node::button("Count +1", Msg::Increment, true), Node::button("Reset", Msg::Reset, false)],
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increment_then_reset() {
        let mut g = Greeting::default();
        g.update(Msg::Increment);
        g.update(Msg::Increment);
        assert_eq!(g.count, 2);
        g.update(Msg::Reset);
        assert_eq!(g.count, 0);
    }

    #[test]
    fn increment_saturates() {
        let mut g = Greeting { count: u32::MAX, ..Greeting::default() };
        g.update(Msg::Increment);
        assert_eq!(g.count, u32::MAX);
    }

    #[test]
    fn view_shows_the_count_and_its_buttons_send_messages() {
        let mut g = Greeting::default();
        g.update(Msg::Increment);
        let view = g.view();
        assert_eq!(view.labels(), ["Hello, skeleton!", "Clicked 1 time", "Count +1", "Reset"]);
        let Node::Card { children } = view else { panic!("not a card") };
        let Node::Row { children: buttons, .. } = &children[2] else { panic!("no button row") };
        assert!(matches!(buttons[0], Node::Button { on_press: Msg::Increment, primary: true, .. }));
    }
}
