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
