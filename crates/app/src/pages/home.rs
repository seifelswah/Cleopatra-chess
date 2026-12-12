//! Home dashboard: quick actions, recent games and a compact stats card.
//!
//! The layout is built from egui layouts rather than fixed coordinates, so it
//! reflows: four tiles across a wide window, two by two when it narrows, and the
//! stats card drops below the games list instead of squeezing it.

use chess_core::GameResult;
use chrono::NaiveDateTime;
use egui::{Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Painter, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::{ChessApp, Nav};
use crate::shell::Chrome;
use crate::storage::GameRecord;

const CARD_RADIUS: u8 = 12;
/// Below this content width the stats card moves under the games list.
const STACK_BELOW: f32 = 900.0;

#[derive(Clone, Copy)]
enum TileArt {
    Pawn,
    Board,
    Book,
    Laptop,
}

impl ChessApp {
    pub fn home_page(&mut self, ui: &mut egui::Ui) {
        self.quick_actions(ui);
        ui.add_space(20.0);

        if ui.available_width() < STACK_BELOW {
            self.recent_games(ui);
            ui.add_space(16.0);
            self.stats_cards(ui);
        } else {
            let rail_w = 300.0;
            let main_w = (ui.available_width() - rail_w - 16.0).max(320.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(main_w);
                    self.recent_games(ui);
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_width(rail_w);
                    self.stats_cards(ui);
                });
            });
        }
    }

    fn quick_actions(&mut self, ui: &mut egui::Ui) {
        let c = self.chrome_colors();
        let gap = 12.0;
        let avail = ui.available_width();
        let per_row = if avail >= 720.0 {
            4
        } else if avail >= 420.0 {
            2
        } else {
            1
        };
        let tile_w = ((avail - gap * (per_row - 1) as f32) / per_row as f32).max(150.0);
        let tiles: [(&str, &str, TileArt, Nav); 4] = [
            ("New game", "Local board", TileArt::Pawn, Nav::Play),
            ("Puzzles", "Tactics trainer", TileArt::Board, Nav::Puzzles),
            ("Lessons", "Learn chess", TileArt::Book, Nav::Learn),
            ("Play bots", "vs. the engine", TileArt::Laptop, Nav::Bots),
        ];
        let mut jump = None;
        let mut start_game = false;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            ui.horizontal_wrapped(|ui| {
                for (label, subtitle, art, nav) in tiles {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(tile_w, 78.0), Sense::click());
                    let bg = if resp.hovered() { c.tile_hover } else { c.tile };
                    ui.painter().rect_filled(rect, CornerRadius::same(CARD_RADIUS), bg);
                    if resp.hovered() {
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(CARD_RADIUS),
                            Stroke::new(1.0_f32, c.green.gamma_multiply(0.55)),
                            egui::StrokeKind::Inside,
                        );
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let art_rect = Rect::from_min_size(
                        rect.min + Vec2::new(16.0, 22.0),
                        Vec2::splat(34.0),
                    );
                    ui.painter()
                        .rect_filled(art_rect, CornerRadius::same(9), c.green.gamma_multiply(0.16));
                    draw_tile_art(&ui.painter(), art_rect.shrink(8.0), art, c);
                    let text_x = rect.left() + 62.0;
                    ui.painter().text(
                        Pos2::new(text_x, rect.center().y - 9.0),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(14.0),
                        c.text,
                    );
                    ui.painter().text(
                        Pos2::new(text_x, rect.center().y + 10.0),
                        Align2::LEFT_CENTER,
                        crate::app::truncate_text(subtitle, 20),
                        FontId::proportional(11.5),
                        c.muted,
                    );
                    if resp.clicked() {
                        if matches!(nav, Nav::Play) {
                            start_game = true;
                        }
                        jump = Some(nav);
                    }
                }
            });
        });
        if start_game {
            self.start_local_game();
        }
        if let Some(nav) = jump {
            self.navigate(nav);
        }
    }

    fn recent_games(&mut self, ui: &mut egui::Ui) {
        let c = self.chrome_colors();
        let games = self.history.games.clone();
        let mut view_all = false;
        let mut open: Option<GameRecord> = None;
        let mut start_game = false;

        egui::Frame::NONE
            .fill(c.table)
            .corner_radius(CornerRadius::same(CARD_RADIUS))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.label(
                        RichText::new("Completed games")
                            .size(15.0)
                            .strong()
                            .color(c.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(14.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("View all").size(12.0).color(c.muted),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            view_all = true;
                        }
                    });
                });
                ui.add_space(12.0);

                if games.is_empty() {
                    ui.add_space(14.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No completed games yet")
                                .size(14.0)
                                .color(c.text),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Finish a game and it will appear here with its accuracy.",
                            )
                            .size(11.5)
                            .color(c.muted),
                        );
                        ui.add_space(12.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Start a game").size(13.0).strong().color(c.text),
                                )
                                .fill(c.green)
                                .min_size(Vec2::new(140.0, 34.0)),
                            )
                            .clicked()
                        {
                            start_game = true;
                        }
                        ui.add_space(6.0);
                    });
                    ui.add_space(10.0);
                    return;
                }

                // Column headings, then one row per game.
                let (head, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 22.0),
                    Sense::hover(),
                );
                let cols = Columns::new(head);
                let heading = |x: f32, align: Align2, text: &str| {
                    ui.painter().text(
                        Pos2::new(x, head.center().y),
                        align,
                        text,
                        FontId::proportional(10.0),
                        c.muted,
                    );
                };
                heading(cols.players, Align2::LEFT_CENTER, "PLAYERS");
                heading(cols.result, Align2::CENTER_CENTER, "RESULT");
                if cols.detail {
                    heading(cols.accuracy, Align2::CENTER_CENTER, "ACCURACY");
                    heading(cols.moves, Align2::CENTER_CENTER, "MOVES");
                }
                heading(cols.date, Align2::RIGHT_CENTER, "DATE");

                for (i, record) in games.iter().take(6).enumerate() {
                    let (row, resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 48.0),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        ui.painter().rect_filled(row, CornerRadius::ZERO, c.row_hover);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let line = Rect::from_min_size(
                        Pos2::new(row.left() + 18.0, row.bottom()),
                        Vec2::new(row.width() - 36.0, 1.0),
                    );
                    ui.painter().rect_filled(line, CornerRadius::ZERO, c.line);

                    let user_is_white = matches!(record.user_color, Some(chess_core::Color::White));
                    let white_bold = user_is_white || record.user_color.is_none();
                    let name_font = FontId::proportional(12.5);
                    let white = format_name(&record.white, record.white_elo);
                    let black = format_name(&record.black, record.black_elo);
                    let top = row.center().y - 9.0;
                    let bottom = row.center().y + 9.0;
                    if white_bold {
                        crate::shell::bold_text(
                            &ui.painter(),
                            Pos2::new(cols.players, top),
                            Align2::LEFT_CENTER,
                            &white,
                            name_font.clone(),
                            c.text,
                        );
                        ui.painter().text(
                            Pos2::new(cols.players, bottom),
                            Align2::LEFT_CENTER,
                            &black,
                            name_font,
                            c.soft.gamma_multiply(0.8),
                        );
                    } else {
                        ui.painter().text(
                            Pos2::new(cols.players, top),
                            Align2::LEFT_CENTER,
                            &white,
                            name_font.clone(),
                            c.soft.gamma_multiply(0.8),
                        );
                        crate::shell::bold_text(
                            &ui.painter(),
                            Pos2::new(cols.players, bottom),
                            Align2::LEFT_CENTER,
                            &black,
                            name_font,
                            c.text,
                        );
                    }

                    let (badge, glyph, glyph_color) = result_badge(record, c);
                    let center = Pos2::new(cols.result, row.center().y);
                    ui.painter().circle_filled(center, 11.0, badge);
                    crate::shell::bold_text(
                        &ui.painter(),
                        center,
                        Align2::CENTER_CENTER,
                        glyph,
                        FontId::proportional(12.0),
                        glyph_color,
                    );

                    if cols.detail {
                        ui.painter().text(
                            Pos2::new(cols.accuracy, top),
                            Align2::CENTER_CENTER,
                            accuracy(record.accuracy_white),
                            FontId::proportional(11.5),
                            c.text,
                        );
                        ui.painter().text(
                            Pos2::new(cols.accuracy, bottom),
                            Align2::CENTER_CENTER,
                            accuracy(record.accuracy_black),
                            FontId::proportional(11.5),
                            c.muted,
                        );
                        let moves = record
                            .plies
                            .map(|plies| (plies as f64 / 2.0).ceil() as u32)
                            .map(|m| m.to_string())
                            .unwrap_or_else(|| "—".to_string());
                        ui.painter().text(
                            Pos2::new(cols.moves, row.center().y),
                            Align2::CENTER_CENTER,
                            moves,
                            FontId::proportional(12.5),
                            c.soft,
                        );
                    }
                    ui.painter().text(
                        Pos2::new(cols.date, row.center().y),
                        Align2::RIGHT_CENTER,
                        short_date(&record.played_at),
                        FontId::proportional(11.0),
                        c.muted,
                    );

                    if resp.clicked() {
                        open = Some(record.clone());
                    }
                    let _ = i;
                }
                ui.add_space(6.0);
            });

        if start_game {
            self.start_local_game();
            self.navigate(Nav::Play);
        } else if view_all {
            self.navigate(Nav::History);
        } else if let Some(record) = open {
            let _ = self.analysis.load_text(&record.pgn);
            self.analysis.tab = crate::pages::analysis::AnalysisTab::Report;
            self.navigate(Nav::Analysis);
        }
    }

    fn stats_cards(&mut self, ui: &mut egui::Ui) {
        let c = self.chrome_colors();
        let stats = self.storage.stats();
        let mut open_profile = false;
        egui::Frame::NONE
            .fill(c.stats)
            .corner_radius(CornerRadius::same(CARD_RADIUS))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 36.0);
                ui.label(RichText::new("Your stats").size(15.0).strong().color(c.text));
                ui.add_space(14.0);
                let decided = stats.wins + stats.losses;
                let rate = if decided > 0 {
                    format!("{:.0}%", stats.wins as f64 / decided as f64 * 100.0)
                } else {
                    "—".to_string()
                };
                kv(ui, c, "Games played", &stats.games.to_string());
                kv(ui, c, "Win rate", &rate);
                kv(
                    ui,
                    c,
                    "W / L / D",
                    &format!("{} / {} / {}", stats.wins, stats.losses, stats.draws),
                );
                kv(ui, c, "Puzzles solved", &stats.puzzles_solved.to_string());
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("View profile").size(12.5).color(c.text),
                        )
                        .fill(c.tile_hover)
                        .min_size(Vec2::new(0.0, 32.0)),
                    )
                    .clicked()
                {
                    open_profile = true;
                }
            });

        ui.add_space(16.0);

        let mut connect = false;
        egui::Frame::NONE
            .fill(c.stats)
            .corner_radius(CornerRadius::same(CARD_RADIUS))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 36.0);
                ui.label(
                    RichText::new("Chess.com")
                        .size(13.0)
                        .strong()
                        .color(c.text),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Connect a public account to import games and ratings. Read-only.",
                    )
                    .size(11.5)
                    .color(c.muted),
                );
                ui.add_space(12.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new("Connect account").size(12.5).color(c.text))
                            .fill(c.tile_hover)
                            .min_size(Vec2::new(0.0, 32.0)),
                    )
                    .clicked()
                {
                    connect = true;
                }
            });

        if open_profile || connect {
            self.navigate(Nav::Profile);
        }
    }
}

/// Column anchors for the games table, derived from the row width.
struct Columns {
    players: f32,
    result: f32,
    accuracy: f32,
    moves: f32,
    date: f32,
    /// Accuracy and moves are dropped on narrow rows.
    detail: bool,
}

impl Columns {
    fn new(row: Rect) -> Self {
        let detail = row.width() >= 540.0;
        if detail {
            Self {
                players: row.left() + 18.0,
                result: row.right() - 196.0,
                accuracy: row.right() - 130.0,
                moves: row.right() - 76.0,
                date: row.right() - 18.0,
                detail,
            }
        } else {
            Self {
                players: row.left() + 18.0,
                result: row.right() - 118.0,
                accuracy: row.right() - 118.0,
                moves: row.right() - 118.0,
                date: row.right() - 18.0,
                detail,
            }
        }
    }
}

fn kv(ui: &mut egui::Ui, c: Chrome, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.5).color(c.soft));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(12.5).strong().color(c.text));
        });
    });
    ui.add_space(9.0);
}

fn draw_tile_art(p: &Painter, rect: Rect, art: TileArt, c: Chrome) {
    let q = |x: f32, y: f32| rect.min + Vec2::new(x * rect.width(), y * rect.height());
    let boxed = |x: f32, y: f32, w: f32, h: f32| {
        Rect::from_min_size(q(x, y), Vec2::new(w * rect.width(), h * rect.height()))
    };
    // The tile glyphs use the theme colours so they follow the theme.
    let white = c.text;
    let mid = c.muted;
    let base = c.soft;
    let round = |p: &Painter, r: Rect, px: f32| {
        let rad = (px / rect.width() * r.width()).max(0.5) as u8;
        p.rect_filled(r, CornerRadius::same(rad), white);
    };
    match art {
        TileArt::Pawn => {
            p.circle_filled(q(0.5, 0.235), rect.width() * 0.13, white);
            p.add(egui::Shape::convex_polygon(
                vec![q(0.38, 0.765), q(0.44, 0.40), q(0.56, 0.40), q(0.62, 0.765)],
                white,
                Stroke::NONE,
            ));
            round(p, boxed(0.32, 0.40, 0.36, 0.13), 4.0);
            round(p, boxed(0.25, 0.75, 0.50, 0.15), 6.0);
        }
        TileArt::Board => {
            p.rect_filled(boxed(0.09, 0.09, 0.38, 0.38), CornerRadius::same(3), white);
            p.rect_filled(boxed(0.53, 0.09, 0.38, 0.38), CornerRadius::same(3), mid);
            p.rect_filled(boxed(0.09, 0.53, 0.38, 0.38), CornerRadius::same(3), mid);
            p.rect_filled(
                boxed(0.53, 0.53, 0.38, 0.38),
                CornerRadius::same(3),
                c.green,
            );
            p.circle_filled(q(0.47, 0.28), rect.width() * 0.09, c.tile);
        }
        TileArt::Book => {
            p.rect_filled(
                boxed(0.21, 0.09, 0.62, 0.82),
                CornerRadius::same(3),
                c.green,
            );
            p.rect_filled(
                boxed(0.13, 0.09, 0.15, 0.82),
                CornerRadius::same(3),
                c.red,
            );
            p.rect_filled(
                boxed(0.35, 0.26, 0.35, 0.26),
                CornerRadius::same(2),
                c.text,
            );
        }
        TileArt::Laptop => {
            p.rect_filled(boxed(0.18, 0.18, 0.64, 0.47), CornerRadius::same(3), white);
            p.rect_filled(
                boxed(0.25, 0.25, 0.50, 0.32),
                CornerRadius::same(2),
                c.green,
            );
            p.add(egui::Shape::convex_polygon(
                vec![q(0.06, 0.74), q(0.94, 0.74), q(0.87, 0.88), q(0.13, 0.88)],
                base,
                Stroke::NONE,
            ));
        }
    }
}

fn result_badge(record: &GameRecord, c: Chrome) -> (Color32, &'static str, Color32) {
    let Some(result) = record.result else {
        return (c.gray, "–", Color32::WHITE);
    };
    let Some(user) = record.user_color else {
        return (c.gray, "–", Color32::WHITE);
    };
    match result {
        GameResult::Draw => (c.gray, "=", Color32::WHITE),
        GameResult::White | GameResult::Black => {
            if result.winner() == Some(user) {
                (c.green, "+", c.text)
            } else {
                (c.red, "−", Color32::WHITE)
            }
        }
    }
}

fn format_name(name: &str, elo: Option<u32>) -> String {
    let short = if name.chars().count() > 20 {
        let mut out: String = name.chars().take(19).collect();
        out.push('…');
        out
    } else {
        name.to_string()
    };
    match elo {
        Some(elo) => format!("{short} ({elo})"),
        None => short,
    }
}

fn accuracy(value: Option<f64>) -> String {
    value
        .map(|v| format!("{v:.1}"))
        .unwrap_or_else(|| "—".to_string())
}

fn short_date(stamp: &str) -> String {
    NaiveDateTime::parse_from_str(stamp, "%Y-%m-%d %H:%M")
        .map(|dt| dt.format("%-d %b %Y").to_string())
        .unwrap_or_else(|_| stamp.to_string())
}
