//! Evaluation for the Cleopatra Engine.
//!
//! This is an original, compact evaluation. It is deliberately explainable:
//! material, tapered piece placement, pawn structure, bishop pair, rook files,
//! a simple king shield, and a small optional style bias. It does not use
//! Stockfish NNUE or copied tables.

use chess_core::{Color, Piece, PieceKind, Position, Square};

pub const PAWN: i32 = 100;
pub const KNIGHT: i32 = 320;
pub const BISHOP: i32 = 330;
pub const ROOK: i32 = 500;
pub const QUEEN: i32 = 900;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Balanced,
    Solid,
    Aggressive,
}

fn material(kind: PieceKind) -> i32 {
    match kind {
        PieceKind::Pawn => PAWN,
        PieceKind::Knight => KNIGHT,
        PieceKind::Bishop => BISHOP,
        PieceKind::Rook => ROOK,
        PieceKind::Queen => QUEEN,
        PieceKind::King => 0,
    }
}

/// Tapered piece-square bonus (midgame, endgame), from the piece's colour's
/// point of view. Values are small and original.
fn pst(kind: PieceKind, color: Color, sq: Square) -> (i32, i32) {
    let file = sq.file() as i32;
    let rank = if color == Color::White {
        sq.rank() as i32
    } else {
        7 - sq.rank() as i32
    };
    let center = (file - 3).abs() + (rank - 3).abs();
    match kind {
        PieceKind::Pawn => {
            let central = match file {
                3 | 4 => 12,
                2 | 5 => 6,
                _ => 0,
            };
            (
                rank * 7 + central + if rank == 6 { 22 } else { 0 },
                rank * 11 + central + if rank >= 6 { 20 } else { 0 },
            )
        }
        PieceKind::Knight => (
            18 - 4 * center + if rank >= 2 { 8 } else { 0 },
            14 - 3 * center + if rank >= 2 { 6 } else { 0 },
        ),
        PieceKind::Bishop => {
            let diagonal = if file == rank || file + rank == 7 {
                8
            } else {
                0
            };
            (10 - 2 * center + diagonal, 8 - center + diagonal)
        }
        PieceKind::Rook => {
            let seventh = if rank == 6 { 18 } else { 0 };
            (2 + seventh, 6 + seventh / 2)
        }
        PieceKind::Queen => (
            4 - center + if rank == 6 { 8 } else { 0 },
            6 - center,
        ),
        PieceKind::King => {
            let mg = if rank == 0 {
                match file {
                    6 | 2 => 20,
                    4 => 2,
                    5 | 1 => 0,
                    _ => -10,
                }
            } else if rank == 1 {
                -14
            } else {
                -22 - 3 * center
            };
            (mg, 20 - 3 * center)
        }
    }
}

fn side_eval(pos: &Position, color: Color, style: Style, phase: i32) -> i32 {
    let board = pos.board();
    let enemy = color.opposite();
    let mut material_score = 0;
    let mut mg = 0;
    let mut eg = 0;
    let mut bishops = 0;
    let mut own_file_pawns = [0i32; 8];
    let mut enemy_file_pawns = [0i32; 8];
    let mut pawns: Vec<Square> = Vec::with_capacity(8);

    for (index, slot) in board.iter().enumerate() {
        let Some(piece) = slot else { continue };
        let sq = Square(index as u8);
        match piece.kind {
            PieceKind::Pawn => {
                if piece.color == color {
                    own_file_pawns[sq.file() as usize] += 1;
                    pawns.push(sq);
                } else {
                    enemy_file_pawns[sq.file() as usize] += 1;
                }
            }
            PieceKind::Bishop => {
                if piece.color == color {
                    bishops += 1;
                }
            }
            _ => {}
        }
        if piece.color == color {
            material_score += material(piece.kind);
            let (m, e) = pst(piece.kind, color, sq);
            mg += m;
            eg += e;
        }
    }

    let mut score = material_score + (mg * (24 - phase) + eg * phase) / 24;

    // Central occupation and development. Without this the tapered PST gives
    // exactly the same score to `e4` and `a4` (the central-file bonus exists
    // before and after the push), and the search then picks an arbitrary
    // equal move. This term is a small, documented preference for natural
    // development, not a change in material values.
    let mut central = 0;
    let mut developed = 0;
    for (index, slot) in board.iter().enumerate() {
        let Some(piece) = slot else { continue };
        if piece.color != color {
            continue;
        }
        let sq = Square(index as u8);
        let rel = if color == Color::White {
            sq.rank()
        } else {
            7 - sq.rank()
        };
        let file = sq.file();
        match piece.kind {
            PieceKind::Pawn if (2..=5).contains(&file) && (2..=4).contains(&rel) => {
                central += if (3..=4).contains(&file) && (3..=4).contains(&rel) {
                    14
                } else {
                    5
                };
            }
            PieceKind::Knight | PieceKind::Bishop if (1..=4).contains(&rel) => {
                developed += 6;
            }
            _ => {}
        }
    }
    score += central + developed;

    // Pawn structure: doubled, isolated, passed.
    for sq in &pawns {
        let file = sq.file() as usize;
        let rank = sq.rank();
        let relative_rank = if color == Color::White { rank } else { 7 - rank };
        if own_file_pawns[file] > 1 {
            score -= 12;
        }
        let left = file.checked_sub(1).map(|f| own_file_pawns[f]).unwrap_or(0);
        let right = own_file_pawns.get(file + 1).copied().unwrap_or(0);
        if left == 0 && right == 0 {
            score -= 14;
        }
        let mut passed = true;
        for f in file.saturating_sub(1)..=(file + 1).min(7) {
            if enemy_file_pawns[f] == 0 {
                continue;
            }
            for (index, slot) in board.iter().enumerate() {
                let Some(p) = slot else { continue };
                if p.color != enemy || p.kind != PieceKind::Pawn {
                    continue;
                }
                let esq = Square(index as u8);
                if esq.file() as usize != f {
                    continue;
                }
                // Compare in absolute board coordinates: a white pawn is
                // blocked by an enemy pawn on a higher rank, a black pawn by
                // one on a lower rank. (Converting the enemy pawn into our own
                // relative frame is the classic off-by-frame bug.)
                let blocks = if color == Color::White {
                    esq.rank() > sq.rank()
                } else {
                    esq.rank() < sq.rank()
                };
                if blocks {
                    passed = false;
                    break;
                }
            }
            if !passed {
                break;
            }
        }
        if passed {
            let base = match relative_rank {
                0 | 1 => 0,
                2 => 4,
                3 => 8,
                4 => 22,
                5 => 45,
                6 => 88,
                _ => 0,
            };
            // Passed pawns matter far more with few pieces on the board.
            score += base * (8 + (24 - phase)) / 32;
        }
    }

    if bishops >= 2 {
        score += 24;
    }

    // Rooks on open / semi-open files.
    for (index, slot) in board.iter().enumerate() {
        let Some(piece) = slot else { continue };
        if piece.color != color || piece.kind != PieceKind::Rook {
            continue;
        }
        let file = index % 8;
        if own_file_pawns[file] == 0 && enemy_file_pawns[file] == 0 {
            score += 18;
        } else if own_file_pawns[file] == 0 {
            score += 8;
        }
    }

    // King shield only after castling. At the start position the king on e1
    // must be free to move the central pawns, so penalising that would push
    // the engine towards pointless rook-pawn moves.
    let king = pos.king_square(color);
    let back_rank = if color == Color::White { 0 } else { 7 };
    let castled = king.rank() == back_rank && matches!(king.file(), 1 | 2 | 6);
    if castled {
        let direction: i32 = if color == Color::White { 1 } else { -1 };
        let shield_rank = (king.rank() as i32 + direction) as u8;
        let mut shield = 0;
        for file in king.file().saturating_sub(1)..=(king.file() + 1).min(7) {
            if let Some(sq) = Square::new(file, shield_rank) {
                if board[sq.index()] == Some(Piece::new(color, PieceKind::Pawn)) {
                    shield += 6;
                } else {
                    shield -= 4;
                }
            }
        }
        // Shelter matters mostly with heavy pieces on the board.
        score += shield * (24 - phase) / 24;
    }

    // Style is a small, documented bias.
    match style {
        Style::Balanced => {}
        Style::Aggressive => {
            let mut advanced = 0;
            for (index, slot) in board.iter().enumerate() {
                let Some(piece) = slot else { continue };
                if piece.color != color
                    || matches!(piece.kind, PieceKind::Pawn | PieceKind::King)
                {
                    continue;
                }
                let sq = Square(index as u8);
                let relative = if color == Color::White {
                    sq.rank()
                } else {
                    7 - sq.rank()
                };
                if relative >= 4 {
                    advanced += 1;
                }
            }
            score += advanced * 7;
        }
        Style::Solid => {
            if !pawns.is_empty() {
                let safe = pawns
                    .iter()
                    .filter(|sq| {
                        let r = if color == Color::White {
                            sq.rank()
                        } else {
                            7 - sq.rank()
                        };
                        r <= 3
                    })
                    .count() as i32;
                score += (safe * 12) / pawns.len() as i32;
            }
            if bishops >= 2 {
                score += 8;
            }
        }
    }

    score
}

/// Static evaluation in centipawns from the side to move's perspective.
pub fn evaluate(pos: &Position, style: Style) -> i32 {
    let phase = pos
        .board()
        .iter()
        .flatten()
        .map(|p| match p.kind {
            PieceKind::Knight | PieceKind::Bishop => 1,
            PieceKind::Rook => 2,
            PieceKind::Queen => 4,
            _ => 0,
        })
        .sum::<i32>()
        .min(24);
    let white = side_eval(pos, Color::White, style, phase);
    let black = side_eval(pos, Color::Black, style, phase);
    let mut score = white - black;
    score += 8; // tempo
    if pos.side_to_move() == Color::Black {
        score = -score;
    }
    score
}

/// Material balance from White's perspective (used by the UI and analysis).
pub fn material_balance(pos: &Position) -> i32 {
    pos.material(Color::White) - pos.material(Color::Black)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_position_is_balanced() {
        let score = evaluate(&Position::startpos(), Style::Balanced);
        assert!(score.abs() <= 12, "start eval {score}");
    }

    #[test]
    fn material_matters() {
        let pos = Position::from_fen("4k3/8/8/8/8/8/8/3QK3 w - - 0 1").unwrap();
        assert!(evaluate(&pos, Style::Balanced) > 800);
        let black = Position::from_fen("3qk3/8/8/8/8/8/8/4K3 b - - 0 1").unwrap();
        assert!(evaluate(&black, Style::Balanced) > 800);
    }

    #[test]
    fn passed_pawns_are_worth_more() {
        let advanced = Position::from_fen("4k3/8/4P3/8/8/8/8/4K3 w - - 0 1").unwrap();
        let back = Position::from_fen("4k3/8/8/8/8/4P3/8/4K3 w - - 0 1").unwrap();
        assert!(evaluate(&advanced, Style::Balanced) > evaluate(&back, Style::Balanced) + 50);
    }
}

