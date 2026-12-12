//! Animation helpers for the egui app.
//!
//! The app renders with egui, so these are small local helpers following the
//! motion rules: fades animate opacity only, and the board piece travel
//! interpolates position between two points. Easing comes from the skill's
//! named curves (enter / move).

/// Evaluate a cubic bezier at `t` (0.0..=1.0) using de Casteljau.
fn bezier(p: [f32; 4], t: f32) -> f32 {
    let mut v = p;
    for i in 1..4 {
        for j in 0..4 - i {
            v[j] = (1.0 - t) * v[j] + t * v[j + 1];
        }
    }
    v[0]
}

/// Enter curve: `cubic-bezier(0.22, 1, 0.36, 1)`. Starts moving immediately
/// and settles slowly; used for fade-in of overlays.
pub fn ease_enter(t: f32) -> f32 {
    bezier([0.22, 1.0, 0.36, 1.0], t.clamp(0.0, 1.0))
}

/// Slide curve: `cubic-bezier(0.25, 1, 0.5, 1)`. Front-loaded: the motion
/// starts at once and settles towards the end; used for the board piece
/// travel between two squares.
pub fn ease_slide(t: f32) -> f32 {
    bezier([0.25, 1.0, 0.5, 1.0], t.clamp(0.0, 1.0))
}

/// Clamp `t` into 0.0..=1.0.
pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Set a [`egui::Color32`]'s alpha to `a` (0.0..=1.0), keeping its RGB channels.
pub fn fade_color(c: egui::Color32, a: f32) -> egui::Color32 {
    let a = clamp01(a);
    let alpha = (a * 255.0).round() as u8;
    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}
