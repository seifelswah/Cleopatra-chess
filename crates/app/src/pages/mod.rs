//! One module per page. Each module implements its screen as an `impl
//! ChessApp` block so all state lives in the single app struct without
//! borrow-checker gymnastics across closures.

pub mod analysis;
pub mod endgames;
pub mod history;
pub mod home;
pub mod learn;
pub mod online;
pub mod openings;
pub mod play;
pub mod profile;
pub mod puzzles;
pub mod settings;
