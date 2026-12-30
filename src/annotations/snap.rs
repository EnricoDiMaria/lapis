//! Hold-to-snap: resting the pen at the end of a freehand stroke turns it into a clean line or
//! shape. Recognition works on screen points, so that what looks square becomes square.
use super::selection::Mapping;
use super::{AnnotationKind, PageAnnotation};
use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// How long the pointer must rest, and how far it may wander meanwhile (screen points).
const HOLD_SECS: f64 = 0.5;
const HOLD_TOLERANCE: f32 = 4.0;
/// Smaller strokes are left alone: they are usually handwriting.
const MIN_SIZE: f32 = 30.0;
/// Mean distance from the outline, as a share of the shape's diagonal, still counted as a match.
const MAX_ERROR: f32 = 0.045;
/// Angles this close to a multiple of 45 degrees are straightened.
const SNAP_DEGREES: f32 = 4.0;
/// Points used to draw an ellipse.
const ELLIPSE_STEPS: usize = 72;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shape {
    Line(Pos2, Pos2),
    Rect(Rect),
    /// The square around a circle.
    Circle(Rect),
    /// Triangles, ellipses and tilted rectangles: a closed outline.
    Path(Vec<Pos2>),
}

/// Watches one stroke for the hold.
pub(crate) struct Hold {
    anchor: Pos2,
    since: f64,
    /// The stroke was rested on and did not look like anything.
    failed: bool,
    /// The stroke is now a shape, and samples must no longer be added to it.
    snapped: bool,
    /// Start of a snapped line, whose end follows the pointer.
    line_from: Option<Pos2>,
}

impl Hold {
    pub fn new(pointer: Pos2, now: f64) -> Self {
        Self {
            anchor: pointer,
            since: now,
            failed: false,
            snapped: false,
            line_from: None,
        }
    }

    pub fn snapped(&self) -> bool {
        self.snapped
    }

    /// Call every frame while the stroke is being drawn.
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        pointer: Pos2,
        stroke: &mut PageAnnotation,
        map: Mapping,
    ) {
        let (now, shift) = ctx.input(|i| (i.time, i.modifiers.shift));
        if let Some(from) = self.line_from {
            let to = map.to_local(straighten(from, pointer, shift));
            stroke.points = vec![map.to_local(from), to];
            return;
        }
        if self.snapped {
            return;
        }
        if pointer.distance(self.anchor) > HOLD_TOLERANCE {
            self.anchor = pointer;
            self.since = now;
            self.failed = false;
        }
        if self.failed || stroke.kind != AnnotationKind::Freehand {
            return;
        }
        let left = HOLD_SECS - (now - self.since);
        if left > 0.0 {
            // A resting pointer sends no events: ask for the frame that ends the wait.
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            return;
        }
        let points: Vec<Pos2> = stroke.points.iter().map(|&p| map.to_screen(p)).collect();
        let Some(shape) = recognize(&points) else {
            self.failed = true;
            return;
        };
        let (kind, points) = match shape {
            Shape::Line(a, b) => {
                self.line_from = Some(a);
                (AnnotationKind::Line, vec![a, straighten(a, b, shift)])
            }
            Shape::Rect(r) => (AnnotationKind::Rect, vec![r.min, r.max]),
            Shape::Circle(r) => (AnnotationKind::Circle, vec![r.min, r.max]),
            Shape::Path(points) => (AnnotationKind::Freehand, points),
        };
        stroke.kind = kind;
        stroke.points = points.into_iter().map(|p| map.to_local(p)).collect();
        // A clean shape has an even width, whatever the pressure was.
        stroke.widths.clear();
        self.snapped = true;
        ctx.request_repaint();
    }
}

/// The end of a line from `from`, straightened to a multiple of 45 degrees when close to one, or
/// always while `shift` is held.
fn straighten(from: Pos2, to: Pos2, shift: bool) -> Pos2 {
    let d = to - from;
    let step = std::f32::consts::FRAC_PI_4;
    let nearest = (d.angle() / step).round() * step;
    if shift || (d.angle() - nearest).abs() <= SNAP_DEGREES.to_radians() {
        from + Vec2::angled(nearest) * d.length()
    } else {
        to
    }
}

fn length(points: &[Pos2]) -> f32 {
    points.windows(2).map(|w| w[0].distance(w[1])).sum()
}

fn distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// `count` points evenly spaced along the path.
fn resample(points: &[Pos2], count: usize) -> Vec<Pos2> {
    let step = length(points) / (count - 1) as f32;
    let mut out = vec![points[0]];
    let mut walked = 0.0;
    for w in points.windows(2) {
        let segment = w[0].distance(w[1]);
        while out.len() < count && walked + segment >= step * out.len() as f32 && segment > 0.0 {
            let t = (step * out.len() as f32 - walked) / segment;
            out.push(w[0] + (w[1] - w[0]) * t);
        }
        walked += segment;
    }
    out.resize(count, points[points.len() - 1]);
    out
}

fn bounds(points: &[Pos2]) -> Rect {
    Rect::from_points(points)
}

fn rotate(p: Pos2, around: Pos2, angle: f32) -> Pos2 {
    let (sin, cos) = angle.sin_cos();
    let d = p - around;
    around + vec2(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
}

/// Mean distance from the samples to a closed polygon.
fn outline_error(samples: &[Pos2], corners: &[Pos2]) -> f32 {
    let edges = corners.iter().zip(corners.iter().cycle().skip(1));
    let total: f32 = samples
        .iter()
        .map(|&p| {
            edges
                .clone()
                .map(|(&a, &b)| distance_to_segment(p, a, b))
                .fold(f32::INFINITY, f32::min)
        })
        .sum();
    total / samples.len() as f32
}

struct Candidate {
    shape: Shape,
    error: f32,
    perimeter: f32,
}

/// The smallest rectangle around the samples, upright or tilted.
fn rectangle(samples: &[Pos2], center: Pos2) -> Candidate {
    let mut best = (f32::INFINITY, 0.0_f32, Rect::NOTHING);
    for degrees in -44..=45 {
        let angle = (degrees as f32).to_radians();
        let turned: Vec<Pos2> = samples.iter().map(|&p| rotate(p, center, -angle)).collect();
        let r = bounds(&turned);
        if r.area() < best.0 {
            best = (r.area(), angle, r);
        }
    }
    let (_, mut angle, mut r) = best;
    if angle.abs() <= 8.0_f32.to_radians() {
        angle = 0.0;
        r = bounds(samples);
    }
    // Nearly equal sides make a square.
    if r.width().min(r.height()) >= r.width().max(r.height()) * 0.88 {
        r = Rect::from_center_size(r.center(), Vec2::splat((r.width() + r.height()) * 0.5));
    }
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
    .map(|p| rotate(p, center, angle));
    Candidate {
        error: outline_error(samples, &corners),
        perimeter: 2.0 * (r.width() + r.height()),
        shape: if angle == 0.0 {
            Shape::Rect(r)
        } else {
            Shape::Path(corners.iter().chain(corners.first()).copied().collect())
        },
    }
}

/// A circle or ellipse along the samples' main axes.
fn ellipse(samples: &[Pos2]) -> Candidate {
    let n = samples.len() as f32;
    let mean = (samples.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / n).to_pos2();
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for p in samples {
        let d = *p - mean;
        xx += d.x * d.x;
        yy += d.y * d.y;
        xy += d.x * d.y;
    }
    let mut angle = 0.5 * f32::atan2(2.0 * xy, xx - yy);
    let extent = |angle: f32| {
        let turned: Vec<Pos2> = samples.iter().map(|&p| rotate(p, mean, -angle)).collect();
        bounds(&turned)
    };
    // Nearly upright ellipses are made upright.
    let quarter = std::f32::consts::FRAC_PI_2;
    if (angle - (angle / quarter).round() * quarter).abs() <= 10.0_f32.to_radians() {
        angle = 0.0;
    }
    let r = extent(angle);
    let center = rotate(r.center(), mean, angle);
    let (mut a, mut b) = (r.width() * 0.5, r.height() * 0.5);
    let circle = a.min(b) >= a.max(b) * 0.85;
    if circle {
        (a, b, angle) = ((a + b) * 0.5, (a + b) * 0.5, 0.0);
    }
    let total: f32 = samples
        .iter()
        .map(|&p| {
            let d = rotate(p, center, -angle) - center;
            let (sin, cos) = d.angle().sin_cos();
            let radius = 1.0 / (cos / a).hypot(sin / b);
            (d.length() - radius).abs()
        })
        .sum();
    let outline = || {
        (0..=ELLIPSE_STEPS)
            .map(|i| {
                let t = i as f32 / ELLIPSE_STEPS as f32 * std::f32::consts::TAU;
                rotate(center + vec2(a * t.cos(), b * t.sin()), center, angle)
            })
            .collect()
    };
    Candidate {
        error: total / n,
        perimeter: std::f32::consts::PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt()),
        shape: if circle {
            Shape::Circle(Rect::from_center_size(center, Vec2::splat(a * 2.0)))
        } else {
            Shape::Path(outline())
        },
    }
}

/// The largest triangle with its corners on the samples.
fn triangle(samples: &[Pos2]) -> Candidate {
    let mut best = (0.0, [samples[0]; 3]);
    for (i, &a) in samples.iter().enumerate() {
        for (j, &b) in samples.iter().enumerate().skip(i + 1) {
            for &c in samples.iter().skip(j + 1) {
                let (u, v) = (b - a, c - a);
                let area = (u.x * v.y - u.y * v.x).abs();
                if area > best.0 {
                    best = (area, [a, b, c]);
                }
            }
        }
    }
    let mut corners = best.1;
    // Sides that are nearly level or upright are made exactly so.
    for i in 0..3 {
        let j = (i + 1) % 3;
        let d = corners[j] - corners[i];
        let slack = d.length() * 7.0_f32.to_radians().sin();
        if d.y.abs() <= slack {
            let y = (corners[i].y + corners[j].y) * 0.5;
            (corners[i].y, corners[j].y) = (y, y);
        } else if d.x.abs() <= slack {
            let x = (corners[i].x + corners[j].x) * 0.5;
            (corners[i].x, corners[j].x) = (x, x);
        }
    }
    Candidate {
        error: outline_error(samples, &corners),
        perimeter: length(&[corners[0], corners[1], corners[2], corners[0]]),
        shape: Shape::Path(vec![corners[0], corners[1], corners[2], corners[0]]),
    }
}

/// The line or shape a stroke stands for, or `None` if it is not clearly one.
pub(crate) fn recognize(points: &[Pos2]) -> Option<Shape> {
    let (&first, &last) = (points.first()?, points.last()?);
    if points.len() < 2 {
        return None;
    }
    let size = bounds(points).size().length();
    let travelled = length(points);
    if size < MIN_SIZE {
        return None;
    }
    let chord = first.distance(last);
    if chord <= (size * 0.22).max(14.0) && travelled >= size * 1.8 {
        let samples = resample(points, 64);
        let center = bounds(&samples).center();
        let best = [
            rectangle(&samples, center),
            ellipse(&samples),
            triangle(&samples),
        ]
        .into_iter()
        .min_by(|a, b| a.error.total_cmp(&b.error))?;
        // Going round twice, or crossing back and forth, is not an outline.
        let once = travelled >= best.perimeter * 0.75 && travelled <= best.perimeter * 1.35;
        return (best.error <= size * MAX_ERROR && once).then_some(best.shape);
    }
    let straight = travelled <= chord * 1.2
        && points
            .iter()
            .all(|&p| distance_to_segment(p, first, last) <= (chord * 0.06).max(6.0));
    (straight && chord >= MIN_SIZE).then_some(Shape::Line(first, last))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hand-drawn version of a path: many points, each a little off.
    fn drawn(corners: &[Pos2]) -> Vec<Pos2> {
        let mut out = Vec::new();
        for w in corners.windows(2) {
            for i in 0..24 {
                let t = i as f32 / 24.0;
                let wobble = ((out.len() as f32) * 1.7).sin() * 1.5;
                out.push(w[0] + (w[1] - w[0]) * t + vec2(wobble, -wobble));
            }
        }
        out.push(corners[corners.len() - 1]);
        out
    }

    fn round(a: f32, b: f32, tilt: f32) -> Vec<Pos2> {
        let c = pos2(300.0, 300.0);
        let points: Vec<Pos2> = (0..=60)
            .map(|i| {
                let t = i as f32 / 60.0 * std::f32::consts::TAU;
                let wobble = 1.0 + (t * 9.0).sin() * 0.02;
                rotate(c + vec2(a * t.cos(), b * t.sin()) * wobble, c, tilt)
            })
            .collect();
        points
    }

    #[test]
    fn lines_and_shapes_are_recognised() {
        let p = pos2;
        let line = drawn(&[p(100.0, 100.0), p(400.0, 180.0)]);
        assert!(matches!(recognize(&line), Some(Shape::Line(..))));

        let square = drawn(&[
            p(100.0, 100.0),
            p(302.0, 103.0),
            p(298.0, 296.0),
            p(99.0, 301.0),
            p(102.0, 104.0),
        ]);
        let Some(Shape::Rect(r)) = recognize(&square) else {
            panic!("{:?}", recognize(&square));
        };
        assert!((r.width() - r.height()).abs() < 0.01, "{r:?}");

        let wide = drawn(&[
            p(100.0, 100.0),
            p(400.0, 100.0),
            p(400.0, 200.0),
            p(100.0, 200.0),
            p(100.0, 108.0),
        ]);
        assert!(matches!(recognize(&wide), Some(Shape::Rect(r)) if r.width() > r.height() * 2.5));

        assert!(matches!(
            recognize(&round(90.0, 96.0, 0.0)),
            Some(Shape::Circle(_))
        ));
        let Some(Shape::Path(oval)) = recognize(&round(150.0, 60.0, 0.0)) else {
            panic!("an ellipse");
        };
        assert_eq!(oval.len(), ELLIPSE_STEPS + 1);

        let tri = drawn(&[
            p(200.0, 80.0),
            p(320.0, 280.0),
            p(80.0, 282.0),
            p(198.0, 84.0),
        ]);
        let Some(Shape::Path(corners)) = recognize(&tri) else {
            panic!("a triangle: {:?}", recognize(&tri));
        };
        assert_eq!(corners.len(), 4);

        let tilt = 30.0_f32.to_radians();
        let box_ = [
            p(150.0, 200.0),
            p(450.0, 200.0),
            p(450.0, 320.0),
            p(150.0, 320.0),
            p(150.0, 204.0),
        ]
        .map(|q| rotate(q, p(300.0, 260.0), tilt));
        assert!(matches!(recognize(&drawn(&box_)), Some(Shape::Path(c)) if c.len() == 5));
    }

    #[test]
    fn scribbles_and_small_marks_stay_as_drawn() {
        let p = pos2;
        // Zigzag, an open arc, a short tick, and two turns round the same circle.
        let zigzag = drawn(&[p(0.0, 0.0), p(60.0, 80.0), p(120.0, 0.0), p(180.0, 80.0)]);
        let arc: Vec<Pos2> = round(90.0, 90.0, 0.0).into_iter().take(35).collect();
        let tick = drawn(&[p(0.0, 0.0), p(12.0, 9.0)]);
        let twice: Vec<Pos2> = [round(90.0, 90.0, 0.0), round(90.0, 90.0, 0.0)].concat();
        for stroke in [zigzag, arc, tick, twice] {
            assert_eq!(recognize(&stroke), None);
        }
    }

    #[test]
    fn line_angles_are_straightened_when_close_or_with_shift() {
        let from = pos2(0.0, 0.0);
        let level = straighten(from, pos2(200.0, 6.0), false);
        assert!(level.y.abs() < 1e-3);
        assert_eq!(
            straighten(from, pos2(200.0, 60.0), false),
            pos2(200.0, 60.0)
        );
        assert!(straighten(from, pos2(200.0, 60.0), true).y.abs() < 1e-3);
    }
}
