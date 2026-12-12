//! Puzzles from the bundled CC0 Lichess set. The first move in each row is the
//! opponent's setup move; the solver then finds the winning continuation.

use chess_core::{Color, Move, Position};
use egui::{Align, Layout, RichText, Vec2};

use crate::app::ChessApp;
use crate::board::{self, BoardView};
use crate::game::GameSource;

const PUZZLE_CSV: &str = include_str!("../../../../assets/data/puzzles.csv");

#[derive(Clone, Debug)]
pub struct Puzzle {
    pub id: String,
    pub fen: String,
    pub moves: Vec<String>,
    pub rating: u32,
    pub themes: Vec<String>,
    pub url: String,
    pub opening: String,
}

pub struct PuzzlesState {
    pub puzzles: Vec<Puzzle>,
    pub index: usize,
    pub game: crate::game::Game,
    pub selected: Option<chess_core::Square>,
    pub flipped: bool,
    pub expected: Vec<Move>,
    pub step: usize,
    pub message: String,
    pub solved: bool,
    pub recorded: bool,
    pub show_solution: bool,
    pub min_rating: u32,
    pub setup_ok: bool,
}

impl PuzzlesState {
    pub fn load() -> Self {
        let puzzles = parse_puzzles(PUZZLE_CSV);
        let mut state = Self {
            puzzles,
            index: 0,
            game: crate::game::Game::from_position(Position::startpos(), GameSource::Puzzle),
            selected: None,
            flipped: false,
            expected: Vec::new(),
            step: 0,
            message: String::new(),
            solved: false,
            recorded: false,
            show_solution: false,
            min_rating: 600,
            setup_ok: false,
        };
        if !state.puzzles.is_empty() {
            state.select(0);
        }
        state
    }

    pub fn select(&mut self, index: usize) {
        if self.puzzles.is_empty() {
            self.setup_ok = false;
            return;
        }
        self.index = index.min(self.puzzles.len() - 1);
        let puzzle = self.puzzles[self.index].clone();
        self.selected = None;
        self.step = 0;
        self.solved = false;
        self.recorded = false;
        self.show_solution = false;
        self.expected.clear();
        self.message.clear();
        self.setup_ok = false;

        let Ok(mut game) = crate::game::Game::from_fen(&puzzle.fen, GameSource::Puzzle) else {
            self.message = "This puzzle's FEN could not be read.".to_string();
            return;
        };
        let Some(setup) = puzzle.moves.first() else {
            self.message = "This puzzle has no moves.".to_string();
            return;
        };
        if game.play_uci(setup).is_err() {
            self.message = "This puzzle's setup move is illegal.".to_string();
            return;
        }
        let mut pos = game.position().clone();
        let mut expected = Vec::new();
        for uci in puzzle.moves.iter().skip(1) {
            match pos.parse_uci(uci) {
                Ok(mv) => {
                    expected.push(mv);
                    pos.make_move(mv);
                }
                Err(_) => {
                    self.message =
                        "This puzzle contains an illegal move and was skipped.".to_string();
                    return;
                }
            }
        }
        if expected.is_empty() || expected.len() % 2 == 0 {
            self.message = "This puzzle has an unexpected move count.".to_string();
            return;
        }
        self.game = game;
        self.expected = expected;
        self.flipped = self.game.position().side_to_move() == Color::Black;
        self.setup_ok = true;
        self.message = format!(
            "{} to move. Find the best continuation.",
            if self.game.position().side_to_move() == Color::White {
                "White"
            } else {
                "Black"
            }
        );
    }

    pub fn next(&mut self, direction: i32) {
        if self.puzzles.is_empty() {
            return;
        }
        let mut index = self.index as i32;
        for _ in 0..self.puzzles.len() {
            index += direction;
            if index < 0 {
                index = self.puzzles.len() as i32 - 1;
            }
            if index >= self.puzzles.len() as i32 {
                index = 0;
            }
            if self.puzzles[index as usize].rating >= self.min_rating {
                self.select(index as usize);
                return;
            }
        }
    }

    pub fn try_move(&mut self, mv: Move) -> bool {
        if self.step >= self.expected.len() || self.solved {
            return false;
        }
        if mv != self.expected[self.step] {
            self.message = "That is not the solution. Try another move.".to_string();
            return false;
        }
        if !self.game.play(mv) {
            self.message = "That move is not legal here.".to_string();
            return false;
        }
        self.step += 1;
        if self.step < self.expected.len() {
            let reply = self.expected[self.step];
            if self.game.position().is_legal(reply) {
                self.game.play(reply);
                self.step += 1;
            }
        }
        if self.step >= self.expected.len() {
            self.solved = true;
            self.message = "Solved. Well played.".to_string();
        } else {
            self.message = "Correct. Keep going.".to_string();
        }
        true
    }

    pub fn solution_san(&self) -> String {
        let mut pos = self.game.start_position().clone();
        // Replay the setup move first.
        let puzzle = &self.puzzles[self.index];
        if let Some(setup) = puzzle.moves.first() {
            if let Ok(mv) = pos.parse_uci(setup) {
                pos.make_move(mv);
            }
        }
        let mut parts = Vec::new();
        for mv in &self.expected {
            if !pos.is_legal(*mv) {
                break;
            }
            parts.push(pos.san(*mv));
            pos.make_move(*mv);
        }
        parts.join(" ")
    }
}

impl ChessApp {
    pub fn puzzles_page(&mut self, ui: &mut egui::Ui) {
        if self.puzzles.puzzles.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.label(
                    RichText::new("No puzzles are bundled in this build.")
                        .color(self.palette.danger),
                );
            });
            return;
        }
        if !self.puzzles.setup_ok {
            // Skip malformed rows automatically.
            self.puzzles.next(1);
        }

        let avail = ui.available_width();
        let max_board = (ui.ctx().screen_rect().height() - 320.0).clamp(240.0, 720.0);
        if avail < 700.0 {
            let w = avail.min(560.0).min(max_board);
            ui.vertical(|ui| {
                ui.set_width(w);
                self.puzzle_board(ui);
                ui.add_space(12.0);
                self.puzzle_side(ui);
            });
        } else {
            let board_w = (avail - 260.0 - 14.0).min(max_board).max(240.0);
            let side_w = (avail - board_w - 14.0).max(240.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(board_w);
                    self.puzzle_board(ui);
                });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.set_width(side_w);
                    self.puzzle_side(ui);
                });
            });
        }
    }

    fn puzzle_board(&mut self, ui: &mut egui::Ui) {
        let position = self.puzzles.game.position().clone();
        let legal_all = position.legal_moves();
        let view = BoardView {
            position: &position,
            flipped: self.puzzles.flipped,
            selected: self.puzzles.selected,
            legal: &legal_all,
            last_move: self.puzzles.game.last_move(),
            piece_set: self.settings.piece_set,
            palette: self.palette,
            show_coordinates: self.settings.show_coordinates,
            highlight_legal: self.settings.highlight_legal,
            show_last_move: self.settings.show_last_move,
            show_check: true,
            arrow: None,
            interactive: !self.puzzles.solved && self.puzzles.step % 2 == 0,
        };
        if let Some(clicked) = board::show(ui, &self.assets, view) {
            self.puzzle_click(clicked, &legal_all);
        }
        // Caption under the board - ensure it's fully visible by using a wider area
        ui.add_space(6.0);
        // Use available width for the message, no horizontal constraint that could clip
        let text_color = if self.puzzles.solved {
            self.palette.success
        } else {
            self.palette.text_dim
        };
        // Get the remaining width after the board area
        let _avail = ui.available_width();
        egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
            ui.label(RichText::new(&self.puzzles.message).size(13.0).color(text_color));
        });
    }

    fn puzzle_click(&mut self, sq: chess_core::Square, legal: &[Move]) {
        if self.puzzles.solved {
            return;
        }
        let own_piece = self
            .puzzles
            .game
            .position()
            .piece_at(sq)
            .is_some_and(|p| p.color == self.puzzles.game.position().side_to_move());
        if let Some(from) = self.puzzles.selected {
            let candidates: Vec<Move> = legal
                .iter()
                .copied()
                .filter(|m| m.from == from && m.to == sq)
                .collect();
            if !candidates.is_empty() {
                let mv = candidates
                    .iter()
                    .find(|m| m.promotion == Some(chess_core::PieceKind::Queen))
                    .copied()
                    .unwrap_or(candidates[0]);
                if self.puzzles.try_move(mv) {
                    self.play_sound(crate::sound::Sound::Move);
                    self.puzzles.selected = None;
                    if self.puzzles.solved && !self.puzzles.recorded {
                        let id = self.puzzles.puzzles[self.puzzles.index].id.clone();
                        if let Err(err) = self.storage.record_puzzle(&id, true) {
                            self.notify_error(format!("Could not save puzzle progress: {err}"));
                        }
                        self.puzzles.recorded = true;
                        self.play_sound(crate::sound::Sound::GameEnd);
                    }
                    return;
                } else {
                    let id = self.puzzles.puzzles[self.puzzles.index].id.clone();
                    if let Err(err) = self.storage.record_puzzle(&id, false) {
                        self.notify_error(format!("Could not save puzzle progress: {err}"));
                    }
                }
            }
        }
        if own_piece {
            self.puzzles.selected = Some(sq);
        } else {
            self.puzzles.selected = None;
        }
    }

    fn puzzle_side(&mut self, ui: &mut egui::Ui) {
        let puzzle = self.puzzles.puzzles[self.puzzles.index].clone();
        let progress = self.storage.puzzle_progress(&puzzle.id);
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Puzzle {}", puzzle.id))
                        .size(15.0)
                        .strong()
                        .color(self.palette.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{} ELO", puzzle.rating))
                            .size(12.0)
                            .color(self.palette.gold),
                    );
                });
            });
            ui.add_space(2.0);
            ui.label(
                RichText::new(format!(
                    "{} of {} in the bundled set",
                    self.puzzles.index + 1,
                    self.puzzles.puzzles.len()
                ))
                .size(11.5)
                .color(self.palette.text_faint),
            );
            if !puzzle.themes.is_empty() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for theme in puzzle.themes.iter().take(6) {
                        theme_chip(ui, self.palette, theme);
                    }
                });
            }
            if !puzzle.opening.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&puzzle.opening)
                        .size(11.5)
                        .color(self.palette.text_dim),
                );
            }
            if progress.attempts > 0 {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Your record: {} attempt{} · {}",
                        progress.attempts,
                        if progress.attempts == 1 { "" } else { "s" },
                        if progress.solved {
                            "solved"
                        } else {
                            "not solved yet"
                        }
                    ))
                    .size(11.0)
                    .color(if progress.solved {
                        self.palette.success
                    } else {
                        self.palette.text_faint
                    }),
                );
            }
        });
        ui.add_space(8.0);
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("ACTIONS")
                    .size(10.0)
                    .strong()
                    .color(self.palette.text_faint),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Retry").clicked() {
                    let index = self.puzzles.index;
                    self.puzzles.select(index);
                }
                if ui.button("Next puzzle").clicked() {
                    self.puzzles.next(1);
                }
                if ui.button("Previous").clicked() {
                    self.puzzles.next(-1);
                }
                if ui.button("Show solution").clicked() {
                    self.puzzles.show_solution = !self.puzzles.show_solution;
                }
            });
            if self.puzzles.show_solution {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(self.puzzles.solution_san())
                        .size(12.5)
                        .color(self.palette.gold)
                        .monospace(),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Minimum rating")
                        .size(11.5)
                        .color(self.palette.text_dim),
                );
                if ui
                    .add(egui::DragValue::new(&mut self.puzzles.min_rating).range(600..=2000).speed(100).suffix(" Elo"))
                    .changed()
                {
                    let index = self.puzzles.index;
                    self.puzzles.select(index);
                }
            });
        });
        ui.add_space(8.0);
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Source")
                    .size(10.0)
                    .strong()
                    .color(self.palette.text_faint),
            );
            ui.label(
                RichText::new(
                    "Puzzles are derived from Lichess's CC0 puzzle database. \
                     Each puzzle is validated move by move against Cleopatra's rules engine.",
                )
                .size(11.5)
                .color(self.palette.text_dim),
            );
            if !puzzle.url.is_empty() {
                ui.hyperlink_to(
                    RichText::new("Open the original game on Lichess")
                        .size(11.5)
                        .color(self.palette.teal),
                    &puzzle.url,
                );
            }
        });
    }
}

fn theme_chip(ui: &mut egui::Ui, palette: crate::theme::Palette, text: &str) {
    // Measure the label first: a wrapping frame would claim the whole row and
    // leave every following chip with no width.
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(10.5),
        palette.text_dim,
    );
    let size = galley.size() + Vec2::new(14.0, 6.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(5), palette.bg_alt);
    ui.painter()
        .galley(rect.min + Vec2::new(7.0, 3.0), galley, palette.text_dim);
}

fn parse_puzzles(csv: &str) -> Vec<Puzzle> {
    let mut out = Vec::new();
    for line in csv.lines().skip(1) {
        let fields = parse_csv_line(line);
        if fields.len() < 5 {
            continue;
        }
        let id = fields[0].clone();
        let fen = fields[1].clone();
        let moves: Vec<String> = fields[2].split_whitespace().map(str::to_string).collect();
        let rating = fields[3].parse().unwrap_or(0);
        if id.is_empty() || fen.is_empty() || moves.len() < 2 {
            continue;
        }
        let themes: Vec<String> = fields[4]
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect();
        let url = fields.get(5).cloned().unwrap_or_default();
        let opening = fields.get(6).cloned().unwrap_or_default();
        out.push(Puzzle {
            id,
            fen,
            moves,
            rating,
            themes,
            url,
            opening,
        });
    }
    out
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                fields.push(std::mem::take(&mut current));
            }
            '\r' => {}
            _ => current.push(c),
        }
    }
    fields.push(current);
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_puzzles_parse_and_validate() {
        let puzzles = parse_puzzles(PUZZLE_CSV);
        assert!(puzzles.len() > 1_000, "only {} puzzles", puzzles.len());
        let mut checked = 0;
        for puzzle in puzzles.iter().take(200) {
            let mut game = crate::game::Game::from_fen(&puzzle.fen, GameSource::Puzzle).unwrap();
            for uci in &puzzle.moves {
                let mv = game
                    .position()
                    .parse_uci(uci)
                    .unwrap_or_else(|e| panic!("puzzle {}: {uci}: {e}", puzzle.id));
                game.play(mv);
            }
            checked += 1;
        }
        assert!(checked > 0);
    }

    #[test]
    fn csv_parser_handles_quotes() {
        let fields = parse_csv_line("a,\"b,c\",d");
        assert_eq!(fields, vec!["a", "b,c", "d"]);
    }
}
