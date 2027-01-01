//! Drawing of the custom pointers. Every outline is layered black, then white, then the tool's
//! colour: the black shows on light surfaces and the white on dark ones, whatever the colour is.
use egui::{Align2, Color32, FontId, Painter, Pos2, Shape, Stroke};

const OUTER: f32 = 3.6;
const INNER: f32 = 2.2;
const CORE: f32 = 1.0;

fn layers(color: Color32) -> [Stroke; 3] {
    [
        Stroke::new(OUTER, Color32::BLACK),
        Stroke::new(INNER, Color32::WHITE),
        Stroke::new(CORE, color),
    ]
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

/// The eraser's reach: a black ring with a white one inside it, and no fill, so that what will
/// be erased stays in view.
pub(crate) fn eraser_ring(painter: &Painter, center: Pos2, radius: f32) {
    painter.circle_stroke(center, radius, Stroke::new(3.0, Color32::BLACK));
    painter.circle_stroke(center, radius, Stroke::new(1.2, Color32::WHITE));
}

/// A filled convex shape with the same two rims.
pub(crate) fn polygon(painter: &Painter, points: Vec<Pos2>, fill: Color32) {
    for stroke in [
        Stroke::new(3.4, Color32::BLACK),
        Stroke::new(1.8, Color32::WHITE),
    ] {
        painter.add(Shape::closed_line(points.clone(), stroke));
    }
    painter.add(Shape::convex_polygon(points, fill, Stroke::NONE));
}

/// A tool's icon on a round badge of its colour, with the two rims. Halos around the icon itself
/// would fill in its strokes at this size.
pub(crate) fn glyph(painter: &Painter, at: Pos2, text: &str, font: FontId, color: Color32) {
    let radius = font.size * 0.68;
    painter.circle_filled(at, radius, color);
    painter.circle_stroke(at, radius + 0.6, Stroke::new(1.2, Color32::WHITE));
    painter.circle_stroke(at, radius + 1.8, Stroke::new(1.3, Color32::BLACK));
    // Black or white, whichever reads on the badge.
    let light =
        0.299 * f32::from(color.r()) + 0.587 * f32::from(color.g()) + 0.114 * f32::from(color.b())
            > 140.0;
    let ink = if light {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    painter.text(at, Align2::CENTER_CENTER, text, font, ink);
}
