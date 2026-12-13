//! A theme: a name and the values it sets. It is read leniently, from any
//! theme file format: it always loads, takes every value this app supports,
//! and keeps a note of each thing it skipped. It is changed strictly: a batch
//! of changes is taken whole or not at all. Reading and changing go through
//! one check. Anything a theme does not set comes from the default theme.
//!
//! Every theme has the base variations (`VARIATIONS`, the default theme's:
//! light and dark). A theme may add variations of its own: each names the
//! base one it starts `from`, and sets only what it changes from there.
//!
//! A theme is kept as a tree: `name`, then one section per variation, each
//! token it sets with its value as text (a variation of its own also gives
//! `from`). It never knows what keeps it.

use serde_json::{Map, Value as Tree};

use crate::{DEFAULT_NAME, Document, PictureName, SHIPPED, Setting, TOKENS, TokenId, VARIATIONS, plain, variation};

/// The key a variation of a theme's own names its base variation with.
const FROM: &str = "from";

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub name: String,
    /// `values[token][variation]`, in the base variations: `None` where the
    /// theme sets nothing.
    values: Vec<Vec<Option<Setting>>>,
    /// Its variations of its own, in the order it lists them.
    own: Vec<Own>,
    /// What was skipped while reading, one line each.
    pub notes: Vec<String>,
}

/// A variation a theme adds: its name, the base variation it starts from,
/// and `values[token]`, `None` where it keeps what that base one shows.
#[derive(Clone, Debug, PartialEq)]
struct Own {
    name: String,
    from: usize,
    values: Vec<Option<Setting>>,
}

/// One token's value in one variation, and whether the theme set it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    pub setting: Setting,
    pub from_theme: bool,
}

/// One change for `set_values`: in `variation`, set `token` to `value`.
/// All three are plain text, as a file or a tool gives them. The token
/// `from` makes (or moves) a variation of the theme's own: its value is the
/// base variation it starts from.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub variation: String,
    pub token: String,
    pub value: String,
}

impl Change {
    pub fn new(variation: &str, token: &str, value: &str) -> Change {
        Change { variation: variation.to_string(), token: token.to_string(), value: value.to_string() }
    }
}

/// One row of `read_tokens`: a token, and its value in every variation.
#[derive(Debug)]
pub struct Row {
    pub name: &'static str,
    pub about: &'static str,
    pub values: Vec<Value>,
}

impl Theme {
    /// A theme that sets nothing yet: every value is its default.
    pub fn new(name: &str) -> Theme {
        Theme {
            name: name.to_string(),
            values: vec![vec![None; VARIATIONS.len()]; TOKENS.len()],
            own: Vec::new(),
            notes: Vec::new(),
        }
    }

    /// The default theme: it sets nothing, so every value is its default.
    pub fn default_theme() -> Theme {
        Theme::new(DEFAULT_NAME)
    }

    /// Every theme the app ships: the default first, then each other one in
    /// `themes/`, in folder order. Their files are compiled in, and the
    /// build checked each, so none has notes.
    pub fn built_in() -> Vec<Theme> {
        let shipped = SHIPPED
            .iter()
            .map(|shipped| Theme::from_file(shipped.file_name, shipped.text).expect("the build reads only formats the app has"));
        std::iter::once(Theme::default_theme()).chain(shipped).collect()
    }

    /// Its variations' names: the base ones, then its own. A variation is
    /// known by its place in this list.
    pub fn variations(&self) -> Vec<&str> {
        VARIATIONS.iter().copied().chain(self.own.iter().map(|own| own.name.as_str())).collect()
    }

    /// A variation's place in `variations`, by its name, or why it has none.
    pub fn variation(&self, name: &str) -> Result<usize, String> {
        self.variations().iter().position(|&known| known == name).ok_or_else(|| {
            format!("{name}: not a variation {} has ({})", self.called(), self.variations().join(", "))
        })
    }

    /// The name of the variation at `variation` in `variations`.
    pub fn variation_name(&self, variation: usize) -> &str {
        self.variations()[variation]
    }

    /// The base variation (its place in `VARIATIONS`) that `variation` is or
    /// starts from: what the library's own light or dark mode follows.
    pub fn base(&self, variation: usize) -> usize {
        match variation.checked_sub(VARIATIONS.len()) {
            None => variation,
            Some(own) => self.own[own].from,
        }
    }

    /// The base variation a variation of this theme's own, by its name,
    /// starts from: `None` when it has none by that name.
    pub fn own_from(&self, name: &str) -> Option<usize> {
        self.own.iter().find(|own| own.name == name).map(|own| own.from)
    }

    /// A token's value in a variation: the theme's own; in a variation of
    /// its own, else what its base variation shows; else the default.
    pub fn value(&self, token: TokenId, variation: usize) -> Value {
        if let Some(own) = variation.checked_sub(VARIATIONS.len()) {
            let own = &self.own[own];
            return match own.values[token.0] {
                Some(setting) => Value { setting, from_theme: true },
                None => self.value(token, own.from),
            };
        }
        match self.values[token.0][variation] {
            Some(setting) => Value { setting, from_theme: true },
            None => Value { setting: TOKENS[token.0].defaults[variation], from_theme: false },
        }
    }

    /// Every token this app supports, with this theme's value in every
    /// variation it has. It walks the token table, so it never names a token.
    pub fn read_tokens(&self) -> Vec<Row> {
        TOKENS
            .iter()
            .enumerate()
            .map(|(t, token)| Row {
                name: token.name,
                about: token.about,
                values: (0..self.variations().len()).map(|v| self.value(TokenId(t), v)).collect(),
            })
            .collect()
    }

    /// Every picture this theme's own values name, in every variation, each
    /// once, in name order. The theme's folder holds exactly these files.
    pub fn pictures(&self) -> Vec<PictureName> {
        let mut names: Vec<PictureName> = self
            .set()
            .filter_map(|value| match value {
                Setting::Picture(Some(name)) => Some(name),
                _ => None,
            })
            .collect();
        names.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        names.dedup();
        names
    }

    /// How many values this theme sets itself.
    pub fn set_count(&self) -> usize {
        self.set().count()
    }

    /// Set many values at once, or none. Every change is checked first; if
    /// any is wrong, nothing changes and each problem comes back, one line
    /// each. A later change to the same value wins. A variation's `from`
    /// is taken before its values, wherever the batch lists it.
    pub fn set_values(&mut self, changes: &[Change]) -> Result<(), Vec<String>> {
        let mut changed = self.clone();
        let mut problems = Vec::new();
        let (froms, values): (Vec<&Change>, Vec<&Change>) = changes.iter().partition(|change| change.token == FROM);
        for change in froms.into_iter().chain(values) {
            if let Err(problem) = changed.take(change) {
                problems.push(problem);
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        *self = changed;
        Ok(())
    }

    /// Its name, as a note gives it.
    fn called(&self) -> String {
        match self.name.is_empty() {
            true => "this theme".to_string(),
            false => self.name.clone(),
        }
    }

    /// Every value it sets, in any variation.
    fn set(&self) -> impl Iterator<Item = Setting> + '_ {
        let base = self.values.iter().flatten();
        let own = self.own.iter().flat_map(|own| own.values.iter());
        base.chain(own).filter_map(|value| *value)
    }

    /// Make one change, or say why it cannot be made. The one check, for
    /// values read from a file and for changes asked for.
    fn take(&mut self, change: &Change) -> Result<(), String> {
        let Change { variation: name, token, value } = change;
        if token == FROM {
            return self.start_from(name, value);
        }
        let v = self.variation(name)?;
        let Some(t) = TOKENS.iter().position(|known| known.name == token) else {
            return Err(format!("[{name}] {token}: not a token this app supports"));
        };
        // A value is read as its token's kind, which the token's default gives:
        // so a theme holds a colour only where the default holds one.
        let setting = TOKENS[t].defaults[self.base(v)]
            .read_like(value)
            .map_err(|problem| format!("[{name}] {token} = \"{value}\": {problem}"))?;
        match v.checked_sub(VARIATIONS.len()) {
            None => self.values[t][v] = Some(setting),
            Some(own) => self.own[own].values[t] = Some(setting),
        }
        Ok(())
    }

    /// Make `name` a variation of its own starting from the base variation
    /// `from`, or move one it has to start there.
    fn start_from(&mut self, name: &str, from: &str) -> Result<(), String> {
        if VARIATIONS.contains(&name) {
            return Err(format!("[{name}] from: {name} is a base variation; only a theme's own starts from one"));
        }
        if plain(name) != name || matches!(name, "name" | "about") {
            return Err(format!("{name}: not a variation's name (lower-case letters, digits and dashes)"));
        }
        let from = variation(from).map_err(|_| format!("[{name}] from = \"{from}\": not a base variation ({})", VARIATIONS.join(", ")))?;
        match self.own.iter_mut().find(|own| own.name == name) {
            Some(own) => own.from = from,
            None => self.own.push(Own { name: name.to_string(), from, values: vec![None; TOKENS.len()] }),
        }
        Ok(())
    }
}

/// A theme with no name yet that sets nothing: what a file gives before it
/// is read. Whoever reads it names it, when the file does not.
impl Default for Theme {
    fn default() -> Theme {
        Theme::new("")
    }
}

impl Document for Theme {
    /// Read a theme; its name is the tree's, or empty when it gives none.
    /// Anything else that cannot be used is skipped and noted, and the
    /// theme still loads.
    fn from_tree(tree: Tree) -> Theme {
        let mut theme = Theme::default();
        let Tree::Object(sections) = tree else { return theme };
        for (key, section) in sections {
            match section {
                Tree::String(name) if key == "name" => theme.name = name,
                // What each token is for comes from the default theme only.
                Tree::Object(_) if key == "about" => {}
                Tree::Object(pairs) => {
                    let text = |value: Tree| match value {
                        Tree::String(text) => text,
                        other => other.to_string(),
                    };
                    let mut pairs: Vec<(String, String)> = pairs.into_iter().map(|(token, value)| (token, text(value))).collect();
                    // A variation of its own: one note for the whole section
                    // when it cannot be made.
                    if variation(&key).is_err() {
                        let from = pairs.iter().position(|(token, _)| token == FROM).map(|at| pairs.remove(at).1);
                        let made = match from {
                            Some(from) => theme.start_from(&key, &from),
                            None => Err(format!(
                                "{key}: not a base variation ({}), and gives no `from` to start from",
                                VARIATIONS.join(", ")
                            )),
                        };
                        if let Err(problem) = made {
                            theme.notes.push(problem);
                            continue;
                        }
                    }
                    for (token, value) in pairs {
                        if let Err(problem) = theme.take(&Change { variation: key.clone(), token, value }) {
                            theme.notes.push(problem);
                        }
                    }
                }
                _ => theme.notes.push(format!("{key}: not used")),
            }
        }
        theme
    }

    /// Its name, and in each variation only the values it sets (and, in a
    /// variation of its own, first the one it starts from).
    fn to_tree(&self) -> Tree {
        let mut tree = Map::new();
        tree.insert("name".to_string(), Tree::String(self.name.clone()));
        for (v, name) in self.variations().into_iter().enumerate() {
            let mut section = Map::new();
            let set: &dyn Fn(usize) -> Option<Setting> = match v.checked_sub(VARIATIONS.len()) {
                None => &|t| self.values[t][v],
                Some(own) => {
                    section.insert(FROM.to_string(), Tree::String(VARIATIONS[self.own[own].from].to_string()));
                    &move |t| self.own[own].values[t]
                }
            };
            for (t, token) in TOKENS.iter().enumerate() {
                if let Some(setting) = set(t) {
                    section.insert(token.name.to_string(), Tree::String(setting.to_text()));
                }
            }
            tree.insert(name.to_string(), Tree::Object(section));
        }
        Tree::Object(tree)
    }

    /// Every token in every variation, at the default theme's value (in a
    /// variation of its own, its base one's): a file lists the whole
    /// vocabulary and still sets only what it changes.
    fn defaults(&self) -> Tree {
        let sections = self.variations().into_iter().enumerate().map(|(v, name)| {
            let base = self.base(v);
            let pairs = TOKENS.iter().map(|token| (token.name.to_string(), Tree::String(token.defaults[base].to_text())));
            (name.to_string(), Tree::Object(pairs.collect()))
        });
        Tree::Object(sections.collect())
    }

    fn notes(&mut self) -> &mut Vec<String> {
        &mut self.notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rgba, id};

    fn dark() -> usize {
        VARIATIONS.iter().position(|&v| v == "dark").unwrap()
    }

    /// The shipped themes: the default first, then each folder in
    /// `themes/`, every one read whole and setting only what it changes.
    #[test]
    fn the_built_in_themes_are_the_default_then_each_shipped_one() {
        let themes = Theme::built_in();
        let names: Vec<&str> = themes.iter().map(|theme| theme.name.as_str()).collect();
        assert_eq!(names, ["Default", "Abyss", "Admin", "Bolt", "Cat", "Corporate", "Cosmic", "Terminal"]);
        for theme in &themes[1..] {
            assert!(theme.notes.is_empty(), "{}: {:?}", theme.name, theme.notes);
            assert!(theme.set_count() > 0 && theme.set_count() < TOKENS.len() * VARIATIONS.len(), "{}", theme.name);
        }
    }

    #[test]
    fn the_default_theme_gives_every_token_its_default() {
        let rows = Theme::default_theme().read_tokens();
        assert_eq!(rows.len(), TOKENS.len());
        for (row, token) in rows.iter().zip(TOKENS) {
            assert_eq!(row.name, token.name);
            let values: Vec<Setting> = row.values.iter().map(|v| v.setting).collect();
            assert_eq!(values, token.defaults);
            assert!(row.values.iter().all(|v| !v.from_theme));
        }
    }

    #[test]
    fn a_theme_takes_what_it_supports_and_notes_the_rest() {
        let theme = Theme::from_file(
            "theme.toml",
            r##"
            name = "Test"
            [dark]
            color-accent = "#33FF66"
            color-glow = "#FFFFFF"
            color-error = "red"
            [dawn]
            color-accent = "#FFAA00"
            "##,
        )
        .unwrap();
        assert_eq!(theme.name, "Test");
        assert_eq!(theme.value(id::COLOR_ACCENT.0, dark()), Value { setting: Setting::Colour(Rgba(0x33FF66FF)), from_theme: true });
        // Not set: falls back to the default.
        assert!(!theme.value(id::COLOR_ERROR.0, dark()).from_theme);
        assert_eq!(
            theme.notes,
            [
                "[dark] color-glow: not a token this app supports",
                "[dark] color-error = \"red\": not a colour",
                "dawn: not a base variation (light, dark), and gives no `from` to start from",
            ]
        );
    }

    #[test]
    fn a_markdown_theme_reads_like_its_toml_twin() {
        let toml = Theme::from_file(
            "theme.toml",
            "name = \"Twin\"\n[dark]\ncolor-accent = \"#33FF66\"\n[light]\ncolor-error = \"#C4001A\"\n",
        )
        .unwrap();
        let markdown = Theme::from_file(
            "theme.md",
            "# Twin\n\n## dark\n- color-accent: #33FF66\n\n## light\n- color-error: #C4001A\n",
        )
        .unwrap();
        assert_eq!(markdown, toml);
        assert_eq!(markdown.set_count(), 2);
    }

    #[test]
    fn markdown_notes_name_the_line_or_the_token() {
        let theme = Theme::from_file(
            "theme.md",
            "- color-accent: #33FF66
# Test
<!-- a comment is skipped -->
## dark
- color-glow: #FFFFFF
color-error = \"#FF0000\"
# Again
- color-error #FF0000
## dawn
- color-accent: #FFAA00
",
        )
        .unwrap();
        assert_eq!(theme.name, "Test");
        assert_eq!(
            theme.notes,
            [
                "line 1: a value before any `## section`",
                "line 6: `color-error = \"#FF0000\"` is not `# name`, `## section`, `- key: value` or a comment",
                "line 7: `# name` comes once, before any section",
                "line 8: `- color-error #FF0000` is not `- key: value`",
                "[dark] color-glow: not a token this app supports",
                "dawn: not a base variation (light, dark), and gives no `from` to start from",
            ]
        );
    }

    #[test]
    fn a_file_name_no_format_has_is_refused() {
        assert_eq!(
            Theme::from_file("theme.yaml", "").unwrap_err(),
            "theme.yaml: not a file this app reads (.toml, .md)"
        );
    }

    #[test]
    fn text_that_is_not_toml_still_gives_a_theme() {
        let theme = Theme::from_file("theme.toml", "this is = = not toml").unwrap();
        assert_eq!(theme.name, "");
        assert_eq!(theme.set_count(), 0);
        assert_eq!(theme.notes.len(), 1);
    }

    #[test]
    fn a_batch_is_taken_whole_or_not_at_all() {
        let mut theme = Theme::new("Test");
        let problems = theme
            .set_values(&[
                Change::new("dark", "color-accent", "#33FF66"),
                Change::new("dusk", "color-accent", "#33FF66"),
                Change::new("dark", "color-glow", "#33FF66"),
                Change::new("dark", "color-error", "red"),
            ])
            .unwrap_err();
        assert_eq!(
            problems,
            [
                "dusk: not a variation Test has (light, dark)",
                "[dark] color-glow: not a token this app supports",
                "[dark] color-error = \"red\": not a colour",
            ]
        );
        // The good change was not made either.
        assert_eq!(theme, Theme::new("Test"));

        theme.set_values(&[Change::new("dark", "color-accent", "#33FF66")]).unwrap();
        assert_eq!(theme.value(id::COLOR_ACCENT.0, dark()), Value { setting: Setting::Colour(Rgba(0x33FF66FF)), from_theme: true });
        assert_eq!(theme.set_count(), 1);
    }

    #[test]
    fn a_theme_sets_sizes_and_pictures_as_it_sets_colours() {
        let theme = Theme::from_file(
            "theme.toml",
            r##"
            name = "Test"
            [dark]
            radius-md = 20
            glass-blur = "soft"
            picture-background = "Beach"
            "##,
        )
        .unwrap();
        assert_eq!(theme.value(id::RADIUS_MD.0, dark()), Value { setting: Setting::Size(20.0), from_theme: true });
        assert_eq!(
            theme.notes,
            [
                "[dark] glass-blur = \"soft\": not a size (a number, 0 or more)",
                "[dark] picture-background = \"Beach\": not a picture's name (lower-case letters, digits and dashes, at most 32), or none",
            ]
        );
    }

    #[test]
    fn a_theme_names_its_own_pictures() {
        let themes = Theme::built_in();
        let names = |theme: &Theme| theme.pictures().iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let cat = themes.iter().find(|theme| theme.name == "Cat").unwrap();
        assert_eq!(names(cat), ["pebbles-dark", "pebbles-light"]);
        assert!(names(&themes[0]).is_empty());
    }

    #[test]
    fn cat_shows_its_pictures() {
        let cat = Theme::built_in().into_iter().find(|theme| theme.name == "Cat").unwrap();
        let light = VARIATIONS.iter().position(|&v| v == "light").unwrap();
        assert_eq!(cat.value(id::PICTURE_BACKGROUND.0, light).setting, Setting::Picture(Some(PictureName::new("pebbles-light").unwrap())));
        assert_eq!(cat.value(id::PICTURE_BACKGROUND.0, dark()).setting, Setting::Picture(Some(PictureName::new("pebbles-dark").unwrap())));
    }

    #[test]
    fn a_written_theme_reads_back_the_same_in_both_formats() {
        let mut theme = Theme::new("Say \"hi\"");
        theme
            .set_values(&[
                Change::new("light", "color-accent", "#0A6B1F"),
                Change::new("dark", "color-accent-muted", "#33FF6633"),
            ])
            .unwrap();
        for file_name in crate::format::file_names("theme") {
            let text = theme.to_file(&file_name).unwrap();
            assert_eq!(Theme::from_file(&file_name, &text).unwrap(), theme, "{file_name}");
        }

        // The same theme in each format: set values as values, every other
        // token as a comment holding its default.
        let toml = theme.to_file("theme.toml").unwrap();
        // Quotes inside the name: the TOML library writes a literal string.
        assert!(toml.contains("\nname = 'Say \"hi\"'\n"));
        assert!(toml.contains("\n[light]\n"));
        assert!(toml.contains("\ncolor-accent = \"#0A6B1F\"\n"));
        assert!(toml.contains("\n# color-error = \"#"));
        let markdown = theme.to_file("theme.md").unwrap();
        assert!(markdown.contains("\n# Say \"hi\"\n"));
        assert!(markdown.contains("\n## light\n"));
        assert!(markdown.contains("\n- color-accent: #0A6B1F\n"));
        assert!(markdown.contains("\n<!-- - color-error: #"));
    }

    /// A variation of a theme's own starts from a base one: what it leaves
    /// out is that one's, and it reads and writes back in both formats.
    #[test]
    fn a_theme_adds_variations_of_its_own() {
        let theme = Theme::from_file(
            "theme.md",
            "# Deep\n\n## dark\n- color-accent: #18D6E6\n\n## midnight\n- from: dark\n- color-background-body: #000001\n",
        )
        .unwrap();
        assert!(theme.notes.is_empty(), "{:?}", theme.notes);
        assert_eq!(theme.variations(), ["light", "dark", "midnight"]);
        let midnight = theme.variation("midnight").unwrap();
        assert_eq!(theme.base(midnight), dark());
        // Its own value, then its base one's (the theme's), then the default's.
        assert_eq!(theme.value(id::COLOR_BACKGROUND_BODY.0, midnight).setting, Setting::Colour(Rgba(0x000001FF)));
        assert_eq!(theme.value(id::COLOR_ACCENT.0, midnight), Value { setting: Setting::Colour(Rgba(0x18D6E6FF)), from_theme: true });
        assert_eq!(theme.value(id::COLOR_ERROR.0, midnight), theme.value(id::COLOR_ERROR.0, dark()));
        assert_eq!(theme.set_count(), 2);
        for file_name in crate::format::file_names("theme") {
            let text = theme.to_file(&file_name).unwrap();
            assert_eq!(Theme::from_file(&file_name, &text).unwrap(), theme, "{file_name}");
        }
    }

    #[test]
    fn a_variation_of_its_own_is_made_by_a_change_and_checked() {
        let mut theme = Theme::new("Test");
        // `from` is taken first, wherever the batch lists it.
        theme.set_values(&[Change::new("dim", "radius-md", "4"), Change::new("dim", "from", "light")]).unwrap();
        assert_eq!(theme.variations(), ["light", "dark", "dim"]);
        assert_eq!(theme.value(id::RADIUS_MD.0, 2).setting, Setting::Size(4.0));
        let problems = theme
            .set_values(&[
                Change::new("dark", "from", "light"),
                Change::new("Dusk", "from", "dark"),
                Change::new("dusk", "from", "dim"),
            ])
            .unwrap_err();
        assert_eq!(
            problems,
            [
                "[dark] from: dark is a base variation; only a theme's own starts from one",
                "Dusk: not a variation's name (lower-case letters, digits and dashes)",
                "[dusk] from = \"dim\": not a base variation (light, dark)",
            ]
        );
        assert_eq!(theme.variations(), ["light", "dark", "dim"]);
    }
}
