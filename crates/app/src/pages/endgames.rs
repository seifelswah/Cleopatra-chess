//! Endgame trainer: play the winning side against the built-in engine's best
//! defence and try to convert before the move limit.

use chess_core::{Color, GameResult, Move, Position, Square};
use cleopatra_engine::Level;
use egui::{RichText, Vec2};

use crate::app::ChessApp;
use crate::board::{self, BoardView};
use crate::game::GameSource;
use crate::worker::Request;

pub struct Drill {
    pub name: &'static str,
    pub fen: &'static str,
    pub user_color: Color,
    pub max_moves: u32,
    pub blurb: &'static str,
}

pub const DRILLS: &[Drill] = &[
    Drill {
        name: "Queen checkmate",
        fen: "8/8/8/4k3/8/8/4Q3/4K3 w - - 0 1",
        user_color: Color::White,
        max_moves: 12,
        blurb: "Use the queen to cut off the king and bring your own king closer.",
    },
    Drill {
        name: "Rook checkmate",
        fen: "8/8/8/4k3/8/8/4R3/4K3 w - - 0 1",
        user_color: Color::White,
        max_moves: 20,
        blurb: "Box the king in with the rook, then walk the king up to help.",
    },
    Drill {
        name: "King and pawn",
        fen: "4k3/8/4K3/4P3/8/8/8/8 w - - 0 1",
        user_color: Color::White,
        max_moves: 24,
        blurb: "Escort the pawn to promotion without stalemating the defender.",
    },
    Drill {
        name: "Two bishops",
        fen: "8/8/8/4k3/8/8/8/2BBK3 w - - 0 1",
        user_color: Color::White,
        max_moves: 34,
        blurb: "Drive the king to a corner with the bishops and the king.",
    },
];

pub struct EndgamesState {
    pub index: usize,
    pub game: crate::game::Game,
    pub pending: Option<u64>,
    pub error: Option<String>,
    pub message: String,
    pub finished: bool,
    pub success: bool,
    pub selected: Option<Square>,
    pub flipped: bool,
    pub user_color: Color,
}

impl EndgamesState {
    pub fn new() -> Self {
        let mut state = Self {
            index: 0,
            game: crate::game::Game::from_position(Position::startpos(), GameSource::Local),
            pending: None,
            error: None,
            message: String::new(),
            finished: false,
            success: false,
            selected: None,
            flipped: false,
            user_color: Color::White,
        };
        state.select(0);
        state
    }

    pub fn select(&mut self, index: usize) {
        self.index = index.min(DRILLS.len() - 1);
        let drill = &DRILLS[self.index];
        self.user_color = drill.user_color;
        self.flipped = drill.user_color == Color::Black;
        let mut game = match crate::game::Game::from_fen(drill.fen, GameSource::Local) {
            Ok(game) => game,
            Err(err) => {
                self.error = Some(format!("Bad drill FEN: {err}"));
                return;
            }
        };
        game.headers.white = if drill.user_color == Color::White {
            "You".to_string()
        } else {
            "Cleopatra Engine".to_string()
        };
        game.headers.black = if drill.user_color == Color::Black {
            "You".to_string()
        } else {
            "Cleopatra Engine".to_string()
        };
        self.game = game;
        self.pending = None;
        self.error = None;
        self.message = format!("Your move. Convert within {} moves.", drill.max_moves);
        self.finished = false;
        self.success = false;
        self.selected = None;
    }

    pub fn drill(&self) -> &Drill {
        &DRILLS[self.index]
    }

    pub fn user_moves(&self) -> u32 {
        self.game
            .moves
            .iter()
            .enumerate()
            .filter(|(index, _)| self.game.positions[*index].side_to_move() == self.user_color)
            .count() as u32
    }

    pub fn can_move(&self) -> bool {
        !self.finished
            && self.game.is_at_end()
            && self.game.position().side_to_move() == self.user_color
            && self.game.outcome().is_none()
    }

    pub fn check_status(&mut self) {
        let max_moves = self.drill().max_moves;
        if let Some(outcome) = self.game.outcome() {
            self.finished = true;
            self.success = match outcome.result {
                GameResult::White => self.user_color == Color::White,
                GameResult::Black => self.user_color == Color::Black,
                GameResult::Draw => false,
            };
            self.message = if self.success {
                "Converted. Well played.".to_string()
            } else {
                crate::game::outcome_text(outcome)
            };
            return;
        }
        if self.user_moves() > max_moves {
            self.finished = true;
            self.success = false;
            self.message = format!(
                "Move limit reached ({max_moves} user moves). Try again with a tighter plan."
            );
        }
    }

    pub fn apply_engine_move(&mut self, uci: Option<&str>) {
        self.pending = None;
        if let Some(uci) = uci {
            if let Err(err) = self.game.play_uci(uci) {
                self.error = Some(format!("Engine returned an illegal move: {err}"));
                return;
            }
        }
        self.check_status();
        if !self.finished {
            self.message = "Your move.".to_string();
        }
    }
}

impl ChessApp {
    pub fn maybe_start_endgame(&mut self) {
        if self.nav != crate::app::Nav::Endgames {
            return;
        }
        let (side, user_color, fen) = {
            let state = &self.endgames;
            if state.finished
                || state.pending.is_some()
                || !state.game.is_at_end()
                || state.game.outcome().is_some()
            {
                return;
            }
            (
                state.game.position().side_to_move(),
                state.user_color,
                state.game.position().to_fen(),
            )
        };
        if side == user_color {
            return;
        }
        let id = self.request_id();
        self.endgames.pending = Some(id);
        self.engine.send(Request::BestMove {
            id,
            fen,
            use_stockfish: false,
            level: Level::Expert,
        });
    }

    pub fn endgames_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(
                "Play the winning side against the engine's best defence. \
                 The engine is the built-in Cleopatra Engine at Expert strength.",
            )
            .size(13.0)
            .color(self.palette.text_dim),
        );
        ui.add_space(12.0);
        let avail = ui.available_width();
        if avail < 900.0 {
            // Two columns: the drill list beside the board, with the drill
            // notes underneath the board rather than squeezed into a third
            // column that would not fit.
            let list_width = 240.0_f32.min(avail * 0.36);
            let board_w = (avail - list_width - 12.0).max(240.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(list_width);
                    self.endgame_list(ui);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(board_w);
                    self.endgame_board(ui);
                    ui.add_space(12.0);
                    self.endgame_info(ui);
                });
            });
        } else {
            let list_width = 260.0;
            let info_width = 280.0;
            let board_width = (avail - list_width - info_width - 24.0).clamp(240.0, 640.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(list_width);
                    self.endgame_list(ui);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(board_width);
                    self.endgame_board(ui);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(info_width);
                    self.endgame_info(ui);
                });
            });
        }
    }

    fn endgame_list(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("DRILLS")
                    .size(10.0)
                    .strong()
                    .color(self.palette.text_faint),
            );
            ui.add_space(4.0);
            for (index, drill) in DRILLS.iter().enumerate() {
                let selected = self.endgames.index == index;
                let text = RichText::new(drill.name).size(12.5).color(if selected {
                    self.palette.gold
                } else {
                    self.palette.text_dim
                });
                if ui
                    .add(
                        egui::Button::new(text)
                            .frame(selected)
                            .min_size(Vec2::new(ui.available_width(), 28.0)),
                    )
                    .clicked()
                {
                    self.endgames.select(index);
                }
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "These are theoretical endgames with a single winning side. \
                     A move limit keeps you honest.",
                )
                .size(11.0)
                .color(self.palette.text_faint),
            );
        });
    }

    fn endgame_board(&mut self, ui: &mut egui::Ui) {
        let position = self.endgames.game.position().clone();
        let legal_all = position.legal_moves();
        let can_move = self.endgames.can_move();
        let view = BoardView {
            position: &position,
            flipped: self.endgames.flipped,
            selected: self.endgames.selected,
            legal: &legal_all,
            last_move: self.endgames.game.last_move(),
            piece_set: self.settings.piece_set,
            palette: self.palette,
            show_coordinates: self.settings.show_coordinates,
            highlight_legal: self.settings.highlight_legal,
            show_last_move: self.settings.show_last_move,
            show_check: true,
            arrow: None,
            interactive: can_move,
        };
        if let Some(clicked) = board::show(ui, &self.assets, view) {
            self.endgame_click(clicked, &legal_all);
        }
        ui.add_space(6.0);
        let message = self.endgames.message.clone();
        let color = if self.endgames.finished {
            if self.endgames.success {
                self.palette.success
            } else {
                self.palette.danger
            }
        } else {
            self.palette.text_dim
        };
        ui.label(RichText::new(message).size(13.0).color(color));
    }

    fn endgame_click(&mut self, clicked: Square, legal_all: &[Move]) {
        if !self.endgames.can_move() {
            return;
        }
        let position = self.endgames.game.position().clone();
        let mut apply: Option<Move> = None;
        if let Some(from) = self.endgames.selected {
            let candidates: Vec<Move> = legal_all
                .iter()
                .copied()
                .filter(|m| m.from == from && m.to == clicked)
                .collect();
            if !candidates.is_empty() {
                apply = Some(
                    candidates
                        .iter()
                        .find(|m| m.promotion == Some(chess_core::PieceKind::Queen))
                        .copied()
                        .unwrap_or(candidates[0]),
                );
            }
        }
        if let Some(mv) = apply {
            if self.endgames.game.play(mv) {
                self.endgames.selected = None;
                self.play_sound(crate::sound::Sound::Move);
                self.endgames.check_status();
                if !self.endgames.finished {
                    self.endgames.message = "Engine is defending…".to_string();
                }
                return;
            }
        }
        if position
            .piece_at(clicked)
            .is_some_and(|p| p.color == position.side_to_move())
        {
            self.endgames.selected = Some(clicked);
        } else {
            self.endgames.selected = None;
        }
    }

    fn endgame_info(&mut self, ui: &mut egui::Ui) {
        let drill = self.endgames.drill();
        let name = drill.name;
        let blurb = drill.blurb;
        let max = drill.max_moves;
        let used = self.endgames.user_moves();
        let finished = self.endgames.finished;
        let success = self.endgames.success;
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(name)
                    .size(15.0)
                    .strong()
                    .color(self.palette.text),
            );
            ui.add_space(2.0);
            ui.label(RichText::new(blurb).size(12.0).color(self.palette.text_dim));
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Move limit: {max}"))
                    .size(11.5)
                    .color(self.palette.text_faint),
            );
            ui.label(
                RichText::new(format!("Your moves: {used}"))
                    .size(11.5)
                    .color(self.palette.text_faint),
            );
            if finished {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(if success { "Success" } else { "Not converted" })
                        .size(13.0)
                        .strong()
                        .color(if success {
                            self.palette.success
                        } else {
                            self.palette.danger
                        }),
                );
            }
            ui.add_space(10.0);
            if ui.button("Restart drill").clicked() {
                let index = self.endgames.index;
                self.endgames.select(index);
            }
            if let Some(err) = &self.endgames.error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).size(11.5).color(self.palette.danger));
            }
        });
    }
}
