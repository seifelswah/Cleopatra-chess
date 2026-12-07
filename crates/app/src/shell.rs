//! Window chrome, drawn from the measured reference mockup.
//!
//! The design is specified on a 689 x 461 grid (\"reference px\"). Every number
//! here is in that grid, and [`Geo`] maps it to the window: one uniform scale
//! factor plus an origin, so the layout keeps its exact proportions at any
//! window size instead of reflowing.

use crate::app::{ChessApp, Nav};
use crate::icons::{self, Icon};
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Stroke, Vec2};

pub const REF_W: f32 = 689.0;
pub const REF_H: f32 = 461.0;
pub const SIDEBAR_W: f32 = 130.0;
/// Content gutter: the first content pixel right of the sidebar.
pub const CONTENT_X: f32 = 148.0;

/// Maps reference-pixel coordinates onto the window.
#[derive(Clone, Copy, Debug)]
pub struct Geo {
    pub s: f32,
    pub o: Pos2,
    pub vw: f32,
    pub vh: f32,
}

impl Geo {
    pub fn new(rect: Rect) -> Self {
        let s = (rect.width() / REF_W)
            .min(rect.height() / REF_H)
            .clamp(0.25, 4.0);
        Self {
            s,
            o: rect.min,
            vw: rect.width(),
            vh: rect.height(),
        }
    }

    /// A card that runs to the bottom edge of the window.
    pub fn rb(&self, x: f32, y: f32, w: f32) -> Rect {
        Rect::from_min_max(self.p(x, y), self.p(x + w, REF_H).max(self.o + Vec2::new(0.0, self.vh)))
    }

    /// A card that runs to the right and bottom edges of the window.
    pub fn rbr(&self, x: f32, y: f32) -> Rect {
        Rect::from_min_max(self.p(x, y), self.o + Vec2::new(self.vw, self.vh))
    }

    /// Reference point -> screen point.
    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        self.o + Vec2::new(x * self.s, y * self.s)
    }

    /// Reference rect -> screen rect.
    pub fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.p(x, y), Vec2::new(w * self.s, h * self.s))
    }

    /// Reference length -> screen length.
    pub fn l(&self, v: f32) -> f32 {
        v * self.s
    }

    /// Reference radius -> egui corner radius.
    pub fn rc(&self, v: f32) -> u8 {
        (v * self.s).round().clamp(0.0, 255.0) as u8
    }

    /// Reference font size -> font.
    pub fn font(&self, v: f32) -> FontId {
        FontId::proportional((v * self.s).max(5.0))
    }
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
    pub tan: Color32,
}

impl Chrome {
    pub fn dark() -> Self {
        Self {
            win: Color32::from_rgb(0x26, 0x26, 0x26),
            side: Color32::from_rgb(0x2d, 0x2d, 0x2d),
            tile: Color32::from_rgb(0x36, 0x36, 0x36),
            tile_hover: Color32::from_rgb(0x3d, 0x3d, 0x3d),
            table: Color32::from_rgb(0x2f, 0x2f, 0x2f),
            row_hover: Color32::from_rgb(0x34, 0x34, 0x34),
            stats: Color32::from_rgb(0x2b, 0x2b, 0x2b),
            pill: Color32::from_rgb(0x3b, 0x3b, 0x3b),
            line: Color32::from_rgb(0x3b, 0x3b, 0x3b),
            nav_idle: Color32::from_rgb(0xa3, 0xa3, 0xa3),
            text: Color32::WHITE,
            muted: Color32::from_rgb(0x8e, 0x8e, 0x8e),
            soft: Color32::from_rgb(0xcf, 0xcf, 0xcf),
            green: Color32::from_rgb(0x81, 0xb6, 0x4c),
            red: Color32::from_rgb(0xe5, 0x53, 0x4b),
            gray: Color32::from_rgb(0x8b, 0x87, 0x80),
            tan: Color32::from_rgb(0x9b, 0x84, 0x60),
        }
    }
}

/// The bundled Inter is a single variable weight, so \"bold\" is emulated by
/// drawing the glyphs twice with a sub-pixel offset.
pub fn bold_text(p: &Painter, pos: Pos2, align: Align2, text: &str, font: FontId, color: Color32) {
    let offset = (font.size * 0.035).min(0.7);
    p.text(pos, align, text, font.clone(), color);
    p.text(pos + Vec2::new(offset, 0.0), align, text, font, color);
}

impl ChessApp {
    pub fn chrome_colors(&self) -> Chrome {
        Chrome::dark()
    }

    /// Paint the window surface, sidebar and top bar.
    pub fn chrome(&mut self, ui: &mut egui::Ui, geo: Geo) {
        let c = self.chrome_colors();
        let p = ui.painter().clone();
        p.rect_filled(ui.max_rect(), CornerRadius::ZERO, c.win);
        let side = geo.rc(14.0);
        p.rect_filled(
            geo.rb(0.0, 0.0, SIDEBAR_W),
            CornerRadius {
                nw: 0,
                ne: side,
                sw: 0,
                se: side,
            },
            c.side,
        );
        self.sidebar_paint(ui, geo, c);
        self.top_bar_paint(ui, geo, c);
    }

    fn sidebar_paint(&mut self, ui: &mut egui::Ui, geo: Geo, c: Chrome) {
        let p = ui.painter().clone();
        // Brand mark: a green tile with the cat silhouette knocked out of it.
        // The logo keeps its brand colour in both themes.
        let brand = Color32::from_rgb(0x81, 0xb6, 0x4c);
        let mark = geo.r(19.0, 31.0, 20.0, 20.0);
        p.rect_filled(mark, CornerRadius::same(geo.rc(5.0)), brand);
        icons::cat_face(
            &p,
            mark.shrink(geo.l(2.6)),
            Color32::from_rgb(22, 36, 13),
            brand,
        );
        bold_text(
            &p,
            geo.p(45.0, 36.5),
            Align2::LEFT_CENTER,
            "Cleopatra",
            geo.font(12.0),
            c.text,
        );
        p.text(
            geo.p(45.0, 50.0),
            Align2::LEFT_CENTER,
            "CHESS",
            geo.font(5.5),
            c.green,
        );

        let items: [(Nav, Icon, &str); 6] = [
            (Nav::Home, Icon::Home, "Home"),
            (Nav::Play, Icon::Pawn, "Play"),
            (Nav::Puzzles, Icon::PuzzlePart, "Puzzles"),
            (Nav::Learn, Icon::Cap, "Learn"),
            (Nav::Analysis, Icon::Bars, "Analysis"),
            (Nav::History, Icon::Clock, "History"),
        ];
        let top = 76.25;
        let pitch = 37.5;
        let mut _jump = None;
        for (i, (nav, icon, label)) in items.iter().enumerate() {
            let y = top + pitch * i as f32;
            if self.nav_row(ui, geo, c, i, *icon, label, self.nav == *nav) {
                _jump = Some(*nav);
            }
            let _ = y;
        }

        // \"More\" opens the secondary destinations.
        let more_active = matches!(self.nav, Nav::Bots | Nav::Openings | Nav::Endgames | Nav::Profile);
        let more_y = top + pitch * 6.0;
        if self.nav_row(ui, geo, c, 6, Icon::Dots, "More", more_active) {
            self.more_anchor = Some(geo.r(0.0, more_y, SIDEBAR_W, pitch));
            self.show_more = !self.show_more;
        }
    }

    fn nav_row(
        &mut self,
        ui: &mut egui::Ui,
        geo: Geo,
        c: Chrome,
        index: usize,
        icon: Icon,
        label: &str,
        active: bool,
    ) -> bool {
        let p = ui.painter().clone();
        let top = 76.25;
        let pitch = 37.5;
        let y = top + pitch * index as f32;
        let rect = geo.r(0.0, y, SIDEBAR_W, pitch);
        let resp = ui.interact(rect, ui.id().with(("nav", index)), Sense::click());
        if active {
            p.rect_filled(
                geo.r(19.0, y + 9.75, 3.0, 18.0),
                CornerRadius::same(geo.rc(2.0)),
                c.green,
            );
        }
        let color = if active || resp.hovered() {
            c.text
        } else {
            c.nav_idle
        };
        icons::paint(
            &p,
            geo.r(35.0, y + (pitch - 16.0) * 0.5, 16.0, 16.0),
            icon,
            color,
            geo.l(1.6),
        );
        let pos = geo.p(69.0, y + pitch * 0.5);
        if active {
            bold_text(&p, pos, Align2::LEFT_CENTER, label, geo.font(10.5), color);
        } else {
            p.text(pos, Align2::LEFT_CENTER, label, geo.font(10.5), color);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    fn top_bar_paint(&mut self, ui: &mut egui::Ui, geo: Geo, c: Chrome) {
        let p = ui.painter().clone();
        // Search pill: 257 x 26 at (146, 28), magnifier on the right.
        let pill = geo.r(146.0, 28.0, 257.0, 26.0);
        p.rect_filled(pill, CornerRadius::same(geo.rc(13.0)), c.pill);
        icons::paint(
            &p,
            Rect::from_center_size(geo.p(146.0 + 257.0 - 17.0, 41.0), Vec2::splat(geo.l(11.0))),
            Icon::Search,
            c.text,
            geo.l(2.0),
        );
        let field = geo.r(158.0, 30.0, 208.0, 22.0);
        ui.put(
            field,
            egui::TextEdit::singleline(&mut self.search)
                .frame(false)
                .hint_text(egui::RichText::new("Search").size(geo.l(8.5)).color(c.muted))
                .text_color(c.muted)
                .font(geo.font(8.5))
                .desired_width(f32::INFINITY),
        );
        self.search_anchor = Some(pill);

        // Help ring.
        let help = Rect::from_center_size(geo.p(428.0, 41.0), Vec2::splat(geo.l(20.0)));
        p.circle_stroke(
            help.center(),
            geo.l(9.0),
            Stroke::new(geo.l(2.0).max(1.0), c.green),
        );
        bold_text(
            &p,
            help.center(),
            Align2::CENTER_CENTER,
            "?",
            geo.font(11.0),
            c.green,
        );
        let help_resp = ui.interact(help, ui.id().with("help"), Sense::click());
        if help_resp.clicked() {
            self.show_help = !self.show_help;
            self.show_notifications = false;
            self.show_more = false;
        }
        if help_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // Bell with the unread dot.
        let bell = geo.r(541.0, 29.0, 24.0, 24.0);
        icons::paint(&p, bell, Icon::Bell, c.text, geo.l(1.6));
        p.circle_filled(geo.p(559.5, 33.5), geo.l(3.5), c.red);
        let bell_resp = ui.interact(bell, ui.id().with("bell"), Sense::click());
        if bell_resp.clicked() {
            self.show_notifications = !self.show_notifications;
            self.show_help = false;
            self.show_more = false;
        }
        if bell_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // Account name and avatar.
        let name = crate::app::truncate_text(&self.settings.username, 14);
        p.text(
            geo.p(603.0, 41.0),
            Align2::LEFT_CENTER,
            name,
            geo.font(8.5),
            c.text,
        );
        let avatar = Rect::from_center_size(geo.p(662.0, 40.0), Vec2::splat(geo.l(24.0)));
        p.circle_filled(avatar.center(), geo.l(12.0), Color32::from_rgb(0x4a, 0x4a, 0x4a));
        let head = geo.p(662.0, 36.5);
        p.circle_filled(head, geo.l(4.2), c.muted);
        p.add(egui::Shape::convex_polygon(
            vec![
                geo.p(655.5, 47.0),
                geo.p(658.5, 42.5),
                geo.p(665.5, 42.5),
                geo.p(668.5, 47.0),
            ],
            c.muted,
            Stroke::NONE,
        ));
        let acct = ui.interact(geo.r(600.0, 28.0, 74.0, 24.0), ui.id().with("acct"), Sense::click());
        if acct.clicked() {
            self.navigate(Nav::Profile);
        }
        if acct.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    /// The secondary destinations behind \"More\".
    pub fn more_menu(&mut self, ctx: &egui::Context) {
        if !self.show_more {
            return;
        }
        let Some(anchor) = self.more_anchor else {
            return;
        };
        let c = self.chrome_colors();
        let mut pick = None;
        let mut area_rect = Rect::NOTHING;
        egui::Area::new("more-menu".into())
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(anchor.right() + 6.0, anchor.top()))
            .show(ctx, |ui| {
                let inner = egui::Frame::NONE
                    .fill(c.tile)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(150.0);
                        for (label, nav) in [
                            ("Play Bots", Nav::Bots),
                            ("Opening Trainer", Nav::Openings),
                            ("Endgame Trainer", Nav::Endgames),
                            ("Profile", Nav::Profile),
                        ] {
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(150.0, 28.0),
                                Sense::click(),
                            );
                            let active = self.nav == nav;
                            if resp.hovered() || active {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    c.tile_hover,
                                );
                            }
                            ui.painter().text(
                                rect.left_center() + Vec2::new(9.0, 0.0),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(12.0),
                                if active { c.green } else { c.text },
                            );
                            if resp.clicked() {
                                pick = Some(nav);
                            }
                        }
                    });
                area_rect = inner.response.rect;
            });
        if let Some(nav) = pick {
            self.navigate(nav);
            self.show_more = false;
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.show_more = false;
        } else if ctx.input(|i| i.pointer.any_click()) {
            let inside = ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|pos| area_rect.contains(pos) || anchor.contains(pos));
            if !inside {
                self.show_more = false;
            }
        }
    }
}