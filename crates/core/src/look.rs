//! The look: every theme the app knows, and which theme, which variation
//! and which font are picked. The one place that answers "what colour (or
//! size, or picture) is this token now?" and "which font draws the text?".

use crate::{
    ColourToken, DEFAULT_FONT, PictureName, PictureToken, Preferences, Rgba, Setting, SizeToken, Theme, TokenId, VARIATIONS,
};

#[derive(Debug)]
pub struct Look {
    pub themes: Vec<Theme>,
    /// The picked theme's place in `themes`.
    pub theme: usize,
    /// The picked variation's place in the picked theme's `variations`.
    pub variation: usize,
    /// The picked font's family name.
    pub font: String,
}

impl Look {
    /// The first theme, in its first variation, in the built-in font.
    pub fn new(themes: Vec<Theme>) -> Look {
        assert!(!themes.is_empty(), "a look needs at least the default theme");
        Look { themes, theme: 0, variation: 0, font: DEFAULT_FONT.to_string() }
    }

    /// This look, showing what `preferences` ask for: their theme, found by
    /// name, in their variation, in their font, one of `fonts` (the families
    /// this machine has) or the built-in one. The one check of the
    /// preferences' names: a name the look lacks is noted, and what it would
    /// have changed stays as it was.
    pub fn with_preferences(mut self, preferences: &Preferences, fonts: &[String]) -> (Look, Vec<String>) {
        let picks = &preferences.look;
        let mut notes = Vec::new();
        if let Some(name) = &picks.theme {
            match self.themes.iter().position(|theme| &theme.name == name) {
                Some(t) => self.theme = t,
                None => {
                    let known: Vec<&str> = self.themes.iter().map(|theme| theme.name.as_str()).collect();
                    notes.push(format!("{name}: no theme by that name ({})", known.join(", ")));
                }
            }
        }
        if let Some(name) = &picks.variation {
            match self.current().variation(name) {
                Ok(v) => self.variation = v,
                // Another theme's own variation: this one shows the base
                // variation it starts from, so a theme picked while in it
                // stays light or dark as it was.
                Err(problem) => match self.themes.iter().find_map(|theme| theme.own_from(name)) {
                    Some(base) => self.variation = base,
                    None => notes.push(problem),
                },
            }
        }
        if let Some(name) = &picks.font {
            match name == DEFAULT_FONT || fonts.contains(name) {
                true => self.font = name.clone(),
                false => notes.push(format!("{name}: no font by that name here (one installed, or {DEFAULT_FONT})")),
            }
        }
        (self, notes)
    }

    pub fn current(&self) -> &Theme {
        &self.themes[self.theme]
    }

    /// The picked variation's name.
    pub fn variation_name(&self) -> &str {
        self.current().variation_name(self.variation)
    }

    /// The base variation the picked one is or starts from: light or dark.
    pub fn base_variation(&self) -> &'static str {
        VARIATIONS[self.current().base(self.variation)]
    }

    /// A colour token's colour in the picked theme and variation.
    pub fn color(&self, token: ColourToken) -> Rgba {
        match self.setting(token.0) {
            Setting::Colour(rgba) => rgba,
            other => unreachable!("a colour token holds {other:?}"),
        }
    }

    /// A size token's size in the picked theme and variation.
    pub fn size(&self, token: SizeToken) -> f32 {
        match self.setting(token.0) {
            Setting::Size(number) => number,
            other => unreachable!("a size token holds {other:?}"),
        }
    }

    /// A picture token's picture in the picked theme and variation: a name,
    /// or `None` for no picture. The file is in the theme's own folder.
    pub fn picture(&self, token: PictureToken) -> Option<PictureName> {
        match self.setting(token.0) {
            Setting::Picture(name) => name,
            other => unreachable!("a picture token holds {other:?}"),
        }
    }

    /// A token's value in the picked theme and variation. It is always of
    /// the token's kind, which is why the three above cannot reach their
    /// `unreachable!`: the build types each id by the kind of its token's
    /// default, and a theme takes a value only as that kind (theme.rs's
    /// `check`, for files and for changes alike).
    fn setting(&self, token: TokenId) -> Setting {
        self.current().value(token, self.variation).setting
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_themes() -> Look {
        Look::new(vec![Theme::default_theme(), Theme::new("Terminal")])
    }

    fn preferring(theme: Option<&str>, variation: Option<&str>, font: Option<&str>) -> Preferences {
        let look = crate::Picks {
            theme: theme.map(str::to_string),
            variation: variation.map(str::to_string),
            font: font.map(str::to_string),
        };
        Preferences { look, ..Preferences::default() }
    }

    /// The fonts a machine might have.
    fn fonts() -> Vec<String> {
        vec!["Menlo".to_string()]
    }

    #[test]
    fn preferences_pick_a_theme_and_variation_by_name() {
        let (look, notes) = two_themes().with_preferences(&preferring(Some("Terminal"), Some("dark"), Some("Menlo")), &fonts());
        assert_eq!((look.current().name.as_str(), look.variation_name(), look.font.as_str()), ("Terminal", "dark", "Menlo"));
        assert!(notes.is_empty());
        // Nothing named: as built in.
        let (look, _) = two_themes().with_preferences(&Preferences::default(), &fonts());
        assert_eq!((look.theme, look.variation, look.font.as_str()), (0, 0, DEFAULT_FONT));
    }

    #[test]
    fn a_name_the_look_lacks_is_noted_and_changes_nothing() {
        let (look, notes) = two_themes().with_preferences(&preferring(Some("Nowhere"), Some("dim"), Some("Comic")), &fonts());
        assert_eq!((look.theme, look.variation, look.font.as_str()), (0, 0, DEFAULT_FONT));
        assert_eq!(
            notes,
            [
                "Nowhere: no theme by that name (Default, Terminal)",
                "dim: not a variation Default has (light, dark)",
                "Comic: no font by that name here (one installed, or Amarante)",
            ]
        );
    }

    #[test]
    fn a_look_gives_sizes_and_pictures() {
        let cat = Theme::built_in().into_iter().find(|theme| theme.name == "Cat").unwrap();
        let (look, _) = Look::new(vec![Theme::default_theme(), cat])
            .with_preferences(&preferring(Some("Cat"), Some("dark"), None), &fonts());
        assert_eq!(look.size(crate::id::RADIUS_MD), 12.0);
        assert_eq!(look.picture(crate::id::PICTURE_BACKGROUND), Some(PictureName::new("pebbles-dark").unwrap()));
        let (plain, _) = two_themes().with_preferences(&Preferences::default(), &fonts());
        assert_eq!(plain.picture(crate::id::PICTURE_BACKGROUND), None);
    }

    /// A theme's own variation is picked by name; in a theme without it the
    /// look shows the base variation it starts from.
    #[test]
    fn a_variation_of_a_themes_own_is_picked_by_name() {
        let mut deep = Theme::new("Deep");
        deep.set_values(&[crate::Change::new("midnight", "from", "dark")]).unwrap();
        let themes = || vec![Theme::default_theme(), deep.clone()];
        let (look, notes) = Look::new(themes()).with_preferences(&preferring(Some("Deep"), Some("midnight"), None), &fonts());
        assert_eq!((look.variation_name(), look.base_variation()), ("midnight", "dark"));
        assert!(notes.is_empty());
        let (look, notes) = Look::new(themes()).with_preferences(&preferring(Some("Default"), Some("midnight"), None), &fonts());
        assert_eq!((look.variation_name(), look.base_variation()), ("dark", "dark"));
        assert!(notes.is_empty());
    }
}
