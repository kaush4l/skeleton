//! The frame around a page: the head, the skip link, the top bar and its
//! tools, the menu of the chosen layout (a rail, a sheet, tabs or a side
//! menu), the banners and the keep countdown's script. Part of the
//! renderer (`html.rs`), which draws the page's own tree inside it.

use super::*;

/// Everything the frame around a page needs.
pub struct Frame<'a> {
    pub layout: &'a Layout,
    pub layouts: &'a [Layout],
    /// The menu item this page belongs to, if any (its number in the
    /// layout): it is marked current, and its section is open.
    pub current: Option<usize>,
    pub machine: &'a str,
    pub mode: Mode,
    pub csrf: &'a str,
    pub logged_in: bool,
    /// The login's role: which views the top nav shows (`views.rs`).
    pub role: Option<crate::roles::Role>,
    /// "auto", "light" or "dark".
    pub theme: &'a str,
    /// Glass, or solid layers: the visitor's choice in Layout and theme
    /// (UX-36), the look reduced transparency gives.
    pub glass: bool,
    /// Shown above the page: keep, approval, an undo by the timer.
    pub banners: Vec<Node<Action>>,
    /// Load the countdown script (a change waits for Keep).
    pub countdown: bool,
    /// This page's own path, so the layout and theme picker comes back here.
    pub path: &'a str,
    /// The router at a glance, for a skin's box at the top (`look.rs`).
    pub glance: Option<crate::look::Glance>,
}

/// A whole page: head, a skip link, header, menu, banners and body.
pub fn page(title: &str, frame: &Frame, body: &Node<Action>) -> String {
    let mut out = String::with_capacity(16 * 1024);
    let mut theme = match frame.theme {
        "light" | "dark" => format!(" data-theme=\"{}\"", frame.theme),
        _ => String::new(),
    };
    if !frame.glass {
        theme.push_str(" data-glass=\"off\"");
    }
    // The layout's skin (A145, `look.rs`): a class every rule of its
    // stylesheet starts with, and the stylesheet after wick's own.
    // `data-skin` says a skin draws this page, so wick's own look stands
    // aside (`html::stylesheet`); a page no skin draws has the class
    // `wick`, which wick's own look is kept to; `data-layout` names the
    // frame's shape.
    let skin = Skin::of(frame.layout);
    let skin_attributes =
        skin.map_or_else(|| " class=\"wick\"".to_string(), |s| format!(" class=\"{}\" data-skin=\"{}\"", s.class(), s.name()));
    out.push_str(&format!(
        "<!doctype html><html lang=\"en\"{skin_attributes} data-layout=\"{}\"{theme}><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">{}<title>{} · wick-router</title><link rel=\"stylesheet\" href=\"{}\">",
        shape_class(frame.layout.frame),
        if skin.is_some() { String::new() } else { theme_color(Some(frame.theme)) },
        escape(title),
        crate::assets::asset_url("/style.css")
    ));
    if let Some(skin) = skin {
        out.push_str(&format!("<link rel=\"stylesheet\" href=\"{}\">", crate::assets::asset_url(&skin.href())));
    }
    if frame.countdown {
        out.push_str(&format!("<script src=\"{}\" defer></script>", crate::assets::asset_url("/keep.js")));
    }
    out.push_str("</head><body><a class=\"skip\" href=\"#main\">Skip to the page</a>");
    header(title, frame, &mut out);
    let shape = frame.layout.frame;
    // The menu comes before the page in every layout, so the keyboard and
    // a screen reader meet it where the eye does (UI-22): Simple's rail
    // sits left of the page at a desk, and is a sheet in the top layer
    // below that. The skip link, the first stop, goes past it. On the
    // status page (`home`) every section of it is open.
    let home = if shape == Shape::Simple && frame.path == "/" { " home" } else { "" };
    out.push_str(&format!("<div class=\"frame {}{home}\">", shape_class(shape)));
    if !skin.is_some_and(Skin::menu_on_top) {
        menu(frame, &mut out);
    }
    out.push_str("<main id=\"main\">");
    let mut pen = Pen::new(frame.csrf);
    pen.plain_controls = skin.is_some();
    pen.toggle_pair = skin.is_some_and(Skin::toggle_as_pair);
    pen.ids.insert("main".into());
    let mut drawn = String::new();
    draw(body, &mut pen, &mut drawn);
    let (keep, mut notes) = banners(frame, &mut pen);
    out.push_str(&keep);
    // The simulated machine says what it remembers and what it answers as recorded.
    if frame.machine == "simulated" {
        notes.push_str(&format!("<p class=\"muted\">{}</p>", escape(wick_router::simulated::WHAT_IT_PRETENDS)));
    }
    // The page's own title first, then what waits for the owner.
    let at = drawn.find("</h1>").map_or(0, |end| end + "</h1>".len());
    drawn.insert_str(at, &notes);
    out.push_str(&drawn);
    if skin.is_some_and(Skin::has_help_column) {
        crate::look::help_column(body, &mut out);
    }
    out.push_str("</main></div></body></html>");
    out
}

/// The banners, drawn in two places. A change waiting for Keep is one line
/// of its own, first in the page, so it can float in sight for the whole
/// page and a keyboard meets Keep early (UX-26); with it, the polite live
/// region that warns before the time is up. Every other banner (an agent's
/// plan, a warning) stays in the page under its title and scrolls with it.
fn banners(frame: &Frame, pen: &mut Pen) -> (String, String) {
    let (mut keep, mut others) = (String::new(), String::new());
    for banner in &frame.banners {
        let mut drawn = String::new();
        draw(banner, pen, &mut drawn);
        let into = if drawn.contains("action=\"/keep\"") { &mut keep } else { &mut others };
        into.push_str(&drawn);
    }
    if !keep.is_empty() || frame.countdown {
        let warning = if frame.countdown {
            format!("<p class=\"spoken\" id=\"keep-warning\" aria-live=\"polite\" data-at=\"{KEEP_WARNING_SECONDS}\" data-say=\"{KEEP_WARNING_SECONDS} seconds left to keep the change. Press Keep, or it is undone.\"></p>")
        } else {
            String::new()
        };
        // The window's whole length, for the bar that empties (keep.js).
        let of = keep
            .split(wick_core::screen::KEEP_WINDOW_WORDS)
            .nth(1)
            .map(|rest| rest.chars().take_while(char::is_ascii_digit).collect::<String>());
        let of = of.filter(|n| !n.is_empty()).map(|n| format!(" data-of=\"{n}\"")).unwrap_or_default();
        keep = format!("<aside class=\"banners keep\" aria-label=\"Waiting for Keep\"{of}>{warning}{keep}</aside>");
    }
    if !others.is_empty() {
        others = format!("<aside class=\"banners\" aria-label=\"Waiting for you\">{others}</aside>");
    }
    (keep, others)
}

/// The theme the visitor chose (`wick_theme`: auto, light or dark), for a
/// page drawn without the frame.
pub fn theme_of(req: &actix_web::HttpRequest) -> Option<String> {
    crate::guard::cookie(req.headers(), "wick_theme")
}

/// The colour a phone paints its bars and overscroll with, the same as
/// the page's ground: black in the dark theme, the light paper otherwise
/// (UI-5). Under the system's choice both are given, and the browser takes
/// the one for its own scheme.
fn theme_color(theme: Option<&str>) -> String {
    const DARK: &str = "#000000";
    const LIGHT: &str = "#eef1f6";
    match theme {
        Some("dark") => format!("<meta name=\"theme-color\" content=\"{DARK}\">"),
        Some("light") => format!("<meta name=\"theme-color\" content=\"{LIGHT}\">"),
        _ => format!(
            "<meta name=\"theme-color\" content=\"{LIGHT}\" media=\"(prefers-color-scheme: light)\"><meta name=\"theme-color\" content=\"{DARK}\" media=\"(prefers-color-scheme: dark)\">"
        ),
    }
}

/// The start of a page drawn without the frame (logging in, a backup to
/// bring back, the live graphs): the same head as a framed page, in the
/// visitor's theme and wick's own look, then `<body>`. `extra_head` is
/// written into the head as it is (our own markup, never a visitor's).
/// `bar`: a login's page (not the login or a refusal) gets the bar's
/// brand and the views its role may see, so it says where it is and has a
/// way round (UX-46).
pub fn bare_page_start(title: &str, theme: Option<&str>, extra_head: &str, bar: Option<crate::roles::Role>) -> String {
    let theme_name = theme;
    let theme = match theme {
        Some(chosen @ ("light" | "dark")) => format!(" data-theme=\"{chosen}\""),
        _ => String::new(),
    };
    let mut out = format!(
        "<!doctype html><html lang=\"en\" class=\"wick\" data-layout=\"simple\"{theme}><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">{}<title>{} · wick-router</title><link rel=\"stylesheet\" href=\"{}\">{extra_head}</head><body>",
        theme_color(theme_name),
        escape(title),
        crate::assets::asset_url("/style.css")
    );
    if let Some(role) = bar {
        out.push_str(&format!("<a class=\"skip\" href=\"#main\">Skip to the page</a><header class=\"top bare\"><a class=\"brand\" href=\"{}\"><span class=\"mark\" aria-hidden=\"true\"></span><span class=\"name\">wick-router</span></a><nav class=\"tools\" aria-label=\"Views\">", crate::roles::home_of(Some(role))));
        let here = path_of_title(title);
        for view in crate::roles::shown_to(Some(role)) {
            let current = if here == Some(view) { " aria-current=\"page\"" } else { "" };
            out.push_str(&format!("<a href=\"{}\" class=\"sign-{}\"{current}><span>{}</span></a>", view.path(), view.sign(), view.label()));
        }
        out.push_str("</nav></header>");
    }
    out
}

pub(super) fn shape_class(shape: Shape) -> &'static str {
    match shape {
        Shape::Tabs => "tabs",
        Shape::Sidebar => "sidebar",
        Shape::Simple => "simple",
    }
}

/// Which view a page drawn without the frame belongs to, by its title:
/// only the Dashboard is such a page among the views.
fn path_of_title(title: &str) -> Option<crate::roles::View> {
    (title == "Dashboard").then_some(crate::roles::View::Dashboard)
}

/// Does this login get the menu of settings? Only an admin's: every item
/// in it is a job's settings.
fn admin_menu(frame: &Frame) -> bool {
    frame.logged_in && frame.role == Some(crate::roles::Role::Admin)
}

/// Is this page in the menu of settings rather than a view's own page (a
/// job's page, a plan, an old menu item)? Then the Menu tab is current.
fn settings_menu(frame: &Frame) -> bool {
    let path = frame.path.split(['?', '#']).next().unwrap_or(frame.path);
    admin_menu(frame)
        && frame.layout.frame == Shape::Simple
        && path != "/"
        && crate::roles::View::ALL.iter().all(|v| v.path() != path)
        && crate::roles::view_of(path) == crate::roles::View::Control
}

/// The top bar: the name, the mode the machine is in, the tools, and (when
/// logged in) the layout and theme picker, folded under one button, and
/// Log out.
fn header(title: &str, frame: &Frame, out: &mut String) {
    let mode = match frame.mode {
        Mode::Observe => "<span class=\"badge neutral\">observe mode: nothing on the machine is changed</span>",
        Mode::Apply => "<span class=\"badge warning\">apply mode</span>",
    };
    let machine = if frame.machine == "simulated" { "<span class=\"badge warning\">simulated machine</span>" } else { "" };
    if Skin::of(frame.layout).is_some() {
        skin_header(frame, mode, machine, out);
        return;
    }
    // The page's own title, shown in the bar once the large title has
    // scrolled away (style.css), so every screen says where it is. A tap on
    // it goes back to the top. Screen readers have the h1; keyboards skip it.
    out.push_str(&format!(
        "<header class=\"top\"><a class=\"brand\" href=\"{}\"><span class=\"mark\" aria-hidden=\"true\"></span><span class=\"name\">wick-router</span></a><a class=\"page-title\" href=\"#main\" tabindex=\"-1\" aria-hidden=\"true\">{}</a>",
        crate::roles::home_of(frame.role),
        escape(title)
    ));
    if let Some(glance) = &frame.glance {
        crate::look::draw_glance(glance, out);
    }
    // Each mode badge is one word where the bar is short of room (a phone,
    // the one-row bar of a wide screen; style.css), its sentence kept for
    // screen readers and in its title.
    let badge = |status: &str, short: &str, long: &str| {
        format!("<span class=\"badge {status}\" title=\"{long}\"><span class=\"short\" aria-hidden=\"true\">{short}</span><span class=\"long\">{long}</span></span>")
    };
    let mode = match frame.mode {
        Mode::Observe => badge("neutral", "Observe", "observe mode: nothing on the machine is changed"),
        Mode::Apply => badge("warning", "Apply", "apply mode"),
    };
    let machine = if frame.machine == "simulated" { badge("warning", "Simulated", "simulated machine") } else { String::new() };
    // The one top nav: the views this login's role may see (`views.rs`),
    // the one the page belongs to marked current.
    out.push_str(&format!("<div class=\"modes\">{mode}{machine}</div><nav class=\"tools\" aria-label=\"Views\">"));
    let here = crate::roles::view_of(frame.path);
    for view in crate::roles::shown_to(frame.role) {
        let current = if view == here && !settings_menu(frame) { " aria-current=\"page\"" } else { "" };
        out.push_str(&format!("<a href=\"{}\" class=\"sign-{}\"{current}><span>{}</span></a>", view.path(), view.sign(), view.label()));
    }
    // Simple's menu of settings opens from a tab where it is not a rail
    // beside the page (a popover: Escape and a tap outside close it, with
    // no script). It is the admin's: on a page of settings (a job's page)
    // it is the current tab.
    if admin_menu(frame) && frame.layout.frame == Shape::Simple {
        let current = if settings_menu(frame) { " aria-current=\"true\"" } else { "" };
        out.push_str(&format!(
            "<button type=\"button\" class=\"menu-tab sign-menu\" popovertarget=\"menu\"{current}><span>Menu</span></button>"
        ));
    }
    out.push_str("</nav>");
    // Layout and theme: a sheet in the top layer (a popover), so Escape and
    // a tap outside close it and focus goes back to its button.
    if frame.logged_in {
        out.push_str(&format!(
            "<div class=\"account\"><button type=\"button\" class=\"secondary display-tab\" popovertarget=\"layout-theme\"><span>Layout and theme</span></button><form method=\"post\" action=\"/prefs\" class=\"prefs\" id=\"layout-theme\" popover aria-label=\"Layout and theme\">{}<input type=\"hidden\" name=\"back\" value=\"{}\"><label>Layout <select name=\"layout\">",
            csrf_field(frame.csrf),
            escape(frame.path)
        ));
        for layout in frame.layouts {
            let selected = if layout.id == frame.layout.id { " selected" } else { "" };
            out.push_str(&format!("<option value=\"{}\"{selected}>{}</option>", escape(&layout.id), escape(&layout.title)));
        }
        out.push_str("</select></label><fieldset class=\"choice\"><legend>Theme</legend><div class=\"segmented\">");
        for theme in ["auto", "light", "dark"] {
            let checked = if theme == frame.theme { " checked" } else { "" };
            out.push_str(&format!("<label><input type=\"radio\" name=\"theme\" value=\"{theme}\"{checked}><span>{theme}</span></label>"));
        }
        out.push_str("</div></fieldset><fieldset class=\"choice\"><legend>Glass</legend><div class=\"segmented\">");
        for (glass, on) in [("on", true), ("off", false)] {
            let checked = if frame.glass == on { " checked" } else { "" };
            out.push_str(&format!("<label><input type=\"radio\" name=\"glass\" value=\"{glass}\"{checked}><span>{glass}</span></label>"));
        }
        // On a phone Log out is the sheet's last row (UX-49): it sends the
        // bar's own log-out form, which a phone does not show.
        out.push_str("</div></fieldset><button type=\"submit\" class=\"primary\">Use</button><button type=\"submit\" form=\"log-out\" class=\"secondary destructive log-out\">Log out</button></form>");
        out.push_str(&format!(
            "<form method=\"post\" action=\"/logout\" class=\"inline\" id=\"log-out\">{}<button type=\"submit\" class=\"secondary\">Log out</button></form></div>",
            csrf_field(frame.csrf)
        ));
    }
    out.push_str("</header>");
}

/// The top bar a skin draws (A145): the markup its stylesheet was written
/// for, kept as it was: the badges and the tools straight in the bar, the
/// layout and theme picker inline, and the menu inside it when the skin
/// wants it there.
fn skin_header(frame: &Frame, mode: &str, machine: &str, out: &mut String) {
    out.push_str(&format!("<header class=\"top\"><a class=\"brand\" href=\"{}\">wick-router</a>", crate::roles::home_of(frame.role)));
    if let Some(glance) = &frame.glance {
        crate::look::draw_glance(glance, out);
    }
    if Skin::of(frame.layout).is_some_and(Skin::menu_on_top) {
        menu(frame, out);
    }
    out.push_str(&format!("{mode}{machine}<nav class=\"tools\" aria-label=\"Views\">"));
    for view in crate::roles::shown_to(frame.role) {
        let current = if crate::roles::view_of(frame.path) == view { " aria-current=\"page\"" } else { "" };
        out.push_str(&format!("<a href=\"{}\"{current}>{}</a>", view.path(), view.label()));
    }
    if frame.logged_in {
        out.push_str(&format!(
            "<form method=\"post\" action=\"/prefs\" class=\"inline prefs\">{}<input type=\"hidden\" name=\"back\" value=\"{}\"><label>Layout <select name=\"layout\">",
            csrf_field(frame.csrf),
            escape(frame.path)
        ));
        for layout in frame.layouts {
            let selected = if layout.id == frame.layout.id { " selected" } else { "" };
            out.push_str(&format!("<option value=\"{}\"{selected}>{}</option>", escape(&layout.id), escape(&layout.title)));
        }
        out.push_str("</select></label><label>Theme <select name=\"theme\">");
        for theme in ["auto", "light", "dark"] {
            let selected = if theme == frame.theme { " selected" } else { "" };
            out.push_str(&format!("<option value=\"{theme}\"{selected}>{theme}</option>"));
        }
        out.push_str("</select></label><button type=\"submit\" class=\"secondary\">Use</button></form>");
        out.push_str(&format!(
            "<form method=\"post\" action=\"/logout\" class=\"inline\">{}<button type=\"submit\" class=\"secondary\">Log out</button></form>",
            csrf_field(frame.csrf)
        ));
    }
    out.push_str("</nav></header>");
}

/// Where a menu item goes: an old page that held several jobs opens its
/// place page; one that holds one job opens that job's page (and section),
/// carrying the item's number so the page knows where it was opened from;
/// one we do not plan opens its honest page.
pub fn href(layout: &Layout, number: usize, page: &Page) -> String {
    match (&page.job, &page.section) {
        _ if page.is_place() => format!("/old/{}/{number}", path_part(&layout.id)),
        (Some(job), Some(section)) => format!("/c/{}?at={number}#section-{}", path_part(job), path_part(section)),
        (Some(job), None) => format!("/c/{}?at={number}", path_part(job)),
        (None, _) => format!("/old/{}/{number}", path_part(&layout.id)),
    }
}

/// Where one part of a place page is: its anchor on that page.
pub fn part_href(layout: &Layout, number: usize, index: usize) -> String {
    format!("/old/{}/{number}#section-part-{index}", path_part(&layout.id))
}

/// The words a part is listed under: the old page's own, or the job id.
fn part_label(part: &Part) -> &str {
    part.label.as_deref().unwrap_or(&part.job)
}

fn menu(frame: &Frame, out: &mut String) {
    if !admin_menu(frame) {
        return;
    }
    let layout = frame.layout;
    let items: Vec<_> = layout.items().collect();
    let current_item = frame.current.and_then(|n| layout.item(n));
    let open_section = current_item.and_then(|(section, _)| layout.sections.iter().position(|s| std::ptr::eq(s, section)));
    let on_list = current_item.is_some_and(|(_, page)| page.not_planned.is_some());
    let current_label = current_item.map(|(_, page)| page.label.as_str()).unwrap_or("");
    let shown = |section: &wick_router::layout::Section| -> Vec<(usize, &Page)> {
        items
            .iter()
            .filter(|(_, s, p)| std::ptr::eq(*s, section) && p.job.is_some())
            .filter(|(_, _, p)| !folded(section, &p.label, current_label))
            .map(|(n, _, p)| (*n, *p))
            .collect()
    };
    match layout.frame {
        Shape::Tabs => {
            out.push_str("<nav class=\"menu tabs\" aria-label=\"Menu\"><ul class=\"tabbar\">");
            for (index, section) in layout.sections.iter().enumerate() {
                let Some((first, page)) = shown(section).first().copied() else { continue };
                let current = if Some(index) == open_section { " class=\"current\"" } else { "" };
                out.push_str(&format!(
                    "<li{current}><a href=\"{}\">{}</a></li>",
                    escape(&href(layout, first, page)),
                    escape(&section.label)
                ));
            }
            not_here_link(frame, on_list, out);
            out.push_str("</ul>");
            if let Some(section) = open_section.and_then(|i| layout.sections.get(i)) {
                out.push_str("<ul class=\"subtabs\">");
                for (number, page) in shown(section) {
                    menu_item(frame, number, page, false, out);
                }
                out.push_str("</ul>");
                if let Some((number, page)) = frame.current.zip(current_item.map(|(_, p)| p)).filter(|(_, p)| p.is_place()) {
                    parts_list(layout, number, page, out);
                }
            }
            out.push_str("</nav>");
        }
        Shape::Sidebar | Shape::Simple => {
            let class = if layout.frame == Shape::Sidebar { "sidebar" } else { "simple" };
            // Simple's menu is a rail beside the page on a wide screen and a
            // sheet over it on a narrow one (style.css): the same popover.
            let sheet = if layout.frame == Shape::Simple { " id=\"menu\" popover" } else { "" };
            out.push_str(&format!("<nav class=\"menu {class}\" aria-label=\"Menu\"{sheet}>"));
            for (index, section) in layout.sections.iter().enumerate() {
                let pages = shown(section);
                if pages.is_empty() {
                    continue;
                }
                // A menu drawn in a skin's top bar opens no section by itself
                // (it would cover the page); each opens when chosen.
                let on_top = Skin::of(layout).is_some_and(Skin::menu_on_top);
                // Simple opens every section on the status page (it is the
                // index) and, elsewhere, the one holding the page.
                let simple_home = layout.frame == Shape::Simple && frame.path == "/";
                let open = if (Some(index) == open_section && !on_top) || simple_home { " open" } else { "" };
                out.push_str(&format!("<details{open}><summary>{}</summary><ul>", escape(&section.label)));
                for (number, page) in pages {
                    menu_item(frame, number, page, true, out);
                }
                out.push_str("</ul></details>");
            }
            out.push_str("<ul class=\"after\">");
            not_here_link(frame, on_list, out);
            out.push_str("</ul></nav>");
        }
    }
}

/// Is this item a sub-page ("Adblock › Overview") of another item in its
/// section ("Adblock") that is not open now? Then the menu folds it under
/// that item, as the old product shows sub-pages only on their parent's
/// page; it is drawn once the parent or a sibling is the current page.
fn folded(section: &wick_router::layout::Section, label: &str, current: &str) -> bool {
    let Some((parent, _)) = label.split_once(" › ") else { return false };
    let has_parent = section.pages.iter().any(|p| p.label == parent && p.job.is_some());
    let open = current == parent || current.starts_with(&format!("{parent} › "));
    has_parent && !open
}

/// One menu item, marked current when the page belongs to it. In a side
/// menu, the current item that held several jobs lists them under it.
fn menu_item(frame: &Frame, number: usize, page: &Page, with_parts: bool, out: &mut String) {
    let current = frame.current == Some(number);
    let (class, aria) = if current { (" class=\"current\"", " aria-current=\"page\"") } else { ("", "") };
    out.push_str(&format!("<li{class}><a href=\"{}\"{aria}>{}</a>", escape(&href(frame.layout, number, page)), escape(&page.label)));
    if current && with_parts && page.is_place() {
        parts_list(frame.layout, number, page, out);
    }
    out.push_str("</li>");
}

/// The jobs an old page held, each a link to its part of the place page.
fn parts_list(layout: &Layout, number: usize, page: &Page, out: &mut String) {
    out.push_str("<ul class=\"parts\" aria-label=\"On this page\">");
    for (index, part) in page.parts().iter().enumerate() {
        out.push_str(&format!("<li><a href=\"{}\">{}</a></li>", escape(&part_href(layout, number, index)), escape(part_label(part))));
    }
    out.push_str("</ul>");
}

/// The last menu entry: the one list of old items wick-router does not do.
fn not_here_link(frame: &Frame, current: bool, out: &mut String) {
    let count = frame.layout.not_planned_count();
    if count == 0 {
        return;
    }
    let aria = if current { " aria-current=\"page\"" } else { "" };
    let class = if current { " class=\"current not-here\"" } else { " class=\"not-here\"" };
    out.push_str(&format!("<li{class}><a href=\"/old/{}\"{aria}>Not in wick-router ({count})</a></li>", path_part(&frame.layout.id)));
}

/// The countdown on the keep banner (`keep.js`, served as `/keep.js`):
/// without it the page still shows the seconds left when it was drawn;
/// with it, the number counts down, a screen reader is told once at
/// [`KEEP_WARNING_SECONDS`] left (UI-30), and at zero the page reloads at
/// its title to show the undo.
pub const KEEP_SCRIPT: &str = include_str!("../keep.js");

/// How many seconds before the keep window ends a screen reader is told,
/// once, that time is nearly up (UI-30): long enough to find Keep.
pub const KEEP_WARNING_SECONDS: u64 = 20;

/// The side nav of a page drawn as cards (the Dashboard): the brand, then a
/// pill per view this role may see, each an icon and its label, `here`
/// marked current. A rail at the left on a wide screen; the stylesheet
/// moves it to a tab bar at the bottom of a phone.
pub fn side_nav(role: Option<crate::roles::Role>, here: crate::roles::View, out: &mut String) {
    use crate::roles::View;
    use icons::Icon;
    let icon = |view: View| match view {
        View::Dashboard => Icon::Grid,
        View::Control => Icon::Sliders,
        View::Learn => Icon::Book,
        View::Home => Icon::House,
        View::Developer => Icon::Code,
    };
    out.push_str(&format!(
        "<nav class=\"dash-nav\" aria-label=\"Views\"><a class=\"dash-brand\" href=\"{}\"><span class=\"mark\" aria-hidden=\"true\"></span><span>wick-router</span></a><ul>",
        crate::roles::home_of(role)
    ));
    for view in crate::roles::shown_to(role) {
        let current = if view == here { " aria-current=\"page\"" } else { "" };
        out.push_str(&format!(
            "<li><a class=\"pill\" href=\"{}\"{current}>{}<span>{}</span></a></li>",
            view.path(),
            icon(view).svg(),
            view.label()
        ));
    }
    out.push_str("</ul></nav>");
}
