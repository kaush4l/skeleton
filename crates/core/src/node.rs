//! The view tree: what a component looks like, as data. It is the whole
//! contract with the front ends, so it stays small. A new component made of
//! these kinds shows on every target with no front-end change; a new kind
//! here is the one change every front end must handle (the compiler lists
//! the `match`es to update).

/// One element. `M` is the message a button sends back to `update`.
#[derive(Clone, Debug, PartialEq)]
pub enum Node<M> {
    /// Children top to bottom, centred on the cross axis.
    Column {
        gap: Gap,
        children: Vec<Node<M>>,
    },
    /// Children left to right.
    Row {
        gap: Gap,
        children: Vec<Node<M>>,
    },
    /// A surface with a border and padding; children top to bottom, start
    /// aligned, at least `Sizes::card_width` wide.
    Card {
        children: Vec<Node<M>>,
    },
    Text {
        text: String,
        role: TextRole,
    },
    Button {
        label: String,
        on_press: M,
        primary: bool,
    },
}

/// Spacing between children, resolved from the theme by each front end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    Sm,
    Md,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    Title,
    Body,
    Muted,
}

impl<M> Node<M> {
    pub fn text(text: impl Into<String>, role: TextRole) -> Self {
        Node::Text { text: text.into(), role }
    }

    pub fn button(label: impl Into<String>, on_press: M, primary: bool) -> Self {
        Node::Button { label: label.into(), on_press, primary }
    }

    /// Lift a child component's tree into its parent's messages, so a
    /// parent can place any child and route the child's buttons back to it.
    pub fn map<N>(self, f: &impl Fn(M) -> N) -> Node<N> {
        let all = |c: Vec<Node<M>>| c.into_iter().map(|n| n.map(f)).collect();
        match self {
            Node::Column { gap, children } => Node::Column { gap, children: all(children) },
            Node::Row { gap, children } => Node::Row { gap, children: all(children) },
            Node::Card { children } => Node::Card { children: all(children) },
            Node::Text { text, role } => Node::Text { text, role },
            Node::Button { label, on_press, primary } => Node::Button { label, on_press: f(on_press), primary },
        }
    }

    /// Every text and button label, depth first. Handy in tests.
    pub fn labels(&self) -> Vec<&str> {
        match self {
            Node::Column { children, .. } | Node::Row { children, .. } | Node::Card { children } => {
                children.iter().flat_map(Node::labels).collect()
            }
            Node::Text { text, .. } => vec![text.as_str()],
            Node::Button { label, .. } => vec![label.as_str()],
        }
    }
}
