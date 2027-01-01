//! Drawing of the custom pointers. Each outline pairs the tool's colour with a thin contrasting
//! rim (black for light colours, white for dark ones), so it stays visible on light and dark
//! surfaces without bulky double borders.
use egui::{Align2, Color32, FontId, Painter, Pos2, Shape, Stroke, vec2};

const RIM: f32 = 2.3;
const CORE: f32 = 1.15;

fn contrast(color: Color32) -> Color32 {
    let light =
        0.299 * f32::from(color.r()) + 0.587 * f32::from(color.g()) + 0.114 * f32::from(color.b())
            > 140.0;
    if light {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn layers(color: Color32) -> [Stroke; 2] {
    [Stroke::new(RIM, contrast(color)), Stroke::new(CORE, color)]
}

/// Lines drawn together, each layer under all of the next, so that crossings stay clean.
pub(crate) fn lines(painter: &Painter, segments: &[[Pos2; 2]], color: Color32) {
    for stroke in layers(color) {
        for &segment in segments {
            painter.line_segment(segment, stroke);
        }
    }
}

pub(crate) fn path(painter: &Painter, points: &[Pos2], color: Color32) {
    for stroke in layers(color) {
        painter.add(Shape::line(points.to_vec(), stroke));
    }
}

pub(crate) fn circle(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    for stroke in layers(color) {
        painter.circle_stroke(center, radius, stroke);
    }
}

/// The eraser's reach: a thin black ring with a white core, and no fill, so that what will
/// be erased stays in view.
pub(crate) fn eraser_ring(painter: &Painter, center: Pos2, radius: f32) {
    painter.circle_stroke(center, radius, Stroke::new(RIM, Color32::BLACK));
    painter.circle_stroke(center, radius, Stroke::new(CORE, Color32::WHITE));
}

/// A filled convex shape with a thin contrasting rim.
pub(crate) fn polygon(painter: &Painter, points: Vec<Pos2>, fill: Color32) {
    painter.add(Shape::closed_line(
        points.clone(),
        Stroke::new(RIM, contrast(fill)),
    ));
    painter.add(Shape::convex_polygon(points, fill, Stroke::NONE));
}

/// A tool's icon with a subtle contrasting halo, keeping it legible on any surface without a badge.
pub(crate) fn glyph(painter: &Painter, at: Pos2, text: &str, font: FontId, color: Color32) {
    let halo = contrast(color);
    for (dx, dy) in [(-0.9, 0.0), (0.9, 0.0), (0.0, -0.9), (0.0, 0.9)] {
        painter.text(
            at + vec2(dx, dy),
            Align2::CENTER_CENTER,
            text,
            font.clone(),
            halo,
        );
    }
    painter.text(at, Align2::CENTER_CENTER, text, font, color);
}
