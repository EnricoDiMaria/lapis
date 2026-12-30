//! Selecting, moving and clipboard handling of annotations, shared by the PDF page and the sketch.
//!
//! Both surfaces store points in their own units (page fractions, sketch units) and map them to
//! the screen with an origin and a scale, so one implementation serves both.
use super::ink::{EraserProbe, eraser_touches};
use super::{AnnotationKind, AnnotationTool, PageAnnotation};
use egui::{Color32, PointerButton, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

/// Text put on the system clipboard with a copy. Ctrl+V pastes annotations only while it is
/// still there, so whatever was copied last wins.
pub(crate) const CLIPBOARD_MARKER: &str = "[Lapis drawing]";
/// Offset of a paste that would otherwise land exactly on its original, in points.
const PASTE_STEP_PT: f32 = 12.0;
const HIT_RADIUS_PX: f32 = 6.0;
/// Space between the drawings and the selection frame.
const FRAME_PAD_PX: f32 = 8.0;
const HANDLE_HIT_PX: f32 = 10.0;
const ROTATE_OFFSET_PX: f32 = 24.0;
/// Rotation steps unless Shift is held.
const ROTATE_SNAP_DEG: f32 = 15.0;

/// A drag this close to an edge of a view, or past it, scrolls it.
const AUTOSCROLL_EDGE: f32 = 14.0;
/// Scroll speed per point beyond that line, in points per second, and its ceiling.
const AUTOSCROLL_GAIN: f32 = 14.0;
const AUTOSCROLL_MAX: f32 = 2400.0;

/// How fast to scroll `view` while the pointer drags something: zero well inside it, growing with
/// the distance to each edge and beyond. The notes editor and the sketch share it.
pub(crate) fn edge_scroll_speed(view: Rect, pointer: Pos2) -> Vec2 {
    let axis = |at: f32, low: f32, high: f32| {
        let beyond =
            (at - (high - AUTOSCROLL_EDGE)).max(0.0) - (low + AUTOSCROLL_EDGE - at).max(0.0);
        (beyond * AUTOSCROLL_GAIN).clamp(-AUTOSCROLL_MAX, AUTOSCROLL_MAX)
    };
    vec2(
        axis(pointer.x, view.left(), view.right()),
        axis(pointer.y, view.top(), view.bottom()),
    )
}

/// How stored points of a surface appear on screen.
#[derive(Clone, Copy)]
pub(crate) struct Mapping {
    pub origin: Pos2,
    /// Screen pixels per stored unit.
    pub scale: Vec2,
    /// Screen pixels per point, the unit of stroke widths.
    pub px_per_pt: f32,
    /// Largest stored coordinate; infinite on the unbounded sketch canvas.
    pub max: Vec2,
}

impl Mapping {
    pub fn to_screen(self, (x, y): (f32, f32)) -> Pos2 {
        pos2(
            self.origin.x + x * self.scale.x,
            self.origin.y + y * self.scale.y,
        )
    }

    pub fn to_local(self, p: Pos2) -> (f32, f32) {
        (
            (p.x - self.origin.x) / self.scale.x,
            (p.y - self.origin.y) / self.scale.y,
        )
    }
}

/// Screen rectangle of a text box, which depends on how the surface lays out text.
pub(crate) type TextRect<'a> = dyn Fn(&PageAnnotation) -> Option<Rect> + 'a;

fn screen_bounds(ann: &PageAnnotation, map: Mapping, text_rect: &TextRect) -> Option<Rect> {
    if ann.kind == AnnotationKind::TextBox
        && let Some(rect) = text_rect(ann)
    {
        return Some(rect);
    }
    let points: Vec<Pos2> = ann.points.iter().map(|&p| map.to_screen(p)).collect();
    if points.is_empty() {
        return None;
    }
    let half = (ann.stroke_width * map.px_per_pt * ann.max_width_factor() * 0.5).max(1.0);
    Some(Rect::from_points(&points).expand(half))
}

fn hits(ann: &PageAnnotation, p: Pos2, map: Mapping, text_rect: &TextRect) -> bool {
    if ann.kind == AnnotationKind::Image {
        return screen_bounds(ann, map, text_rect).is_some_and(|r| r.contains(p));
    }
    let points: Vec<Pos2> = ann.points.iter().map(|&p| map.to_screen(p)).collect();
    let width = (ann.stroke_width * map.px_per_pt * ann.max_width_factor()).max(0.75);
    let text = (ann.kind == AnnotationKind::TextBox)
        .then(|| text_rect(ann))
        .flatten();
    eraser_touches(
        ann.kind,
        &points,
        width,
        text,
        &EraserProbe::sweep(p, Vec2::ZERO, HIT_RADIUS_PX),
    )
}

/// Smallest box of stored points around all of `items`.
fn extent<'a>(items: impl IntoIterator<Item = &'a PageAnnotation>) -> Option<(Vec2, Vec2)> {
    items
        .into_iter()
        .flat_map(|a| a.points.iter())
        .map(|&(x, y)| vec2(x, y))
        .fold(None, |acc, p| match acc {
            None => Some((p, p)),
            Some((lo, hi)) => Some((lo.min(p), hi.max(p))),
        })
}

/// Shortens a move so that the group stays on the surface.
fn clamp_delta(delta: Vec2, (lo, hi): (Vec2, Vec2), max: Vec2) -> Vec2 {
    vec2(
        delta.x.min(max.x - hi.x).max(-lo.x),
        delta.y.min(max.y - hi.y).max(-lo.y),
    )
}

fn translate(ann: &mut PageAnnotation, d: Vec2) {
    for p in &mut ann.points {
        *p = (p.0 + d.x, p.1 + d.y);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Edit {
    Move,
    /// The dragged handle: -1, 0 or 1 on each axis (left/top, middle, right/bottom).
    Resize(i8, i8),
    Rotate,
}

enum Drag {
    /// The start corner, and the surface's origin then: screen positions move with the surface.
    Marquee(Pos2, Pos2),
    Edit {
        kind: Edit,
        start: Pos2,
        /// The surface's origin on screen when the drag began.
        origin: Pos2,
        /// Screen box of the selected geometry when the drag began.
        geo: Rect,
        /// The whole list before the move, for undo.
        before: Vec<PageAnnotation>,
        indices: Vec<usize>,
        changed: bool,
    },
}

/// Box around the selected geometry on screen, without stroke widths.
fn geometry<'a>(
    items: impl IntoIterator<Item = &'a PageAnnotation>,
    map: Mapping,
    text_rect: &TextRect,
) -> Option<Rect> {
    let mut all = Rect::NOTHING;
    for ann in items {
        for &p in &ann.points {
            all.extend_with(map.to_screen(p));
        }
        if ann.kind == AnnotationKind::TextBox
            && let Some(rect) = text_rect(ann)
        {
            all = all.union(rect);
        }
    }
    all.is_positive().then_some(all).or_else(|| {
        // A perfectly straight line has no area but still has a box.
        all.min.x.is_finite().then_some(all)
    })
}

/// Text, pictures and markers have no stored angle, so alone they cannot turn.
fn can_rotate<'a>(items: impl IntoIterator<Item = &'a PageAnnotation>) -> bool {
    let mut count = 0;
    let mut turns = false;
    for ann in items {
        count += 1;
        turns |= matches!(
            ann.kind,
            AnnotationKind::Freehand
                | AnnotationKind::Line
                | AnnotationKind::Arrow
                | AnnotationKind::Rect
                | AnnotationKind::Circle
        );
    }
    turns || count > 1
}

/// Handles of a selection frame. The rotate handle goes below when there is no room above.
fn handles(frame: Rect, area: Rect, rotatable: bool) -> Vec<(Edit, Pos2)> {
    let mut out = Vec::new();
    if rotatable {
        let above = frame.top() - ROTATE_OFFSET_PX;
        let y = if above >= area.top() + 8.0 {
            above
        } else {
            frame.bottom() + ROTATE_OFFSET_PX
        };
        out.push((Edit::Rotate, pos2(frame.center().x, y)));
    }
    for sy in [-1i8, 0, 1] {
        for sx in [-1i8, 0, 1] {
            // Edge handles only where they do not crowd the corners.
            let crowded = (sx == 0 && frame.width() < 40.0) || (sy == 0 && frame.height() < 40.0);
            if (sx, sy) != (0, 0) && !crowded {
                out.push((Edit::Resize(sx, sy), side(frame, sx, sy)));
            }
        }
    }
    out
}

fn side(rect: Rect, sx: i8, sy: i8) -> Pos2 {
    let half = rect.size() * 0.5;
    rect.center() + vec2(half.x * f32::from(sx), half.y * f32::from(sy))
}

fn handle_at(list: &[(Edit, Pos2)], p: Pos2) -> Option<Edit> {
    list.iter()
        .map(|&(edit, at)| (edit, at.distance(p)))
        .filter(|&(_, d)| d <= HANDLE_HIT_PX)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(edit, _)| edit)
}

/// The selected annotations after dragging from `start` to `now`, computed from their state at
/// the start of the drag. `shift` unlocks the aspect ratio, or the rotation steps. Returns
/// `None` when the result would not fit on the page.
fn transformed(
    items: &[PageAnnotation],
    kind: Edit,
    geo: Rect,
    (start, now): (Pos2, Pos2),
    shift: bool,
    map: Mapping,
) -> Option<Vec<PageAnnotation>> {
    let mut out = items.to_vec();
    match kind {
        Edit::Move => {
            let raw = vec2(
                (now.x - start.x) / map.scale.x,
                (now.y - start.y) / map.scale.y,
            );
            let delta = clamp_delta(raw, extent(items)?, map.max);
            out.iter_mut().for_each(|a| translate(a, delta));
            return Some(out);
        }
        Edit::Resize(sx, sy) => {
            // The opposite side or corner stays put.
            let anchor = side(geo, -sx, -sy);
            let from = side(geo, sx, sy) - anchor;
            let to = from + (now - start);
            let ratio = |axis: i8, from: f32, to: f32| {
                if axis != 0 && from.abs() > 1.0 {
                    (to / from).clamp(0.05, 50.0)
                } else {
                    1.0
                }
            };
            let (kx, ky) = if shift {
                (ratio(sx, from.x, to.x), ratio(sy, from.y, to.y))
            } else {
                let k = match (sx, sy) {
                    (_, 0) => ratio(sx, from.x, to.x),
                    (0, _) => ratio(sy, from.y, to.y),
                    _ => (to.dot(from) / from.length_sq().max(1.0)).clamp(0.05, 50.0),
                };
                (k, k)
            };
            let font = if shift { ky } else { kx };
            for ann in &mut out {
                for p in &mut ann.points {
                    let d = map.to_screen(*p) - anchor;
                    *p = map.to_local(anchor + vec2(d.x * kx, d.y * ky));
                }
                if ann.kind == AnnotationKind::TextBox {
                    ann.font_size = (ann.font_size * font).clamp(4.0, 300.0);
                }
            }
        }
        Edit::Rotate => {
            let center = geo.center();
            let angle_of = |p: Pos2| (p - center).angle();
            let mut degrees = (angle_of(now) - angle_of(start)).to_degrees();
            if !shift {
                degrees = (degrees / ROTATE_SNAP_DEG).round() * ROTATE_SNAP_DEG;
            }
            let (sin, cos) = degrees.to_radians().sin_cos();
            let turn = |p: (f32, f32)| {
                let d = map.to_screen(p) - center;
                map.to_local(center + vec2(d.x * cos - d.y * sin, d.x * sin + d.y * cos))
            };
            let quarter_turn = (degrees / 90.0 - (degrees / 90.0).round()).abs() < 1e-4;
            for ann in &mut out {
                use AnnotationKind::{Arrow, Freehand, Line, Rect as Box};
                if matches!(ann.kind, Freehand | Line | Arrow) || (ann.kind == Box && quarter_turn)
                {
                    ann.points.iter_mut().for_each(|p| *p = turn(*p));
                } else if ann.kind == Box && ann.points.len() >= 2 {
                    if degrees == 0.0 {
                        continue;
                    }
                    // A tilted rectangle has no corner form: it becomes a closed stroke, which
                    // replaces an imported PDF rectangle.
                    let (a, b) = (ann.points[0], ann.points[1]);
                    ann.points = [a, (b.0, a.1), b, (a.0, b.1), a].map(turn).to_vec();
                    ann.kind = Freehand;
                    ann.widths.clear();
                    ann.native_source = None;
                } else if let Some((lo, hi)) = extent(std::iter::once(&*ann)) {
                    // Upright elements travel around the centre without turning.
                    let mid = (lo + hi) * 0.5;
                    let to = turn((mid.x, mid.y));
                    translate(ann, vec2(to.0, to.1) - mid);
                }
            }
        }
    }
    // Slide back onto the page; refuse what is larger than the page.
    let (lo, hi) = extent(&out)?;
    let back = clamp_delta(Vec2::ZERO, (lo, hi), map.max);
    out.iter_mut().for_each(|a| translate(a, back));
    let (lo, hi) = extent(&out)?;
    let fits =
        lo.x >= -1e-4 && lo.y >= -1e-4 && hi.x <= map.max.x + 1e-4 && hi.y <= map.max.y + 1e-4;
    fits.then_some(out)
}

fn resize_cursor(sx: i8, sy: i8) -> egui::CursorIcon {
    match (sx, sy) {
        (0, _) => egui::CursorIcon::ResizeVertical,
        (_, 0) => egui::CursorIcon::ResizeHorizontal,
        _ if sx == sy => egui::CursorIcon::ResizeNwSe,
        _ => egui::CursorIcon::ResizeNeSw,
    }
}

/// A circular arrow; systems have no standard rotate pointer.
fn paint_rotate_cursor(painter: &egui::Painter, p: Pos2) {
    let arc: Vec<Pos2> = (0..=20)
        .map(|i| {
            let a = (-60.0 + i as f32 * 15.0).to_radians();
            p + vec2(a.cos(), a.sin()) * 7.0
        })
        .collect();
    let tip = arc[0];
    for (width, color) in [(1.5, Color32::BLACK), (0.75, Color32::WHITE)] {
        let stroke = Stroke::new(width, color);
        painter.add(egui::Shape::line(arc.clone(), stroke));
        painter.line_segment([tip, tip + vec2(-5.0, -1.0)], stroke);
        painter.line_segment([tip, tip + vec2(1.0, 5.0)], stroke);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Command {
    Copy,
    Cut,
    Paste,
    Delete,
}

/// The selection of one surface. Selected annotations are remembered by value, not by index, so
/// that undo, erasing or page changes can never make it point at something else.
#[derive(Default)]
pub(crate) struct Selector {
    pub page: u32,
    items: Vec<PageAnnotation>,
    drag: Option<Drag>,
    /// Where the context menu was opened, in stored units.
    menu_at: (f32, f32),
    /// The last right-click was on a drawing or the selection, not on empty space.
    pub menu_on_item: bool,
    /// The theme's accent, as used by the image and text box outlines.
    pub accent: Color32,
    /// A context menu choice, carried out by the app (it owns the clipboard).
    pub request: Option<(Command, (f32, f32))>,
}

impl Selector {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Whether a box is being drawn or the selection moved, resized or rotated.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.drag = None;
    }

    pub fn indices(&self, list: &[PageAnnotation]) -> Vec<usize> {
        let mut found: Vec<usize> = Vec::new();
        for item in &self.items {
            if let Some(i) = (0..list.len()).find(|&i| !found.contains(&i) && list[i] == *item) {
                found.push(i);
            }
        }
        found.sort_unstable();
        found
    }

    pub fn selected(&self, list: &[PageAnnotation]) -> Vec<PageAnnotation> {
        self.indices(list)
            .into_iter()
            .map(|i| list[i].clone())
            .collect()
    }

    /// Removes the selected annotations; returns whether there were any.
    pub fn remove(&mut self, list: &mut Vec<PageAnnotation>) -> bool {
        let indices = self.indices(list);
        for &i in indices.iter().rev() {
            list.remove(i);
        }
        self.clear();
        !indices.is_empty()
    }

    /// Appends `items` (in this surface's units) and selects them. They go to `at` if given,
    /// otherwise where they came from, shifted when that would hide them behind the originals.
    pub fn paste(
        &mut self,
        page: u32,
        list: &mut Vec<PageAnnotation>,
        mut items: Vec<PageAnnotation>,
        at: Option<(f32, f32)>,
        map: Mapping,
    ) {
        let Some(bounds) = extent(&items) else {
            return;
        };
        let step = vec2(
            PASTE_STEP_PT * map.px_per_pt / map.scale.x,
            PASTE_STEP_PT * map.px_per_pt / map.scale.y,
        );
        let mut delta = at.map_or(Vec2::ZERO, |(x, y)| vec2(x, y) - bounds.0);
        for _ in 0..20 {
            let shift = clamp_delta(delta, bounds, map.max);
            let hidden = items.iter().any(|item| {
                let mut moved = item.clone();
                translate(&mut moved, shift);
                list.contains(&moved)
            });
            if !hidden {
                break;
            }
            delta += step;
        }
        let shift = clamp_delta(delta, bounds, map.max);
        for item in &mut items {
            translate(item, shift);
            item.native_source = None;
        }
        list.extend(items.iter().cloned());
        self.page = page;
        self.items = items;
        self.drag = None;
    }

    /// Handles the pointer. Returns the list as it was before a finished change, for undo.
    #[allow(clippy::too_many_arguments)]
    pub fn interact(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        page: u32,
        list: &mut [PageAnnotation],
        map: Mapping,
        area: Rect,
        text_rect: &TextRect,
    ) -> Option<Vec<PageAnnotation>> {
        let pos = resp.interact_pointer_pos();
        let shift = ui.input(|i| i.modifiers.shift);
        let top_hit = |p: Pos2, list: &[PageAnnotation]| {
            list.iter().rposition(|a| hits(a, p, map, text_rect))
        };

        if resp.secondary_clicked()
            && let Some(p) = pos
        {
            if let Some(i) = top_hit(p, list)
                && !self.indices(list).contains(&i)
            {
                self.items = vec![list[i].clone()];
            }
            self.menu_on_item = top_hit(p, list).is_some()
                || (self.page == page
                    && self
                        .screen_rect(list, map, text_rect)
                        .is_some_and(|r| r.contains(p)));
            self.page = page;
            self.menu_at = map.to_local(p);
        }

        if resp.clicked_by(PointerButton::Primary)
            && let Some(p) = pos
            // A tap on a handle keeps the selection as it is.
            && (self.page != page || self.handle_under(p, list, map, area, text_rect).is_none())
        {
            if self.page != page || !shift {
                self.items.clear();
            }
            self.page = page;
            if let Some(i) = top_hit(p, list) {
                if let Some(at) = self.items.iter().position(|a| *a == list[i]) {
                    self.items.remove(at);
                } else {
                    self.items.push(list[i].clone());
                }
            }
        }

        if resp.drag_started_by(PointerButton::Primary)
            && let Some(start) = ui.input(|i| i.pointer.press_origin()).or(pos)
        {
            if self.page != page {
                self.items.clear();
                self.page = page;
            }
            let handle = self.handle_under(start, list, map, area, text_rect);
            let mut indices = self.indices(list);
            let inside = handle.is_some()
                || self
                    .screen_rect(list, map, text_rect)
                    .is_some_and(|r| r.contains(start));
            if !inside {
                if !shift {
                    self.items.clear();
                }
                // Dragging an unselected drawing picks it up directly.
                if let Some(i) = top_hit(start, list) {
                    self.items.push(list[i].clone());
                }
                indices = self.indices(list);
            }
            let on_item = inside || top_hit(start, list).is_some();
            let geo = geometry(indices.iter().map(|&i| &list[i]), map, text_rect);
            self.drag = Some(match geo {
                Some(geo) if on_item => Drag::Edit {
                    kind: handle.unwrap_or(Edit::Move),
                    start,
                    origin: map.origin,
                    geo,
                    before: list.to_vec(),
                    indices,
                    changed: false,
                },
                _ => Drag::Marquee(start, map.origin),
            });
        }

        if self.page != page {
            return None;
        }
        // Also ends a drag whose release was never reported.
        let finished = resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down());
        let now = pos.or_else(|| ui.input(|i| i.pointer.latest_pos()));
        match &mut self.drag {
            Some(Drag::Edit {
                kind,
                start,
                origin,
                geo,
                before,
                indices,
                changed,
            }) => {
                if let Some(now) = now
                    && indices.iter().all(|&i| i < list.len() && i < before.len())
                {
                    let originals: Vec<_> = indices.iter().map(|&i| before[i].clone()).collect();
                    // Where the drag began, after any scrolling since.
                    let scrolled = map.origin - *origin;
                    if let Some(result) = transformed(
                        &originals,
                        *kind,
                        geo.translate(scrolled),
                        (*start + scrolled, now),
                        shift,
                        map,
                    )
                    {
                        *changed = result != originals;
                        for (&i, ann) in indices.iter().zip(&result) {
                            list[i] = ann.clone();
                        }
                        self.items = result;
                    }
                }
                if finished
                    && let Some(Drag::Edit {
                        before, changed, ..
                    }) = self.drag.take()
                {
                    return changed.then_some(before);
                }
            }
            Some(Drag::Marquee(start, origin)) if finished => {
                let start = *start + (map.origin - *origin);
                let area = Rect::from_two_pos(start, now.unwrap_or(start));
                for a in list.iter() {
                    if screen_bounds(a, map, text_rect).is_some_and(|r| area.contains(r.center()))
                        && !self.items.contains(a)
                    {
                        self.items.push(a.clone());
                    }
                }
                self.drag = None;
            }
            Some(Drag::Marquee(..)) | None => {}
        }
        None
    }

    fn screen_rect(
        &self,
        list: &[PageAnnotation],
        map: Mapping,
        text_rect: &TextRect,
    ) -> Option<Rect> {
        let indices = self.indices(list);
        geometry(indices.iter().map(|&i| &list[i]), map, text_rect).map(|r| r.expand(FRAME_PAD_PX))
    }

    fn handle_under(
        &self,
        p: Pos2,
        list: &[PageAnnotation],
        map: Mapping,
        area: Rect,
        text_rect: &TextRect,
    ) -> Option<Edit> {
        let frame = self.screen_rect(list, map, text_rect)?;
        let rotatable = can_rotate(self.indices(list).into_iter().map(|i| &list[i]));
        handle_at(&handles(frame, area, rotatable), p)
    }

    /// Draws the selection frame, handles and marquee, and the pointer while over `area`.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        page: u32,
        list: &[PageAnnotation],
        map: Mapping,
        area: Rect,
        text_rect: &TextRect,
    ) {
        let (hover, panning) = ui.input(|i| (i.pointer.hover_pos(), i.pointer.middle_down()));
        let accent = self.accent;
        let here = self.page == page;
        let mut shape = None;
        let frame = here
            .then(|| self.screen_rect(list, map, text_rect))
            .flatten();
        if let Some(rect) = frame {
            let outline = Stroke::new(1.5, accent);
            painter.rect_stroke(rect, 0.0, outline, StrokeKind::Outside);
            let rotatable = can_rotate(self.indices(list).into_iter().map(|i| &list[i]));
            let all = handles(rect, area, rotatable);
            for &(edit, at) in &all {
                let border = Stroke::new(1.0, Color32::WHITE);
                if edit == Edit::Rotate {
                    let edge = pos2(at.x, at.y.clamp(rect.top(), rect.bottom()));
                    painter.line_segment([edge, at], outline);
                    // Round, to tell it apart from the resize handles.
                    painter.circle(at, 6.0, accent, border);
                } else {
                    let square = Rect::from_center_size(at, Vec2::splat(12.0));
                    painter.rect_filled(square, 2.0, accent);
                    painter.rect_stroke(square, 2.0, border, StrokeKind::Inside);
                }
            }
            shape = hover.and_then(|p| {
                handle_at(&all, p).or_else(|| rect.contains(p).then_some(Edit::Move))
            });
        }
        // During a drag the pointer keeps its shape wherever it goes.
        if here && let Some(Drag::Edit { kind, .. }) = &self.drag {
            shape = Some(*kind);
        }
        if let (true, Some(Drag::Marquee(start, origin)), Some(p)) = (here, &self.drag, hover) {
            let marquee = Rect::from_two_pos(*start + (map.origin - *origin), p);
            painter.rect_filled(marquee, 0.0, accent.gamma_multiply(0.12));
            painter.rect_stroke(marquee, 0.0, Stroke::new(1.0, accent), StrokeKind::Middle);
        }
        if crate::workspace::cursor_hidden(ui.ctx()) {
            return;
        }
        // Menus and popups lie on other layers and keep their own pointer.
        let Some(p) = hover.filter(|&p| {
            !panning
                && (area.contains(p) || shape.is_some())
                && ui.ctx().layer_id_at(p) == Some(ui.layer_id())
        }) else {
            return;
        };
        let top = ui
            .ctx()
            .layer_painter(ui.layer_id())
            .with_clip_rect(ui.ctx().content_rect());
        match shape {
            // The same hands as for moving a picture.
            Some(Edit::Move) => {
                let down = ui.input(|i| i.pointer.primary_down());
                ui.ctx().set_cursor_icon(if down {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
            Some(Edit::Resize(sx, sy)) => ui.ctx().set_cursor_icon(resize_cursor(sx, sy)),
            Some(Edit::Rotate) => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
                paint_rotate_cursor(&top, p);
            }
            None => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
                // Crosshair and glyph, like the other tools.
                crate::workspace::paint_tool_cursor(
                    ui.ctx(),
                    ui.layer_id(),
                    p,
                    AnnotationTool::Select,
                    Color32::WHITE,
                    "",
                );
            }
        }
    }

    /// Right-click (or long press) menu, for those without a keyboard at hand.
    pub fn context_menu(&mut self, resp: &egui::Response, can_paste: bool) {
        let has = !self.items.is_empty();
        let mut chosen = None;
        resp.context_menu(|ui| {
            for (command, label, enabled) in [
                (Command::Copy, "  Copy", has),
                (Command::Cut, "  Cut", has),
                (Command::Paste, "  Paste", can_paste),
                (Command::Delete, "  Delete", has),
            ] {
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                    chosen = Some(command);
                    ui.close();
                }
            }
        });
        if let Some(command) = chosen {
            self.request = Some((command, self.menu_at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: Mapping = Mapping {
        origin: Pos2::ZERO,
        scale: vec2(1.0, 1.0),
        px_per_pt: 1.0,
        max: Vec2::INFINITY,
    };

    fn shape(kind: AnnotationKind, points: Vec<(f32, f32)>) -> PageAnnotation {
        PageAnnotation {
            kind,
            color: [0, 0, 0],
            points,
            widths: Vec::new(),
            text: String::new(),
            font_size: 16.0,
            bold: false,
            italic: false,
            stroke_width: 2.0,
            native_source: None,
        }
    }

    fn apply(a: &PageAnnotation, kind: Edit, from: Pos2, to: Pos2, shift: bool) -> PageAnnotation {
        let geo = geometry([a], MAP, &|_| None).unwrap();
        transformed(std::slice::from_ref(a), kind, geo, (from, to), shift, MAP).unwrap()[0].clone()
    }

    #[test]
    fn resizing_keeps_the_ratio_unless_shift_is_held() {
        let rect = shape(AnnotationKind::Rect, vec![(100.0, 100.0), (200.0, 150.0)]);
        let (from, to) = (pos2(200.0, 150.0), pos2(300.0, 150.0));
        let locked = apply(&rect, Edit::Resize(1, 1), from, to, false);
        let (w, h) = (locked.points[1].0 - 100.0, locked.points[1].1 - 100.0);
        assert!((w / h - 2.0).abs() < 1e-3 && w > 150.0, "{w} {h}");
        let free = apply(&rect, Edit::Resize(1, 1), from, to, true);
        assert_eq!(free.points, vec![(100.0, 100.0), (300.0, 150.0)]);
    }

    #[test]
    fn resizing_a_text_box_scales_its_font_with_it() {
        let text = shape(AnnotationKind::TextBox, vec![(100.0, 100.0), (200.0, 140.0)]);
        let bigger = apply(
            &text,
            Edit::Resize(1, 1),
            pos2(200.0, 140.0),
            pos2(300.0, 180.0),
            false,
        );
        assert_eq!(bigger.points, vec![(100.0, 100.0), (300.0, 180.0)]);
        assert!((bigger.font_size - 32.0).abs() < 1e-3);
        // Shift on a side handle only widens the box.
        let wider = apply(&text, Edit::Resize(1, 0), pos2(200.0, 120.0), pos2(300.0, 120.0), true);
        assert_eq!(wider.font_size, 16.0);
    }

    #[test]
    fn rotation_snaps_to_steps_unless_shift_is_held() {
        let line = shape(AnnotationKind::Line, vec![(0.0, 100.0), (200.0, 100.0)]);
        // The pointer turns 20 degrees around the middle of the line.
        let center = pos2(100.0, 100.0);
        let at = |deg: f32| center + Vec2::angled(deg.to_radians()) * 50.0;
        let angle = |a: &PageAnnotation| {
            let (p, q) = (a.points[0], a.points[1]);
            (q.1 - p.1).atan2(q.0 - p.0).to_degrees()
        };
        let snapped = apply(&line, Edit::Rotate, at(-90.0), at(-70.0), false);
        assert!((angle(&snapped) - 15.0).abs() < 1e-2, "{}", angle(&snapped));
        let free = apply(&line, Edit::Rotate, at(-90.0), at(-70.0), true);
        assert!((angle(&free) - 20.0).abs() < 1e-2, "{}", angle(&free));
    }

    #[test]
    fn a_tilted_rectangle_becomes_a_closed_stroke() {
        let rect = shape(AnnotationKind::Rect, vec![(100.0, 100.0), (200.0, 150.0)]);
        let center = pos2(150.0, 125.0);
        let at = |deg: f32| center + Vec2::angled(deg.to_radians()) * 60.0;
        let quarter = apply(&rect, Edit::Rotate, at(0.0), at(90.0), false);
        assert_eq!(quarter.kind, AnnotationKind::Rect);
        let tilted = apply(&rect, Edit::Rotate, at(0.0), at(30.0), false);
        assert_eq!(tilted.kind, AnnotationKind::Freehand);
        assert_eq!(tilted.points.len(), 5);
        assert_eq!(tilted.points.first(), tilted.points.last());
    }
}
