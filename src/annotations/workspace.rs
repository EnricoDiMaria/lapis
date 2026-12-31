use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum CropEdge {
    Left,
    Right,
    Top,
    Bottom,
}

impl CropEdge {
    fn handle(self, image: egui::Rect) -> (egui::Rect, egui::CursorIcon) {
        use egui::{CursorIcon, Rect, pos2, vec2};
        let center = image.center();
        let (position, size, cursor) = match self {
            Self::Left => (
                pos2(image.left(), center.y),
                vec2(12.0, image.height()),
                CursorIcon::ResizeHorizontal,
            ),
            Self::Right => (
                pos2(image.right(), center.y),
                vec2(12.0, image.height()),
                CursorIcon::ResizeHorizontal,
            ),
            Self::Top => (
                pos2(center.x, image.top()),
                vec2(image.width(), 12.0),
                CursorIcon::ResizeVertical,
            ),
            Self::Bottom => (
                pos2(center.x, image.bottom()),
                vec2(image.width(), 12.0),
                CursorIcon::ResizeVertical,
            ),
        };
        (Rect::from_center_size(position, size), cursor)
    }

    fn trim(self, image: egui::Rect, delta: egui::Vec2) -> egui::Rect {
        let mut kept = image;
        let room_x = (image.width() - 8.0).max(0.0);
        let room_y = (image.height() - 8.0).max(0.0);
        match self {
            Self::Left => kept.min.x += delta.x.clamp(0.0, room_x),
            Self::Right => kept.max.x += delta.x.clamp(-room_x, 0.0),
            Self::Top => kept.min.y += delta.y.clamp(0.0, room_y),
            Self::Bottom => kept.max.y += delta.y.clamp(-room_y, 0.0),
        }
        kept
    }
}

pub(super) struct ImageCrop {
    target: (u32, usize),
    drag: Option<(CropEdge, egui::Pos2)>,
}

fn paint_laser_spot(painter: &egui::Painter, pos: egui::Pos2, alpha: u8) {
    painter.circle_filled(
        pos,
        8.0,
        egui::Color32::from_rgba_unmultiplied(255, 25, 45, alpha / 4),
    );
    painter.circle_filled(
        pos,
        5.0,
        egui::Color32::from_rgba_unmultiplied(255, 40, 50, alpha),
    );
    painter.circle_filled(
        pos,
        2.2,
        egui::Color32::from_rgba_unmultiplied(255, 238, 238, alpha),
    );
}

/// Draws the pointer of a drawing tool, shared by the PDF page and the sketch. The caller hides
/// the system cursor; the eraser has no pointer of its own, only its reach circle.
pub(crate) fn paint_tool_cursor(
    ctx: &egui::Context,
    layer: egui::LayerId,
    pos: egui::Pos2,
    tool: AnnotationTool,
    color: egui::Color32,
    glyph: &str,
) {
    // The laser is never hidden: a presenter holds it still to point.
    if tool != AnnotationTool::Laser && crate::workspace::cursor_hidden(ctx) {
        return;
    }
    let painter = ctx.layer_painter(layer).with_clip_rect(ctx.content_rect());
    if tool == AnnotationTool::Laser {
        paint_laser_spot(&painter, pos, 255);
        return;
    }
    // Snap the painted cursor, not the annotation coordinates.
    let ppp = ctx.pixels_per_point();
    let pos = egui::pos2((pos.x * ppp).round() / ppp, (pos.y * ppp).round() / ppp);
    if tool == AnnotationTool::Draw {
        painter.circle_stroke(pos, 3.0, egui::Stroke::new(1.5, egui::Color32::BLACK));
        painter.circle_stroke(pos, 3.0, egui::Stroke::new(0.75, color));
        return;
    }
    let line = |a: (f32, f32), b: (f32, f32)| {
        let points = [pos + egui::vec2(a.0, a.1), pos + egui::vec2(b.0, b.1)];
        painter.line_segment(points, egui::Stroke::new(1.5, egui::Color32::BLACK));
        painter.line_segment(points, egui::Stroke::new(0.75, color));
    };
    if tool == AnnotationTool::Highlight {
        let corners = [(-7.0, 3.0), (3.0, -7.0), (7.0, -3.0), (-3.0, 7.0)];
        let points = corners
            .iter()
            .map(|&(x, y)| pos + egui::vec2(x, y))
            .collect();
        painter.add(egui::Shape::convex_polygon(
            points,
            color,
            egui::Stroke::new(0.9, egui::Color32::BLACK),
        ));
        return;
    }
    line((-5.0, 0.0), (5.0, 0.0));
    line((0.0, -5.0), (0.0, 5.0));
    // Keep the glyph at a fixed offset instead of flipping at screen edges.
    painter.text(
        pos + egui::vec2(12.0, 12.0),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(13.0),
        color,
    );
}

use crate::annotations::sizing::{MAX_DOC_WIDTH, MIN_DOC_WIDTH, ToolSize, Viewport};

/// Width of a text box made with a click, in device pixels.
const DEFAULT_TEXTBOX_WIDTH_PX: f32 = 240.0;
const MIN_FONT_PT: f32 = 2.0;
const MAX_FONT_PT: f32 = 144.0;

impl Lapis {
    pub(super) fn annotation_color(&self) -> [u8; 3] {
        self.pending_annotation_color.unwrap_or_else(|| {
            self.annotation_tool
                .color_slot()
                .map_or(self.last_annotation_color, |slot| self.slot_color(slot))
        })
    }

    pub(super) fn remember_annotation_color(
        &mut self,
        kind: annotations::AnnotationKind,
        color: [u8; 3],
    ) {
        if let Some(slot) = annotation_kind_color_slot(kind)
            && self.has_pdf()
            && self.slot_color(slot) != color
        {
            self.doc_overrides.colors[slot] = Some(color);
        }
    }

    pub(super) fn commit_annotation_color(
        &mut self,
        kind: annotations::AnnotationKind,
        color: [u8; 3],
    ) {
        if self.pending_annotation_color == Some(color) {
            self.pending_annotation_color = None;
        }
        self.last_annotation_color = color;
        self.remember_annotation_color(kind, color);
    }

    /// Size on screen of one point of the page (the unit of the stroke widths, as in the exported
    /// PDF): ink, the eraser and shape details are scaled with it, so that they keep their size
    /// relative to the page when the page is resized or zoomed.
    pub(super) fn page_scale(&self, slide_rect: egui::Rect) -> f32 {
        if self.page_pt.0 > 1.0 && slide_rect.width() > 0.0 {
            slide_rect.width() / self.page_pt.0
        } else {
            1.0
        }
    }

    pub(super) fn page_view(&self, ctx: &egui::Context, slide_rect: egui::Rect) -> Viewport {
        Viewport {
            zoom: self.page_scale(slide_rect),
            pixels_per_point: ctx.pixels_per_point(),
        }
    }

    /// Width stored on a mark made now with the pen or a line tool.
    pub(super) fn new_stroke_width(
        &self,
        kind: annotations::AnnotationKind,
        view: Viewport,
    ) -> f32 {
        let sizing = self.ink().sizing;
        let mode = if kind == annotations::AnnotationKind::Freehand {
            sizing.pen
        } else {
            sizing.shapes
        };
        mode.resolve(self.stroke_width, view)
            .clamp(MIN_DOC_WIDTH, MAX_DOC_WIDTH)
    }

    /// Stored text sizes are relative to a page 800 units high.
    fn points_per_font_unit(&self) -> f32 {
        let height = self.page_pt.1;
        if height > 1.0 { height / 800.0 } else { 842.0 / 800.0 }
    }

    /// The preferred text size, in points, as stored on a new text box.
    fn textbox_model_size(&self) -> f32 {
        self.textbox_font_size.clamp(MIN_FONT_PT, MAX_FONT_PT) / self.points_per_font_unit()
    }

    /// Paints `ann` on a page shown in `slide_rect`; `scale` is [`Self::page_scale`].
    pub(super) fn paint_annotation(
        painter: &egui::Painter,
        slide_rect: egui::Rect,
        ann: &annotations::PageAnnotation,
        scale: f32,
    ) {
        let to_screen = |(nx, ny): (f32, f32)| -> egui::Pos2 {
            egui::pos2(
                slide_rect.left() + nx * slide_rect.width(),
                slide_rect.top() + ny * slide_rect.height(),
            )
        };

        let base_col = rgb(ann.color);

        // Unified stroke thickness for all annotations: in points of the page, so it scales with
        // it. Never thinner than a hairline.
        let width = ann.stroke_width.clamp(MIN_DOC_WIDTH, MAX_DOC_WIDTH);
        let thickness = (width * scale).max(0.75);

        match ann.kind {
            // ============================================================
            // HIGHLIGHT
            // Filled rectangle: no adjustable stroke.
            // ============================================================
            annotations::AnnotationKind::Highlight => {
                if ann.points.len() >= 2 {
                    let p1 = to_screen(ann.points[0]);
                    let p2 = to_screen(*ann.points.last().unwrap());
                    let rect = egui::Rect::from_two_pos(p1, p2);

                    painter.rect_filled(
                        rect,
                        egui::CornerRadius::same(2),
                        egui::Color32::from_rgba_unmultiplied(
                            base_col.r(),
                            base_col.g(),
                            base_col.b(),
                            95,
                        ),
                    );
                }
            }

            // ============================================================
            // UNDERLINE
            // ============================================================
            annotations::AnnotationKind::Underline => {
                if ann.points.len() >= 2 {
                    let p1 = to_screen(ann.points[0]);
                    let p2 = to_screen(*ann.points.last().unwrap());

                    let start = egui::pos2(p1.x.min(p2.x), p1.y);
                    let end = egui::pos2(p1.x.max(p2.x), p1.y);

                    painter.line_segment([start, end], egui::Stroke::new(thickness, base_col));
                }
            }

            // ============================================================
            // FREEHAND / DRAW
            // ============================================================
            annotations::AnnotationKind::Freehand => {
                let pts: Vec<egui::Pos2> = ann.points.iter().copied().map(to_screen).collect();
                annotations::pen::paint_freehand(painter, &pts, thickness, &ann.widths, base_col);
            }

            // ============================================================
            // TEXT BOX
            // ============================================================
            annotations::AnnotationKind::TextBox => {}

            // ============================================================
            // RECTANGLE
            // ============================================================
            annotations::AnnotationKind::Rect => {
                if ann.points.len() >= 2 {
                    let p1 = to_screen(ann.points[0]);
                    let p2 = to_screen(*ann.points.last().unwrap());
                    let rect = egui::Rect::from_two_pos(p1, p2);

                    painter.rect_stroke(
                        rect,
                        egui::CornerRadius::same(2),
                        egui::Stroke::new(thickness, base_col),
                        egui::StrokeKind::Middle,
                    );
                }
            }

            // ============================================================
            // CIRCLE
            // ============================================================
            annotations::AnnotationKind::Circle => {
                if ann.points.len() >= 2 {
                    let p1 = to_screen(ann.points[0]);
                    let p2 = to_screen(*ann.points.last().unwrap());
                    let rect = egui::Rect::from_two_pos(p1, p2);

                    let radius = rect.width().min(rect.height()) * 0.5;

                    painter.circle_stroke(
                        rect.center(),
                        radius,
                        egui::Stroke::new(thickness, base_col),
                    );
                }
            }

            // ============================================================
            // LINE
            // ============================================================
            annotations::AnnotationKind::Line => {
                if ann.points.len() >= 2 {
                    let p1 = to_screen(ann.points[0]);
                    let p2 = to_screen(*ann.points.last().unwrap());

                    painter.line_segment([p1, p2], egui::Stroke::new(thickness, base_col));
                }
            }

            // ============================================================
            // ARROW
            // ============================================================
            annotations::AnnotationKind::Arrow => {
                if ann.points.len() >= 2 {
                    let p1 = to_screen(ann.points[0]);
                    let p2 = to_screen(*ann.points.last().unwrap());

                    // Main arrow line
                    painter.line_segment([p1, p2], egui::Stroke::new(thickness, base_col));

                    // Arrow head
                    let dir = p2 - p1;
                    let len = dir.length();

                    if len > 4.0 * scale {
                        let u = dir / len;
                        let perp = egui::vec2(-u.y, u.x);

                        let head_len = (width * 4.2).clamp(9.0, 18.0) * scale;

                        let wing1 = p2 - u * head_len + perp * (head_len * 0.55);

                        let wing2 = p2 - u * head_len - perp * (head_len * 0.55);

                        painter.line_segment([p2, wing1], egui::Stroke::new(thickness, base_col));

                        painter.line_segment([p2, wing2], egui::Stroke::new(thickness, base_col));
                    }
                }
            }

            // ============================================================
            // OCCLUSION TAPE
            // ============================================================
            annotations::AnnotationKind::Tape => {
                if ann.points.len() >= 2 {
                    let p1 = to_screen(ann.points[0]);
                    let p2 = to_screen(*ann.points.last().unwrap());
                    let rect = egui::Rect::from_two_pos(p1, p2);

                    painter.rect_filled(
                        rect,
                        egui::CornerRadius::same(4),
                        egui::Color32::from_rgba_unmultiplied(
                            ann.color[0],
                            ann.color[1],
                            ann.color[2],
                            248,
                        ),
                    );

                    painter.rect_stroke(
                        rect,
                        egui::CornerRadius::same(4),
                        egui::Stroke::new(thickness, egui::Color32::from_white_alpha(180)),
                        egui::StrokeKind::Inside,
                    );
                }
            }

            // ============================================================
            // IMAGE
            // ============================================================
            annotations::AnnotationKind::Image => {
                // Images are rendered separately by image_annotations_ui.
            }
        }
    }

    fn render_page_textboxes(&mut self, ui: &mut egui::Ui, page: u32, page_rect: egui::Rect) {
        const MIN_W: f32 = 0.01; // Page-width fraction.
        const MIN_H: f32 = 0.008;
        const DEF_W: f32 = 0.16;
        const DEF_H: f32 = 0.04;
        const HIT_PAD: f32 = 6.0; // Text hit-area padding.
        const RING: f32 = 10.0; // Drag handle size.

        struct Geo {
            idx: usize,
            p0: (f32, f32),
            p1: (f32, f32),
            text: String,
            pad_i8: i8,
            pad: f32,
            box_w: f32,
            font_id: egui::FontId,
            col: egui::Color32,
            bold: bool,
            italic: bool,
            fs: f32,
            color: [u8; 3],
            bg_mode: u8,
            galley: std::sync::Arc<egui::Galley>,
            rect: egui::Rect,
            hit: egui::Rect,
        }

        // Costruisce il LayoutJob supportando corsivo globale e mini-formattazione inline:
        // - Replace a leading "- " with "• ".
        // - __text__ -> underline
        // - ~~text~~ -> strikethrough
        fn build_text_job(
            raw: &str,
            font_id: egui::FontId,
            col: egui::Color32,
            italic: bool,
            wrap_w: f32,
            render_mode: bool,
        ) -> egui::text::LayoutJob {
            let raw = raw
                .strip_prefix('\u{200B}')
                .or_else(|| raw.strip_prefix('\u{200C}'))
                .unwrap_or(raw);
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = wrap_w;

            let base_fmt = egui::TextFormat {
                font_id,
                color: col,
                italics: italic,
                ..Default::default()
            };

            // Preserve character positions while editing.
            // Replace a leading "- " with "• " in static mode.
            let processed: std::borrow::Cow<'_, str> = if render_mode {
                let mut out = String::with_capacity(raw.len());
                for (li, line) in raw.split('\n').enumerate() {
                    if li > 0 {
                        out.push('\n');
                    }
                    if let Some(rest) = line.strip_prefix("- ") {
                        out.push_str("• ");
                        out.push_str(rest);
                    } else {
                        out.push_str(line);
                    }
                }
                std::borrow::Cow::Owned(out)
            } else {
                std::borrow::Cow::Borrowed(raw)
            };

            // Parse underline and strikethrough without changing text length.
            // Keep block layout unchanged.
            let s = processed.as_ref();
            let mut i = 0;
            let bytes = s.as_bytes();
            let mut cur_start = 0;
            let mut underline = false;
            let mut strikethrough = false;

            let make_fmt = |u: bool, st: bool| {
                let mut f = base_fmt.clone();
                if u {
                    f.underline = egui::Stroke::new(1.2, col);
                }
                if st {
                    f.strikethrough = egui::Stroke::new(1.2, col);
                }
                f
            };

            while i + 1 < bytes.len() {
                let is_u = bytes[i] == b'_' && bytes[i + 1] == b'_';
                let is_s = bytes[i] == b'~' && bytes[i + 1] == b'~';
                if is_u || is_s {
                    if cur_start < i {
                        job.append(&s[cur_start..i], 0.0, make_fmt(underline, strikethrough));
                    }
                    if render_mode {
                        // Hide __ and ~~ delimiters in static mode.
                        if is_u {
                            underline = !underline;
                        } else {
                            strikethrough = !strikethrough;
                        }
                        i += 2;
                        cur_start = i;
                    } else {
                        // Dim delimiters while editing to preserve cursor indices.
                        let mut delim_fmt = base_fmt.clone();
                        delim_fmt.color = col.gamma_multiply(0.45);
                        if is_u {
                            underline = !underline;
                        } else {
                            strikethrough = !strikethrough;
                        }
                        job.append(&s[i..i + 2], 0.0, delim_fmt);
                        i += 2;
                        cur_start = i;
                    }
                } else {
                    // Avanza al prossimo char boundary UTF-8
                    i += s[i..].chars().next().map_or(1, |c| c.len_utf8());
                }
            }
            if cur_start < s.len() {
                job.append(&s[cur_start..], 0.0, make_fmt(underline, strikethrough));
            }
            if s.is_empty() {
                job.append("", 0.0, base_fmt);
            }
            job
        }

        let interactive = matches!(
            self.annotation_tool,
            AnnotationTool::Cursor | AnnotationTool::TextBox
        );
        let accent = rgb(self.theme.accent);
        let fg = rgb(self.theme.fg_primary);

        let pw = page_rect.width().max(1.0);
        let ph = page_rect.height().max(1.0);
        let font_scale = ph / 800.0;
        let to_screen =
            |p: (f32, f32)| egui::pos2(page_rect.left() + p.0 * pw, page_rect.top() + p.1 * ph);

        let mut dirty = false;
        let mut just_created_this_frame = false;

        // Selection state: page, index, and editing status.
        let sel_key = ui.make_persistent_id(("tb_sel_state", self.textbox_epoch));
        let edit_prev_key = ui.make_persistent_id(("tb_prev_edit", self.textbox_epoch));
        let recorded_edit_key = edit_prev_key.with("recorded");
        let mut sel: Option<(u32, usize, bool)> = ui.data(|d| d.get_temp(sel_key));

        if let Some((sp, si, _)) = sel {
            let ok = self
                .annotations
                .get(&sp)
                .and_then(|v| v.get(si))
                .is_some_and(|a| a.kind == annotations::AnnotationKind::TextBox);
            if !ok {
                sel = None;
            }
        }
        if !interactive {
            sel = None;
        }

        // Remove empty, unselected blocks.
        {
            let sel_here = sel.filter(|s| s.0 == page).map(|s| s.1);
            let empties: Vec<usize> = self
                .annotations
                .get(&page)
                .map(|v| {
                    v.iter()
                        .enumerate()
                        .filter(|(i, a)| {
                            a.kind == annotations::AnnotationKind::TextBox
                                && a.text
                                    .trim_matches(['\u{200B}', '\u{200C}'])
                                    .trim()
                                    .is_empty()
                                && Some(*i) != sel_here
                        })
                        .map(|(i, _)| i)
                        .collect()
                })
                .unwrap_or_default();
            if !empties.is_empty() {
                if let Some(list) = self.annotations.get_mut(&page) {
                    for &i in empties.iter().rev() {
                        list.remove(i);
                    }
                }
                if let Some((sp, si, ed)) = sel
                    && sp == page
                {
                    let shift = empties.iter().filter(|&&e| e < si).count();
                    sel = Some((sp, si - shift, ed));
                }
                dirty = true;
            }
        }

        // ───────── 1. Creazione (strumento Text) ─────────
        if interactive
            && self.annotation_tool == AnnotationTool::TextBox
            && !self.click_guard.swallowing
        {
            let bg = ui.interact(
                page_rect,
                ui.make_persistent_id(("tb_create", page)),
                egui::Sense::click_and_drag(),
            );
            if bg.hovered() || bg.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            let start_id = ui.make_persistent_id(("tb_create_start", page));

            // The corner is where the pointer was pressed, not where egui noticed the drag.
            if bg.drag_started()
                && let Some(p) = ui
                    .input(|i| i.pointer.press_origin())
                    .or(bg.interact_pointer_pos())
            {
                ui.data_mut(|d| d.insert_temp(start_id, p));
            }
            let start: Option<egui::Pos2> = ui.data(|d| d.get_temp(start_id));

            if bg.dragged()
                && let (Some(a), Some(b)) = (start, bg.interact_pointer_pos())
            {
                ui.painter().rect_stroke(
                    egui::Rect::from_two_pos(a, b),
                    egui::CornerRadius::same(3),
                    egui::Stroke::new(1.5, accent),
                    egui::StrokeKind::Outside,
                );
            }

            let created: Option<egui::Rect> = if bg.drag_stopped() {
                ui.data_mut(|d| d.remove::<egui::Pos2>(start_id));
                match (start, bg.interact_pointer_pos()) {
                    (Some(a), Some(b)) => Some(egui::Rect::from_two_pos(a, b)),
                    _ => None,
                }
            } else if bg.clicked() {
                // A click puts the middle of the box's left edge where it was made, so the line
                // being typed starts right at the pointer. (A dragged rectangle keeps its corner.)
                let half_h = 0.5 * textbox_line_height(ui, self.textbox_model_size(), font_scale);
                bg.interact_pointer_pos()
                    .map(|p| egui::Rect::from_min_size(p - egui::vec2(0.0, half_h), egui::Vec2::ZERO))
            } else {
                None
            };

            if let Some(mut r) = created {
                if r.width() < 24.0 || r.height() < 8.0 {
                    // A click: the width is a screen size turned into page units, the height
                    // one line of the document font size.
                    let view = self.page_view(ui.ctx(), page_rect);
                    let width = view.to_screen(
                        ToolSize {
                            screen_px: DEFAULT_TEXTBOX_WIDTH_PX,
                        }
                        .to_document(view.zoom, view.pixels_per_point),
                    );
                    let line = textbox_line_height(ui, self.textbox_model_size(), font_scale);
                    r = egui::Rect::from_min_size(r.min, egui::vec2(width, line));
                }
                let w = (r.width() / pw).clamp(MIN_W, 1.0);
                let h = (r.height() / ph).clamp(MIN_H, 1.0);
                let nx = ((r.left() - page_rect.left()) / pw).clamp(0.0, 1.0 - w);
                let ny = ((r.top() - page_rect.top()) / ph).clamp(0.0, 1.0 - h);

                self.push_undo_snapshot(page);
                let ann = annotations::PageAnnotation {
                    kind: annotations::AnnotationKind::TextBox,
                    color: self.annotation_color(),
                    points: vec![(nx, ny), (nx + w, ny + h)],
                    text: String::new(),
                    font_size: self.textbox_model_size(),
                    bold: self.textbox_bold,
                    italic: self.textbox_italic,
                    stroke_width: self.stroke_width,
                    widths: Vec::new(),
                    native_source: None,
                };
                self.commit_annotation_color(ann.kind, ann.color);
                let list = self.annotations.entry(page).or_default();
                list.push(ann);
                let new_idx = list.len() - 1;
                sel = Some((page, new_idx, true)); // Enter edit mode immediately.
                ui.data_mut(|d| d.remove::<(u32, usize)>(edit_prev_key)); // Focus immediately.
                just_created_this_frame = true;
                self.annotation_tool = AnnotationTool::Cursor;
                dirty = true;
            }
        }

        // 2. Geometry for all page blocks.
        let n = self.annotations.get(&page).map(|v| v.len()).unwrap_or(0);
        let mut geos: Vec<Geo> = Vec::new();
        let sel_idx = sel.filter(|s| s.0 == page).map(|s| s.1);
        let editing_here = sel.filter(|s| s.0 == page).is_some_and(|s| s.2);

        for idx in 0..n {
            let (p0, p1, text, fs, bold, italic, color) = {
                let Some(ann) = self.annotations.get(&page).and_then(|v| v.get(idx)) else {
                    break;
                };
                if ann.kind != annotations::AnnotationKind::TextBox {
                    continue;
                }
                let p0 = ann.points.first().copied().unwrap_or((0.1, 0.1));
                let p1 = ann
                    .points
                    .get(1)
                    .copied()
                    .unwrap_or((p0.0 + DEF_W, p0.1 + DEF_H));
                (
                    p0,
                    p1,
                    ann.text.clone(),
                    ann.font_size,
                    ann.bold,
                    ann.italic,
                    ann.color,
                )
            };

            let screen_fs = textbox_screen_font_size(fs, font_scale);
            // Convert the integer padding to f32 to keep layout coordinates pixel-aligned.
            let pad_i8 = (screen_fs * 0.35).round().clamp(2.0, 64.0) as i8;
            let pad = f32::from(pad_i8);

            let tl = to_screen(p0);
            let br = to_screen(p1);
            let box_w = (br.x - tl.x).max(pw * MIN_W);
            let wrap_w = (box_w - 2.0 * pad).max(10.0);
            let font_id = egui::FontId::monospace(screen_fs);
            let col = rgb(color);

            let is_editing_this = sel_idx == Some(idx) && editing_here;
            let bg_mode = if text.starts_with('\u{200B}') {
                1
            } else if text.starts_with('\u{200C}') {
                2
            } else {
                0
            };
            let job = build_text_job(
                &text,
                font_id.clone(),
                col,
                italic,
                wrap_w,
                !is_editing_this,
            );
            let galley = ui.fonts_mut(|f| f.layout_job(job));

            let box_h = galley.size().y + 2.0 * pad;
            let rect = egui::Rect::from_min_size(tl, egui::vec2(box_w, box_h));

            let hit_w = (galley.size().x + 2.0 * pad).min(box_w).max(16.0);
            let hit_h = (galley.size().y + 2.0 * pad).min(box_h);
            let hit = egui::Rect::from_min_size(tl, egui::vec2(hit_w, hit_h)).expand(HIT_PAD);

            geos.push(Geo {
                idx,
                p0,
                p1,
                text,
                pad_i8,
                pad,
                box_w,
                font_id,
                col,
                bold,
                italic,
                fs,
                color,
                bg_mode,
                galley,
                rect,
                hit,
            });
        }

        let mut order: Vec<usize> = (0..geos.len()).collect();
        order.sort_by(|&a, &b| {
            let (ga, gb) = (&geos[a], &geos[b]);
            let (sa, sb) = (Some(ga.idx) == sel_idx, Some(gb.idx) == sel_idx);
            sa.cmp(&sb).then_with(|| {
                gb.hit
                    .area()
                    .partial_cmp(&ga.hit.area())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });

        let mut sel_rect: Option<egui::Rect> = None;
        let mut toolbar_rect: Option<egui::Rect> = None;

        // Scale the offset with the font size to emphasize bold text.
        let draw_bold_galley = |painter: &egui::Painter,
                                pos: egui::Pos2,
                                galley: &std::sync::Arc<egui::Galley>,
                                col: egui::Color32,
                                fs: f32| {
            let off = (fs * 0.045).clamp(0.6, 2.2);
            painter.galley(pos + egui::vec2(off * 0.5, 0.0), galley.clone(), col);
            painter.galley(pos + egui::vec2(off, 0.0), galley.clone(), col);
        };

        // 3. Drawing and interaction.
        for gi in order {
            let g = &geos[gi];
            let idx = g.idx;
            let selected = sel_idx == Some(idx);
            let editing = selected && editing_here;
            let mut rect = g.rect;

            let mut move_delta = egui::Vec2::ZERO;
            let mut resize_to: Option<egui::Pos2> = None;

            if g.bg_mode != 0 {
                let bg_fill = if g.bg_mode == 1 {
                    // First click: dark translucent gray.
                    egui::Color32::from_rgba_unmultiplied(36, 38, 46, 200)
                } else {
                    // Second click: light translucent gray.
                    egui::Color32::from_rgba_unmultiplied(245, 246, 250, 215)
                };
                let bg_rect = if selected || editing {
                    rect
                } else {
                    g.hit.shrink(HIT_PAD)
                };
                ui.painter()
                    .rect_filled(bg_rect, egui::CornerRadius::same(4), bg_fill);
            }

            // Static text when not editing.
            if !editing {
                let painter = ui.painter();
                let pos = rect.min + egui::vec2(g.pad, g.pad);
                painter.galley(pos, g.galley.clone(), g.col);
                if g.bold {
                    draw_bold_galley(painter, pos, &g.galley, g.col, g.font_id.size);
                }
            }

            if !interactive {
                continue;
            }

            // Unselected block.
            if !selected {
                let resp = ui.interact(
                    g.hit,
                    ui.make_persistent_id(("tb_hit", page, idx)),
                    egui::Sense::click_and_drag(),
                );
                let text_rect = g.hit.shrink(HIT_PAD);
                let hot = resp.hovered() || resp.dragged();
                if hot {
                    ui.painter().rect_stroke(
                        text_rect,
                        egui::CornerRadius::same(3),
                        egui::Stroke::new(1.0, accent.gamma_multiply(0.95)),
                        egui::StrokeKind::Outside,
                    );
                    ui.ctx().set_cursor_icon(if resp.dragged() {
                        egui::CursorIcon::Grabbing
                    } else {
                        egui::CursorIcon::Grab
                    });
                }

                if resp.double_clicked() {
                    sel = Some((page, idx, true));
                } else if resp.drag_started() {
                    self.push_undo_snapshot(page);
                    sel = Some((page, idx, false));
                } else if resp.clicked() {
                    sel = Some((page, idx, false));
                }
                if resp.dragged() {
                    move_delta += resp.drag_delta();
                }
            } else {
                if !editing {
                    let mv = ui.interact(
                        rect.expand(HIT_PAD),
                        ui.make_persistent_id(("tb_move", page, idx)),
                        egui::Sense::click_and_drag(),
                    );
                    if mv.hovered() || mv.dragged() {
                        ui.ctx().set_cursor_icon(if mv.dragged() {
                            egui::CursorIcon::Grabbing
                        } else {
                            egui::CursorIcon::Grab
                        });
                    }
                    if mv.drag_started() {
                        self.push_undo_snapshot(page);
                    }
                    if mv.dragged() {
                        move_delta += mv.drag_delta();
                    }
                    if mv.clicked() {
                        sel = Some((page, idx, true));
                    }
                }

                // Editing the block.
                if editing {
                    let te_id = ui.make_persistent_id(("tb_text", self.textbox_epoch, page, idx));
                    let prev_edit: Option<(u32, usize)> = ui.data(|d| d.get_temp(edit_prev_key));
                    let need_init_cursor = prev_edit != Some((page, idx));
                    if need_init_cursor {
                        ui.data_mut(|d| d.remove::<(u32, usize)>(recorded_edit_key));
                        ui.ctx().memory_mut(|m| m.request_focus(te_id));
                        let mut st = egui::text_edit::TextEditState::default();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                            egui::text::CCursor::new(g.text.chars().count()),
                        )));
                        st.store(ui.ctx(), te_id);
                    }

                    let mut text_changed = false;
                    if let Some(ann) = self.annotations.get_mut(&page).and_then(|v| v.get_mut(idx))
                    {
                        let layout_font = g.font_id.clone();
                        let (col, italic) = (g.col, g.italic);
                        let mut layouter =
                            |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                let job = build_text_job(
                                    buf.as_str(),
                                    layout_font.clone(),
                                    col,
                                    italic,
                                    wrap_width,
                                    false,
                                );
                                ui.fonts_mut(|f| f.layout_job(job))
                            };

                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(rect)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );

                        {
                            let v = &mut child.style_mut().visuals.widgets;
                            v.inactive.bg_stroke.width = 0.0;
                            v.hovered.bg_stroke.width = 0.0;
                            v.active.bg_stroke.width = 0.0;
                            v.open.bg_stroke.width = 0.0;
                            v.noninteractive.bg_stroke.width = 0.0;
                        }
                        child.spacing_mut().item_spacing = egui::Vec2::ZERO;

                        let te = egui::TextEdit::multiline(&mut ann.text)
                            .id(te_id)
                            .frame(egui::Frame::NONE.inner_margin(egui::Margin::same(g.pad_i8)))
                            .desired_width(g.box_w)
                            .desired_rows(1)
                            .lock_focus(true)
                            .layouter(&mut layouter)
                            // Without a font of its own the placeholder would use the interface size.
                            .hint_text(egui::RichText::new("Type here...").font(g.font_id.clone()));

                        let out = te.show(&mut child);
                        // Use the editor's current wrapped layout.
                        let min_height = (to_screen(g.p1).y - rect.min.y).max(ph * MIN_H);
                        let text_height = out.galley.size().y + 2.0 * g.pad;
                        rect.max.y = rect.min.y + min_height.max(text_height);

                        if need_init_cursor {
                            out.response.request_focus();
                            if need_init_cursor
                                && let Some(mut st) =
                                    egui::text_edit::TextEditState::load(ui.ctx(), te_id)
                            {
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                                    egui::text::CCursor::new(ann.text.chars().count()),
                                )));
                                st.store(ui.ctx(), te_id);
                            }
                            ui.ctx().request_repaint();
                        }
                        text_changed = out.response.changed();
                        dirty |= text_changed;

                        // Draw an extra pass over the TextEdit galley to render bold text.
                        if g.bold && !ann.text.is_empty() {
                            draw_bold_galley(
                                ui.painter(),
                                out.galley_pos,
                                &out.galley,
                                g.col,
                                g.font_id.size,
                            );
                        }
                    }
                    if text_changed
                        && ui.data(|d| d.get_temp(recorded_edit_key)) != Some((page, idx))
                    {
                        // The creation snapshot already covers a new, empty box.
                        if !g.text.trim().is_empty() {
                            let mut before = self.annotations[&page].clone();
                            before[idx].text.clone_from(&g.text);
                            self.record_annotation_undo(page, before);
                        }
                        ui.data_mut(|d| d.insert_temp(recorded_edit_key, (page, idx)));
                    }
                }

                sel_rect = Some(rect);

                ui.painter().rect_stroke(
                    rect,
                    egui::CornerRadius::same(3),
                    egui::Stroke::new(1.5, accent),
                    egui::StrokeKind::Outside,
                );

                // ----- Maniglia di ridimensionamento -----
                let handle_rect =
                    egui::Rect::from_center_size(rect.right_bottom(), egui::vec2(18.0, 18.0));
                let rh = ui.interact(
                    handle_rect,
                    ui.make_persistent_id(("tb_resize", page, idx)),
                    egui::Sense::drag(),
                );
                if rh.hovered() || rh.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                if rh.drag_started() {
                    self.push_undo_snapshot(page);
                }
                if rh.dragged() {
                    resize_to = rh.interact_pointer_pos();
                }
                ui.painter().rect_filled(
                    handle_rect.shrink(3.5),
                    egui::CornerRadius::same(2),
                    accent,
                );

                // Compact glass controls for the selected textbox.
                let mut t_toggle_bg = false;
                let bg_mode = g.bg_mode;
                let mut t_size: Option<f32> = None;
                let mut t_bold: Option<bool> = None;
                let mut t_italic: Option<bool> = None;
                let mut t_wrap_token: Option<&'static str> = None;
                let mut t_toggle_list = false;
                let mut t_color: Option<[u8; 3]> = None;
                let mut t_delete = false;
                let mut grip_started = false;
                let mut grip_delta = egui::Vec2::ZERO;
                let (fs, bold, italic, color) = (g.fs, g.bold, g.italic, g.color);

                let above = rect.top() - 46.0 >= ui.clip_rect().top();
                let (bar_pos, pivot) = if above {
                    (
                        egui::pos2(rect.left(), rect.top() - 8.0),
                        egui::Align2::LEFT_BOTTOM,
                    )
                } else {
                    (
                        egui::pos2(rect.left(), rect.bottom() + 8.0),
                        egui::Align2::LEFT_TOP,
                    )
                };

                let bar = egui::Area::new(ui.make_persistent_id(("tb_toolbar", page, idx)))
                    .fixed_pos(bar_pos)
                    .pivot(pivot)
                    .order(egui::Order::Foreground)
                    .constrain(true)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::window(ui.style())
                            .shadow(egui::Shadow::NONE)
                            .fill(self.modal_glass_frame(MENU_GLASS_ALPHA).fill)
                            .stroke(egui::Stroke::new(1.2, accent))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(6, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let grip = ui
                                        .add(
                                            egui::Label::new(
                                                egui::RichText::new("").size(16.0).color(fg),
                                            )
                                            // A handle, not text: dragging must not highlight it.
                                            .selectable(false)
                                            .sense(egui::Sense::drag()),
                                        )
                                        .on_hover_text("Drag to move")
                                        .on_hover_cursor(egui::CursorIcon::Grab);
                                    if grip.drag_started() {
                                        grip_started = true;
                                    }
                                    if grip.dragged() {
                                        grip_delta += grip.drag_delta();
                                    }

                                    ui.separator();

                                    let per_unit = self.points_per_font_unit();
                                    let mut s = fs * per_unit;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut s)
                                                .range(MIN_FONT_PT..=MAX_FONT_PT)
                                                .speed(0.5)
                                                .suffix(" pt"),
                                        )
                                        .changed()
                                    {
                                        t_size = Some(s / per_unit);
                                    }
                                    let format_response = ui
                                        .small_button("Aa")
                                        .on_hover_text("Text formatting")
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    egui::Popup::menu(&format_response)
                                        .id(ui.make_persistent_id(("tb_format_palette", page, idx)))
                                        .frame(
                                            self.modal_glass_frame(MENU_GLASS_ALPHA)
                                                .inner_margin(egui::Margin::symmetric(6, 4)),
                                        )
                                        .close_behavior(
                                            egui::PopupCloseBehavior::CloseOnClickOutside,
                                        )
                                        .show(|ui| {
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .add(crate::theme::selected_button(
                                                        egui::RichText::new("B").strong(),
                                                        bold,
                                                        ui.visuals(),
                                                    ))
                                                    .on_hover_text("Bold")
                                                    .clicked()
                                                {
                                                    t_bold = Some(!bold);
                                                }
                                                if ui
                                                    .add(crate::theme::selected_button(
                                                        egui::RichText::new("I").italics(),
                                                        italic,
                                                        ui.visuals(),
                                                    ))
                                                    .on_hover_text("Italic")
                                                    .clicked()
                                                {
                                                    t_italic = Some(!italic);
                                                }
                                                if ui
                                                    .add(egui::Button::new(
                                                        egui::RichText::new("U").underline(),
                                                    ))
                                                    .on_hover_text("Underline (__text__)")
                                                    .clicked()
                                                {
                                                    t_wrap_token = Some("__");
                                                }
                                                if ui
                                                    .add(egui::Button::new(
                                                        egui::RichText::new("S").strikethrough(),
                                                    ))
                                                    .on_hover_text("Strikethrough (~~text~~)")
                                                    .clicked()
                                                {
                                                    t_wrap_token = Some("~~");
                                                }
                                                if ui
                                                    .add(egui::Button::new("List"))
                                                    .on_hover_text("Toggle bullet list (- )")
                                                    .clicked()
                                                {
                                                    t_toggle_list = true;
                                                }
                                            });
                                        });
                                    let bg_label = match bg_mode {
                                        1 => " Bg: Dark",
                                        2 => " Bg: Light",
                                        _ => " Bg",
                                    };
                                    if ui
                                        .add(crate::theme::selected_button(
                                            bg_label,
                                            bg_mode != 0,
                                            ui.visuals(),
                                        ))
                                        .on_hover_text("Background: Off → Dark → Light")
                                        .clicked()
                                    {
                                        t_toggle_bg = true;
                                    }

                                    ui.separator();

                                    let (color_rect, color_response) = ui.allocate_exact_size(
                                        egui::vec2(24.0, 22.0),
                                        egui::Sense::click(),
                                    );
                                    ui.painter().circle_filled(
                                        color_rect.center(),
                                        8.5,
                                        rgb(color),
                                    );
                                    ui.painter().circle_stroke(
                                        color_rect.center(),
                                        9.5,
                                        egui::Stroke::new(
                                            if color_response.hovered() { 2.0 } else { 1.2 },
                                            fg,
                                        ),
                                    );
                                    let color_response = color_response
                                        .on_hover_text("Text color")
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    egui::Popup::menu(&color_response)
                                        .id(ui.make_persistent_id(("tb_color_palette", page, idx)))
                                        .frame(
                                            self.modal_glass_frame(MENU_GLASS_ALPHA)
                                                .inner_margin(egui::Margin::symmetric(6, 4)),
                                        )
                                        .show(|ui| {
                                            ui.horizontal(|ui| {
                                                for (pc, name) in ANNOTATION_PALETTE {
                                                    let (sw, response) = ui.allocate_exact_size(
                                                        egui::vec2(22.0, 22.0),
                                                        egui::Sense::click(),
                                                    );
                                                    ui.painter().circle_filled(
                                                        sw.center(),
                                                        8.5,
                                                        rgb(pc),
                                                    );
                                                    if pc == color || response.hovered() {
                                                        ui.painter().circle_stroke(
                                                            sw.center(),
                                                            10.0,
                                                            egui::Stroke::new(1.8, fg),
                                                        );
                                                    }
                                                    if response
                                                        .on_hover_text(name)
                                                        .on_hover_cursor(
                                                            egui::CursorIcon::PointingHand,
                                                        )
                                                        .clicked()
                                                    {
                                                        t_color = Some(pc);
                                                        ui.close();
                                                    }
                                                }
                                            });
                                        });

                                    ui.separator();
                                    if ui
                                        .small_button("")
                                        .on_hover_text("Delete text box [Del]")
                                        .clicked()
                                    {
                                        t_delete = true;
                                    }
                                    if ui
                                        .small_button("")
                                        .on_hover_text("Copy whole textbox")
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        if let Some(ann) =
                                            self.annotations.get(&page).and_then(|v| v.get(idx))
                                        {
                                            self.clipboard.set_text(
                                                ann.text
                                                    .trim_start_matches(['\u{200B}', '\u{200C}']),
                                            );
                                        }
                                    }
                                    if ui
                                        .add_sized(
                                            [48.0, 22.0],
                                            egui::Button::new(if editing {
                                                "Done"
                                            } else {
                                                "Edit"
                                            }),
                                        )
                                        .on_hover_text("Edit text or finish editing (Esc)")
                                        .clicked()
                                    {
                                        sel = Some((page, idx, !editing));
                                    }
                                });
                            });
                    });
                toolbar_rect = Some(bar.response.rect);

                if grip_started {
                    self.push_undo_snapshot(page);
                }
                move_delta += grip_delta;

                if t_delete {
                    self.push_undo_snapshot(page);
                    if let Some(list) = self.annotations.get_mut(&page)
                        && idx < list.len()
                    {
                        list.remove(idx);
                    }
                    sel = None;
                    dirty = true;
                    break;
                }

                if t_size.is_some()
                    || t_bold.is_some()
                    || t_italic.is_some()
                    || t_color.is_some()
                    || t_wrap_token.is_some()
                    || t_toggle_list
                    || t_toggle_bg
                {
                    self.push_undo_snapshot(page);
                    if let Some(color) = t_color
                        && self
                            .annotations
                            .get(&page)
                            .and_then(|v| v.get(idx))
                            .is_some()
                    {
                        self.remember_annotation_color(annotations::AnnotationKind::TextBox, color);
                    }
                    let per_unit = self.points_per_font_unit();
                    if let Some(ann) = self.annotations.get_mut(&page).and_then(|v| v.get_mut(idx))
                    {
                        if let Some(s) = t_size {
                            ann.font_size = s;
                            self.textbox_font_size = s * per_unit;
                        }
                        if let Some(b) = t_bold {
                            ann.bold = b;
                            self.textbox_bold = b;
                        }
                        if let Some(i) = t_italic {
                            ann.italic = i;
                            self.textbox_italic = i;
                        }
                        if let Some(c) = t_color {
                            ann.color = c;
                        }
                        if let Some(tok) = t_wrap_token {
                            if ann.text.starts_with(tok)
                                && ann.text.ends_with(tok)
                                && ann.text.len() >= tok.len() * 2
                            {
                                ann.text =
                                    ann.text[tok.len()..ann.text.len() - tok.len()].to_string();
                            } else {
                                ann.text = format!("{tok}{}{tok}", ann.text);
                            }
                        }
                        if t_toggle_list {
                            let all_bullets = ann
                                .text
                                .lines()
                                .filter(|l| !l.trim().is_empty())
                                .all(|l| l.starts_with("- "));
                            ann.text = ann
                                .text
                                .split('\n')
                                .map(|l| {
                                    if all_bullets {
                                        l.strip_prefix("- ").unwrap_or(l).to_string()
                                    } else if l.starts_with("- ") {
                                        l.to_string()
                                    } else {
                                        format!("- {l}")
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("\n");
                        }
                        if t_toggle_bg {
                            if ann.text.starts_with('\u{200B}') {
                                // Cycle from dark to light.
                                ann.text.remove(0);
                                ann.text.insert(0, '\u{200C}');
                            } else if ann.text.starts_with('\u{200C}') {
                                // Cycle from light to no background.
                                ann.text.remove(0);
                            } else {
                                // Cycle from no background to dark.
                                ann.text.insert(0, '\u{200B}');
                            }
                        }
                    }
                    dirty = true;
                }
            }

            // Apply movement or resizing.
            if move_delta != egui::Vec2::ZERO || resize_to.is_some() {
                let (p0, p1) = (g.p0, g.p1);
                let mut np0 = p0;
                let mut np1 = p1;

                if move_delta != egui::Vec2::ZERO {
                    let w = p1.0 - p0.0;
                    let h = p1.1 - p0.1;
                    np0.0 = (p0.0 + move_delta.x / pw).clamp(0.0, (1.0 - w).max(0.0));
                    np0.1 = (p0.1 + move_delta.y / ph).clamp(0.0, (1.0 - h).max(0.0));
                    np1 = (np0.0 + w, np0.1 + h);
                }
                if let Some(pos) = resize_to {
                    let nx = ((pos.x - page_rect.left()) / pw).clamp(0.0, 1.0);
                    let ny = ((pos.y - page_rect.top()) / ph).clamp(0.0, 1.0);
                    np1 = (nx.max(np0.0 + MIN_W), ny.max(np0.1 + MIN_H));
                }

                if let Some(ann) = self.annotations.get_mut(&page).and_then(|v| v.get_mut(idx)) {
                    ann.points = vec![np0, np1];
                }
                dirty = true;
            }
        }

        // 4. Escape, Delete, and outside clicks.
        if !egui::Popup::is_any_open(ui.ctx())
            && !just_created_this_frame
            && let Some((sp, si, ed)) = sel
            && sp == page
        {
            let (esc, del, pressed) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                    if i.pointer.primary_pressed() {
                        i.pointer.interact_pos()
                    } else {
                        None
                    },
                )
            });

            if esc {
                sel = if ed { Some((sp, si, false)) } else { None };
            } else if del && !ed && !ui.ctx().egui_wants_keyboard_input() {
                self.push_undo_snapshot(page);
                if let Some(list) = self.annotations.get_mut(&page)
                    && si < list.len()
                {
                    list.remove(si);
                }
                sel = None;
                dirty = true;
            } else if let Some(p) = pressed {
                let on_sel = sel_rect.is_some_and(|r| r.expand(RING + 2.0).contains(p));
                let on_bar = toolbar_rect.is_some_and(|r| r.expand(4.0).contains(p));
                let on_any = geos.iter().any(|g| g.hit.contains(p));
                if !on_sel && !on_bar && !on_any {
                    sel = None;
                }
            }
        }

        // 5. Save state.
        ui.data_mut(|d| match sel {
            Some(s) => {
                d.insert_temp(sel_key, s);
            }
            None => {
                d.remove::<(u32, usize, bool)>(sel_key);
            }
        });

        let prev_edit: Option<(u32, usize)> = ui.data(|d| d.get_temp(edit_prev_key));
        match sel {
            Some((sp, si, true)) if sp == page => {
                ui.data_mut(|d| d.insert_temp(edit_prev_key, (sp, si)));
            }
            _ => {
                if prev_edit.map(|p| p.0) == Some(page) {
                    ui.data_mut(|d| d.remove::<(u32, usize)>(edit_prev_key));
                }
            }
        }

        if page == self.current_page {
            self.selected_textbox = sel.filter(|s| s.0 == page).map(|s| s.1);
        }

        // Check whether the pointer is over a block or its toolbar.
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let over = pointer.is_some_and(|p| {
            geos.iter().any(|g| g.hit.contains(p))
                || sel_rect.is_some_and(|r| r.expand(RING).contains(p))
                || toolbar_rect.is_some_and(|r| r.contains(p))
        });
        let over_id = egui::Id::NULL.with(("pointer_over_textbox", page));
        ui.data_mut(|d| d.insert_temp(over_id, over));

        if dirty {
            self.save_study_edit();
        }
    }

    pub(super) fn annotation_cursor_icon(&self) -> &'static str {
        match self.annotation_tool {
            AnnotationTool::Cursor => "",
            AnnotationTool::Select => "",
            AnnotationTool::Draw => "",
            AnnotationTool::Highlight => "",
            AnnotationTool::Underline => "",
            AnnotationTool::TextBox => "",
            AnnotationTool::Eraser => "",
            AnnotationTool::Tape => "",
            AnnotationTool::Snip => "",
            AnnotationTool::Laser => "",
            AnnotationTool::Shape => match self.shape_kind {
                ShapeKind::Rect => "",
                ShapeKind::Circle => "",
                ShapeKind::Line => "",
                ShapeKind::Arrow => "",
            },
        }
    }

    pub(super) fn paint_annotation_cursor(&self, ctx: &egui::Context) {
        if self.annotation_tool == AnnotationTool::Cursor
            || self.pdf_panning
            || self.show_settings
            || self.radial_menu_pos.is_some()
            || ctx.output(|o| o.cursor_icon) != egui::CursorIcon::Crosshair
        {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let Some((layer, clip)) = ctx.data(|d| {
            d.get_temp::<(egui::LayerId, egui::Rect)>(egui::Id::unique("annotation_cursor_target"))
        }) else {
            return;
        };
        if !clip.contains(pos) || ctx.layer_id_at(pos) != Some(layer) {
            return;
        }
        if self.annotation_tool == AnnotationTool::Eraser {
            ctx.set_cursor_icon(egui::CursorIcon::None);
            return;
        }
        ctx.set_cursor_icon(egui::CursorIcon::None);
        let color = if self.annotation_tool.color_slot().is_some() {
            rgb(self.annotation_color())
        } else {
            egui::Color32::WHITE
        };
        paint_tool_cursor(
            ctx,
            layer,
            pos,
            self.annotation_tool,
            color,
            self.annotation_cursor_icon(),
        );
    }

    /// Saves the stroke being drawn on this page as one undo step.
    fn complete_active_stroke(&mut self, page: u32, slide_rect: egui::Rect) {
        let snapped = self.stroke_hold.take().is_some_and(|h| h.snapped());
        let Some(mut stroke) = self.active_stroke.take() else {
            return;
        };
        // Smoothing would round the corners of a snapped outline.
        if stroke.kind == annotations::AnnotationKind::Freehand && !snapped {
            annotations::pen::finish_stroke(
                &mut stroke,
                (slide_rect.width(), slide_rect.height()),
                &self.ink(),
            );
        }
        self.push_undo_snapshot(page);
        self.commit_annotation_color(stroke.kind, stroke.color);
        self.annotations.entry(page).or_default().push(stroke);
        self.save_study_edit();
    }

    /// The kind of mark the current tool draws by dragging.
    fn drawing_kind(&self) -> Option<annotations::AnnotationKind> {
        use annotations::AnnotationKind as Kind;
        Some(match self.annotation_tool {
            AnnotationTool::Draw => Kind::Freehand,
            AnnotationTool::Highlight => Kind::Highlight,
            AnnotationTool::Underline => Kind::Underline,
            AnnotationTool::Tape => Kind::Tape,
            AnnotationTool::Shape => match self.shape_kind {
                ShapeKind::Rect => Kind::Rect,
                ShapeKind::Circle => Kind::Circle,
                ShapeKind::Line => Kind::Line,
                ShapeKind::Arrow => Kind::Arrow,
            },
            _ => return None,
        })
    }

    /// Ends a stroke or text mark that the newly chosen tool cannot continue. The rest of the
    /// press does nothing, so that an eraser cannot take the mark straight back.
    fn finish_on_tool_change(&mut self, ui: &egui::Ui, page: u32, resp: &egui::Response) {
        let tool_kind = self.drawing_kind();
        let drawing_here = resp.is_pointer_button_down_on()
            || resp.dragged()
            || resp.drag_stopped()
            || (self.trackpad_drawing_active && resp.contains_pointer());
        // A pen stroke that snapped to a line or shape is still the pen's.
        let pen_shape = self.annotation_tool == AnnotationTool::Draw
            && self.stroke_hold.as_ref().is_some_and(|h| h.snapped());
        let stroke_over = drawing_here
            && !pen_shape
            && self
                .active_stroke
                .as_ref()
                .is_some_and(|s| Some(s.kind) != tool_kind);
        let text_over = self.markup_drag.as_ref().is_some_and(|(p, _, marks)| {
            *p == page && marks.first().is_some_and(|m| Some(m.kind) != tool_kind)
        });
        if !stroke_over && !text_over {
            return;
        }
        if stroke_over {
            self.complete_active_stroke(page, resp.rect);
        }
        if text_over && let Some((_, _, marks)) = self.markup_drag.take() {
            self.push_undo_snapshot(page);
            self.annotations.entry(page).or_default().extend(marks);
            self.save_study_edit();
        }
        self.click_guard.swallowing =
            ui.input(|i| i.pointer.primary_down() || i.pointer.primary_released());
    }

    /// One frame of a highlight or underline that follows the text.
    #[allow(clippy::too_many_arguments)]
    fn follow_text(
        &mut self,
        ui: &egui::Ui,
        page: u32,
        slide_rect: egui::Rect,
        to_norm: impl Fn(egui::Pos2) -> (f32, f32),
        pointer: Option<egui::Pos2>,
        resp: &egui::Response,
        held: bool,
    ) {
        let Some((_, anchor, mut marks)) = self.markup_drag.take() else {
            return;
        };
        let kind = if self.annotation_tool == AnnotationTool::Underline {
            annotations::AnnotationKind::Underline
        } else {
            annotations::AnnotationKind::Highlight
        };
        if let (Some(pos), Some(text)) = (pointer, self.viewer.text(page)) {
            let (x, y) = to_norm(pos);
            marks = annotations::markup::text_markup(
                kind,
                self.annotation_color(),
                self.new_stroke_width(kind, self.page_view(ui.ctx(), slide_rect)),
                text,
                (anchor, text.caret_at(x, y)),
            );
        }
        if resp.dragged() || held {
            self.markup_drag = Some((page, anchor, marks));
        } else if !marks.is_empty() {
            // Released: all lines are one undo step.
            self.push_undo_snapshot(page);
            self.commit_annotation_color(kind, marks[0].color);
            self.annotations.entry(page).or_default().extend(marks);
            self.save_study_edit();
        }
    }

    pub(super) fn handle_slide_annotations(
        &mut self,
        ui: &mut egui::Ui,
        page_num: u32,
        slide_rect: egui::Rect,
        img_resp: &egui::Response,
    ) {
        if self.pdf_panning {
            return;
        }
        // Right-click too: the radial menu it opens must act on the page.
        if img_resp.clicked() || img_resp.secondary_clicked() || img_resp.drag_started() {
            self.sketch.clear_focus();
        }
        // Screenshots are painted first so that text boxes (drawn right after) always end up on top.
        let image_has_cursor = self.image_annotations_ui(ui, page_num, slide_rect);
        // A zoomed or scrolled page reaches beyond its viewport, under the side panels. Only what
        // is visible may count as "the pointer is on the page": the rest of `slide_rect` lies
        // beneath the sketch and would take its shortcuts.
        let visible_rect = slide_rect.intersect(ui.clip_rect());
        // A shortcut can change the tool in the middle of a gesture: save what is drawn.
        self.finish_on_tool_change(ui, page_num, img_resp);
        // Decided before the text boxes, which can also react to the press.
        let swallowed = self.swallow_page_press(ui, visible_rect);
        self.handle_tape_buttons(ui, page_num, slide_rect, visible_rect);
        let inert;
        let img_resp = if swallowed || self.click_guard.swallowing {
            // A response that senses no press: nothing below can draw with it.
            inert = ui.interact(slide_rect, img_resp.id.with("swallowed"), egui::Sense::hover());
            &inert
        } else {
            img_resp
        };
        self.render_page_textboxes(ui, page_num, slide_rect);
        self.slide_rects.push((page_num, slide_rect));

        let page_scale = self.page_scale(slide_rect);
        let to_norm = |pos: egui::Pos2| -> (f32, f32) {
            (
                ((pos.x - slide_rect.left()) / slide_rect.width()).clamp(0.0, 1.0),
                ((pos.y - slide_rect.top()) / slide_rect.height()).clamp(0.0, 1.0),
            )
        };

        // A PDF text selection owns right-click; never open the radial tool menu over it.
        let selected_pdf_text = self.selection_text();
        if selected_pdf_text.is_some() {
            self.radial_menu_pos = None;
            let glass_style = self.menu_glass().modifier();
            egui::Popup::context_menu(img_resp)
                .style(glass_style)
                .show(|ui| {
                    if ui.button("  Copy").clicked() {
                        if let Some(text) = &selected_pdf_text {
                            self.clipboard.set_text(text);
                        }
                        ui.close();
                    }
                });
        } else if self.app_state.settings.radial_menu_enabled
            && self.annotation_tool != AnnotationTool::Select
            && img_resp.secondary_clicked()
        {
            self.radial_clipboard_image_available = screenshots::clipboard_has_image();
            self.radial_menu_pos = ui.input(|i| i.pointer.hover_pos());
        }

        let pointer_pos = ui.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
        // The PDF cursor yields to overlays and to image controls on the same layer.

        let pointer_on_pdf_layer = pointer_pos
            .map(|pos| ui.ctx().layer_id_at(pos) == Some(img_resp.layer_id))
            .unwrap_or(false);
        if !image_has_cursor && (img_resp.hovered() || img_resp.dragged()) && pointer_on_pdf_layer {
            let icon = match self.annotation_tool {
                AnnotationTool::Cursor | AnnotationTool::Select => egui::CursorIcon::Default,
                _ => egui::CursorIcon::Crosshair,
            };
            ui.ctx().set_cursor_icon(icon);
        }

        let pointer_in_slide = pointer_pos
            .map(|p| visible_rect.contains(p) && pointer_on_pdf_layer)
            .unwrap_or(false);
        if pointer_in_slide {
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    egui::Id::unique("annotation_cursor_target"),
                    (img_resp.layer_id, visible_rect),
                )
            });
        }
        let any_text_focused = ui.ctx().memory(|m| m.focused().is_some());

        let hold_key_down = !any_text_focused
            && pointer_in_slide
            && ui.input(|i| self.app_state.shortcuts.trackpad_draw_hold.is_held(i));

        let hold_just_started = hold_key_down && !self.trackpad_drawing_active;
        let hold_just_released = !hold_key_down && self.trackpad_drawing_active;
        if pointer_in_slide || hold_just_released {
            self.trackpad_drawing_active = hold_key_down;
        }

        // Follow the pen from the moment it touches down: egui only reports a drag after a few
        // pixels of movement, and the start of the stroke would be lost.
        // Every reading of the pen during this frame, with its pressure when the device has one
        // (a pen reports faster than the screen refreshes, so there can be several).
        let ink_prefs = self.ink();
        let pen_samples: Vec<annotations::pen::TracePoint> =
            if self.annotation_tool == AnnotationTool::Draw {
                let mut samples: Vec<_> = ui
                    .input(annotations::pen::frame_samples)
                    .into_iter()
                    .map(|s| annotations::pen::TracePoint {
                        pt: to_norm(s.pos),
                        pressure: s.pressure,
                    })
                    .collect();
                if samples.is_empty()
                    && let Some(pos) = pointer_pos
                {
                    samples.push(annotations::pen::TracePoint {
                        pt: to_norm(pos),
                        pressure: None,
                    });
                }
                samples
            } else {
                Vec::new()
            };
        if self.annotation_tool == AnnotationTool::Draw {
            let on_page = img_resp.is_pointer_button_down_on();
            let (pressed, down) =
                ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
            self.pen_trace
                .track(pressed && on_page, down && on_page, &pen_samples);
        }

        if pointer_in_slide && let Some(pos) = pointer_pos {
            self.pointer_on_page = Some((page_num, to_norm(pos)));
        }

        // Geometry of this page for the selection tool.
        let select_map = annotations::selection::Mapping {
            origin: slide_rect.min,
            scale: slide_rect.size(),
            px_per_pt: page_scale,
            max: egui::vec2(1.0, 1.0),
        };
        let select_text = |ann: &PageAnnotation| {
            let &(x, y) = ann.points.first()?;
            let end = ann.points.get(1).copied().unwrap_or((x + 0.16, y + 0.04));
            Some(egui::Rect::from_two_pos(
                select_map.to_screen((x, y)),
                select_map.to_screen(end),
            ))
        };
        if self.annotation_tool == AnnotationTool::Select {
            let mut list = self.annotations.remove(&page_num).unwrap_or_default();
            let moved = self.selection.interact(
                ui,
                img_resp,
                page_num,
                &mut list,
                select_map,
                slide_rect.intersect(ui.clip_rect()),
                &select_text,
            );
            if !list.is_empty() {
                self.annotations.insert(page_num, list);
            }
            if let Some(before) = moved {
                self.finish_selection_edit(page_num, before);
            }
            // Right-click on empty space opens the radial menu; on a drawing, the edit menu.
            let radial = self.app_state.settings.radial_menu_enabled;
            if radial && img_resp.secondary_clicked() && !self.selection.menu_on_item {
                self.radial_clipboard_image_available = screenshots::clipboard_has_image();
                self.radial_menu_pos = ui.input(|i| i.pointer.hover_pos());
            }
            if self.selection.page == page_num && (self.selection.menu_on_item || !radial) {
                let can_paste = self.annotation_clipboard.is_some();
                self.selection.context_menu(img_resp, can_paste);
                if let Some((command, at)) = self.selection.request.take() {
                    self.run_selection_command(false, command, Some(at));
                }
            }
        }

        // Highlight and underline take the text under the drag instead of drawing, if they can.
        let start_text = img_resp.drag_started() || hold_just_started;
        let snaps = match self.annotation_tool {
            AnnotationTool::Highlight => self.app_state.settings.highlight_snaps_to_text,
            AnnotationTool::Underline => self.app_state.settings.underline_snaps_to_text,
            _ => false,
        };
        if !snaps {
            self.markup_drag = None;
        } else if start_text {
            let pos = if hold_just_started {
                pointer_pos
            } else {
                ui.input(|i| i.pointer.press_origin())
                    .or(img_resp.interact_pointer_pos())
            };
            // No text layer (a scanned page), or a start away from the text: draw freely.
            self.markup_drag = pos.map(to_norm).and_then(|(x, y)| {
                let text = self.viewer.text(page_num)?;
                annotations::markup::near_text(text, x, y)
                    .then(|| (page_num, text.caret_at(x, y), Vec::new()))
            });
        }
        let following_text = self.markup_drag.as_ref().is_some_and(|m| m.0 == page_num);
        if following_text {
            self.follow_text(ui, page_num, slide_rect, to_norm, pointer_pos, img_resp, hold_key_down);
        }

        match self.annotation_tool {
            _ if following_text => {}
            AnnotationTool::Select => {}
            AnnotationTool::Cursor => {
                let mut hovered_link: Option<PdfLinkZone> = None;
                let mut over_text = false;

                if !image_has_cursor
                    && let Some(pos) = pointer_pos
                    && visible_rect.contains(pos)
                    && pointer_on_pdf_layer
                {
                    let (nx, ny) = to_norm(pos);

                    if let Some(links) = self.viewer.links(page_num) {
                        hovered_link = links
                            .iter()
                            .find(|l| {
                                nx >= l.rect[0]
                                    && nx <= l.rect[2]
                                    && ny >= l.rect[1]
                                    && ny <= l.rect[3]
                            })
                            .cloned();
                    }

                    if hovered_link.is_none()
                        && let Some(text) = self.viewer.text(page_num)
                    {
                        over_text = text.is_over_text(nx, ny);
                    }
                }

                if let Some(ref link) = hovered_link {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    if img_resp.clicked() {
                        if let Some(tp) = link.target_page {
                            self.go_to_page(tp, ui.ctx());
                        } else if let Some(ref url) = link.external_uri {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        }
                        return;
                    }
                } else if !image_has_cursor && pointer_on_pdf_layer && (over_text || self.selecting)
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                }

                // A pen or a finger drags the page instead of selecting text.
                if img_resp.drag_started() && !self.touch_pan.active() && !self.split_touch_pan.active() {
                    let origin = ui
                        .input(|i| i.pointer.press_origin())
                        .or(img_resp.interact_pointer_pos());
                    if let Some(pos) = origin {
                        let (nx, ny) = to_norm(pos);
                        if let Some(text) = self.viewer.text(page_num) {
                            let c = TextCaret {
                                page: page_num,
                                idx: text.caret_at(nx, ny),
                            };
                            self.pdf_selection = Some(TextSelection {
                                anchor: c,
                                focus: c,
                            });
                            self.selecting = true;
                        }
                    }
                } else if img_resp.triple_clicked() || img_resp.double_clicked() {
                    if let Some(pos) = img_resp.interact_pointer_pos() {
                        let (nx, ny) = to_norm(pos);
                        let line = img_resp.triple_clicked();
                        let range = self.viewer.text(page_num).and_then(|t| {
                            let ci = t.char_at(nx, ny)?;
                            Some(if line {
                                t.line_range(ci)
                            } else {
                                t.word_range(ci)
                            })
                        });
                        if let Some((a, b)) = range {
                            self.pdf_selection = Some(TextSelection {
                                anchor: TextCaret {
                                    page: page_num,
                                    idx: a,
                                },
                                focus: TextCaret {
                                    page: page_num,
                                    idx: b,
                                },
                            });
                        }
                    }
                } else if img_resp.clicked() {
                    self.pdf_selection = None;
                }
            }
            AnnotationTool::Eraser => {
                if let Some(pos) = pointer_pos {
                    let radius = self.ink().eraser_reach(self.page_view(ui.ctx(), slide_rect));
                    if pointer_in_slide
                        && ui.clip_rect().contains(pos)
                        && !crate::workspace::cursor_hidden(ui.ctx())
                    {
                        // The circle is the real reach of the eraser.
                        ui.painter().circle_stroke(
                            pos,
                            radius,
                            egui::Stroke::new(1.0, egui::Color32::from_black_alpha(140)),
                        );
                    }
                    if img_resp.clicked() || img_resp.dragged() || hold_key_down {
                        // Test the whole path since the previous frame, so that a quick sweep
                        // cannot jump over a stroke.
                        let delta = if img_resp.dragged() || hold_key_down {
                            ui.input(|i| i.pointer.delta())
                        } else {
                            egui::Vec2::ZERO
                        };
                        let probe = annotations::ink::EraserProbe::sweep(pos, delta, radius);
                        let before_state =
                            self.annotations.get(&page_num).cloned().unwrap_or_default();
                        let whole = self.ink().erase_whole_strokes;
                        let mut changed = false;

                        if let Some(list) = self.annotations.get_mut(&page_num) {
                            *list = std::mem::take(list)
                                .into_iter()
                                .flat_map(|ann| {
                                    match erase_on_page(&ann, slide_rect, page_scale, &probe, whole)
                                    {
                                        Some(left) => {
                                            changed = true;
                                            left
                                        }
                                        None => vec![ann],
                                    }
                                })
                                .collect();
                        }

                        if changed {
                            // One undo step for the whole sweep.
                            if self.erase_gesture_page != Some(page_num) {
                                self.record_annotation_undo(page_num, before_state);
                                self.erase_gesture_page = Some(page_num);
                            }
                            self.selected_textbox = None;

                            self.save_study_edit();
                        }
                    }
                }
            }
            AnnotationTool::TextBox => {}
            AnnotationTool::Laser => {
                if pointer_in_slide
                    && (img_resp.dragged() || hold_key_down)
                    && let Some(pos) = pointer_pos
                {
                    self.laser_trail
                        .push((to_norm(pos), std::time::Instant::now()));
                    ui.ctx().request_repaint();
                }
            }
            AnnotationTool::Snip => {
                let started = img_resp.drag_started() || hold_just_started;
                let active_move = img_resp.dragged() || hold_key_down;
                let stopped = img_resp.drag_stopped() || hold_just_released;

                if started {
                    let press_pos = if hold_just_started {
                        pointer_pos
                    } else {
                        ui.input(|i| i.pointer.press_origin())
                            .or(img_resp.interact_pointer_pos())
                            .or(pointer_pos)
                    };
                    if let Some(pos) = press_pos {
                        let pt = to_norm(pos);
                        self.active_snip_rect = Some((page_num, pt, pt));
                    }
                } else if active_move {
                    if let (Some(pos), Some(snip)) = (pointer_pos, self.active_snip_rect.as_mut())
                        && snip.0 == page_num
                    {
                        snip.2 = to_norm(pos);
                    }
                } else if stopped
                    && let Some((sp, p1, p2)) = self.active_snip_rect.take()
                    && sp == page_num
                {
                    match crop_slide_region_to_png(
                        &self.pdf_path,
                        page_num,
                        p1,
                        p2,
                        self.pdf_dark_mode,
                    ) {
                        Ok(png_path) => {
                            let md_link = format!(
                                "\n![Snip p.{}]({})\n",
                                page_num,
                                paths::file_uri(&png_path)
                            );
                            self.current_note.push_str(&md_link);
                            self.sync_and_save();
                            self.show_notes = true;
                            self.toast_message = Some((
                                format!(" Snip saved to page {} notes", self.note_page),
                                std::time::Instant::now(),
                            ));
                        }
                        Err(e) => {
                            self.toast_message =
                                Some((format!(" Snip failed: {}", e), std::time::Instant::now()));
                        }
                    }
                }
            }
            tool => {
                let kind = match tool {
                    AnnotationTool::Highlight => annotations::AnnotationKind::Highlight,
                    AnnotationTool::Underline => annotations::AnnotationKind::Underline,
                    AnnotationTool::Tape => annotations::AnnotationKind::Tape,
                    AnnotationTool::Shape => match self.shape_kind {
                        ShapeKind::Rect => annotations::AnnotationKind::Rect,
                        ShapeKind::Circle => annotations::AnnotationKind::Circle,
                        ShapeKind::Line => annotations::AnnotationKind::Line,
                        ShapeKind::Arrow => annotations::AnnotationKind::Arrow,
                    },
                    _ => annotations::AnnotationKind::Freehand,
                };

                let started = img_resp.drag_started() || hold_just_started;
                let active_move = img_resp.dragged() || hold_key_down;
                let stopped = img_resp.drag_stopped() || hold_just_released;

                if started {
                    let press_pos = if hold_just_started {
                        pointer_pos
                    } else {
                        ui.input(|i| i.pointer.press_origin())
                            .or(img_resp.interact_pointer_pos())
                            .or(pointer_pos)
                    };
                    if let Some(pos) = press_pos {
                        let pt = to_norm(pos);
                        let trace = self.pen_trace.take();
                        let view = self.page_view(ui.ctx(), slide_rect);
                        let mut stroke = annotations::PageAnnotation {
                            kind,
                            color: self.annotation_color(),
                            points: vec![pt, pt],
                            text: String::new(),
                            font_size: self.textbox_font_size,
                            bold: false,
                            italic: false,
                            stroke_width: self.new_stroke_width(kind, view),
                            widths: Vec::new(),
                            native_source: None,
                        };
                        if kind == annotations::AnnotationKind::Freehand {
                            // Start from the path since the pen touched down (a held key draws
                            // without touching: nothing to take from it).
                            let trace = if hold_just_started { Vec::new() } else { trace };
                            annotations::pen::seed_stroke(&mut stroke, &trace, pt, &ink_prefs);
                        }
                        self.stroke_hold = (kind == annotations::AnnotationKind::Freehand
                            && ink_prefs.hold_to_snap)
                            .then(|| {
                                let now = ui.input(|i| i.time);
                                annotations::snap::Hold::new(pos, now)
                            });
                        self.active_stroke = Some(stroke);
                    }
                } else if active_move {
                    if let (Some(pos), Some(stroke)) = (pointer_pos, &mut self.active_stroke) {
                        let pt = to_norm(pos);
                        if let Some(hold) = &mut self.stroke_hold {
                            if !hold.snapped() {
                                for sample in &pen_samples {
                                    annotations::pen::extend_stroke(stroke, *sample, &ink_prefs);
                                }
                            }
                            let map = annotations::selection::Mapping {
                                origin: slide_rect.min,
                                scale: slide_rect.size(),
                                px_per_pt: page_scale,
                                max: egui::vec2(1.0, 1.0),
                            };
                            hold.update(ui.ctx(), pos, stroke, map);
                        } else {
                        match stroke.kind {
                            annotations::AnnotationKind::Freehand => {
                                for sample in &pen_samples {
                                    annotations::pen::extend_stroke(stroke, *sample, &ink_prefs);
                                }
                            }
                            _ => {
                                if stroke.points.len() >= 2 {
                                    *stroke.points.last_mut().unwrap() = pt;
                                }
                            }
                        }
                        }
                    }
                } else if stopped {
                    self.complete_active_stroke(page_num, slide_rect);
                }
            }
        }

        // A tap, or a stroke shorter than egui's click distance, is a click and never starts a
        // drag: draw it as a dot, like the sketch does.
        if self.annotation_tool == AnnotationTool::Draw
            && img_resp.clicked()
            && self.active_stroke.is_none()
            && !self.pdf_panning
            && let Some(pos) = img_resp.interact_pointer_pos().or(pointer_pos)
        {
            let pt = to_norm(pos);
            let trace = self.pen_trace.take();
            self.push_undo_snapshot(page_num);
            let color = self.annotation_color();
            self.commit_annotation_color(annotations::AnnotationKind::Freehand, color);
            let mut dot = annotations::PageAnnotation {
                kind: annotations::AnnotationKind::Freehand,
                color,
                points: Vec::new(),
                text: String::new(),
                font_size: self.textbox_font_size,
                bold: false,
                italic: false,
                stroke_width: self.new_stroke_width(
                    annotations::AnnotationKind::Freehand,
                    self.page_view(ui.ctx(), slide_rect),
                ),
                widths: Vec::new(),
                native_source: None,
            };
            annotations::pen::tap_stroke(&mut dot, &trace, pt, &ink_prefs);
            self.annotations.entry(page_num).or_default().push(dot);
            self.save_study_edit();
        }

        // Paint saved annotations + active stroke + Snip rect + Laser trail + Text selection
        let painter = ui.painter_at(slide_rect);
        if let Some(page_anns) = self.annotations.get(&page_num) {
            for ann in page_anns {
                if ann.kind == annotations::AnnotationKind::Tape
                    && self.revealed_tapes.contains(&crate::workspace::tapes::key(page_num, ann))
                {
                    if ann.points.len() >= 2 {
                        let p1 = egui::pos2(
                            slide_rect.left() + ann.points[0].0 * slide_rect.width(),
                            slide_rect.top() + ann.points[0].1 * slide_rect.height(),
                        );
                        let last = *ann.points.last().unwrap();
                        let p2 = egui::pos2(
                            slide_rect.left() + last.0 * slide_rect.width(),
                            slide_rect.top() + last.1 * slide_rect.height(),
                        );
                        let r = egui::Rect::from_two_pos(p1, p2);
                        painter.rect_stroke(
                            r,
                            egui::CornerRadius::same(4),
                            egui::Stroke::new(
                                1.5,
                                egui::Color32::from_rgba_unmultiplied(
                                    ann.color[0],
                                    ann.color[1],
                                    ann.color[2],
                                    90,
                                ),
                            ),
                            egui::StrokeKind::Inside,
                        );
                    }
                } else {
                    Self::paint_annotation(&painter, slide_rect, ann, page_scale);
                }
            }
        }

        if let Some((page, _, marks)) = &self.markup_drag
            && *page == page_num
        {
            for mark in marks {
                Self::paint_annotation(&painter, slide_rect, mark, page_scale);
            }
        }
        if let Some(active) = &self.active_stroke
            && (img_resp.dragged() || self.trackpad_drawing_active)
        {
            Self::paint_annotation(&painter, slide_rect, active, page_scale);
        }

        if let Some((snip_page, p1, p2)) = self.active_snip_rect
            && snip_page == page_num
        {
            let r = egui::Rect::from_two_pos(
                egui::pos2(
                    slide_rect.left() + p1.0 * slide_rect.width(),
                    slide_rect.top() + p1.1 * slide_rect.height(),
                ),
                egui::pos2(
                    slide_rect.left() + p2.0 * slide_rect.width(),
                    slide_rect.top() + p2.1 * slide_rect.height(),
                ),
            );
            painter.rect_filled(
                r,
                egui::CornerRadius::same(3),
                egui::Color32::from_rgba_unmultiplied(125, 156, 255, 45),
            );
            painter.rect_stroke(
                r,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.8, rgb(self.theme.accent)),
                egui::StrokeKind::Inside,
            );
        }

        let now = std::time::Instant::now();
        self.laser_trail
            .retain(|&(_, t)| now.duration_since(t).as_secs_f32() < 1.2);
        if !self.laser_trail.is_empty() {
            for win in self.laser_trail.windows(2) {
                let ((x0, y0), _) = win[0];
                let ((x1, y1), t1) = win[1];
                let age = now.duration_since(t1).as_secs_f32();
                let alpha = ((1.0 - (age / 1.2)).clamp(0.0, 1.0) * 240.0) as u8;
                let p0 = egui::pos2(
                    slide_rect.left() + x0 * slide_rect.width(),
                    slide_rect.top() + y0 * slide_rect.height(),
                );
                let p1 = egui::pos2(
                    slide_rect.left() + x1 * slide_rect.width(),
                    slide_rect.top() + y1 * slide_rect.height(),
                );
                painter.line_segment(
                    [p0, p1],
                    egui::Stroke::new(
                        5.0,
                        egui::Color32::from_rgba_unmultiplied(255, 45, 55, alpha / 2),
                    ),
                );
                painter.line_segment(
                    [p0, p1],
                    egui::Stroke::new(
                        2.2,
                        egui::Color32::from_rgba_unmultiplied(255, 220, 220, alpha),
                    ),
                );
            }
            if !pointer_in_slide && let Some(&((lx, ly), timestamp)) = self.laser_trail.last() {
                let head = egui::pos2(
                    slide_rect.left() + lx * slide_rect.width(),
                    slide_rect.top() + ly * slide_rect.height(),
                );
                let alpha = ((1.0 - now.duration_since(timestamp).as_secs_f32() / 1.2)
                    .clamp(0.0, 1.0)
                    * 255.0) as u8;
                paint_laser_spot(&painter, head, alpha);
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }

        self.paint_text_selection(&painter, page_num, slide_rect);
        self.paint_search_highlight(&painter, page_num, slide_rect);
        // Last word on the pointer: the text and link cursors above must not hide that the page
        // is being dragged. A pen that only taps is not dragging yet.
        let touch_panning = (self.touch_pan.active() || self.split_touch_pan.active())
            && ui.input(|i| i.pointer.is_decidedly_dragging());
        if self.pdf_panning || touch_panning {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }

        // Above the drawings, and with the last word on the pointer.
        self.paint_tape_buttons(ui, &painter, page_num, slide_rect);

        if self.annotation_tool == AnnotationTool::Select {
            self.selection.accent = rgb(self.theme.accent);
            let empty = Vec::new();
            let list = self.annotations.get(&page_num).unwrap_or(&empty);
            self.selection
                .paint(
                    ui,
                    &painter,
                    page_num,
                    list,
                    select_map,
                    slide_rect.intersect(ui.clip_rect()),
                    &select_text,
                );
        }
    }

    pub(super) fn push_undo_snapshot(&mut self, page: u32) {
        let current_state = self.annotations.get(&page).cloned().unwrap_or_default();
        self.record_annotation_undo(page, current_state);
    }

    pub(super) fn record_annotation_undo(&mut self, page: u32, current_state: Vec<PageAnnotation>) {
        self.sketch.clear_focus();
        let stack = self.undo_stack.entry(page).or_default();
        // Cap history to 40 steps per page to keep RAM negligible
        if stack.len() >= 40 {
            stack.remove(0);
        }
        stack.push(current_state);
        // Any new drawing action invalidates the redo branch for that page
        self.redo_stack.remove(&page);
    }

    pub(super) fn can_undo_annotation(&self, page: u32) -> bool {
        self.undo_stack
            .get(&page)
            .is_some_and(|stack| !stack.is_empty())
    }

    pub(super) fn undo_annotation(&mut self, page: u32) {
        if let Some(stack) = self.undo_stack.get_mut(&page)
            && let Some(prev_state) = stack.pop()
        {
            let current_state = self.annotations.get(&page).cloned().unwrap_or_default();
            self.redo_stack.entry(page).or_default().push(current_state);
            if prev_state.is_empty() {
                self.annotations.remove(&page);
            } else {
                self.annotations.insert(page, prev_state);
            }
            self.selected_textbox = None;
            self.image_crop = None;
            self.textbox_epoch = self.textbox_epoch.wrapping_add(1);
            self.sketch.clear_focus();
            self.save_study_edit();
            self.toast_message = Some((" Undo annotation".to_string(), std::time::Instant::now()));
        }
    }

    pub(super) fn can_redo_annotation(&self, page: u32) -> bool {
        self.redo_stack
            .get(&page)
            .is_some_and(|stack| !stack.is_empty())
    }

    pub(super) fn redo_annotation(&mut self, page: u32) {
        if let Some(stack) = self.redo_stack.get_mut(&page)
            && let Some(next_state) = stack.pop()
        {
            let current_state = self.annotations.get(&page).cloned().unwrap_or_default();
            self.undo_stack.entry(page).or_default().push(current_state);
            self.annotations.insert(page, next_state);
            self.selected_textbox = None;
            self.image_crop = None;
            self.textbox_epoch = self.textbox_epoch.wrapping_add(1);
            self.sketch.clear_focus();
            self.save_study_edit();
            self.toast_message = Some((" Redo annotation".to_string(), std::time::Instant::now()));
        }
    }
    fn crop_image_edges(
        &mut self,
        ui: &mut egui::Ui,
        target: (u32, usize),
        image: egui::Rect,
        cursor: &mut Option<egui::CursorIcon>,
    ) -> Option<egui::Rect> {
        if !image.is_positive() {
            return None;
        }
        let accent = rgb(self.theme.accent);
        let mut drag = self.image_crop.as_ref().and_then(|crop| crop.drag);
        let mut kept = image;
        let mut applied = None;
        for edge in [
            CropEdge::Left,
            CropEdge::Right,
            CropEdge::Top,
            CropEdge::Bottom,
        ] {
            let (hit_rect, resize_cursor) = edge.handle(image);
            let response = ui.interact(
                hit_rect,
                ui.make_persistent_id(("image_crop_edge", target, edge)),
                egui::Sense::drag(),
            );
            if response.hovered() || response.dragged() {
                *cursor = Some(resize_cursor);
            }
            if response.drag_started()
                && let Some(start) = ui
                    .input(|input| input.pointer.press_origin())
                    .or(response.interact_pointer_pos())
            {
                drag = Some((edge, start));
            }
            if let Some((active_edge, start)) = drag
                && active_edge == edge
            {
                *cursor = Some(resize_cursor);
                if let Some(pos) = response.interact_pointer_pos() {
                    kept = edge.trim(image, pos - start);
                    if response.drag_stopped() && kept != image {
                        applied = Some(egui::Rect::from_min_max(
                            ((kept.min - image.min) / image.size()).to_pos2(),
                            ((kept.max - image.min) / image.size()).to_pos2(),
                        ));
                    }
                }
                if response.drag_stopped() || !ui.input(|input| input.pointer.primary_down()) {
                    drag = None;
                }
            }
        }
        if let Some(crop) = &mut self.image_crop {
            crop.drag = drag;
        }

        let shade = egui::Color32::from_black_alpha(145);
        for outside in [
            egui::Rect::from_min_max(image.min, egui::pos2(kept.left(), image.bottom())),
            egui::Rect::from_min_max(egui::pos2(kept.right(), image.top()), image.max),
            egui::Rect::from_min_max(egui::pos2(kept.left(), image.top()), kept.right_top()),
            egui::Rect::from_min_max(kept.left_bottom(), egui::pos2(kept.right(), image.bottom())),
        ] {
            if outside.is_positive() {
                ui.painter().rect_filled(outside, 0, shade);
            }
        }
        ui.painter().rect_stroke(
            kept,
            0,
            egui::Stroke::new(1.5, accent),
            egui::StrokeKind::Inside,
        );
        for center in [
            kept.center_top(),
            kept.center_bottom(),
            kept.left_center(),
            kept.right_center(),
        ] {
            let horizontal = center.y == kept.top() || center.y == kept.bottom();
            let size = if horizontal {
                egui::vec2(18.0_f32.min(kept.width()), 4.0)
            } else {
                egui::vec2(4.0, 18.0_f32.min(kept.height()))
            };
            ui.painter()
                .rect_filled(egui::Rect::from_center_size(center, size), 2, accent);
        }
        applied
    }

    fn apply_image_crop(
        &mut self,
        (page, index): (u32, usize),
        kept: egui::Rect,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let ann = &self.annotations[&page][index];
        let dir = audio::AudioDocIndex::media_dir_for_pdf(&self.pdf_path).join("screenshots");
        let image = image::open(dir.join(&ann.text))?.into_rgba8();
        let (w, h) = image.dimensions();
        let pixel = |fraction: f32, dimension: u32| (fraction * dimension as f32).round() as u32;
        let left = pixel(kept.left(), w).min(w - 1);
        let top = pixel(kept.top(), h).min(h - 1);
        let right = pixel(kept.right(), w).clamp(left + 1, w);
        let bottom = pixel(kept.bottom(), h).clamp(top + 1, h);
        if (left, top, right, bottom) == (0, 0, w, h) {
            return Ok(());
        }
        let cropped =
            image::imageops::crop_imm(&image, left, top, right - left, bottom - top).to_image();
        let shot = screenshots::Shot {
            width: cropped.width(),
            height: cropped.height(),
            rgba: cropped.into_raw(),
        };
        let page_rect = egui::Rect::from_two_pos(ann.points[0].into(), ann.points[1].into());
        let transform = |x, y| {
            (
                page_rect.left() + page_rect.width() * (x as f32 / w as f32),
                page_rect.top() + page_rect.height() * (y as f32 / h as f32),
            )
        };
        let points = vec![transform(left, top), transform(right, bottom)];
        // Keep the previous file available to undo, and give the crop a fresh texture URI.
        let path = screenshots::save_png(&shot, &dir)?;
        self.push_undo_snapshot(page);
        let ann = &mut self.annotations.get_mut(&page).unwrap()[index];
        ann.points = points;
        ann.text = path.file_name().unwrap().to_string_lossy().into_owned();
        self.save_study_edit();
        Ok(())
    }

    /// Draw page images and handle selection, movement, resizing, cropping, and deletion.
    /// Interactions are enabled only with the Cursor tool so other tools
    /// can draw over the image.
    fn image_annotations_ui(
        &mut self,
        ui: &mut egui::Ui,
        page_num: u32,
        slide_rect: egui::Rect,
    ) -> bool {
        let img_idx: Vec<usize> = match self.annotations.get(&page_num) {
            Some(list) => list
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.kind == annotations::AnnotationKind::Image && a.points.len() >= 2
                })
                .map(|(i, _)| i)
                .collect(),
            None => return false,
        };
        if img_idx.is_empty() {
            return false;
        }
        let cursor_tool = matches!(self.annotation_tool, AnnotationTool::Cursor);
        if !cursor_tool && matches!(self.selected_image, Some((p, _)) if p == page_num) {
            self.selected_image = None;
        }
        if let Some((p, i)) = self.selected_image
            && p == page_num
            && !img_idx.contains(&i)
        {
            self.selected_image = None;
        }
        if self
            .image_crop
            .as_ref()
            .is_some_and(|crop| Some(crop.target) != self.selected_image)
        {
            self.image_crop = None;
        }
        let cropping_page = self
            .image_crop
            .as_ref()
            .is_some_and(|crop| crop.target.0 == page_num);

        let dir = audio::AudioDocIndex::media_dir_for_pdf(&self.pdf_path).join("screenshots");
        let (sw, sh) = (slide_rect.width().max(1.0), slide_rect.height().max(1.0));
        let to_screen = |(nx, ny): (f32, f32)| {
            egui::pos2(slide_rect.left() + nx * sw, slide_rect.top() + ny * sh)
        };
        let to_norm = |p: egui::Pos2| {
            (
                (p.x - slide_rect.left()) / sw,
                (p.y - slide_rect.top()) / sh,
            )
        };

        let mut new_drag: Option<ImageDrag> = None;
        let mut cursor_icon: Option<egui::CursorIcon> = None;

        // Draw each image and its hit area.
        for &i in &img_idx {
            let (p0, p1, name) = {
                let a = &self.annotations[&page_num][i];
                (a.points[0], a.points[1], a.text.clone())
            };
            let rect = egui::Rect::from_two_pos(to_screen(p0), to_screen(p1));
            let uri = paths::file_uri(&dir.join(&name));
            egui::Image::new(uri).paint_at(ui, rect);

            if !cursor_tool {
                continue;
            }
            let resp = ui.interact(
                rect,
                ui.make_persistent_id(("img_ann", page_num, i)),
                egui::Sense::click_and_drag(),
            );
            if cropping_page && self.selected_image == Some((page_num, i)) {
                if resp.hovered() {
                    cursor_icon = Some(egui::CursorIcon::Default);
                }
                continue;
            } else if resp.hovered() || resp.dragged() {
                cursor_icon = Some(if resp.dragged() {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
            if resp.clicked() || resp.drag_started() {
                if self.selected_image != Some((page_num, i)) {
                    self.image_crop = None;
                }
                self.selected_image = Some((page_num, i));
            }
            if resp.drag_started() {
                // Start dragging from the exact press position.
                let origin = ui
                    .input(|i| i.pointer.press_origin())
                    .or(resp.interact_pointer_pos());
                if let Some(pos) = origin {
                    let (px, py) = to_norm(pos);
                    new_drag = Some(ImageDrag {
                        page: page_num,
                        idx: i,
                        mode: ImageDragMode::Move {
                            grab: (px - p0.0.min(p1.0), py - p0.1.min(p1.1)),
                        },
                    });
                }
            }
        }

        // Selected image border and corner handles.
        let mut delete_clicked = false;
        if let Some((sp, si)) = self.selected_image
            && cursor_tool
            && sp == page_num
        {
            let (p0, p1) = {
                let a = &self.annotations[&page_num][si];
                (a.points[0], a.points[1])
            };
            let (x0, x1) = (p0.0.min(p1.0), p0.0.max(p1.0));
            let (y0, y1) = (p0.1.min(p1.1), p0.1.max(p1.1));
            let rect = egui::Rect::from_two_pos(to_screen((x0, y0)), to_screen((x1, y1)));
            let target = (sp, si);
            let cropping = self
                .image_crop
                .as_ref()
                .is_some_and(|crop| crop.target == target);
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.5_f32, rgb(self.theme.accent)),
                egui::StrokeKind::Outside,
            );

            if cropping {
                if let Some(kept) = self.crop_image_edges(ui, target, rect, &mut cursor_icon)
                    && let Err(error) = self.apply_image_crop(target, kept)
                {
                    self.audio_toast(format!("Could not crop image: {error}"));
                }
            } else {
                // Corners are TL, TR, BR, BL; the opposite corner is (k + 2) % 4.
                let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
                for (k, &c) in corners.iter().enumerate() {
                    let pos = to_screen(c);
                    let hrect = egui::Rect::from_center_size(pos, egui::vec2(12.0, 12.0));
                    let resp = ui.interact(
                        hrect,
                        ui.make_persistent_id(("img_ann_handle", page_num, si, k)),
                        egui::Sense::drag(),
                    );
                    ui.painter().rect_filled(
                        hrect,
                        egui::CornerRadius::same(2),
                        rgb(self.theme.accent),
                    );
                    ui.painter().rect_stroke(
                        hrect,
                        egui::CornerRadius::same(2),
                        egui::Stroke::new(1.0_f32, egui::Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                    if resp.hovered() || resp.dragged() {
                        cursor_icon = Some(if k % 2 == 0 {
                            egui::CursorIcon::ResizeNwSe
                        } else {
                            egui::CursorIcon::ResizeNeSw
                        });
                    }
                    if resp.drag_started() {
                        new_drag = Some(ImageDrag {
                            page: page_num,
                            idx: si,
                            mode: ImageDragMode::Resize {
                                anchor: corners[(k + 2) % 4],
                            },
                        });
                    }
                }
            }

            // Image actions sit side by side in the top-right corner.
            let muted_icon = rgb(self.theme.fg_muted);
            let action_icon_color = |hovered| {
                if hovered {
                    egui::Color32::WHITE
                } else {
                    muted_icon
                }
            };
            let pad = 6.0;
            let radius = 10.0; // 20 px diameter.
            let btn_center = egui::pos2(
                (rect.right() - pad - radius).max(slide_rect.left() + 3.0 * radius + 4.0),
                (rect.top() + pad + radius).min(rect.bottom() - radius),
            );
            let crop_center = btn_center - egui::vec2(radius * 2.0 + 4.0, 0.0);
            let crop_resp = ui.interact(
                egui::Rect::from_center_size(crop_center, egui::Vec2::splat(radius * 2.0)),
                ui.make_persistent_id(("img_ann_crop_btn", page_num, si)),
                egui::Sense::click(),
            );
            let crop_label = if cropping {
                "Exit image crop [Esc]"
            } else {
                "Crop image"
            };
            crop_resp
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crop_label));
            let crop_resp = crop_resp.on_hover_text(crop_label);
            if crop_resp.hovered() {
                cursor_icon = Some(egui::CursorIcon::PointingHand);
            }
            if crop_resp.clicked() {
                self.image_crop = (!cropping).then_some(ImageCrop { target, drag: None });
                self.image_drag = None;
                ui.ctx().request_repaint();
            }
            let crop_active = self.image_crop.is_some();
            ui.painter().circle_filled(
                crop_center,
                radius,
                rgb(if crop_active || crop_resp.hovered() {
                    self.theme.bg_active
                } else {
                    self.theme.bg_hover
                }),
            );
            ui.painter().circle_stroke(
                crop_center,
                radius,
                egui::Stroke::new(
                    1.0,
                    rgb(if crop_active {
                        self.theme.accent
                    } else {
                        self.theme.border
                    }),
                ),
            );
            let color = action_icon_color(crop_resp.hovered());
            let icon =
                ui.painter()
                    .layout_no_wrap("".into(), egui::FontId::proportional(12.0), color);
            ui.painter().galley(
                crop_center - icon.mesh_bounds.center().to_vec2(),
                icon,
                color,
            );

            let btn_rect =
                egui::Rect::from_center_size(btn_center, egui::vec2(radius * 2.0, radius * 2.0));
            let del_resp = ui.interact(
                btn_rect,
                ui.make_persistent_id(("img_ann_delete_btn", page_num, si)),
                egui::Sense::click(),
            );

            let bg_color = if del_resp.hovered() {
                cursor_icon = Some(egui::CursorIcon::PointingHand);
                rgb(self.theme.bg_active)
            } else {
                rgb(self.theme.bg_hover)
            };
            let icon_color = action_icon_color(del_resp.hovered());

            // Circular background.
            ui.painter().circle_filled(btn_center, radius, bg_color);
            ui.painter().circle_stroke(
                btn_center,
                radius,
                egui::Stroke::new(1.0, rgb(self.theme.border)),
            );

            // Compact delete icon.
            let c = btn_center;
            let s = egui::Stroke::new(1.2, icon_color);
            let s_thin = egui::Stroke::new(1.0, icon_color);

            // Horizontal lid.
            ui.painter()
                .line_segment([c + egui::vec2(-4.2, -2.6), c + egui::vec2(4.2, -2.6)], s);
            // Top handle.
            ui.painter().line_segment(
                [c + egui::vec2(-1.5, -4.0), c + egui::vec2(1.5, -4.0)],
                s_thin,
            );
            ui.painter().line_segment(
                [c + egui::vec2(-1.5, -4.0), c + egui::vec2(-1.5, -2.6)],
                s_thin,
            );
            ui.painter().line_segment(
                [c + egui::vec2(1.5, -4.0), c + egui::vec2(1.5, -2.6)],
                s_thin,
            );
            // Bin body.
            let body = vec![
                c + egui::vec2(-3.2, -2.6),
                c + egui::vec2(-2.6, 4.0),
                c + egui::vec2(2.6, 4.0),
                c + egui::vec2(3.2, -2.6),
            ];
            ui.painter().add(egui::Shape::line(body, s));
            // Due linee verticali interne
            ui.painter().line_segment(
                [c + egui::vec2(-1.0, -0.8), c + egui::vec2(-0.9, 2.4)],
                s_thin,
            );
            ui.painter().line_segment(
                [c + egui::vec2(1.0, -0.8), c + egui::vec2(0.9, 2.4)],
                s_thin,
            );

            if del_resp.clicked() {
                delete_clicked = true;
            }
        }
        if let Some(icon) = cursor_icon {
            ui.ctx().set_cursor_icon(icon);
        }

        // Drag in progress.
        if let Some(d) = new_drag {
            self.push_undo_snapshot(page_num);
            self.image_drag = Some(d);
        }
        if let Some(d) = self.image_drag
            && d.page == page_num
        {
            let (down, pointer) = ui.input(|i| {
                (
                    i.pointer.primary_down(),
                    i.pointer.interact_pos().or(i.pointer.hover_pos()),
                )
            });
            if down {
                if let (Some(pos), Some(ann)) = (
                    pointer,
                    self.annotations
                        .get_mut(&page_num)
                        .and_then(|v| v.get_mut(d.idx)),
                ) && ann.kind == annotations::AnnotationKind::Image
                    && ann.points.len() >= 2
                {
                    let (px, py) = to_norm(pos);
                    let (a0, a1) = (ann.points[0], ann.points[1]);
                    let (x0, x1) = (a0.0.min(a1.0), a0.0.max(a1.0));
                    let (y0, y1) = (a0.1.min(a1.1), a0.1.max(a1.1));
                    let (w, h) = (x1 - x0, y1 - y0);
                    let points = match d.mode {
                        ImageDragMode::Move { grab } => {
                            let nx = (px - grab.0).clamp(0.0, (1.0 - w).max(0.0));
                            let ny = (py - grab.1).clamp(0.0, (1.0 - h).max(0.0));
                            [(nx, ny), (nx + w, ny + h)]
                        }
                        ImageDragMode::Resize { anchor } => {
                            let aspect = (w * sw) / (h * sh).max(1.0); // Pixel aspect ratio.
                            let sx = if px >= anchor.0 { 1.0 } else { -1.0 };
                            let sy = if py >= anchor.1 { 1.0 } else { -1.0 };
                            let max_w_x = if sx > 0.0 { 1.0 - anchor.0 } else { anchor.0 };
                            let max_h_y = if sy > 0.0 { 1.0 - anchor.1 } else { anchor.1 };
                            // h_n = w_n * sw / aspect / sh
                            let max_w = max_w_x.min(max_h_y * aspect * sh / sw);
                            let min_w = 24.0 / sw;
                            let new_w = (px - anchor.0)
                                .abs()
                                .clamp(min_w.min(max_w), max_w.max(0.001));
                            let new_h = new_w * sw / aspect / sh;
                            let c = (anchor.0 + sx * new_w, anchor.1 + sy * new_h);
                            [
                                (anchor.0.min(c.0), anchor.1.min(c.1)),
                                (anchor.0.max(c.0), anchor.1.max(c.1)),
                            ]
                        }
                    };
                    if ann.points != points {
                        ann.points = points.to_vec();
                        self.mark_study_changed();
                    }
                }
                ui.ctx().request_repaint();
            } else {
                self.image_drag = None;
            }
        }

        // Clear selection when clicking outside all images.
        let visible_rect = slide_rect.intersect(ui.clip_rect());
        let clicked_elsewhere = ui.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| visible_rect.contains(p))
        });
        if cursor_tool
            && clicked_elsewhere
            && cursor_icon.is_none()
            && self.image_drag.is_none()
            && matches!(self.selected_image, Some((p, _)) if p == page_num)
        {
            self.selected_image = None;
            self.image_crop = None;
        }

        // Delete the selected image with Delete, Backspace, or the close icon.
        if let Some((sp, si)) = self.selected_image {
            let typing = ui.ctx().memory(|m| m.focused().is_some());
            let key_del = !typing
                && ui.input(|i| {
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)
                });
            if cursor_tool
                && sp == page_num
                && (key_del || delete_clicked)
                && self.image_drag.is_none()
            {
                self.push_undo_snapshot(page_num);
                if let Some(list) = self.annotations.get_mut(&page_num)
                    && si < list.len()
                    && list[si].kind == annotations::AnnotationKind::Image
                {
                    list.remove(si);
                }
                self.selected_image = None;
                self.image_crop = None;
                self.save_study_edit();
            }
        }
        cursor_icon.is_some()
    }
}

/// Height on screen of a text box holding a single line: the line, and the padding above and
/// below it. Computed like the box itself is, from the same font, scale and padding.
fn textbox_line_height(ui: &egui::Ui, font_size: f32, font_scale: f32) -> f32 {
    let screen_fs = textbox_screen_font_size(font_size, font_scale);
    let pad = (screen_fs * 0.35).round().clamp(2.0, 64.0);
    let line = ui.fonts_mut(|f| {
        f.layout_no_wrap(
            "M".to_owned(),
            egui::FontId::monospace(screen_fs),
            egui::Color32::WHITE,
        )
        .size()
        .y
    });
    line + 2.0 * pad
}

/// On-screen font size of a text box: `font_size` scaled with the page. The limits only guard
/// against absurd values, so that the text keeps its size relative to the page when it is small.
fn textbox_screen_font_size(font_size: f32, font_scale: f32) -> f32 {
    (font_size * font_scale).clamp(2.0, 600.0)
}

/// What is left of a page annotation under the eraser, or `None` if it is not touched.
fn erase_on_page(
    ann: &annotations::PageAnnotation,
    slide_rect: egui::Rect,
    scale: f32,
    probe: &annotations::ink::EraserProbe,
    whole: bool,
) -> Option<Vec<annotations::PageAnnotation>> {
    // The eraser leaves tapes alone, so that one can work under them; they have a delete button.
    if ann.kind == annotations::AnnotationKind::Tape {
        return None;
    }
    if whole || ann.kind != annotations::AnnotationKind::Freehand {
        return eraser_touches_annotation(ann, slide_rect, scale, probe).then(Vec::new);
    }
    let points: Vec<egui::Pos2> = ann
        .points
        .iter()
        .map(|&(x, y)| {
            slide_rect.min + egui::vec2(x * slide_rect.width(), y * slide_rect.height())
        })
        .collect();
    let width = ann.stroke_width.clamp(MIN_DOC_WIDTH, MAX_DOC_WIDTH) * scale;
    annotations::ink::erase_freehand(ann, &points, width * ann.max_width_factor(), probe)
}

/// Whether the eraser touches `ann`, an annotation of a PDF page (normalized coordinates).
fn eraser_touches_annotation(
    ann: &annotations::PageAnnotation,
    slide_rect: egui::Rect,
    scale: f32,
    probe: &annotations::ink::EraserProbe,
) -> bool {
    let to_screen = |(nx, ny): (f32, f32)| -> egui::Pos2 {
        egui::pos2(
            slide_rect.left() + nx * slide_rect.width(),
            slide_rect.top() + ny * slide_rect.height(),
        )
    };
    let points: Vec<egui::Pos2> = ann.points.iter().copied().map(to_screen).collect();
    // A text box is stored as its two corners, or just the first one with a default size.
    let text_rect = (ann.kind == annotations::AnnotationKind::TextBox)
        .then(|| {
            let &(bx, by) = ann.points.first()?;
            let end = ann.points.get(1).copied().unwrap_or((bx + 0.16, by + 0.04));
            Some(egui::Rect::from_two_pos(to_screen((bx, by)), to_screen(end)))
        })
        .flatten();
    annotations::ink::eraser_touches(
        ann.kind,
        &points,
        (ann.stroke_width.clamp(MIN_DOC_WIDTH, MAX_DOC_WIDTH)
            * scale
            * ann.max_width_factor())
        .max(0.75),
        text_rect,
        probe,
    )
}

#[cfg(test)]
mod tests {
    use crate::annotations::sizing::SizingMode;
    use super::*;
    use crate::test_support::isolated_dir;

    #[test]
    fn dragging_image_crop_edges_trims_the_pixels_and_can_be_undone() {
        let root = isolated_dir!(dragging_image_crop_edges_trims_the_pixels_and_can_be_undone);
        let pdf = root.join("crop.pdf");
        notes::create_blank_study_notebook(&pdf).unwrap();
        let ctx = egui::Context::default();
        let mut app = Lapis::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            Some(pdf.clone()),
        );
        app.annotation_tool = AnnotationTool::Cursor;
        let pixels =
            image::RgbaImage::from_fn(8, 6, |x, y| image::Rgba([x as u8, y as u8, 0, 255]));
        app.add_screenshot_annotation(
            1,
            (0.5, 0.5),
            screenshots::Shot {
                width: 8,
                height: 6,
                rgba: pixels.clone().into_raw(),
            },
        );
        let original = &mut app.annotations.get_mut(&1).unwrap()[0];
        original.points = vec![(0.25, 0.25), (0.75, 0.75)];
        let original = original.clone();
        let dir = audio::AudioDocIndex::media_dir_for_pdf(&pdf).join("screenshots");
        let page_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let draw = |app: &mut Lapis, pos, pressed| {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(page_rect),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let canvas = ui.interact(
                        page_rect,
                        ui.make_persistent_id("page"),
                        egui::Sense::click_and_drag(),
                    );
                    app.handle_slide_annotations(ui, 1, page_rect, &canvas);
                },
            );
            output.textures_delta.clear();
            output.platform_output.cursor_icon
        };

        let button = egui::pos2(560.0, 166.0);
        draw(&mut app, button, None);
        draw(&mut app, button, Some(true));
        draw(&mut app, button, Some(false));
        assert!(app.image_crop.is_some());

        let left = egui::pos2(200.0, 300.0);
        draw(&mut app, left, None);
        assert_eq!(
            draw(&mut app, left, None),
            egui::CursorIcon::ResizeHorizontal
        );
        draw(&mut app, left, Some(true));
        draw(&mut app, egui::pos2(300.0, 300.0), None);
        assert_eq!(
            app.annotations[&1][0].text, original.text,
            "dragging only previews the cut"
        );
        draw(&mut app, egui::pos2(300.0, 300.0), Some(false));
        let after_left = app.annotations[&1][0].clone();
        assert_eq!(after_left.points, [(0.375, 0.25), (0.75, 0.75)]);
        assert_ne!(after_left.text, original.text);
        assert_eq!(
            image::open(dir.join(&after_left.text))
                .unwrap()
                .into_rgba8(),
            image::imageops::crop_imm(&pixels, 2, 0, 6, 6).to_image()
        );

        let bottom = egui::pos2(450.0, 450.0);
        assert_eq!(
            draw(&mut app, bottom, None),
            egui::CursorIcon::ResizeVertical
        );
        draw(&mut app, bottom, Some(true));
        draw(&mut app, egui::pos2(450.0, 350.0), None);
        draw(&mut app, egui::pos2(450.0, 350.0), Some(false));
        let after_bottom = app.annotations[&1][0].clone();
        assert_eq!(
            image::open(dir.join(&after_bottom.text))
                .unwrap()
                .into_rgba8(),
            image::imageops::crop_imm(&pixels, 2, 0, 6, 4).to_image()
        );
        assert_eq!(
            notes::load_doc_data(&pdf).annotations[&1][0].text,
            after_bottom.text
        );
        app.undo_annotation(1);
        assert_eq!(app.annotations[&1][0].text, after_left.text);
        app.undo_annotation(1);
        assert_eq!(app.annotations[&1][0].text, original.text);
        assert_eq!(app.annotations[&1][0].points, original.points);
        app.redo_annotation(1);
        assert_eq!(app.annotations[&1][0].text, after_left.text);
    }

    #[test]
    fn image_controls_keep_their_cursors_over_pdf_text() {
        let root = isolated_dir!(image_controls_keep_their_cursors_over_pdf_text);
        let pdf = root.join("image.pdf");
        notes::create_blank_study_notebook(&pdf).unwrap();
        let ctx = egui::Context::default();
        let mut app = Lapis::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            Some(pdf),
        );
        app.annotation_tool = AnnotationTool::Cursor;
        app.add_screenshot_annotation(
            1,
            (0.5, 0.5),
            screenshots::Shot {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            },
        );
        app.annotations.get_mut(&1).unwrap()[0].points = vec![(0.25, 0.25), (0.75, 0.75)];
        // A PDF text selection requests the text cursor from the canvas whenever it has priority.
        app.selecting = true;
        let page_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let draw = |app: &mut Lapis, pos| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(page_rect),
                    events: vec![egui::Event::PointerMoved(pos)],
                    ..Default::default()
                },
                |ui| {
                    let canvas = ui.interact(
                        page_rect,
                        ui.make_persistent_id("page"),
                        egui::Sense::click_and_drag(),
                    );
                    app.handle_slide_annotations(ui, 1, page_rect, &canvas);
                },
            );
            out.textures_delta.clear();
            out.platform_output.cursor_icon
        };
        draw(&mut app, egui::pos2(400.0, 300.0));
        assert_eq!(
            draw(&mut app, egui::pos2(400.0, 300.0)),
            egui::CursorIcon::Grab
        );
        assert_eq!(
            draw(&mut app, egui::pos2(200.0, 150.0)),
            egui::CursorIcon::ResizeNwSe
        );
        assert_eq!(
            draw(&mut app, egui::pos2(584.0, 166.0)),
            egui::CursorIcon::PointingHand
        );
        assert_eq!(
            draw(&mut app, egui::pos2(100.0, 100.0)),
            egui::CursorIcon::Text
        );
        app.annotation_tool = AnnotationTool::Draw;
        draw(&mut app, egui::pos2(400.0, 300.0));
        assert_eq!(
            draw(&mut app, egui::pos2(400.0, 300.0)),
            egui::CursorIcon::Crosshair
        );
    }

    #[test]
    fn editing_an_existing_textbox_creates_one_pdf_undo_step() {
        let root = isolated_dir!(editing_an_existing_textbox_creates_one_pdf_undo_step);
        let pdf = root.join("textboxes.pdf");
        notes::create_blank_study_notebook(&pdf).unwrap();
        let ctx = egui::Context::default();
        let mut app = Lapis::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            Some(pdf),
        );
        app.annotation_tool = AnnotationTool::Cursor;
        app.annotations.insert(
            1,
            vec![notes::tests::sample_textbox(
                "Original",
                vec![(0.1, 0.1), (0.5, 0.3)],
            )],
        );
        let page_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let draw = |app: &mut Lapis, events, enter_edit| {
            let raw = egui::RawInput {
                screen_rect: Some(page_rect),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(raw, |ui| {
                if enter_edit {
                    let key = ui.make_persistent_id(("tb_sel_state", app.textbox_epoch));
                    ui.data_mut(|d| d.insert_temp(key, (1_u32, 0_usize, true)));
                }
                app.render_page_textboxes(ui, 1, page_rect);
            });
            output.textures_delta.clear();
        };

        draw(&mut app, vec![], true);
        draw(&mut app, vec![egui::Event::Text(" first".into())], false);
        draw(&mut app, vec![egui::Event::Text(" second".into())], false);
        assert_eq!(app.undo_stack[&1].len(), 1);
        let edited = app.annotations[&1][0].text.clone();
        assert_ne!(edited, "Original");

        app.undo_annotation(1);
        assert_eq!(app.annotations[&1][0].text, "Original");
        app.redo_annotation(1);
        assert_eq!(app.annotations[&1][0].text, edited);
    }

    /// Drives the annotation layer of a 800x600 page, one egui frame per call.
    fn line(y: f32) -> PageAnnotation {
        PageAnnotation {
            kind: annotations::AnnotationKind::Line,
            color: [0, 0, 0],
            points: vec![(0.1, y), (0.3, y)],
            widths: Vec::new(),
            text: String::new(),
            font_size: 16.0,
            bold: false,
            italic: false,
            stroke_width: 2.5,
            native_source: None,
        }
    }

    #[test]
    fn drawings_on_the_page_are_selected_moved_cut_and_pasted() {
        let root = isolated_dir!(drawings_on_the_page_are_selected_moved_cut_and_pasted);
        let mut h = PageHarness::new(&root, AnnotationTool::Select);
        // On screen: (80..240, 120) and (80..240, 300).
        h.app.annotations.insert(1, vec![line(0.2), line(0.5)]);
        let at = egui::pos2;
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let drag = |h: &mut PageHarness, from: egui::Pos2, to: egui::Pos2| {
            h.frame(vec![egui::Event::PointerMoved(from)]);
            h.frame(vec![button(from, true)]);
            h.frame(vec![egui::Event::PointerMoved(from.lerp(to, 0.5))]);
            h.frame(vec![egui::Event::PointerMoved(to)]);
            h.frame(vec![button(to, false)]);
            h.frame(vec![]);
        };

        // Dragging a line picks it up and moves it; the other one stays.
        drag(&mut h, at(160.0, 120.0), at(240.0, 180.0));
        let moved = h.app.annotations[&1][0].points[0];
        assert!((moved.0 - 0.2).abs() < 1e-3 && (moved.1 - 0.3).abs() < 1e-3, "{moved:?}");
        assert_eq!(h.app.annotations[&1][1], line(0.5));
        h.app.undo_annotation(1);
        assert_eq!(h.app.annotations[&1][0], line(0.2));

        // A box around both selects them; Ctrl+X takes them out and Ctrl+V brings them back.
        drag(&mut h, at(40.0, 60.0), at(400.0, 400.0));
        assert_eq!(h.app.selection.selected(&h.app.annotations[&1]).len(), 2);
        let ctx = h.ctx.clone();
        ctx.begin_pass(egui::RawInput {
            events: vec![egui::Event::Cut],
            ..Default::default()
        });
        h.app.handle_selection_keys(&ctx);
        let _ = ctx.end_pass();
        assert!(h.app.annotations.get(&1).is_none_or(Vec::is_empty));

        h.app.pointer_on_page = None;
        h.app.current_page = 1;
        let marker = annotations::selection::CLIPBOARD_MARKER;
        assert!(h.app.try_paste_annotations(&ctx, Some(marker)));
        assert_eq!(h.app.annotations[&1].len(), 2);
        // Something else copied since: that is not ours to paste.
        assert!(!h.app.try_paste_annotations(&ctx, Some("other text")));

        // A second paste does not hide behind the first.
        assert!(h.app.try_paste_annotations(&ctx, Some(marker)));
        let list = &h.app.annotations[&1];
        assert_eq!(list.len(), 4);
        assert_ne!(list[0], list[2]);
    }

    #[test]
    fn a_drawing_keeps_its_size_when_copied_from_the_page_to_the_sketch() {
        let root = isolated_dir!(a_drawing_keeps_its_size_when_copied_from_the_page_to_the_sketch);
        let mut h = PageHarness::new(&root, AnnotationTool::Select);
        h.app.annotations.insert(1, vec![line(0.2)]);
        h.app.selection.page = 1;
        let map = annotations::selection::Mapping {
            origin: egui::Pos2::ZERO,
            scale: egui::vec2(800.0, 600.0),
            px_per_pt: 1.0,
            max: egui::vec2(1.0, 1.0),
        };
        let mut list = Vec::new();
        h.app.selection.paste(1, &mut list, vec![line(0.2)], None, map);
        h.app.run_selection_command(false, annotations::selection::Command::Copy, None);
        h.app.run_selection_command(true, annotations::selection::Command::Paste, None);
        let points = &h.app.sketches[&h.app.note_page].strokes[0].points;
        // 0.2 of an 800 point wide page.
        assert!((points[1].0 - points[0].0 - 160.0).abs() < 1e-3, "{points:?}");
    }

    #[test]
    fn the_first_press_on_the_page_draws_after_using_the_sketch() {
        let root = isolated_dir!(the_first_press_on_the_page_draws_after_using_the_sketch);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        h.app.show_notes = true;
        h.app.note_mode = NoteMode::Sketch;
        h.app.sketch.seed_undo_for_test(1);
        h.drag(&[(100.0, 100.0), (200.0, 150.0), (300.0, 200.0)]);
        assert_eq!(h.page().len(), 1);
        assert!(!h.app.sketch.is_in_use(), "shortcuts are back on the page");
    }

    #[test]
    fn the_first_press_on_a_page_under_a_menu_draws_nothing() {
        let root = isolated_dir!(the_first_press_on_a_page_under_a_menu_draws_nothing);
        for tool in [AnnotationTool::Draw, AnnotationTool::Shape, AnnotationTool::TextBox] {
            let dir = root.join(format!("{tool:?}"));
            std::fs::create_dir_all(&dir).unwrap();
            let mut h = PageHarness::new(&dir, tool);
            let at = egui::pos2(160.0, 150.0);
            let stroke = |h: &mut PageHarness| {
                let to = at + egui::vec2(120.0, 60.0);
                let button = |pos, pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                h.frame(vec![egui::Event::PointerMoved(at)]);
                h.frame(vec![button(at, true)]);
                h.frame(vec![egui::Event::PointerMoved(to)]);
                h.frame(vec![button(to, false)]);
                h.frame(vec![]);
            };
            h.app.radial_menu_pos = Some(at);
            stroke(&mut h);
            assert!(h.app.radial_menu_pos.is_none(), "{tool:?}");
            assert!(h.app.annotations.get(&1).is_none_or(Vec::is_empty), "{tool:?}");
            stroke(&mut h);
            assert_eq!(h.app.annotations[&1].len(), 1, "{tool:?}");
        }
    }

    #[test]
    fn a_stroke_keeps_the_width_it_had_on_screen_when_it_was_drawn() {
        let root = isolated_dir!(a_stroke_keeps_the_width_it_had_on_screen_when_it_was_drawn);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        // 200 % zoom: 2.5 px on screen is 1.25 points on the page.
        h.show_page_at(1600.0, 1200.0);
        h.tap(800.0, 600.0);
        assert!((h.page()[0].stroke_width - 1.25).abs() < 1e-4);
        h.show_page_at(400.0, 300.0);
        assert!((h.page()[0].stroke_width - 1.25).abs() < 1e-4);
        // The thin width survives the incremental save.
        h.app.app_state.settings.ink.sizing.pen = SizingMode::DocumentRelative;
        h.app.stroke_width = 0.2;
        h.tap(100.0, 100.0);
        notes::commit_doc_data(
            &h.app.pdf_path,
            &h.app.notes,
            &h.app.annotations,
            h.app.blank_pages.clone(),
            &h.app.sketches,
        )
        .unwrap();
        let saved = notes::load_doc_data(&h.app.pdf_path);
        let widths: Vec<f32> = saved.annotations[&1].iter().map(|a| a.stroke_width).collect();
        assert_eq!(widths, [1.25, 0.2]);
    }

    #[test]
    fn the_eraser_cuts_out_only_what_it_passes_over() {
        let root = isolated_dir!(the_eraser_cuts_out_only_what_it_passes_over);
        let mut h = PageHarness::new(&root, AnnotationTool::Eraser);
        // A line from x = 80 to x = 720 on screen, erased in its middle.
        h.add_line(0.5);
        let before = h.page()[0].clone();
        h.tap(400.0, 300.0);
        let pieces = h.page();
        assert_eq!(pieces.len(), 2, "{pieces:?}");
        let gap = (pieces[1].points[0].0 - pieces[0].points.last().unwrap().0) * 800.0;
        // The eraser's diameter and the line's own width.
        assert!((gap - (14.0 + before.stroke_width)).abs() < 0.2, "{gap}");
        assert_eq!(pieces[0].points[0], before.points[0]);
        h.app.undo_annotation(1);
        assert_eq!(h.page(), vec![before]);
    }

    #[test]
    fn dragging_the_text_box_handle_does_not_highlight_it() {
        let root = isolated_dir!(dragging_the_text_box_handle_does_not_highlight_it);
        let mut h = PageHarness::new(&root, AnnotationTool::TextBox);
        h.drag(&[(200.0, 200.0), (300.0, 250.0), (400.0, 300.0)]);
        // The new box is being edited, which shows its toolbar with the move handle.
        h.frame(vec![]);
        h.frame(vec![]);
        let grip = h
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "\u{e0a4}" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("the move handle");
        let before = h.page()[0].points[0];
        h.drag(&[(grip.x, grip.y), (grip.x + 20.0, grip.y), (grip.x + 60.0, grip.y + 30.0)]);
        assert_ne!(h.page()[0].points[0], before, "the handle moves the box");
        let ctx = h.ctx.clone();
        let selected = ctx.with_plugin(|s: &mut egui::text_selection::LabelSelectionState| s.has_selection());
        assert_eq!(selected, Some(false));
    }

    /// Two lines of ten characters, from x = 80 to 480 on screen, at y = 120 and 180.
    fn two_lines() -> crate::viewer::PageText {
        let chars = (0..20)
            .map(|i| {
                let (column, row) = ((i % 10) as f32, (i / 10) as f32);
                let (x, y) = (0.1 + column * 0.05, 0.2 + row * 0.1);
                crate::viewer::PdfCharItem {
                    ch: 'a',
                    rect: [x, y - 0.02, x + 0.05, y + 0.02],
                }
            })
            .collect();
        let line = |start: usize, y: f32| crate::viewer::TextLine {
            start,
            end: start + 10,
            bbox: [0.1, y - 0.02, 0.6, y + 0.02],
        };
        crate::viewer::PageText {
            chars,
            lines: vec![line(0, 0.2), line(10, 0.3)],
        }
    }

    #[test]
    fn highlight_and_underline_follow_the_text_over_several_lines() {
        for tool in [AnnotationTool::Highlight, AnnotationTool::Underline] {
            let root = isolated_dir!(highlight_and_underline_follow_the_text_over_several_lines);
            let mut h = PageHarness::new(&root, tool);
            h.app.viewer.set_text_for_test(1, two_lines());
            // From the middle of the first line to the middle of the second.
            h.drag(&[(280.0, 120.0), (300.0, 150.0), (280.0, 180.0)]);
            let marks = h.page();
            assert_eq!(marks.len(), 2, "{tool:?}: one per line");
            assert!((marks[0].points[0].0 - 0.35).abs() < 1e-4, "{:?}", marks[0].points);
            assert!((marks[1].points.last().unwrap().0 - 0.35).abs() < 1e-4);

            notes::commit_doc_data(
                &h.app.pdf_path,
                &h.app.notes,
                &h.app.annotations,
                h.app.blank_pages.clone(),
                &h.app.sketches,
            )
            .unwrap();
            let pdf = lopdf::Document::load(&h.app.pdf_path).unwrap();
            let subtype = format!("{tool:?}");
            let written = pdf
                .objects
                .values()
                .filter_map(|o| o.as_dict().ok())
                .filter(|d| {
                    d.get(b"Subtype")
                        .and_then(|s| s.as_name())
                        .is_ok_and(|name| name == subtype.as_bytes())
                })
                .filter(|d| d.has(b"QuadPoints"))
                .count();
            assert_eq!(written, 2, "standard {subtype} markup");

            // Reading the file back and saving again must not duplicate the marks.
            for _ in 0..2 {
                let loaded = notes::load_doc_data(&h.app.pdf_path);
                assert_eq!(loaded.annotations[&1], marks);
                notes::commit_doc_data(
                    &h.app.pdf_path,
                    &h.app.notes,
                    &loaded.annotations,
                    h.app.blank_pages.clone(),
                    &h.app.sketches,
                )
                .unwrap();
            }

            h.app.undo_annotation(1);
            assert!(h.page().is_empty(), "one undo removes both lines");
        }
    }

    #[test]
    fn without_text_or_with_the_setting_off_they_draw_freely() {
        let root = isolated_dir!(without_text_or_with_the_setting_off_they_draw_freely);
        let mut h = PageHarness::new(&root, AnnotationTool::Highlight);
        let drag = [(280.0, 120.0), (300.0, 150.0), (400.0, 180.0)];
        // No text layer: the box spans exactly the drag.
        h.drag(&drag);
        assert_eq!(h.page().len(), 1);
        assert!((h.page()[0].points[0].0 - 0.35).abs() < 1e-4);
        h.app.viewer.set_text_for_test(1, two_lines());
        // Far from any text.
        h.drag(&[(100.0, 450.0), (200.0, 500.0), (300.0, 550.0)]);
        assert_eq!(h.page().len(), 2);
        h.app.app_state.settings.highlight_snaps_to_text = false;
        h.drag(&drag);
        assert_eq!(h.page().len(), 3);
        assert!((h.page()[2].points[1].0 - 0.5).abs() < 1e-4);
    }

    #[test]
    fn the_text_box_placeholder_has_the_boxs_font_size_at_any_zoom() {
        let root = isolated_dir!(the_text_box_placeholder_has_the_boxs_font_size_at_any_zoom);
        let mut h = PageHarness::new(&root, AnnotationTool::TextBox);
        h.app.textbox_font_size = 30.0;
        h.drag(&[(100.0, 200.0), (300.0, 280.0), (500.0, 360.0)]);
        h.frame(vec![]);
        let sizes = |h: &PageHarness| -> Vec<f32> {
            h.shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Type here..." => {
                        Some(t.galley.job.sections[0].format.font_id.size)
                    }
                    _ => None,
                })
                .collect()
        };
        let model = h.page()[0].font_size;
        for zoom in [1.0, 2.0] {
            h.show_page_at(800.0 * zoom, 600.0 * zoom);
            h.frame(vec![]);
            let expected = textbox_screen_font_size(model, 600.0 * zoom / 800.0);
            assert_eq!(sizes(&h), [expected], "zoom {zoom}");
        }
    }

    #[test]
    fn a_tool_change_mid_stroke_keeps_the_mark_on_the_page() {
        for (same, tool) in [(true, AnnotationTool::Draw), (false, AnnotationTool::Eraser), (false, AnnotationTool::Shape)] {
            let root = isolated_dir!(a_tool_change_mid_stroke_keeps_the_mark_on_the_page);
            let dir = root.join(format!("{tool:?}"));
            std::fs::create_dir_all(&dir).unwrap();
            let mut h = PageHarness::new(&dir, AnnotationTool::Draw);
            let at = |x| egui::pos2(x, 200.0);
            let button = |x, pressed| egui::Event::PointerButton {
                pos: at(x),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            h.frame(vec![egui::Event::PointerMoved(at(100.0))]);
            h.frame(vec![button(100.0, true)]);
            h.frame(vec![egui::Event::PointerMoved(at(200.0))]);
            h.frame(vec![egui::Event::PointerMoved(at(300.0))]);
            h.app.annotation_tool = tool;
            h.frame(vec![egui::Event::PointerMoved(at(400.0))]);
            h.frame(vec![button(400.0, false)]);
            h.frame(vec![]);
            assert_eq!(h.page().len(), 1, "{tool:?}");
            let end = h.page()[0].points.last().unwrap().0 * 800.0;
            let expected = if same { 400.0 } else { 300.0 };
            assert!((end - expected).abs() < 1.0, "{tool:?}: {end}");
        }
    }

    #[test]
    fn resting_snaps_a_pen_stroke_on_the_page_into_a_line() {
        let root = isolated_dir!(resting_snaps_a_pen_stroke_on_the_page_into_a_line);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let start = egui::pos2(100.0, 200.0);
        h.frame(vec![egui::Event::PointerMoved(start)]);
        h.frame(vec![button(start, true)]);
        for i in 1..=12 {
            let p = start + egui::vec2(25.0, 0.6) * i as f32;
            h.frame(vec![egui::Event::PointerMoved(p)]);
        }
        for _ in 0..80 {
            h.frame(vec![]);
        }
        let end = egui::pos2(420.0, 320.0);
        h.frame(vec![egui::Event::PointerMoved(end)]);
        h.frame(vec![button(end, false)]);
        h.frame(vec![]);
        let marks = h.page();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].kind, annotations::AnnotationKind::Line);
        let tip = marks[0].points[1];
        assert!((tip.0 * 800.0 - 420.0).abs() < 1.0 && (tip.1 * 600.0 - 320.0).abs() < 1.0);
        h.app.undo_annotation(1);
        assert!(h.page().is_empty());
    }

    /// Two tapes, on screen from x = 160 to 400: around y = 120 and y = 300.
    fn taped(h: &mut PageHarness) {
        let tape = |y: f32| {
            let mut a = line(y);
            a.kind = annotations::AnnotationKind::Tape;
            a.points = vec![(0.2, y - 0.04), (0.5, y + 0.04)];
            a.color = [0, 0, 0];
            a
        };
        h.app.annotations.insert(1, vec![tape(0.2), tape(0.5)]);
    }

    fn tape_click(h: &mut PageHarness, x: f32, y: f32) {
        let pos = egui::pos2(x, y);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        h.frame(vec![egui::Event::PointerMoved(pos)]);
        h.frame(vec![button(true)]);
        h.frame(vec![button(false)]);
        h.frame(vec![]);
    }

    #[test]
    fn peek_and_cover_buttons_work_without_drawing() {
        let root = isolated_dir!(peek_and_cover_buttons_work_without_drawing);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        taped(&mut h);
        let first = crate::workspace::tapes::key(1, &h.page()[0]);
        tape_click(&mut h, 280.0, 120.0);
        assert!(h.app.revealed_tapes.contains(&first));
        assert_eq!(h.app.revealed_tapes.len(), 1);
        assert_eq!(h.page().len(), 2, "the pen drew nothing");
        // The cover button sits above the top right corner, at x = 400 and y = 96.
        tape_click(&mut h, 408.0, 88.0);
        assert!(h.app.revealed_tapes.is_empty());
        assert_eq!(h.page().len(), 2);
        // Elsewhere on a tape the pen writes, and the tape stays covered.
        tape_click(&mut h, 190.0, 120.0);
        assert!(h.app.revealed_tapes.is_empty());
        assert_eq!(h.page().len(), 3);
    }

    #[test]
    fn the_eraser_spares_tapes_and_their_delete_button_removes_only_one() {
        let root = isolated_dir!(the_eraser_spares_tapes_and_their_delete_button_removes_only_one);
        let mut h = PageHarness::new(&root, AnnotationTool::Eraser);
        taped(&mut h);
        tape_click(&mut h, 280.0, 120.0);
        h.drag(&[(190.0, 100.0), (250.0, 200.0), (300.0, 320.0)]);
        assert_eq!(h.page().len(), 2, "the eraser leaves tapes");
        // Delete is above the top left corner of the revealed first tape.
        tape_click(&mut h, 152.0, 88.0);
        assert_eq!(h.page().len(), 1);
        assert!(h.app.revealed_tapes.is_empty(), "the other one stays covered");
        h.app.undo_annotation(1);
        assert_eq!(h.page().len(), 2);
    }

    struct PageHarness {
        ctx: egui::Context,
        app: Lapis,
        rect: egui::Rect,
        shapes: Vec<egui::epaint::ClippedShape>,
    }

    impl PageHarness {
        fn new(root: &std::path::Path, tool: AnnotationTool) -> Self {
            let pdf = root.join("ink.pdf");
            notes::create_blank_study_notebook(&pdf).unwrap();
            let ctx = egui::Context::default();
            let mut app = Lapis::new(
                &eframe::CreationContext::_new_kittest(ctx.clone()),
                Some(pdf),
            );
            app.annotation_tool = tool;
            // The page is 800 x 600 points and shown at 800 x 600 px: a scale of exactly 1.
            app.page_pt = (800.0, 600.0);
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
            let mut h = Self {
                ctx,
                app,
                rect,
                shapes: Vec::new(),
            };
            // Widgets are hit-tested against the previous frame: let the layout settle first.
            h.frame(vec![]);
            h.frame(vec![]);
            h
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            let (app, rect) = (&mut self.app, self.rect);
            let mut out = self.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(rect),
                    events,
                    ..Default::default()
                },
                |ui| {
                    app.begin_click_guard(ui.ctx());
                    let canvas = ui.interact(
                        rect,
                        ui.make_persistent_id("page"),
                        egui::Sense::click_and_drag(),
                    );
                    app.handle_slide_annotations(ui, 1, rect, &canvas);
                },
            );
            out.textures_delta.clear();
            self.shapes = out.shapes;
        }

        fn moved(&mut self, x: f32, y: f32) {
            self.frame(vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
        }

        fn button(&mut self, x: f32, y: f32, pressed: bool) {
            self.frame(vec![egui::Event::PointerButton {
                pos: egui::pos2(x, y),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }

        /// A quick press and release, as made by a pen touching the page.
        fn tap(&mut self, x: f32, y: f32) {
            self.moved(x, y);
            self.button(x, y, true);
            self.button(x, y, false);
        }

        fn drag(&mut self, path: &[(f32, f32)]) {
            let (x0, y0) = path[0];
            self.moved(x0, y0);
            self.button(x0, y0, true);
            for &(x, y) in &path[1..] {
                self.moved(x, y);
            }
            let (xn, yn) = *path.last().unwrap();
            self.button(xn, yn, false);
        }

        fn page(&self) -> Vec<annotations::PageAnnotation> {
            self.app.annotations.get(&1).cloned().unwrap_or_default()
        }

        fn add_line(&mut self, y: f32) {
            let list = self.app.annotations.entry(1).or_default();
            list.push(annotations::PageAnnotation {
                kind: annotations::AnnotationKind::Freehand,
                color: [17, 24, 39],
                points: (0..=10).map(|i| (0.2 + 0.06 * i as f32, y)).collect(),
                text: String::new(),
                font_size: 18.0,
                bold: false,
                italic: false,
                stroke_width: 2.5,
                widths: Vec::new(),
                native_source: None,
            });
        }

        fn has_disc(&self) -> bool {
            self.shapes
                .iter()
                .any(|s| matches!(s.shape, egui::epaint::Shape::Circle(ref c) if (c.radius - 1.25).abs() < 0.01))
        }
    }

    impl PageHarness {
        /// The page is shown at `width` x `height` pixels; its native size is 800 x 600 points.
        fn show_page_at(&mut self, width: f32, height: f32) {
            self.app.page_pt = (800.0, 600.0);
            self.rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            self.frame(vec![]);
        }

        /// Width of the first drawn multi-point line.
        fn line_width(&self) -> f32 {
            self.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::epaint::Shape::Path(p) if p.points.len() >= 10 => Some(p.stroke.width),
                    _ => None,
                })
                .expect("a stroke is drawn")
        }
    }

    /// A pen on a tablet, as egui-winit reports it: a touch with a force and a pointer move for
    /// every reading, and the button press and release.
    fn pen_events(
        phase: egui::TouchPhase,
        readings: &[(f32, f32, f32)],
        button: Option<bool>,
    ) -> Vec<egui::Event> {
        let mut events = Vec::new();
        for &(x, y, force) in readings {
            let pos = egui::pos2(x, y);
            events.push(egui::Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(1),
                phase,
                pos,
                force: Some(force),
            });
            events.push(egui::Event::PointerMoved(pos));
        }
        if let (Some(pressed), Some(&(x, y, _))) = (button, readings.last()) {
            events.push(egui::Event::PointerButton {
                pos: egui::pos2(x, y),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        events
    }

    impl PageHarness {
        /// A stroke with the pen along a horizontal line, `per_frame` readings per frame, with a
        /// pressure rising from `from` to `to`.
        fn pen_stroke(&mut self, y: f32, from: f32, to: f32, per_frame: usize) {
            const FRAMES: usize = 20;
            let n = FRAMES * per_frame;
            let reading = |i: usize| {
                let t = i as f32 / (n - 1) as f32;
                (100.0 + 600.0 * t, y + 6.0 * (t * 9.0).sin(), from + (to - from) * t)
            };
            self.frame(pen_events(egui::TouchPhase::Start, &[reading(0)], Some(true)));
            for f in 0..FRAMES {
                let chunk: Vec<_> = (f * per_frame..(f + 1) * per_frame).map(reading).collect();
                self.frame(pen_events(egui::TouchPhase::Move, &chunk, None));
            }
            self.frame(pen_events(egui::TouchPhase::End, &[reading(n - 1)], Some(false)));
        }

        fn pen_tap(&mut self, x: f32, y: f32, force: f32) {
            self.frame(pen_events(egui::TouchPhase::Start, &[(x, y, force)], Some(true)));
            self.frame(pen_events(egui::TouchPhase::End, &[(x, y, force)], Some(false)));
        }

        fn has_mesh(&self) -> bool {
            self.shapes
                .iter()
                .any(|s| matches!(s.shape, egui::epaint::Shape::Mesh(_)))
        }
    }

    #[test]
    fn harder_pressure_draws_a_wider_line() {
        use annotations::pen::width_factor;
        let root = isolated_dir!(harder_pressure_draws_a_wider_line);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        h.app.app_state.settings.ink.pressure_sensitivity = 1.0;
        h.pen_stroke(300.0, 0.15, 0.9, 3);
        let page = h.page();
        assert_eq!(page.len(), 1);
        let stroke = &page[0];
        assert!(stroke.has_varying_width());
        assert_eq!(stroke.widths.len(), stroke.points.len());
        // The widths run from the light to the hard end, following the pressure.
        let (first, last) = (stroke.widths[0], *stroke.widths.last().unwrap());
        assert!((first - width_factor(0.15, 1.0)).abs() < 0.02, "{first}");
        assert!((last - width_factor(0.9, 1.0)).abs() < 0.02, "{last}");
        assert!(stroke.widths.windows(2).all(|w| w[1] >= w[0] - 1e-3), "a steady ramp");
        // And it is painted as a ribbon, not as a line of constant width.
        h.frame(vec![]);
        assert!(h.has_mesh(), "a variable-width stroke is a mesh");
    }

    #[test]
    fn every_reading_of_the_pen_is_used() {
        let root = isolated_dir!(every_reading_of_the_pen_is_used);
        let mut one = PageHarness::new(&root, AnnotationTool::Draw);
        one.app.app_state.settings.ink.smoothing = 0.0;
        one.pen_stroke(300.0, 0.3, 0.6, 1);
        let mut many = PageHarness::new(&root, AnnotationTool::Draw);
        many.app.app_state.settings.ink.smoothing = 0.0;
        many.pen_stroke(300.0, 0.3, 0.6, 4);
        // Four readings per frame follow the hand with four times the points of one per frame.
        let (a, b) = (one.page()[0].points.len(), many.page()[0].points.len());
        assert!(b > 3 * a, "{a} points with one reading per frame, {b} with four");
    }

    #[test]
    fn pressure_off_draws_a_uniform_line_like_before() {
        let root = isolated_dir!(pressure_off_draws_a_uniform_line_like_before);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        h.app.app_state.settings.ink.pressure = false;
        h.pen_stroke(300.0, 0.15, 0.9, 3);
        let stroke = &h.page()[0];
        assert!(stroke.widths.is_empty() && !stroke.has_varying_width());
        h.frame(vec![]);
        assert!(!h.has_mesh(), "painted as a plain line");
        assert!((h.line_width() - 2.5).abs() < 1e-3, "{}", h.line_width());
    }

    #[test]
    fn a_mouse_never_varies_the_width() {
        let root = isolated_dir!(a_mouse_never_varies_the_width);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        let raw: Vec<(f32, f32)> = (0..30).map(|i| (100.0 + i as f32 * 8.0, 300.0)).collect();
        h.drag(&raw);
        let stroke = &h.page()[0];
        assert!(stroke.widths.is_empty(), "a mouse has no pressure");
    }

    #[test]
    fn a_pen_tap_makes_a_dot_as_wide_as_it_was_pressed() {
        let root = isolated_dir!(a_pen_tap_makes_a_dot_as_wide_as_it_was_pressed);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        h.app.app_state.settings.ink.pressure_sensitivity = 1.0;
        h.pen_tap(200.0, 200.0, 0.1);
        h.pen_tap(400.0, 200.0, 0.9);
        let page = h.page();
        assert_eq!(page.len(), 2);
        assert!(page[0].widths[0] < 0.7 && page[1].widths[0] > 1.5, "{:?} {:?}", page[0].widths, page[1].widths);
        // Drawn as discs of different sizes.
        h.frame(vec![]);
        let radii: Vec<f32> = h
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::epaint::Shape::Circle(c) if c.fill != egui::Color32::TRANSPARENT => Some(c.radius),
                _ => None,
            })
            .collect();
        assert!(radii.len() >= 2 && radii.iter().cloned().fold(0.0, f32::max) > 2.0 * radii.iter().cloned().fold(f32::MAX, f32::min), "{radii:?}");
    }

    #[test]
    fn a_pressure_stroke_scales_with_the_page_too() {
        let root = isolated_dir!(a_pressure_stroke_scales_with_the_page_too);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        h.pen_stroke(300.0, 0.2, 0.9, 2);
        let extent = |h: &PageHarness| -> f32 {
            h.shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Mesh(m) => Some(m.vertices.iter().map(|v| v.pos.y).fold(f32::MIN, f32::max)
                        - m.vertices.iter().map(|v| v.pos.y).fold(f32::MAX, f32::min)),
                    _ => None,
                })
                .fold(0.0, f32::max)
        };
        h.app.annotation_tool = AnnotationTool::Cursor;
        h.show_page_at(800.0, 600.0);
        let full = extent(&h);
        h.show_page_at(1600.0, 1200.0);
        let double = extent(&h);
        // The stroke wobbles by about 6 px (800 px page) and its width is added to it: doubling
        // the page doubles both.
        assert!((double / full - 2.0).abs() < 0.1, "{full} -> {double}");
    }

    #[test]
    fn ink_keeps_its_size_relative_to_the_page_when_it_is_resized() {
        let root = isolated_dir!(ink_keeps_its_size_relative_to_the_page_when_it_is_resized);
        let mut h = PageHarness::new(&root, AnnotationTool::Cursor);
        h.add_line(0.5); // 2.5 points wide
        // The page at its native size, half of it and twice it.
        h.show_page_at(800.0, 600.0);
        assert!((h.line_width() - 2.5).abs() < 1e-3);
        h.show_page_at(400.0, 300.0);
        assert!((h.line_width() - 1.25).abs() < 1e-3, "{}", h.line_width());
        h.show_page_at(1600.0, 1200.0);
        assert!((h.line_width() - 5.0).abs() < 1e-3, "{}", h.line_width());
        // Whatever the size, the stroke is the same fraction of the page.
        let relative = |w: f32, page_w: f32| w / page_w;
        h.show_page_at(500.0, 375.0);
        let a = relative(h.line_width(), 500.0);
        h.show_page_at(1000.0, 750.0);
        let b = relative(h.line_width(), 1000.0);
        assert!((a - b).abs() < 1e-5, "{a} vs {b}");
    }

    #[test]
    fn a_dot_scales_with_the_page_too() {
        let root = isolated_dir!(a_dot_scales_with_the_page_too);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        h.app.app_state.settings.ink.sizing.pen = SizingMode::DocumentRelative;
        h.show_page_at(1600.0, 1200.0);
        h.tap(800.0, 600.0);
        h.frame(vec![]);
        // 2.5 points at a scale of 2: a disc of radius 2.5.
        assert!(
            h.shapes.iter().any(|s| matches!(s.shape,
                egui::epaint::Shape::Circle(ref c) if (c.radius - 2.5).abs() < 0.01)),
            "the dot is a disc scaled with the page"
        );
    }

    #[test]
    fn the_eraser_reach_and_circle_scale_with_the_page() {
        let root = isolated_dir!(the_eraser_reach_and_circle_scale_with_the_page);
        let mut h = PageHarness::new(&root, AnnotationTool::Eraser);
        h.app.app_state.settings.ink.sizing.eraser = SizingMode::DocumentRelative;
        h.app.app_state.settings.ink.erase_whole_strokes = true;
        h.add_line(0.5);
        // Native size: the line is at y = 300, the reach is 7 + 1.25 px.
        h.show_page_at(800.0, 600.0);
        h.tap(400.0, 306.0);
        assert!(h.page().is_empty(), "6 px away is within the reach at 100 %");
        h.app.undo_annotation(1);
        // Half size: the line is at y = 150 and the reach is 3.5 + 0.6 px, so 6 px misses it.
        h.show_page_at(400.0, 300.0);
        h.tap(200.0, 156.0);
        assert_eq!(h.page().len(), 1, "6 px away is out of reach on the half-size page");
        h.tap(200.0, 153.0);
        assert!(h.page().is_empty(), "3 px away is within it");
        // The circle shows the real reach, at any size.
        h.show_page_at(1600.0, 1200.0);
        h.moved(300.0, 300.0);
        h.moved(301.0, 300.0);
        assert!(
            h.shapes.iter().any(|s| matches!(s.shape,
                egui::epaint::Shape::Circle(ref c) if (c.radius - 14.0).abs() < 0.01)),
            "7 px at a scale of 2"
        );
    }

    #[test]
    fn text_boxes_keep_their_relative_size_on_small_pages() {
        // 18 on a 800 px page is 18 px; on a page 5 times smaller it is 3.6 px, not the 6 px
        // floor that used to make the text grow relative to the page.
        assert!((textbox_screen_font_size(18.0, 1.0) - 18.0).abs() < 1e-4);
        assert!((textbox_screen_font_size(18.0, 160.0 / 800.0) - 3.6).abs() < 1e-4);
        assert!((textbox_screen_font_size(18.0, 2.0) - 36.0).abs() < 1e-4);
    }

    #[test]
    fn a_clicked_text_box_is_centered_on_the_click_and_a_dragged_one_keeps_its_corner() {
        let root = isolated_dir!(a_clicked_text_box_is_centered_on_the_click_and_a_dragged_one_keeps_its_corner);
        // The page is 800 x 600: the text scale is 600 / 800.
        let line_height = |h: &PageHarness| -> f32 {
            let (size, mut out) = (h.app.textbox_model_size(), 0.0);
            h.ctx
                .run_ui(egui::RawInput::default(), |ui| out = textbox_line_height(ui, size, 0.75))
                .drop_without_applying_deltas();
            out
        };

        let mut h = PageHarness::new(&root, AnnotationTool::TextBox);
        h.tap(400.0, 300.0);
        let boxes: Vec<_> = h.page().into_iter().filter(|a| a.kind == annotations::AnnotationKind::TextBox).collect();
        assert_eq!(boxes.len(), 1, "a click creates a text box");
        let (x, top) = (boxes[0].points[0].0 * 800.0, boxes[0].points[0].1 * 600.0);
        let height = line_height(&h);
        assert!((x - 400.0).abs() < 0.5, "the left edge is at the click: {x}");
        assert!(height > 10.0, "{height}");
        assert!(
            (top + height / 2.0 - 300.0).abs() < 0.5,
            "the middle of the left edge is at the click: top {top}, height {height}"
        );

        // A bigger font moves the top further up, to keep the middle on the click.
        let mut big = PageHarness::new(&root, AnnotationTool::TextBox);
        big.app.textbox_font_size = 48.0;
        big.tap(400.0, 300.0);
        let big_top = big.page()[0].points[0].1 * 600.0;
        assert!(big_top < top - 5.0, "{big_top} vs {top}");
        assert!((big_top + line_height(&big) / 2.0 - 300.0).abs() < 0.5);

        // A dragged rectangle keeps its top-left corner where the drag began.
        let mut dragged = PageHarness::new(&root, AnnotationTool::TextBox);
        dragged.drag(&[(100.0, 100.0), (200.0, 150.0), (300.0, 200.0)]);
        let tb = dragged.page().into_iter().find(|a| a.kind == annotations::AnnotationKind::TextBox).expect("a box");
        assert!((tb.points[0].0 * 800.0 - 100.0).abs() < 0.5 && (tb.points[0].1 * 600.0 - 100.0).abs() < 0.5, "{:?}", tb.points);
    }

    #[test]
    fn tapping_with_the_pen_leaves_a_visible_dot() {
        let root = isolated_dir!(tapping_with_the_pen_leaves_a_visible_dot);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        h.tap(400.0, 300.0);
        let page = h.page();
        assert_eq!(page.len(), 1, "a tap is a stroke");
        let dot = &page[0];
        assert_eq!(dot.kind, annotations::AnnotationKind::Freehand);
        assert_eq!(dot.points.len(), 2);
        assert!(
            (dot.points[0].0 - 0.5).abs() < 1e-3 && (dot.points[0].1 - 0.5).abs() < 1e-3,
            "{:?}",
            dot.points
        );
        // It is drawn as a disc as wide as the pen, not as an invisible zero-length line.
        h.frame(vec![]);
        assert!(h.has_disc(), "the dot is painted");
        // And it is one undo step.
        h.app.undo_annotation(1);
        assert!(h.page().is_empty());
    }

    #[test]
    fn a_stroke_shorter_than_a_click_is_kept() {
        let root = isolated_dir!(a_stroke_shorter_than_a_click_is_kept);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        // 3 px of movement is below egui's click distance: it never becomes a drag.
        h.moved(200.0, 200.0);
        h.button(200.0, 200.0, true);
        h.moved(203.0, 201.0);
        h.button(203.0, 201.0, false);
        assert_eq!(h.page().len(), 1);
        // It is a short stroke with its direction, not just a dot.
        let pts = &h.page()[0].points;
        let (first, last) = (pts[0], *pts.last().unwrap());
        assert!(
            ((last.0 - first.0) * 800.0 - 3.0).abs() < 0.1
                && ((last.1 - first.1) * 600.0 - 1.0).abs() < 0.1,
            "{pts:?}"
        );
    }

    #[test]
    fn a_normal_stroke_follows_the_pen_closely() {
        let root = isolated_dir!(a_normal_stroke_follows_the_pen_closely);
        let mut h = PageHarness::new(&root, AnnotationTool::Draw);
        // Handwriting-like path: 4 px steps with a small wobble.
        let raw: Vec<(f32, f32)> = (0..40)
            .map(|i| (100.0 + i as f32 * 4.0, 300.0 + if i % 2 == 0 { 0.0 } else { 3.0 }))
            .collect();
        h.drag(&raw);
        let page = h.page();
        assert_eq!(page.len(), 1);
        let pts: Vec<egui::Pos2> = page[0]
            .points
            .iter()
            .map(|&(x, y)| egui::pos2(x * 800.0, y * 600.0))
            .collect();
        let first = raw[0];
        let last = *raw.last().unwrap();
        assert!((pts[0].x - first.0).abs() < 0.01 && (pts[0].y - first.1).abs() < 0.01);
        let end = *pts.last().unwrap();
        assert!((end.x - last.0).abs() < 0.01 && (end.y - last.1).abs() < 0.01);
        // No raw point is further than half a pixel from the stored line (the old filter moved
        // zig-zags like this one by about 1 px on a page this size).
        for &(x, y) in &raw {
            let d = pts
                .windows(2)
                .map(|w| annotations::ink::dist_to_segment(egui::pos2(x, y), w[0], w[1]))
                .fold(f32::MAX, f32::min);
            assert!(d < 0.75, "({x}, {y}) is {d} px from the smoothed stroke");
        }
    }

    #[test]
    fn the_eraser_only_takes_the_line_it_touches() {
        let root = isolated_dir!(the_eraser_only_takes_the_line_it_touches);
        let mut h = PageHarness::new(&root, AnnotationTool::Eraser);
        h.app.app_state.settings.ink.erase_whole_strokes = true;
        // Three lines of handwriting, 30 px apart on the 600 px page.
        h.add_line(0.45);
        h.add_line(0.50);
        h.add_line(0.55);
        h.tap(400.0, 300.0);
        let left: Vec<f32> = h.page().iter().map(|a| a.points[0].1).collect();
        assert_eq!(left, [0.45, 0.55], "only the middle line is erased");
        assert!(h.app.can_undo_annotation(1));
        h.app.undo_annotation(1);
        assert_eq!(h.page().len(), 3);
    }

    #[test]
    fn the_eraser_size_is_customizable() {
        let root = isolated_dir!(the_eraser_size_is_customizable);
        let mut h = PageHarness::new(&root, AnnotationTool::Eraser);
        h.app.app_state.settings.ink.erase_whole_strokes = true;
        h.add_line(0.45);
        h.add_line(0.50);
        h.add_line(0.55);
        // A big eraser (radius 40 px) reaches the lines 30 px away too.
        h.app.app_state.settings.ink.eraser_px = 40.0;
        h.tap(400.0, 300.0);
        assert!(h.page().is_empty(), "{:?}", h.page().len());
        h.app.undo_annotation(1);

        // A small one (radius 2 px) must be on the line, 4 px off misses it.
        h.app.app_state.settings.ink.eraser_px = 2.0;
        h.tap(400.0, 304.0);
        assert_eq!(h.page().len(), 3);
        h.tap(400.0, 301.0);
        assert_eq!(h.page().len(), 2);
    }

    #[test]
    fn a_fast_eraser_sweep_does_not_skip_a_line() {
        let root = isolated_dir!(a_fast_eraser_sweep_does_not_skip_a_line);
        let mut h = PageHarness::new(&root, AnnotationTool::Eraser);
        h.app.app_state.settings.ink.erase_whole_strokes = true;
        h.app.app_state.settings.ink.eraser_px = 3.0;
        h.add_line(0.50);
        // One big jump across the line between two frames: x stays, y goes from 250 to 350.
        h.moved(400.0, 250.0);
        h.button(400.0, 250.0, true);
        h.moved(400.0, 252.0);
        h.moved(400.0, 350.0);
        h.button(400.0, 350.0, false);
        assert!(h.page().is_empty(), "the line was crossed");
    }

    #[test]
    fn the_eraser_circle_shows_its_real_reach() {
        let root = isolated_dir!(the_eraser_circle_shows_its_real_reach);
        let mut h = PageHarness::new(&root, AnnotationTool::Eraser);
        h.app.app_state.settings.ink.eraser_px = 12.0;
        h.moved(300.0, 300.0);
        h.moved(301.0, 300.0);
        assert!(
            h.shapes.iter().any(|s| matches!(s.shape,
                egui::epaint::Shape::Circle(ref c) if (c.radius - 12.0).abs() < 0.01 && c.fill == egui::Color32::TRANSPARENT)),
            "an outline circle with the configured radius is drawn"
        );
    }
}
