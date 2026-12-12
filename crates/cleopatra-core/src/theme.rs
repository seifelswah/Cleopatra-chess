//! Shared theme kind. The colour palette itself lives in the UI crate
//! (egui/Tauri) so this crate stays free of windowing/rendering deps.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ThemeKind {
    #[serde(alias = "Midnight", alias = "Dark")]
    CleopatraGreen,
    MidnightBlue,
    Terracotta,
    Amethyst,
    GraphiteTeal,
    Daylight,
}

impl Default for ThemeKind {
    fn default() -> Self {
        ThemeKind::CleopatraGreen
    }
}

/// Board colours are independent of the interface theme so the board stays
/// comfortable to read in every palette. `Auto` keeps the active theme's own
/// board colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoardTheme {
    #[default]
    Auto,
    Classic,
    Walnut,
    Slate,
    Ocean,
    Rose,
}

impl BoardTheme {
    pub fn all() -> [BoardTheme; 6] {
        [
            BoardTheme::Auto,
            BoardTheme::Classic,
            BoardTheme::Walnut,
            BoardTheme::Slate,
            BoardTheme::Ocean,
            BoardTheme::Rose,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            BoardTheme::Auto => "Auto (theme)",
            BoardTheme::Classic => "Classic Green",
            BoardTheme::Walnut => "Walnut",
            BoardTheme::Slate => "Slate",
            BoardTheme::Ocean => "Ocean",
            BoardTheme::Rose => "Rose",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            BoardTheme::Auto => "auto",
            BoardTheme::Classic => "classic",
            BoardTheme::Walnut => "walnut",
            BoardTheme::Slate => "slate",
            BoardTheme::Ocean => "ocean",
            BoardTheme::Rose => "rose",
        }
    }

    pub fn from_key(key: &str) -> Option<BoardTheme> {
        Self::all()
            .into_iter()
            .find(|board| board.key().eq_ignore_ascii_case(key.trim()))
    }

    /// Light and dark square colours as hex. `None` means the active theme
    /// already carries the right board colours.
    pub fn colors(self) -> Option<(&'static str, &'static str)> {
        match self {
            BoardTheme::Auto => None,
            BoardTheme::Classic => Some(("#ebecd0", "#739552")),
            BoardTheme::Walnut => Some(("#f0d9b5", "#b58863")),
            BoardTheme::Slate => Some(("#dee3e6", "#8ca2ad")),
            BoardTheme::Ocean => Some(("#dce9f0", "#4e7a95")),
            BoardTheme::Rose => Some(("#f2dfe3", "#a36472")),
        }
    }
}

impl ThemeKind {
    pub fn all() -> [ThemeKind; 6] {
        [
            ThemeKind::CleopatraGreen,
            ThemeKind::MidnightBlue,
            ThemeKind::Terracotta,
            ThemeKind::Amethyst,
            ThemeKind::GraphiteTeal,
            ThemeKind::Daylight,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeKind::CleopatraGreen => "Cleopatra Green",
            ThemeKind::MidnightBlue => "Midnight Blue",
            ThemeKind::Terracotta => "Terracotta",
            ThemeKind::Amethyst => "Amethyst",
            ThemeKind::GraphiteTeal => "Graphite Teal",
            ThemeKind::Daylight => "Daylight",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ThemeKind::CleopatraGreen => "cleopatra-green",
            ThemeKind::MidnightBlue => "midnight-blue",
            ThemeKind::Terracotta => "terracotta",
            ThemeKind::Amethyst => "amethyst",
            ThemeKind::GraphiteTeal => "graphite-teal",
            ThemeKind::Daylight => "daylight",
        }
    }

    pub fn from_key(key: &str) -> Option<ThemeKind> {
        match key {
            "CleopatraGreen" | "cleopatra-green" => Some(ThemeKind::CleopatraGreen),
            "MidnightBlue" | "midnight-blue" => Some(ThemeKind::MidnightBlue),
            "Terracotta" | "terracotta" => Some(ThemeKind::Terracotta),
            "Amethyst" | "amethyst" => Some(ThemeKind::Amethyst),
            "GraphiteTeal" | "graphite-teal" => Some(ThemeKind::GraphiteTeal),
            "Daylight" | "daylight" => Some(ThemeKind::Daylight),
            _ => None,
        }
    }

    pub fn toggled(self) -> ThemeKind {
        match self {
            ThemeKind::Daylight => ThemeKind::CleopatraGreen,
            _ => ThemeKind::Daylight,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_themes_roundtrip_from_ui_keys() {
        for board in BoardTheme::all() {
            assert_eq!(BoardTheme::from_key(board.key()), Some(board));
        }
        assert_eq!(BoardTheme::from_key("walnut"), Some(BoardTheme::Walnut));
        assert_eq!(BoardTheme::default(), BoardTheme::Auto);
        assert!(BoardTheme::Auto.colors().is_none());
        assert_eq!(BoardTheme::Classic.colors(), Some(("#ebecd0", "#739552")));
    }

    #[test]
    fn theme_keys_match_the_frontend() {
        for kind in ThemeKind::all() {
            assert_eq!(ThemeKind::from_key(kind.key()), Some(kind));
        }
    }
}
