mod anim;
mod app;
mod assets;
mod board;
mod icons;
mod lichess_play;
mod pages;
mod shell;
mod sound;
mod theme;

// Domain logic now lives in `cleopatra_core`; re-exported here so the
// existing `crate::...` paths keep working.
pub use cleopatra_core::chesscom;
pub use cleopatra_core::game;
pub use cleopatra_core::lichess;
pub use cleopatra_core::lichess_oauth;
pub use cleopatra_core::stockfish;
pub use cleopatra_core::storage;
pub use cleopatra_core::worker;

/// Initial window size. `CLEOPATRA_WINDOW=1024x768` overrides it for manual
/// QA at a specific resolution, alongside `CLEOPATRA_SCREENSHOT`.
fn initial_size() -> [f32; 2] {
    let fallback = [1100.0, 720.0];
    let Ok(value) = std::env::var("CLEOPATRA_WINDOW") else {
        return fallback;
    };
    let Some((w, h)) = value.split_once('x') else {
        return fallback;
    };
    match (w.trim().parse::<f32>(), h.trim().parse::<f32>()) {
        (Ok(w), Ok(h)) if w >= 400.0 && h >= 300.0 => [w, h],
        _ => fallback,
    }
}

fn main() {
    eprintln!("Starting Cleopatra Chess...");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Cleopatra Chess")
            .with_inner_size(initial_size())
            .with_min_inner_size([400.0, 300.0])
            .with_fullscreen(std::env::var("CLEOPATRA_FULLSCREEN").is_ok()),
        ..Default::default()
    };
    eprintln!("Running eframe...");
    let result = eframe::run_native("Cleopatra", options, Box::new(|cc| {
        let app = app::ChessApp::new(cc);
        Ok(Box::new(app))
    }));
    eprintln!("App finished with: {:?}", result);
}
