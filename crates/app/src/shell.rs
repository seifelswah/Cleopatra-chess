//! Window chrome: the navigation rail and the top bar.
//!
//! Both are ordinary egui panels, so the chrome reflows with the window instead
//! of scaling a fixed mockup: the rail collapses to icons on narrow windows and
//! every control keeps a constant, readable size at any resolution.
//!
//! Colours are lifted from the reference stylesheet and shared through
//! [`Chrome`]; pages use [`crate::theme::Palette`] and the two sets agree.

use crate::app::{ChessApp, Nav};
use crate::icons::{self, Icon};
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, Response,
    Sense, Vec2,
};

pub const SIDEBAR_W: f32 = 212.0;
/// Rail width once the labels are dropped (narrow windows).
pub const SIDEBAR_COMPACT_W: f32 = 68.0;
pub const TOPBAR_H: f32 = 56.0;
/// Below this window width the rail collapses to icons and the chrome tightens.
pub const COMPACT_BELOW: f32 = 900.0;

pub fn is_compact(width: f32) -> bool {
    width < COMPACT_BELOW
}

/// Colours lifted from the reference stylesheet.
#[derive(Clone, Copy)]
pub struct Chrome {
    pub win: Color32,
    pub side: Color32,
    pub tile: Color32,
    pub tile_hover: Color32,
    pub table: Color32,
    pub row_hover: Color32,
    pub stats: Color32,
    pub pill: Color32,
    pub line: Color32,
    pub nav_idle: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub soft: Color32,
    pub green: Color32,
    pub red: Color32,
    pub gray: Color32,
}

impl Chrome {
    pub fn from_theme(theme: &crate::theme::Theme) -> Self {
        Self {
            win: theme.bg,
            side: theme.sidebar,
            tile: theme.card,
            tile_hover: theme.card_hover,
            table: theme.card,
            row_hover: theme.card_hover,
            stats: theme.card,
            pill: theme.input,
            line: theme.border,
            nav_idle: theme.text_muted,
            text: theme.text,
            muted: theme.text_muted,
            soft: theme.text,
            green: theme.accent,
            red: theme.loss,
            gray: theme.draw,
        }
    }

}

/// The bundled Inter is a single variable weight, so "bold" is emulated by
/// drawing the glyphs twice with a sub-pixel offset.
pub fn bold_text(p: &egui::Painter, pos: Pos2, align: Align2, text: &str, font: FontId, color: Color32) {
    let offset = (font.size * 0.035).min(0.7);
    p.text(pos, align, text, font.clone(), color);
    p.text(pos + Vec2::new(offset, 0.0), align, text, font, color);
}

/// The sidebar destinations, grouped the way the rail presents them.
fn nav_groups() -> [(&'static str, &'static [(Nav, Icon, &'static str)]); 3] {
    [
        (
            "PLAY",
            &[
                (Nav::Home, Icon::Home, "Home"),
                (Nav::Play, Icon::Pawn, "Play"),
                (Nav::Puzzles, Icon::PuzzlePart, "Puzzles"),
                (Nav::Bots, Icon::Bots, "Play bots"),
            ],
        ),
        (
            "IMPROVE",
            &[
                (Nav::Analysis, Icon::Bars, "Analysis"),
                (Nav::Learn, Icon::Cap, "Learn"),
                (Nav::Openings, Icon::Openings, "Openings"),
                (Nav::Endgames, Icon::Endgames, "Endgames"),
            ],
        ),
        (
            "ACCOUNT",
            &[
                (Nav::History, Icon::Clock, "History"),
                (Nav::Profile, Icon::Profile, "Profile"),
                (Nav::Settings, Icon::Settings, "Settings"),
            ],
        ),
    ]
}

impl ChessApp {
    pub fn chrome_colors(&self) -> Chrome {
        Chrome::from_theme(&self.theme)
    }

    /// The left rail: brand, every destination, engine status.
    pub fn sidebar(&mut self, ui: &mut egui::Ui, compact: bool) {
        let c = self.chrome_colors();
        ui.add_space(14.0);

        // Brand mark: a black cat head with white eyes on the accent tile, the
        // same drawing as `assets/branding/cleopatra-chess.svg`.
        let (brand, brand_resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
        let mark = Rect::from_center_size(
            Pos2::new(
                if compact {
                    brand.center().x
                } else {
                    brand.left() + 32.0
                },
                brand.center().y,
            ),
            Vec2::splat(32.0),
        );
        ui.painter()
            .rect_filled(mark, CornerRadius::same(9), c.green);
        let (face, eye) = crate::theme::cat_face_colors(&self.theme);
        icons::cat_face(
            &ui.painter(),
            mark.shrink(4.0),
            face,
            eye,
        );
        if !compact {
            bold_text(
                &ui.painter(),
                Pos2::new(mark.right() + 10.0, brand.center().y - 7.0),
                Align2::LEFT_CENTER,
                "Cleopatra",
                FontId::proportional(15.0),
                c.text,
            );
            ui.painter().text(
                Pos2::new(mark.right() + 11.0, brand.center().y + 9.0),
                Align2::LEFT_CENTER,
                "CHESS",
                FontId::proportional(9.0),
                c.green,
            );
        }
        if brand_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if brand_resp.clicked() {
            self.navigate(Nav::Home);
        }

        ui.add_space(10.0);
        // Footer first: it owns the bottom of the rail, so the destinations
        // above it can never be overdrawn by it.
        egui::TopBottomPanel::bottom("rail-footer")
            .exact_height(if compact { 44.0 } else { 62.0 })
            .frame(egui::Frame::NONE.fill(c.side))
            .show_inside(ui, |ui| {
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(6.0);
                    let status = self.engine_status.clone();
                    let online = self.stockfish_available;
                    ui.horizontal(|ui| {
                        ui.add_space(if compact { 30.0 } else { 24.0 });
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                        ui.painter().circle_filled(
                            dot.center(),
                            3.5,
                            if online { c.green } else { c.gray },
                        );
                        if !compact {
                            ui.label(
                                egui::RichText::new(crate::app::truncate_text(&status, 24))
                                    .size(11.5)
                                    .color(c.nav_idle),
                            )
                            .on_hover_text(status);
                        }
                    });
                    ui.add_space(6.0);
                    if !compact {
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            ui.label(crate::theme::caps(
                                concat!("v", env!("CARGO_PKG_VERSION"), " · MIT"),
                                c.muted,
                                10.0,
                            ));
                        });
                        ui.add_space(8.0);
                        if ui
                            .button("Light UI")
                            .on_hover_text("Switch between the dark themes and Daylight")
                            .clicked()
                        {
                            self.settings.theme = self.settings.theme.toggled();
                            self.apply_theme(ui.ctx());
                        }
                    }
                });
            });
        let mut jump = None;
        egui::ScrollArea::vertical()
            .id_salt("sidebar-nav")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, (title, items)) in nav_groups().iter().enumerate() {
                    if compact {
                        if index > 0 {
                            ui.add_space(8.0);
                            let (line, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 1.0),
                                Sense::hover(),
                            );
                            let line = Rect::from_center_size(
                                line.center(),
                                Vec2::new(line.width() - 24.0, 1.0),
                            );
                            ui.painter().rect_filled(line, CornerRadius::ZERO, c.line);
                        }
                        ui.add_space(8.0);
                    } else {
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            ui.label(crate::theme::caps(*title, c.muted, 10.0));
                        });
                        ui.add_space(4.0);
                    }
                    for (nav, icon, label) in items.iter() {
                        let active = self.nav == *nav;
                        if self.nav_item(ui, *icon, label, active, compact).clicked() {
                            jump = Some(*nav);
                        }
                    }
                }
            });
        if let Some(nav) = jump {
            self.navigate(nav);
        }

    }

    fn nav_item(
        &mut self,
        ui: &mut egui::Ui,
        icon: Icon,
        label: &str,
        active: bool,
        compact: bool,
    ) -> Response {
        let c = self.chrome_colors();
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 36.0),
            Sense::click(),
        );
        let body = rect.shrink2(Vec2::new(10.0, 1.0));
        if active {
            ui.painter()
                .rect_filled(body, CornerRadius::same(8), c.tile);
            let bar = Rect::from_center_size(
                Pos2::new(rect.left() + 12.0, rect.center().y),
                Vec2::new(3.0, 18.0),
            );
            ui.painter().rect_filled(bar, CornerRadius::same(2), c.green);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(body, CornerRadius::same(8), c.tile_hover);
        }
        let color = if active || resp.hovered() {
            c.text
        } else {
            c.nav_idle
        };
        if compact {
            icons::paint(
                &ui.painter(),
                Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
                icon,
                if active { c.green } else { color },
                1.7,
            );
            return resp.on_hover_text(label);
        }
        icons::paint(
            &ui.painter(),
            Rect::from_min_size(
                Pos2::new(rect.left() + 22.0, rect.center().y - 8.0),
                Vec2::splat(16.0),
            ),
            icon,
            if active { c.green } else { color },
            1.7,
        );
        let pos = Pos2::new(rect.left() + 48.0, rect.center().y);
        if active {
            bold_text(
                &ui.painter(),
                pos,
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(13.5),
                color,
            );
        } else {
            ui.painter().text(
                pos,
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(13.5),
                color,
            );
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp
    }

    /// The top bar: page search, help, notifications and the account chip.
    pub fn top_bar(&mut self, ui: &mut egui::Ui, compact: bool) {
        let c = self.chrome_colors();
        ui.horizontal_centered(|ui| {
            ui.add_space(20.0);

            // Search pill. It shrinks before anything else does.
            let avail = ui.available_width();
            let reserved = if compact { 160.0 } else { 262.0 };
            let search_w = (avail - reserved).clamp(120.0, 420.0);
            let pill = Frame::NONE
                .fill(c.pill)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 6));
            let inner = pill.show(ui, |ui| {
                ui.set_width(search_w);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .frame(false)
                            .hint_text(egui::RichText::new("Search pages").size(12.5).color(c.muted))
                            .text_color(c.text)
                            .desired_width(search_w - 26.0),
                    );
                    let (icon, _) =
                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    icons::paint(&ui.painter(), icon, Icon::Search, c.muted, 1.7);
                });
            });
            self.search_anchor = Some(inner.response.rect);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(20.0);

                // Account chip.
                let chip_w = if compact { 38.0 } else { 148.0 };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(chip_w, 32.0), Sense::click());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(9), c.tile);
                }
                let avatar = Pos2::new(rect.right() - 17.0, rect.center().y);
                ui.painter()
                    .circle_filled(avatar, 13.0, c.muted);
                let initial = self
                    .settings
                    .username
                    .chars()
                    .next()
                    .unwrap_or('P')
                    .to_uppercase()
                    .to_string();
                ui.painter().text(
                    avatar,
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::proportional(12.0),
                    c.text,
                );
                if !compact {
                    ui.painter().text(
                        Pos2::new(rect.left() + 14.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        crate::app::truncate_text(&self.settings.username, 14),
                        FontId::proportional(12.5),
                        c.text,
                    );
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    self.navigate(Nav::Profile);
                }
                let _ = resp.on_hover_text("Profile");

                ui.add_space(2.0);
                if self
                    .top_icon(ui, Icon::Bell, "Notifications", self.show_notifications)
                    .clicked()
                {
                    self.show_notifications = !self.show_notifications;
                    self.show_help = false;
                }
                if self
                    .top_icon(ui, Icon::Help, "Keyboard shortcuts", self.show_help)
                    .clicked()
                {
                    self.show_help = !self.show_help;
                    self.show_notifications = false;
                }
                let _ = ui.allocate_exact_size(Vec2::new(2.0, 24.0), Sense::hover());
                ui.add_space(12.0);
            });
        });
        // A hairline keeps the top bar from floating over the page.
        let bar = ui.max_rect();
        ui.painter().rect_filled(
            Rect::from_min_size(
                Pos2::new(bar.left(), bar.bottom() - 1.0),
                Vec2::new(bar.width(), 1.0),
            ),
            CornerRadius::ZERO,
            c.line,
        );
    }

    fn top_icon(&mut self, ui: &mut egui::Ui, icon: Icon, tooltip: &str, active: bool) -> Response {
        let c = self.chrome_colors();
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
        if active || resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(9), c.tile);
        }
        icons::paint(
            &ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(17.0)),
            icon,
            if active { c.green } else { c.text },
            1.7,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.on_hover_text(tooltip)
    }
}
