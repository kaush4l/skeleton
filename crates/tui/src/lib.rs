//! Terminal front end: lays the core's view tree out in cells and draws it
//! with ratatui, coloured from the theme tokens. Pixel sizes become cells
//! (8 px a column, 16 px a row, rounded down), so spacing follows the same
//! tokens as the GUI targets. Buttons are pressed with Tab/arrows + Enter
//! or a mouse click; each press sends the node's message to `App::update`.

use std::io;

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, BorderType, Widget};
use ratatui::{Frame, Terminal};
use skeleton_core::{app::Msg, App, Gap, Node, Rgb, Sizes, TextRole, Theme};

const PX_PER_COL: f32 = 8.0;
const PX_PER_ROW: f32 = 16.0;
const HINT: &str = "Tab/arrows move · Enter or click presses · q quits";

/// Run full screen until `q`, Esc or Ctrl-C.
pub fn run() -> io::Result<()> {
    let mut terminal = ratatui::init();
    execute!(io::stdout(), EnableMouseCapture)?;
    let result = event_loop(&mut terminal);
    execute!(io::stdout(), DisableMouseCapture)?;
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut ratatui::DefaultTerminal) -> io::Result<()> {
    let mut app = App::default();
    let mut focus = 0usize;
    loop {
        let mut buttons = Vec::new();
        terminal.draw(|f| draw(f, &app, focus, &mut buttons))?;
        let n = buttons.len().max(1);
        match event::read()? {
            Event::Key(k) if k.kind == KeyEventKind::Press => match k.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
                KeyCode::Tab | KeyCode::Right | KeyCode::Down => focus = (focus + 1) % n,
                KeyCode::BackTab | KeyCode::Left | KeyCode::Up => focus = (focus + n - 1) % n,
                KeyCode::Enter | KeyCode::Char(' ') => {
                    if let Some((_, msg)) = buttons.get(focus) {
                        app.update(*msg);
                    }
                }
                _ => {}
            },
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                let at = Position::new(m.column, m.row);
                if let Some(i) = buttons.iter().position(|(r, _)| r.contains(at)) {
                    focus = i;
                    app.update(buttons[i].1);
                }
            }
            _ => {}
        }
    }
}

/// One frame of a fresh app, as plain text: the captured terminal frame.
pub fn dump(width: u16, height: u16) -> String {
    dump_app(&App::default(), width, height)
}

pub fn dump_app(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test backend");
    terminal.draw(|f| draw(f, app, usize::MAX, &mut Vec::new())).expect("draw");
    let buf = terminal.backend().buffer();
    (0..height).map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect::<String>().trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

fn draw(f: &mut Frame, app: &App, focus: usize, buttons: &mut Vec<(Rect, Msg)>) {
    let t = app.tokens();
    let area = f.area();
    let buf = f.buffer_mut();
    buf.set_style(area, Style::default().bg(c(t.background)).fg(c(t.text)));
    let tree = app.view();
    let (w, h) = measure(&tree, &t.size);
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h + 2) / 2;
    let mut ctx = Ctx { buf, theme: t, focus, buttons };
    place(&tree, Rect::new(x, y, w.min(area.width), h.min(area.height)), &mut ctx);
    let hint_x = area.x + area.width.saturating_sub(HINT.chars().count() as u16) / 2;
    if area.height > 0 {
        ctx.buf.set_string(hint_x, area.bottom() - 1, HINT, Style::default().fg(c(t.muted)));
    }
}

fn c(colour: Rgb) -> Color {
    Color::Rgb(colour.0, colour.1, colour.2)
}

fn cols(px: f32) -> u16 {
    (px / PX_PER_COL) as u16
}

fn rows(px: f32) -> u16 {
    (px / PX_PER_ROW) as u16
}

/// Gap between children: (rows when stacked, columns when side by side).
fn gap(g: Gap, s: &Sizes) -> (u16, u16) {
    (rows(s.gap(g)), cols(s.gap(g)))
}

fn label_width(text: &str) -> u16 {
    Span::raw(text).width() as u16
}

/// Width and height in cells.
fn measure(node: &Node<Msg>, s: &Sizes) -> (u16, u16) {
    let stack = |children: &[Node<Msg>], gap_rows: u16| {
        let sizes: Vec<_> = children.iter().map(|n| measure(n, s)).collect();
        let w = sizes.iter().map(|z| z.0).max().unwrap_or(0);
        let h = sizes.iter().map(|z| z.1).sum::<u16>() + gap_rows * sizes.len().saturating_sub(1) as u16;
        (w, h)
    };
    match node {
        Node::Column { gap: g, children } => stack(children, gap(*g, s).0),
        Node::Card { children } => {
            let (w, h) = stack(children, rows(s.gap_md));
            ((w + 2 * cols(s.padding) + 2).max(cols(s.card_width)), h + 2 * rows(s.padding) + 2)
        }
        Node::Row { gap: g, children } => {
            let sizes: Vec<_> = children.iter().map(|n| measure(n, s)).collect();
            let w = sizes.iter().map(|z| z.0).sum::<u16>() + gap(*g, s).1 * sizes.len().saturating_sub(1) as u16;
            (w, sizes.iter().map(|z| z.1).max().unwrap_or(0))
        }
        Node::Text { text, .. } => (label_width(text), 1),
        Node::Button { label, .. } => (label_width(label) + 4, 1),
    }
}

struct Ctx<'a> {
    buf: &'a mut Buffer,
    theme: &'static Theme,
    focus: usize,
    buttons: &'a mut Vec<(Rect, Msg)>,
}

/// Draw `node` into `area` (already sized by `measure`).
fn place(node: &Node<Msg>, area: Rect, ctx: &mut Ctx) {
    let t = ctx.theme;
    let s = &t.size;
    match node {
        Node::Column { gap: g, children } => stack(children, area, gap(*g, s).0, true, ctx),
        Node::Card { children } => {
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(c(t.border)))
                .style(Style::default().bg(c(t.surface)).fg(c(t.text)))
                .render(area, ctx.buf);
            let (px, py) = (cols(s.padding) + 1, rows(s.padding) + 1);
            let inner = Rect::new(area.x + px, area.y + py, area.width.saturating_sub(2 * px), area.height.saturating_sub(2 * py));
            stack(children, inner, rows(s.gap_md), false, ctx);
        }
        Node::Row { gap: g, children } => {
            let mut x = area.x;
            for child in children {
                let (w, h) = measure(child, s);
                place(child, Rect::new(x, area.y, w, h), ctx);
                x += w + gap(*g, s).1;
            }
        }
        Node::Text { text, role } => {
            let style = match role {
                TextRole::Title => Style::default().fg(c(t.text)).add_modifier(Modifier::BOLD),
                TextRole::Body => Style::default().fg(c(t.text)),
                TextRole::Muted => Style::default().fg(c(t.muted)),
            };
            ctx.buf.set_string(area.x, area.y, text, style);
        }
        Node::Button { label, on_press, primary } => {
            let focused = ctx.buttons.len() == ctx.focus;
            ctx.buttons.push((area, *on_press));
            let mut style = if *primary { Style::default().bg(c(t.accent)).fg(c(t.on_accent)) } else { Style::default().fg(c(t.text)) };
            if focused {
                style = style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
            }
            if *primary {
                ctx.buf.set_string(area.x, area.y, format!("  {label}  "), style);
            } else {
                let edge = Style::default().fg(c(t.border));
                ctx.buf.set_string(area.x, area.y, "[ ", edge);
                ctx.buf.set_string(area.x + 2, area.y, label, style);
                ctx.buf.set_string(area.x + 2 + label_width(label), area.y, " ]", edge);
            }
        }
    }
}

/// Children top to bottom, centred (`center`) or start aligned.
fn stack(children: &[Node<Msg>], area: Rect, gap_rows: u16, center: bool, ctx: &mut Ctx) {
    let mut y = area.y;
    for child in children {
        let (w, h) = measure(child, &ctx.theme.size);
        let x = if center { area.x + area.width.saturating_sub(w) / 2 } else { area.x };
        place(child, Rect::new(x, y, w, h), ctx);
        y += h + gap_rows;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_shows_the_greeting() {
        let frame = dump(60, 16);
        for text in ["Hello, skeleton!", "Clicked 0 times", "Count +1", "[ Reset ]", "theme: light", "[ Use dark ]"] {
            assert!(frame.contains(text), "missing {text:?} in\n{frame}");
        }
    }

    #[test]
    fn frame_follows_updates() {
        let mut app = App::default();
        app.update(Msg::Greeting(skeleton_core::greeting::Msg::Increment));
        app.update(Msg::ToggleTheme);
        let frame = dump_app(&app, 60, 16);
        assert!(frame.contains("Clicked 1 time") && frame.contains("theme: dark"), "{frame}");
    }
}
