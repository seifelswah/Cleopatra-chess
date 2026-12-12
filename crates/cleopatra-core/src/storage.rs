//! Local storage: settings, saved games and puzzle progress in SQLite.
//!
//! Everything stays on the machine. There is no account and no telemetry.

use crate::assets::PieceSet;
use crate::game::Game;
use crate::theme::{BoardTheme, ThemeKind};
use chess_core::{Color, EndReason, GameResult};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("could not determine the data directory")]
    NoDataDir,
    #[error("could not create {path}: {source}")]
    CreateDir {
        path: String,
        source: std::io::Error,
    },
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("settings error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub username: String,
    pub theme: ThemeKind,
    pub board_theme: BoardTheme,
    pub piece_set: PieceSet,
    pub scale: f32,
    pub sound: bool,
    pub show_coordinates: bool,
    pub highlight_legal: bool,
    pub show_last_move: bool,
    pub stockfish_path: Option<String>,
    pub engine_threads: u32,
    pub engine_hash_mb: u32,
    pub prefer_stockfish: bool,
    pub online_server: String,
    /// Session token for the online server, replayed on every connection.
    pub online_token: String,
    /// Last known account name and rating, shown while offline.
    pub online_account: String,
    pub online_rating: u32,
    /// Lichess account mirrored on the profile page.
    pub lichess_username: String,
    /// Lichess OAuth token from "Sign in with Lichess". Long-lived and stored
    /// only on this machine; "Sign out" deletes it. Passwords are never stored.
    pub lichess_token: String,
    /// Chess.com username used for the public read-only API.
    pub chesscom_username: String,
    pub bot_level: String,
    pub bot_style: String,
    pub auto_analyze: bool,
    /// Bumped when the default board look changes, so an existing profile can
    /// pick the new piece set up once.
    pub look_version: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            username: "Player".to_string(),
            theme: ThemeKind::CleopatraGreen,
            board_theme: BoardTheme::Auto,
            piece_set: PieceSet::Classic,
            scale: 1.0,
            sound: true,
            show_coordinates: true,
            highlight_legal: true,
            show_last_move: true,
            stockfish_path: None,
            engine_threads: 1,
            engine_hash_mb: 64,
            prefer_stockfish: true,
            online_server: "ws://127.0.0.1:8080/ws".to_string(),
            online_token: String::new(),
            online_account: String::new(),
            online_rating: 0,
            lichess_username: String::new(),
            lichess_token: String::new(),
            chesscom_username: String::new(),
            bot_level: "Intermediate".to_string(),
            bot_style: "Balanced".to_string(),
            auto_analyze: true,
            look_version: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GameRecord {
    pub id: i64,
    pub white: String,
    pub black: String,
    pub result: Option<GameResult>,
    pub reason: Option<EndReason>,
    pub pgn: String,
    pub source: String,
    pub played_at: String,
    pub accuracy_white: Option<f64>,
    pub accuracy_black: Option<f64>,
    pub user_color: Option<Color>,
    /// Half-moves, when they were recorded (older rows have none).
    pub plies: Option<u32>,
    /// Ratings carried in the stored PGN headers (imported games).
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub games: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub puzzles_attempted: u32,
    pub puzzles_solved: u32,
    pub avg_accuracy: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct PuzzleProgress {
    pub attempts: u32,
    pub solved: bool,
}

pub struct Storage {
    conn: Connection,
    pub path: PathBuf,
}

impl Storage {
    /// Open (or create) the database at `dir/cleopatra.db`. The caller is
    /// responsible for resolving `dir` (e.g. via the `directories` crate on
    /// desktop or Tauri's app data dir on mobile).
    pub fn open_at(dir: &std::path::Path) -> Result<Self, StorageError> {
        std::fs::create_dir_all(dir).map_err(|source| StorageError::CreateDir {
            path: dir.display().to_string(),
            source,
        })?;
        let path = dir.join("cleopatra.db");
        let conn = Connection::open(&path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let storage = Self { conn, path };
        storage.migrate()?;
        Ok(storage)
    }

    /// A throwaway database used when the real data directory cannot be
    /// opened. The app keeps working for the session and says so in the UI.
    pub fn in_memory() -> Self {
        let conn = Connection::open_in_memory().expect("in-memory SQLite is always available");
        let storage = Self {
            conn,
            path: PathBuf::from(":memory:"),
        };
        let _ = storage.migrate();
        storage
    }

    fn migrate(&self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS games (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                white          TEXT NOT NULL,
                black          TEXT NOT NULL,
                result         TEXT,
                reason         TEXT,
                pgn            TEXT NOT NULL,
                source         TEXT NOT NULL,
                played_at      TEXT NOT NULL,
                accuracy_white REAL,
                accuracy_black REAL,
                user_color     TEXT,
                external_id    TEXT
            );
            CREATE TABLE IF NOT EXISTS puzzle_progress (
                puzzle_id  TEXT PRIMARY KEY,
                attempts   INTEGER NOT NULL DEFAULT 0,
                solved     INTEGER NOT NULL DEFAULT 0,
                last_seen  TEXT NOT NULL
            );
            "#,
        )?;

        // Older databases predate the deduplication column; add it once.
        if !self.has_column("games", "external_id")? {
            self.conn
                .execute("ALTER TABLE games ADD COLUMN external_id TEXT", [])?;
        }
        if !self.has_column("games", "plies")? {
            self.conn
                .execute("ALTER TABLE games ADD COLUMN plies INTEGER", [])?;
        }
        self.conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_games_external
             ON games(external_id) WHERE external_id IS NOT NULL",
            [],
        )?;
        Ok(())
    }

    fn has_column(&self, table: &str, column: &str) -> Result<bool, StorageError> {
        let mut stmt = self.conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(1)?;
            if name == column {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn load_settings(&self) -> Settings {
        let mut settings = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = 'app'", [], |row| {
                row.get::<_, String>(0)
            })
            .ok()
            .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
            .unwrap_or_default();
        // v1: the Classic piece set became the default board look.
        if settings.look_version < 1 {
            settings.piece_set = PieceSet::Classic;
            settings.look_version = 1;
            let _ = self.save_settings(&settings);
        }
        settings
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        let json = serde_json::to_string(settings)?;
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn save_game(
        &self,
        game: &Game,
        user_color: Option<Color>,
        accuracy_white: Option<f64>,
        accuracy_black: Option<f64>,
    ) -> Result<i64, StorageError> {
        self.insert_game(game, user_color, accuracy_white, accuracy_black, None)
    }

    /// Save an imported game unless the same external id (for example a
    /// Chess.com game URL) is already in the history. Returns `None` for a
    /// duplicate so callers can report an honest count.
    pub fn save_external_game(
        &self,
        game: &Game,
        user_color: Option<Color>,
        external_id: &str,
    ) -> Result<Option<i64>, StorageError> {
        let already: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM games WHERE external_id = ?1",
            params![external_id],
            |row| row.get(0),
        )?;
        if already > 0 {
            return Ok(None);
        }
        self.insert_game(game, user_color, None, None, Some(external_id))
            .map(Some)
    }

    fn insert_game(
        &self,
        game: &Game,
        user_color: Option<Color>,
        accuracy_white: Option<f64>,
        accuracy_black: Option<f64>,
        external_id: Option<&str>,
    ) -> Result<i64, StorageError> {
        let result = game.result().map(|r| r.as_pgn().to_string());
        let reason = game
            .final_outcome()
            .map(|o| reason_key(o.reason).to_string());
        self.conn.execute(
            "INSERT INTO games
             (white, black, result, reason, pgn, source, played_at, accuracy_white, accuracy_black, user_color, external_id, plies)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                game.headers.white,
                game.headers.black,
                result,
                reason,
                game.pgn(),
                game.headers.source.label(),
                chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                accuracy_white,
                accuracy_black,
                user_color.map(color_key),
                external_id,
                game.moves.len() as u32,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_games(&self, limit: u32) -> Result<Vec<GameRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, white, black, result, reason, pgn, source, played_at,
                    accuracy_white, accuracy_black, user_color, plies
             FROM games ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            let result: Option<String> = row.get(3)?;
            let reason: Option<String> = row.get(4)?;
            let user_color: Option<String> = row.get(10)?;
            let pgn: String = row.get(5)?;
            Ok(GameRecord {
                id: row.get(0)?,
                white: row.get(1)?,
                black: row.get(2)?,
                result: result.as_deref().and_then(GameResult::parse),
                reason: reason.as_deref().and_then(reason_from_key),
                plies: row.get::<_, Option<u32>>(11)?,
                white_elo: pgn_tag(&pgn, "WhiteElo"),
                black_elo: pgn_tag(&pgn, "BlackElo"),
                pgn,
                source: row.get(6)?,
                played_at: row.get(7)?,
                accuracy_white: row.get(8)?,
                accuracy_black: row.get(9)?,
                user_color: user_color.as_deref().and_then(color_from_key),
            })
        })?;
        let mut games = Vec::new();
        for row in rows {
            games.push(row?);
        }
        Ok(games)
    }

    /// Store the accuracies a game review produced, so the home stats and the
    /// history can show them without re-analysing.
    pub fn update_accuracy(
        &self,
        id: i64,
        accuracy_white: Option<f64>,
        accuracy_black: Option<f64>,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE games SET accuracy_white = ?1, accuracy_black = ?2 WHERE id = ?3",
            params![accuracy_white, accuracy_black, id],
        )?;
        Ok(())
    }

    pub fn delete_game(&self, id: i64) -> Result<(), StorageError> {
        self.conn
            .execute("DELETE FROM games WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn stats(&self) -> Stats {
        let mut stats = Stats::default();
        if let Ok(count) = self
            .conn
            .query_row("SELECT COUNT(*) FROM games", [], |r| r.get::<_, u32>(0))
        {
            stats.games = count;
        }
        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT result, user_color FROM games WHERE user_color IS NOT NULL")
        {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                ))
            }) {
                for row in rows.flatten() {
                    let Some(user) = row.1.as_deref().and_then(color_from_key) else {
                        continue;
                    };
                    match row.0.as_deref().and_then(GameResult::parse) {
                        Some(GameResult::Draw) => stats.draws += 1,
                        Some(GameResult::White) if user == Color::White => stats.wins += 1,
                        Some(GameResult::Black) if user == Color::Black => stats.wins += 1,
                        Some(_) => stats.losses += 1,
                        None => {}
                    }
                }
            }
        }
        if let Ok(avg) = self.conn.query_row(
            "SELECT AVG(COALESCE(accuracy_white, accuracy_black))
             FROM games WHERE accuracy_white IS NOT NULL OR accuracy_black IS NOT NULL",
            [],
            |r| r.get::<_, Option<f64>>(0),
        ) {
            stats.avg_accuracy = avg;
        }
        if let Ok((attempted, solved)) = self.conn.query_row(
            "SELECT COALESCE(SUM(attempts), 0), COALESCE(SUM(solved), 0) FROM puzzle_progress",
            [],
            |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u32>(1)?)),
        ) {
            stats.puzzles_attempted = attempted;
            stats.puzzles_solved = solved;
        }
        stats
    }

    pub fn puzzle_progress(&self, id: &str) -> PuzzleProgress {
        self.conn
            .query_row(
                "SELECT attempts, solved FROM puzzle_progress WHERE puzzle_id = ?1",
                params![id],
                |row| {
                    Ok(PuzzleProgress {
                        attempts: row.get(0)?,
                        solved: row.get::<_, i64>(1)? != 0,
                    })
                },
            )
            .unwrap_or_default()
    }

    pub fn record_puzzle(&self, id: &str, solved: bool) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO puzzle_progress (puzzle_id, attempts, solved, last_seen)
             VALUES (?1, 1, ?2, ?3)
             ON CONFLICT(puzzle_id) DO UPDATE SET
                 attempts = attempts + 1,
                 solved = MAX(solved, excluded.solved),
                 last_seen = excluded.last_seen",
            params![
                id,
                i64::from(solved),
                chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
            ],
        )?;
        Ok(())
    }
}

/// Pull an integer PGN tag out of a stored game without parsing the moves.
fn pgn_tag(pgn: &str, tag: &str) -> Option<u32> {
    let needle = format!("[{tag} \"");
    let start = pgn.find(&needle)? + needle.len();
    let rest = &pgn[start..];
    let end = rest.find('"')?;
    rest[..end].parse().ok()
}

fn color_key(color: Color) -> &'static str {
    match color {
        Color::White => "white",
        Color::Black => "black",
    }
}

fn color_from_key(key: &str) -> Option<Color> {
    match key {
        "white" => Some(Color::White),
        "black" => Some(Color::Black),
        _ => None,
    }
}

fn reason_key(reason: EndReason) -> &'static str {
    match reason {
        EndReason::Checkmate => "checkmate",
        EndReason::Stalemate => "stalemate",
        EndReason::FiftyMoveRule => "fifty_move",
        EndReason::ThreefoldRepetition => "threefold",
        EndReason::InsufficientMaterial => "insufficient_material",
        EndReason::Timeout => "timeout",
        EndReason::Resignation => "resignation",
        EndReason::Agreement => "agreement",
        EndReason::Abandoned => "abandoned",
        EndReason::Unknown => "unknown",
    }
}

fn reason_from_key(key: &str) -> Option<EndReason> {
    Some(match key {
        "checkmate" => EndReason::Checkmate,
        "stalemate" => EndReason::Stalemate,
        "fifty_move" => EndReason::FiftyMoveRule,
        "threefold" => EndReason::ThreefoldRepetition,
        "insufficient_material" => EndReason::InsufficientMaterial,
        "timeout" => EndReason::Timeout,
        "resignation" => EndReason::Resignation,
        "agreement" => EndReason::Agreement,
        "abandoned" => EndReason::Abandoned,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameSource;

    fn memory() -> Storage {
        let conn = Connection::open_in_memory().unwrap();
        let storage = Storage {
            conn,
            path: PathBuf::from(":memory:"),
        };
        storage.migrate().unwrap();
        storage
    }

    #[test]
    fn settings_roundtrip() {
        let storage = memory();
        let mut settings = Settings::default();
        settings.username = "Nefertiti".into();
        settings.engine_threads = 4;
        settings.board_theme = BoardTheme::Walnut;
        storage.save_settings(&settings).unwrap();
        let loaded = storage.load_settings();
        assert_eq!(loaded.username, "Nefertiti");
        assert_eq!(loaded.engine_threads, 4);
        assert_eq!(loaded.board_theme, BoardTheme::Walnut);
    }

    #[test]
    fn saves_and_lists_games() {
        let storage = memory();
        let mut game = Game::new_standard("Me", "Bot", GameSource::Bot);
        game.play_uci("e2e4").unwrap();
        storage
            .save_game(&game, Some(Color::White), Some(88.5), Some(70.0))
            .unwrap();
        let records = storage.list_games(10).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].white, "Me");
        assert_eq!(records[0].user_color, Some(Color::White));
        let stats = storage.stats();
        assert_eq!(stats.games, 1);
    }

    #[test]
    fn external_games_are_deduplicated() {
        let storage = memory();
        let mut game = Game::new_standard("Me", "Them", GameSource::Imported);
        game.play_uci("d2d4").unwrap();
        let first = storage
            .save_external_game(&game, Some(Color::White), "https://example.test/game/1")
            .unwrap();
        assert!(first.is_some());
        let second = storage
            .save_external_game(&game, Some(Color::White), "https://example.test/game/1")
            .unwrap();
        assert!(second.is_none());
        assert_eq!(storage.list_games(10).unwrap().len(), 1);
    }

    #[test]
    fn puzzle_progress_is_sticky() {
        let storage = memory();
        storage.record_puzzle("p1", false).unwrap();
        assert!(!storage.puzzle_progress("p1").solved);
        storage.record_puzzle("p1", true).unwrap();
        storage.record_puzzle("p1", false).unwrap();
        let progress = storage.puzzle_progress("p1");
        assert!(progress.solved);
        assert_eq!(progress.attempts, 3);
    }
}
