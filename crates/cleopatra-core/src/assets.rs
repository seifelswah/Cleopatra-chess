//! Shared piece-set identifier. The actual embedded artwork lives in the UI
//! crate, so this module stays free of windowing/rendering deps.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PieceSet {
    Classic,
    Chessnut,
    Rhosgfx,
}

impl Default for PieceSet {
    fn default() -> Self {
        PieceSet::Classic
    }
}

impl PieceSet {
    pub const ALL: [PieceSet; 3] = [PieceSet::Classic, PieceSet::Chessnut, PieceSet::Rhosgfx];

    pub fn label(self) -> &'static str {
        match self {
            PieceSet::Classic => "Classic",
            PieceSet::Chessnut => "Chessnut",
            PieceSet::Rhosgfx => "Rhosgfx",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            PieceSet::Classic => "classic",
            PieceSet::Chessnut => "chessnut",
            PieceSet::Rhosgfx => "rhosgfx",
        }
    }
}
