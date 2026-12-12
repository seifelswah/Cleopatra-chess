//! Saved game history with replay and PGN export.

use chess_core::GameResult;
use egui::{Align, Layout, RichText, Vec2};

use crate::app::{ChessApp, Nav};
use crate::board::{self, BoardView};
use crate::game::GameSource;
use crate::storage::GameRecord;

pub struct HistoryState {
    pub games: Vec<GameRecord>,
    pub selected: Option<i64>,
    pub replay: Option<crate::game::Game>,
}

impl HistoryState {
    pub fn new() -> Self {
        Self {
            games: Vec::new(),
            selected: None,
            replay: None,
        }
    }

    pub fn select(&mut self, record: &GameRecord) -> Result<(), String> {
        let game = crate::game::Game::from_pgn(&record.pgn, GameSource::Imported)
            .map_err(|e| format!("Could not read the saved PGN: {e}"))?;
        self.replay = Some(game);
        self.selected = Some(record.id);
        Ok(())
    }
}

impl ChessApp {
    pub fn history_page(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_width();
        if avail < 700.0 {
            self.history_list(ui);
            ui.add_space(12.0);
            self.history_detail(ui);
        } else {
            let list_width = (avail * 0.42).clamp(300.0, 430.0);
            let detail_width = (avail - list_width - 12.0).max(340.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(list_width);
                    self.history_list(ui);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(detail_width);
                    self.history_detail(ui);
                });
            });
        }
        self.delete_confirm_ui(ui);
    }

    fn history_list(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("SAVED GAMES")
                        .size(10.0)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Refresh").clicked() {
                        self.refresh_history();
                    }
                    ui.label(
                        RichText::new(format!("{}", self.history.games.len()))
                            .size(11.0)
                            .color(self.palette.text_faint),
                    );
                });
            });
            ui.add_space(4.0);
            if self.history.games.is_empty() {
                ui.add_space(20.0);
                ui.label(
                    RichText::new("No games saved yet.")
                        .size(13.0)
                        .color(self.palette.text_dim),
                );
                ui.label(
                    RichText::new("Finish a game or use Save game on the Play page.")
                        .size(11.5)
                        .color(self.palette.text_faint),
                );
                return;
            }
            egui::ScrollArea::vertical()
                .max_height(540.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let games = self.history.games.clone();
                    for record in games {
                        let selected = self.history.selected == Some(record.id);
                        let frame = egui::Frame::NONE
                            .fill(if selected {
                                self.palette.card_hover
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if selected {
                                    self.palette.gold
                                } else {
                                    self.palette.border
                                },
                            ))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(8));
                        let response = frame
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} — {}",
                                            record.white, record.black
                                        ))
                                        .size(12.5)
                                        .strong()
                                        .color(self.palette.text),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(result_label(record.result))
                                                .size(11.5)
                                                .color(self.palette.gold),
                                        );
                                    });
                                });
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&record.played_at)
                                            .size(10.5)
                                            .color(self.palette.text_faint),
                                    );
                                    ui.label(
                                        RichText::new(&record.source)
                                            .size(10.5)
                                            .color(self.palette.text_faint),
                                    );
                                    if let Some(reason) = record.reason {
                                        ui.label(
                                            RichText::new(reason_label(reason))
                                                .size(10.5)
                                                .color(self.palette.text_faint),
                                        );
                                    }
                                    if let Some(color) = record.user_color {
                                        ui.label(
                                            RichText::new(match color {
                                                chess_core::Color::White => "as White",
                                                chess_core::Color::Black => "as Black",
                                            })
                                            .size(10.5)
                                            .color(self.palette.text_faint),
                                        );
                                    }
                                });
                            })
                            .response;
                        if response.interact(egui::Sense::click()).clicked() {
                            if let Err(err) = self.history.select(&record) {
                                self.notify_error(err);
                            }
                        }
                    }
                });
        });
    }

    fn history_detail(&mut self, ui: &mut egui::Ui) {
        let Some(game) = self.history.replay.clone() else {
            crate::theme::card(self.palette).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Select a saved game to replay it.").color(self.palette.text_dim),
                );
            });
            return;
        };
        let width = ui.available_width().min(560.0);
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} — {}", game.headers.white, game.headers.black))
                        .size(16.0)
                        .strong()
                        .color(self.palette.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(result_label(game.result()))
                            .size(12.0)
                            .color(self.palette.gold),
                    );
                });
            });
            ui.label(
                RichText::new(format!(
                    "{} · {} · {}",
                    game.headers.event,
                    game.headers.date,
                    game.headers.source.label()
                ))
                .size(11.5)
                .color(self.palette.text_faint),
            );
            if let Some(acc) = self.history_accuracy() {
                ui.label(RichText::new(acc).size(11.5).color(self.palette.text_dim));
            }
        });
        ui.add_space(8.0);
        let board_size = width.min(480.0);
        ui.allocate_ui_with_layout(
            Vec2::new(board_size, board_size + 10.0),
            Layout::top_down(Align::Min),
            |ui| {
                let position = game.position().clone();
                board::show(
                    ui,
                    &self.assets,
                    BoardView {
                        position: &position,
                        flipped: false,
                        selected: None,
                        legal: &[],
                        last_move: game.last_move(),
                        piece_set: self.settings.piece_set,
                        palette: self.palette,
                        show_coordinates: self.settings.show_coordinates,
                        highlight_legal: false,
                        show_last_move: true,
                        show_check: true,
                        arrow: None,
                        interactive: false,
                    },
                );
            },
        );
        ui.add_space(6.0);
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if ui.small_button("|<").clicked() {
                    if let Some(game) = self.history.replay.as_mut() {
                        game.first();
                    }
                }
                if ui.small_button("<").clicked() {
                    if let Some(game) = self.history.replay.as_mut() {
                        game.back();
                    }
                }
                if ui.small_button(">").clicked() {
                    if let Some(game) = self.history.replay.as_mut() {
                        game.forward();
                    }
                }
                if ui.small_button(">|").clicked() {
                    if let Some(game) = self.history.replay.as_mut() {
                        game.last();
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Analyze this game").clicked() {
                        self.analysis.game = game.clone();
                        self.analysis.game.headers.source = GameSource::Analysis;
                        self.analysis.reset();
                        self.navigate(Nav::Analysis);
                    }
                    if ui.button("Copy PGN").clicked() {
                        ui.ctx().copy_text(game.pgn());
                        self.notify("PGN copied.");
                    }
                    if ui.button("Copy UCI").clicked() {
                        ui.ctx().copy_text(game.uci_moves().join(" "));
                        self.notify("UCI moves copied.");
                    }
                    if ui.button("Export PGN").clicked() {
                        export_pgn(&game);
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    game.san_moves()
                        .iter()
                        .enumerate()
                        .map(|(i, san)| {
                            if i % 2 == 0 {
                                format!("{}. {san}", i / 2 + 1)
                            } else {
                                san.clone()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                )
                .size(12.0)
                .color(self.palette.text_dim)
                .monospace(),
            );
            ui.add_space(6.0);
            if ui
                .add(
                    egui::Button::new(RichText::new("Delete game").color(self.palette.danger))
                        .fill(egui::Color32::TRANSPARENT),
                )
                .clicked()
            {
                if let Some(id) = self.history.selected {
                    self.confirm_delete = Some(id);
                }
            }
        });
    }

    fn history_accuracy(&self) -> Option<String> {
        let record = self
            .history
            .games
            .iter()
            .find(|g| Some(g.id) == self.history.selected)?;
        match (record.accuracy_white, record.accuracy_black) {
            (Some(w), Some(b)) => Some(format!("Accuracy — White {w:.1}% · Black {b:.1}%")),
            (Some(w), None) => Some(format!("Accuracy — White {w:.1}%")),
            (None, Some(b)) => Some(format!("Accuracy — Black {b:.1}%")),
            (None, None) => None,
        }
    }

    fn delete_confirm_ui(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.confirm_delete else {
            return;
        };
        let mut close = false;
        let mut delete = false;
        egui::Window::new("Delete saved game?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                ui.label(
                    RichText::new(
                        "This removes the game from your local history. It cannot be undone.",
                    )
                    .color(self.palette.text_dim),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Delete").color(self.palette.bg).strong(),
                            )
                            .fill(self.palette.danger),
                        )
                        .clicked()
                    {
                        delete = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if delete {
            match self.storage.delete_game(id) {
                Ok(()) => {
                    self.notify("Game deleted.");
                }
                Err(err) => self.notify_error(format!("Could not delete the game: {err}")),
            }
            self.confirm_delete = None;
            self.history.selected = None;
            self.history.replay = None;
            self.refresh_history();
        } else if close {
            self.confirm_delete = None;
        }
    }
}

fn export_pgn(game: &crate::game::Game) {
    let Some(path) = rfd::FileDialog::new()
        .set_file_name("cleopatra-game.pgn")
        .add_filter("PGN", &["pgn"])
        .save_file()
    else {
        return;
    };
    if let Err(err) = std::fs::write(&path, game.pgn()) {
        eprintln!("could not write {}: {err}", path.display());
    }
}

fn result_label(result: Option<GameResult>) -> &'static str {
    match result {
        Some(GameResult::White) => "1-0",
        Some(GameResult::Black) => "0-1",
        Some(GameResult::Draw) => "½-½",
        None => "*",
    }
}

fn reason_label(reason: chess_core::EndReason) -> &'static str {
    match reason {
        chess_core::EndReason::Checkmate => "checkmate",
        chess_core::EndReason::Stalemate => "stalemate",
        chess_core::EndReason::FiftyMoveRule => "fifty-move",
        chess_core::EndReason::ThreefoldRepetition => "threefold",
        chess_core::EndReason::InsufficientMaterial => "material",
        chess_core::EndReason::Timeout => "timeout",
        chess_core::EndReason::Resignation => "resignation",
        chess_core::EndReason::Agreement => "agreement",
        chess_core::EndReason::Abandoned => "abandoned",
        chess_core::EndReason::Unknown => "unknown",
    }
}
