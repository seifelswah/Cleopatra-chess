//! Shared domain logic for Cleopatra Chess: chess rules, game state, PGN/FEN,
//! SQLite storage, Stockfish UCI orchestration, and Chess.com / Lichess clients.
//!
//! This crate is intentionally free of any UI, windowing, or platform-specific
//! dependencies so it can be reused by the egui desktop app and the Tauri 2
//! (Linux + Android) app alike.

pub mod assets;
pub mod chesscom;
pub mod game;
pub mod lessons;
pub mod lichess;
pub mod lichess_oauth;
pub mod stockfish;
pub mod storage;
pub mod theme;
pub mod worker;

pub use assets::PieceSet;
pub use theme::{BoardTheme, ThemeKind};
