//! How ink behaves, shared by the PDF pages and the sketch so that both feel the same:
//! stroke smoothing, taps (dots and very short strokes) and the eraser.
//!
//! Everything here works in *screen pixels*, so the result does not depend on the zoom of the
//! page or on its aspect ratio. Callers convert their own coordinates to pixels.

use super::AnnotationKind;
use egui::{Pos2, Rect};
use serde::{Deserialize, Serialize};
use super::PageAnnotation;
use super::sizing::{SizingPrefs, Viewport};

/// Smallest and largest eraser radius that can be chosen, in pixels.
pub const ERASER_MIN_PX: f32 = 2.0;
pub const ERASER_MAX_PX: f32 = 40.0;
/// Default eraser radius, in pixels (the former radius of the sketch eraser).
pub const DEFAULT_ERASER_PX: f32 = 7.0;
/// Default amount of stroke smoothing, from 0 (none) to 1 (the former, strongest, behaviour).
pub const DEFAULT_SMOOTHING: f32 = 0.3;
/// Default sensitivity of the stroke width to the pressure of the pen, from 0 to 1 (see
/// [`super::pen::width_factor`]).
pub const DEFAULT_PRESSURE_SENSITIVITY: f32 = 0.8;

/// Drawing preferences that apply to the PDF pages and to the sketch alike.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InkPrefs {
    /// Radius of the eraser, in pixels.
    pub eraser_px: f32,
    /// Smoothing of freehand strokes, `0.0` (as drawn) to `1.0` (strongest).
    pub smoothing: f32,
    /// Whether the width of a stroke follows the pressure of the pen. Off, every stroke has the
    /// same width, whatever the device. A mouse or a finger has no pressure in any case.
    pub pressure: bool,
    /// How much the width follows the pressure, `0.0` (not at all) to `1.0` (from half to twice
    /// the chosen width).
    pub pressure_sensitivity: f32,
    /// Whether sizes follow the screen or the page.
    pub sizing: SizingPrefs,
    /// The eraser removes whole strokes instead of only the part it passes over.
    pub erase_whole_strokes: bool,
    /// Resting at the end of a pen stroke turns it into a clean line or shape.
    pub hold_to_snap: bool,
}

impl Default for InkPrefs {
    fn default() -> Self {
        Self {
            eraser_px: DEFAULT_ERASER_PX,
            smoothing: DEFAULT_SMOOTHING,
            pressure: true,
            pressure_sensitivity: DEFAULT_PRESSURE_SENSITIVITY,
            sizing: SizingPrefs::default(),
            erase_whole_strokes: false,
            hold_to_snap: true,
        }
    }
}

impl InkPrefs {
    /// The eraser radius, kept within its limits (settings files can be edited by hand).
    pub fn eraser_radius(&self) -> f32 {
        if self.eraser_px.is_finite() {
            self.eraser_px.clamp(ERASER_MIN_PX, ERASER_MAX_PX)
        } else {
            DEFAULT_ERASER_PX
        }
    }

    /// The eraser's reach in logical screen points in this view.
    pub fn eraser_reach(&self, view: Viewport) -> f32 {
        view.to_screen(self.sizing.eraser.resolve(self.eraser_radius(), view))
    }

    /// The smoothing amount, kept within `0.0..=1.0`.
    pub fn smoothing_amount(&self) -> f32 {
        if self.smoothing.is_finite() {
            self.smoothing.clamp(0.0, 1.0)
        } else {
            DEFAULT_SMOOTHING
        }
    }

    /// The pressure sensitivity, kept within `0.0..=1.0`.
    pub fn pressure_amount(&self) -> f32 {
        if self.pressure_sensitivity.is_finite() {
            self.pressure_sensitivity.clamp(0.0, 1.0)
        } else {
            DEFAULT_PRESSURE_SENSITIVITY
        }
    }
}

/// Cleans up a freehand stroke when it is finished.
///
/// `points` are in the coordinates they are stored in and `scale` converts them to screen pixels
/// (`(page width, page height)` for the normalized page coordinates, `(zoom, zoom)` for the
/// sketch). The tolerance is thus the same number of screen pixels in every view.
///
/// Two things are done, both controlled by `smoothing` (`0.0..=1.0`):
///
/// 1. points closer than a fraction of a pixel to the previous one are dropped (hand jitter);
/// 2. corners are cut by a small amount (Chaikin), which rounds the polyline without moving the
///    ends. At `1.0` this is the classic quarter cut; at `0.0` the stroke is kept as it was drawn.
///
/// `widths` are the width factors of the points (or empty). They follow the points: new points
/// get the factor interpolated between their neighbours, and the pressure noise of the pen is
/// averaged out first. The first and last points are always kept, and a stroke of two or more
/// points never turns into fewer than two, so that dots survive.
pub fn smooth_stroke(
    points: &[(f32, f32)],
    widths: &[f32],
    scale: (f32, f32),
    smoothing: f32,
) -> (Vec<(f32, f32)>, Vec<f32>) {
    let widths = if widths.len() == points.len() { widths } else { &[] };
    if points.len() <= 2 {
        return (points.to_vec(), widths.to_vec());
    }
    let s = smoothing.clamp(0.0, 1.0);
    let (sx, sy) = (scale.0.max(1e-6), scale.1.max(1e-6));
    // Position (in pixels) and width factor of each point; the factor is 1 without widths.
    let has_widths = !widths.is_empty();
    let mut factor: Vec<f32> = if has_widths { widths.to_vec() } else { vec![1.0; points.len()] };
    if has_widths {
        // Two passes of a (1, 2, 1) / 4 filter, ends excepted.
        for _ in 0..2 {
            let before = factor.clone();
            for i in 1..factor.len() - 1 {
                factor[i] = 0.25 * before[i - 1] + 0.5 * before[i] + 0.25 * before[i + 1];
            }
        }
    }
    let px: Vec<(f32, f32, f32)> = points
        .iter()
        .zip(&factor)
        .map(|(&(x, y), &w)| (x * sx, y * sy, w))
        .collect();

    // 1. Drop jitter: from a quarter of a pixel (smoothing off) to one and a half.
    let min_gap = 0.25 + 1.25 * s;
    let mut kept = Vec::with_capacity(px.len());
    kept.push(px[0]);
    for &p in &px[1..] {
        let &(lx, ly, _) = kept.last().unwrap();
        if (p.0 - lx).hypot(p.1 - ly) >= min_gap {
            kept.push(p);
        }
    }
    let last = *px.last().unwrap();
    if kept.last() != Some(&last) {
        kept.push(last);
    }
    if kept.len() == 1 {
        kept.push(kept[0]);
    }

    // 2. Cut the corners, by up to a quarter of each segment.
    let ratio = 0.25 * s;
    let out = if ratio < 0.01 || kept.len() <= 2 {
        kept
    } else {
        let mix = |a: (f32, f32, f32), b: (f32, f32, f32), t: f32| {
            ((1.0 - t) * a.0 + t * b.0, (1.0 - t) * a.1 + t * b.1, (1.0 - t) * a.2 + t * b.2)
        };
        let mut cut = Vec::with_capacity(kept.len() * 2);
        cut.push(kept[0]);
        for pair in kept.windows(2) {
            cut.push(mix(pair[0], pair[1], ratio));
            cut.push(mix(pair[0], pair[1], 1.0 - ratio));
        }
        cut.push(*kept.last().unwrap());
        cut
    };

    let points = out.iter().map(|&(x, y, _)| (x / sx, y / sy)).collect();
    let widths = if has_widths { out.iter().map(|&(_, _, w)| w).collect() } else { Vec::new() };
    (points, widths)
}

/// Whether a freehand stroke is a dot: all its points are within half a pixel of each other.
pub fn is_dot(points: &[Pos2]) -> bool {
    points
        .first()
        .is_some_and(|first| points.iter().all(|p| p.distance(*first) < 0.5))
}

/// Distance from `p` to the segment `a`-`b`.
pub fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn cross(o: Pos2, a: Pos2, b: Pos2) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn segments_cross(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    ((d1 > 0.0) != (d2 > 0.0) && d1 != 0.0 && d2 != 0.0)
        && ((d3 > 0.0) != (d4 > 0.0) && d3 != 0.0 && d4 != 0.0)
}

/// Smallest distance between the segments `a`-`b` and `c`-`d`.
pub fn segment_distance(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> f32 {
    if segments_cross(a, b, c, d) {
        return 0.0;
    }
    dist_to_segment(a, c, d)
        .min(dist_to_segment(b, c, d))
        .min(dist_to_segment(c, a, b))
        .min(dist_to_segment(d, a, b))
}

/// The eraser at one frame: it moved from `from` to `to`, and reaches `radius` pixels around.
///
/// Testing the whole path, rather than only where the eraser ended up, keeps a fast sweep from
/// skipping a stroke between two frames, which matters more the smaller the eraser is.
#[derive(Debug, Clone, Copy)]
pub struct EraserProbe {
    pub from: Pos2,
    pub to: Pos2,
    pub radius: f32,
}

impl EraserProbe {
    /// A stationary eraser (a click).
    #[cfg(test)]
    pub fn at(p: Pos2, radius: f32) -> Self {
        Self { from: p, to: p, radius }
    }

    /// An eraser that came from `to - delta` (the movement since the previous frame).
    pub fn sweep(to: Pos2, delta: egui::Vec2, radius: f32) -> Self {
        Self { from: to - delta, to, radius }
    }

    fn near_segment(&self, a: Pos2, b: Pos2, extra: f32) -> bool {
        segment_distance(self.from, self.to, a, b) <= self.radius + extra
    }

    fn touches_rect(&self, rect: Rect) -> bool {
        let r = rect.expand(self.radius);
        if r.contains(self.from) || r.contains(self.to) {
            return true;
        }
        let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
        (0..4).any(|i| segments_cross(self.from, self.to, corners[i], corners[(i + 1) % 4]))
    }
}

/// Whether the eraser touches an annotation.
///
/// `points` are the annotation's points in screen pixels, `width` its stroke width in pixels and
/// `text_rect` the screen rectangle of a text box. Highlights, tape and text boxes are filled
/// shapes, so touching their inside is enough; strokes and outlines must be touched on the line.
/// Images are never erased.
pub fn eraser_touches(
    kind: AnnotationKind,
    points: &[Pos2],
    width: f32,
    text_rect: Option<Rect>,
    probe: &EraserProbe,
) -> bool {
    let ends = || (points.len() >= 2).then(|| (points[0], *points.last().unwrap()));
    let half = width * 0.5;
    match kind {
        AnnotationKind::Freehand => match points.len() {
            0 => false,
            1 => probe.near_segment(points[0], points[0], half),
            _ => points.windows(2).any(|w| probe.near_segment(w[0], w[1], half)),
        },
        AnnotationKind::Line | AnnotationKind::Arrow => {
            ends().is_some_and(|(a, b)| probe.near_segment(a, b, half))
        }
        AnnotationKind::Underline => ends().is_some_and(|(a, b)| {
            let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
            probe.near_segment(Pos2::new(x0, a.y), Pos2::new(x1, a.y), half)
        }),
        AnnotationKind::Rect => ends().is_some_and(|(a, b)| {
            let r = Rect::from_two_pos(a, b);
            let c = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
            (0..4).any(|i| probe.near_segment(c[i], c[(i + 1) % 4], half))
        }),
        AnnotationKind::Circle => ends().is_some_and(|(a, b)| {
            let r = Rect::from_two_pos(a, b);
            let (center, radius) = (r.center(), r.width().min(r.height()) * 0.5);
            // The eraser path spans a range of distances from the center; the outline is hit
            // when that range meets the ring `radius ± reach`.
            let reach = probe.radius + half;
            let nearest = dist_to_segment(center, probe.from, probe.to);
            let farthest = center.distance(probe.from).max(center.distance(probe.to));
            farthest >= radius - reach && nearest <= radius + reach
        }),
        AnnotationKind::Highlight | AnnotationKind::Tape => {
            ends().is_some_and(|(a, b)| probe.touches_rect(Rect::from_two_pos(a, b)))
        }
        AnnotationKind::TextBox => text_rect.is_some_and(|r| probe.touches_rect(r)),
        AnnotationKind::Image => false,
    }
}

/// Slider for the eraser size, the same in every place that offers it. Returns whether it changed.
pub fn eraser_size_ui(ui: &mut egui::Ui, prefs: &mut InkPrefs) -> bool {
    let before = prefs.eraser_px;
    ui.add(
        egui::Slider::new(&mut prefs.eraser_px, ERASER_MIN_PX..=ERASER_MAX_PX)
            .suffix(prefs.sizing.eraser.unit())
            .step_by(1.0),
    )
    .on_hover_text(
        "Radius of the eraser, on the PDF pages and in the sketch.",
    );
    prefs.eraser_px != before
}

/// The parts of a freehand stroke that the eraser leaves, or `None` if it does not touch it.
/// `screen` are the stroke's points in screen space; cuts are applied to the stored points.
pub fn erase_freehand(
    ann: &PageAnnotation,
    screen: &[Pos2],
    width: f32,
    probe: &EraserProbe,
) -> Option<Vec<PageAnnotation>> {
    if !eraser_touches(AnnotationKind::Freehand, screen, width, None, probe) {
        return None;
    }
    let count = screen.len().min(ann.points.len());
    let reach = probe.radius + width * 0.5;
    let inside = |p: Pos2| dist_to_segment(p, probe.from, probe.to) <= reach;
    let has_widths = ann.widths.len() == ann.points.len();
    // Stored point, width factor and screen position at `t` along segment `i`.
    let at = |i: usize, t: f32| {
        let (a, b) = (ann.points[i], ann.points[i + 1]);
        let mix = |x: f32, y: f32| x + (y - x) * t;
        let factor = has_widths.then(|| mix(ann.widths[i], ann.widths[i + 1]));
        let on_screen = screen[i] + (screen[i + 1] - screen[i]) * t;
        ((mix(a.0, b.0), mix(a.1, b.1)), factor, on_screen)
    };
    let mut pieces = Vec::new();
    let mut run = Vec::new();
    let mut close = |run: &mut Vec<((f32, f32), Option<f32>, Pos2)>| {
        let length: f32 = run.windows(2).map(|w| w[0].2.distance(w[1].2)).sum();
        // Crumbs too short to see are not kept.
        if run.len() >= 2 && length >= 1.0 {
            let mut piece = ann.clone();
            piece.points = run.iter().map(|r| r.0).collect();
            piece.widths = run.iter().filter_map(|r| r.1).collect();
            piece.native_source = None;
            pieces.push(piece);
        }
        run.clear();
    };
    for i in 0..count.saturating_sub(1) {
        let length = screen[i].distance(screen[i + 1]);
        let steps = (length / (reach * 0.25).max(0.5)).ceil().max(1.0) as usize;
        let mut last = (0.0, inside(screen[i]));
        if i == 0 && !last.1 {
            run.push(at(0, 0.0));
        }
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let now = inside(screen[i] + (screen[i + 1] - screen[i]) * t);
            if now != last.1 {
                // Bisect for the edge of the eraser between the two samples.
                let (mut out, mut within) = if now { (last.0, t) } else { (t, last.0) };
                for _ in 0..10 {
                    let mid = (out + within) * 0.5;
                    if inside(at(i, mid).2) {
                        within = mid;
                    } else {
                        out = mid;
                    }
                }
                run.push(at(i, out));
                if now {
                    close(&mut run);
                }
            }
            if k == steps && !now {
                run.push(at(i, 1.0));
            }
            last = (t, now);
        }
    }
    close(&mut run);
    Some(pieces)
}

/// Slider for the stroke smoothing, as a percentage. Returns whether it changed.
pub fn smoothing_ui(ui: &mut egui::Ui, prefs: &mut InkPrefs) -> bool {
    let before = prefs.smoothing;
    let mut percent = (prefs.smoothing_amount() * 100.0).round();
    if ui
        .add(egui::Slider::new(&mut percent, 0.0..=100.0).suffix(" %").step_by(1.0))
        .on_hover_text("0 % keeps the line exactly as drawn; higher values round it off more")
        .changed()
    {
        prefs.smoothing = percent / 100.0;
    }
    prefs.smoothing != before
}

/// Controls for the pressure sensitivity of strokes: a switch and how strongly it acts. Returns
/// whether something changed.
pub fn pressure_ui(ui: &mut egui::Ui, prefs: &mut InkPrefs) -> bool {
    let mut changed = false;
    changed |= ui
        .checkbox(&mut prefs.pressure, "Pressure-sensitive strokes")
        .on_hover_text(
            "With a pen tablet, the stroke gets wider the harder you press. Off, every stroke has the same width, as with a mouse.",
        )
        .changed();
    ui.add_enabled_ui(prefs.pressure, |ui| {
        ui.horizontal(|ui| {
            ui.label("Pressure sensitivity:");
            let mut percent = (prefs.pressure_amount() * 100.0).round();
            if ui
                .add(egui::Slider::new(&mut percent, 0.0..=100.0).suffix(" %").step_by(1.0))
                .on_hover_text("How much the width follows the pressure: at 100 % from half to twice the chosen width")
                .changed()
            {
                prefs.pressure_sensitivity = percent / 100.0;
                changed = true;
            }
        });
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(x: f32, y: f32) -> Pos2 {
        Pos2::new(x, y)
    }

    /// A hand-drawn-looking wave: `n` points over `len` pixels, in pixel units.
    fn wave(n: usize, len: f32) -> Vec<(f32, f32)> {
        (0..n)
            .map(|i| {
                let x = len * i as f32 / (n - 1) as f32;
                (x, 6.0 * (x / 9.0).sin())
            })
            .collect()
    }

    /// Smooths without widths, in pixels.
    fn smooth(points: &[(f32, f32)], smoothing: f32) -> Vec<(f32, f32)> {
        smooth_stroke(points, &[], (1.0, 1.0), smoothing).0
    }

    fn max_dev(a: &[(f32, f32)], b: &[(f32, f32)]) -> f32 {
        // Largest distance from a point of `a` to the polyline `b`.
        let pb: Vec<Pos2> = b.iter().map(|&(x, y)| pos(x, y)).collect();
        a.iter()
            .map(|&(x, y)| {
                pb.windows(2)
                    .map(|w| dist_to_segment(pos(x, y), w[0], w[1]))
                    .fold(f32::MAX, f32::min)
            })
            .fold(0.0, f32::max)
    }

    #[test]
    fn smoothing_off_keeps_the_stroke_as_drawn() {
        let raw = wave(60, 200.0);
        let out = smooth(&raw, 0.0);
        assert_eq!(out.first(), raw.first());
        assert_eq!(out.last(), raw.last());
        assert!(max_dev(&raw, &out) < 0.01, "off must not move the line");
    }

    #[test]
    fn default_smoothing_is_much_gentler_than_full_smoothing() {
        // A coarse stroke (every 4 px) with a sharp turn, like fast handwriting.
        let raw: Vec<(f32, f32)> = (0..40)
            .map(|i| {
                let x = i as f32 * 4.0;
                (x, if i % 2 == 0 { 0.0 } else { 5.0 })
            })
            .collect();
        let full = smooth(&raw, 1.0);
        let gentle = smooth(&raw, DEFAULT_SMOOTHING);
        let (d_full, d_gentle) = (max_dev(&raw, &full), max_dev(&raw, &gentle));
        assert!(d_gentle < d_full * 0.5, "gentle {d_gentle} vs full {d_full}");
        assert!(d_gentle < 0.6, "the default moves the line by {d_gentle}px");
    }

    #[test]
    fn ends_are_kept_and_dots_survive() {
        let raw = wave(30, 90.0);
        for s in [0.0, 0.3, 1.0] {
            let out = smooth(&raw, s);
            assert_eq!(out.first(), raw.first());
            assert_eq!(out.last(), raw.last());
        }
        // Many identical points (a pen resting on the page) still make a stroke of 2 points.
        let rest = vec![(5.0, 5.0); 20];
        for s in [0.0, 0.3, 1.0] {
            let out = smooth(&rest, s);
            assert!(out.len() >= 2, "{out:?}");
            assert!(out.iter().all(|&p| p == (5.0, 5.0)));
        }
        assert_eq!(smooth(&[(1.0, 1.0), (1.0, 1.0)], 1.0).len(), 2);
    }

    #[test]
    fn tolerance_is_in_screen_pixels_whatever_the_page_size() {
        // The same hand movement (in pixels) on a small and on a big page, in normalized units.
        let px = wave(80, 120.0);
        for (w, h) in [(300.0, 400.0), (1500.0, 2000.0)] {
            let norm: Vec<(f32, f32)> = px.iter().map(|&(x, y)| (x / w, y / h)).collect();
            let out = smooth_stroke(&norm, &[], (w, h), DEFAULT_SMOOTHING).0;
            let back: Vec<(f32, f32)> = out.iter().map(|&(x, y)| (x * w, y * h)).collect();
            assert!(max_dev(&px, &back) < 0.6, "page {w}x{h}");
        }
    }

    #[test]
    fn a_dot_is_a_stroke_that_never_leaves_its_spot() {
        assert!(is_dot(&[pos(1.0, 1.0), pos(1.2, 1.1)]));
        assert!(!is_dot(&[pos(1.0, 1.0), pos(3.0, 1.0)]));
    }

    #[test]
    fn widths_follow_the_points_through_smoothing() {
        let raw: Vec<(f32, f32)> = (0..40).map(|i| (i as f32 * 3.0, (i as f32 * 0.7).sin() * 4.0)).collect();
        // A pressure ramp from 0.5 to 2.0.
        let widths: Vec<f32> = (0..40).map(|i| 0.5 + 1.5 * i as f32 / 39.0).collect();
        for s in [0.0, 0.3, 1.0] {
            let (pts, w) = smooth_stroke(&raw, &widths, (1.0, 1.0), s);
            assert_eq!(pts.len(), w.len(), "smoothing {s}");
            assert_eq!(pts.first(), raw.first());
            assert_eq!(pts.last(), raw.last());
            assert!((w[0] - 0.5).abs() < 1e-5 && (w[w.len() - 1] - 2.0).abs() < 1e-5, "ends keep their width");
            assert!(w.windows(2).all(|p| p[1] >= p[0] - 1e-4), "still a ramp at {s}: {w:?}");
        }
        // Mismatched or empty widths are ignored rather than trusted.
        assert!(smooth_stroke(&raw, &widths[..5], (1.0, 1.0), 0.3).1.is_empty());
        assert!(smooth_stroke(&raw, &[], (1.0, 1.0), 0.3).1.is_empty());
        // Pressure noise is averaged out: a jittery reading is calmer afterwards.
        let noisy: Vec<f32> = (0..40).map(|i| if i % 2 == 0 { 1.0 } else { 1.4 }).collect();
        let (_, calm) = smooth_stroke(&raw, &noisy, (1.0, 1.0), 0.0);
        let spread = |v: &[f32]| v[2..v.len() - 2].iter().fold(0.0_f32, |m, x| m.max((x - 1.2).abs()));
        assert!(spread(&calm) < spread(&noisy) * 0.5, "{calm:?}");
    }

    #[test]
    fn prefs_are_clamped_and_old_settings_load() {
        let p = InkPrefs { eraser_px: 500.0, smoothing: -3.0, pressure_sensitivity: 9.0, ..Default::default() };
        assert_eq!((p.eraser_radius(), p.smoothing_amount(), p.pressure_amount()), (ERASER_MAX_PX, 0.0, 1.0));
        let p = InkPrefs { eraser_px: f32::NAN, smoothing: f32::NAN, pressure_sensitivity: f32::NAN, pressure: true, ..InkPrefs::default() };
        assert_eq!(
            (p.eraser_radius(), p.smoothing_amount(), p.pressure_amount()),
            (DEFAULT_ERASER_PX, DEFAULT_SMOOTHING, DEFAULT_PRESSURE_SENSITIVITY)
        );
        assert!(InkPrefs::default().pressure, "pressure sensitivity is on unless switched off");
        // Settings saved before pressure existed get it on; a partial entry keeps the rest.
        let partial: InkPrefs = serde_json::from_str(r#"{"eraser_px": 9.0}"#).unwrap();
        assert!(partial.pressure && partial.pressure_sensitivity == DEFAULT_PRESSURE_SENSITIVITY);
        let off: InkPrefs = serde_json::from_str(r#"{"pressure": false}"#).unwrap();
        assert!(!off.pressure);
        let loaded: InkPrefs = serde_json::from_str("{}").unwrap();
        assert_eq!(loaded, InkPrefs::default());
    }

    #[test]
    fn eraser_removes_only_the_line_it_touches() {
        // Three lines of handwriting, 28 px apart.
        let line = |y: f32| vec![pos(0.0, y), pos(100.0, y)];
        let (a, b, c) = (line(20.0), line(48.0), line(76.0));
        let probe = EraserProbe::at(pos(50.0, 48.0), DEFAULT_ERASER_PX);
        let hit = |pts: &[Pos2]| eraser_touches(AnnotationKind::Freehand, pts, 2.5, None, &probe);
        assert!(hit(&b));
        assert!(!hit(&a) && !hit(&c), "the neighbouring lines must survive");
        // Just inside and just outside the reach (radius + half the stroke width).
        let reach = DEFAULT_ERASER_PX + 1.25;
        let near = EraserProbe::at(pos(50.0, 48.0 + reach - 0.1), DEFAULT_ERASER_PX);
        let far = EraserProbe::at(pos(50.0, 48.0 + reach + 0.1), DEFAULT_ERASER_PX);
        assert!(eraser_touches(AnnotationKind::Freehand, &b, 2.5, None, &near));
        assert!(!eraser_touches(AnnotationKind::Freehand, &b, 2.5, None, &far));
    }

    #[test]
    fn eraser_hits_between_the_vertices_of_a_stroke() {
        // A long segment with no vertex near the eraser: the former point-only test missed it.
        let stroke = vec![pos(0.0, 0.0), pos(200.0, 0.0)];
        let probe = EraserProbe::at(pos(100.0, 3.0), 4.0);
        assert!(eraser_touches(AnnotationKind::Freehand, &stroke, 2.0, None, &probe));
    }

    #[test]
    fn a_fast_sweep_does_not_skip_a_thin_stroke() {
        let stroke = vec![pos(50.0, -30.0), pos(50.0, 30.0)];
        // The eraser jumped 80 px in one frame, from x = 10 to x = 90, across the stroke.
        let jump = EraserProbe::sweep(pos(90.0, 0.0), egui::vec2(80.0, 0.0), 3.0);
        assert!(eraser_touches(AnnotationKind::Freehand, &stroke, 2.0, None, &jump));
        // Same end point without the sweep: missed, which is what the sweep fixes.
        let still = EraserProbe::at(pos(90.0, 0.0), 3.0);
        assert!(!eraser_touches(AnnotationKind::Freehand, &stroke, 2.0, None, &still));
        // A sweep that passes beside the stroke does not hit it.
        let beside = EraserProbe::sweep(pos(90.0, 50.0), egui::vec2(80.0, 0.0), 3.0);
        assert!(!eraser_touches(AnnotationKind::Freehand, &stroke, 2.0, None, &beside));
    }

    #[test]
    fn dots_are_erased_by_touching_them() {
        let dot = vec![pos(10.0, 10.0), pos(10.0, 10.0)];
        let on = EraserProbe::at(pos(14.0, 10.0), DEFAULT_ERASER_PX);
        let off = EraserProbe::at(pos(40.0, 10.0), DEFAULT_ERASER_PX);
        assert!(eraser_touches(AnnotationKind::Freehand, &dot, 3.0, None, &on));
        assert!(!eraser_touches(AnnotationKind::Freehand, &dot, 3.0, None, &off));
    }

    #[test]
    fn shapes_are_erased_on_their_outline_and_filled_ones_inside() {
        let (a, b) = (pos(0.0, 0.0), pos(100.0, 60.0));
        let pts = [a, b];
        let inside = EraserProbe::at(pos(50.0, 30.0), 5.0);
        let on_edge = EraserProbe::at(pos(50.0, 2.0), 5.0);
        let kind = |k, p: &EraserProbe| eraser_touches(k, &pts, 2.0, None, p);
        // Outlines: the inside of a rectangle or circle is not touched, the line is.
        assert!(!kind(AnnotationKind::Rect, &inside) && kind(AnnotationKind::Rect, &on_edge));
        assert!(!kind(AnnotationKind::Circle, &EraserProbe::at(pos(50.0, 30.0), 5.0)));
        assert!(kind(AnnotationKind::Circle, &EraserProbe::at(pos(50.0, 59.0), 5.0)));
        // A diagonal line is no longer erased from anywhere in its bounding box.
        assert!(!kind(AnnotationKind::Line, &EraserProbe::at(pos(95.0, 5.0), 5.0)));
        assert!(kind(AnnotationKind::Line, &EraserProbe::at(pos(50.0, 31.0), 5.0)));
        // Filled shapes are erased from inside.
        assert!(kind(AnnotationKind::Highlight, &inside) && kind(AnnotationKind::Tape, &inside));
        // Underline: the line at the height of the first point.
        assert!(kind(AnnotationKind::Underline, &EraserProbe::at(pos(50.0, 2.0), 5.0)));
        assert!(!kind(AnnotationKind::Underline, &EraserProbe::at(pos(50.0, 30.0), 5.0)));
        // Images are left alone, text boxes use their rectangle.
        assert!(!kind(AnnotationKind::Image, &inside));
        let text = Rect::from_min_size(pos(10.0, 10.0), egui::vec2(50.0, 20.0));
        let t = |p: &EraserProbe| eraser_touches(AnnotationKind::TextBox, &[], 2.0, Some(text), p);
        assert!(t(&EraserProbe::at(pos(30.0, 20.0), 5.0)));
        assert!(!t(&EraserProbe::at(pos(30.0, 60.0), 5.0)));
    }
}
