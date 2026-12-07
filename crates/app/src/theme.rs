//! Design tokens and shared chrome.
//! One palette, one radius scale and one set of button/card components. Pages
//! compose these instead of inventing their own colours or padding, which is
//! what keeps the whole app looking like a single product.
//! Palette (dark):
//!   page #1a1917 · sidebar #211f1c · card #2a2825 · hover #322f2b
//!   border #3a3733 · input #23211e
//!   text #f2efe9 · muted #9a958b · disabled #6b675f
//!   gold #81b64c (hover #94c95c)
//!   win #81b64c · loss #e5534b · draw #8b8780

use egui::{Color32, Context, CornerRadius, Margin, Response, Stroke, Style, Visuals};

/// Card corner radius.
pub const RADIUS_CARD: u8 = 12;
/// Control (button, input, slider) corner radius.
pub const RADIUS_CONTROL: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ThemeKind {
    Midnight,
}

impl Default for ThemeKind {
    fn default() -> Self {
        ThemeKind::Midnight
    }
}

/// Board square colours. The default is Chess.com's green board, selectable in
/// Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoardTheme {
    /// Chess.com default: #ebecd0 / #739552.
    #[serde(alias = "Warm", alias = "Sage")]
    Green,
    Brown,
    Blue,
    #[serde(alias = "Slate")]
    Slate,
}

impl Default for BoardTheme {
    fn default() -> Self {
        BoardTheme::Green
    }
}

impl BoardTheme {
    pub const ALL: [BoardTheme; 4] = [
        BoardTheme::Green,
        BoardTheme::Brown,
        BoardTheme::Blue,
        BoardTheme::Slate,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BoardTheme::Green => "Chess.com",
            BoardTheme::Brown => "Brown",
            BoardTheme::Blue => "Blue",
            BoardTheme::Slate => "Slate",
        }
    }

    /// (light square, dark square, edge).
    pub fn colors(self) -> (Color32, Color32, Color32) {
        match self {
            BoardTheme::Green => (
                Color32::from_rgb(0xeb, 0xec, 0xd0),
                Color32::from_rgb(0x73, 0x95, 0x52),
                Color32::from_rgb(0x1e, 0x1e, 0x1e),
            ),
            BoardTheme::Brown => (
                Color32::from_rgb(0xf0, 0xd9, 0xb5),
                Color32::from_rgb(0xb5, 0x88, 0x63),
                Color32::from_rgb(0x1e, 0x1e, 0x1e),
            ),
            BoardTheme::Blue => (
                Color32::from_rgb(0xde, 0xe3, 0xe6),
                Color32::from_rgb(0x8c, 0xa2, 0xad),
                Color32::from_rgb(0x1e, 0x1e, 0x1e),
            ),
            BoardTheme::Slate => (
                Color32::from_rgb(0xd6, 0xda, 0xd6),
                Color32::from_rgb(0x6e, 0x7c, 0x74),
                Color32::from_rgb(0x1e, 0x1e, 0x1e),
            ),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub bg_alt: Color32,
    pub input: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub gold: Color32,
    pub gold_hover: Color32,
    pub teal: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub win: Color32,
    pub loss: Color32,
    pub draw: Color32,
    pub brilliant: Color32,
    pub best: Color32,
    pub inaccuracy: Color32,
    pub mistake: Color32,
    pub blunder: Color32,
    pub board_light: Color32,
    pub board_dark: Color32,
    pub board_edge: Color32,
    pub highlight: Color32,
    pub legal: Color32,
    pub last_move: Color32,
    pub check: Color32,
}

pub fn midnight() -> Palette {
    let (board_light, board_dark, board_edge) = BoardTheme::Green.colors();
    Palette {
        // Chess.com dark: #262626 window, #2f2f2f cards, green accent.
        bg: Color32::from_rgb(0x26, 0x26, 0x26),
        bg_alt: Color32::from_rgb(0x30, 0x30, 0x30),
        input: Color32::from_rgb(0x3b, 0x3b, 0x3b),
        panel: Color32::from_rgb(0x2d, 0x2d, 0x2d),
        card: Color32::from_rgb(0x2f, 0x2f, 0x2f),
        card_hover: Color32::from_rgb(0x36, 0x36, 0x36),
        border: Color32::from_rgb(0x3b, 0x3b, 0x3b),
        text: Color32::WHITE,
        text_dim: Color32::from_rgb(0xa3, 0xa3, 0xa3),
        text_faint: Color32::from_rgb(0x8e, 0x8e, 0x8e),
        // "gold" is the single accent token; the theme uses Chess.com green.
        gold: Color32::from_rgb(0x81, 0xb6, 0x4c),
        gold_hover: Color32::from_rgb(0x94, 0xc9, 0x5c),
        teal: Color32::from_rgb(129, 182, 76),
        success: Color32::from_rgb(129, 182, 76),
        warning: Color32::from_rgb(214, 168, 74),
        danger: Color32::from_rgb(229, 83, 75),
        win: Color32::from_rgb(129, 182, 76),
        loss: Color32::from_rgb(229, 83, 75),
        draw: Color32::from_rgb(139, 135, 128),
        brilliant: Color32::from_rgb(84, 190, 187),
        best: Color32::from_rgb(129, 182, 76),
        inaccuracy: Color32::from_rgb(214, 168, 74),
        mistake: Color32::from_rgb(226, 142, 74),
        blunder: Color32::from_rgb(229, 83, 75),
        board_light,
        board_dark,
        board_edge,
        // Chess.com selection / last-move yellow and dark legal-move hints.
        highlight: Color32::from_rgba_premultiplied(247, 247, 105, 120),
        legal: Color32::from_rgba_premultiplied(30, 30, 30, 72),
        last_move: Color32::from_rgba_premultiplied(247, 247, 105, 90),
        check: Color32::from_rgba_premultiplied(229, 60, 50, 150),
    }
}

impl ThemeKind {
    pub fn palette(self) -> Palette {
        match self {
            ThemeKind::Midnight => midnight(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeKind::Midnight => "Dark",
        }
    }

    pub fn toggled(self) -> ThemeKind {
        match self {
            ThemeKind::Midnight => ThemeKind::Midnight,
        }
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/InterVariable.ttf")).into(),
    );
    fonts.font_data.insert(
        "mono".into(),
        egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Regular.ttf"
        ))
        .into(),
    );
    fonts.font_data.insert(
        "display".into(),
        egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/Marcellus-Regular.ttf"
        ))
        .into(),
    );
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "inter".into());
    }
    fonts
        .families
        .insert(egui::FontFamily::Monospace, vec!["mono".into()]);
    fonts.families.insert(
        egui::FontFamily::Name("display".into()),
        vec!["display".into()],
    );
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &Context, kind: ThemeKind, scale: f32) {
    let p = kind.palette();
    let mut style = Style::default();
    let mut visuals = match kind {
        ThemeKind::Midnight => Visuals::dark(),
    };
    visuals.dark_mode = kind == ThemeKind::Midnight;
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.card;
    visuals.extreme_bg_color = p.input;
    visuals.faint_bg_color = p.bg_alt;
    visuals.hyperlink_color = p.gold;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_CARD);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.selection.bg_fill = p.gold.gamma_multiply(0.30);
    visuals.selection.stroke = Stroke::new(1.0_f32, p.gold);
    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_dim);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.widgets.inactive.bg_fill = p.card;
    visuals.widgets.inactive.weak_bg_fill = p.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.widgets.hovered.bg_fill = p.card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.active.bg_fill = p.card_hover;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.gold.gamma_multiply(0.7));
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.active.corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };

    style.visuals = visuals;
    style.animation_time = 0.15;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.window_margin = Margin::same(16);
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.slider_width = 150.0;
    style.spacing.interact_size.y = 26.0;
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(20.0));
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(12.5, egui::FontFamily::Monospace),
    );
    ctx.set_style(style);
    ctx.set_zoom_factor(scale.clamp(0.85, 1.6));
    ctx.style_mut(|s| {
        s.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_dim)
    });
}
