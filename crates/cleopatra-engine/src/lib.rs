//! Cleopatra Engine — an original, compact chess engine.
//!
//! Used as the always-available fallback for bots and analysis. Stockfish,
//! when installed, is preferred for deeper analysis.

pub mod eval;
pub mod search;

pub use eval::{evaluate, material_balance, Style};
pub use search::{
    search, Level, SearchLimits, SearchOptions, SearchResult, MATE,
};
