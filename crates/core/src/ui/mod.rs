//! What the app shows, written in `ui/` and turned into Rust by the build:
//! pages, and the components that records fill. The app draws it; nothing
//! here knows how.
//!
//! A page is drawn at once, and filled again whenever what is kept changes
//! (`Source::fill`): the same elements, then one component per record.

// The build runs these two (build.rs); here they are only tested.
#[cfg(test)]
mod check;
#[cfg(test)]
mod layout;
#[cfg(test)]
mod outline;
#[cfg(test)]
mod reference;

use std::sync::Arc;

use crate::{Record, Region};

/// Words on the screen: written on a page, or a record's.
pub type Words = Arc<str>;

/// One page, as its file in `ui/pages/` lays it out.
#[derive(Debug)]
pub struct Source {
    /// Its file's name: `home`, the one the app opens on, or another.
    pub name: &'static str,
    /// Its elements, the records' included. Written by the build.
    build: fn(&Data) -> Vec<Node>,
}

/// A page with the records in it.
#[derive(Debug)]
pub struct Skeleton {
    pub name: &'static str,
    pub nodes: Vec<Node>,
}

/// One element on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Unique across the pages.
    pub id: Words,
    pub region: Region,
    pub element: Element,
}

/// One part of an element that holds parts of its own (a tab, of tabs): its
/// words, and the elements inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub words: Words,
    /// What picking it does.
    pub call: Option<Call>,
    pub holds: Arc<[Node]>,
}

/// One of the app's tools, and what to call it with. What a button does
/// when it is pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub tool: &'static str,
    pub with: Arc<[(&'static str, Given)]>,
}

/// What a tool's argument is given.
#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    Words(Words),
    /// What is typed in the input with this id.
    Typed(Words),
    /// Values of its own, by name.
    Lines(Arc<[(&'static str, Given)]>),
}

/// How big an element is. Every element that has sizes picks from these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Small,
    Medium,
    Large,
}

/// How the window's frame lays out one region, from `ui/layout.md`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    /// A row's height, or a column's width, in px; the content's is 0: it
    /// takes what the others leave.
    pub size: f32,
    /// How narrow and how wide the person may make it (px). A column that
    /// is not resizable has both at its size.
    pub min: f32,
    pub max: f32,
    /// Whether the person may drag its edge.
    pub resizable: bool,
    /// Whether it floats over the content, at its edge, instead of taking
    /// room beside it.
    pub overlay: bool,
    /// What of the app's own it shows before what a page puts there:
    /// `pages` (the list of pages), `themes` (a dropdown), `variations`.
    pub shows: &'static [&'static str],
    /// The pages its list of pages names, in order, each with its words;
    /// empty: every page, by its name.
    pub pages: &'static [(&'static str, &'static str)],
}

/// The frame every page sits in: one area per region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub header: Area,
    pub start: Area,
    pub content: Area,
    pub end: Area,
    pub footer: Area,
}

impl Layout {
    /// How `region` is laid out.
    pub fn area(&self, region: Region) -> Area {
        match region {
            Region::Header => self.header,
            Region::Start => self.start,
            Region::Content => self.content,
            Region::End => self.end,
            Region::Footer => self.footer,
        }
    }

    /// Where the start and end columns go when the columns have `room` px
    /// across, with `gap` between them: each wants a width (`None`: it has
    /// nothing to show, or floats). The content must keep its `min`. When it
    /// cannot, the end column narrows towards its own `min`, then the start
    /// column does; when that is not enough, the end column folds into the
    /// content (after it), then the start column does (before it). No rule of
    /// its own: the frame's widths and mins decide, at every window size.
    pub fn fit(&self, room: f32, gap: f32, start: Option<f32>, end: Option<f32>) -> (Option<Fit>, Option<Fit>) {
        let mut widths = [start, end];
        let mins = [self.start.min.min(start.unwrap_or(0.)), self.end.min.min(end.unwrap_or(0.))];
        let needs = |widths: &[Option<f32>; 2]| self.content.min + widths.iter().flatten().map(|width| width + gap).sum::<f32>();
        // Folded, the end first, when even at their mins they do not fit.
        let mut folded = [false; 2];
        for side in [1, 0] {
            let at_mins = [0, 1].map(|other| widths[other].map(|_| mins[other]));
            if needs(&at_mins) > room && widths[side].take().is_some() {
                folded[side] = true;
            }
        }
        // The rest narrow from what they want, the end first.
        for side in [1, 0] {
            let over = needs(&widths) - room;
            if let Some(width) = widths[side].as_mut().filter(|_| over > 0.) {
                *width = (*width - over).max(mins[side]);
            }
        }
        let fit = |side: usize, wanted: Option<f32>| {
            wanted.map(|_| match widths[side] {
                Some(width) if !folded[side] => Fit::Beside(width),
                _ => Fit::Folded,
            })
        };
        (fit(0, start), fit(1, end))
    }
}

/// Where a column goes in the room the window gives (`Layout::fit`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// Beside the content, this wide (px).
    Beside(f32),
    /// Into the content column: the start's before its own, the end's after.
    Folded,
}

/// Where records are shown: what each is to hold, and those that ship.
#[derive(Debug)]
pub struct Place {
    pub name: &'static str,
    /// What a record here holds: each value's name, and whether it must.
    pub values: &'static [(&'static str, bool)],
    /// Each shipped record: its id, and its values.
    shipped: &'static [ShippedRecord],
    /// Whether the app fills it while it runs (`- live: yes` in its
    /// object's file): nothing is saved there, and nothing ships.
    pub live: bool,
    /// Where a running app fills it from when another program keeps it
    /// (`- from: GET /api/live verdict`): the route, then the part of its
    /// answer. `None`: the app's own store keeps it.
    pub from: Option<&'static str>,
}

/// A record compiled in: its id, and its values by name.
pub type ShippedRecord = (&'static str, &'static [(&'static str, &'static str)]);

/// What a shipped theme's folder carries besides its tokens: its frame,
/// its elements' looks, and records it shows while it is shown.
#[derive(Debug)]
pub struct ThemeParts {
    /// The theme's name, as the app knows the theme.
    pub theme: &'static str,
    /// Its frame (`layout.md`), whole; `None` keeps `LAYOUT`.
    pub layout: Option<Layout>,
    /// Each element, and the look it takes when a page names none.
    pub looks: &'static [(&'static str, &'static str)],
    /// Each place, and the records the theme shows there.
    pub records: &'static [(&'static str, &'static [ShippedRecord])],
}

impl ThemeParts {
    /// What the theme named `theme` carries; `None` for one that carries
    /// nothing besides tokens (the default, one made while the app runs).
    pub fn of(theme: &str) -> Option<&'static ThemeParts> {
        THEME_PARTS.iter().find(|parts| parts.theme == theme)
    }

    /// The frame the theme named `theme` lays pages in.
    pub fn layout(theme: &str) -> &'static Layout {
        Self::of(theme).and_then(|parts| parts.layout.as_ref()).unwrap_or(&LAYOUT)
    }

    /// The look `element` takes in the theme named `theme` when a page
    /// names none; `None` when the theme does not say.
    pub fn look(theme: &str, element: &str) -> Option<&'static str> {
        Self::of(theme)?.looks.iter().find(|(named, _)| *named == element).map(|(_, look)| *look)
    }
}

/// Every record the pages show, by place.
#[derive(Debug, Default)]
pub struct Data(Vec<(&'static str, Vec<Record>)>);

impl Source {
    /// The page named `name`, or why there is none.
    pub fn named(name: &str) -> Result<&'static Source, String> {
        SOURCES.iter().find(|source| source.name == name).ok_or_else(|| {
            let names: Vec<&str> = SOURCES.iter().map(|source| source.name).collect();
            format!("{name}: not a page this app has ({})", names.join(", "))
        })
    }

    /// The page, with `data` in it.
    pub fn fill(&self, data: &Data) -> Skeleton {
        Skeleton { name: self.name, nodes: (self.build)(data) }
    }
}

impl Skeleton {
    /// Its elements in `region`, in order.
    pub fn in_region(&self, region: Region) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(move |node| node.region == region)
    }
}

impl Place {
    /// The place named `name`, or why there is none.
    pub fn named(name: &str) -> Result<&'static Place, String> {
        PLACES.iter().find(|place| place.name == name).ok_or_else(|| {
            let names: Vec<&str> = PLACES.iter().map(|place| place.name).collect();
            format!("{name}: not a place this app has ({})", names.join(", "))
        })
    }

    /// The id of every record that ships here, in order.
    pub fn shipped_ids(&self) -> impl Iterator<Item = &'static str> {
        self.shipped.iter().map(|(id, _)| *id)
    }

    /// Whether a record with this id ships here.
    pub fn ships(&self, id: &str) -> bool {
        self.shipped.iter().any(|(shipped, _)| *shipped == id)
    }

    /// Whether a record here may hold `values`, or why not.
    pub fn check(&self, values: &[(String, String)]) -> Result<(), String> {
        if let Some((name, _)) = values.iter().find(|(name, _)| !self.values.iter().any(|(known, _)| known == name)) {
            let names: Vec<&str> = self.values.iter().map(|(name, _)| *name).collect();
            return Err(format!("{}: no `{name}` there ({})", self.name, names.join(", ")));
        }
        let given = |needed: &str| values.iter().any(|(name, words)| name == needed && !words.trim().is_empty());
        match self.values.iter().find(|(name, needed)| *needed && !given(name)) {
            Some((name, _)) => Err(format!("{}: the {name} is missing", self.name)),
            None => Ok(()),
        }
    }
}

impl Data {
    /// What each place shows: the records it ships, then those `kept` for
    /// it; one kept under a shipped one's id is shown instead of it.
    pub fn new(mut kept: impl FnMut(&'static Place) -> Vec<Record>) -> Data {
        let in_place = |place: &'static Place| {
            let words = |&(name, words): &(&str, &str)| (name.to_string(), words.to_string());
            let mut all = crate::Records::default();
            for (id, values) in place.shipped {
                all.keep(Record { id: id.to_string(), values: values.iter().map(words).collect() });
            }
            for record in kept(place) {
                all.keep(record);
            }
            // A shipped one that was removed is kept as one that says nothing.
            all.records.retain(|record| !record.values.is_empty());
            (place.name, all.records)
        };
        let mut in_place = in_place;
        let in_place = |place: &'static Place| if place.live { (place.name, Vec::new()) } else { in_place(place) };
        Data(PLACES.iter().map(in_place).collect())
    }

    /// Put in what each live place holds now, as `live` says from the rest:
    /// the app's own values, read while it runs.
    pub fn fill_live(&mut self, mut live: impl FnMut(&'static Place, &Data) -> Vec<Record>) {
        for place in PLACES.iter().filter(|place| place.live) {
            let records = live(place, self);
            if let Some((_, held)) = self.0.iter_mut().find(|(name, _)| *name == place.name) {
                *held = records;
            }
        }
    }

    /// Show, after each place's own, the records the theme named `theme`
    /// ships there: shown while it is, never kept. One whose id the place
    /// holds already is left out: the place's own comes first.
    pub fn add_theme(&mut self, theme: &str) {
        let Some(parts) = ThemeParts::of(theme) else { return };
        for (place, records) in parts.records {
            let Some((_, held)) = self.0.iter_mut().find(|(name, _)| name == place) else { continue };
            for (id, values) in records.iter() {
                if held.iter().any(|record| record.id == *id) {
                    continue;
                }
                held.push(Record {
                    id: id.to_string(),
                    values: values.iter().map(|(name, words)| (name.to_string(), words.to_string())).collect(),
                });
            }
        }
    }

    /// The records in a place.
    pub fn records(&self, place: &str) -> &[Record] {
        self.0.iter().find(|(name, _)| *name == place).map_or(&[], |(_, records)| records)
    }
}

// How a component reads a record: what the build writes calls these.
impl Record {
    /// Whether its words under `name` are `words`: a page's `- only:`.
    pub fn holds(&self, name: &str, words: &str) -> bool {
        self.values.iter().any(|(key, held)| key == name && held.trim() == words)
    }

    /// Its words under `name` as a number; 0 when they are not one, so an
    /// element given it (a bar) shows empty, never breaks the page.
    pub fn number(&self, name: &str) -> f32 {
        self.values
            .iter()
            .find(|(key, _)| key == name)
            .and_then(|(_, words)| words.trim().parse::<f32>().ok())
            .filter(|number| number.is_finite())
            .unwrap_or(0.0)
    }

    /// Its words under `name`; none when it has none, or they are blank.
    pub fn some(&self, name: &str) -> Option<Words> {
        self.values.iter().find(|(key, words)| key == name && !words.trim().is_empty()).map(|(_, words)| words.as_str().into())
    }

    /// Its words under `name`, empty when it has none.
    pub fn words(&self, name: &str) -> Words {
        self.some(name).unwrap_or_default()
    }

    /// Its words under `name` as a list: `rust, gpui` is two.
    pub fn list(&self, name: &str) -> Vec<Words> {
        self.words(name).split(',').map(str::trim).filter(|word| !word.is_empty()).map(Words::from).collect()
    }
}

// Element, each element's looks, SOURCES, PLACES and calls: written by
// build.rs from ui/.
include!(concat!(env!("OUT_DIR"), "/ui.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: Place = Place { name: "projects", values: &[("title", true), ("tags", false)], shipped: &[], live: false, from: None };

    fn values(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|&(name, words)| (name.to_string(), words.to_string())).collect()
    }

    #[test]
    fn a_place_takes_only_what_its_component_shows() {
        assert_eq!(PLACE.check(&values(&[("title", "A")])), Ok(()));
        assert_eq!(PLACE.check(&values(&[("title", " ")])), Err("projects: the title is missing".to_string()));
        assert_eq!(PLACE.check(&values(&[("title", "A"), ("color", "red")])), Err("projects: no `color` there (title, tags)".to_string()));
    }

    #[test]
    fn a_record_gives_a_component_its_words() {
        let record = Record { id: "a".to_string(), values: values(&[("title", "A"), ("tags", "rust, , gpui"), ("about", "")]) };
        assert_eq!(&*record.words("title"), "A");
        assert_eq!(record.some("about"), None);
        assert_eq!(record.list("tags").iter().map(|word| &**word).collect::<Vec<_>>(), ["rust", "gpui"]);
        assert!(record.list("none").is_empty());
        let tile = Record { id: "t".to_string(), values: values(&[("group", "internet"), ("level", "60"), ("bad", "lots")]) };
        assert!(tile.holds("group", "internet") && !tile.holds("group", "home"));
        assert_eq!((tile.number("level"), tile.number("bad"), tile.number("none")), (60.0, 0.0, 0.0));
    }

    /// Every page builds, and no two of its elements share an id: what is
    /// remembered is kept by it.
    #[test]
    fn every_page_fills_and_every_id_is_its_own() {
        // Two records in every place, the lists with two words each.
        let two = |place: &'static Place| {
            let full = |id: &str| Record {
                id: id.to_string(),
                values: place.values.iter().map(|(name, _)| (name.to_string(), "a, b".to_string())).collect(),
            };
            vec![full("one"), full("two")]
        };
        for data in [Data::default(), Data::new(two)] {
            for source in SOURCES {
                let skeleton = source.fill(&data);
                let ids: std::collections::HashSet<&str> = skeleton.nodes.iter().map(|node| &*node.id).collect();
                assert_eq!(ids.len(), skeleton.nodes.len(), "{}", source.name);
            }
        }
    }

    /// The frame narrows, then folds, as the window does: the end first.
    #[test]
    fn columns_narrow_then_fold_as_the_room_shrinks() {
        let area =
            |size: f32, min: f32| Area { size, min, max: size.max(min), resizable: min != size, overlay: false, shows: &[], pages: &[] };
        let layout = Layout {
            header: area(44., 44.),
            start: area(240., 160.),
            content: area(0., 320.),
            end: area(280., 200.),
            footer: area(44., 44.),
        };
        let fit = |room: f32| layout.fit(room, 12., Some(240.), Some(280.));
        // Room for all: as wanted. 320 + 252 + 292.
        assert_eq!(fit(864.), (Some(Fit::Beside(240.)), Some(Fit::Beside(280.))));
        // 64 short: the end gives it.
        assert_eq!(fit(800.), (Some(Fit::Beside(240.)), Some(Fit::Beside(216.))));
        // 104 short: the end to its min, then the start.
        assert_eq!(fit(760.), (Some(Fit::Beside(216.)), Some(Fit::Beside(200.))));
        // Both at their mins and still short: the end folds; the start takes its width back.
        assert_eq!(fit(600.), (Some(Fit::Beside(240.)), Some(Fit::Folded)));
        // Not even the start at its min: both fold.
        assert_eq!(fit(400.), (Some(Fit::Folded), Some(Fit::Folded)));
        // A column with nothing to show takes no room, and is not folded.
        assert_eq!(layout.fit(600., 12., None, Some(280.)), (None, Some(Fit::Beside(268.))));
    }

    /// The shipped themes' parts are found by the theme's name; one that
    /// carries none keeps the app's frame and looks.
    #[test]
    fn a_theme_carries_its_frame_looks_and_records() {
        assert_eq!(ThemeParts::look("Corporate", "card"), Some("outlined"));
        assert_eq!(ThemeParts::look("Corporate", "button"), None);
        assert_eq!(ThemeParts::look("Nowhere", "card"), None);
        assert!(!ThemeParts::layout("Corporate").start.resizable);
        assert_eq!(ThemeParts::layout("Nowhere"), &LAYOUT);
        assert_eq!(CardLook::named("outlined"), Some(CardLook::Outlined));
        assert_eq!(CardLook::THEMES, CardLook::Glass);
    }

    /// A theme's records follow the place's own, and never replace one.
    #[test]
    fn a_themes_records_follow_the_places_own() {
        let kept = |id: &str| Record { id: id.to_string(), values: vec![("title".to_string(), id.to_string())] };
        let mut data = Data(vec![("projects", vec![kept("skeleton"), kept("nebula")])]);
        data.add_theme("Cosmic");
        // Cosmic's nebula is not shown over the place's own nebula.
        assert_eq!(data.records("projects"), [kept("skeleton"), kept("nebula")]);
        let mut data = Data(vec![("projects", vec![kept("skeleton")])]);
        data.add_theme("Cosmic");
        assert_eq!(data.records("projects").iter().map(|record| record.id.as_str()).collect::<Vec<_>>(), ["skeleton", "nebula"]);
        data.add_theme("Nowhere");
        assert_eq!(data.records("projects").len(), 2);
    }
}
