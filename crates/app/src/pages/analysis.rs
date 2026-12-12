//! Analysis: import a FEN or PGN, step through it, and assess every move with
//! the configured engine. All numbers shown are computed here and the engine
//! settings are visible; nothing is borrowed from a commercial service.

use chess_core::analysis::{assess_move, game_accuracy, Eval, MoveClass, MoveQuality};
use chess_core::{Color, Move, Piece, PieceKind, Position};
use egui::{Align, Layout, RichText, Vec2};

use crate::app::ChessApp;
use crate::board::{self, BoardView};
use crate::game::GameSource;
use crate::worker::{EvalPoint, Request};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalysisTab {
    Report,
    Import,
}

pub struct AnalysisState {
    pub game: crate::game::Game,
    pub selected: Option<chess_core::Square>,
    pub flipped: bool,
    pub input: String,
    pub load_error: Option<String>,
    pub points: Vec<Option<EvalPoint>>,
    pub classes: Vec<Option<MoveQuality>>,
    pub progress: Option<(usize, usize)>,
    pub running: Option<u64>,
    pub depth: u8,
    pub movetime_ms: u64,
    pub use_stockfish: bool,
    pub error: Option<String>,
    pub elapsed_ms: u64,
    pub acc_white: Option<f64>,
    pub acc_black: Option<f64>,
    pub tab: AnalysisTab,
    /// Set while the mistake trainer is open.
    pub practise: Option<Practise>,
    /// Which side the trainer asks you to play.
    pub practise_side: Color,
}

/// Position drilling: every move the scan flagged as a mistake, blunder or
/// missed win for one side, replayed as a puzzle with engine verification.
pub struct Practise {
    /// Indices of the moves that went wrong, in game order.
    pub plies: Vec<usize>,
    pub index: usize,
    pub side: Color,
    /// The position being solved (the one before the flagged move).
    pub start: Position,
    /// The attempt in progress: start plus the move you played.
    pub game: crate::game::Game,
    pub selected: Option<chess_core::Square>,
    pub best: Option<String>,
    pub request: Option<u64>,
    pub verdict: Option<Verdict>,
    pub solved: usize,
    pub tried: usize,
}

pub enum Verdict {
    /// Engine still searching, or a move was played before it answered.
    Waiting,
    Best,
    Other,
}

impl AnalysisState {
    pub fn new() -> Self {
        let game = crate::game::Game::from_position(Position::startpos(), GameSource::Analysis);
        Self {
            game,
            selected: None,
            flipped: false,
            input: String::new(),
            load_error: None,
            points: vec![None],
            classes: Vec::new(),
            progress: None,
            running: None,
            depth: 12,
            movetime_ms: 400,
            use_stockfish: true,
            error: None,
            elapsed_ms: 0,
            acc_white: None,
            acc_black: None,
            tab: AnalysisTab::Report,
            practise: None,
            practise_side: Color::White,
        }
    }

    /// Moves the scan flagged for `side`, in game order.
    pub fn mistake_plies(&self, side: Color) -> Vec<usize> {
        self.classes
            .iter()
            .enumerate()
            .filter_map(|(index, quality)| {
                let quality = quality.as_ref()?;
                let serious = matches!(
                    quality.class,
                    MoveClass::Mistake | MoveClass::Blunder | MoveClass::MissedWin
                );
                let mover = self.game.positions.get(index)?.side_to_move();
                (serious && mover == side).then_some(index)
            })
            .collect()
    }

    /// The engine answered for the current exercise.
    #[cfg(test)]
    /// Build a state whose scan has already run, for tests.
    pub fn with_classes(pgn: &str, classes: Vec<Option<MoveQuality>>) -> Self {
        let mut state = Self::new();
        state.game = crate::game::Game::from_pgn(pgn, GameSource::Analysis)
            .expect("test PGN should parse");
        state.classes = classes;
        state
    }

    pub fn practise_on_best(&mut self, best_uci: Option<String>) {
        let Some(practise) = self.practise.as_mut() else {
            return;
        };
        practise.request = None;
        let attempted = practise.game.moves.len() > 0;
        practise.best = best_uci;
        if attempted && practise.verdict.is_none() {
            // The move arrived before the search did; grade it now.
            let played = practise.game.moves[0].mv.to_uci();
            practise.verdict = Some(match &practise.best {
                Some(best) if *best == played => Verdict::Best,
                Some(_) => Verdict::Other,
                None => Verdict::Waiting,
            });
        }
    }

    pub fn load_text(&mut self, text: &str) -> Result<(), String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err("Paste a FEN or a PGN first.".to_string());
        }
        let game = if let Ok(pos) = Position::from_fen(trimmed) {
            crate::game::Game::from_position(pos, GameSource::Analysis)
        } else {
            crate::game::Game::from_pgn(trimmed, GameSource::Analysis)
                .map_err(|e| format!("Could not read that PGN: {e}"))?
        };
        self.game = game;
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.points = vec![None; self.game.positions.len()];
        self.classes = vec![None; self.game.moves.len()];
        self.progress = None;
        self.error = None;
        self.acc_white = None;
        self.acc_black = None;
        self.elapsed_ms = 0;
        self.selected = None;
        self.practise = None;
        self.game.cursor = self.game.moves.len();
    }

    pub fn finish(&mut self, points: Vec<EvalPoint>, elapsed_ms: u64) {
        self.points = points.into_iter().map(Some).collect();
        if self.points.len() < self.game.positions.len() {
            self.points.resize(self.game.positions.len(), None);
        }
        self.elapsed_ms = elapsed_ms;
        self.compute_classes();
    }

    fn compute_classes(&mut self) {
        let moves: Vec<Move> = self.game.moves.iter().map(|m| m.mv).collect();
        self.classes = vec![None; moves.len()];
        let mut white_acc = Vec::new();
        let mut black_acc = Vec::new();
        // Non-blocking: if the book is still indexing, moves are simply not
        // classified as book moves yet.
        let book = chess_core::openings::book_if_ready();
        for index in 0..moves.len() {
            let (Some(Some(before)), Some(Some(after))) =
                (self.points.get(index), self.points.get(index + 1))
            else {
                continue;
            };
            let after_eval = after.eval.negate();
            let is_best = before
                .best
                .as_deref()
                .is_some_and(|best| best == moves[index].to_uci());
            let is_book = book
                .and_then(|book| book.classify_position(&self.game.positions[index + 1]))
                .is_some();
            let mover = self.game.positions[index].side_to_move();
            let before_material = self.game.positions[index].material(mover);
            let after_material = self.game.positions[index + 1].material(mover);
            let sacrifice = (before_material - after_material).max(0);
            let quality = assess_move(before.eval, after_eval, is_best, is_book, Some(sacrifice));
            if mover == Color::White {
                white_acc.push(quality.accuracy);
            } else {
                black_acc.push(quality.accuracy);
            }
            self.classes[index] = Some(quality);
        }
        self.acc_white = if white_acc.is_empty() {
            None
        } else {
            Some(game_accuracy(&white_acc))
        };
        self.acc_black = if black_acc.is_empty() {
            None
        } else {
            Some(game_accuracy(&black_acc))
        };
    }

    pub fn point_at(&self, index: usize) -> Option<&EvalPoint> {
        self.points.get(index).and_then(|p| p.as_ref())
    }
}

impl ChessApp {
    pub fn analysis_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (tab, label) in [
                (AnalysisTab::Report, "Report"),
                (AnalysisTab::Import, "Import game"),
            ] {
                let selected = self.analysis.tab == tab;
                if crate::pages::play::tab_button(ui, self.palette, label, selected).clicked() {
                    self.analysis.tab = tab;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let engine = if self.use_stockfish() {
                    "Stockfish"
                } else {
                    "Built-in engine"
                };
                crate::theme::pill(ui, self.palette, engine, self.palette.teal);
            });
        });
        ui.add_space(12.0);
        if self.analysis.tab == AnalysisTab::Import {
            self.analysis_import(ui);
        } else {
            self.analysis_report(ui);
        }
    }

    fn analysis_import(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_top(|ui| {
            let width = ui.available_width();
            let left_w = (width * 0.62).max(360.0).min(width - 260.0);
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    crate::theme::card(self.palette).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Import a game")
                                .size(15.0)
                                .strong()
                                .color(self.palette.text),
                        );
                        ui.label(
                            RichText::new(
                                "Paste a FEN for a single position, or a PGN for a whole game. \
                                 Multiple-game PGN files load the first game.",
                            )
                            .size(11.5)
                            .color(self.palette.text_dim),
                        );
                        ui.add_space(8.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut self.analysis.input)
                                .desired_rows(9)
                                .desired_width(f32::INFINITY)
                                .hint_text(
                                    "[Event \"...\"]\n\n1. e4 e5 2. Nf3 ...",
                                ),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if crate::theme::primary(ui, self.palette, "Load PGN or FEN").clicked() {
                                match self.analysis.load_text(&self.analysis.input.clone()) {
                                    Ok(()) => {
                                        self.analysis.tab = AnalysisTab::Report;
                                        self.notify("Game loaded for analysis.");
                                    }
                                    Err(err) => {
                                        self.analysis.load_error = Some(err.clone());
                                        self.notify_error(err);
                                    }
                                }
                            }
                            if crate::theme::secondary(ui, self.palette, "Load example").clicked() {
                                self.analysis.input = example_pgn();
                            }
                            if ui.small_button("Clear").clicked() {
                                self.analysis.input.clear();
                            }
                        });
                        if let Some(err) = &self.analysis.load_error {
                            ui.label(RichText::new(err).color(self.palette.danger).size(11.5));
                        }
                    });
                },
            );
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(
                Vec2::new((width - left_w - 32.0).max(220.0), 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    crate::theme::card(self.palette).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            crate::theme::caps("Supported", self.palette.text_faint, 9.5),
                        );
                        ui.add_space(4.0);
                        for (title, body) in [
                            ("PGN games", "Headers, SAN moves, comments and variations are parsed by the local engine."),
                            ("FEN positions", "A single position becomes a one-move analysis."),
                            ("Chess.com exports", "Downloaded PGNs are read as plain text. Nothing is uploaded."),
                        ] {
                            ui.label(
                                RichText::new(title)
                                    .size(12.0)
                                    .strong()
                                    .color(self.palette.text),
                            );
                            ui.label(
                                RichText::new(body)
                                    .size(10.5)
                                    .color(self.palette.text_faint),
                            );
                            ui.add_space(6.0);
                        }
                    });
                },
            );
        });
    }

    fn analysis_report(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        if width < 700.0 {
            // Board first, then the engine report underneath.
            let board_side = (width - 8.0).clamp(220.0, 520.0);
            self.analysis_board_column(ui, board_side);
            ui.add_space(16.0);
            self.analysis_engine_card(ui);
            ui.add_space(10.0);
            self.analysis_report_summary(ui);
            ui.add_space(10.0);
            self.analysis_moves_card(ui);
        } else {
            let max_board = (ui.ctx().screen_rect().height() - 440.0).clamp(240.0, 620.0);
            let board_side = (width - 260.0 - 42.0).clamp(220.0, 620.0).min(max_board);
            let board_col = board_side + 26.0;
            let side_w = (width - board_col - 16.0).clamp(260.0, 380.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(board_col);
                    self.analysis_board_column(ui, board_side);
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_width(side_w);
                    self.analysis_engine_card(ui);
                    ui.add_space(10.0);
                    self.analysis_report_summary(ui);
                    ui.add_space(10.0);
                    self.analysis_moves_card(ui);
                });
            });
        }
    }

    /// Board, eval rail, player bars and move controls in one column.
    fn analysis_board_column(&mut self, ui: &mut egui::Ui, board_side: f32) {
        self.analysis_player_bar(ui, Color::Black, board_side + 22.0);
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            self.analysis_eval_rail(ui, board_side);
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(
                Vec2::new(board_side, board_side),
                Layout::top_down(Align::Min),
                |ui| {
                    self.analysis_board(ui);
                },
            );
        });
        ui.add_space(4.0);
        self.analysis_player_bar(ui, Color::White, board_side + 22.0);
        ui.add_space(10.0);
        self.analysis_controls(ui);
    }

    fn analysis_player_bar(&mut self, ui: &mut egui::Ui, color: Color, width: f32) {
        let name = match color {
            Color::White => self.analysis.game.headers.white.clone(),
            Color::Black => self.analysis.game.headers.black.clone(),
        };
        let accuracy = match color {
            Color::White => self.analysis.acc_white,
            Color::Black => self.analysis.acc_black,
        };
        let active = self.analysis.game.position().side_to_move() == color;
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.allocate_ui_with_layout(
                Vec2::new(width, 30.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let initial = name.chars().next().unwrap_or('?').to_string();
                    crate::theme::avatar(ui, self.palette, &initial, 22.0);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(truncate_name(&name, 26))
                            .size(12.0)
                            .strong()
                            .color(self.palette.text),
                    );
                    if active {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(rect.center(), 3.0, self.palette.gold);
                    }
                    ui.add_space(6.0);
                    self.draw_captured(ui, color);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(accuracy) = accuracy {
                            ui.label(
                                RichText::new(format!("{accuracy:.1}%"))
                                    .size(10.5)
                                    .color(self.palette.text_dim),
                            );
                        }
                    });
                },
            );
        });
    }

    fn draw_captured(&self, ui: &mut egui::Ui, color: Color) {
        let opponent = match color {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };
        let pos = self.analysis.game.position();
        let start_count = |kind: PieceKind| -> u32 {
            match kind {
                PieceKind::Pawn => 8,
                PieceKind::Knight => 2,
                PieceKind::Bishop => 2,
                PieceKind::Rook => 2,
                PieceKind::Queen => 1,
                _ => 0,
            }
        };
        for kind in [
            PieceKind::Queen,
            PieceKind::Rook,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Pawn,
        ] {
            let cur = pos.piece_count(opponent, kind);
            let missing = start_count(kind).saturating_sub(cur);
            for _ in 0..missing {
                let piece = Piece::new(opponent, kind);
                if let Some(tex) = self.assets.piece(self.settings.piece_set, piece) {
                    let id = tex.id();
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                    ui.painter().image(
                        id,
                        rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                } else {
                    ui.label(
                        RichText::new(kind.letter().to_string())
                            .size(11.0)
                            .color(self.palette.text_dim),
                    );
                }
            }
        }
    }

    fn analysis_eval_rail(&mut self, ui: &mut egui::Ui, height: f32) {
        let cursor = self.analysis.game.cursor;
        let point = self.analysis.point_at(cursor);
        let white = point
            .map(|p| {
                white_win_percent(
                    p.eval,
                    self.analysis.game.positions
                        [cursor.min(self.analysis.game.positions.len() - 1)]
                    .side_to_move(),
                )
            })
            .unwrap_or(50.0);
        crate::theme::eval_bar(ui, self.palette, white, height, 14.0);
    }

    fn analysis_controls(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Wrapped so the ply counter and the position status drop to a
            // second line instead of colliding when the board column is narrow.
            ui.horizontal_wrapped(|ui| {
                if crate::theme::icon_button(
                    ui,
                    self.palette,
                    crate::icons::Icon::First,
                    "First position (Home)",
                    34.0,
                )
                .clicked()
                {
                    self.analysis.game.first();
                }
                if crate::theme::icon_button(
                    ui,
                    self.palette,
                    crate::icons::Icon::Prev,
                    "Previous move (Left arrow)",
                    34.0,
                )
                .clicked()
                {
                    self.analysis.game.back();
                }
                if crate::theme::icon_button(
                    ui,
                    self.palette,
                    crate::icons::Icon::Next,
                    "Next move (Right arrow)",
                    34.0,
                )
                .clicked()
                {
                    self.analysis.game.forward();
                }
                if crate::theme::icon_button(
                    ui,
                    self.palette,
                    crate::icons::Icon::Last,
                    "Last position (End)",
                    34.0,
                )
                .clicked()
                {
                    self.analysis.game.last();
                }
                if crate::theme::icon_button(
                    ui,
                    self.palette,
                    crate::icons::Icon::Flip,
                    "Flip board (F)",
                    34.0,
                )
                .clicked()
                {
                    self.analysis.flipped = !self.analysis.flipped;
                }
                let pause = crate::theme::icon_button(
                    ui,
                    self.palette,
                    crate::icons::Icon::Pause,
                    "Cancel analysis",
                    34.0,
                );
                if self.analysis.running.is_some() && pause.clicked() {
                    self.engine.cancel_current();
                    self.analysis.running = None;
                    self.analysis.progress = None;
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Ply {} / {}",
                        self.analysis.game.cursor,
                        self.analysis.game.moves.len()
                    ))
                    .size(11.0)
                    .color(self.palette.text_faint),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(self.analysis.game.status())
                        .size(11.0)
                        .color(self.palette.text_dim),
                );
            });
        });
    }

    fn analysis_board(&mut self, ui: &mut egui::Ui) {
        if self.analysis.practise.is_some() {
            self.practise_board(ui);
            return;
        }
        let position = self.analysis.game.position().clone();
        let legal_all = position.legal_moves();
        let cursor = self.analysis.game.cursor;
        let arrow = self
            .analysis
            .point_at(cursor)
            .and_then(|p| p.best.as_deref())
            .and_then(|uci| position.parse_uci(uci).ok());
        let view = BoardView {
            position: &position,
            flipped: self.analysis.flipped,
            selected: self.analysis.selected,
            legal: &legal_all,
            last_move: self.analysis.game.last_move(),
            piece_set: self.settings.piece_set,
            palette: self.palette,
            show_coordinates: self.settings.show_coordinates,
            highlight_legal: self.settings.highlight_legal,
            show_last_move: self.settings.show_last_move,
            show_check: true,
            arrow,
            interactive: true,
        };
        if let Some(clicked) = board::show(ui, &self.assets, view) {
            self.analysis_click(clicked, &legal_all);
        }
        self.practise_invite(ui);
    }

    /// Offer the mistake trainer under the board once a scan has run.
    fn practise_invite(&mut self, ui: &mut egui::Ui) {
        if self.analysis.classes.is_empty() {
            return;
        }
        let side = self.analysis.practise_side;
        let count = self.analysis.mistake_plies(side).len();
        let mut start = false;
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.analysis.practise_side, Color::White, "As White");
            ui.selectable_value(&mut self.analysis.practise_side, Color::Black, "As Black");
            if count == 0 {
                ui.label(
                    RichText::new("Nothing to practise for that side.")
                        .size(11.0)
                        .color(self.palette.text_faint),
                );
            } else if ui
                .add(egui::Button::new(
                    RichText::new(format!("Practise {count} mistakes"))
                        .size(12.0)
                        .color(self.palette.bg)
                        .strong(),
                )
                .fill(self.palette.gold))
                .clicked()
            {
                start = true;
            }
        });
        if start {
            self.start_practise(side);
        }
    }

    fn start_practise(&mut self, side: Color) {
        let plies = self.analysis.mistake_plies(side);
        let Some(&first) = plies.first() else {
            self.notify("No mistakes to practise for that side.");
            return;
        };
        let start = self.analysis.game.positions[first].clone();
        let game = crate::game::Game::from_position(start.clone(), GameSource::Analysis);
        self.analysis.practise = Some(Practise {
            plies,
            index: 0,
            side,
            start,
            game,
            selected: None,
            best: None,
            request: None,
            verdict: None,
            solved: 0,
            tried: 0,
        });
        self.request_practise_best();
    }

    fn request_practise_best(&mut self) {
        let Some(fen) = self
            .analysis
            .practise
            .as_ref()
            .map(|p| p.start.to_fen())
        else {
            return;
        };
        let id = self.request_id();
        if let Some(practise) = self.analysis.practise.as_mut() {
            practise.request = Some(id);
        }
        self.engine.send(Request::BestMove {
            id,
            fen,
            use_stockfish: self.use_stockfish(),
            level: crate::app::level_from_label("Expert"),
        });
    }

    fn practise_next(&mut self) {
        let Some(practise) = self.analysis.practise.as_ref() else {
            return;
        };
        let next = practise.index + 1;
        if next >= practise.plies.len() {
            let solved = practise.solved;
            let tried = practise.tried;
            self.analysis.practise = None;
            self.notify(format!("Mistake practice finished: {solved} of {tried}."));
            return;
        }
        let ply = practise.plies[next];
        let start = self.analysis.game.positions[ply].clone();
        let game = crate::game::Game::from_position(start.clone(), GameSource::Analysis);
        if let Some(practise) = self.analysis.practise.as_mut() {
            practise.index = next;
            practise.start = start;
            practise.game = game;
            practise.selected = None;
            practise.best = None;
            practise.verdict = None;
        }
        self.request_practise_best();
    }

    fn practise_retry(&mut self) {
        let Some(practise) = self.analysis.practise.as_mut() else {
            return;
        };
        let start = practise.start.clone();
        practise.game = crate::game::Game::from_position(start, GameSource::Analysis);
        practise.selected = None;
        practise.verdict = None;
        self.request_practise_best();
    }

    fn practise_click(&mut self, sq: chess_core::Square, legal: &[Move]) {
        let Some(practise) = self.analysis.practise.as_mut() else {
            return;
        };
        if practise.verdict.is_some() {
            return;
        }
        let own = practise
            .game
            .position()
            .piece_at(sq)
            .is_some_and(|p| p.color == practise.game.position().side_to_move());
        if let Some(from) = practise.selected {
            let candidates: Vec<Move> = legal
                .iter()
                .copied()
                .filter(|m| m.from == from && m.to == sq)
                .collect();
            if !candidates.is_empty() {
                let mv = candidates
                    .iter()
                    .find(|m| m.promotion == Some(PieceKind::Queen))
                    .copied()
                    .unwrap_or(candidates[0]);
                let played = mv.to_uci();
                if practise.game.play(mv) {
                    practise.selected = None;
                    practise.tried += 1;
                    practise.verdict = Some(match &practise.best {
                        Some(best) if *best == played => {
                            practise.solved += 1;
                            Verdict::Best
                        }
                        Some(_) => Verdict::Other,
                        None => Verdict::Waiting,
                    });
                }
                return;
            }
        }
        practise.selected = own.then_some(sq);
    }

    fn practise_board(&mut self, ui: &mut egui::Ui) {
        let Some(practise) = self.analysis.practise.as_ref() else {
            return;
        };
        let position = practise.game.position().clone();
        let legal = position.legal_moves();
        let selected = practise.selected;
        let last_move = practise.game.last_move();
        let index = practise.index;
        let total = practise.plies.len();
        let solved = practise.solved;
        let tried = practise.tried;
        let side = practise.side;
        let best_uci = practise.best.clone();
        let start = practise.start.clone();
        let ply = practise.plies[index];
        let class = self
            .analysis
            .classes
            .get(ply)
            .and_then(|quality| quality.as_ref())
            .map(|quality| quality.class);
        let played_san = practise.game.san_moves().last().cloned();
        let verdict = match &practise.verdict {
            None => 0,
            Some(Verdict::Waiting) => 0,
            Some(Verdict::Best) => 1,
            Some(Verdict::Other) => 2,
        };

        let mut exit = false;
        let mut next = false;
        let mut retry = false;
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("MISTAKE TRAINER")
                        .size(9.5)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Exit").clicked() {
                        exit = true;
                    }
                });
            });
            ui.add_space(2.0);
            ui.label(
                RichText::new(format!(
                    "{} to move — exercise {} of {}",
                    if side == Color::White { "White" } else { "Black" },
                    index + 1,
                    total
                ))
                .size(12.0)
                .color(self.palette.text),
            );
            if let Some(class) = class {
                ui.label(
                    RichText::new(format!(
                        "The scan marked your move here a {}.",
                        class.label().to_lowercase()
                    ))
                    .size(11.5)
                    .color(self.palette.text_dim),
                );
            }
        });
        if exit {
            self.analysis.practise = None;
            return;
        }
        ui.add_space(8.0);

        let view = BoardView {
            position: &position,
            flipped: self.analysis.flipped,
            selected,
            legal: &legal,
            last_move,
            piece_set: self.settings.piece_set,
            palette: self.palette,
            show_coordinates: self.settings.show_coordinates,
            highlight_legal: self.settings.highlight_legal,
            show_last_move: self.settings.show_last_move,
            show_check: true,
            arrow: None,
            interactive: verdict == 0,
        };
        let clicked = board::show(ui, &self.assets, view);
        if let Some(sq) = clicked {
            self.practise_click(sq, &legal);
        }

        ui.add_space(8.0);
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match verdict {
                1 => {
                    ui.label(
                        RichText::new("Best move. That is the engine's choice.")
                            .size(12.5)
                            .strong()
                            .color(self.palette.success),
                    );
                }
                2 => {
                    // Show the engine's move in SAN, by playing it on a copy.
                    let best_san = best_uci
                        .as_deref()
                        .and_then(|uci| {
                            let mv = start.parse_uci(uci).ok()?;
                            let mut probe = crate::game::Game::from_position(
                                start.clone(),
                                GameSource::Analysis,
                            );
                            probe.play(mv);
                            probe.san_moves().last().cloned()
                        })
                        .unwrap_or_else(|| best_uci.clone().unwrap_or_default());
                    ui.label(
                        RichText::new(format!(
                            "You played {}. The engine prefers {}.",
                            played_san.clone().unwrap_or_else(|| "?".to_string()),
                            best_san
                        ))
                        .size(12.5)
                        .color(self.palette.warning),
                    );
                }
                _ => {
                    if best_uci.is_none() {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(12.0));
                            ui.label(
                                RichText::new("The engine is thinking about this position…")
                                    .size(11.5)
                                    .color(self.palette.text_dim),
                            );
                        });
                    } else {
                        ui.label(
                            RichText::new("Your move — find something better than the game move.")
                                .size(11.5)
                                .color(self.palette.text_dim),
                        );
                    }
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if verdict != 0 {
                    if ui.button(if index + 1 < total { "Next" } else { "Finish" }).clicked() {
                        next = true;
                    }
                    if ui.button("Try again").clicked() {
                        retry = true;
                    }
                }
                ui.label(
                    RichText::new(format!("Solved {solved} of {tried} attempts"))
                        .size(11.0)
                        .color(self.palette.text_faint),
                );
            });
        });
        if next {
            self.practise_next();
        } else if retry {
            self.practise_retry();
        }
    }

    fn analysis_click(&mut self, sq: chess_core::Square, legal: &[Move]) {
        let at_end = self.analysis.game.is_at_end();
        let own_piece = self
            .analysis
            .game
            .position()
            .piece_at(sq)
            .is_some_and(|p| p.color == self.analysis.game.position().side_to_move());
        if let Some(from) = self.analysis.selected {
            let candidates: Vec<Move> = legal
                .iter()
                .copied()
                .filter(|m| m.from == from && m.to == sq)
                .collect();
            if !candidates.is_empty() && at_end {
                let mv = candidates
                    .iter()
                    .find(|m| m.promotion == Some(chess_core::PieceKind::Queen))
                    .copied()
                    .unwrap_or(candidates[0]);
                if self.analysis.game.play(mv) {
                    self.analysis.points.push(None);
                    self.analysis.selected = None;
                    return;
                }
            }
        }
        if own_piece {
            self.analysis.selected = Some(sq);
        } else {
            self.analysis.selected = None;
        }
    }

    fn analysis_engine_card(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(crate::theme::caps("Engine", self.palette.text_faint, 9.5));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(if self.use_stockfish() {
                            "Stockfish"
                        } else {
                            "Built-in"
                        })
                        .size(10.5)
                        .color(self.palette.teal),
                    );
                });
            });
            ui.add_space(8.0);
            let full = ui.available_width();
            if self.analysis.running.is_some() {
                ui.horizontal(|ui| {
                    if crate::theme::secondary(ui, self.palette, "Cancel analysis").clicked() {
                        self.engine.cancel_current();
                        self.analysis.running = None;
                        self.analysis.progress = None;
                    }
                    ui.add(egui::Spinner::new().size(13.0));
                });
            } else if ui
                .add_sized(
                    [full, 34.0],
                    egui::Button::new(
                        RichText::new("Analyze game")
                            .color(self.palette.bg)
                            .strong(),
                    )
                    .fill(self.palette.gold),
                )
                .clicked()
            {
                self.start_analysis();
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{} {} · {} {}",
                    self.analysis.game.positions.len(),
                    plural_word(self.analysis.game.positions.len(), "position", "positions"),
                    self.analysis.points.iter().flatten().count(),
                    plural_word(
                        self.analysis.points.iter().flatten().count(),
                        "reading",
                        "readings"
                    ),
                ))
                .size(10.5)
                .color(self.palette.text_faint),
            );
            if let Some((done, total)) = self.analysis.progress {
                ui.add_space(4.0);
                ui.add(
                    egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                        .text(format!("{done} / {total}"))
                        .fill(self.palette.gold)
                        .corner_radius(egui::CornerRadius::same(5)),
                );
            }
            if let Some(err) = &self.analysis.error {
                ui.label(RichText::new(err).color(self.palette.danger).size(11.0));
            }
            ui.add_space(10.0);
            crate::theme::divider(ui, self.palette);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Depth")
                        .size(11.0)
                        .color(self.palette.text_dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(self.analysis.depth.to_string())
                            .size(11.0)
                            .color(self.palette.text),
                    );
                });
            });
            ui.add(
                egui::Slider::new(&mut self.analysis.depth, 8..=30)
                    .show_value(false)
                    .clamping(egui::SliderClamping::Always),
            );
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Time per position")
                        .size(11.0)
                        .color(self.palette.text_dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{} ms", self.analysis.movetime_ms))
                            .size(11.0)
                            .color(self.palette.text),
                    );
                });
            });
            ui.add(
                egui::Slider::new(&mut self.analysis.movetime_ms, 100..=2000)
                    .show_value(false)
                    .clamping(egui::SliderClamping::Always),
            );
            ui.add_space(4.0);
            // MultiPV / current eval
            let cursor = self.analysis.game.cursor;
            if let Some(point) = self.analysis.point_at(cursor) {
                ui.add_space(4.0);
                crate::theme::divider(ui, self.palette);
                ui.add_space(6.0);
                ui.label(crate::theme::caps(
                    "Evaluation",
                    self.palette.text_faint,
                    9.5,
                ));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} · depth {} · {} nodes · {}",
                            point.eval.display_white(),
                            point.depth,
                            crate::worker::format_count(point.nodes),
                            crate::worker::format_ms(point.time_ms)
                        ))
                        .size(12.0)
                        .color(self.palette.text),
                    );
                    crate::theme::eval_bar(
                        ui,
                        self.palette,
                        white_win_percent(
                            point.eval,
                            self.analysis.game.positions[cursor].side_to_move(),
                        ),
                        12.0,
                        80.0,
                    );
                });
                if let Some(line) = pv_san(self.analysis.game.position(), &point.pv) {
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(line)
                            .size(11.5)
                            .color(self.palette.text_dim)
                            .monospace(),
                    );
                }
            }
            ui.add_space(4.0);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Import another game  ›")
                            .size(11.0)
                            .color(self.palette.text_faint),
                    )
                    .frame(false),
                )
                .clicked()
            {
                self.analysis.tab = AnalysisTab::Import;
            }
        });
    }

    fn analysis_report_summary(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(crate::theme::caps("Report", self.palette.text_faint, 9.5));
            ui.add_space(6.0);
            if self.analysis.points.iter().flatten().count() == 0 {
                crate::theme::empty_state(
                    ui,
                    self.palette,
                    "Not analysed yet",
                    "Run \"Analyze game\" to see accuracy and move quality.",
                );
                return;
            }
            let (w_moves, b_moves) = count_moves_by_side(&self.analysis.game);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("White accuracy")
                        .size(11.5)
                        .color(self.palette.text_dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(
                            self.analysis
                                .acc_white
                                .map(|a| format!("{a:.1}%"))
                                .unwrap_or_else(|| "—".to_string()),
                        )
                        .size(12.0)
                        .strong()
                        .color(self.palette.text),
                    );
                });
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Black accuracy")
                        .size(11.5)
                        .color(self.palette.text_dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(
                            self.analysis
                                .acc_black
                                .map(|a| format!("{a:.1}%"))
                                .unwrap_or_else(|| "—".to_string()),
                        )
                        .size(12.0)
                        .strong()
                        .color(self.palette.text),
                    );
                });
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Moves")
                        .size(11.5)
                        .color(self.palette.text_dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}", self.analysis.game.moves.len()))
                            .size(12.0)
                            .color(self.palette.text),
                    );
                });
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("White moves")
                        .size(11.5)
                        .color(self.palette.text_dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}", w_moves))
                            .size(12.0)
                            .color(self.palette.text),
                    );
                });
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Black moves")
                        .size(11.5)
                        .color(self.palette.text_dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}", b_moves))
                            .size(12.0)
                            .color(self.palette.text),
                    );
                });
            });
            if self.analysis.elapsed_ms > 0 {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Elapsed")
                            .size(11.5)
                            .color(self.palette.text_dim),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(crate::worker::format_ms(self.analysis.elapsed_ms))
                                .size(12.0)
                                .color(self.palette.text),
                        );
                    });
                });
            }
            // class counts
            let mut counts = std::collections::BTreeMap::<&str, (u32, u32)>::new();
            for (i, q) in self.analysis.classes.iter().enumerate() {
                if let Some(q) = q {
                    let mover_white =
                        self.analysis.game.positions[i].side_to_move() == Color::White;
                    let e = counts.entry(q.class.label()).or_insert((0, 0));
                    if mover_white {
                        e.0 += 1;
                    } else {
                        e.1 += 1;
                    }
                }
            }
            if !counts.is_empty() {
                ui.add_space(6.0);
                crate::theme::divider(ui, self.palette);
                ui.add_space(6.0);
                for (label, (w, b)) in &counts {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(*label)
                                .size(11.0)
                                .color(self.palette.text_dim),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{w}/{b}"))
                                    .size(11.0)
                                    .color(self.palette.text_faint),
                            );
                        });
                    });
                }
            }
        });
    }

    fn analysis_moves_card(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("MOVES")
                        .size(10.0)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let acc = match self.analysis.game.position().side_to_move() {
                        Color::White => self.analysis.acc_black,
                        Color::Black => self.analysis.acc_white,
                    };
                    if let Some(acc) = acc {
                        ui.label(
                            RichText::new(format!("Black {acc:.1}%"))
                                .size(10.5)
                                .color(self.palette.text_dim),
                        );
                    }
                    if let Some(acc) = self.analysis.acc_white {
                        ui.label(
                            RichText::new(format!("White {acc:.1}%"))
                                .size(10.5)
                                .color(self.palette.text_dim),
                        );
                    }
                });
            });
            ui.add_space(4.0);
            let moves = self.analysis.game.moves.clone();
            let classes = self.analysis.classes.clone();
            let cursor = self.analysis.game.cursor;
            if moves.is_empty() {
                crate::theme::empty_state(
                    ui,
                    self.palette,
                    "No moves to analyse",
                    "Load a game or play moves on the board.",
                );
                return;
            }
            egui::Grid::new("analysis_moves")
                .num_columns(4)
                .spacing(Vec2::new(6.0, 3.0))
                .show(ui, |ui| {
                    let mut index = 0;
                    while index < moves.len() {
                        ui.label(
                            RichText::new(format!("{}.", index / 2 + 1))
                                .size(11.0)
                                .color(self.palette.text_faint),
                        );
                        for _ in 0..2 {
                            if index >= moves.len() {
                                break;
                            }
                            let selected = cursor == index + 1;
                            let mut text =
                                RichText::new(&moves[index].san)
                                    .size(12.0)
                                    .color(if selected {
                                        self.palette.gold
                                    } else {
                                        self.palette.text
                                    });
                            if let Some(Some(q)) = classes.get(index) {
                                let c = crate::theme::class_color(self.palette, q.class);
                                text = text.color(if selected { self.palette.gold } else { c });
                            }
                            if ui
                                .add(
                                    egui::Button::new(text)
                                        .frame(selected)
                                        .min_size(Vec2::new(58.0, 20.0)),
                                )
                                .clicked()
                            {
                                self.analysis.game.goto(index + 1);
                            }
                            if let Some(Some(q)) = classes.get(index) {
                                let c = crate::theme::class_color(self.palette, q.class);
                                ui.label(RichText::new(q.class.glyph()).size(12.0).color(c))
                                    .on_hover_text(match q.class {
                                        MoveClass::Brilliant => {
                                            "Best move with a real material sacrifice."
                                        }
                                        MoveClass::Best => "Engine's first choice.",
                                        MoveClass::Excellent => "Nearly as good as the best move.",
                                        MoveClass::Good => {
                                            "Reasonable, small win-probability drop."
                                        }
                                        MoveClass::Book => "Known opening move.",
                                        MoveClass::Inaccuracy => {
                                            "A noticeable improvement was available."
                                        }
                                        MoveClass::Mistake => {
                                            "A serious improvement was available."
                                        }
                                        MoveClass::Blunder => "Large loss of winning chances.",
                                        MoveClass::MissedWin => "A winning position was let slip.",
                                    });
                            } else {
                                ui.label(" ");
                            }
                            index += 1;
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(4.0);
        });
    }

    fn start_analysis(&mut self) {
        let fens: Vec<String> = self
            .analysis
            .game
            .positions
            .iter()
            .map(|p| p.to_fen())
            .collect();
        if fens.is_empty() {
            return;
        }
        let id = self.request_id();
        self.analysis.running = Some(id);
        self.analysis.progress = Some((0, fens.len()));
        self.analysis.points = vec![None; fens.len()];
        self.analysis.classes = vec![None; self.analysis.game.moves.len()];
        self.analysis.error = None;
        self.engine.cancel_current();
        self.engine.send(Request::AnalyseGame {
            id,
            fens,
            use_stockfish: self.analysis.use_stockfish && self.use_stockfish(),
            depth: self.analysis.depth,
            movetime_ms: self.analysis.movetime_ms,
        });
    }
}

fn white_win_percent(eval: Eval, side: Color) -> f64 {
    let stm = eval.win_percent();
    match side {
        Color::White => stm,
        Color::Black => 100.0 - stm,
    }
}

fn count_moves_by_side(game: &crate::game::Game) -> (usize, usize) {
    let mut w = 0;
    let mut b = 0;
    for (i, _) in game.moves.iter().enumerate() {
        if game.positions[i].side_to_move() == Color::White {
            w += 1;
        } else {
            b += 1;
        }
    }
    (w, b)
}

fn plural_word(n: usize, singular: &str, plural_form: &str) -> String {
    if n == 1 {
        singular.to_string()
    } else {
        plural_form.to_string()
    }
}

fn truncate_name(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn pv_san(position: &Position, pv: &[String]) -> Option<String> {
    let mut pos = position.clone();
    let mut parts = Vec::new();
    for uci in pv.iter().take(12) {
        let Ok(mv) = pos.parse_uci(uci) else { break };
        parts.push(pos.san(mv));
        pos.make_move(mv);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess_core::analysis::{assess_move, Eval};

    fn quality(before: i32, after: i32, best: bool) -> Option<MoveQuality> {
        Some(assess_move(
            Eval::Cp(before),
            Eval::Cp(after),
            best,
            false,
            None,
        ))
    }

    #[test]
    fn mistake_plies_only_picks_the_flagged_side() {
        let state = AnalysisState::with_classes(
            "1. e4 e5 2. Nf3 Nc6",
            vec![
                quality(20, 20, true),    // White: best
                quality(20, -600, false), // Black: blunder
                quality(20, 20, true),    // White: best
                quality(20, 20, true),    // Black: best
            ],
        );
        assert_eq!(state.mistake_plies(Color::White), Vec::<usize>::new());
        assert_eq!(state.mistake_plies(Color::Black), vec![1]);
    }

    #[test]
    fn practise_ignores_unscanned_moves() {
        let state = AnalysisState::with_classes(
            "1. e4 e5 2. Nf3 Nc6",
            vec![None, None, None, None],
        );
        assert!(state.mistake_plies(Color::White).is_empty());
        assert!(state.mistake_plies(Color::Black).is_empty());
    }
}

fn example_pgn() -> String {
    "[Event \"Cleopatra example\"]\n[Site \"Local\"]\n[Date \"2026.12.06\"]\n[White \"Morphy\"]\n[Black \"Duke of Brunswick and Count Isouard\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Nf3 d6 3. d4 Bg4 4. dxe5 Bxf3 5. Qxf3 dxe5 6. Bc4 Nf6 7. Qb3 Qe7 8. Nc3 c6 9. Bg5 b5 10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O Rd8 13. Rxd7 Rxd7 14. Rd1 Qe6 15. Bxd7+ Nxd7 16. Qb8+ Nxb8 17. Rd8# 1-0\n"
        .to_string()
}
