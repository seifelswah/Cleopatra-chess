//! ECO opening names and position classification.
//!
//! Data: <https://github.com/lichess-org/chess-openings> (CC0-1.0).
//! A position is classified by playing the game forward and remembering the
//! deepest named position. This handles transpositions naturally.

use crate::position::Position;
use crate::types::{ChessError, Move};
use std::collections::HashMap;
use std::sync::OnceLock;

const DATA: &[&str] = &[
    include_str!("../../../assets/data/a.tsv"),
    include_str!("../../../assets/data/b.tsv"),
    include_str!("../../../assets/data/c.tsv"),
    include_str!("../../../assets/data/d.tsv"),
    include_str!("../../../assets/data/e.tsv"),
];

#[derive(Clone, Debug)]
pub struct OpeningLine {
    pub eco: String,
    pub name: String,
    pub pgn: String,
    pub uci: Vec<String>,
    pub san: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct OpeningRef {
    pub eco: String,
    pub name: String,
}

pub struct OpeningBook {
    by_position: HashMap<u64, OpeningRef>,
    lines: Vec<OpeningLine>,
    skipped: usize,
}

impl OpeningBook {
    pub fn lines(&self) -> &[OpeningLine] {
        &self.lines
    }

    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// Classify a game from `start` plus a move list.
    pub fn identify(&self, start: &Position, moves: &[Move]) -> Option<OpeningRef> {
        let mut pos = start.clone();
        let mut found = None;
        for mv in moves {
            if !pos.is_legal(*mv) {
                break;
            }
            pos.make_move(*mv);
            if let Some(entry) = self.by_position.get(&pos.hash()) {
                found = Some(entry.clone());
            }
        }
        found
    }

    pub fn classify_position(&self, pos: &Position) -> Option<OpeningRef> {
        self.by_position.get(&pos.hash()).cloned()
    }
}

fn parse_book() -> OpeningBook {
    let mut by_position = HashMap::with_capacity(16_384);
    let mut lines = Vec::with_capacity(4_000);
    let mut skipped = 0;

    for file in DATA {
        for raw in file.lines() {
            let raw = raw.trim_end_matches('\r');
            if raw.is_empty() || raw.starts_with("eco\t") {
                continue;
            }
            let mut parts = raw.splitn(3, '\t');
            let (Some(eco), Some(name), Some(pgn)) = (parts.next(), parts.next(), parts.next())
            else {
                skipped += 1;
                continue;
            };
            let mut pos = Position::startpos();
            let mut uci = Vec::new();
            let mut san = Vec::new();
            let mut ok = true;
            for token in pgn.split_whitespace() {
                let token =
                    token.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
                if token.is_empty() || token == "..." {
                    continue;
                }
                match pos.parse_san(token) {
                    Ok(mv) => {
                        uci.push(mv.to_uci());
                        san.push(pos.san(mv));
                        pos.make_move(mv);
                    }
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok || uci.is_empty() {
                skipped += 1;
                continue;
            }
            by_position.entry(pos.hash()).or_insert_with(|| OpeningRef {
                eco: eco.to_string(),
                name: name.to_string(),
            });
            lines.push(OpeningLine {
                eco: eco.to_string(),
                name: name.to_string(),
                pgn: pgn.to_string(),
                uci,
                san,
            });
        }
    }

    OpeningBook {
        by_position,
        lines,
        skipped,
    }
}

pub fn book() -> &'static OpeningBook {
    static BOOK: OnceLock<OpeningBook> = OnceLock::new();
    BOOK.get_or_init(parse_book)
}

/// Convenience wrapper for a game starting from the standard position.
pub fn identify(moves: &[Move]) -> Option<OpeningRef> {
    book().identify(&Position::startpos(), moves)
}

/// Parse a UCI line into moves against the standard start position.
pub fn uci_line_to_moves(line: &[String]) -> Result<Vec<Move>, ChessError> {
    let mut pos = Position::startpos();
    let mut moves = Vec::with_capacity(line.len());
    for uci in line {
        let mv = pos.parse_uci(uci)?;
        pos.make_move(mv);
        moves.push(mv);
    }
    Ok(moves)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moves(sans: &[&str]) -> Vec<Move> {
        let mut pos = Position::startpos();
        let mut out = Vec::new();
        for san in sans {
            let mv = pos.parse_san(san).unwrap();
            pos.make_move(mv);
            out.push(mv);
        }
        out
    }

    #[test]
    fn dataset_loads_and_is_mostly_valid() {
        let b = book();
        assert!(b.lines().len() > 3_000, "only {} lines", b.lines().len());
        assert!(b.skipped() < b.lines().len() / 20);
    }

    #[test]
    fn identifies_main_openings() {
        let cases = [
            (
                vec!["e4", "e5", "Nf3", "Nc6", "Bc4"],
                "Italian Game",
            ),
            (
                vec!["e4", "e5", "Nf3", "Nc6", "Bb5"],
                "Ruy Lopez",
            ),
            (vec!["e4", "c5"], "Sicilian Defense"),
            (vec!["e4", "e6"], "French Defense"),
            (vec!["e4", "c6"], "Caro-Kann Defense"),
            (vec!["d4", "d5", "c4"], "Queen's Gambit"),
            (vec!["d4", "Nf6", "c4", "g6", "Nc3", "Bg7", "e4", "d6"], "King's Indian Defense"),
            (vec!["d4", "d5", "Bf4"], "London System"),
            (vec!["c4"], "English Opening"),
        ];
        for (line, expected) in cases {
            let found = identify(&moves(&line));
            let found = found.expect("opening not found");
            assert!(
                found.name.contains(expected),
                "expected {expected}, got {} ({})",
                found.name,
                found.eco
            );
        }
    }

    #[test]
    fn every_bundled_line_can_be_replayed() {
        for line in book().lines() {
            let mut pos = Position::startpos();
            for uci in &line.uci {
                let mv = pos
                    .parse_uci(uci)
                    .unwrap_or_else(|e| panic!("{}: {uci}: {e}", line.name));
                pos.make_move(mv);
            }
            assert!(!line.uci.is_empty());
        }
    }

    #[test]
    fn unknown_line_returns_none() {
        let pos = Position::startpos();
        let mut illegal = pos.legal_moves()[0];
        illegal.to = illegal.from;
        assert!(book().identify(&Position::startpos(), &[illegal]).is_none());
    }

    #[test]
    fn classifies_short_opening() {
        let found = identify(&moves(&["a3"])).expect("a3 should be in ECO data");
        assert!(!found.name.is_empty());
    }
}
