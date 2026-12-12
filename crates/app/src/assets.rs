//! Embedded piece artwork. Every set is permissively licensed (or authored
//! here) and shipped with the binary; see docs/LICENSING.md.

use chess_core::{Color, Piece, PieceKind};
use egui::{Context, TextureHandle, TextureOptions};
use std::collections::HashMap;

pub use cleopatra_core::PieceSet;

fn code(color: Color, kind: PieceKind) -> &'static str {
    match (color, kind) {
        (Color::White, PieceKind::Pawn) => "wP",
        (Color::White, PieceKind::Knight) => "wN",
        (Color::White, PieceKind::Bishop) => "wB",
        (Color::White, PieceKind::Rook) => "wR",
        (Color::White, PieceKind::Queen) => "wQ",
        (Color::White, PieceKind::King) => "wK",
        (Color::Black, PieceKind::Pawn) => "bP",
        (Color::Black, PieceKind::Knight) => "bN",
        (Color::Black, PieceKind::Bishop) => "bB",
        (Color::Black, PieceKind::Rook) => "bR",
        (Color::Black, PieceKind::Queen) => "bQ",
        (Color::Black, PieceKind::King) => "bK",
    }
}

/// Returns the PNG bytes for a set/code pair. Kept as a free function so the
/// match arms can use `include_bytes!` with literal paths.
fn bytes(set: PieceSet, code: &str) -> Option<&'static [u8]> {
    Some(match (set, code) {
        (PieceSet::Classic, "wP") => include_bytes!("../../../assets/pieces/classic/png/wP.png"),
        (PieceSet::Classic, "wN") => include_bytes!("../../../assets/pieces/classic/png/wN.png"),
        (PieceSet::Classic, "wB") => include_bytes!("../../../assets/pieces/classic/png/wB.png"),
        (PieceSet::Classic, "wR") => include_bytes!("../../../assets/pieces/classic/png/wR.png"),
        (PieceSet::Classic, "wQ") => include_bytes!("../../../assets/pieces/classic/png/wQ.png"),
        (PieceSet::Classic, "wK") => include_bytes!("../../../assets/pieces/classic/png/wK.png"),
        (PieceSet::Classic, "bP") => include_bytes!("../../../assets/pieces/classic/png/bP.png"),
        (PieceSet::Classic, "bN") => include_bytes!("../../../assets/pieces/classic/png/bN.png"),
        (PieceSet::Classic, "bB") => include_bytes!("../../../assets/pieces/classic/png/bB.png"),
        (PieceSet::Classic, "bR") => include_bytes!("../../../assets/pieces/classic/png/bR.png"),
        (PieceSet::Classic, "bQ") => include_bytes!("../../../assets/pieces/classic/png/bQ.png"),
        (PieceSet::Classic, "bK") => include_bytes!("../../../assets/pieces/classic/png/bK.png"),
        (PieceSet::Chessnut, "wP") => include_bytes!("../../../assets/pieces/chessnut/png/wP.png"),
        (PieceSet::Chessnut, "wN") => include_bytes!("../../../assets/pieces/chessnut/png/wN.png"),
        (PieceSet::Chessnut, "wB") => include_bytes!("../../../assets/pieces/chessnut/png/wB.png"),
        (PieceSet::Chessnut, "wR") => include_bytes!("../../../assets/pieces/chessnut/png/wR.png"),
        (PieceSet::Chessnut, "wQ") => include_bytes!("../../../assets/pieces/chessnut/png/wQ.png"),
        (PieceSet::Chessnut, "wK") => include_bytes!("../../../assets/pieces/chessnut/png/wK.png"),
        (PieceSet::Chessnut, "bP") => include_bytes!("../../../assets/pieces/chessnut/png/bP.png"),
        (PieceSet::Chessnut, "bN") => include_bytes!("../../../assets/pieces/chessnut/png/bN.png"),
        (PieceSet::Chessnut, "bB") => include_bytes!("../../../assets/pieces/chessnut/png/bB.png"),
        (PieceSet::Chessnut, "bR") => include_bytes!("../../../assets/pieces/chessnut/png/bR.png"),
        (PieceSet::Chessnut, "bQ") => include_bytes!("../../../assets/pieces/chessnut/png/bQ.png"),
        (PieceSet::Chessnut, "bK") => include_bytes!("../../../assets/pieces/chessnut/png/bK.png"),
        (PieceSet::Rhosgfx, "wP") => include_bytes!("../../../assets/pieces/rhosgfx/png/wP.png"),
        (PieceSet::Rhosgfx, "wN") => include_bytes!("../../../assets/pieces/rhosgfx/png/wN.png"),
        (PieceSet::Rhosgfx, "wB") => include_bytes!("../../../assets/pieces/rhosgfx/png/wB.png"),
        (PieceSet::Rhosgfx, "wR") => include_bytes!("../../../assets/pieces/rhosgfx/png/wR.png"),
        (PieceSet::Rhosgfx, "wQ") => include_bytes!("../../../assets/pieces/rhosgfx/png/wQ.png"),
        (PieceSet::Rhosgfx, "wK") => include_bytes!("../../../assets/pieces/rhosgfx/png/wK.png"),
        (PieceSet::Rhosgfx, "bP") => include_bytes!("../../../assets/pieces/rhosgfx/png/bP.png"),
        (PieceSet::Rhosgfx, "bN") => include_bytes!("../../../assets/pieces/rhosgfx/png/bN.png"),
        (PieceSet::Rhosgfx, "bB") => include_bytes!("../../../assets/pieces/rhosgfx/png/bB.png"),
        (PieceSet::Rhosgfx, "bR") => include_bytes!("../../../assets/pieces/rhosgfx/png/bR.png"),
        (PieceSet::Rhosgfx, "bQ") => include_bytes!("../../../assets/pieces/rhosgfx/png/bQ.png"),
        (PieceSet::Rhosgfx, "bK") => include_bytes!("../../../assets/pieces/rhosgfx/png/bK.png"),
        _ => return None,
    })
}

pub struct Assets {
    textures: HashMap<(PieceSet, &'static str), TextureHandle>,
    pub load_errors: Vec<String>,
}

impl Assets {
    pub fn new(ctx: &Context) -> Self {
        let mut textures = HashMap::new();
        let mut load_errors = Vec::new();
        for set in PieceSet::ALL {
            for color in [Color::White, Color::Black] {
                for kind in [
                    PieceKind::Pawn,
                    PieceKind::Knight,
                    PieceKind::Bishop,
                    PieceKind::Rook,
                    PieceKind::Queen,
                    PieceKind::King,
                ] {
                    let key = code(color, kind);
                    let Some(data) = bytes(set, key) else {
                        continue;
                    };
                    match image::load_from_memory(data) {
                        Ok(img) => {
                            let rgba = img.to_rgba8();
                            let size = [rgba.width() as usize, rgba.height() as usize];
                            let pixels = rgba.into_raw();
                            let color_image =
                                egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
                            let handle = ctx.load_texture(
                                format!("{}-{key}", set.id()),
                                color_image,
                                TextureOptions::LINEAR,
                            );
                            textures.insert((set, key), handle);
                        }
                        Err(err) => load_errors.push(format!("{} {key}: {err}", set.label())),
                    }
                }
            }
        }
        Self {
            textures,
            load_errors,
        }
    }

    pub fn piece(&self, set: PieceSet, piece: Piece) -> Option<&TextureHandle> {
        let key = code(piece.color, piece.kind);
        self.textures
            .get(&(set, key))
            .or_else(|| self.textures.get(&(PieceSet::Classic, key)))
    }
}
