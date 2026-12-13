//! Checks the files in `ui/` and writes them as Rust. The build runs this
//! (build.rs) before the core compiles, so it knows nothing of the app:
//! text in, Rust or a list of problems out.
//!
//! One thing has one name, and its path is its name. An element's file
//! (`ui/elements/button.md`) is its contract: the data it takes, and the
//! looks and sizes it has. A page's file (`ui/pages/home.md`) says which
//! elements sit in which region, each by its path: `button.quiet.small` is
//! a button, in its look `quiet` and its size `small`. The lines inside an
//! element's are what it holds. A component's file
//! (`ui/components/project-card.md`) groups elements, and the words it is
//! given, `{title}`, go where it says; a page shows one per record:
//! `project-card: {data.projects}`. None of them has a
//! word for a colour or a size in pixels: those are the theme's, so a fix
//! for one place only cannot be written.

use std::fmt::Write as _;

use super::outline::{self, Line, Outline, is_name};

/// The regions of a page, as a file names them. (`Region` in page.rs, which
/// the build cannot use; a test holds the two together.)
pub const REGIONS: [&str; 5] = ["header", "start", "content", "end", "footer"];

/// The sizes an element may have (`Size` in ui/mod.rs).
const SIZES: [&str; 3] = ["small", "medium", "large"];

/// What an element takes, from its file.
#[derive(Debug, PartialEq)]
pub struct Contract {
    pub name: String,
    pub about: String,
    /// The first one's value is the words on the element's own line.
    pub data: Vec<Datum>,
    /// The looks it has; the first is the one it has when none is asked for.
    pub looks: Vec<String>,
    /// Its sizes; the first, likewise.
    pub sizes: Vec<String>,
    pub holds: Holds,
}

/// What an element holds, inside its own line.
#[derive(Debug, PartialEq)]
pub enum Holds {
    Nothing,
    /// Any elements.
    Elements,
    /// Parts of its own, each called `part`: one line of words, and
    /// what may sit inside that line. (Tabs hold tabs, each with its words
    /// and the elements it shows.)
    Parts {
        part: String,
        inside: Inside,
    },
}

/// What sits inside a part's line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inside {
    Nothing,
    /// Any elements.
    Elements,
    /// `- call: some-tool`: what picking the part does.
    Tool,
}

/// One value an element takes.
#[derive(Debug, PartialEq)]
pub struct Datum {
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    /// Words that may be left out.
    OptionalText,
    Number,
    /// `yes` or `no`; left out, no.
    YesNo,
    /// One of the app's tools, to call; left out, none. The lines inside
    /// it are what the tool is called with.
    Tool,
}

impl Kind {
    /// How an element's file writes it.
    fn read(written: &str) -> Option<Kind> {
        match written {
            "text" => Some(Kind::Text),
            "text, optional" => Some(Kind::OptionalText),
            "number" => Some(Kind::Number),
            "yes or no" => Some(Kind::YesNo),
            "tool" => Some(Kind::Tool),
            _ => None,
        }
    }

    /// The Rust type that holds it.
    fn rust(self) -> &'static str {
        match self {
            Kind::Text => "Words",
            Kind::OptionalText => "Option<Words>",
            Kind::Number => "f32",
            Kind::YesNo => "bool",
            Kind::Tool => "Option<Call>",
        }
    }

    /// Whether an element can do without it.
    fn optional(self) -> bool {
        matches!(self, Kind::OptionalText | Kind::YesNo | Kind::Tool)
    }
}

/// One element a page puts in a region, or inside another.
#[derive(Debug, PartialEq)]
pub struct Placed {
    /// Unique on the page. It holds a `/`, which an id a person or a model
    /// gives cannot (tools.rs), so the two never meet.
    pub id: String,
    pub region: String,
    /// The element's name.
    pub element: String,
    /// Each value given, by name.
    pub data: Vec<(String, String)>,
    /// Each tool it calls, by the name of the value that says so.
    pub calls: Vec<(String, Called)>,
    /// The look and the size it has; none when the element has none.
    pub look: Option<String>,
    pub size: Option<String>,
    /// The elements inside it.
    pub elements: Vec<Placed>,
    pub parts: Vec<PlacedPart>,
    /// The place whose records it shows, one each: it is a component, and
    /// `elements` are what shows when there are none.
    pub place: Option<String>,
    /// Of those records, only the ones whose value (the first) holds these
    /// words (the second): `- only: group internet`.
    pub only: Option<(String, String)>,
    /// The line it is on.
    pub number: usize,
}

/// One part of a placed element: its words, and what is inside it.
#[derive(Debug, PartialEq)]
pub struct PlacedPart {
    pub words: String,
    pub call: Option<Called>,
    pub elements: Vec<Placed>,
}

/// One of the app's tools, and what a page calls it with.
#[derive(Debug, PartialEq)]
pub struct Called {
    pub tool: String,
    pub with: Vec<(String, Given)>,
    /// The line it is on.
    pub number: usize,
}

/// What a tool's argument is given.
#[derive(Debug, PartialEq)]
pub enum Given {
    Words(String),
    /// What is typed in the input of this name; in a page read whole, the
    /// input with this id.
    Typed(String),
    /// The record's value of this name, in a component; `id` is its id.
    Field(String),
    /// Values of its own, by name.
    Lines(Vec<(String, Given)>),
}

/// A component, from its file: elements together, and the words they take.
#[derive(Debug, PartialEq)]
pub struct Component {
    pub name: String,
    /// The object it shows one of: its values are the object's.
    pub object: String,
    pub values: Vec<(String, ValueKind)>,
    pub elements: Vec<Placed>,
}

/// One value a component is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ValueKind {
    Text,
    /// Words that may be left out, and the element showing them with them.
    OptionalText,
    /// Words with a comma between: an element showing it on its own line
    /// comes once for each.
    List,
}

impl ValueKind {
    /// How an object's file writes it.
    fn read(written: &str) -> Option<ValueKind> {
        match written {
            "text" => Some(ValueKind::Text),
            "text, optional" => Some(ValueKind::OptionalText),
            "list" => Some(ValueKind::List),
            _ => None,
        }
    }

    /// How it is written, for the reference.
    pub fn written(self) -> &'static str {
        match self {
            ValueKind::Text => "text",
            ValueKind::OptionalText => "text, optional",
            ValueKind::List => "list",
        }
    }
}

/// A domain object, from its file in `ui/objects/`: the values each one
/// holds, the place they are kept, and whether the app fills that place
/// while it runs (live) instead of keeping what is saved there.
#[derive(Debug, PartialEq)]
pub struct Object {
    pub name: String,
    pub about: String,
    pub values: Vec<(String, ValueKind)>,
    pub place: String,
    pub live: bool,
    /// Where a running app fills the place from, when somewhere else keeps
    /// it: `- from: GET /api/live verdict` (a route of the server, and the
    /// part of its answer). `None`: the app's own store keeps it.
    pub from: Option<String>,
}

/// A place records are shown, and those that ship, each by its id.
#[derive(Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub values: Vec<(String, ValueKind)>,
    pub shipped: Vec<Shipped>,
    /// The app fills it while it runs; nothing is saved there.
    pub live: bool,
    /// Where a running app fills it from, as its object says.
    pub from: Option<String>,
}

/// A shipped record: its id, and its values, by name.
pub type Shipped = (String, Vec<(String, String)>);

/// What a file may use.
struct Scope<'a> {
    contracts: &'a [Contract],
    /// The components, on a page; none inside a component.
    components: &'a [Component],
    /// What a component is given; nothing, on a page.
    values: &'a [(String, ValueKind)],
}

/// The place a page's `{data.projects}` names.
fn place_in(words: &str) -> Option<&str> {
    words.strip_prefix("{data.")?.strip_suffix('}').filter(|name| is_name(name))
}

/// The name in a component's `{title}`.
fn value_in(words: &str) -> Option<&str> {
    words.strip_prefix('{')?.strip_suffix('}')
}

/// The problems found in one file, each with the file and the line.
struct Problems<'a> {
    file: &'a str,
    found: Vec<String>,
}

impl Problems<'_> {
    fn add(&mut self, number: usize, problem: impl std::fmt::Display) {
        self.found.push(format!("{}, line {number}: {problem}", self.file));
    }
}

/// Read a file: its outline, and what could not be read.
fn read<'a>(file: &'a str, name: &str, text: &str) -> (Outline, Problems<'a>) {
    let mut outline = outline::read(text);
    let mut problems = Problems { file, found: Vec::new() };
    if !is_name(name) {
        problems.add(1, "a file's name is lower-case letters, digits and dashes");
    }
    for (number, problem) in std::mem::take(&mut outline.problems) {
        problems.add(number, problem);
    }
    (outline, problems)
}

/// Read the element `name` from its file.
pub fn contract(file: &str, name: &str, text: &str) -> Result<Contract, Vec<String>> {
    let (outline, mut problems) = read(file, name, text);
    let mut contract = Contract {
        name: name.to_string(),
        about: outline.about,
        data: Vec::new(),
        looks: Vec::new(),
        sizes: Vec::new(),
        holds: Holds::Nothing,
    };
    if contract.about.is_empty() {
        problems.add(1, "say what it is, in words, first");
    }
    // Every name it has means one thing, so a path needs no word for which.
    let mut names: Vec<&str> = Vec::new();
    for section in &outline.sections {
        if !["data", "looks", "sizes", "holds"].contains(&section.name.as_str()) {
            problems.add(
                section.number,
                format!("`## {}`: an element has data, looks, sizes and what it holds; its colours are the theme's", section.name),
            );
            continue;
        }
        for line in &section.lines {
            if let Some(inner) = line.inside.first() {
                problems.add(inner.number, "nothing sits inside another line here");
            }
            if !is_name(&line.key) || names.contains(&line.key.as_str()) {
                problems.add(line.number, format!("`{}`: one name, with no dot, used once in the file", line.key));
            }
            names.push(&line.key);
            if section.name == "holds" {
                if contract.holds != Holds::Nothing {
                    problems.add(line.number, "an element holds one kind of thing");
                }
                contract.holds = match (line.key.as_str(), line.value.as_deref()) {
                    ("elements", None) => Holds::Elements,
                    (_, Some("text")) => Holds::Parts { part: line.key.clone(), inside: Inside::Nothing },
                    (_, Some("text, elements")) => Holds::Parts { part: line.key.clone(), inside: Inside::Elements },
                    (_, Some("text, tool")) => Holds::Parts { part: line.key.clone(), inside: Inside::Tool },
                    _ => {
                        problems.add(
                            line.number,
                            format!("`{}`: write `- elements`, or a part's name with `text`, `text, elements` or `text, tool`", line.key),
                        );
                        Holds::Nothing
                    }
                };
                continue;
            }
            if section.name == "data" {
                match line.value.as_deref().and_then(Kind::read) {
                    Some(kind) => contract.data.push(Datum { name: line.key.clone(), kind }),
                    None => problems.add(
                        line.number,
                        format!("`{0}`: write `- {0}: text`, `text, optional`, `number`, `yes or no` or `tool`", line.key),
                    ),
                }
                continue;
            }
            if line.value.is_some() {
                problems.add(line.number, format!("`{}`: only its name", line.key));
            }
            if section.name == "looks" {
                contract.looks.push(line.key.clone());
                continue;
            }
            if !SIZES.contains(&line.key.as_str()) {
                problems.add(line.number, format!("`{}`: not a size ({})", line.key, SIZES.join(", ")));
            }
            contract.sizes.push(line.key.clone());
        }
    }
    if problems.found.is_empty() { Ok(contract) } else { Err(problems.found) }
}

/// The elements whose data has an element's name: inside one, a line with
/// that name would mean two things. One line each.
pub fn clashes(contracts: &[Contract]) -> Vec<String> {
    let mut found = Vec::new();
    for contract in contracts.iter().filter(|contract| contract.holds == Holds::Elements) {
        for datum in contract.data.iter().filter(|datum| contracts.iter().any(|other| other.name == datum.name)) {
            found.push(format!("ui/elements/{}.md: `{}` is an element, and {0} holds elements: another name", contract.name, datum.name));
        }
    }
    found
}

/// Read the object `name` from its file in `ui/objects/`.
pub fn object(file: &str, name: &str, text: &str) -> Result<Object, Vec<String>> {
    let (outline, mut problems) = read(file, name, text);
    let mut object =
        Object { name: name.to_string(), about: outline.about.clone(), values: Vec::new(), place: String::new(), live: false, from: None };
    if object.about.is_empty() {
        problems.add(1, "say what it is, in words, first");
    }
    for section in &outline.sections {
        match section.name.as_str() {
            "values" => {
                for line in &section.lines {
                    let Some(kind) = line.value.as_deref().and_then(ValueKind::read) else {
                        problems.add(line.number, format!("`{0}`: write `- {0}: text`, `text, optional` or `list`", line.key));
                        continue;
                    };
                    if line.key == "id" {
                        problems.add(line.number, "every record has an `id`: another name");
                    }
                    if !is_name(&line.key) || object.values.iter().any(|(other, _)| *other == line.key) {
                        problems.add(line.number, format!("`{}`: one name, with no dot, used once in the file", line.key));
                    }
                    if let Some(inner) = line.inside.first() {
                        problems.add(inner.number, "nothing sits inside a value");
                    }
                    object.values.push((line.key.clone(), kind));
                }
            }
            "place" => {
                for line in &section.lines {
                    if !object.place.is_empty() {
                        problems.add(line.number, "an object is kept in one place");
                        continue;
                    }
                    if line.value.is_some() || !is_name(&line.key) {
                        problems.add(line.number, "`- some-place`: the place's name, and nothing after it");
                    }
                    object.place = line.key.clone();
                    for inner in &line.inside {
                        match (inner.key.as_str(), inner.value.as_deref()) {
                            ("live", Some("yes")) => object.live = true,
                            ("live", Some("no")) => {}
                            ("from", Some(source)) if object.from.is_none() => object.from = Some(source.to_string()),
                            _ => {
                                problems.add(inner.number, "inside a place goes only `- live: yes` or `- live: no`, and `- from: ...` once")
                            }
                        }
                    }
                }
            }
            other => problems.add(section.number, format!("`## {other}`: an object has values, then its place")),
        }
    }
    if object.values.is_empty() && problems.found.is_empty() {
        problems.add(1, "it holds nothing: add `## values`");
    }
    if object.place.is_empty() && problems.found.is_empty() {
        problems.add(1, "say where they are kept: `## place`, then `- some-place`");
    }
    if problems.found.is_empty() { Ok(object) } else { Err(problems.found) }
}

/// Read the component `name` from its file. It shows one of `objects`.
pub fn component(file: &str, name: &str, text: &str, contracts: &[Contract], objects: &[Object]) -> Result<Component, Vec<String>> {
    let (outline, mut problems) = read(file, name, text);
    let mut component = Component { name: name.to_string(), object: String::new(), values: Vec::new(), elements: Vec::new() };
    if contracts.iter().any(|contract| contract.name == name) {
        problems.add(1, format!("`{name}` is an element already: another name"));
    }
    // The object first, wherever it is written: the elements use its values.
    for section in outline.sections.iter().filter(|section| section.name == "object") {
        for line in &section.lines {
            let names: Vec<&str> = objects.iter().map(|object| object.name.as_str()).collect();
            match objects.iter().find(|object| object.name == line.key) {
                _ if !component.object.is_empty() => problems.add(line.number, "a component shows one object"),
                Some(object) if line.value.is_none() && line.inside.is_empty() => {
                    component.object = object.name.clone();
                    component.values = object.values.clone();
                }
                Some(_) => problems.add(line.number, "the object's name, and nothing after it"),
                None => problems.add(line.number, format!("`{}`: not an object in ui/objects/ ({})", line.key, names.join(", "))),
            }
        }
    }
    for section in &outline.sections {
        match section.name.as_str() {
            "object" => {}
            "elements" => {
                let scope = Scope { contracts, components: &[], values: &component.values };
                // Its ids start where it is put, which only the page knows.
                component.elements = elements(&section.lines, "{at}", "", &scope, &mut problems);
            }
            other => problems.add(section.number, format!("`## {other}`: a component has its object, then elements")),
        }
    }
    if component.object.is_empty() && problems.found.is_empty() {
        problems.add(1, "say which object it shows: `## object`, then `- some-object`");
    }
    if component.elements.is_empty() && problems.found.is_empty() {
        problems.add(1, "it shows nothing: add `## elements`");
    }
    inputs(&mut component.elements, &mut problems);
    if problems.found.is_empty() { Ok(component) } else { Err(problems.found) }
}

/// Read one shipped record from its file: its values, by name.
pub fn record(file: &str, name: &str, text: &str) -> Result<Vec<(String, String)>, Vec<String>> {
    let (outline, mut problems) = read(file, name, text);
    let mut values = Vec::new();
    for section in &outline.sections {
        if section.name != "data" {
            problems.add(section.number, format!("`## {}`: a record has only data", section.name));
        }
        for line in &section.lines {
            match &line.value {
                Some(words) if line.inside.is_empty() => values.push((line.key.clone(), words.clone())),
                _ => problems.add(line.number, format!("`{0}`: write `- {0}: ...`", line.key)),
            }
        }
    }
    if problems.found.is_empty() { Ok(values) } else { Err(problems.found) }
}

/// A theme's `components.md`: in `## looks`, each element and the look it
/// takes in that theme when a page names none (or names its first).
pub fn looks(file: &str, text: &str, contracts: &[Contract]) -> Result<Vec<(String, String)>, Vec<String>> {
    let (outline, mut problems) = read(file, "components", text);
    let mut looks: Vec<(String, String)> = Vec::new();
    for section in &outline.sections {
        if section.name != "looks" {
            problems.add(section.number, format!("`## {}`: a theme's components say only their looks", section.name));
            continue;
        }
        for line in &section.lines {
            let Some(contract) = contracts.iter().find(|contract| contract.name == line.key) else {
                problems.add(line.number, format!("`{}`: not an element", line.key));
                continue;
            };
            match &line.value {
                Some(look) if contract.looks.contains(look) => {
                    if looks.iter().any(|(element, _)| *element == line.key) {
                        problems.add(line.number, format!("`{}` is here twice", line.key));
                    }
                    looks.push((line.key.clone(), look.clone()));
                }
                _ if contract.looks.is_empty() => problems.add(line.number, format!("`{}` has no looks", line.key)),
                _ => problems.add(line.number, format!("`{}`: write one of its looks ({})", line.key, contract.looks.join(", "))),
            }
        }
    }
    if problems.found.is_empty() { Ok(looks) } else { Err(problems.found) }
}

/// What is wrong with records a theme ships in `place` (its `data/<place>/`):
/// as with `ui/data/`, the place is kept by an object, is not live, and
/// each record gives what that object's values need and nothing else.
pub fn theme_records(theme: &str, place: &str, records: &[Shipped], places: &[Place]) -> Vec<String> {
    let at = format!("themes/{theme}/data/{place}");
    let Some(kept) = places.iter().find(|known| known.name == place) else {
        return vec![format!("{at}: no object is kept there")];
    };
    if kept.live {
        return vec![format!("{at}: the app fills `{place}` while it runs, so nothing ships in it")];
    }
    let mut problems = Vec::new();
    for (id, values) in records {
        for (value, _) in values.iter().filter(|(value, _)| !kept.values.iter().any(|(known, _)| known == value)) {
            problems.push(format!("{at}/{id}.md: no `{value}` there"));
        }
        for (needed, _) in
            kept.values.iter().filter(|(needed, kind)| *kind == ValueKind::Text && !values.iter().any(|(given, _)| given == needed))
        {
            problems.push(format!("{at}/{id}.md: needs `{needed}`"));
        }
    }
    problems
}

/// Every place, one per object, with the records that ship in it, or what
/// is wrong with them. `shipped` is each folder of `ui/data/`.
pub fn places(
    pages: &[(String, Vec<Placed>)],
    components: &[Component],
    objects: &[Object],
    shipped: Vec<(String, Vec<Shipped>)>,
) -> Result<Vec<Place>, Vec<String>> {
    let mut places: Vec<Place> = Vec::new();
    let mut problems = Vec::new();
    for object in objects {
        if let Some(other) = objects.iter().find(|other| other.place == object.place && other.name != object.name) {
            problems.push(format!("ui/objects/{}.md: `{}` keeps {} already; one object to a place", object.name, object.place, other.name));
            continue;
        }
        places.push(Place {
            name: object.place.clone(),
            values: object.values.clone(),
            shipped: Vec::new(),
            live: object.live,
            from: object.from.clone(),
        });
    }
    // Places with no words for when they are empty, and the page each is on.
    let mut silent: Vec<(String, String)> = Vec::new();
    for (page, placed) in pages {
        for one in everything(placed) {
            let Some(name) = &one.place else { continue };
            let file = format!("ui/pages/{page}.md, line {}", one.number);
            let component = components.iter().find(|component| component.name == one.element).expect("a page is checked first");
            let object = objects.iter().find(|object| object.name == component.object).expect("a component is checked first");
            if object.place != *name {
                problems.push(format!(
                    "{file}: {} shows a {}, kept in `{}`: write {{data.{}}}",
                    component.name, object.name, object.place, object.place
                ));
            }
            if one.elements.is_empty() {
                silent.push((name.clone(), file));
            }
        }
    }
    for (name, records) in shipped {
        let Some(place) = places.iter_mut().find(|place| place.name == name) else {
            problems.push(format!("ui/data/{name}: no object is kept there"));
            continue;
        };
        if place.live {
            problems.push(format!("ui/data/{name}: the app fills `{name}` while it runs, so nothing ships in it"));
            continue;
        }
        for (id, values) in &records {
            for (value, _) in values.iter().filter(|(value, _)| !place.values.iter().any(|(known, _)| known == value)) {
                problems.push(format!("ui/data/{name}/{id}.md: no `{value}` there"));
            }
            for (needed, _) in
                place.values.iter().filter(|(needed, kind)| *kind == ValueKind::Text && !values.iter().any(|(given, _)| given == needed))
            {
                problems.push(format!("ui/data/{name}/{id}.md: needs `{needed}`"));
            }
        }
        place.shipped = records;
    }
    for (name, file) in silent {
        if places.iter().any(|place| place.name == name && place.shipped.is_empty() && !place.live) {
            problems.push(format!("{file}: nothing ships in `{name}`, so say what shows then: `- empty: ...` inside (or is it misspelt?)"));
        }
    }
    if problems.is_empty() { Ok(places) } else { Err(problems) }
}

/// Read the page `name` from its file. It may use every element in
/// `contracts`, and every one of `components`.
pub fn page(file: &str, name: &str, text: &str, contracts: &[Contract], components: &[Component]) -> Result<Vec<Placed>, Vec<String>> {
    let (outline, mut problems) = read(file, name, text);
    let mut page = Vec::new();
    let scope = Scope { contracts, components, values: &[] };
    for section in &outline.sections {
        if !REGIONS.contains(&section.name.as_str()) {
            problems.add(section.number, format!("`## {}`: not a region ({})", section.name, REGIONS.join(", ")));
            continue;
        }
        page.extend(elements(&section.lines, &format!("{name}/{}", section.name), &section.name, &scope, &mut problems));
    }
    inputs(&mut page, &mut problems);
    if problems.found.is_empty() { Ok(page) } else { Err(problems.found) }
}

/// Point every `{typed.title}` at the input `called: title` in the same
/// file: a call then knows the id of what it reads.
fn inputs(placed: &mut [Placed], problems: &mut Problems) {
    let mut named: Vec<(String, String)> = Vec::new();
    for one in everything(placed) {
        let Some((_, name)) = one.data.iter().find(|(datum, _)| datum == "called") else { continue };
        if named.iter().any(|(other, _)| other == name) {
            problems.add(one.number, format!("`{name}` is the name of another input"));
        }
        named.push((name.clone(), one.id.clone()));
    }
    point(placed, &named, problems);
}

fn point(placed: &mut [Placed], named: &[(String, String)], problems: &mut Problems) {
    for one in placed {
        let own = one.calls.iter_mut().map(|(_, called)| called);
        let parts = one.parts.iter_mut().filter_map(|part| part.call.as_mut());
        for called in own.chain(parts) {
            let number = called.number;
            point_given(&mut called.with, number, named, problems);
        }
        point(&mut one.elements, named, problems);
        for part in &mut one.parts {
            point(&mut part.elements, named, problems);
        }
    }
}

fn point_given(given: &mut [(String, Given)], number: usize, named: &[(String, String)], problems: &mut Problems) {
    for (_, given) in given {
        match given {
            Given::Words(_) | Given::Field(_) => {}
            Given::Lines(lines) => point_given(lines, number, named, problems),
            Given::Typed(name) => match named.iter().find(|(other, _)| other == name) {
                Some((_, id)) => *name = id.clone(),
                None => problems.add(number, format!("{{typed.{name}}}: no input here has `called: {name}`")),
            },
        }
    }
}

/// The elements on `lines`, each with what it holds. `within` is the id of
/// what they sit in, which their own ids start with.
fn elements(lines: &[Line], within: &str, region: &str, scope: &Scope, problems: &mut Problems) -> Vec<Placed> {
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        // `button.quiet.small`: the element, then what it asks of it.
        let mut path = line.key.split('.');
        let element = path.next().unwrap_or_default();
        if let Some(component) = scope.components.iter().find(|component| component.name == line.key) {
            found.extend(records(line, &format!("{within}/{}", index + 1), region, component, scope, problems));
            continue;
        }
        let Some(contract) = scope.contracts.iter().find(|contract| contract.name == element) else {
            let mut names: Vec<&str> = scope.contracts.iter().map(|contract| contract.name.as_str()).collect();
            names.extend(scope.components.iter().map(|component| component.name.as_str()));
            problems.add(line.number, format!("`{element}`: not an element ({})", names.join(", ")));
            continue;
        };
        let mut placed = Placed {
            id: format!("{within}/{}", index + 1),
            region: region.to_string(),
            element: contract.name.clone(),
            data: Vec::new(),
            calls: Vec::new(),
            look: contract.looks.first().cloned(),
            size: contract.sizes.first().cloned(),
            elements: Vec::new(),
            parts: Vec::new(),
            place: None,
            only: None,
            number: line.number,
        };
        choose(&mut placed, path.collect(), contract, line.number, problems);
        // The lines inside: the data they name, and the rest, which is held.
        let (data, held): (Vec<&Line>, Vec<&Line>) =
            line.inside.iter().partition(|inner| contract.data.iter().any(|datum| datum.name == inner.key));
        fill(&mut placed, line, &data, contract, scope, problems);
        hold(&mut placed, line, &held, contract, scope, problems);
        // What it held would be there once for each, under the same id.
        let listed = line.value.as_deref().and_then(value_in);
        if scope.values.iter().any(|(name, kind)| Some(name.as_str()) == listed && *kind == ValueKind::List) && !held.is_empty() {
            problems.add(line.number, format!("`{}` comes once for each, so it holds nothing", line.key));
        }
        found.push(placed);
    }
    found
}

/// A component on a page: one per record in the place its line names, and
/// the `empty` inside it when there are none.
fn records(line: &Line, id: &str, region: &str, component: &Component, scope: &Scope, problems: &mut Problems) -> Option<Placed> {
    let Some(place) = line.value.as_deref().and_then(place_in) else {
        problems.add(line.number, format!("say which records it shows: `- {}: {{data.some-place}}`", component.name));
        return None;
    };
    if let Some(inner) = line.inside.iter().find(|inner| inner.key != "empty" && inner.key != "only") {
        problems
            .add(inner.number, format!("inside {} goes only `- empty: ...`, for when there are none, and `- only: ...`", component.name));
        return None;
    }
    let only = match line.inside.iter().find(|inner| inner.key == "only") {
        None => None,
        Some(inner) => Some(only(inner, component, problems)?),
    };
    let empty: Vec<Line> = line.inside.iter().filter(|inner| inner.key != "only").cloned().collect();
    Some(Placed {
        id: id.to_string(),
        region: region.to_string(),
        element: component.name.clone(),
        data: Vec::new(),
        calls: Vec::new(),
        look: None,
        size: None,
        elements: elements(&empty, &format!("{id}/empty"), region, scope, problems),
        parts: Vec::new(),
        place: Some(place.to_string()),
        only,
        number: line.number,
    })
}

/// `- only: group internet` inside a component on a page: of its records,
/// only those whose `group` is `internet`. The value is one the component's
/// object has, and holds words, not a list.
fn only(line: &Line, component: &Component, problems: &mut Problems) -> Option<(String, String)> {
    let written = line.value.as_deref().unwrap_or_default();
    let Some((name, words)) = written.split_once(' ').map(|(name, words)| (name, words.trim())).filter(|(_, words)| !words.is_empty())
    else {
        problems.add(line.number, "`- only: some-value some words`: a value of the record, then the words it holds");
        return None;
    };
    match component.values.iter().find(|(value, _)| value == name) {
        Some((_, ValueKind::List)) => problems.add(line.number, format!("`{name}` is a list: only a value with words picks records")),
        Some(_) => return Some((name.to_string(), words.to_string())),
        None => {
            let names: Vec<&str> = component.values.iter().map(|(value, _)| value.as_str()).collect();
            problems.add(line.number, format!("`{name}`: not one of {}'s values ({})", component.object, names.join(", ")));
        }
    }
    None
}

/// Give a placed element what it holds: the lines inside its own that are
/// not its data.
fn hold(placed: &mut Placed, line: &Line, held: &[&Line], contract: &Contract, scope: &Scope, problems: &mut Problems) {
    let takes: Vec<&str> = contract.data.iter().skip(1).map(|datum| datum.name.as_str()).collect();
    let refuse = |inner: &Line, also: &str, problems: &mut Problems| {
        let takes: Vec<&str> = takes.iter().copied().chain((!also.is_empty()).then_some(also)).collect();
        let takes = if takes.is_empty() { "nothing".to_string() } else { takes.join(", ") };
        problems.add(
            inner.number,
            format!(
                "{} takes no `{}` inside it ({takes}); a colour or a measure is changed in the theme, for every {0}",
                contract.name, inner.key
            ),
        );
    };
    let is_element = |inner: &Line| {
        scope.contracts.iter().any(|contract| Some(contract.name.as_str()) == inner.key.split('.').next())
            || scope.components.iter().any(|component| component.name == inner.key)
    };
    match &contract.holds {
        Holds::Nothing => held.iter().for_each(|inner| refuse(inner, "", problems)),
        Holds::Elements => {
            for (index, inner) in held.iter().enumerate() {
                if !is_element(inner) {
                    refuse(inner, "any element", problems);
                    continue;
                }
                let within = format!("{}/{}", placed.id, index + 1);
                placed.elements.extend(elements(std::slice::from_ref(*inner), &within, &placed.region, scope, problems));
            }
        }
        Holds::Parts { part, inside } => {
            for inner in held {
                if inner.key != *part {
                    refuse(inner, part, problems);
                    continue;
                }
                let Some(words) = &inner.value else {
                    problems.add(inner.number, format!("`{part}` needs its words: `- {part}: ...`"));
                    continue;
                };
                if words.starts_with('{') {
                    problems.add(inner.number, format!("{words}: a `{part}`'s words are written here"));
                }
                let mut made = PlacedPart { words: words.clone(), call: None, elements: Vec::new() };
                match (inside, inner.inside.as_slice()) {
                    (_, []) => {}
                    (Inside::Elements, lines) => {
                        let within = format!("{}/{}", placed.id, placed.parts.len() + 1);
                        made.elements = elements(lines, &within, &placed.region, scope, problems);
                    }
                    (Inside::Tool, [line]) if line.key == "call" => made.call = called(line, scope, problems),
                    (Inside::Tool, [line, ..]) => problems.add(line.number, format!("inside `{part}` goes one line, `- call: ...`")),
                    (Inside::Nothing, [line, ..]) => problems.add(line.number, format!("nothing sits inside `{part}`")),
                }
                placed.parts.push(made);
            }
            if placed.parts.is_empty() {
                problems.add(line.number, format!("{} needs a `{part}` inside it", contract.name));
            }
        }
    }
}

/// Give a placed element what its path asks for: a look, then a size.
fn choose(placed: &mut Placed, mut path: Vec<&str>, contract: &Contract, number: usize, problems: &mut Problems) {
    if path.first().is_some_and(|word| contract.looks.iter().any(|look| look == word)) {
        placed.look = Some(path.remove(0).to_string());
    }
    if path.first().is_some_and(|word| contract.sizes.iter().any(|size| size == word)) {
        placed.size = Some(path.remove(0).to_string());
    }
    if let Some(word) = path.first() {
        let mut has: Vec<&str> = contract.looks.iter().map(String::as_str).collect();
        has.extend(contract.sizes.iter().map(String::as_str));
        problems.add(number, format!("{} has no `{word}` there (a look, then a size: {})", contract.name, has.join(", ")));
    }
}

/// Give a placed element its data: the words on its line, which are the
/// first value it takes, and the lines `inside` it that name the others.
fn fill(placed: &mut Placed, line: &Line, inside: &[&Line], contract: &Contract, scope: &Scope, problems: &mut Problems) {
    let first = contract.data.first();
    let mut given: Vec<(&Datum, &str, usize)> = Vec::new();
    match (first, &line.value) {
        (Some(first), Some(words)) => given.push((first, words, line.number)),
        (Some(first), None) if !first.kind.optional() => {
            problems.add(line.number, format!("{} needs its {}: `- {0}: ...`", contract.name, first.name));
        }
        (None, Some(_)) => problems.add(line.number, format!("{} takes no words", contract.name)),
        _ => {}
    }
    for inner in inside {
        let Some(datum) = contract.data.iter().find(|datum| datum.name == inner.key) else {
            continue;
        };
        if datum.kind == Kind::Tool {
            if placed.calls.iter().any(|(name, _)| *name == datum.name) {
                problems.add(inner.number, format!("`{}` is given twice", datum.name));
            }
            placed.calls.extend(called(inner, scope, problems).map(|called| (datum.name.clone(), called)));
            continue;
        }
        if let Some(deeper) = inner.inside.first() {
            problems.add(deeper.number, format!("nothing sits inside `{}`", inner.key));
        }
        if first == Some(datum) {
            problems.add(inner.number, format!("the words on {}'s own line are its {}", contract.name, datum.name));
            continue;
        }
        match &inner.value {
            Some(value) => given.push((datum, value, inner.number)),
            None => problems.add(inner.number, format!("`{}` needs a value", inner.key)),
        }
    }
    for (datum, value, number) in given {
        if value.starts_with('{') {
            if let Err(problem) = takes(value, datum, scope) {
                problems.add(number, problem);
            }
        } else if datum.kind == Kind::Number && !value.parse::<f32>().is_ok_and(f32::is_finite) {
            problems.add(number, format!("`{value}`: {} is a number", datum.name));
        } else if datum.kind == Kind::YesNo && !["yes", "no"].contains(&value) {
            problems.add(number, format!("`{value}`: {} is yes or no", datum.name));
        }
        if placed.data.iter().any(|(name, _)| *name == datum.name) {
            problems.add(number, format!("`{}` is given twice", datum.name));
        }
        placed.data.push((datum.name.clone(), value.to_string()));
    }
    for datum in contract.data.iter().skip(1) {
        if !datum.kind.optional() && !placed.data.iter().any(|(name, _)| *name == datum.name) {
            problems.add(line.number, format!("{} needs `{}`", contract.name, datum.name));
        }
    }
}

/// Whether a value may be `words`, a name in braces, or why not.
fn takes(words: &str, datum: &Datum, scope: &Scope) -> Result<(), String> {
    if scope.values.is_empty() {
        return Err(format!("{words}: a page's words are written here; a component shows a record's: `- some-card: {{data.some-place}}`"));
    }
    let names: Vec<&str> = scope.values.iter().map(|(name, _)| name.as_str()).collect();
    if !names.iter().any(|name| Some(*name) == value_in(words)) {
        return Err(format!("{words}: not one of its data ({})", names.join(", ")));
    }
    // A number may be a record's words too: a bar's `percent: {level}`.
    if !matches!(datum.kind, Kind::Text | Kind::OptionalText | Kind::Number) {
        return Err(format!("{words}: {} is not words", datum.name));
    }
    Ok(())
}

/// The call a `- call: some-tool` line makes: the tool, and what it is
/// called with, the lines inside. Whether there is such a tool, and what it
/// takes, the app's tests say: the build does not know the tools.
fn called(line: &Line, scope: &Scope, problems: &mut Problems) -> Option<Called> {
    let Some(tool) = line.value.clone() else {
        problems.add(line.number, format!("`{}` needs a value", line.key));
        return None;
    };
    Some(Called { tool, with: given(&line.inside, scope, problems), number: line.number })
}

/// What a name in braces sends, or why it cannot be sent.
fn sent(words: &str, scope: &Scope) -> Result<Given, String> {
    let name = value_in(words).unwrap_or_default();
    if let Some(input) = name.strip_prefix("typed.") {
        return Ok(Given::Typed(input.to_string()));
    }
    let known = scope.values.iter().any(|(value, _)| value == name) || name == "id" && !scope.values.is_empty();
    if known {
        return Ok(Given::Field(name.to_string()));
    }
    Err(format!("{words}: only what is typed, `{{typed.some-name}}`, or in a component its data or `{{id}}`, can be sent"))
}

/// What each of `lines` gives, by name.
fn given(lines: &[Line], scope: &Scope, problems: &mut Problems) -> Vec<(String, Given)> {
    let mut with: Vec<(String, Given)> = Vec::new();
    for line in lines {
        if with.iter().any(|(name, _)| *name == line.key) {
            problems.add(line.number, format!("`{}` is given twice", line.key));
        }
        let given = match (&line.value, line.inside.as_slice()) {
            (None, []) => {
                problems.add(line.number, format!("`{}` needs a value", line.key));
                continue;
            }
            (None, inside) => Given::Lines(given(inside, scope, problems)),
            (Some(_), [deeper, ..]) => {
                problems.add(deeper.number, format!("nothing sits inside `{}`", line.key));
                continue;
            }
            (Some(words), []) if words.starts_with('{') => match sent(words, scope) {
                Ok(given) => given,
                Err(problem) => {
                    problems.add(line.number, problem);
                    continue;
                }
            },
            (Some(words), []) => Given::Words(words.clone()),
        };
        with.push((line.key.clone(), given));
    }
    with
}

/// What the gallery, `page`, does not show yet: every look and every size
/// of every element, by its path. One line each.
pub fn not_shown(file: &str, page: &[Placed], contracts: &[Contract]) -> Vec<String> {
    let mut missing = Vec::new();
    let page = everything(page);
    for contract in contracts {
        let shown: Vec<&Placed> = page.iter().copied().filter(|placed| placed.element == contract.name).collect();
        if shown.is_empty() {
            missing.push(format!("{file}: does not show {}", contract.name));
            continue;
        }
        for look in contract.looks.iter().filter(|look| !shown.iter().any(|placed| placed.look.as_ref() == Some(look))) {
            missing.push(format!("{file}: does not show {}.{look}", contract.name));
        }
        for size in contract.sizes.iter().filter(|size| !shown.iter().any(|placed| placed.size.as_ref() == Some(size))) {
            missing.push(format!("{file}: does not show {}.{size}", contract.name));
        }
    }
    missing
}

/// Every element in `placed`, however deep.
fn everything(placed: &[Placed]) -> Vec<&Placed> {
    let mut all = Vec::new();
    for one in placed {
        all.push(one);
        all.extend(everything(&one.elements));
        for part in &one.parts {
            all.extend(everything(&part.elements));
        }
    }
    all
}

/// The Rust for the elements and the pages, all checked. One variant per
/// element, and one name per look, so the app's drawing code must cover
/// each or it does not compile. `{:?}` writes words as a Rust literal.
pub fn code(contracts: &[Contract], components: &[Component], pages: &[(String, Vec<Placed>)], places: &[Place]) -> String {
    let mut out = String::from("// Written by crates/core/build.rs from the files in ui/.\n// Edit those files, not this one.\n\n");
    let derive = "#[derive(Clone, Copy, Debug, PartialEq)]\n";
    let element = "#[derive(Clone, Debug, PartialEq)]\n";

    write!(out, "/// An element, with what it was given.\n{element}pub enum Element {{\n").unwrap();
    for contract in contracts {
        write!(out, "    /// {}\n    {}", contract.about, type_name(&contract.name)).unwrap();
        let mut fields: Vec<String> =
            contract.data.iter().map(|datum| format!("{}: {}", field_name(&datum.name), datum.kind.rust())).collect();
        if !contract.looks.is_empty() {
            fields.push(format!("look: {}Look", type_name(&contract.name)));
        }
        if !contract.sizes.is_empty() {
            fields.push("size: Size".to_string());
        }
        match contract.holds {
            Holds::Nothing => {}
            Holds::Elements => fields.push("holds: Arc<[Node]>".to_string()),
            Holds::Parts { .. } => fields.push("holds: Arc<[Part]>".to_string()),
        }
        if !fields.is_empty() {
            write!(out, " {{ {} }}", fields.join(", ")).unwrap();
        }
        out.push_str(",\n");
    }
    out.push_str("}\n\n");

    for contract in contracts.iter().filter(|contract| !contract.looks.is_empty()) {
        write!(out, "/// Every look `{}` has.\n{derive}pub enum {}Look {{\n", contract.name, type_name(&contract.name)).unwrap();
        for look in &contract.looks {
            writeln!(out, "    {},", type_name(look)).unwrap();
        }
        out.push_str("}\n\n");
        // The first look stands for the theme's (a theme's `components.md`).
        let named: Vec<String> = contract.looks.iter().map(|look| format!("{look:?} => Some(Self::{}),", type_name(look))).collect();
        write!(
            out,
            "impl {0}Look {{\n    /// The look a page gets when it names none: whichever the shown theme picks.\n    pub const THEMES: Self = Self::{1};\n\n    /// The look by its name in the element's file.\n    pub fn named(name: &str) -> Option<Self> {{\n        match name {{ {2} _ => None }}\n    }}\n}}\n\n",
            type_name(&contract.name),
            type_name(&contract.looks[0]),
            named.join(" ")
        )
        .unwrap();
    }

    // One function per component and per page: it makes the elements.
    let allow = "#[allow(unused_variables, clippy::vec_init_then_push)]\n";
    for component in components {
        let made = list(&component.elements, &Code { contracts, values: &component.values });
        writeln!(
            out,
            "{allow}fn component_{}(at: &str, region: Region, record: &Record) -> Vec<Node> {{\n    {made}\n}}\n",
            field_name(&component.name)
        )
        .unwrap();
    }
    for (name, page) in pages {
        let made = list(page, &Code { contracts, values: &[] });
        writeln!(out, "{allow}fn page_{}(data: &Data) -> Vec<Node> {{\n    {made}\n}}\n", field_name(name)).unwrap();
    }

    out.push_str("/// Every page, as its file in `ui/pages/` lays it out.\npub const SOURCES: &[Source] = &[\n");
    for (name, _) in pages {
        writeln!(out, "    Source {{ name: {name:?}, build: page_{} }},", field_name(name)).unwrap();
    }
    out.push_str("];\n\n");

    out.push_str("/// Every place records are shown.\npub const PLACES: &[Place] = &[\n");
    for place in places {
        let values: Vec<(&str, bool)> = place.values.iter().map(|(name, kind)| (name.as_str(), *kind == ValueKind::Text)).collect();
        // A list of words and pairs is written the same in Rust as `{:?}` shows it.
        let shipped: Vec<String> = place.shipped.iter().map(|(id, values)| format!("({id:?}, &{values:?})")).collect();
        writeln!(
            out,
            "    Place {{ name: {:?}, values: &{values:?}, shipped: &[{}], live: {}, from: {:?} }},",
            place.name,
            shipped.join(", "),
            place.live,
            place.from.as_deref()
        )
        .unwrap();
    }
    out.push_str("];\n\n");

    // The app's tests call each of these, as a press would.
    out.push_str("/// Every call the pages make, by the id of the element that makes it; the\n/// components', as `record` would.\n");
    out.push_str("#[allow(clippy::vec_init_then_push, clippy::useless_vec)]\npub fn calls(at: &str, record: &Record) -> Vec<(String, Call)> {\n    vec![\n");
    let used = pages.iter().map(|(_, page)| page).chain(components.iter().map(|component| &component.elements));
    for placed in used.flat_map(|placed| everything(placed)) {
        let own = placed.calls.iter().map(|(name, called)| (name, called));
        let parts = placed.parts.iter().filter_map(|part| Some((&part.words, part.call.as_ref()?)));
        for (which, called) in own.chain(parts) {
            writeln!(out, "        ({}, {}),", id_code(&format!("{}, {which}", placed.id)), call_code(called)).unwrap();
        }
    }
    out.push_str("    ]\n}\n");
    out
}

/// What the element takes that `placed` is one of.
fn contract_of<'a>(placed: &Placed, contracts: &'a [Contract]) -> &'a Contract {
    contracts.iter().find(|contract| contract.name == placed.element).expect("a page is checked before it is written")
}

/// What writing an element as Rust needs to know.
struct Code<'a> {
    contracts: &'a [Contract],
    /// What the component it is in is given; nothing, on a page.
    values: &'a [(String, ValueKind)],
}

/// Elements as the Rust that makes a list of them.
fn list(placed: &[Placed], code: &Code) -> String {
    if placed.is_empty() {
        return "Vec::<Node>::new()".to_string();
    }
    // Only what a record fills needs more than a plain list.
    if placed.iter().all(|one| one.place.is_none() && own_value(one, code).is_none()) {
        let nodes: Vec<String> = placed.iter().map(|one| node(one, code, false)).collect();
        return format!("vec![{}]", nodes.join(", "));
    }
    let adds: Vec<String> = placed.iter().map(|one| add(one, code)).collect();
    format!("{{ let mut held: Vec<Node> = Vec::new(); {} held }}", adds.join(" "))
}

/// One element as the Rust that adds it to the list: none, once or more, as
/// the record says.
fn add(placed: &Placed, code: &Code) -> String {
    if let Some(place) = &placed.place {
        let empty: Vec<String> = placed.elements.iter().map(|one| add(one, code)).collect();
        // Every record of the place, or only those `only` picks.
        let records = match &placed.only {
            None => format!("data.records({place:?}).iter()"),
            Some((name, words)) => format!("data.records({place:?}).iter().filter(|record| record.holds({name:?}, {words:?}))"),
        };
        let shown = format!(
            "for record in {records} {{ held.extend(component_{}(&format!(\"{}/{{}}\", record.id), {}, record)); }}",
            field_name(&placed.element),
            placed.id,
            format_args!("Region::{}", type_name(&placed.region))
        );
        return match empty.is_empty() {
            true => shown,
            false => format!("{shown} if {records}.next().is_none() {{ {} }}", empty.join(" ")),
        };
    }
    match own_value(placed, code) {
        Some((name, ValueKind::List)) => {
            format!("for (index, item) in record.list({name:?}).into_iter().enumerate() {{ held.push({}); }}", node(placed, code, true))
        }
        Some((name, ValueKind::OptionalText)) => {
            format!("if record.some({name:?}).is_some() {{ held.push({}); }}", node(placed, code, false))
        }
        _ => format!("held.push({});", node(placed, code, false)),
    }
}

/// The value on an element's own line that says whether it is there, and
/// how many times: one that may be left out, or a list.
fn own_value<'a>(placed: &Placed, code: &'a Code) -> Option<(&'a str, ValueKind)> {
    let first = contract_of(placed, code.contracts).data.first()?;
    let (_, words) = placed.data.iter().find(|(name, _)| *name == first.name)?;
    let (name, kind) = code.values.iter().find(|(name, _)| Some(name.as_str()) == value_in(words))?;
    (*kind != ValueKind::Text).then_some((name.as_str(), *kind))
}

/// The region an element is in, as a field in Rust; in a component, the one
/// it is given.
fn region(placed: &Placed) -> String {
    match placed.region.as_str() {
        "" => "region".to_string(),
        name => format!("region: Region::{}", type_name(name)),
    }
}

/// One element, as Rust. `listed`: it is one of a list, `item` its words.
fn node(placed: &Placed, code: &Code, listed: bool) -> String {
    let contract = contract_of(placed, code.contracts);
    let element = type_name(&placed.element);
    let mut fields = Vec::new();
    for (index, datum) in contract.data.iter().enumerate() {
        let given = placed.data.iter().find(|(name, _)| *name == datum.name).map(|(_, value)| value.as_str());
        let field = given.filter(|_| !code.values.is_empty()).and_then(value_in);
        let value = match (datum.kind, field, given) {
            (Kind::Text, Some(_), _) if listed && index == 0 => "item.clone()".to_string(),
            (Kind::OptionalText, Some(_), _) if listed && index == 0 => "Some(item.clone())".to_string(),
            (Kind::Text, Some(name), _) => format!("record.words({name:?})"),
            (Kind::OptionalText, Some(name), _) => format!("record.some({name:?})"),
            (Kind::OptionalText, None, Some(words)) => format!("Some({words:?}.into())"),
            (Kind::OptionalText, None, None) => "None".to_string(),
            (Kind::YesNo, _, given) => (given == Some("yes")).to_string(),
            (Kind::Tool, _, _) => maybe_call_code(placed.calls.iter().find(|(name, _)| *name == datum.name).map(|(_, called)| called)),
            (Kind::Text, None, given) => format!("{:?}.into()", given.expect("a page is checked before it is written")),
            (Kind::Number, Some(name), _) => format!("record.number({name:?})"),
            (Kind::Number, _, given) => {
                format!("{:?}", given.and_then(|value| value.parse::<f32>().ok()).expect("a page is checked before it is written"))
            }
        };
        fields.push(format!("{}: {value}", field_name(&datum.name)));
    }
    fields.extend(placed.look.as_ref().map(|look| format!("look: {element}Look::{}", type_name(look))));
    fields.extend(placed.size.as_ref().map(|size| format!("size: Size::{}", type_name(size))));
    match contract.holds {
        Holds::Nothing => {}
        Holds::Elements => fields.push(format!("holds: {}.into()", list(&placed.elements, code))),
        Holds::Parts { .. } => {
            let part = |part: &PlacedPart| {
                let call = maybe_call_code(part.call.as_ref());
                format!("Part {{ words: {:?}.into(), call: {call}, holds: {}.into() }}", part.words, list(&part.elements, code))
            };
            let parts: Vec<String> = placed.parts.iter().map(part).collect();
            fields.push(format!("holds: vec![{}].into()", parts.join(", ")));
        }
    }
    let fields = if fields.is_empty() { String::new() } else { format!(" {{ {} }}", fields.join(", ")) };
    // In a component the id starts with where it is put.
    let id = match listed {
        true => format!("format!(\"{}/{{index}}\")", placed.id),
        false => id_code(&placed.id),
    };
    format!("Node {{ id: {id}.into(), {}, element: Element::{element}{fields} }}", region(placed))
}

/// One call of a tool, as Rust. A tool's name and its arguments' are Rust's:
/// `some-name` on a page is `some_name` to the app.
fn call_code(called: &Called) -> String {
    let with: Vec<String> = called.with.iter().map(|(name, given)| format!("({:?}, {})", field_name(name), given_code(given))).collect();
    format!("Call {{ tool: {:?}, with: vec![{}].into() }}", field_name(&called.tool), with.join(", "))
}

/// An id, as Rust: in a component it starts with where it is put.
fn id_code(id: &str) -> String {
    match id.contains("{at}") {
        true => format!("format!({id:?})"),
        false => format!("{id:?}.to_string()"),
    }
}

/// What an argument is given, as Rust.
fn given_code(given: &Given) -> String {
    match given {
        Given::Words(words) => format!("Given::Words({words:?}.into())"),
        Given::Typed(id) => format!("Given::Typed({}.into())", id_code(id)),
        Given::Field(name) if name == "id" => "Given::Words(record.id.as_str().into())".to_string(),
        Given::Field(name) => format!("Given::Words(record.words({name:?}))"),
        Given::Lines(lines) => {
            let lines: Vec<String> = lines.iter().map(|(name, given)| format!("({name:?}, {})", given_code(given))).collect();
            format!("Given::Lines(vec![{}].into())", lines.join(", "))
        }
    }
}

/// A call that may be left out, as Rust.
fn maybe_call_code(called: Option<&Called>) -> String {
    called.map_or("None".to_string(), |called| format!("Some({})", call_code(called)))
}

/// A name as a Rust type: `project-card` gives `ProjectCard`.
fn type_name(name: &str) -> String {
    name.split('-').map(|word| word[..1].to_uppercase() + &word[1..]).collect()
}

/// A name as a Rust field: `project-card` gives `project_card`.
fn field_name(name: &str) -> String {
    name.replace('-', "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page with no components, and its Rust.
    fn page(file: &str, name: &str, text: &str, contracts: &[Contract]) -> Result<Vec<Placed>, Vec<String>> {
        super::page(file, name, text, contracts, &[])
    }

    fn code(contracts: &[Contract], pages: &[(String, Vec<Placed>)]) -> String {
        super::code(contracts, &[], pages, &[])
    }

    const BUTTON: &str = "Does one thing.\n\n## data\n- label: text\n- hint: text, optional\n\n## looks\n- primary\n- quiet\n\n## sizes\n- medium\n- small\n";

    fn button() -> Contract {
        contract("button.md", "button", BUTTON).unwrap()
    }

    fn home(lines: &str) -> Result<Vec<Placed>, Vec<String>> {
        page("home.md", "home", &format!("## content\n{lines}\n"), &[button()])
    }

    /// What is wrong with a page whose content is `lines` (which start on line 2).
    fn wrong(lines: &str) -> Vec<String> {
        home(lines).unwrap_err()
    }

    #[test]
    fn the_regions_are_the_pages_own() {
        assert_eq!(REGIONS, crate::Region::ALL.map(crate::Region::name));
    }

    #[test]
    fn a_path_names_an_element_its_look_and_its_size() {
        let asked = |path: &str| {
            let placed = home(&format!("- {path}: Open")).unwrap().remove(0);
            (placed.look.unwrap(), placed.size.unwrap())
        };
        let pair = |look: &str, size: &str| (look.to_string(), size.to_string());
        // None asked for: the first of each.
        assert_eq!(asked("button"), pair("primary", "medium"));
        assert_eq!(asked("button.quiet"), pair("quiet", "medium"));
        assert_eq!(asked("button.small"), pair("primary", "small"));
        assert_eq!(asked("button.quiet.small"), pair("quiet", "small"));
        // One order, so one way to write it.
        for path in ["button.small.quiet", "button.loud", "button.quiet.quiet"] {
            assert!(wrong(&format!("- {path}: Open"))[0].contains("(a look, then a size: primary, quiet, medium, small)"), "{path}");
        }
        assert_eq!(home("- button: Open").unwrap()[0].id, "home/content/1");
    }

    /// The rule the design rests on: a page cannot style one place.
    #[test]
    fn a_page_cannot_write_a_colour_or_a_measure() {
        for line in ["color: #FF0000", "background: color-accent", "padding: 12", "look: quiet"] {
            let problems = wrong(&format!("- button: Open\n  - {line}"));
            assert_eq!(problems.len(), 1, "{line}");
            assert!(problems[0].starts_with("home.md, line 3: button takes no `"), "{}", problems[0]);
            assert!(problems[0].contains("inside it (hint)"), "{}", problems[0]);
        }
        let styled = page("home.md", "home", "## style\n- color: red\n", &[button()]).unwrap_err();
        assert_eq!(styled, ["home.md, line 1: `## style`: not a region (header, start, content, end, footer)"]);
        let element = contract("button.md", "button", &format!("{BUTTON}\n## style\n- color: red\n")).unwrap_err();
        assert_eq!(
            element,
            ["button.md, line 15: `## style`: an element has data, looks, sizes and what it holds; its colours are the theme's"]
        );
    }

    /// One thing, one name: a name that would mean two things is refused.
    #[test]
    fn a_name_is_said_once() {
        let twice = contract("a.md", "a", "Words.\n## data\n- small: text\n## sizes\n- small\n").unwrap_err();
        assert_eq!(twice, ["a.md, line 5: `small`: one name, with no dot, used once in the file"]);
        let heading = contract("a.md", "a", "# a\nWords.\n").unwrap_err();
        assert_eq!(heading, ["a.md, line 1: `# a`: the file's name is its name already"]);
        assert_eq!(wrong("- button: Open\n  - hint: a\n  - hint: b"), ["home.md, line 4: `hint` is given twice"]);
    }

    #[test]
    fn a_page_gives_an_element_what_it_takes() {
        assert_eq!(wrong("- slider: 3"), ["home.md, line 2: `slider`: not an element (button)"]);
        assert_eq!(wrong("- button"), ["home.md, line 2: button needs its label: `- button: ...`"]);
        assert_eq!(
            wrong("- button: {data.name}"),
            [
                "home.md, line 2: {data.name}: a page's words are written here; a component shows a record's: `- some-card: {data.some-place}`"
            ]
        );
        let progress = contract("progress.md", "progress", "How far.\n## data\n- percent: number\n").unwrap();
        let far = |value: &str| page("home.md", "home", &format!("## content\n- progress: {value}\n"), std::slice::from_ref(&progress));
        assert_eq!(far("most").unwrap_err(), ["home.md, line 2: `most`: percent is a number"]);
        assert!(far("NaN").is_err());
        assert!(
            code(std::slice::from_ref(&progress), &[("home".to_string(), far("60").unwrap())])
                .contains("Element::Progress { percent: 60.0 }")
        );
    }

    #[test]
    fn a_line_inside_a_tool_is_what_it_is_called_with() {
        let press = contract("press.md", "press", "Does it.\n## data\n- label: text\n- call: tool\n").unwrap();
        let read = |lines: &str| page("home.md", "home", &format!("## content\n{lines}\n"), std::slice::from_ref(&press));
        let home = read("- press: Dark\n  - call: set-look\n    - variation: dark\n- press: Still").unwrap();
        let code = code(std::slice::from_ref(&press), &[("home".to_string(), home)]);
        let call = "Call { tool: \"set_look\", with: vec![(\"variation\", Given::Words(\"dark\".into()))].into() }";
        assert!(code.contains("Press { label: Words, call: Option<Call> }"), "{code}");
        assert!(code.contains(&format!("Element::Press {{ label: \"Dark\".into(), call: Some({call}) }}")), "{code}");
        assert!(code.contains("Element::Press { label: \"Still\".into(), call: None }"), "{code}");
        assert!(code.contains(&format!("(\"home/content/1, call\".to_string(), {call}),\n    ]")), "{code}");

        let wrong = |lines: &str| read(&format!("- press: A\n  - call: set-look\n{lines}")).unwrap_err();
        assert_eq!(wrong("    - variation"), ["home.md, line 4: `variation` needs a value"]);
        assert_eq!(wrong("    - a: b\n    - a: c"), ["home.md, line 5: `a` is given twice"]);
        assert_eq!(wrong("    - a: b\n      - c: d"), ["home.md, line 5: nothing sits inside `a`"]);
        assert_eq!(wrong("  - call: again"), ["home.md, line 4: `call` is given twice"]);
        assert_eq!(read("- press: A\n  - call").unwrap_err(), ["home.md, line 3: `call` needs a value"]);
    }

    #[test]
    fn a_part_may_say_what_picking_it_does() {
        let menu = contract("menu.md", "menu", "Choices.\n## data\n- label: text\n## holds\n- item: text, tool\n").unwrap();
        let read = |lines: &str| page("home.md", "home", &format!("## content\n- menu: A\n{lines}\n"), std::slice::from_ref(&menu));
        let home = read("  - item: Dark\n    - call: set-look\n      - variation: dark\n  - item: Still").unwrap();
        let code = code(std::slice::from_ref(&menu), &[("home".to_string(), home)]);
        let call = "Call { tool: \"set_look\", with: vec![(\"variation\", Given::Words(\"dark\".into()))].into() }";
        assert!(
            code.contains(&format!("Part {{ words: \"Dark\".into(), call: Some({call}), holds: Vec::<Node>::new().into() }}")),
            "{code}"
        );
        assert!(code.contains("Part { words: \"Still\".into(), call: None, holds: Vec::<Node>::new().into() }"), "{code}");
        assert!(code.contains(&format!("(\"home/content/1, Dark\".to_string(), {call})")), "{code}");
        assert_eq!(read("  - item: A\n    - menu: B").unwrap_err(), ["home.md, line 4: inside `item` goes one line, `- call: ...`"]);
    }

    const CARD: &str = "A box.\n## data\n- title: text\n- shut: yes or no\n## holds\n- elements\n";
    const TAB: &str = "Tabs.\n## holds\n- tab: text, elements\n";

    fn holders() -> Vec<Contract> {
        vec![button(), contract("card.md", "card", CARD).unwrap(), contract("tab.md", "tab", TAB).unwrap()]
    }

    #[test]
    fn an_element_holds_what_is_inside_its_line() {
        let held = |lines: &str| page("home.md", "home", &format!("## content\n{lines}\n"), &holders());
        let page = held("- card: Look\n  - shut: yes\n  - button.quiet: A\n  - card: In\n    - button.small: B\n- tab\n  - tab: One\n    - button: C\n  - tab: Two").unwrap();
        assert_eq!(page[0].elements.iter().map(|placed| placed.element.as_str()).collect::<Vec<_>>(), ["button", "card"]);
        assert_eq!(
            page[1].parts.iter().map(|part| (part.words.as_str(), part.elements.len())).collect::<Vec<_>>(),
            [("One", 1), ("Two", 0)]
        );
        // Every id its own: what an element remembers is kept by it.
        let ids: std::collections::HashSet<&str> = everything(&page).iter().map(|placed| placed.id.as_str()).collect();
        assert_eq!(ids.len(), 6, "{ids:?}");
        // The gallery counts what is inside too.
        assert!(not_shown("g.md", &page, &holders()).is_empty());
        let code = code(&holders(), &[("home".to_string(), page)]);
        assert!(code.contains("Card { title: Words, shut: bool, holds: Arc<[Node]> }"), "{code}");
        assert!(code.contains("Element::Card { title: \"In\".into(), shut: false, holds: vec![Node {"), "{code}");
        assert!(code.contains("Part { words: \"Two\".into(), call: None, holds: Vec::<Node>::new().into() }"), "{code}");

        assert_eq!(held("- tab").unwrap_err(), ["home.md, line 2: tab needs a `tab` inside it"]);
        assert_eq!(held("- card: A\n  - shut: maybe").unwrap_err(), ["home.md, line 3: `maybe`: shut is yes or no"]);
        assert_eq!(held("- card: A\n  - title: B").unwrap_err(), ["home.md, line 3: the words on card's own line are its title"]);
        let coloured = held("- card: A\n  - button: B\n    - color: red\n  - color: red").unwrap_err();
        assert!(coloured[0].starts_with("home.md, line 4: button takes no `color`"), "{coloured:?}");
        assert!(coloured[1].starts_with("home.md, line 5: card takes no `color` inside it (shut, any element)"), "{coloured:?}");
    }

    #[test]
    fn data_inside_a_holder_is_not_named_as_an_element_is() {
        let form = contract("form.md", "form", "A form.\n## data\n- title: text\n- button: text\n## holds\n- elements\n").unwrap();
        assert_eq!(clashes(&[form, button()]), ["ui/elements/form.md: `button` is an element, and form holds elements: another name"]);
        assert!(clashes(&holders()).is_empty());
    }

    #[test]
    fn the_gallery_shows_every_look_and_every_size() {
        let shown = home("- button: A\n- button.small: B").unwrap();
        assert_eq!(not_shown("gallery.md", &shown, &[button()]), ["gallery.md: does not show button.quiet"]);
        assert_eq!(not_shown("gallery.md", &[], &[button()]), ["gallery.md: does not show button"]);
        assert!(not_shown("gallery.md", &home("- button: A\n- button.quiet.small: B").unwrap(), &[button()]).is_empty());
    }

    #[test]
    fn the_rust_has_one_variant_per_element_and_one_name_per_look() {
        let page = home("- button: Say \"hi\"\n- button.quiet: B\n  - hint: C").unwrap();
        let code = code(&[button()], &[("home".to_string(), page)]);
        for expected in [
            "    /// Does one thing.\n    Button { label: Words, hint: Option<Words>, look: ButtonLook, size: Size },",
            "pub enum ButtonLook {\n    Primary,\n    Quiet,\n}",
            "Source { name: \"home\", build: page_home },",
            "Element::Button { label: \"Say \\\"hi\\\"\".into(), hint: None, look: ButtonLook::Primary, size: Size::Medium }",
            "Element::Button { label: \"B\".into(), hint: Some(\"C\".into()), look: ButtonLook::Quiet, size: Size::Medium }",
        ] {
            assert!(code.contains(expected), "{expected}\nnot in\n{code}");
        }
    }

    const TAGGED: &str = "One thing.\n## object\n- thing\n## elements\n- card: {title}\n  - button: {about}\n  - button.quiet: {tags}\n";

    /// An object: a thing, kept in `things`.
    fn thing() -> Object {
        object("thing.md", "thing", "A thing.\n## values\n- title: text\n- about: text, optional\n- tags: list\n## place\n- things\n")
            .unwrap()
    }

    /// A place may say where a running app fills it from, once.
    #[test]
    fn a_place_may_say_where_it_is_filled_from() {
        let from =
            object("tile.md", "tile", "A tile.\n## values\n- line: text\n## place\n- tiles\n  - from: GET /api/live cards\n").unwrap();
        assert_eq!(from.from.as_deref(), Some("GET /api/live cards"));
        let twice =
            object("tile.md", "tile", "A tile.\n## values\n- line: text\n## place\n- tiles\n  - from: a\n  - from: b\n").unwrap_err();
        assert_eq!(twice.len(), 1, "{twice:?}");
        assert_eq!(thing().from, None);
    }

    /// An object with only a title, kept in `cs`.
    fn titled() -> Object {
        object("titled.md", "titled", "Titled.\n## values\n- title: text\n- tags: list\n## place\n- cs\n").unwrap()
    }

    fn tagged() -> Component {
        component("tagged.md", "tagged", TAGGED, &holders(), &[thing()]).unwrap()
    }

    #[test]
    fn an_object_says_its_values_and_its_place() {
        let live = object("app.md", "app", "The app.\n## values\n- theme: text\n## place\n- app\n  - live: yes\n").unwrap();
        assert_eq!((live.place.as_str(), live.live, live.values.len()), ("app", true, 1));
        assert_eq!(thing().values[2], ("tags".to_string(), ValueKind::List));
        let wrong = |text: &str| object("o.md", "o", text).unwrap_err();
        assert_eq!(
            wrong("O.\n## values\n- title: words\n## place\n- os\n"),
            ["o.md, line 3: `title`: write `- title: text`, `text, optional` or `list`"]
        );
        assert_eq!(wrong("O.\n## values\n- title: text\n"), ["o.md, line 1: say where they are kept: `## place`, then `- some-place`"]);
        assert_eq!(
            wrong("O.\n## values\n- title: text\n## place\n- os\n  - live: maybe\n"),
            ["o.md, line 6: inside a place goes only `- live: yes` or `- live: no`, and `- from: ...` once"]
        );
        assert_eq!(wrong("O.\n## looks\n- big\n")[0], "o.md, line 2: `## looks`: an object has values, then its place");
    }

    #[test]
    fn a_component_is_filled_by_each_record() {
        let read = |lines: &str| super::page("home.md", "home", &format!("## content\n{lines}\n"), &holders(), &[tagged()]);
        let pages = [("home".to_string(), read("- card: All\n  - tagged: {data.things}\n    - button: None yet").err())];
        assert_eq!(
            pages[0].1,
            Some(vec!["home.md, line 4: inside tagged goes only `- empty: ...`, for when there are none, and `- only: ...`".to_string()])
        );
        let only = |lines: &str| read(lines).err().unwrap_or_default();
        assert_eq!(
            only("- tagged: {data.things}\n  - only: nothing here"),
            ["home.md, line 3: `nothing`: not one of thing's values (title, about, tags)"]
        );
        assert_eq!(
            only("- tagged: {data.things}\n  - only: tags a"),
            ["home.md, line 3: `tags` is a list: only a value with words picks records"]
        );
        assert_eq!(
            only("- tagged: {data.things}\n  - only: title"),
            ["home.md, line 3: `- only: some-value some words`: a value of the record, then the words it holds"]
        );
        let picked = read("- tagged: {data.things}\n  - only: title One").unwrap();
        assert_eq!(picked[0].only, Some(("title".to_string(), "One".to_string())));

        let pages = [("home".to_string(), read("- tagged: {data.things}").unwrap())];
        let shipped = vec![("things".to_string(), vec![("one".to_string(), vec![("title".to_string(), "One".to_string())])])];
        let places = places(&pages, &[tagged()], &[thing()], shipped).unwrap();
        let code = super::code(&holders(), &[tagged()], &pages, &places);
        for expected in [
            "for record in data.records(\"things\").iter() { held.extend(component_tagged(&format!(\"home/content/1/{}\", record.id), Region::Content, record)); }",
            "Element::Card { title: record.words(\"title\"),",
            "if record.some(\"about\").is_some() { held.push(Node { id: format!(\"{at}/1/1/1\").into(), region,",
            "for (index, item) in record.list(\"tags\").into_iter().enumerate() { held.push(Node { id: format!(\"{at}/1/2/1/{index}\").into(),",
            "label: item.clone(),",
            "Place { name: \"things\", values: &[(\"title\", true), (\"about\", false), (\"tags\", false)], shipped: &[(\"one\", &[(\"title\", \"One\")])], live: false, from: None },",
        ] {
            assert!(code.contains(expected), "{expected}\nnot in\n{code}");
        }
    }

    #[test]
    fn a_component_says_only_what_it_is_given() {
        let wrong = |lines: &str| {
            component("c.md", "c", &format!("A.\n## object\n- titled\n## elements\n{lines}\n"), &holders(), &[titled()]).unwrap_err()
        };
        assert_eq!(wrong("- button: {name}"), ["c.md, line 5: {name}: not one of its data (title, tags)"]);
        assert_eq!(wrong("- card: {tags}\n  - button: A"), ["c.md, line 5: `card` comes once for each, so it holds nothing"]);
        assert!(wrong("- button: {title}\n  - color: red")[0].starts_with("c.md, line 6: button takes no `color`"));
        assert_eq!(
            component("c.md", "c", "A.\n## object\n- nothing\n## elements\n- button: B\n", &holders(), &[titled()]).unwrap_err(),
            ["c.md, line 3: `nothing`: not an object in ui/objects/ (titled)"]
        );
        assert_eq!(
            component("c.md", "c", "A.\n## elements\n- button: B\n", &holders(), &[]).unwrap_err(),
            ["c.md, line 1: say which object it shows: `## object`, then `- some-object`"]
        );
        assert_eq!(
            component("button.md", "button", "A.\n## object\n- titled\n## elements\n- button: B\n", &holders(), &[titled()]).unwrap_err(),
            ["button.md, line 1: `button` is an element already: another name"]
        );
    }

    #[test]
    fn a_components_press_sends_what_its_record_says() {
        let contracts = [contract("press.md", "press", "Does it.\n## data\n- label: text\n- call: tool\n").unwrap()];
        let read = |value: &str| {
            component(
                "c.md",
                "c",
                &format!("A.\n## object\n- titled\n## elements\n- press: Go\n  - call: keep\n    - id: {value}\n"),
                &contracts,
                &[titled()],
            )
        };
        let made = |value: &str| super::code(&contracts, &[read(value).unwrap()], &[], &[]);
        assert!(made("{id}").contains("vec![(\"id\", Given::Words(record.id.as_str().into()))]"));
        assert!(made("{title}").contains("vec![(\"id\", Given::Words(record.words(\"title\")))]"));
        assert!(read("{name}").unwrap_err()[0].contains("only what is typed"));
    }

    #[test]
    fn a_shipped_record_is_read_from_its_file() {
        let read = |text: &str| record("one.md", "one", text);
        assert_eq!(read("## data\n- title: One: two\n"), Ok(vec![("title".to_string(), "One: two".to_string())]));
        assert_eq!(read("## data\n- title\n"), Err(vec!["one.md, line 2: `title`: write `- title: ...`".to_string()]));
        assert_eq!(read("## looks\n- big\n").unwrap_err()[0], "one.md, line 1: `## looks`: a record has only data");
    }

    #[test]
    fn a_place_ships_what_its_component_takes_or_says_what_shows() {
        let pages = [(
            "home".to_string(),
            super::page("home.md", "home", "## content\n- tagged: {data.things}\n", &holders(), &[tagged()]).unwrap(),
        )];
        let bare = places(&pages, &[tagged()], &[thing()], Vec::new()).unwrap_err();
        assert!(bare[0].starts_with("ui/pages/home.md, line 2: nothing ships in `things`"), "{bare:?}");
        let shipped = vec![
            ("things".to_string(), vec![("one".to_string(), vec![("color".to_string(), "red".to_string())])]),
            ("lost".to_string(), Vec::new()),
        ];
        let wrong = places(&pages, &[tagged()], &[thing()], shipped).unwrap_err();
        assert_eq!(
            wrong,
            ["ui/data/things/one.md: no `color` there", "ui/data/things/one.md: needs `title`", "ui/data/lost: no object is kept there"]
        );
        // A page names the place its component's object is kept in.
        let elsewhere = [(
            "home".to_string(),
            super::page("home.md", "home", "## content\n- tagged: {data.others}\n", &holders(), &[tagged()]).unwrap(),
        )];
        assert_eq!(
            places(&elsewhere, &[tagged()], &[thing()], Vec::new()).unwrap_err(),
            ["ui/pages/home.md, line 2: tagged shows a thing, kept in `things`: write {data.things}"]
        );
        // A live place is the app's to fill: nothing ships in it, and it needs no words for empty.
        let live = object("thing.md", "thing", "A thing.\n## values\n- title: text\n## place\n- things\n  - live: yes\n").unwrap();
        let shipped = vec![("things".to_string(), Vec::new())];
        assert_eq!(
            places(&pages, &[tagged()], &[live], shipped).unwrap_err(),
            ["ui/data/things: the app fills `things` while it runs, so nothing ships in it"]
        );
    }

    #[test]
    fn a_call_sends_what_is_typed_in_the_input_it_names() {
        let contracts = [
            contract("box.md", "box", "Typed in.\n## data\n- hint: text, optional\n- called: text, optional\n").unwrap(),
            contract("press.md", "press", "Does it.\n## data\n- label: text\n- call: tool\n").unwrap(),
        ];
        let read = |lines: &str| page("home.md", "home", &format!("## content\n{lines}\n"), &contracts);
        let home =
            read("- box: Title\n  - called: title\n- press: Add\n  - call: save\n    - values\n      - title: {typed.title}").unwrap();
        let code = code(&contracts, &[("home".to_string(), home)]);
        assert!(code.contains("with: vec![(\"values\", Given::Lines(vec![(\"title\", Given::Typed(\"home/content/1\".to_string().into()))].into()))].into()"), "{code}");
        assert_eq!(
            read("- press: Add\n  - call: save\n    - title: {typed.name}").unwrap_err(),
            ["home.md, line 3: {typed.name}: no input here has `called: name`"]
        );
        assert_eq!(
            read("- box: A\n  - called: a\n- box: B\n  - called: a").unwrap_err(),
            ["home.md, line 4: `a` is the name of another input"]
        );
    }

    /// A theme's `components.md` names elements and looks they have.
    #[test]
    fn a_themes_looks_are_checked() {
        let contracts = [button()];
        assert_eq!(
            looks("c.md", "Quiet.\n\n## looks\n- button: quiet\n", &contracts).unwrap(),
            [("button".to_string(), "quiet".to_string())]
        );
        assert_eq!(
            looks(
                "c.md",
                "Wrong.\n\n## looks\n- button: loud\n- banner: big\n- button: quiet\n- button: primary\n\n## sizes\n",
                &contracts
            )
            .unwrap_err(),
            [
                "c.md, line 4: `button`: write one of its looks (primary, quiet)",
                "c.md, line 5: `banner`: not an element",
                "c.md, line 7: `button` is here twice",
                "c.md, line 9: `## sizes`: a theme's components say only their looks",
            ]
        );
    }

    /// A theme's records fit the object kept in their place, and never a live one.
    #[test]
    fn a_themes_records_are_checked() {
        let things = Place { name: "things".to_string(), values: thing().values, shipped: Vec::new(), live: false, from: None };
        let live = Place { name: "now".to_string(), values: Vec::new(), shipped: Vec::new(), live: true, from: None };
        let places = [things, live];
        let one = |values: &[(&str, &str)]| vec![("one".to_string(), values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())];
        assert!(theme_records("t", "things", &one(&[("title", "One")]), &places).is_empty());
        assert_eq!(
            theme_records("t", "things", &one(&[("colour", "red")]), &places),
            ["themes/t/data/things/one.md: no `colour` there", "themes/t/data/things/one.md: needs `title`"]
        );
        assert_eq!(
            theme_records("t", "now", &[], &places),
            ["themes/t/data/now: the app fills `now` while it runs, so nothing ships in it"]
        );
        assert_eq!(theme_records("t", "elsewhere", &[], &places), ["themes/t/data/elsewhere: no object is kept there"]);
    }
}
