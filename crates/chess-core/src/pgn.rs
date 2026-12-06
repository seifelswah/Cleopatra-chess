//! PGN import and export.
//!
//! The parser intentionally handles the messy reality of exported PGNs:
//! comments, nested variations, NAGs, clock annotations, `1.e4` without a
//! space, `0-0` castling, and multi-game files. Variants other than standard
//! chess are rejected rather than silently mis-parsed.

use crate::position::Position;
use crate::types::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// One parsed PGN game.
#[derive(Clone, Debug, Default)]
pub struct PgnGame {
    pub tags: BTreeMap<String, String>,
    pub start_fen: Option<String>,
    pub moves: Vec<Move>,
    pub result: Option<GameResult>,
}

impl PgnGame {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tag(&self, key: &str) -> Option<&str> {
        self.tags.get(key).map(String::as_str)
    }

    pub fn start_position(&self) -> Result<Position, ChessError> {
        match &self.start_fen {
            Some(fen) => Position::from_fen(fen),
            None => Ok(Position::startpos()),
        }
    }

    pub fn moves_uci(&self) -> Vec<String> {
        self.moves.iter().map(|m| m.to_uci()).collect()
    }

    pub fn san_moves(&self) -> Result<Vec<String>, ChessError> {
        let mut pos = self.start_position()?;
        let mut out = Vec::with_capacity(self.moves.len());
        for mv in &self.moves {
            if !pos.is_legal(*mv) {
                return Err(ChessError::IllegalMove(mv.to_uci()));
            }
            out.push(pos.san(*mv));
            pos.make_move(*mv);
        }
        Ok(out)
    }

    /// Render the game as a standards-compliant PGN string.
    pub fn to_pgn(&self) -> String {
        let mut tags = self.tags.clone();
        tags.entry("Event".into())
            .or_insert_with(|| "Cleopatra Chess game".into());
        tags.entry("Site".into()).or_insert_with(|| "Cleopatra Chess".into());
        tags.entry("Date".into()).or_insert_with(|| "????.??.??".into());
        tags.entry("Round".into()).or_insert_with(|| "-".into());
        tags.entry("White".into()).or_insert_with(|| "White".into());
        tags.entry("Black".into()).or_insert_with(|| "Black".into());
        let result = self
            .result
            .map(GameResult::as_pgn)
            .or_else(|| self.tags.get("Result").map(String::as_str))
            .unwrap_or("*");
        tags.insert("Result".into(), result.to_string());
        if let Some(fen) = &self.start_fen {
            tags.insert("SetUp".into(), "1".into());
            tags.insert("FEN".into(), fen.clone());
        }

        let mut out = String::new();
        for (key, value) in &tags {
            if key == "SetUp" || key == "FEN" {
                continue;
            }
            let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
            let _ = writeln!(out, "[{key} \"{escaped}\"]");
        }
        if let Some(fen) = &self.start_fen {
            let _ = writeln!(out, "[SetUp \"1\"]");
            let escaped = fen.replace('\\', "\\\\").replace('"', "\\\"");
            let _ = writeln!(out, "[FEN \"{escaped}\"]");
        }
        out.push('\n');

        let Ok(mut pos) = self.start_position() else {
            let _ = writeln!(out, "{result}");
            return out;
        };
        let mut line_len = 0usize;
        for mv in &self.moves {
            if !pos.is_legal(*mv) {
                break;
            }
            let san = pos.san(*mv);
            let number = pos.fullmove_number();
            let prefix = if pos.side_to_move() == Color::White {
                format!("{number}. ")
            } else if out.ends_with("\n\n") || out.ends_with("\n") && out.trim_end().is_empty() {
                format!("{number}... ")
            } else {
                String::new()
            };
            let token = format!("{prefix}{san}");
            if line_len + token.len() + 1 > 80 && line_len > 0 {
                out.push('\n');
                line_len = 0;
            }
            if line_len > 0 {
                out.push(' ');
                line_len += 1;
            }
            out.push_str(&token);
            line_len += token.len();
            pos.make_move(*mv);
        }
        if !self.moves.is_empty() {
            if line_len + result.len() + 1 > 80 {
                out.push('\n');
            } else if line_len > 0 {
                out.push(' ');
            }
        }
        out.push_str(result);
        out.push('\n');
        out
    }
}

/// Parse exactly one game.
pub fn parse_pgn(text: &str) -> Result<PgnGame, ChessError> {
    let mut games = parse_pgn_games(text)?;
    match games.len() {
        0 => Err(ChessError::InvalidPgn("no games found".into())),
        1 => Ok(games.remove(0)),
        _ => Err(ChessError::InvalidPgn(
            "expected one game, found several".into(),
        )),
    }
}

/// Parse a single- or multi-game PGN file.
pub fn parse_pgn_games(text: &str) -> Result<Vec<PgnGame>, ChessError> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut blocks: Vec<(Vec<String>, String)> = Vec::new();
    let mut tags: Vec<String> = Vec::new();
    let mut movetext = String::new();

    let flush = |tags: &mut Vec<String>, movetext: &mut String, blocks: &mut Vec<(Vec<String>, String)>| {
        if !tags.is_empty() || !movetext.trim().is_empty() {
            blocks.push((std::mem::take(tags), std::mem::take(movetext)));
        }
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if !movetext.trim().is_empty() && !tags.is_empty() {
                flush(&mut tags, &mut movetext, &mut blocks);
            }
            tags.push(trimmed.to_string());
        } else if trimmed.starts_with('%') {
            // PGN escape line: ignore.
        } else {
            movetext.push_str(line);
            movetext.push('\n');
        }
    }
    flush(&mut tags, &mut movetext, &mut blocks);

    let mut games = Vec::with_capacity(blocks.len());
    for (raw_tags, raw_movetext) in blocks {
        if raw_tags.is_empty() && raw_movetext.trim().is_empty() {
            continue;
        }
        let mut game = PgnGame::new();
        for raw in raw_tags {
            if let Some((key, value)) = parse_tag(&raw) {
                game.tags.insert(key, value);
            }
        }
        let variant = game
            .tag("Variant")
            .or_else(|| game.tag("variant"))
            .unwrap_or("Standard");
        if !matches!(
            variant.to_ascii_lowercase().as_str(),
            "standard" | "chess" | "from position" | "classical"
        ) {
            return Err(ChessError::UnsupportedVariant(variant.to_string()));
        }
        let fen = game
            .tag("FEN")
            .or_else(|| game.tag("fen"))
            .map(str::to_string);
        game.start_fen = fen;

        let mut pos = game.start_position()?;
        let cleaned = strip_comments_and_variations(&raw_movetext);
        let mut declared_result: Option<GameResult> = None;
        for token in cleaned.split_whitespace() {
            if let Some(result) = GameResult::parse(token) {
                declared_result = Some(result);
                break;
            }
            if token == "*" {
                break;
            }
            if token.starts_with('$') || token == "e.p." || token == "..." {
                continue;
            }
            let token = token.split('$').next().unwrap_or(token);
            let token = token.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
            if token.is_empty() {
                continue;
            }
            let mv = pos.parse_san(token).map_err(|_| {
                ChessError::InvalidPgn(format!(
                    "could not parse move '{token}' at move {}",
                    pos.fullmove_number()
                ))
            })?;
            game.moves.push(mv);
            pos.make_move(mv);
        }
        game.result = declared_result.or_else(|| {
            game.tags
                .get("Result")
                .and_then(|s| GameResult::parse(s))
        });
        if let Some(result) = game.result {
            game.tags
                .insert("Result".into(), result.as_pgn().to_string());
        }
        games.push(game);
    }
    Ok(games)
}

fn parse_tag(line: &str) -> Option<(String, String)> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let inner = inner.trim();
    let split = inner.find(char::is_whitespace)?;
    let key = inner[..split].to_string();
    let rest = inner[split..].trim();
    let value = rest.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    Some((key, out))
}

fn strip_comments_and_variations(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_comment = false;
    let mut in_line_comment = false;
    let mut variation_depth = 0i32;
    for c in input.chars() {
        if in_comment {
            if c == '}' {
                in_comment = false;
                out.push(' ');
            }
            continue;
        }
        if in_line_comment {
            if c == '\n' {
                in_line_comment = false;
                out.push('\n');
            }
            continue;
        }
        match c {
            '{' => {
                in_comment = true;
                out.push(' ');
            }
            ';' => {
                in_line_comment = true;
                out.push(' ');
            }
            '(' => {
                variation_depth += 1;
                out.push(' ');
            }
            ')' => {
                variation_depth = (variation_depth - 1).max(0);
                out.push(' ');
            }
            _ if variation_depth > 0 => {}
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_game() {
        let pgn = r#"[Event "Test"]
[Site "?"]
[Date "2026.12.06"]
[White "Alpha"]
[Black "Beta"]
[Result "1-0"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 1-0
"#;
        let game = parse_pgn(pgn).unwrap();
        assert_eq!(game.moves.len(), 10);
        assert_eq!(game.result, Some(GameResult::White));
        assert_eq!(game.tag("White"), Some("Alpha"));
        assert_eq!(game.moves[8].to_uci(), "e1g1");
    }

    #[test]
    fn handles_comments_variations_and_compact_numbers() {
        let pgn = r#"[Event "Messy"]
[Result "1/2-1/2"]

1.e4 {king pawn} e5 2.Nf3 (2.Bc4?! Nf6 (2...Bc5)) Nc6 ; a comment line
3.Bb5 a6 4.Ba4 Nf6 5.O-O Be7 1/2-1/2
"#;
        let game = parse_pgn(pgn).unwrap();
        assert_eq!(game.moves.len(), 10);
        assert_eq!(game.result, Some(GameResult::Draw));
        let sans = game.san_moves().unwrap();
        assert_eq!(sans[0], "e4");
        assert_eq!(sans[8], "O-O");
    }

    #[test]
    fn parses_multiple_games() {
        let pgn = r#"[Event "One"]
[Result "1-0"]

1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0

[Event "Two"]
[Result "0-1"]

1. d4 d5 2. c4 e6 0-1
"#;
        let games = parse_pgn_games(pgn).unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].moves.len(), 7);
        assert_eq!(games[1].moves.len(), 4);
    }

    #[test]
    fn roundtrips_pgn() {
        let pgn = "[Event \"R\"]\n[Site \"?\"]\n[Date \"2026.01.01\"]\n[Round \"-\"]\n[White \"W\"]\n[Black \"B\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7# 1-0\n";
        let game = parse_pgn(pgn).unwrap();
        let rendered = game.to_pgn();
        let reparsed = parse_pgn(&rendered).unwrap();
        assert_eq!(reparsed.moves, game.moves);
        assert_eq!(reparsed.result, Some(GameResult::White));
    }

    #[test]
    fn rejects_variants() {
        let pgn = "[Event \"V\"]\n[Variant \"Chess960\"]\n[Result \"*\"]\n\n1. e4 *\n";
        assert!(matches!(
            parse_pgn(pgn),
            Err(ChessError::UnsupportedVariant(_))
        ));
    }
}
