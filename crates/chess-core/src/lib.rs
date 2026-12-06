//! `chess-core` — a self-contained, dependency-light chess rules library.
//!
//! It deliberately contains no I/O, no UI and no engine process management.
//! The desktop app, the built-in engine and the multiplayer server all use
//! these rules, so behaviour is identical everywhere.

pub mod analysis;
pub mod openings;
pub mod pgn;
pub mod position;
pub mod san;
pub mod types;
pub mod zobrist;

pub use position::{Position, Undo};
pub use types::{
    CastlingRights, ChessError, Color, EndReason, GameResult, Move, Outcome, Piece, PieceKind,
    Square,
};
