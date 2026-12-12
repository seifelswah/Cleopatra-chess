//! Play page (local and online) and the bots page.

use chess_core::{Color, GameResult, Move, PieceKind, Square};
use cleopatra_engine::Level;
use egui::{Align, Layout, RichText, Sense, Vec2};

use crate::app::{level_from_label, level_label, ChessApp};
use crate::board::{self, BoardView};
use crate::game::GameSource;
use crate::worker::EvalPoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayTab {
    Local,
    Lichess,
    Online,
}

pub struct PlayState {
    pub game: crate::game::Game,
    pub selected: Option<Square>,
    pub pending_promotion: Option<(Square, Square)>,
    pub flipped: bool,
    pub bot_color: Option<Color>,
    pub bot_level: Level,
    pub bot_thinking: bool,
    pub bot_request: Option<u64>,
    pub last_engine: Option<EvalPoint>,
    pub saved_id: Option<i64>,
    pub saved_ply: usize,
    pub user_color_override: Option<Color>,
    pub accuracy_white: Option<f64>,
    pub accuracy_black: Option<f64>,
    pub tab: PlayTab,
    pub start_color: Color,
}

impl PlayState {
    pub fn new(settings: &crate::storage::Settings) -> Self {
        let mut game =
            crate::game::Game::new_standard(&settings.username, "Opponent", GameSource::Local);
        game.headers.event = "Cleopatra Chess".to_string();
        Self {
            game,
            selected: None,
            pending_promotion: None,
            flipped: false,
            bot_color: None,
            bot_level: level_from_label(&settings.bot_level),
            bot_thinking: false,
            bot_request: None,
            last_engine: None,
            saved_id: None,
            saved_ply: 0,
            user_color_override: None,
            accuracy_white: None,
            accuracy_black: None,
            tab: PlayTab::Local,
            start_color: Color::White,
        }
    }

    pub fn user_color(&self) -> Option<Color> {
        self.user_color_override
            .or_else(|| self.bot_color.map(|c| c.opposite()))
    }

    pub fn can_user_move(&self) -> bool {
        if !self.game.is_at_end() || self.game.outcome().is_some() {
            return false;
        }
        match self.bot_color {
            Some(bot) => self.game.position().side_to_move() != bot,
            None => true,
        }
    }
}

impl ChessApp {
    pub fn play_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (tab, label) in [
                (PlayTab::Local, "Local / Bot board"),
                (PlayTab::Lichess, "Lichess"),
                (PlayTab::Online, "Self-hosted (optional)"),
            ] {
                let selected = self.play.tab == tab;
                if tab_button(ui, self.palette, label, selected).clicked() {
                    self.play.tab = tab;
                }
            }
        });
        ui.add_space(10.0);
        match self.play.tab {
            PlayTab::Local => {
                if self.play.bot_color.is_some() {
                    self.bot_board(ui, false);
                } else {
                    self.local_board(ui);
                }
            }
            PlayTab::Lichess => self.lichess_play_panel(ui),
            PlayTab::Online => self.online_panel(ui),
        }
    }

    pub fn bots_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.label(
                RichText::new(
                    "Play a real game against the built-in Cleopatra Engine, or against \
                     Stockfish when it is configured.",
                )
                .color(self.palette.text_dim),
            );
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            theme_card(self.palette).show(ui, |ui| {
                ui.set_width(760.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Opponent strength")
                                .color(self.palette.text)
                                .strong(),
                        );
                        ui.add_space(4.0);
                        egui::ComboBox::from_id_salt("bot_level")
                            .selected_text(&self.settings.bot_level)
                            .width(170.0)
                            .show_ui(ui, |ui| {
                                for level in ["Beginner", "Intermediate", "Advanced", "Expert"] {
                                    if ui
                                        .selectable_value(
                                            &mut self.settings.bot_level,
                                            level.to_string(),
                                            level,
                                        )
                                        .changed()
                                    {
                                        self.save_settings();
                                    }
                                }
                            });
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(level_blurb(&self.settings.bot_level))
                                .size(11.5)
                                .color(self.palette.text_faint),
                        );
                    });
                    ui.add_space(28.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Play as").color(self.palette.text).strong());
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.play.start_color, Color::White, "White");
                            ui.selectable_value(&mut self.play.start_color, Color::Black, "Black");
                        });
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(if self.play.start_color == Color::White {
                                "You move first. The board is oriented for White."
                            } else {
                                "The engine moves first. The board is oriented for Black."
                            })
                            .size(11.5)
                            .color(self.palette.text_faint),
                        );
                    });
                    ui.add_space(24.0);
                    ui.vertical(|ui| {
                        ui.add_space(16.0);
                        if ui
                            .add_sized(
                                [150.0, 36.0],
                                egui::Button::new(
                                    RichText::new("Start game").color(self.palette.bg).strong(),
                                )
                                .fill(self.palette.gold),
                            )
                            .clicked()
                        {
                            let level = level_from_label(&self.settings.bot_level);
                            self.start_bot_game(level, self.play.start_color);
                        }
                    });
                });
            });
        });
        ui.add_space(12.0);
        if self.play.bot_color.is_some() {
            self.bot_board(ui, true);
        } else {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.label(
                    RichText::new("Start a game above to open the board.")
                        .color(self.palette.text_faint),
                );
            });
        }
    }

    fn local_board(&mut self, ui: &mut egui::Ui) {
        self.game_layout(ui, false);
    }

    fn bot_board(&mut self, ui: &mut egui::Ui, show_controls: bool) {
        self.game_layout(ui, show_controls);
    }

    fn game_layout(&mut self, ui: &mut egui::Ui, bot_controls: bool) {
        let avail = ui.available_width();
        // Keep a whole board on screen: the chrome above it is a fixed height,
        // so the square is bounded by the window height as well as the width.
        let max_board = (ui.ctx().screen_rect().height() - 330.0).clamp(240.0, 720.0);
        if avail < 700.0 {
            // One column: the board keeps its size and the players, moves and
            // controls follow underneath instead of being squeezed beside it.
            let w = avail.min(560.0).min(max_board);
            ui.vertical(|ui| {
                ui.set_width(w);
                self.board_area(ui);
                ui.add_space(8.0);
                self.board_caption(ui);
                ui.add_space(14.0);
                self.game_side_panel(ui, bot_controls);
            });
        } else {
            let board_w = (avail - 260.0 - 16.0).min(max_board).max(240.0);
            let side_w = (avail - board_w - 16.0).max(240.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(board_w);
                    self.board_area(ui);
                    ui.add_space(8.0);
                    self.board_caption(ui);
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_width(side_w);
                    self.game_side_panel(ui, bot_controls);
                });
            });
        }
        self.promotion_dialog(ui);
    }

    fn board_area(&mut self, ui: &mut egui::Ui) {
        let position = self.play.game.position().clone();
        let legal_all = position.legal_moves();
        let view = BoardView {
            position: &position,
            flipped: self.play.flipped,
            selected: self.play.selected,
            legal: &legal_all,
            last_move: self.play.game.last_move(),
            piece_set: self.settings.piece_set,
            palette: self.palette,
            show_coordinates: self.settings.show_coordinates,
            highlight_legal: self.settings.highlight_legal,
            show_last_move: self.settings.show_last_move,
            show_check: true,
            arrow: None,
            interactive: self.play.can_user_move()
                || self.play.game.cursor == self.play.game.moves.len(),
        };
        if let Some(clicked) = board::show(ui, &self.assets, view) {
            self.handle_board_click(clicked, &legal_all);
        }
    }

    fn handle_board_click(&mut self, sq: Square, legal: &[Move]) {
        if !self.play.can_user_move() {
            self.play.selected = None;
            return;
        }
        let position = self.play.game.position();
        let turn = position.side_to_move();
        if let Some(from) = self.play.selected {
            let candidates: Vec<Move> = legal
                .iter()
                .copied()
                .filter(|m| m.from == from && m.to == sq)
                .collect();
            if !candidates.is_empty() {
                if candidates.len() > 1 && candidates.iter().all(|m| m.promotion.is_some()) {
                    self.play.pending_promotion = Some((from, sq));
                    return;
                }
                self.apply_user_move(candidates[0]);
                return;
            }
        }
        if position
            .piece_at(sq)
            .is_some_and(|piece| piece.color == turn)
        {
            self.play.selected = Some(sq);
        } else {
            self.play.selected = None;
        }
    }

    fn apply_user_move(&mut self, mv: Move) {
        if self.play.game.play(mv) {
            self.play.selected = None;
            self.play.pending_promotion = None;
            self.after_play_move();
        } else {
            self.notify_error("That move is not legal in the current position.");
        }
    }

    fn promotion_dialog(&mut self, ui: &mut egui::Ui) {
        let Some((from, to)) = self.play.pending_promotion else {
            return;
        };
        let mut chosen: Option<PieceKind> = None;
        let mut cancelled = false;
        egui::Window::new("Choose a promotion")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                ui.label(RichText::new("Promote the pawn to:").color(self.palette.text_dim));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for kind in [
                        PieceKind::Queen,
                        PieceKind::Rook,
                        PieceKind::Bishop,
                        PieceKind::Knight,
                    ] {
                        if ui
                            .add_sized(
                                [54.0, 34.0],
                                egui::Button::new(
                                    RichText::new(kind.letter().to_string())
                                        .size(18.0)
                                        .color(self.palette.text),
                                )
                                .fill(self.palette.card),
                            )
                            .clicked()
                        {
                            chosen = Some(kind);
                        }
                    }
                });
                if ui.button("Cancel").clicked() {
                    cancelled = true;
                }
            });
        if let Some(kind) = chosen {
            if let Some(mv) = self
                .play
                .game
                .position()
                .find_legal_move(from, to, Some(kind))
            {
                self.apply_user_move(mv);
            }
        } else if cancelled {
            self.play.pending_promotion = None;
            self.play.selected = None;
        }
    }

    fn board_caption(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let status = self.play.game.status();
            let color = if self.play.game.outcome().is_some() {
                self.palette.gold
            } else {
                self.palette.text_dim
            };
            ui.label(RichText::new(status).size(13.0).color(color));
            if self.play.bot_thinking {
                ui.add(egui::Spinner::new().size(12.0));
                ui.label(
                    RichText::new("engine thinking…")
                        .size(12.0)
                        .color(self.palette.text_faint),
                );
            }
        });
    }

    fn game_side_panel(&mut self, ui: &mut egui::Ui, bot_controls: bool) {
        let position = self.play.game.position().clone();
        let material = position.material(Color::White) - position.material(Color::Black);
        theme_card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let black_name = self.play.game.headers.black.clone();
            let white_name = self.play.game.headers.white.clone();
            let black_active = position.side_to_move() == Color::Black;
            let white_active = position.side_to_move() == Color::White;
            player_row(
                ui,
                &black_name,
                Color::Black,
                -material,
                black_active,
                self.palette,
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            player_row(
                ui,
                &white_name,
                Color::White,
                material,
                white_active,
                self.palette,
            );
        });
        ui.add_space(8.0);
        theme_card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("MOVES")
                        .size(10.0)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{} plies", self.play.game.moves.len()))
                            .size(10.5)
                            .color(self.palette.text_faint),
                    );
                });
            });
            ui.add_space(4.0);
            self.move_list(ui, 170.0);
            ui.add_space(4.0);
            self.nav_buttons(ui);
        });
        ui.add_space(8.0);
        if bot_controls {
            theme_card(self.palette).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Engine game")
                        .size(12.5)
                        .strong()
                        .color(self.palette.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "{} vs {}",
                        level_label(self.play.bot_level),
                        if self.use_stockfish() {
                            "Stockfish"
                        } else {
                            "built-in engine"
                        }
                    ))
                    .size(11.5)
                    .color(self.palette.text_faint),
                );
                if let Some(point) = &self.play.last_engine {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Last engine eval: {} · depth {} · {} nodes · {}",
                            point.eval.display_white(),
                            point.depth,
                            crate::worker::format_count(point.nodes),
                            crate::worker::format_ms(point.time_ms)
                        ))
                        .size(11.5)
                        .color(self.palette.text_dim),
                    );
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("New game").clicked() {
                        let level = self.play.bot_level;
                        let color = self.play.user_color().unwrap_or(Color::White);
                        self.start_bot_game(level, color);
                    }
                    if ui.button("Undo").clicked() {
                        self.undo_bot_pair();
                    }
                });
                if self.play.user_color().is_some() {
                    if ui.button("Resign").clicked() {
                        self.resign_play();
                    }
                }
            });
        } else {
            theme_card(self.palette).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Local game")
                        .size(12.5)
                        .strong()
                        .color(self.palette.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("Both sides are controlled on this device.")
                        .size(11.5)
                        .color(self.palette.text_faint),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("New game").clicked() {
                        self.start_local_game();
                    }
                    if ui.button("Undo").clicked() {
                        self.play.game.undo();
                        self.play.selected = None;
                    }
                    if ui.button("Flip board").clicked() {
                        self.play.flipped = !self.play.flipped;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copy PGN").clicked() {
                        ui.ctx().copy_text(self.play.game.pgn());
                        self.notify("PGN copied to the clipboard.");
                    }
                    if ui.button("Save game").clicked() {
                        if self.save_play_game(true) {
                            self.notify("Game saved to history.");
                        }
                    }
                });
            });
        }
    }

    fn move_list(&mut self, ui: &mut egui::Ui, height: f32) {
        let moves = self.play.game.moves.clone();
        let cursor = self.play.game.cursor;
        egui::ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                egui::Grid::new("play_moves")
                    .num_columns(3)
                    .spacing(Vec2::new(6.0, 3.0))
                    .show(ui, |ui| {
                        let mut index = 0;
                        let mut number = 1;
                        while index < moves.len() {
                            ui.label(
                                RichText::new(format!("{number}."))
                                    .size(11.5)
                                    .color(self.palette.text_faint),
                            );
                            for _ in 0..2 {
                                if index >= moves.len() {
                                    break;
                                }
                                let entry = &moves[index];
                                let selected = cursor == index + 1;
                                let text =
                                    RichText::new(&entry.san).size(12.5).color(if selected {
                                        self.palette.gold
                                    } else {
                                        self.palette.text
                                    });
                                if ui
                                    .add(
                                        egui::Button::new(text)
                                            .frame(selected)
                                            .min_size(Vec2::new(62.0, 20.0)),
                                    )
                                    .clicked()
                                {
                                    self.play.game.goto(index + 1);
                                    self.play.selected = None;
                                }
                                index += 1;
                            }
                            ui.end_row();
                            number += 1;
                        }
                        if moves.is_empty() {
                            ui.label(
                                RichText::new("No moves yet.")
                                    .size(11.5)
                                    .color(self.palette.text_faint),
                            );
                        }
                    });
            });
    }

    fn nav_buttons(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Left control buttons: [|<] [<] [>] [>|]
            ui.small_button("|<").on_hover_text("First move");
            ui.small_button("<").on_hover_text("Previous move");
            ui.small_button(">").on_hover_text("Next move");
            ui.small_button(">|").on_hover_text("Last move");
            // Flip button on the right, aligned vertically
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Flip").clicked() {
                    self.play.flipped = !self.play.flipped;
                }
            });
        });
    }

    fn undo_bot_pair(&mut self) {
        if self.play.bot_thinking {
            self.notify("Wait for the engine to finish its move first.");
            return;
        }
        if self.play.game.undo()
            && self.play.bot_color.is_some()
            && self.play.game.position().side_to_move() == self.play.bot_color.unwrap()
        {
            self.play.game.undo();
        }
        self.play.selected = None;
        self.play.saved_id = None;
    }

    fn resign_play(&mut self) {
        let Some(user) = self.play.user_color() else {
            return;
        };
        let winner = match user {
            Color::White => GameResult::Black,
            Color::Black => GameResult::White,
        };
        self.play.game.headers.result_override = Some(winner);
        self.play.bot_thinking = false;
        self.engine.cancel_current();
        self.save_play_game(false);
        self.notify("Game resigned.");
    }
}

fn player_row(
    ui: &mut egui::Ui,
    name: &str,
    color: Color,
    material: i32,
    active: bool,
    palette: crate::theme::Palette,
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(3),
            if color == Color::White {
                palette.board_light
            } else {
                palette.board_dark
            },
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new(name)
                .size(13.5)
                .color(if active {
                    palette.text
                } else {
                    palette.text_dim
                })
                .strong(),
        );
        if active {
            ui.label(RichText::new("•").color(palette.teal));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if material != 0 {
                let text = if material > 0 {
                    format!("+{}", material / 100)
                } else {
                    format!("-{}", (-material) / 100)
                };
                ui.label(RichText::new(text).size(12.0).color(palette.text_dim));
            }
        });
    });
}

pub fn tab_button(
    ui: &mut egui::Ui,
    palette: crate::theme::Palette,
    label: &str,
    selected: bool,
) -> egui::Response {
    let text = RichText::new(label).size(13.5).color(if selected {
        palette.text
    } else {
        palette.text_dim
    });
    let button = egui::Button::new(text)
        .frame(false)
        .min_size(Vec2::new(0.0, 28.0));
    let response = ui.add(button);
    if selected {
        let rect = response.rect;
        ui.painter().line_segment(
            [
                egui::pos2(rect.left(), rect.bottom() + 2.0),
                egui::pos2(rect.right(), rect.bottom() + 2.0),
            ],
            egui::Stroke::new(2.0_f32, palette.gold),
        );
    }
    response
}

pub fn theme_card(palette: crate::theme::Palette) -> egui::Frame {
    crate::theme::card(palette)
}

fn level_blurb(level: &str) -> &'static str {
    match level {
        "Beginner" => {
            "Searches shallowly and occasionally chooses a weaker move. Good for learning."
        }
        "Intermediate" => "A solid club-level opponent that punishes obvious mistakes.",
        "Advanced" => "Deeper search with a small amount of opening and tactical knowledge.",
        "Expert" => "The strongest built-in setting; still limited by a small search budget.",
        _ => "",
    }
}
