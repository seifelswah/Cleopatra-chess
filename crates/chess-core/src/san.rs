//! Standard Algebraic Notation generation and parsing.

use crate::position::Position;
use crate::types::*;

impl Position {
    /// Render a legal move as SAN, including check/mate suffix and
    /// disambiguation.
    pub fn san(&self, mv: Move) -> String {
        let mut out = self.san_base(mv);
        let mut child = self.clone();
        child.make_move(mv);
        if child.is_check() {
            if child.legal_moves().is_empty() {
                out.push('#');
            } else {
                out.push('+');
            }
        }
        out
    }

    fn san_base(&self, mv: Move) -> String {
        let mut out = String::with_capacity(8);
        if mv.is_castle() {
            if mv.to.file() == 6 {
                out.push_str("O-O");
            } else {
                out.push_str("O-O-O");
            }
            return out;
        }
        let Some(piece) = self.piece_at(mv.from) else {
            return mv.to_uci();
        };
        let capture = mv.is_capture();
        if piece.kind == PieceKind::Pawn {
            if capture {
                out.push(mv.from.file_char());
                out.push('x');
            }
            out.push_str(&mv.to.to_uci());
            if let Some(promo) = mv.promotion {
                out.push('=');
                out.push(promo.letter());
            }
            return out;
        }

        out.push(piece.kind.letter());

        // Disambiguation among other legal moves of the same kind to the
        // same destination.
        let others: Vec<Move> = self
            .legal_moves()
            .into_iter()
            .filter(|other| {
                other.from != mv.from
                    && other.to == mv.to
                    && self
                        .piece_at(other.from)
                        .is_some_and(|p| p.kind == piece.kind && p.color == piece.color)
            })
            .collect();
        if !others.is_empty() {
            let same_file = others.iter().any(|o| o.from.file() == mv.from.file());
            let same_rank = others.iter().any(|o| o.from.rank() == mv.from.rank());
            if !same_file {
                out.push(mv.from.file_char());
            } else if !same_rank {
                out.push(mv.from.rank_char());
            } else {
                out.push(mv.from.file_char());
                out.push(mv.from.rank_char());
            }
        }
        if capture {
            out.push('x');
        }
        out.push_str(&mv.to.to_uci());
        out
    }

    /// Parse SAN against the current position. Tolerates annotations,
    /// check/mate suffixes, `0-0` castling, and `e8Q` style promotions.
    pub fn parse_san(&self, text: &str) -> Result<Move, ChessError> {
        let mut clean: String = text.trim().to_string();
        // Strip annotations / check symbols in any order at the end.
        loop {
            let before = clean.len();
            clean = clean
                .trim_end_matches(|c: char| matches!(c, '+' | '#' | '!' | '?' | ' '))
                .to_string();
            if clean.ends_with("e.p.") {
                clean.truncate(clean.len() - 4);
            }
            if clean.len() == before {
                break;
            }
        }
        if clean.is_empty() {
            return Err(ChessError::InvalidSan(text.to_string()));
        }
        let normalized = clean
            .replace('0', "O")
            .replace('=', "")
            .replace(' ', "");
        if normalized == "O-O" || normalized == "O-O-O" {
            let want_file = if normalized == "O-O" { 6 } else { 2 };
            return self
                .legal_moves()
                .into_iter()
                .find(|mv| mv.is_castle() && mv.to.file() == want_file)
                .ok_or_else(|| ChessError::InvalidSan(text.to_string()));
        }

        for mv in self.legal_moves() {
            let candidate = self
                .san_base(mv)
                .replace('=', "")
                .replace(' ', "");
            if candidate == normalized {
                return Ok(mv);
            }
        }
        Err(ChessError::InvalidSan(text.to_string()))
    }

    /// Convert a sequence of legal moves into a space-separated SAN line.
    pub fn san_line(&self, moves: &[Move]) -> String {
        let mut pos = self.clone();
        let mut parts = Vec::with_capacity(moves.len());
        for mv in moves {
            if !pos.is_legal(*mv) {
                break;
            }
            parts.push(pos.san(*mv));
            pos.make_move(*mv);
        }
        parts.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_basic_san() {
        let mut pos = Position::startpos();
        let mv = pos.parse_uci("g1f3").unwrap();
        assert_eq!(pos.san(mv), "Nf3");
        pos.make_move(mv);
        let mv = pos.parse_uci("g8f6").unwrap();
        assert_eq!(pos.san(mv), "Nf6");
    }

    #[test]
    fn disambiguation() {
        // Two knights on d2 and f3 can both reach e4; only the f3 one also
        // shares a file with the other? This position is from standard tests.
        let fen = "7k/8/8/8/8/8/3N1N2/K7 w - - 0 1";
        let pos = Position::from_fen(fen).unwrap();
        let d2e4 = pos.parse_uci("d2e4").unwrap();
        let f2e4 = pos.parse_uci("f2e4").unwrap();
        assert_eq!(pos.san(d2e4), "Nde4");
        assert_eq!(pos.san(f2e4), "Nfe4");
        assert_eq!(pos.parse_san("Nde4").unwrap(), d2e4);
        assert_eq!(pos.parse_san("Nfe4").unwrap(), f2e4);
    }

    #[test]
    fn promotion_and_castling() {
        let pos = Position::from_fen("4k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        let mv = pos.parse_san("a8=Q+").unwrap();
        assert_eq!(mv.to_uci(), "a7a8q");
        assert_eq!(pos.san(mv), "a8=Q+");

        let pos = Position::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1").unwrap();
        let mv = pos.parse_san("O-O").unwrap();
        assert_eq!(mv.to_uci(), "e1g1");
        assert_eq!(pos.san(mv), "O-O");
    }

    #[test]
    fn en_passant_san() {
        let pos = Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2").unwrap();
        let mv = pos.parse_san("exd6").unwrap();
        assert_eq!(mv.to_uci(), "e5d6");
        assert!(mv.is_en_passant());
        assert_eq!(pos.san(mv), "exd6");
    }

    #[test]
    fn checkmate_suffix() {
        let pos = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1").unwrap();
        let mv = pos.parse_san("Qf8#").unwrap();
        assert_eq!(pos.san(mv), "Qf8#");
    }
}
