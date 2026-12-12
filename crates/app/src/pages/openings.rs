//! Opening trainer built on the bundled CC0 ECO dataset.

use chess_core::{Color, Move, Position};
use egui::{Align, Layout, RichText, Vec2};

use crate::app::ChessApp;
use crate::board::{self, BoardView};
use crate::game::GameSource;

pub struct OpeningPractice {
    pub game: crate::game::Game,
    pub expected: Vec<Move>,
    pub step: usize,
    pub user_color: Color,
    pub message: String,
    pub solved: bool,
    pub selected: Option<chess_core::Square>,
}

pub struct OpeningsState {
    pub search: String,
    pub selected: Option<usize>,
    pub practice: Option<OpeningPractice>,
    pub list_limit: usize,
}

impl OpeningsState {
    pub fn new() -> Self {
        // The ECO dataset is indexed on a worker thread (see `ChessApp::new`),
        // so constructing this state must not touch the book.
        Self {
            search: String::new(),
            selected: None,
            practice: None,
            list_limit: 300,
        }
    }

    pub fn filtered(&self) -> Vec<usize> {
        let query = self.search.trim().to_lowercase();
        chess_core::openings::book()
            .lines()
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                query.is_empty()
                    || line.name.to_lowercase().contains(&query)
                    || line.eco.to_lowercase().contains(&query)
                    || line.pgn.to_lowercase().contains(&query)
            })
            .map(|(index, _)| index)
            .take(self.list_limit)
            .collect()
    }

    pub fn start_practice(&mut self, index: usize, user_color: Color) {
        let lines = chess_core::openings::book().lines();
        let Some(line) = lines.get(index) else {
            return;
        };
        let mut pos = Position::startpos();
        let mut expected = Vec::new();
        for uci in &line.uci {
            match pos.parse_uci(uci) {
                Ok(mv) => {
                    expected.push(mv);
                    pos.make_move(mv);
                }
                Err(_) => break,
            }
        }
        if expected.is_empty() {
            return;
        }
        let game = crate::game::Game::from_position(Position::startpos(), GameSource::Local);
        let mut practice = OpeningPractice {
            game,
            expected,
            step: 0,
            user_color,
            message: format!("Play the line as {}.", color_name(user_color)),
            solved: false,
            selected: None,
        };
        // If the user is Black, the first move belongs to White.
        practice.auto_play_opponent();
        practice.message = if practice.solved {
            "Line complete.".to_string()
        } else {
            format!("Play the {} move of this line.", color_name(user_color))
        };
        self.practice = Some(practice);
    }
}

impl OpeningPractice {
    fn side_to_move(&self) -> Color {
        self.game.position().side_to_move()
    }

    fn auto_play_opponent(&mut self) {
        while !self.solved
            && self.step < self.expected.len()
            && self.side_to_move() != self.user_color
        {
            let mv = self.expected[self.step];
            if !self.game.play(mv) {
                self.message = "The recorded line could not be replayed.".to_string();
                return;
            }
            self.step += 1;
        }
        if self.step >= self.expected.len() {
            self.solved = true;
            self.message = "Line complete. Well played.".to_string();
        }
    }

    pub fn try_move(&mut self, mv: Move) -> bool {
        if self.solved || self.step >= self.expected.len() {
            return false;
        }
        if mv != self.expected[self.step] {
            self.message = "That is not the next move of this line.".to_string();
            return false;
        }
        if !self.game.play(mv) {
            self.message = "That move is not legal.".to_string();
            return false;
        }
        self.step += 1;
        self.auto_play_opponent();
        if !self.solved {
            self.message = "Correct. Keep going.".to_string();
        }
        true
    }

    pub fn remaining_san(&self) -> String {
        let mut pos = self.game.position().clone();
        let mut parts = Vec::new();
        for mv in self.expected.iter().skip(self.step) {
            if !pos.is_legal(*mv) {
                break;
            }
            parts.push(pos.san(*mv));
            pos.make_move(*mv);
        }
        parts.join(" ")
    }
}

fn color_name(color: Color) -> &'static str {
    match color {
        Color::White => "White",
        Color::Black => "Black",
    }
}

/// Render the SAN of one line for display. Done on demand so indexing the
/// whole dataset does not have to render SAN for all of it at startup.
fn san_line(uci: &[String]) -> String {
    let mut pos = Position::startpos();
    let mut parts = Vec::with_capacity(uci.len());
    for token in uci {
        let Ok(mv) = pos.parse_uci(token) else {
            break;
        };
        parts.push(pos.san(mv));
        pos.make_move(mv);
    }
    parts.join(" ")
}

impl ChessApp {
    pub fn openings_page(&mut self, ui: &mut egui::Ui) {
        if self.openings.practice.is_some() {
            self.opening_practice_ui(ui);
            return;
        }
        if chess_core::openings::book_if_ready().is_none() {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(15.0));
                ui.label(
                    RichText::new("Indexing the opening book…")
                        .size(13.0)
                        .color(self.palette.text),
                );
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "3,800 named lines are prepared in the background so the app can open instantly. This finishes in a moment.",
                )
                .size(11.5)
                .color(self.palette.text_faint),
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
            return;
        }
        if self.openings.selected.is_none() {
            self.openings.selected = Some(0);
        }
        ui.label(
            RichText::new(
                "Browse 3,800+ named opening lines from the CC0 Lichess ECO dataset, \
                 then practise one move by move.",
            )
            .size(13.0)
            .color(self.palette.text_dim),
        );
        ui.add_space(12.0);
        let avail = ui.available_width();
        if avail < 700.0 {
            self.opening_list(ui);
            ui.add_space(12.0);
            self.opening_detail(ui);
        } else {
            let list_width = 320.0;
            let detail_width = (avail - list_width - 12.0).max(320.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(list_width);
                    self.opening_list(ui);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(detail_width);
                    self.opening_detail(ui);
                });
            });
        }
    }

    fn opening_list(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("OPENING LINES")
                    .size(10.0)
                    .strong()
                    .color(self.palette.text_faint),
            );
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.openings.search)
                    .hint_text("Search name, ECO code or moves…")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);
            let filtered = self.openings.filtered();
            ui.label(
                RichText::new(format!("{} matching lines", filtered.len()))
                    .size(11.0)
                    .color(self.palette.text_faint),
            );
            ui.add_space(2.0);
            egui::ScrollArea::vertical()
                .max_height(520.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for index in filtered {
                        let line = &chess_core::openings::book().lines()[index];
                        let selected = self.openings.selected == Some(index);
                        let text = RichText::new(format!("{}  {}", line.eco, line.name))
                            .size(12.0)
                            .color(if selected {
                                self.palette.gold
                            } else {
                                self.palette.text_dim
                            });
                        if ui
                            .add(
                                egui::Button::new(text)
                                    .frame(selected)
                                    .wrap()
                                    .min_size(Vec2::new(ui.available_width(), 22.0)),
                            )
                            .clicked()
                        {
                            self.openings.selected = Some(index);
                        }
                    }
                });
        });
    }

    fn opening_detail(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.openings.selected else {
            ui.label(RichText::new("Pick a line to see it.").color(self.palette.text_faint));
            return;
        };
        let line = chess_core::openings::book().lines()[index].clone();
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}  {}", line.eco, line.name))
                        .size(18.0)
                        .strong()
                        .color(self.palette.text),
                );
            });
            ui.add_space(2.0);
            ui.label(
                RichText::new(format!("{} moves", line.uci.len()))
                    .size(11.5)
                    .color(self.palette.text_faint),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(&line.pgn)
                    .size(13.5)
                    .color(self.palette.text)
                    .monospace(),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new("SAN")
                    .size(10.0)
                    .strong()
                    .color(self.palette.text_faint),
            );
            ui.label(
                RichText::new(san_line(&line.uci))
                    .size(12.5)
                    .color(self.palette.text_dim)
                    .monospace(),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Practise as White")
                                .color(self.palette.bg)
                                .strong(),
                        )
                        .fill(self.palette.gold),
                    )
                    .clicked()
                {
                    self.openings.start_practice(index, Color::White);
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Practise as Black")
                                .color(self.palette.bg)
                                .strong(),
                        )
                        .fill(self.palette.gold),
                    )
                    .clicked()
                {
                    self.openings.start_practice(index, Color::Black);
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Practising checks your moves against the recorded line. \
                     Transpositions are not accepted during practice.",
                )
                .size(11.5)
                .color(self.palette.text_faint),
            );
        });
        ui.add_space(8.0);
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("How to read this")
                    .size(12.5)
                    .strong()
                    .color(self.palette.text),
            );
            ui.label(
                RichText::new(
                    "ECO is the Encyclopaedia of Chess Openings classification. \
                     The line shown is the exact move sequence named by the dataset; \
                     many openings have dozens of related named lines.",
                )
                .size(11.5)
                .color(self.palette.text_dim),
            );
        });
    }

    fn opening_practice_ui(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.openings.selected else {
            return;
        };
        let line = chess_core::openings::book().lines()[index].clone();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{}  {}", line.eco, line.name))
                    .size(18.0)
                    .strong()
                    .color(self.palette.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Back to openings").clicked() {
                    self.openings.practice = None;
                }
            });
        });
        ui.add_space(10.0);
        let avail = ui.available_width();
        if avail < 760.0 {
            let w = avail.min(560.0);
            ui.vertical(|ui| {
                ui.set_width(w);
                self.opening_practice_board(ui);
            });
            ui.add_space(12.0);
            self.opening_practice_side(ui);
        } else {
            let side_w = 340.0;
            let board_width = (avail - side_w - 14.0).clamp(260.0, 700.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(board_width);
                    self.opening_practice_board(ui);
                });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.set_width(side_w);
                    self.opening_practice_side(ui);
                });
            });
        }
    }

    fn opening_practice_board(&mut self, ui: &mut egui::Ui) {
        let Some(practice) = self.openings.practice.as_ref() else {
            return;
        };
        let position = practice.game.position().clone();
        let legal_all = position.legal_moves();
        let interactive = !practice.solved && position.side_to_move() == practice.user_color;
        let view = BoardView {
            position: &position,
            flipped: practice.user_color == Color::Black,
            selected: practice.selected,
            legal: &legal_all,
            last_move: practice.game.last_move(),
            piece_set: self.settings.piece_set,
            palette: self.palette,
            show_coordinates: self.settings.show_coordinates,
            highlight_legal: self.settings.highlight_legal,
            show_last_move: self.settings.show_last_move,
            show_check: true,
            arrow: None,
            interactive,
        };
        if let Some(clicked) = board::show(ui, &self.assets, view) {
            self.opening_practice_click(clicked, &legal_all);
        }
    }

    fn opening_practice_click(&mut self, clicked: chess_core::Square, legal_all: &[Move]) {
        let Some(practice) = self.openings.practice.as_mut() else {
            return;
        };
        let position = practice.game.position().clone();
        let mut applied = false;
        if let Some(from) = practice.selected {
            let candidates: Vec<Move> = legal_all
                .iter()
                .copied()
                .filter(|m| m.from == from && m.to == clicked)
                .collect();
            if !candidates.is_empty() {
                let mv = candidates
                    .iter()
                    .find(|m| m.promotion == Some(chess_core::PieceKind::Queen))
                    .copied()
                    .unwrap_or(candidates[0]);
                applied = practice.try_move(mv);
                if applied {
                    practice.selected = None;
                }
            }
        }
        if !applied {
            if position
                .piece_at(clicked)
                .is_some_and(|p| p.color == position.side_to_move())
            {
                practice.selected = Some(clicked);
            } else {
                practice.selected = None;
            }
        }
        if applied {
            self.play_sound(crate::sound::Sound::Move);
        }
    }

    fn opening_practice_side(&mut self, ui: &mut egui::Ui) {
        let Some(practice) = self.openings.practice.as_ref() else {
            return;
        };
        let message = practice.message.clone();
        let solved = practice.solved;
        let remaining = practice.remaining_san();
        let step = practice.step;
        let total = practice.expected.len();
        let user_color = practice.user_color;
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if solved { "Line complete" } else { "Your turn" })
                    .size(15.0)
                    .strong()
                    .color(if solved {
                        self.palette.success
                    } else {
                        self.palette.text
                    }),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new(&message)
                    .size(12.5)
                    .color(self.palette.text_dim),
            );
            ui.add_space(4.0);
            ui.add(
                egui::ProgressBar::new(step as f32 / total.max(1) as f32)
                    .text(format!("{step} / {total}")),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Practising as {}", color_name(user_color)))
                    .size(11.5)
                    .color(self.palette.text_faint),
            );
            if !remaining.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("Next: {remaining}"))
                        .size(12.0)
                        .color(self.palette.gold)
                        .monospace(),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Restart").clicked() {
                    self.openings
                        .start_practice(self.openings.selected.unwrap_or(0), user_color);
                }
                if ui.button("Back").clicked() {
                    self.openings.practice = None;
                }
            });
        });
    }
}
