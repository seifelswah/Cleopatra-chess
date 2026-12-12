//! The chess board widget. Click-to-move only; every visual is optional so the
//! same widget serves play, analysis, puzzles, lessons and drills.

use chess_core::{Color, Move, Position, Square};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use std::cell::RefCell;
use std::collections::HashMap;

use crate::anim;
use crate::assets::{Assets, PieceSet};
use crate::theme::Palette;

/// How long the last-move piece travel takes (seconds).
const MOVE_SLIDE_SECS: f64 = 0.32;

// Start times of the last-move piece travels, keyed by (from, to).
thread_local! {
    static MOVE_SLIDE_STARTS: RefCell<HashMap<(u8, u8), f64>> = RefCell::new(HashMap::new());
}

/// Fetch (or record) the start time of the slide for a move.
fn slide_start(key: (u8, u8), now: f64) -> f64 {
    MOVE_SLIDE_STARTS.with(|m| {
        let mut map = m.borrow_mut();
        match map.get(&key) {
            Some(&start) => start,
            None => {
                map.insert(key, now);
                now
            }
        }
    })
}

pub struct BoardView<'a> {
    pub position: &'a Position,
    pub flipped: bool,
    pub selected: Option<Square>,
    pub legal: &'a [Move],
    pub last_move: Option<Move>,
    pub piece_set: PieceSet,
    pub palette: Palette,
    pub show_coordinates: bool,
    pub highlight_legal: bool,
    pub show_last_move: bool,
    pub show_check: bool,
    pub arrow: Option<Move>,
    pub interactive: bool,
}

/// Draw the board and return a clicked square (if any).
pub fn show(ui: &mut egui::Ui, assets: &Assets, view: BoardView<'_>) -> Option<Square> {
    // Size from the width only: inside a scrolling page the remaining height
    // depends on the scroll position, which would resize the board as you
    // scroll. Callers that need a specific square constrain the width.
    let side = ui.available_width().clamp(180.0, 760.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let painter = ui.painter_at(rect);
    let sq_size = rect.width() / 8.0;
    // egui clock, for the last-move slide.
    let now = ui.ctx().input(|i| i.time);

    painter.rect_filled(rect, egui::CornerRadius::same(3), view.palette.board_edge);

    for rank in 0..8u8 {
        for file in 0..8u8 {
            let sq = Square::new(file, rank).expect("valid square");
            let cell = square_rect(rect, sq, view.flipped, sq_size);
            let light = sq.is_light();
            let color = if light {
                view.palette.board_light
            } else {
                view.palette.board_dark
            };
            painter.rect_filled(cell, 0.0, color);

            if view.show_last_move {
                if let Some(mv) = view.last_move {
                    if mv.from == sq || mv.to == sq {
                        painter.rect_filled(cell, 0.0, view.palette.last_move);
                    }
                }
            }
            if view.selected == Some(sq) {
                painter.rect_filled(cell, 0.0, view.palette.highlight);
            }
        }
    }

    // Checked king.
    if view.show_check {
        let side = view.position.side_to_move();
        if view.position.in_check(side) {
            let king = view.position.king_square(side);
            let cell = square_rect(rect, king, view.flipped, sq_size);
            let center = cell.center();
            let radius = sq_size * 0.46;
            let steps = 28;
            let points: Vec<Pos2> = (0..steps)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / steps as f32;
                    center + Vec2::angled(a) * radius
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(
                points,
                view.palette.check,
                Stroke::NONE,
            ));
        }
    }

    // Legal move hints.
    if view.highlight_legal {
        if let Some(from) = view.selected {
            for mv in view.legal.iter().filter(|m| m.from == from) {
                let cell = square_rect(rect, mv.to, view.flipped, sq_size);
                if mv.is_capture() || view.position.piece_at(mv.to).is_some() {
                    painter.circle_stroke(
                        cell.center(),
                        sq_size * 0.42,
                        Stroke::new(sq_size * 0.07, view.palette.legal),
                    );
                } else {
                    painter.circle_filled(cell.center(), sq_size * 0.14, view.palette.legal);
                }
            }
        }
    }

    // Last-move slide: while the displayed last move is the most recent
    // change, the moved piece travels from its origin square to its
    // destination square.
    let slide = match view.last_move {
        Some(mv) => {
            let key = (mv.from.0, mv.to.0);
            let start = slide_start(key, now);
            let t = ((now - start) / MOVE_SLIDE_SECS).clamp(0.0, 1.0);
            Some((mv, anim::ease_slide(t as f32)))
        }
        None => None,
    };

    // Pieces.
    for rank in 0..8u8 {
        for file in 0..8u8 {
            let sq = Square::new(file, rank).expect("valid square");
            let Some(piece) = view.position.piece_at(sq) else {
                continue;
            };
            let cell = square_rect(rect, sq, view.flipped, sq_size);
            let pad = sq_size * 0.055;
            let target = cell.shrink(pad);
            // For the moved piece, draw it along the from -> to
            // interpolation instead of on its destination square.
            let (target, draw_center) = match &slide {
                Some((mv, eased)) if sq == mv.to => {
                    let from_center = square_rect(rect, mv.from, view.flipped, sq_size).center();
                    let to_center = cell.center();
                    let pos = from_center + (to_center - from_center) * *eased;
                    let shift = pos - target.center();
                    let min = Pos2::new(target.left() + shift.x, target.top() + shift.y);
                    let max = Pos2::new(target.right() + shift.x, target.bottom() + shift.y);
                    (Rect::from_min_max(min, max), pos)
                }
                _ => (target, cell.center()),
            };
            if let Some(texture) = assets.piece(view.piece_set, piece) {
                painter.image(
                    texture.id(),
                    target,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.text(
                    draw_center,
                    egui::Align2::CENTER_CENTER,
                    piece.kind.letter().to_string(),
                    egui::FontId::proportional(sq_size * 0.6),
                    if piece.color == Color::White {
                        Color32::WHITE
                    } else {
                        Color32::BLACK
                    },
                );
            }
        }
    }

    // Coordinates: inside the board, on the square itself, in the ink colour
    // that contrasts with that square so they stay readable and never sit on
    // top of a piece (pieces are inset from the square edge).
    if view.show_coordinates {
        let font = egui::FontId::proportional((sq_size * 0.17).clamp(8.0, 13.0));
        let bottom_rank = if view.flipped { 7 } else { 0 };
        let left_file = if view.flipped { 7 } else { 0 };
        for file in 0..8u8 {
            let sq = Square::new(file, bottom_rank).expect("valid square");
            let cell = square_rect(rect, sq, view.flipped, sq_size);
            let ink = if sq.is_light() {
                view.palette.board_dark.gamma_multiply(0.75)
            } else {
                view.palette.board_light.gamma_multiply(0.85)
            };
            painter.text(
                cell.right_bottom() + Vec2::new(-sq_size * 0.08, -sq_size * 0.04),
                egui::Align2::RIGHT_BOTTOM,
                (b'a' + file) as char,
                font.clone(),
                ink,
            );
        }
        for rank in 0..8u8 {
            let sq = Square::new(left_file, rank).expect("valid square");
            let cell = square_rect(rect, sq, view.flipped, sq_size);
            let ink = if sq.is_light() {
                view.palette.board_dark.gamma_multiply(0.75)
            } else {
                view.palette.board_light.gamma_multiply(0.85)
            };
            painter.text(
                cell.left_top() + Vec2::new(sq_size * 0.07, sq_size * 0.03),
                egui::Align2::LEFT_TOP,
                (rank + 1).to_string(),
                font.clone(),
                ink,
            );
        }
    }

    // Engine arrow.
    if let Some(mv) = view.arrow {
        let from = square_rect(rect, mv.from, view.flipped, sq_size).center();
        let to = square_rect(rect, mv.to, view.flipped, sq_size).center();
        let dir = to - from;
        if dir.length() > 1.0 {
            let unit = dir.normalized();
            let start = from + unit * sq_size * 0.28;
            let end = to - unit * sq_size * 0.30;
            let color = view.palette.gold.gamma_multiply(0.85);
            painter.line_segment([start, end], Stroke::new(sq_size * 0.10, color));
            let perp = Vec2::new(-unit.y, unit.x) * sq_size * 0.18;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    end + unit * sq_size * 0.10,
                    end - unit * sq_size * 0.04 + perp,
                    end - unit * sq_size * 0.04 - perp,
                ],
                color,
                Stroke::NONE,
            ));
        }
    }

    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        Stroke::new(1.0_f32, view.palette.border),
        egui::StrokeKind::Inside,
    );

    if view.interactive && response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if rect.contains(pos) {
                let col = ((pos.x - rect.min.x) / sq_size).floor().clamp(0.0, 7.0) as u8;
                let row = ((pos.y - rect.min.y) / sq_size).floor().clamp(0.0, 7.0) as u8;
                let file = if view.flipped { 7 - col } else { col };
                let rank = if view.flipped { row } else { 7 - row };
                return Square::new(file, rank);
            }
        }
    }
    None
}

pub fn square_rect(board: Rect, sq: Square, flipped: bool, sq_size: f32) -> Rect {
    let col = if flipped { 7 - sq.file() } else { sq.file() };
    let row = if flipped { sq.rank() } else { 7 - sq.rank() };
    let min = board.min + Vec2::new(col as f32 * sq_size, row as f32 * sq_size);
    Rect::from_min_size(min, Vec2::splat(sq_size))
}
