//! Small hand-drawn vector icons.
//!
//! The app bundles Inter and Marcellus, which have no icon glyphs, and the
//! fallback emoji font renders inconsistently across Linux setups. Drawing the
//! handful of icons we need with the painter keeps every platform pixel-identical.

use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    Bots,
    Openings,
    Endgames,
    Profile,
    Settings,
    Clock,
    Search,
    Bell,
    Help,
    First,
    Prev,
    Next,
    Last,
    Flip,
    Pause,
    Pawn,
    PuzzlePart,
    Cap,
    Bars,
}

/// Paint `icon` centred inside `rect` using `color`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, width: f32) {
    let p = |x: f32, y: f32| -> Pos2 { rect.min + Vec2::new(x * rect.width(), y * rect.height()) };
    let stroke = Stroke::new(width, color);
    match icon {
        Icon::Home => {
            polyline(
                painter,
                &[p(0.14, 0.50), p(0.5, 0.18), p(0.86, 0.50)],
                stroke,
            );
            polyline(
                painter,
                &[p(0.24, 0.46), p(0.24, 0.82), p(0.76, 0.82), p(0.76, 0.46)],
                stroke,
            );
            polyline(
                painter,
                &[p(0.43, 0.82), p(0.43, 0.63), p(0.57, 0.63), p(0.57, 0.82)],
                stroke,
            );
        }
        Icon::Bots => {
            rounded_rect(
                painter,
                Rect::from_min_max(p(0.20, 0.40), p(0.80, 0.82)),
                2.0,
                stroke,
            );
            polyline(painter, &[p(0.5, 0.40), p(0.5, 0.24)], stroke);
            painter.circle_filled(p(0.5, 0.20), rect.width() * 0.045, color);
            painter.circle_filled(p(0.38, 0.57), rect.width() * 0.04, color);
            painter.circle_filled(p(0.62, 0.57), rect.width() * 0.04, color);
            polyline(painter, &[p(0.40, 0.70), p(0.60, 0.70)], stroke);
        }
        Icon::Openings => {
            polyline(
                painter,
                &[
                    p(0.5, 0.34),
                    p(0.22, 0.26),
                    p(0.18, 0.30),
                    p(0.18, 0.74),
                    p(0.5, 0.82),
                ],
                stroke,
            );
            polyline(
                painter,
                &[
                    p(0.5, 0.34),
                    p(0.78, 0.26),
                    p(0.82, 0.30),
                    p(0.82, 0.74),
                    p(0.5, 0.82),
                ],
                stroke,
            );
            polyline(painter, &[p(0.5, 0.34), p(0.5, 0.82)], stroke);
        }
        Icon::Endgames => {
            let pts = [
                p(0.18, 0.36),
                p(0.33, 0.62),
                p(0.5, 0.40),
                p(0.67, 0.62),
                p(0.82, 0.36),
                p(0.75, 0.80),
                p(0.25, 0.80),
            ];
            painter.add(egui::Shape::closed_line(pts.to_vec(), stroke));
        }
        Icon::Profile => {
            painter.circle_stroke(p(0.5, 0.36), rect.width() * 0.14, stroke);
            let mut pts = Vec::new();
            for i in 0..17 {
                let x = 0.24 + 0.52 * i as f32 / 16.0;
                let t = (x - 0.5) / 0.26;
                let y = 0.80 - 0.20 * (1.0 - t * t).max(0.0);
                pts.push(p(x, y));
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Settings => {
            painter.circle_stroke(p(0.5, 0.5), rect.width() * 0.16, stroke);
            for i in 0..8 {
                let angle = std::f32::consts::TAU * i as f32 / 8.0;
                let dir = Vec2::angled(angle);
                let center = p(0.5, 0.5);
                painter.line_segment(
                    [
                        center + dir * rect.width() * 0.23,
                        center + dir * rect.width() * 0.32,
                    ],
                    stroke,
                );
            }
        }
        Icon::Clock => {
            painter.circle_stroke(p(0.5, 0.5), rect.width() * 0.30, stroke);
            polyline(
                painter,
                &[p(0.5, 0.32), p(0.5, 0.52), p(0.66, 0.62)],
                stroke,
            );
        }
        Icon::Search => {
            painter.circle_stroke(p(0.44, 0.44), rect.width() * 0.24, stroke);
            painter.line_segment([p(0.62, 0.62), p(0.82, 0.82)], stroke);
        }
        Icon::Bell => {
            polyline(
                painter,
                &[
                    p(0.28, 0.66),
                    p(0.32, 0.60),
                    p(0.32, 0.46),
                    p(0.5, 0.28),
                    p(0.68, 0.46),
                    p(0.68, 0.60),
                    p(0.72, 0.66),
                ],
                stroke,
            );
            polyline(painter, &[p(0.24, 0.66), p(0.76, 0.66)], stroke);
            polyline(painter, &[p(0.44, 0.74), p(0.56, 0.74)], stroke);
        }
        Icon::Help => {
            painter.circle_stroke(p(0.5, 0.5), rect.width() * 0.30, stroke);
            painter.text(
                p(0.5, 0.5),
                egui::Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(rect.width() * 0.46),
                color,
            );
        }
        Icon::First => {
            painter.line_segment([p(0.30, 0.26), p(0.30, 0.74)], stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.72, 0.24), p(0.72, 0.76), p(0.36, 0.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Prev => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.66, 0.24), p(0.66, 0.76), p(0.30, 0.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Next => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.34, 0.24), p(0.34, 0.76), p(0.70, 0.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Last => {
            painter.line_segment([p(0.70, 0.26), p(0.70, 0.74)], stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.28, 0.24), p(0.28, 0.76), p(0.64, 0.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Flip => {
            polyline(
                painter,
                &[p(0.22, 0.38), p(0.5, 0.24), p(0.78, 0.38)],
                stroke,
            );
            polyline(
                painter,
                &[p(0.22, 0.62), p(0.5, 0.76), p(0.78, 0.62)],
                stroke,
            );
            painter.line_segment([p(0.5, 0.30), p(0.5, 0.70)], stroke);
        }
        Icon::Pause => {
            painter.line_segment([p(0.38, 0.28), p(0.38, 0.72)], stroke);
            painter.line_segment([p(0.62, 0.28), p(0.62, 0.72)], stroke);
        }
        Icon::Pawn => {
            painter.circle_filled(p(0.5, 0.26), rect.width() * 0.145, color);
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.34, 0.80), p(0.42, 0.40), p(0.58, 0.40), p(0.66, 0.80)],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_min_max(p(0.27, 0.80), p(0.73, 0.93)),
                egui::CornerRadius::same(2),
                color,
            );
        }
        Icon::PuzzlePart => {
            let pts = vec![
                p(0.22, 0.30),
                p(0.40, 0.30),
                p(0.40, 0.16),
                p(0.60, 0.16),
                p(0.60, 0.30),
                p(0.78, 0.30),
                p(0.78, 0.48),
                p(0.92, 0.48),
                p(0.92, 0.68),
                p(0.78, 0.68),
                p(0.78, 0.82),
                p(0.22, 0.82),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        Icon::Cap => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.5, 0.22), p(0.08, 0.42), p(0.5, 0.62), p(0.92, 0.42)],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    p(0.28, 0.50),
                    p(0.5, 0.62),
                    p(0.72, 0.50),
                    p(0.72, 0.80),
                    p(0.28, 0.80),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Bars => {
            painter.rect_filled(
                Rect::from_min_max(p(0.16, 0.50), p(0.35, 0.83)),
                egui::CornerRadius::same(1),
                color,
            );
            painter.rect_filled(
                Rect::from_min_max(p(0.41, 0.17), p(0.60, 0.83)),
                egui::CornerRadius::same(1),
                color,
            );
            painter.rect_filled(
                Rect::from_min_max(p(0.65, 0.35), p(0.84, 0.83)),
                egui::CornerRadius::same(1),
                color,
            );
        }
    }
}

/// The brand mark: a cat head with two pointed ears and two big eyes, drawn
/// as flat geometry so it stays crisp at any size. The silhouette is concave
/// at the notch between the ears, which egui cannot fill from one path, so it
/// is painted as two convex halves that meet on the centre line.
pub fn cat_face(painter: &Painter, rect: Rect, face: Color32, eye: Color32) {
    let q = |x: f32, y: f32| -> Pos2 { rect.min + Vec2::new(x * rect.width(), y * rect.height()) };
    // Half of the head: from the notch between the ears, up the inner ear edge
    // to the tip, down the straight outer edge, then around an elliptical
    // cheek and chin to the centre of the bottom edge.
    let half = [
        (0.5000, 0.4200),
        (0.2850, 0.1050),
        (0.2250, 0.0900),
        (0.0750, 0.5500),
        (0.0895, 0.6561),
        (0.1319, 0.7550),
        (0.1995, 0.8400),
        (0.2875, 0.9050),
        (0.3900, 0.9460),
        (0.5000, 0.9600),
    ];
    for flip in [false, true] {
        let points: Vec<Pos2> = half
            .iter()
            .map(|(x, y)| {
                // The halves overlap slightly on the centre line: butt-joined
                // antialiased edges otherwise leave a seam down the chin.
                let on_centre = *x == 0.5;
                let x = if flip { 1.0 - x } else { *x }
                    + if on_centre {
                        if flip { -0.006 } else { 0.006 }
                    } else {
                        0.0
                    };
                q(x, *y)
            })
            .collect();
        painter.add(egui::Shape::convex_polygon(points, face, Stroke::NONE));
    }
    // Eyes: two large upright ovals, the mark's only light shape.
    for cx in [0.33, 0.67] {
        painter.add(egui::Shape::ellipse_filled(
            q(cx, 0.60),
            Vec2::new(rect.width() * 0.13, rect.height() * 0.16),
            eye,
        ));
    }
}

fn polyline(painter: &Painter, points: &[Pos2], stroke: Stroke) {
    painter.add(egui::Shape::line(points.to_vec(), stroke));
}

fn rounded_rect(painter: &Painter, rect: Rect, radius: f32, stroke: Stroke) {
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(radius as u8),
        stroke,
        egui::StrokeKind::Middle,
    );
}
