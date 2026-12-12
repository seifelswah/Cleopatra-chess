//! Game state shared by every page: a list of positions (one per ply), the
//! moves that produced them, and a browsing cursor.

use chess_core::{
    pgn::{parse_pgn_games, PgnGame},
    ChessError, Color, EndReason, GameResult, Move, Outcome, Position,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameSource {
    Local,
    Bot,
    Imported,
    Puzzle,
    Analysis,
    Online,
}

impl GameSource {
    pub fn label(self) -> &'static str {
        match self {
            GameSource::Local => "Local game",
            GameSource::Bot => "vs Bot",
            GameSource::Imported => "Imported",
            GameSource::Puzzle => "Puzzle",
            GameSource::Analysis => "Analysis",
            GameSource::Online => "Online",
        }
    }
}

#[derive(Clone)]
pub struct MoveEntry {
    pub mv: Move,
    pub san: String,
}

#[derive(Clone)]
pub struct GameHeaders {
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub event: String,
    pub date: String,
    pub source: GameSource,
    pub result_override: Option<GameResult>,
}

impl Default for GameHeaders {
    fn default() -> Self {
        Self {
            white: "White".into(),
            black: "Black".into(),
            white_elo: None,
            black_elo: None,
            event: "Cleopatra Chess".into(),
            date: chrono::Local::now().format("%Y.%m.%d").to_string(),
            source: GameSource::Local,
            result_override: None,
        }
    }
}

#[derive(Clone)]
pub struct Game {
    /// `positions[0]` is the starting position; `positions[i + 1]` follows
    /// `moves[i]`.
    pub positions: Vec<Position>,
    pub moves: Vec<MoveEntry>,
    pub headers: GameHeaders,
    pub cursor: usize,
}

impl Default for Game {
    fn default() -> Self {
        Self::new_standard("White", "Black", GameSource::Local)
    }
}

impl Game {
    pub fn new_standard(white: &str, black: &str, source: GameSource) -> Self {
        let mut headers = GameHeaders::default();
        headers.white = white.to_string();
        headers.black = black.to_string();
        headers.source = source;
        Self {
            positions: vec![Position::startpos()],
            moves: Vec::new(),
            headers,
            cursor: 0,
        }
    }

    pub fn from_position(pos: Position, source: GameSource) -> Self {
        let headers = GameHeaders {
            source,
            ..Default::default()
        };
        Self {
            positions: vec![pos],
            moves: Vec::new(),
            headers,
            cursor: 0,
        }
    }

    pub fn from_fen(fen: &str, source: GameSource) -> Result<Self, ChessError> {
        let pos = Position::from_fen(fen)?;
        Ok(Self::from_position(pos, source))
    }

    pub fn from_pgn(text: &str, source: GameSource) -> Result<Self, ChessError> {
        let mut games = parse_pgn_games(text)?;
        if games.is_empty() {
            return Err(ChessError::InvalidPgn("no games found".into()));
        }
        let pgn = games.remove(0);
        Self::from_parsed_pgn(&pgn, source)
    }

    pub fn from_parsed_pgn(pgn: &PgnGame, source: GameSource) -> Result<Self, ChessError> {
        let start = pgn.start_position()?;
        let mut headers = GameHeaders {
            white: pgn.tag("White").unwrap_or("White").to_string(),
            black: pgn.tag("Black").unwrap_or("Black").to_string(),
            white_elo: pgn.tag("WhiteElo").and_then(|s| s.parse().ok()),
            black_elo: pgn.tag("BlackElo").and_then(|s| s.parse().ok()),
            event: pgn.tag("Event").unwrap_or("Imported game").to_string(),
            date: pgn.tag("Date").unwrap_or("????.??.??").to_string(),
            source,
            result_override: pgn.result,
        };
        if headers.date == "????.??.??" {
            headers.date = chrono::Local::now().format("%Y.%m.%d").to_string();
        }
        let mut game = Self {
            positions: vec![start],
            moves: Vec::new(),
            headers,
            cursor: 0,
        };
        for mv in &pgn.moves {
            if game.position().is_legal(*mv) {
                game.push_move(*mv);
            } else {
                break;
            }
        }
        game.cursor = game.moves.len();
        Ok(game)
    }

    pub fn position(&self) -> &Position {
        &self.positions[self.cursor.min(self.positions.len() - 1)]
    }

    pub fn final_position(&self) -> &Position {
        &self.positions[self.positions.len() - 1]
    }

    pub fn start_position(&self) -> &Position {
        &self.positions[0]
    }

    pub fn is_at_end(&self) -> bool {
        self.cursor == self.moves.len()
    }

    /// The move that produced the current position, if any.
    pub fn last_move(&self) -> Option<Move> {
        if self.cursor == 0 {
            None
        } else {
            self.moves.get(self.cursor - 1).map(|m| m.mv)
        }
    }

    pub fn history_hashes(&self) -> Vec<u64> {
        self.positions[..self.cursor]
            .iter()
            .map(|p| p.hash())
            .collect()
    }

    /// Outcome of the position currently being viewed.
    pub fn outcome(&self) -> Option<Outcome> {
        let pos = self.position();
        pos.outcome_with_history(&self.history_hashes())
    }

    pub fn final_outcome(&self) -> Option<Outcome> {
        let pos = self.final_position();
        let hashes: Vec<u64> = self.positions[..self.positions.len() - 1]
            .iter()
            .map(|p| p.hash())
            .collect();
        pos.outcome_with_history(&hashes)
    }

    pub fn result(&self) -> Option<GameResult> {
        self.headers.result_override.or_else(|| {
            self.final_outcome()
                .map(|o| o.result)
                .or_else(|| self.outcome().map(|o| o.result))
        })
    }

    /// Append a legal move. Returns false if the game is being browsed or the
    /// move is illegal.
    pub fn play(&mut self, mv: Move) -> bool {
        if self.cursor != self.moves.len() {
            return false;
        }
        if !self.position().is_legal(mv) {
            return false;
        }
        self.push_move(mv);
        self.cursor = self.moves.len();
        true
    }

    pub fn play_uci(&mut self, uci: &str) -> Result<Move, ChessError> {
        let mv = self.position().parse_uci(uci)?;
        if self.play(mv) {
            Ok(mv)
        } else {
            Err(ChessError::IllegalMove(uci.to_string()))
        }
    }

    fn push_move(&mut self, mv: Move) {
        let pos = self.position().clone();
        let san = pos.san(mv);
        let mut next = pos;
        next.make_move(mv);
        self.moves.push(MoveEntry { mv, san });
        self.positions.push(next);
        self.cursor = self.moves.len();
    }

    pub fn goto(&mut self, index: usize) {
        self.cursor = index.min(self.moves.len());
    }

    pub fn first(&mut self) {
        self.cursor = 0;
    }

    pub fn last(&mut self) {
        self.cursor = self.moves.len();
    }

    pub fn back(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn forward(&mut self) {
        if self.cursor < self.moves.len() {
            self.cursor += 1;
        }
    }

    /// Remove the last move and return to its predecessor.
    pub fn undo(&mut self) -> bool {
        if self.moves.is_empty() {
            return false;
        }
        if self.cursor != self.moves.len() {
            self.last();
        }
        self.positions.pop();
        self.moves.pop();
        self.cursor = self.moves.len();
        true
    }

    pub fn uci_moves(&self) -> Vec<String> {
        self.moves.iter().map(|m| m.mv.to_uci()).collect()
    }

    pub fn san_moves(&self) -> Vec<String> {
        self.moves.iter().map(|m| m.san.clone()).collect()
    }

    pub fn pgn(&self) -> String {
        let mut pgn = PgnGame::new();
        let start_fen = self.positions[0].to_fen();
        if start_fen != Position::startpos().to_fen() {
            pgn.start_fen = Some(start_fen);
        }
        pgn.tags.insert("Event".into(), self.headers.event.clone());
        pgn.tags.insert("Date".into(), self.headers.date.clone());
        pgn.tags.insert("White".into(), self.headers.white.clone());
        pgn.tags.insert("Black".into(), self.headers.black.clone());
        if let Some(elo) = self.headers.white_elo {
            pgn.tags.insert("WhiteElo".into(), elo.to_string());
        }
        if let Some(elo) = self.headers.black_elo {
            pgn.tags.insert("BlackElo".into(), elo.to_string());
        }
        pgn.tags
            .insert("Source".into(), self.headers.source.label().to_string());
        pgn.result = self.result();
        pgn.moves = self.moves.iter().map(|m| m.mv).collect();
        pgn.to_pgn()
    }

    /// Short, honest status line for the current position.
    pub fn status(&self) -> String {
        if let Some(outcome) = self.outcome() {
            return outcome_text(outcome);
        }
        if self.cursor != self.moves.len() {
            format!("Reviewing move {} of {}", self.cursor, self.moves.len())
        } else if self.headers.result_override.is_some() {
            "Game over".to_string()
        } else {
            let side = if self.position().side_to_move() == Color::White {
                "White"
            } else {
                "Black"
            };
            format!("{side} to move")
        }
    }
}

pub fn outcome_text(outcome: Outcome) -> String {
    let result = match outcome.result {
        GameResult::White => "White wins",
        GameResult::Black => "Black wins",
        GameResult::Draw => "Draw",
    };
    let reason = match outcome.reason {
        EndReason::Checkmate => "checkmate",
        EndReason::Stalemate => "stalemate",
        EndReason::FiftyMoveRule => "fifty-move rule",
        EndReason::ThreefoldRepetition => "threefold repetition",
        EndReason::InsufficientMaterial => "insufficient material",
        EndReason::Timeout => "timeout",
        EndReason::Resignation => "resignation",
        EndReason::Agreement => "agreement",
        EndReason::Abandoned => "abandoned",
        EndReason::Unknown => "an unknown reason",
    };
    format!("{result} by {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_and_browses() {
        let mut game = Game::new_standard("A", "B", GameSource::Local);
        game.play_uci("e2e4").unwrap();
        game.play_uci("e7e5").unwrap();
        assert_eq!(game.moves.len(), 2);
        assert_eq!(game.moves[0].san, "e4");
        assert_eq!(game.cursor, 2);
        game.back();
        assert_eq!(game.position().to_fen(), game.positions[1].to_fen());
        game.last();
        assert!(game.is_at_end());
    }

    #[test]
    fn rejects_illegal_and_review_play() {
        let mut game = Game::new_standard("A", "B", GameSource::Local);
        assert!(game.play_uci("e2e5").is_err());
        game.play_uci("e2e4").unwrap();
        game.back();
        assert!(!game.play(game.position().legal_moves()[0]));
    }

    #[test]
    fn roundtrips_through_pgn() {
        let mut game = Game::new_standard("Alpha", "Beta", GameSource::Local);
        for uci in ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"] {
            game.play_uci(uci).unwrap();
        }
        let text = game.pgn();
        let loaded = Game::from_pgn(&text, GameSource::Imported).unwrap();
        assert_eq!(loaded.uci_moves(), game.uci_moves());
        assert_eq!(loaded.headers.white, "Alpha");
    }

    #[test]
    fn detects_checkmate() {
        let mut game = Game::new_standard("A", "B", GameSource::Local);
        for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
            game.play_uci(uci).unwrap();
        }
        let outcome = game.outcome().expect("mate");
        assert_eq!(outcome.result, GameResult::Black);
    }
}
