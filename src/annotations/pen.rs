//! The pen at work: reading its samples and pressure, building a freehand stroke from them and
//! drawing strokes whose width varies. Shared by the PDF pages and the sketch.
//!
//! A stroke keeps, next to its points, one *width factor* per point (see
//! [`PageAnnotation::widths`]): `1.0` is the width chosen in the app, `2.0` twice that. A stroke
//! without factors has a constant width, which is what a mouse, a finger, or a pen with pressure
//! switched off in the settings makes.

use super::ink::{self, InkPrefs};
use super::PageAnnotation;
use egui::{Color32, Mesh, Painter, Pos2, Shape, Vec2};

/// Width factor for a pen pressure (`0.0..=1.0`): `2^((2p - 1) * sensitivity)`.
///
/// Half pressure draws the width chosen in the app. At full sensitivity the lightest touch draws
/// half of it and the hardest twice that; at no sensitivity the width does not depend on pressure.
/// The exponent makes the same pressure change look the same whether the pen is light or heavy.
pub fn width_factor(pressure: f32, sensitivity: f32) -> f32 {
    let p = pressure.clamp(0.0, 1.0);
    2f32.powf((2.0 * p - 1.0) * sensitivity.clamp(0.0, 1.0))
}

/// One reading of the pen: where it is, and how hard it presses if the device says so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenSample {
    pub pos: Pos2,
    pub pressure: Option<f32>,
}

/// Every reading of the pen during this frame, oldest first.
///
/// A frame can hold several of them (a pen reports faster than the screen is refreshed), and using
/// them all follows the hand more closely than the position at the end of the frame. Pressure is
/// only there for touch events, which is what a pen on a tablet makes; other pointers (a mouse)
/// give positions without pressure. Only the first touch of the frame is followed, like the
/// pointer that egui-winit derives from touches.
pub fn frame_samples(input: &egui::InputState) -> Vec<PenSample> {
    let mut first = None;
    let mut samples = Vec::new();
    for event in &input.events {
        if let egui::Event::Touch { id, pos, force, .. } = event
            && *first.get_or_insert(*id) == *id
        {
            samples.push(PenSample {
                pos: *pos,
                pressure: force.filter(|f| f.is_finite()),
            });
        }
    }
    if samples.is_empty() {
        samples.extend(input.events.iter().filter_map(|event| match event {
            egui::Event::PointerMoved(pos) => Some(PenSample {
                pos: *pos,
                pressure: None,
            }),
            _ => None,
        }));
    }
    samples
}

/// A sample in the coordinates the stroke is stored in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TracePoint {
    pub pt: (f32, f32),
    pub pressure: Option<f32>,
}

/// The path of the pen since it touched down.
///
/// egui only calls a movement a *drag* once the pointer is a few pixels from where it was
/// pressed, and what happened before that is not reported. Without this record the first few
/// pixels of every stroke (and their pressure) were lost, and a very short stroke (a tick, a
/// comma) did not exist.
#[derive(Debug, Clone, Default)]
pub struct PenTrace {
    points: Vec<TracePoint>,
}

impl PenTrace {
    /// Call it every frame. `pressed` is true on the frame the button went down on the canvas,
    /// `down` while it is held there, and `samples` are the readings of the frame.
    pub fn track(&mut self, pressed: bool, down: bool, samples: &[TracePoint]) {
        if pressed {
            self.points.clear();
        }
        if down {
            for s in samples {
                if self.points.last().map(|last| last.pt) != Some(s.pt) {
                    self.points.push(*s);
                }
            }
        }
    }

    /// Hands over the recorded path and starts a new one.
    pub fn take(&mut self) -> Vec<TracePoint> {
        std::mem::take(&mut self.points)
    }
}

/// Factors for `samples`, or none when pressure is off or the device gave no pressure at all.
/// A reading without pressure takes the one before it.
fn factors(samples: &[TracePoint], prefs: &InkPrefs) -> Vec<f32> {
    if !prefs.pressure || samples.iter().all(|s| s.pressure.is_none()) {
        return Vec::new();
    }
    let sensitivity = prefs.pressure_amount();
    let mut last = samples
        .iter()
        .find_map(|s| s.pressure)
        .map_or(1.0, |p| width_factor(p, sensitivity));
    samples
        .iter()
        .map(|s| {
            if let Some(p) = s.pressure {
                last = width_factor(p, sensitivity);
            }
            last
        })
        .collect()
}

/// Starts the freehand stroke `ann` from what the pen did since it touched down. With nothing
/// recorded it starts, as a dot, at `at`.
pub fn seed_stroke(
    ann: &mut PageAnnotation,
    trace: &[TracePoint],
    at: (f32, f32),
    prefs: &InkPrefs,
) {
    let mut samples = trace.to_vec();
    if samples.is_empty() {
        samples.push(TracePoint { pt: at, pressure: None });
    }
    if samples.len() == 1 {
        samples.push(samples[0]);
    }
    ann.points = samples.iter().map(|s| s.pt).collect();
    ann.widths = factors(&samples, prefs);
}

/// Adds a reading to the stroke being drawn.
pub fn extend_stroke(ann: &mut PageAnnotation, sample: TracePoint, prefs: &InkPrefs) {
    if ann.points.last() == Some(&sample.pt) {
        return;
    }
    ann.points.push(sample.pt);
    // Whether the stroke follows the pressure was decided when it started.
    if let Some(&last) = ann.widths.last() {
        let factor = sample
            .pressure
            .map_or(last, |p| width_factor(p, prefs.pressure_amount()));
        ann.widths.push(factor);
    }
}

/// Makes `ann` the stroke of a tap, a press and release that egui reports as a click because the
/// pointer moved only a few pixels, so no stroke was started. A pen that did not move at all
/// leaves a dot at the release point, as wide as it was pressed; one that moved a little leaves
/// that short stroke.
pub fn tap_stroke(
    ann: &mut PageAnnotation,
    trace: &[TracePoint],
    release: (f32, f32),
    prefs: &InkPrefs,
) {
    if trace.len() >= 2 {
        let mut path = trace.to_vec();
        if path.last().map(|s| s.pt) != Some(release) {
            path.push(TracePoint { pt: release, pressure: None });
        }
        seed_stroke(ann, &path, release, prefs);
        return;
    }
    let pressure = trace.first().and_then(|s| s.pressure);
    seed_stroke(
        ann,
        &[TracePoint { pt: release, pressure }],
        release,
        prefs,
    );
}

/// Finishes the freehand stroke `ann`: smooths it (see [`ink::smooth_stroke`]), widths included.
/// `scale` converts the stored coordinates to screen pixels.
pub fn finish_stroke(ann: &mut PageAnnotation, scale: (f32, f32), prefs: &InkPrefs) {
    let (points, mut widths) =
        ink::smooth_stroke(&ann.points, &ann.widths, scale, prefs.smoothing_amount());
    ann.points = points;
    // A device that reports no pressure at all (always zero) would make every stroke thin: treat
    // a stroke that never left the lightest touch as having no pressure.
    let lightest = width_factor(0.0, prefs.pressure_amount());
    if widths.iter().all(|w| (w - lightest).abs() < 1e-3) {
        widths.clear();
    }
    ann.widths = widths;
}

/// Draws a freehand stroke: `thickness` pixels wide, or, with a factor per point in `widths`, as
/// wide as the factor says at each point. A dot is a disc. The ends are round.
pub fn paint_freehand(
    painter: &Painter,
    points: &[Pos2],
    thickness: f32,
    widths: &[f32],
    color: Color32,
) {
    if points.is_empty() {
        return;
    }
    let varies = widths.len() == points.len() && points.len() >= 2;
    if !varies {
        if ink::is_dot(points) {
            painter.circle_filled(points[0], thickness * 0.5, color);
        } else if points.len() >= 2 {
            painter.add(Shape::line(
                points.to_vec(),
                egui::Stroke::new(thickness, color),
            ));
        }
        return;
    }
    // Never thinner than a hairline, however light the touch.
    let half: Vec<f32> = widths.iter().map(|w| (thickness * w * 0.5).max(0.375)).collect();
    if ink::is_dot(points) {
        let mean = half.iter().sum::<f32>() / half.len() as f32;
        painter.circle_filled(points[0], mean, color);
        return;
    }
    painter.add(Shape::mesh(ribbon_mesh(points, &half, color)));
    painter.circle_filled(points[0], half[0], color);
    painter.circle_filled(points[points.len() - 1], half[half.len() - 1], color);
}

/// The outline of a stroke whose half width is `half[i]` at `points[i]`, as a triangle mesh with
/// a one pixel anti-aliased edge (a mesh is not anti-aliased by egui on its own). Corners are
/// mitered, with the miter limited so that a sharp turn cannot spike.
pub fn ribbon_mesh(points: &[Pos2], half: &[f32], color: Color32) -> Mesh {
    let mut pts: Vec<Pos2> = Vec::with_capacity(points.len());
    let mut hw: Vec<f32> = Vec::with_capacity(points.len());
    for (&p, &h) in points.iter().zip(half) {
        if pts.last().is_none_or(|last| last.distance(p) > 0.05) {
            pts.push(p);
            hw.push(h);
        }
    }
    let mut mesh = Mesh::default();
    let n = pts.len();
    if n < 2 {
        return mesh;
    }
    let segment_normal = |a: Pos2, b: Pos2| -> Vec2 {
        let d = (b - a).normalized();
        Vec2::new(-d.y, d.x)
    };
    let normals: Vec<Vec2> = pts.windows(2).map(|w| segment_normal(w[0], w[1])).collect();

    mesh.reserve_vertices(4 * n);
    mesh.reserve_triangles(6 * (n - 1));
    for i in 0..n {
        let normal = if i == 0 {
            normals[0]
        } else if i == n - 1 {
            normals[n - 2]
        } else {
            let sum = normals[i - 1] + normals[i];
            if sum.length() < 1e-3 {
                normals[i]
            } else {
                let mid = sum.normalized();
                mid / mid.dot(normals[i]).max(0.5)
            }
        };
        let h = hw[i];
        let inner = (h - 0.5).max(0.0);
        let outer = h + 0.5;
        // Below one pixel of width the line cannot be opaque: fade it by its coverage.
        let core = if h >= 0.5 { color } else { color.gamma_multiply(2.0 * h) };
        mesh.colored_vertex(pts[i] + normal * outer, Color32::TRANSPARENT);
        mesh.colored_vertex(pts[i] + normal * inner, core);
        mesh.colored_vertex(pts[i] - normal * inner, core);
        mesh.colored_vertex(pts[i] - normal * outer, Color32::TRANSPARENT);
    }
    for i in 0..n - 1 {
        let (a, b) = (4 * i as u32, 4 * (i as u32 + 1));
        for k in 0..3 {
            mesh.add_triangle(a + k, a + k + 1, b + k);
            mesh.add_triangle(a + k + 1, b + k + 1, b + k);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annotations::AnnotationKind;

    fn blank() -> PageAnnotation {
        PageAnnotation {
            kind: AnnotationKind::Freehand,
            color: [0, 0, 0],
            points: Vec::new(),
            widths: Vec::new(),
            text: String::new(),
            font_size: 18.0,
            bold: false,
            italic: false,
            stroke_width: 2.5,
            native_source: None,
        }
    }

    fn tp(x: f32, y: f32, pressure: Option<f32>) -> TracePoint {
        TracePoint { pt: (x, y), pressure }
    }

    fn pos(x: f32, y: f32) -> Pos2 {
        Pos2::new(x, y)
    }

    #[test]
    fn pressure_maps_to_width_around_the_chosen_width() {
        assert!((width_factor(0.5, 1.0) - 1.0).abs() < 1e-6, "half pressure is the chosen width");
        assert!((width_factor(0.0, 1.0) - 0.5).abs() < 1e-6);
        assert!((width_factor(1.0, 1.0) - 2.0).abs() < 1e-6);
        assert!((width_factor(0.3, 0.0) - 1.0).abs() < 1e-6, "no sensitivity, no variation");
        // In between: smoother with a lower sensitivity, and always increasing.
        assert!((width_factor(1.0, 0.5) - 2f32.sqrt()).abs() < 1e-5);
        let mut last = 0.0;
        for i in 0..=20 {
            let f = width_factor(i as f32 / 20.0, 0.8);
            assert!(f > last);
            last = f;
        }
        // Out of range readings are clamped.
        assert_eq!(width_factor(7.0, 1.0), width_factor(1.0, 1.0));
        assert_eq!(width_factor(-1.0, 1.0), width_factor(0.0, 1.0));
    }

    #[test]
    fn the_default_width_sits_a_little_below_the_middle_of_the_slider() {
        use crate::annotations::{DEFAULT_ANNOTATION_STROKE_WIDTH, MAX_STROKE_WIDTH, MIN_STROKE_WIDTH};
        // The thickness sliders are logarithmic: where the default sits along them.
        let position = (DEFAULT_ANNOTATION_STROKE_WIDTH.ln() - MIN_STROKE_WIDTH.ln())
            / (MAX_STROKE_WIDTH.ln() - MIN_STROKE_WIDTH.ln());
        assert!((0.35..0.5).contains(&position), "the default is at {position} of the slider");
        // And with pressure the default width stays in range at both ends of the pressure.
        let (light, hard) = (width_factor(0.0, 0.8), width_factor(1.0, 0.8));
        assert!(DEFAULT_ANNOTATION_STROKE_WIDTH * light > MIN_STROKE_WIDTH);
        assert!(DEFAULT_ANNOTATION_STROKE_WIDTH * hard < MAX_STROKE_WIDTH);
    }

    #[test]
    fn a_stroke_follows_the_pressure_of_its_samples() {
        let prefs = InkPrefs { pressure_sensitivity: 1.0, ..InkPrefs::default() };
        let mut ann = blank();
        seed_stroke(&mut ann, &[tp(0.0, 0.0, Some(0.2)), tp(1.0, 0.0, Some(0.4))], (0.0, 0.0), &prefs);
        extend_stroke(&mut ann, tp(2.0, 0.0, Some(0.8)), &prefs);
        extend_stroke(&mut ann, tp(2.0, 0.0, Some(0.9)), &prefs); // same place: ignored
        extend_stroke(&mut ann, tp(3.0, 0.0, None), &prefs); // no reading: keeps the last
        assert_eq!(ann.points.len(), 4);
        assert_eq!(ann.widths.len(), 4);
        let expect = [0.2, 0.4, 0.8, 0.8].map(|p| width_factor(p, 1.0));
        for (w, e) in ann.widths.iter().zip(expect) {
            assert!((w - e).abs() < 1e-6, "{:?}", ann.widths);
        }
    }

    #[test]
    fn without_pressure_the_stroke_is_as_wide_everywhere() {
        let mut ann = blank();
        // A mouse: no pressure in the samples.
        seed_stroke(&mut ann, &[tp(0.0, 0.0, None), tp(1.0, 0.0, None)], (0.0, 0.0), &InkPrefs::default());
        extend_stroke(&mut ann, tp(2.0, 0.0, None), &InkPrefs::default());
        assert_eq!(ann.points.len(), 3);
        assert!(ann.widths.is_empty());
        // A pen, but pressure switched off in the settings.
        let off = InkPrefs { pressure: false, ..InkPrefs::default() };
        let mut ann = blank();
        seed_stroke(&mut ann, &[tp(0.0, 0.0, Some(0.9)), tp(1.0, 0.0, Some(0.9))], (0.0, 0.0), &off);
        extend_stroke(&mut ann, tp(2.0, 0.0, Some(0.1)), &off);
        assert!(ann.widths.is_empty(), "disabled: works like before");
    }

    #[test]
    fn seeding_always_gives_a_drawable_stroke() {
        let prefs = InkPrefs::default();
        let mut ann = blank();
        seed_stroke(&mut ann, &[], (5.0, 6.0), &prefs);
        assert_eq!(ann.points, vec![(5.0, 6.0), (5.0, 6.0)]);
        seed_stroke(&mut ann, &[tp(1.0, 1.0, Some(0.5))], (9.0, 9.0), &prefs);
        assert_eq!(ann.points, vec![(1.0, 1.0), (1.0, 1.0)]);
        assert_eq!(ann.widths.len(), 2, "a single reading still gives a pressure dot");
    }

    #[test]
    fn a_tap_is_a_dot_as_wide_as_it_was_pressed() {
        let prefs = InkPrefs { pressure_sensitivity: 1.0, ..InkPrefs::default() };
        let mut soft = blank();
        tap_stroke(&mut soft, &[tp(3.0, 4.0, Some(0.1))], (3.0, 4.0), &prefs);
        let mut hard = blank();
        tap_stroke(&mut hard, &[tp(3.0, 4.0, Some(0.9))], (3.0, 4.0), &prefs);
        assert_eq!(soft.points, vec![(3.0, 4.0), (3.0, 4.0)]);
        assert!(hard.widths[0] > 2.0 * soft.widths[0], "{:?} vs {:?}", soft.widths, hard.widths);
        // Without pressure or with none recorded: a plain dot.
        let mut plain = blank();
        tap_stroke(&mut plain, &[], (3.0, 4.0), &prefs);
        assert_eq!(plain.points, vec![(3.0, 4.0), (3.0, 4.0)]);
        assert!(plain.widths.is_empty());
        // A wiggle is a stroke.
        let mut wiggle = blank();
        tap_stroke(&mut wiggle, &[tp(1.0, 1.0, None), tp(2.0, 1.5, None)], (3.0, 2.0), &prefs);
        assert_eq!(wiggle.points, vec![(1.0, 1.0), (2.0, 1.5), (3.0, 2.0)]);
    }

    #[test]
    fn finishing_smooths_the_points_and_their_widths_together() {
        let prefs = InkPrefs { pressure_sensitivity: 1.0, smoothing: 1.0, ..InkPrefs::default() };
        let mut ann = blank();
        let n = 30;
        let samples: Vec<TracePoint> = (0..n)
            .map(|i| tp(i as f32 * 4.0, if i % 2 == 0 { 0.0 } else { 3.0 }, Some(i as f32 / (n - 1) as f32)))
            .collect();
        seed_stroke(&mut ann, &samples, (0.0, 0.0), &prefs);
        finish_stroke(&mut ann, (1.0, 1.0), &prefs);
        assert_eq!(ann.points.len(), ann.widths.len(), "one factor per point");
        assert_eq!(ann.points.first(), Some(&(0.0, 0.0)));
        assert_eq!(ann.points.last(), Some(&((n - 1) as f32 * 4.0, 3.0)));
        // The ends keep their pressure and the widths still rise from light to hard.
        assert!((ann.widths[0] - width_factor(0.0, 1.0)).abs() < 1e-3);
        assert!((ann.widths.last().unwrap() - width_factor(1.0, 1.0)).abs() < 1e-3);
        assert!(ann.widths.windows(2).all(|w| w[1] >= w[0] - 1e-4), "{:?}", ann.widths);
    }

    #[test]
    fn a_pen_that_never_reports_pressure_does_not_make_thin_strokes() {
        let prefs = InkPrefs::default();
        let mut ann = blank();
        // Some devices send a force of 0 for every sample.
        let samples: Vec<TracePoint> = (0..10).map(|i| tp(i as f32 * 5.0, 0.0, Some(0.0))).collect();
        seed_stroke(&mut ann, &samples, (0.0, 0.0), &prefs);
        assert_eq!(ann.widths.len(), 10);
        finish_stroke(&mut ann, (1.0, 1.0), &prefs);
        assert!(ann.widths.is_empty(), "zero pressure all along means no pressure data");
    }

    #[test]
    fn the_pen_trace_keeps_the_path_and_pressure_from_touch_down() {
        let mut trace = PenTrace::default();
        trace.track(false, false, &[tp(0.0, 0.0, None)]); // hovering records nothing
        assert!(trace.take().is_empty());
        trace.track(true, true, &[tp(10.0, 10.0, Some(0.2))]);
        trace.track(false, true, &[tp(10.0, 10.0, Some(0.3))]); // no movement: not repeated
        trace.track(false, true, &[tp(12.0, 11.0, Some(0.4)), tp(15.0, 13.0, Some(0.5))]);
        let taken = trace.take();
        assert_eq!(taken.iter().map(|s| s.pt).collect::<Vec<_>>(), [(10.0, 10.0), (12.0, 11.0), (15.0, 13.0)]);
        assert_eq!(taken[1].pressure, Some(0.4));
        // Taken once; pressing again forgets the old path.
        trace.track(true, true, &[tp(1.0, 1.0, None)]);
        trace.track(true, true, &[tp(2.0, 2.0, None)]);
        assert_eq!(trace.take(), vec![tp(2.0, 2.0, None)]);
    }

    /// Runs one frame with the given events and returns the pen samples of that frame.
    fn samples_of(events: Vec<egui::Event>) -> Vec<PenSample> {
        let ctx = egui::Context::default();
        let mut out = Vec::new();
        ctx.run_pass(egui::RawInput { events, ..Default::default() }, |ctx| {
            out = ctx.input(frame_samples);
        })
        .drop_without_applying_deltas();
        out
    }

    fn touch(id: u64, x: f32, y: f32, force: Option<f32>) -> egui::Event {
        egui::Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId(id),
            phase: egui::TouchPhase::Move,
            pos: pos(x, y),
            force,
        }
    }

    #[test]
    fn every_touch_of_a_frame_is_a_sample() {
        // egui-winit sends a touch and a pointer move for each reading of the pen.
        let events = vec![
            touch(1, 10.0, 10.0, Some(0.2)),
            egui::Event::PointerMoved(pos(10.0, 10.0)),
            touch(1, 12.0, 11.0, Some(0.4)),
            egui::Event::PointerMoved(pos(12.0, 11.0)),
            touch(2, 90.0, 90.0, Some(0.9)), // a second finger is not the pen
            touch(1, 14.0, 12.0, Some(0.6)),
            egui::Event::PointerMoved(pos(14.0, 12.0)),
        ];
        let samples = samples_of(events);
        assert_eq!(
            samples,
            vec![
                PenSample { pos: pos(10.0, 10.0), pressure: Some(0.2) },
                PenSample { pos: pos(12.0, 11.0), pressure: Some(0.4) },
                PenSample { pos: pos(14.0, 12.0), pressure: Some(0.6) },
            ]
        );
    }

    #[test]
    fn a_mouse_gives_positions_without_pressure() {
        let samples = samples_of(vec![
            egui::Event::PointerMoved(pos(1.0, 1.0)),
            egui::Event::PointerMoved(pos(2.0, 2.0)),
        ]);
        assert_eq!(samples.len(), 2);
        assert!(samples.iter().all(|s| s.pressure.is_none()));
        // A touch screen without force readings gives none either.
        let samples = samples_of(vec![touch(1, 5.0, 5.0, None)]);
        assert_eq!(samples, vec![PenSample { pos: pos(5.0, 5.0), pressure: None }]);
        assert!(samples_of(vec![]).is_empty());
    }

    #[test]
    fn a_ribbon_is_as_wide_as_asked_at_every_point() {
        // A straight line tapering from 2 to 10 px over 100 px.
        let points: Vec<Pos2> = (0..=10).map(|i| pos(i as f32 * 10.0, 50.0)).collect();
        let half: Vec<f32> = (0..=10).map(|i| 1.0 + i as f32 * 0.4).collect();
        let mesh = ribbon_mesh(&points, &half, Color32::BLACK);
        assert_eq!(mesh.vertices.len(), 4 * 11);
        assert_eq!(mesh.indices.len(), 3 * 6 * 10);
        for (i, h) in half.iter().enumerate() {
            let v = &mesh.vertices[4 * i..4 * i + 4];
            // Outer (transparent) and inner (opaque) vertices, one pixel apart in total.
            assert!((v[0].pos.y - (50.0 + h + 0.5)).abs() < 1e-4);
            assert!((v[3].pos.y - (50.0 - h - 0.5)).abs() < 1e-4);
            assert_eq!(v[0].color, Color32::TRANSPARENT);
            assert_eq!(v[1].color, Color32::BLACK);
            assert!((v[1].pos.y - (50.0 + (h - 0.5).max(0.0))).abs() < 1e-4);
        }
        assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
    }

    #[test]
    fn a_ribbon_survives_sharp_turns_and_repeated_points() {
        // A hairpin and a repeated point must not produce spikes or NaNs.
        let points = vec![pos(0.0, 0.0), pos(50.0, 0.0), pos(50.0, 0.0), pos(1.0, 1.0), pos(60.0, 30.0)];
        let mesh = ribbon_mesh(&points, &[2.0; 5], Color32::RED);
        assert!(!mesh.vertices.is_empty());
        for v in &mesh.vertices {
            assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
            // The miter is limited: never further than twice the (half) width plus the fringe.
            let nearest = points.iter().map(|p| p.distance(v.pos)).fold(f32::MAX, f32::min);
            assert!(nearest <= 2.0 * (2.0 + 0.5) + 1e-3, "{:?} is {nearest} px from the line", v.pos);
        }
        assert!(ribbon_mesh(&[pos(1.0, 1.0)], &[2.0], Color32::RED).vertices.is_empty());
    }

    #[test]
    fn thin_ribbons_fade_instead_of_being_drawn_too_dark() {
        let mesh = ribbon_mesh(&[pos(0.0, 0.0), pos(10.0, 0.0)], &[0.25, 0.25], Color32::BLACK);
        // A line half a pixel wide covers half a pixel: half transparent at its center.
        assert!(mesh.vertices[1].color.a() < 200 && mesh.vertices[1].color.a() > 60);
    }
}
