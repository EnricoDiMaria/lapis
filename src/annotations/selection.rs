//! Selecting, moving and clipboard handling of annotations, shared by the PDF page and the sketch.
//!
//! Both surfaces store points in their own units (page fractions, sketch units) and map them to
//! the screen with an origin and a scale, so one implementation serves both.
use super::ink::{EraserProbe, eraser_touches};
use super::{AnnotationKind, PageAnnotation};
use egui::{Color32, PointerButton, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

/// Text put on the system clipboard with a copy. Ctrl+V pastes annotations only while it is
/// still there, so whatever was copied last wins.
pub(crate) const CLIPBOARD_MARKER: &str = "[Lapis drawing]";
/// Offset of a paste that would otherwise land exactly on its original, in points.
const PASTE_STEP_PT: f32 = 12.0;
const HIT_RADIUS_PX: f32 = 6.0;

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

enum Drag {
    Marquee(Pos2),
    Move {
        start: Pos2,
        /// The whole list before the move, for undo.
        before: Vec<PageAnnotation>,
        indices: Vec<usize>,
        moved: bool,
    },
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
    /// A context menu choice, carried out by the app (it owns the clipboard).
    pub request: Option<(Command, (f32, f32))>,
}

impl Selector {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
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

    /// Handles the pointer. Returns the list as it was before a finished move, for undo.
    pub fn interact(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        page: u32,
        list: &mut [PageAnnotation],
        map: Mapping,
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
            self.page = page;
            self.menu_at = map.to_local(p);
        }

        if resp.clicked_by(PointerButton::Primary)
            && let Some(p) = pos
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
            let mut indices = self.indices(list);
            let inside = self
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
            self.drag = Some(if on_item && !indices.is_empty() {
                Drag::Move {
                    start,
                    before: list.to_vec(),
                    indices,
                    moved: false,
                }
            } else {
                Drag::Marquee(start)
            });
        }

        if self.page != page {
            return None;
        }
        // Also ends a drag whose release was never reported.
        let finished = resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down());
        let now = pos.or_else(|| ui.input(|i| i.pointer.latest_pos()));
        match &mut self.drag {
            Some(Drag::Move {
                start,
                before,
                indices,
                moved,
            }) => {
                if let (Some(now), Some(bounds)) =
                    (now, extent(indices.iter().filter_map(|&i| before.get(i))))
                    && indices.iter().all(|&i| i < list.len())
                {
                    let raw = vec2(
                        (now.x - start.x) / map.scale.x,
                        (now.y - start.y) / map.scale.y,
                    );
                    let delta = clamp_delta(raw, bounds, map.max);
                    for &i in indices.iter() {
                        list[i] = before[i].clone();
                        translate(&mut list[i], delta);
                    }
                    *moved = delta != Vec2::ZERO;
                    self.items = indices.iter().map(|&i| list[i].clone()).collect();
                }
                if finished && let Some(Drag::Move { before, moved, .. }) = self.drag.take() {
                    return moved.then_some(before);
                }
            }
            Some(Drag::Marquee(start)) if finished => {
                let area = Rect::from_two_pos(*start, now.unwrap_or(*start));
                for a in list.iter() {
                    if screen_bounds(a, map, text_rect).is_some_and(|r| area.contains(r.center()))
                        && !self.items.contains(a)
                    {
                        self.items.push(a.clone());
                    }
                }
                self.drag = None;
            }
            Some(Drag::Marquee(_)) | None => {}
        }
        None
    }

    fn screen_rect(
        &self,
        list: &[PageAnnotation],
        map: Mapping,
        text_rect: &TextRect,
    ) -> Option<Rect> {
        self.indices(list)
            .into_iter()
            .filter_map(|i| screen_bounds(&list[i], map, text_rect))
            .reduce(|a, b| a.union(b))
            .map(|r| r.expand(4.0))
    }

    /// Draws the selection frame and marquee, and picks the pointer.
    pub fn paint(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        page: u32,
        list: &[PageAnnotation],
        map: Mapping,
        text_rect: &TextRect,
    ) {
        let hover = ui.input(|i| i.pointer.hover_pos());
        let accent = ui.visuals().selection.stroke.color;
        if self.page != page {
            return;
        }
        if let Some(rect) = self.screen_rect(list, map, text_rect) {
            painter.rect_stroke(
                rect,
                2.0,
                Stroke::new(3.0, Color32::from_white_alpha(200)),
                StrokeKind::Middle,
            );
            painter.rect_stroke(rect, 2.0, Stroke::new(1.2, accent), StrokeKind::Middle);
            if hover.is_some_and(|p| rect.contains(p)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            }
        }
        if let (Some(Drag::Marquee(start)), Some(p)) = (&self.drag, hover) {
            let area = Rect::from_two_pos(*start, p);
            painter.rect_filled(area, 0.0, accent.gamma_multiply(0.12));
            painter.rect_stroke(area, 0.0, Stroke::new(1.0, accent), StrokeKind::Middle);
        }
    }

    /// Right-click (or long press) menu, for those without a keyboard at hand.
    pub fn context_menu(&mut self, resp: &egui::Response, can_paste: bool) {
        let has = !self.items.is_empty();
        let mut chosen = None;
        resp.context_menu(|ui| {
            for (command, label, enabled) in [
                (Command::Copy, "󰆏  Copy", has),
                (Command::Cut, "󰆐  Cut", has),
                (Command::Paste, "󰆒  Paste", can_paste),
                (Command::Delete, "󰆴  Delete", has),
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
