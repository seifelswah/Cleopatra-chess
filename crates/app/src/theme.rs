//! Design tokens and shared chrome.
//! One palette, one radius scale and one set of button/card components. Pages
//! compose these instead of inventing their own colours or padding, which is
//! what keeps the whole app looking like a single product.
//! Semantic colours are fixed across themes: win #81b64c (green),
//! loss #e5534b (red), draw #8b8780 (gray). Each theme sets its own
//! accent and board colours.

use egui::{
    Color32, Context, CornerRadius, FontId, Margin, Rect, Sense, Stroke, Style, Vec2, Visuals,
};

use crate::icons;

/// Card corner radius.
pub const RADIUS_CARD: u8 = 12;
/// Control (button, input, slider) corner radius.
pub const RADIUS_CONTROL: u8 = 8;

pub use cleopatra_core::{BoardTheme, ThemeKind};

/// Resolve a [`ThemeKind`] to its concrete [`Theme`] (colour palette, etc.).
/// Kept in the UI crate so the core crate stays free of rendering types.
impl Theme {
    /// Override the theme's board colours with an explicit board palette.
    /// `BoardTheme::Auto` leaves the theme's own colours untouched.
    pub fn with_board(mut self, board: BoardTheme) -> Theme {
        if let Some((light, dark)) = board.colors() {
            self.board_light = hex(light);
            self.board_dark = hex(dark);
        }
        self
    }
}

pub fn theme_for(kind: ThemeKind) -> Theme {
    match kind {
        ThemeKind::CleopatraGreen => cleopatra_green(),
        ThemeKind::MidnightBlue => midnight_blue(),
        ThemeKind::Terracotta => terracotta(),
        ThemeKind::Amethyst => amethyst(),
        ThemeKind::GraphiteTeal => graphite_teal(),
        ThemeKind::Daylight => daylight(),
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
    pub teal: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub loss: Color32,
    pub draw: Color32,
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

/// A resolved theme: the single source of truth for the app's colours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    pub name: String,
    pub is_dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub input: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub win: Color32,
    pub loss: Color32,
    pub draw: Color32,
    pub board_light: Color32,
    pub board_dark: Color32,
    pub board_edge: Color32,
    pub highlight: Color32,
}

/// Fixed semantic colours: wins are green, losses red, draws gray.
const WIN_COLOR: &str = "#81b64c";
const LOSS_COLOR: &str = "#e5534b";
const DRAW_COLOR: &str = "#8b8780";

fn hex(s: &str) -> Color32 {
    let s = s.trim_start_matches('#');
    let b = s.as_bytes();
    Color32::from_rgb(
        u8::from_str_radix(std::str::from_utf8(&b[0..2]).unwrap(), 16).unwrap(),
        u8::from_str_radix(std::str::from_utf8(&b[2..4]).unwrap(), 16).unwrap(),
        u8::from_str_radix(std::str::from_utf8(&b[4..6]).unwrap(), 16).unwrap(),
    )
}

fn luminance(c: Color32) -> f32 {
    fn chan(v: u8) -> f32 {
        let v = v as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    let l = 0.2126 * chan(c.r()) + 0.7152 * chan(c.g()) + 0.0722 * chan(c.b());
    l
}

fn contrast(a: Color32, b: Color32) -> f64 {
    let (hi, lo) = if luminance(a) > luminance(b) {
        (luminance(a), luminance(b))
    } else {
        (luminance(b), luminance(a))
    };
    ((hi + 0.05) / (lo + 0.05)) as f64
}

/// Colours for the brand cat face: black with white eyes, unless black is
/// not readable on the accent tile, in which case use accent_text.
pub fn cat_face_colors(theme: &Theme) -> (Color32, Color32) {
    let face = if contrast(theme.accent, Color32::BLACK) >= 4.5 {
        Color32::BLACK
    } else {
        theme.accent_text
    };
    (face, Color32::WHITE)
}

fn accent_text_for(accent: Color32) -> Color32 {
    if contrast(accent, Color32::BLACK) >= 4.5 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn cleopatra_green() -> Theme {
    let accent = hex("#81b64c");
    Theme {
        name: "Cleopatra Green".to_string(),
        is_dark: true,
        bg: hex("#262626"),
        sidebar: hex("#2d2d2d"),
        card: hex("#363636"),
        card_hover: hex("#3d3d3d"),
        input: hex("#3b3b3b"),
        border: hex("#3b3b3b"),
        text: Color32::WHITE,
        text_muted: hex("#8e8e8e"),
        accent,
        accent_text: accent_text_for(accent),
        win: hex(WIN_COLOR),
        loss: hex(LOSS_COLOR),
        draw: hex(DRAW_COLOR),
        board_light: hex("#ebecd0"),
        board_dark: hex("#739552"),
        board_edge: hex("#1e1e1e"),
        highlight: Color32::from_rgba_premultiplied(10, 42, 15, 120),
    }
}

fn midnight_blue() -> Theme {
    let accent = hex("#5b9bd5");
    Theme {
        name: "Midnight Blue".to_string(),
        is_dark: true,
        bg: hex("#14181f"),
        sidebar: hex("#1a202a"),
        card: hex("#222a37"),
        card_hover: hex("#2a3445"),
        input: hex("#1d2430"),
        border: hex("#2e3848"),
        text: hex("#f1f4f9"),
        text_muted: hex("#8a94a6"),
        accent,
        accent_text: accent_text_for(accent),
        win: hex(WIN_COLOR),
        loss: hex(LOSS_COLOR),
        draw: hex(DRAW_COLOR),
        board_light: hex("#d5dee8"),
        board_dark: hex("#3f5a6e"),
        board_edge: hex("#10161d"),
        highlight: Color32::from_rgba_premultiplied(26, 42, 99, 120),
    }
}

fn terracotta() -> Theme {
    let accent = hex("#e07a5f");
    Theme {
        name: "Terracotta".to_string(),
        is_dark: true,
        bg: hex("#26211c"),
        sidebar: hex("#2e2822"),
        card: hex("#3a332b"),
        card_hover: hex("#443c32"),
        input: hex("#332d26"),
        border: hex("#4a4237"),
        text: hex("#f5efe8"),
        text_muted: hex("#a39888"),
        accent,
        accent_text: accent_text_for(accent),
        win: hex(WIN_COLOR),
        loss: hex(LOSS_COLOR),
        draw: hex(DRAW_COLOR),
        board_light: hex("#f2e2d6"),
        board_dark: hex("#8a5a44"),
        board_edge: hex("#2b1a12"),
        highlight: Color32::from_rgba_premultiplied(66, 44, 18, 120),
    }
}

fn amethyst() -> Theme {
    let accent = hex("#a78bfa");
    Theme {
        name: "Amethyst".to_string(),
        is_dark: true,
        bg: hex("#1f1b26"),
        sidebar: hex("#261f2f"),
        card: hex("#30283b"),
        card_hover: hex("#3a3147"),
        input: hex("#2a2334"),
        border: hex("#403650"),
        text: hex("#f3effa"),
        text_muted: hex("#9a90ad"),
        accent,
        accent_text: accent_text_for(accent),
        win: hex(WIN_COLOR),
        loss: hex(LOSS_COLOR),
        draw: hex(DRAW_COLOR),
        board_light: hex("#e8e2f0"),
        board_dark: hex("#5a4a7a"),
        board_edge: hex("#1a1226"),
        highlight: Color32::from_rgba_premultiplied(26, 18, 66, 120),
    }
}

fn graphite_teal() -> Theme {
    let accent = hex("#4fb3b8");
    Theme {
        name: "Graphite Teal".to_string(),
        is_dark: true,
        bg: hex("#1c1f21"),
        sidebar: hex("#23272a"),
        card: hex("#2c3135"),
        card_hover: hex("#343a3f"),
        input: hex("#272c30"),
        border: hex("#3a4147"),
        text: hex("#eef2f4"),
        text_muted: hex("#8f9aa1"),
        accent,
        accent_text: accent_text_for(accent),
        win: hex(WIN_COLOR),
        loss: hex(LOSS_COLOR),
        draw: hex(DRAW_COLOR),
        board_light: hex("#d9e4e0"),
        board_dark: hex("#3a5a54"),
        board_edge: hex("#0e1a18"),
        highlight: Color32::from_rgba_premultiplied(10, 42, 34, 120),
    }
}

fn daylight() -> Theme {
    let accent = hex("#5d8f2e");
    Theme {
        name: "Daylight".to_string(),
        is_dark: false,
        bg: hex("#f3f1ec"),
        sidebar: hex("#e9e6df"),
        card: hex("#ffffff"),
        card_hover: hex("#f7f5f0"),
        input: hex("#ece9e2"),
        border: hex("#d8d4ca"),
        text: hex("#1d1d1b"),
        text_muted: hex("#6b675f"),
        accent,
        accent_text: accent_text_for(accent),
        win: hex(WIN_COLOR),
        loss: hex(LOSS_COLOR),
        draw: hex(DRAW_COLOR),
        board_light: hex("#f0f2f0"),
        board_dark: hex("#9aa8b0"),
        board_edge: hex("#c0c7c2"),
        highlight: Color32::from_rgba_premultiplied(20, 26, 30, 120),
    }
}

impl Theme {
    pub fn palette(&self) -> Palette {
        Palette {
            bg: self.bg,
            bg_alt: self.card_hover,
            input: self.input,
            panel: self.card_hover,
            card: self.card,
            card_hover: self.card_hover,
            border: self.border,
            text: self.text,
            text_dim: self.text_muted,
            text_faint: self.text_muted,
            gold: self.accent,
            teal: self.accent,
            success: self.win,
            warning: self.draw,
            danger: self.loss,
            loss: self.loss,
            draw: self.draw,
            mistake: Color32::from_rgb(0xe2, 0x8e, 0x4a),
            blunder: self.loss,
            board_light: self.board_light,
            board_dark: self.board_dark,
            board_edge: self.board_edge,
            highlight: self.highlight,
            legal: Color32::from_rgba_premultiplied(30, 30, 30, 72),
            last_move: Color32::from_rgba_premultiplied(10, 42, 15, 90),
            check: Color32::from_rgba_premultiplied(229, 60, 50, 150),
        }
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/InterVariable.ttf"))
            .into(),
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

// ============================================================
// Theme application with a short lerp. apply_theme is called
// every frame; colours interpolate from the previous theme
// to the new one over about 200 ms.
// ============================================================

struct AnimState {
    from: Theme,
    target: Theme,
    started: std::time::Instant,
}

thread_local! {
    static THEME_ANIM: std::cell::RefCell<Option<AnimState>> =
        std::cell::RefCell::new(None);
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |x: u8, y: u8| -> u8 {
        let v = (x as f32 + (y as f32 - x as f32) * t).round();
        v.clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

fn lerp_theme(from: &Theme, to: &Theme, t: f32) -> Theme {
    let pick = |f: Color32, t2: Color32| lerp_color(f, t2, t);
    Theme {
        name: from.name.clone(),
        is_dark: if t >= 0.5 { to.is_dark } else { from.is_dark },
        bg: pick(from.bg, to.bg),
        sidebar: pick(from.sidebar, to.sidebar),
        card: pick(from.card, to.card),
        card_hover: pick(from.card_hover, to.card_hover),
        input: pick(from.input, to.input),
        border: pick(from.border, to.border),
        text: pick(from.text, to.text),
        text_muted: pick(from.text_muted, to.text_muted),
        accent: pick(from.accent, to.accent),
        accent_text: if from.accent_text == to.accent_text {
            from.accent_text
        } else if t >= 0.5 {
            to.accent_text
        } else {
            from.accent_text
        },
        win: pick(from.win, to.win),
        loss: pick(from.loss, to.loss),
        draw: pick(from.draw, to.draw),
        board_light: pick(from.board_light, to.board_light),
        board_dark: pick(from.board_dark, to.board_dark),
        board_edge: pick(from.board_edge, to.board_edge),
        highlight: pick(from.highlight, to.highlight),
    }
}

fn apply_style_from(theme: &Theme, ctx: &Context) {
    let mut style = Style::default();
    let mut visuals = if theme.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.dark_mode = theme.is_dark;
    visuals.override_text_color = Some(theme.text);
    visuals.panel_fill = theme.bg;
    visuals.window_fill = theme.card;
    visuals.extreme_bg_color = theme.input;
    visuals.faint_bg_color = theme.bg;
    visuals.hyperlink_color = theme.accent;
    visuals.window_stroke = Stroke::new(1.0_f32, theme.border);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_CARD);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.selection.bg_fill = theme.accent.gamma_multiply(0.30);
    visuals.selection.stroke = Stroke::new(1.0_f32, theme.accent);
    visuals.widgets.noninteractive.bg_fill = theme.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, theme.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, theme.text_muted);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.widgets.inactive.bg_fill = theme.input;
    visuals.widgets.inactive.weak_bg_fill = theme.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, theme.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, theme.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.widgets.hovered.bg_fill = theme.card_hover;
    visuals.widgets.hovered.weak_bg_fill = theme.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, theme.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, theme.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.active.bg_fill = theme.card_hover;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, theme.accent.gamma_multiply(0.7));
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, theme.text);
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
}

pub fn apply_theme(ctx: &Context, target: &Theme) {
    let now = std::time::Instant::now();
    let st = THEME_ANIM.with(|s| s.borrow_mut().take());
    match st {
        None => {
            let st = AnimState {
                from: target.clone(),
                target: target.clone(),
                started: now,
            };
            THEME_ANIM.with(|s| *s.borrow_mut() = Some(st));
            apply_style_from(target, ctx);
        }
        Some(mut st) => {
            if st.target != *target {
                st.target = target.clone();
                st.started = now;
            }
            let elapsed = now.duration_since(st.started);
            let t = (elapsed.as_millis() as f32 / 200.0).clamp(0.0, 1.0);
            let current = lerp_theme(&st.from, target, t);
            apply_style_from(&current, ctx);
            st.from = current;
            THEME_ANIM.with(|s| *s.borrow_mut() = Some(st));
        }
    }
}

/// The theme that is currently being displayed (after the lerp).
pub fn resolved_theme() -> Theme {
    THEME_ANIM.with(|s| {
        let st = s.borrow();
        match st.as_ref() {
            Some(st) => {
                let elapsed = std::time::Instant::now().duration_since(st.started);
                let t = (elapsed.as_millis() as f32 / 200.0).clamp(0.0, 1.0);
                lerp_theme(&st.from, &st.target, t)
            }
            None => theme_for(ThemeKind::CleopatraGreen),
        }
    })
}

pub fn apply(ctx: &Context, kind: ThemeKind, board: BoardTheme, scale: f32) {
    apply_theme(ctx, &theme_for(kind).with_board(board));
    ctx.set_zoom_factor(scale.clamp(0.85, 1.6));
}

// ============================================================
// UI helpers built on the palette. Pages compose these instead
// of inventing their own padding, radii or text styles.
// ============================================================

/// A card frame filled with `palette.card`, radius `RADIUS_CARD`.
pub fn card(palette: Palette) -> egui::Frame {
    egui::Frame::default()
        .fill(palette.card)
        .corner_radius(CornerRadius::same(RADIUS_CARD))
        .inner_margin(Margin::same(16))
}

/// A horizontal divider using `palette.border`. It allocates its own row, so
/// it lands where it is called instead of in the middle of the remaining space.
pub fn divider(ui: &mut egui::Ui, palette: Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, palette.border);
}

/// A small rounded pill with the given text and colour.
pub fn pill(ui: &mut egui::Ui, palette: Palette, text: &str, color: Color32) -> egui::Response {
    let font = FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), color);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new((galley.size().x + 16.0).max(28.0), 24.0),
        egui::Sense::click(),
    );
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), palette.input);
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), palette.card_hover);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(11.0),
        color,
    );
    response
}

/// Big text for the page title.
pub fn display(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text).size(size)
}

/// Small muted label.
pub fn caps(text: impl Into<String>, color: Color32, size: f32) -> egui::RichText {
    egui::RichText::new(text).size(size).color(color)
}

/// A green/gold-filled button.
pub fn primary(ui: &mut egui::Ui, palette: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(13.0)
                .color(palette.text)
                .strong(),
        )
        .fill(palette.gold)
        .min_size(Vec2::new(0.0, 30.0)),
    )
}

/// A medium-grey button.
pub fn secondary(ui: &mut egui::Ui, palette: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(13.0)
                .color(palette.text)
                .strong(),
        )
        .fill(palette.panel)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .min_size(Vec2::new(0.0, 30.0)),
    )
}

/// A text-only button with no fill.
pub fn ghost(ui: &mut egui::Ui, palette: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(13.0)
                .color(palette.text)
                .strong(),
        )
        .fill(palette.card)
        .min_size(Vec2::new(0.0, 26.0)),
    )
}

/// An icon button with a tooltip.
pub fn icon_button(
    ui: &mut egui::Ui,
    palette: Palette,
    icon: crate::icons::Icon,
    tooltip: &str,
    size: f32,
) -> egui::Response {
    let sz = size.max(32.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(sz), egui::Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(r, CornerRadius::same(8), palette.card_hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let glyph = Rect::from_center_size(r.center(), Vec2::splat(sz * 0.46));
    icons::paint(&ui.painter(), glyph, icon, palette.text, 1.6);
    resp.on_hover_text(tooltip)
}

/// An evaluation bar: a 6mm vertical bar showing the engine score.
pub fn eval_bar(
    ui: &mut egui::Ui,
    palette: Palette,
    white_percent: f64,
    height: f32,
    width: f32,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(width.max(8.0), height), egui::Sense::hover());
    let white = (white_percent.clamp(-100.0, 100.0) / 100.0) as f32;
    let _half = height * 0.5;
    let w = (rect.width() * (white * 0.5 + 0.5)).max(0.0);
    if white >= 0.0 {
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(w.max(0.0), rect.height())),
            CornerRadius::same(2),
            palette.gold,
        );
    } else {
        ui.painter().rect_filled(
            Rect::from_min_size(
                rect.min + Vec2::new(rect.width() - w.abs().max(0.0), 0.0),
                Vec2::new(w.abs().max(0.0), rect.height()),
            ),
            CornerRadius::same(2),
            palette.danger,
        );
    }
    resp
}

/// An empty-state message used when a page has no data yet. The body wraps
/// instead of running off the card at narrow widths.
pub fn empty_state(ui: &mut egui::Ui, palette: Palette, title: &str, body: &str) -> egui::Response {
    let width = ui.available_width();
    egui::Frame::NONE
        .fill(palette.card)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(16, 18))
        .show(ui, |ui| {
            ui.set_width((width - 32.0).max(80.0));
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(title).size(14.0).color(palette.text));
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(body)
                        .size(11.5)
                        .color(palette.text_faint),
                );
            });
        })
        .response
}

/// A small circular avatar with the initial letter.
pub fn avatar(ui: &mut egui::Ui, palette: Palette, initial: &str, size: f32) {
    let (r, _resp) = ui.allocate_exact_size(Vec2::splat(size.max(16.0)), egui::Sense::hover());
    ui.painter()
        .circle_filled(r.center(), (size * 0.5).max(8.0), palette.card_hover);
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        egui::FontId::proportional((size * 0.45).max(6.0)),
        palette.text,
    );
}

/// Colour used for move-class badges in the analysis report.
pub fn class_color(palette: Palette, class: chess_core::analysis::MoveClass) -> Color32 {
    match class {
        chess_core::analysis::MoveClass::Brilliant => palette.gold,
        chess_core::analysis::MoveClass::Best => palette.gold,
        chess_core::analysis::MoveClass::Excellent => palette.teal,
        chess_core::analysis::MoveClass::Good => palette.success,
        chess_core::analysis::MoveClass::Book => palette.draw,
        chess_core::analysis::MoveClass::Inaccuracy => palette.warning,
        chess_core::analysis::MoveClass::Mistake => palette.mistake,
        chess_core::analysis::MoveClass::Blunder => palette.blunder,
        chess_core::analysis::MoveClass::MissedWin => palette.loss,
    }
}
