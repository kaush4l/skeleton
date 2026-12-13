//! The page: what the main page shows, in order. Each component on it has
//! an id, names which component it is (`input`), and carries its data as
//! text (`placeholder = "Your name"`). In a file, one section per component,
//! named by its id:
//!
//! ```toml
//! [name]
//! component = "input"
//! placeholder = "Your name"
//! ```
//!
//! A component may name where on the page it sits (`region = "start"`);
//! left out, it sits in the content.
//!
//! The page holds names, as written. Which components the app has, and
//! which data each takes, is the app's to say: it draws them.

use serde_json::{Map, Value};

use crate::Document;

/// Every component on the page, in the order shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub components: Vec<Placed>,
    /// What the source held that is not part of a page, one line each.
    pub notes: Vec<String>,
}

/// One component on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Its id on the page, unique there.
    pub id: String,
    /// Which component it is, e.g. `input`.
    pub component: String,
    /// Its data, `key, value`, in the order kept.
    pub data: Vec<(String, String)>,
    /// Where on the page it sits.
    pub region: Region,
}

/// Where on the page a component sits. The page is the frame every
/// component has too: a header row, then the start, content and end
/// columns side by side, then a footer row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Region {
    /// The row along the top.
    Header,
    /// The column before the content.
    Start,
    /// The middle column; where a component sits when it names none.
    #[default]
    Content,
    /// The column after the content.
    End,
    /// The row along the bottom.
    Footer,
}

impl Region {
    /// Every region, in the order the page lays them out.
    pub const ALL: [Region; 5] = [Region::Header, Region::Start, Region::Content, Region::End, Region::Footer];

    /// Its name in a file and in a tool's arguments.
    pub fn name(self) -> &'static str {
        match self {
            Region::Header => "header",
            Region::Start => "start",
            Region::Content => "content",
            Region::End => "end",
            Region::Footer => "footer",
        }
    }

    /// The region with this name; the refusal lists the names there are.
    pub fn from_name(name: &str) -> Result<Region, String> {
        Region::ALL
            .into_iter()
            .find(|region| region.name() == name)
            .ok_or_else(|| format!("{name}: not a region (header, start, content, end, footer)"))
    }
}

impl Placed {
    /// The value of `key` in its data; empty when it has none.
    pub fn data(&self, key: &str) -> &str {
        self.data.iter().find(|(k, _)| k == key).map_or("", |(_, value)| value)
    }
}

impl Document for Page {
    /// Each section of the tree is a component, by id. Anything that is not
    /// part of a page is noted, and the rest still reads.
    fn from_tree(tree: Value) -> Page {
        let mut page = Page::default();
        let Value::Object(sections) = tree else { return page };
        for (id, section) in sections {
            let Value::Object(pairs) = section else {
                page.notes.push(format!("{id}: not used; a page holds components"));
                continue;
            };
            let mut component = None;
            let mut region = Ok(Region::Content);
            let mut data = Vec::new();
            for (key, value) in pairs {
                let Value::String(value) = value else {
                    page.notes.push(format!("[{id}] {key}: not text, so not used"));
                    continue;
                };
                match key.as_str() {
                    "component" => component = Some(value),
                    "region" => region = Region::from_name(&value),
                    _ => data.push((key, value)),
                }
            }
            // A region the app lacks leaves the component out: shown in some
            // other place, it would sit where its file never put it.
            match (component, region) {
                (None, _) => page.notes.push(format!("[{id}]: no `component`, so not shown")),
                (Some(_), Err(refusal)) => page.notes.push(format!("[{id}] {refusal}")),
                (Some(component), Ok(region)) => page.components.push(Placed { id, component, data, region }),
            }
        }
        page
    }

    /// One section per component, `component` first, then its region when
    /// it is not the content.
    fn to_tree(&self) -> Value {
        let sections = self.components.iter().map(|placed| {
            let mut pairs = Map::new();
            pairs.insert("component".to_string(), Value::String(placed.component.clone()));
            if placed.region != Region::Content {
                pairs.insert("region".to_string(), Value::String(placed.region.name().to_string()));
            }
            for (key, value) in &placed.data {
                pairs.insert(key.clone(), Value::String(value.clone()));
            }
            (placed.id.clone(), Value::Object(pairs))
        });
        Value::Object(sections.collect())
    }

    fn notes(&mut self) -> &mut Vec<String> {
        &mut self.notes
    }
}

impl Page {
    /// The components that sit in `region`, in the order shown.
    pub fn in_region(&self, region: Region) -> impl Iterator<Item = &Placed> {
        self.components.iter().filter(move |placed| placed.region == region)
    }

    /// Whether a component with this id is on the page.
    pub fn has(&self, id: &str) -> bool {
        self.components.iter().any(|placed| placed.id == id)
    }

    /// Put `placed` on the page: in place of the component with its id, or
    /// last. True when it replaced one.
    pub fn place(&mut self, placed: Placed) -> bool {
        match self.components.iter_mut().find(|old| old.id == placed.id) {
            Some(old) => {
                *old = placed;
                true
            }
            None => {
                self.components.push(placed);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(id: &str, placeholder: &str) -> Placed {
        Placed {
            id: id.to_string(),
            component: "input".to_string(),
            data: vec![("placeholder".to_string(), placeholder.to_string())],
            region: Region::Content,
        }
    }

    #[test]
    fn a_page_reads_its_components_in_order() {
        let page =
            Page::from_file("page.toml", "[name]\ncomponent = \"input\"\nplaceholder = \"Your name\"\n\n[city]\ncomponent = \"input\"\n")
                .unwrap();
        let ids: Vec<&str> = page.components.iter().map(|placed| placed.id.as_str()).collect();
        assert_eq!(ids, ["name", "city"]);
        assert_eq!(page.components[0].data("placeholder"), "Your name");
        assert_eq!(page.components[1].data("placeholder"), "");
        assert!(page.notes.is_empty());
    }

    #[test]
    fn a_page_notes_what_it_cannot_show() {
        let page =
            Page::from_file("page.md", "# Mine\n\n## city\n- component: input\n\n## note\n- text: hi\n\n## city\n- component: input\n")
                .unwrap();
        assert_eq!(
            page.components,
            [Placed { id: "city".to_string(), component: "input".to_string(), data: vec![], region: Region::Content }]
        );
        assert_eq!(
            page.notes,
            ["[city]: twice; the first is kept", "name: not used; a page holds components", "[note]: no `component`, so not shown"]
        );
    }

    #[test]
    fn placing_an_id_again_changes_it_in_place() {
        let mut page = Page::default();
        assert!(!page.place(input("name", "Your name")));
        assert!(!page.place(input("city", "Your city")));
        assert!(page.place(input("name", "Full name")));
        assert_eq!(page.components, [input("name", "Full name"), input("city", "Your city")]);
    }

    #[test]
    fn a_component_sits_in_the_region_it_names() {
        let page = Page::from_file(
            "page.md",
            "## list\n- component: library\n- region: start\n\n## name\n- component: input\n\n## odd\n- component: tag\n- region: middle\n",
        )
        .unwrap();
        let placed: Vec<(&str, Region)> = page.components.iter().map(|placed| (placed.id.as_str(), placed.region)).collect();
        assert_eq!(placed, [("list", Region::Start), ("name", Region::Content)]);
        assert!(page.components[0].data.is_empty(), "the region is not data");
        assert_eq!(page.notes, ["[odd] middle: not a region (header, start, content, end, footer)"]);
        let starts: Vec<&str> = page.in_region(Region::Start).map(|placed| placed.id.as_str()).collect();
        assert_eq!(starts, ["list"]);
        // Content is where a component goes when it names none, so a file says it only for the others.
        let content_only = Page { components: vec![input("name", "")], notes: Vec::new() };
        assert!(!content_only.to_file("page.md").unwrap().contains("region"));
    }

    #[test]
    fn a_written_page_reads_back_the_same_in_both_formats() {
        let mut footer = input("city", "");
        footer.region = Region::Footer;
        let page = Page { components: vec![input("name", "Your name"), footer], notes: Vec::new() };
        for file_name in crate::format::file_names("page") {
            let text = page.to_file(&file_name).unwrap();
            assert_eq!(Page::from_file(&file_name, &text).unwrap(), page, "{file_name}");
        }
    }
}
