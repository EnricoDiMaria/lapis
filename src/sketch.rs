//! Per-page scratchpad ("Sketch") shown in the notes panel next to Edit and Preview.
//!
//! It is just a background plus strokes on an unbounded canvas that fills the whole panel (below
//! the toolbar). Coordinates are in sketch units, measured from the top-left corner, where one
//! unit is one pixel at 100 % zoom. The drawing therefore does not depend on the size or the
//! position of the panel: a wide bottom panel simply shows more of the same canvas than a narrow
//! side panel. The scrollable area grows as you draw, so there is always room to continue.

use crate::annotations::sizing::Viewport;
use crate::annotations::{self, AnnotationKind, PageAnnotation};
use crate::notes::{self, BlankPageStyle, SketchPage};
use egui::{
    Color32, CornerRadius, FontId, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, vec2,
};
use std::collections::HashMap;

/// Mouse wheel / trackpad scrolling speed of the canvas (the egui default is 1.0).
const WHEEL_SPEED: f32 = 3.0;
const PAN_SPEED: f32 = 3.0;
/// Auto-pan: a stroke ending this close to the right or bottom edge asks for more room...
const PAN_EDGE_PX: f32 = 25.0;
/// ...granted after this pause without a new stroke...
const PAN_DELAY_SECS: f64 = 0.1;
/// ...by gliding until the stroke's end sits at this fraction of the panel.
const PAN_TARGET: f32 = 0.75;
const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 4.0;
const UNDO_LIMIT: usize = 40;
/// Width of a new text box, in sketch units.
const TEXT_BOX_W: f32 = 240.0;
/// Free space kept below and to the right of the drawing, in sketch units.
const GROW: f32 = 400.0;
/// The toolbar puts colors and sizes in a popup below this width.
const COMPACT_TOOLBAR_W: f32 = 150.0;

/// Colors readable on the (always light) paper.
pub(crate) const PALETTE: [[u8; 3]; 5] = [
    [17, 24, 39],
    [220, 38, 38],
    [37, 99, 235],
    [22, 163, 74],
    [192, 132, 252],
];
/// Stroke widths in sketch units.
const STROKE_PRESETS: [f32; 4] = [1.5, 3.0, 5.5, 10.0];
/// Text sizes in sketch units, matching the stroke presets.
const FONT_PRESETS: [f32; 4] = [12.0, 16.0, 22.0, 32.0];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SketchTool {
    /// Moves the canvas instead of drawing.
    Hand,
    /// Selects, moves and copies what is already drawn.
    Select,
    Pen,
    Eraser,
    Line,
    Arrow,
    Rect,
    Circle,
    Text,
}

impl SketchTool {
    const ALL: [(SketchTool, &'static str, &'static str); 9] = [
        (SketchTool::Hand, "", "Move the canvas (hand)"),
        (SketchTool::Select, "", "Select and move"),
        (SketchTool::Pen, "", "Pen"),
        (SketchTool::Eraser, "", "Eraser"),
        (SketchTool::Line, "", "Line"),
        (SketchTool::Arrow, "", "Arrow"),
        (SketchTool::Rect, "", "Rectangle"),
        (SketchTool::Circle, "", "Circle"),
        (SketchTool::Text, "", "Text"),
    ];

    fn shape_kind(self) -> Option<AnnotationKind> {
        match self {
            SketchTool::Line => Some(AnnotationKind::Line),
            SketchTool::Arrow => Some(AnnotationKind::Arrow),
            SketchTool::Rect => Some(AnnotationKind::Rect),
            SketchTool::Circle => Some(AnnotationKind::Circle),
            _ => None,
        }
    }
}

/// A text box being edited in place.
struct TextEditState {
    page: u32,
    index: usize,
    buf: String,
    original: String,
    /// Strokes before the edit started (what Undo restores).
    before: Vec<PageAnnotation>,
    focus_requested: bool,
}

/// A pan waiting for its pause, or gliding.
struct AutoPan {
    page: u32,
    due: f64,
    /// Scroll distance still to cover, in screen pixels.
    remaining: Vec2,
    started: bool,
}

#[derive(Clone, Copy)]
enum ZoomRequest {
    /// Multiply the zoom (toolbar + and -).
    Step(f32),
    /// Back to 100 %.
    Reset,
}

pub struct SketchState {
    pub tool: SketchTool,
    pub color: [u8; 3],
    pub size_idx: usize,
    /// 1.0 = 100 %.
    pub zoom: f32,
    /// Background used when a page has no sketch yet (remembers the last choice).
    pub new_paper: BlankPageStyle,
    /// The pointer is over the canvas (used to route Ctrl + wheel to the canvas zoom).
    pub hovered: bool,
    /// Page whose sketch canvas last received an interaction.
    focused_page: Option<u32>,
    active: Option<PageAnnotation>,
    /// Where the pen went since it touched the canvas, to keep the very start of a stroke.
    pen_trace: annotations::pen::PenTrace,
    undo: HashMap<u32, Vec<Vec<PageAnnotation>>>,
    redo: HashMap<u32, Vec<Vec<PageAnnotation>>>,
    erase_snapshot_taken: bool,
    edit: Option<TextEditState>,
    zoom_request: Option<ZoomRequest>,
    /// Scroll offset to apply on the next frame (keeps the point under the cursor on zoom).
    pending_scroll: Option<Vec2>,
    /// Where the canvas is scrolled to (from the last frame).
    pub scroll_offset: Vec2,
    pub auto_pan: bool,
    pan: Option<AutoPan>,
    pub(crate) selection: annotations::selection::Selector,
    /// Pointer position over the canvas, in sketch units: where Ctrl+V pastes.
    pub(crate) pointer_at: Option<(f32, f32)>,
    pub(crate) can_paste: bool,
    /// Set by the app while a menu is open: a press then only closes it.
    pub(crate) busy: bool,
    /// The press in progress draws nothing.
    swallowing: bool,
    /// Watches the pen stroke for hold-to-snap.
    hold: Option<annotations::snap::Hold>,
    /// The held drawing key drew a stroke that a tool change ended: wait for its release.
    hold_blocked: bool,
    /// Asks the app to close its menus.
    pub(crate) dismiss_popups: bool,
    /// Stored widths of a pen stroke and of a shape made in this frame's view.
    new_widths: Option<(f32, f32)>,
    /// Right and bottom extent, in sketch units, of a stroke committed during this frame.
    stroke_end: Option<(f32, f32)>,
}

impl Default for SketchState {
    fn default() -> Self {
        Self {
            tool: SketchTool::Pen,
            color: PALETTE[0],
            size_idx: 1,
            zoom: 1.0,
            new_paper: BlankPageStyle::Blank,
            hovered: false,
            focused_page: None,
            active: None,
            pen_trace: Default::default(),
            undo: HashMap::new(),
            redo: HashMap::new(),
            erase_snapshot_taken: false,
            edit: None,
            zoom_request: None,
            pending_scroll: None,
            scroll_offset: Vec2::ZERO,
            auto_pan: true,
            pan: None,
            stroke_end: None,
            new_widths: None,
            selection: Default::default(),
            pointer_at: None,
            can_paste: false,
            busy: false,
            swallowing: false,
            hold_blocked: false,
            hold: None,
            dismiss_popups: false,
        }
    }
}

/// What the toolbar asks for; applied after the toolbar is drawn.
enum Action {
    Undo,
    Redo,
    Clear,
    SetPaper(BlankPageStyle),
    Zoom(ZoomRequest),
}

impl SketchState {
    /// Forget undo history and any in-progress input (document or page structure changed).
    pub fn reset(&mut self) {
        self.active = None;
        self.edit = None;
        self.undo.clear();
        self.redo.clear();
        self.erase_snapshot_taken = false;
        self.hovered = false;
        self.clear_focus();
        self.zoom_request = None;
        self.pending_scroll = None;
        self.scroll_offset = Vec2::ZERO;
        self.pan = None;
        self.stroke_end = None;
        self.selection.clear();
    }

    fn can_undo(&self, page: u32) -> bool {
        self.undo.get(&page).is_some_and(|s| !s.is_empty())
    }

    /// The sketch was used after the PDF page, on this or another note page.
    pub(crate) fn is_in_use(&self) -> bool {
        self.focused_page.is_some()
    }

    /// Tool change from the toolbar, a shortcut or a menu. A stroke being drawn is left alone:
    /// if the new tool cannot continue it, the canvas saves it (`finish_on_tool_change`).
    pub(crate) fn set_tool(&mut self, tool: SketchTool) {
        if tool == self.tool {
            return;
        }
        self.tool = tool;
        if tool != SketchTool::Select {
            self.selection.clear();
        }
    }

    /// Zoom about the middle of the panel on the next frame.
    pub(crate) fn zoom_by(&mut self, factor: f32) {
        self.zoom_request = Some(ZoomRequest::Step(factor));
    }

    pub(crate) fn reset_zoom(&mut self) {
        self.zoom_request = Some(ZoomRequest::Reset);
    }

    pub(crate) fn clear_focus(&mut self) {
        self.focused_page = None;
    }

    fn can_redo(&self, page: u32) -> bool {
        self.redo.get(&page).is_some_and(|s| !s.is_empty())
    }

    #[cfg(test)]
    pub(crate) fn seed_undo_for_test(&mut self, page: u32) {
        self.push_undo(page, Vec::new());
        self.focused_page = Some(page);
    }

    pub(crate) fn push_undo(&mut self, page: u32, before: Vec<PageAnnotation>) {
        let stack = self.undo.entry(page).or_default();
        if stack.len() >= UNDO_LIMIT {
            stack.remove(0);
        }
        stack.push(before);
        self.redo.remove(&page);
    }

    fn sheet_mut<'a>(
        &self,
        sketches: &'a mut HashMap<u32, SketchPage>,
        page: u32,
    ) -> &'a mut SketchPage {
        sketches
            .entry(page)
            .or_insert_with(|| SketchPage::new(self.new_paper))
    }

    /// Undo the last change on `page`. Returns true if something changed.
    pub fn undo(&mut self, page: u32, sketches: &mut HashMap<u32, SketchPage>) -> bool {
        self.edit = None;
        self.active = None;
        let Some(prev) = self.undo.get_mut(&page).and_then(|s| s.pop()) else {
            return false;
        };
        let current = sketches
            .get(&page)
            .map(|s| s.strokes.clone())
            .unwrap_or_default();
        self.redo.entry(page).or_default().push(current);
        self.sheet_mut(sketches, page).strokes = prev;
        true
    }

    /// Redo the last undone change on `page`. Returns true if something changed.
    pub fn redo(&mut self, page: u32, sketches: &mut HashMap<u32, SketchPage>) -> bool {
        self.edit = None;
        self.active = None;
        let Some(next) = self.redo.get_mut(&page).and_then(|s| s.pop()) else {
            return false;
        };
        let current = sketches
            .get(&page)
            .map(|s| s.strokes.clone())
            .unwrap_or_default();
        self.undo.entry(page).or_default().push(current);
        self.sheet_mut(sketches, page).strokes = next;
        true
    }

    /// Finish a text edit that is still open (leaving the tab, changing page, ...).
    /// Returns true if the stored sketch changed.
    pub fn commit_pending(&mut self, sketches: &mut HashMap<u32, SketchPage>) -> bool {
        self.active = None;
        let Some(edit) = self.edit.take() else {
            return false;
        };
        let text = edit.buf.trim_end().to_string();
        let Some(sheet) = sketches.get_mut(&edit.page) else {
            return false;
        };
        let valid = sheet
            .strokes
            .get(edit.index)
            .is_some_and(|a| a.kind == AnnotationKind::TextBox);
        if !valid {
            return false;
        }
        if text.trim().is_empty() {
            sheet.strokes.remove(edit.index);
            // A box that never had text leaves no trace; an existing one was deleted.
            if !edit.original.trim().is_empty() {
                self.push_undo(edit.page, edit.before);
            }
            return !edit.original.trim().is_empty();
        }
        if text == edit.original {
            return false;
        }
        sheet.strokes[edit.index].text = text;
        self.push_undo(edit.page, edit.before);
        true
    }

    fn font_size(&self) -> f32 {
        FONT_PRESETS[self.size_idx.min(FONT_PRESETS.len() - 1)]
    }

    fn stroke_width(&self) -> f32 {
        STROKE_PRESETS[self.size_idx.min(STROKE_PRESETS.len() - 1)]
    }
}

/// Draw the sketch tab for `page`. Returns true when the stored data changed (the caller saves).
pub fn show(
    ui: &mut egui::Ui,
    st: &mut SketchState,
    page: u32,
    sketches: &mut HashMap<u32, SketchPage>,
    draw_hold: &crate::shortcuts::ShortcutBinding,
    ink: &mut annotations::ink::InkPrefs,
) -> bool {
    let mut changed = false;

    // The note page changed while a text box was open: finish it on its own page first.
    if st.edit.as_ref().is_some_and(|e| e.page != page) {
        changed |= st.commit_pending(sketches);
    }

    let action = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(4, 2))
        .show(ui, |ui| toolbar(ui, st, page, sketches, ink))
        .inner;

    if let Some(action) = action {
        changed |= st.commit_pending(sketches);
        st.focused_page = Some(page);
        match action {
            Action::Undo => changed |= st.undo(page, sketches),
            Action::Redo => changed |= st.redo(page, sketches),
            Action::Clear => {
                let has = sketches.get(&page).is_some_and(|s| !s.strokes.is_empty());
                if has {
                    let before = sketches[&page].strokes.clone();
                    st.push_undo(page, before);
                    st.sheet_mut(sketches, page).strokes.clear();
                    changed = true;
                }
            }
            Action::SetPaper(p) => {
                st.new_paper = p;
                st.sheet_mut(sketches, page).paper = p;
                changed = true;
            }
            Action::Zoom(req) => st.zoom_request = Some(req),
        }
    }

    // No edge shadows (they are annoying in a narrow panel); a thin scroll bar that stays
    // visible while there is more canvas to see tells where you are, and whether it ends.
    changed |= ui
        .scope(|ui| {
            let scroll = &mut ui.spacing_mut().scroll;
            *scroll = egui::style::ScrollStyle::floating();
            scroll.fade.strength = 0.0;
            scroll.floating_width = 4.0;
            scroll.dormant_background_opacity = 0.0;
            scroll.dormant_handle_opacity = 0.6;
            canvas_area(ui, st, page, sketches, draw_hold, ink)
        })
        .inner;
    changed
}

// ---------------------------------------------------------------------------------------------
// Toolbar
// ---------------------------------------------------------------------------------------------

fn icon_button(
    ui: &mut egui::Ui,
    icon: &str,
    selected: bool,
    enabled: bool,
    tip: &str,
) -> egui::Response {
    let button = crate::theme::selected_button(egui::RichText::new(icon).size(13.0), selected, ui.visuals())
        .min_size(vec2(24.0, 22.0));
    ui.add_enabled(enabled, button).on_hover_text(tip)
}

fn color_swatches(ui: &mut egui::Ui, st: &mut SketchState) {
    for col in PALETTE {
        let selected = st.color == col;
        let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::click());
        ui.painter().circle_filled(
            rect.center(),
            6.5,
            Color32::from_rgb(col[0], col[1], col[2]),
        );
        if selected || resp.hovered() {
            ui.painter().circle_stroke(
                rect.center(),
                8.5,
                Stroke::new(if selected { 2.0 } else { 1.0 }, ui.visuals().text_color()),
            );
        }
        if resp.clicked() {
            st.color = col;
        }
    }
}

fn size_presets(ui: &mut egui::Ui, st: &mut SketchState) {
    for i in 0..STROKE_PRESETS.len() {
        let selected = st.size_idx == i;
        let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
        let r = 1.5 + i as f32 * 1.4;
        ui.painter()
            .circle_filled(rect.center(), r, ui.visuals().text_color());
        if selected || resp.hovered() {
            ui.painter().circle_stroke(
                rect.center(),
                9.0,
                Stroke::new(if selected { 1.8 } else { 1.0 }, ui.visuals().text_color()),
            );
        }
        if resp.clicked() {
            st.size_idx = i;
        }
    }
}

fn toolbar(
    ui: &mut egui::Ui,
    st: &mut SketchState,
    page: u32,
    sketches: &HashMap<u32, SketchPage>,
    ink: &mut annotations::ink::InkPrefs,
) -> Option<Action> {
    let mut action = None;
    let compact = ui.available_width() < COMPACT_TOOLBAR_W;
    let (paper, has_strokes) = sketches
        .get(&page)
        .map(|s| (s.paper, !s.strokes.is_empty()))
        .unwrap_or((st.new_paper, false));

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 3.0);

        for (tool, icon, tip) in SketchTool::ALL {
            if icon_button(ui, icon, st.tool == tool, true, tip).clicked() {
                // An open text box commits by itself when it loses the focus.
                st.set_tool(tool);
                st.focused_page = Some(page);
            }
        }

        if compact {
            // Narrow panel: one button that shows the current color and opens colors + sizes.
            let col = Color32::from_rgb(st.color[0], st.color[1], st.color[2]);
            let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
            ui.painter().circle_filled(rect.center(), 7.0, col);
            ui.painter().circle_stroke(
                rect.center(),
                9.0,
                Stroke::new(1.0, ui.visuals().weak_text_color()),
            );
            let popup_resp = resp.on_hover_text("Color and size");
            egui::containers::Popup::menu(&popup_resp)
                .close_behavior(egui::containers::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    if st.tool == SketchTool::Eraser {
                        ui.horizontal(|ui| {
                            ui.label("Eraser");
                            annotations::ink::eraser_size_ui(ui, ink);
                        });
                    } else {
                        ui.horizontal(|ui| color_swatches(ui, st));
                        ui.horizontal(|ui| size_presets(ui, st));
                    }
                });
        } else if st.tool == SketchTool::Eraser {
            // The eraser has no color or stroke size: its own size is what matters.
            ui.add_space(4.0);
            ui.label("Eraser");
            ui.spacing_mut().slider_width = 70.0;
            annotations::ink::eraser_size_ui(ui, ink);
            ui.add_space(4.0);
        } else {
            ui.add_space(4.0);
            color_swatches(ui, st);
            ui.add_space(4.0);
            size_presets(ui, st);
            ui.add_space(4.0);
        }

        if icon_button(ui, "", false, st.can_undo(page), "Undo Sketch [Ctrl+Z]").clicked() {
            action = Some(Action::Undo);
        }
        if icon_button(ui, "", false, st.can_redo(page), "Redo Sketch [Ctrl+Y]").clicked() {
            action = Some(Action::Redo);
        }

        // Stays open while adjusting (paper, zoom); closes on a click outside.
        let menu_config = egui::containers::menu::MenuConfig::new()
            .close_behavior(egui::containers::PopupCloseBehavior::CloseOnClickOutside);
        egui::containers::menu::MenuButton::new(egui::RichText::new("").size(13.0))
            .config(menu_config)
            .ui(ui, |ui| {
                ui.label(egui::RichText::new("Background").weak());
                for (style, label) in [
                    (BlankPageStyle::Blank, "Blank"),
                    (BlankPageStyle::Ruled, "Ruled"),
                    (BlankPageStyle::Grid, "Grid"),
                    (BlankPageStyle::Dotted, "Dotted"),
                ] {
                    if ui.selectable_label(paper == style, label).clicked() {
                        action = Some(Action::SetPaper(style));
                    }
                }

                ui.separator();
                ui.label(egui::RichText::new("Zoom").weak());
                ui.horizontal(|ui| {
                    if ui.small_button("−").clicked() {
                        action = Some(Action::Zoom(ZoomRequest::Step(1.0 / 1.2)));
                    }
                    if ui
                        .small_button(format!("{:.0}%", st.zoom * 100.0))
                        .on_hover_text("Back to 100 %")
                        .clicked()
                    {
                        action = Some(Action::Zoom(ZoomRequest::Reset));
                    }
                    if ui.small_button("+").clicked() {
                        action = Some(Action::Zoom(ZoomRequest::Step(1.2)));
                    }
                });

                ui.separator();
                if ui
                    .add_enabled(has_strokes, egui::Button::new("  Clear sketch"))
                    .clicked()
                {
                    action = Some(Action::Clear);
                    ui.close();
                }
            });
    });
    action
}

// ---------------------------------------------------------------------------------------------
// Canvas
// ---------------------------------------------------------------------------------------------

/// Screen position of a sketch point.
fn to_screen(origin: Pos2, zoom: f32, (x, y): (f32, f32)) -> Pos2 {
    Pos2::new(origin.x + x * zoom, origin.y + y * zoom)
}

/// Sketch point under a screen position (the canvas starts at the top-left corner).
fn to_unit(origin: Pos2, zoom: f32, p: Pos2) -> (f32, f32) {
    (
        ((p.x - origin.x) / zoom).max(0.0),
        ((p.y - origin.y) / zoom).max(0.0),
    )
}

fn ann_color(ann: &PageAnnotation) -> Color32 {
    Color32::from_rgb(ann.color[0], ann.color[1], ann.color[2])
}

fn text_font(ann: &PageAnnotation, zoom: f32) -> FontId {
    FontId::new((ann.font_size * zoom).max(2.0), crate::fonts::canvas())
}

fn text_wrap_width(ann: &PageAnnotation, zoom: f32) -> f32 {
    let x1 = ann.points.first().map_or(0.0, |p| p.0);
    let x2 = ann.points.get(1).map_or(x1 + TEXT_BOX_W, |p| p.0);
    // The minimum width is in sketch units too, so that the text wraps the same at any zoom.
    (x2 - x1).max(24.0) * zoom
}

/// Bottom-right extent of the drawing, in sketch units.
fn extent_of(strokes: &[PageAnnotation]) -> Vec2 {
    let mut ext = Vec2::ZERO;
    for ann in strokes {
        for &(x, y) in &ann.points {
            ext.x = ext.x.max(x);
            ext.y = ext.y.max(y);
        }
        if ann.kind == AnnotationKind::TextBox {
            let lines = ann.text.lines().count().max(1) as f32;
            if let Some(&(x, y)) = ann.points.first() {
                ext.y = ext.y.max(y + lines * ann.font_size * 1.5);
                ext.x = ext.x.max(x + TEXT_BOX_W);
            }
        }
    }
    ext
}

fn paint_paper(
    painter: &egui::Painter,
    visible: Rect,
    origin: Pos2,
    zoom: f32,
    style: BlankPageStyle,
) {
    painter.rect_filled(
        visible,
        CornerRadius::ZERO,
        Color32::from_rgb(253, 253, 251),
    );

    let step = notes::SKETCH_GRID_STEP * zoom;
    if step < 7.0 || style == BlankPageStyle::Blank {
        return; // too dense to be useful
    }
    let line_w = (0.7 * zoom).clamp(0.5, 1.5);
    let first = |from: f32, o: f32| ((from - o) / step).floor().max(0.0) as i32;
    let rows =
        first(visible.top(), origin.y)..=((visible.bottom() - origin.y) / step).ceil() as i32;
    let cols =
        first(visible.left(), origin.x)..=((visible.right() - origin.x) / step).ceil() as i32;

    match style {
        BlankPageStyle::Blank => {}
        BlankPageStyle::Ruled => {
            let stroke = Stroke::new(line_w, Color32::from_rgb(214, 224, 238));
            for r in rows.filter(|&r| r >= 1) {
                painter.hline(visible.x_range(), origin.y + r as f32 * step, stroke);
            }
        }
        BlankPageStyle::Grid => {
            let stroke = Stroke::new(line_w, Color32::from_rgb(226, 230, 238));
            for r in rows.filter(|&r| r >= 1) {
                painter.hline(visible.x_range(), origin.y + r as f32 * step, stroke);
            }
            for c in cols.filter(|&c| c >= 1) {
                painter.vline(origin.x + c as f32 * step, visible.y_range(), stroke);
            }
        }
        BlankPageStyle::Dotted => {
            let radius = (1.1 * zoom).clamp(0.6, 2.5);
            let col = Color32::from_rgb(176, 184, 197);
            for r in rows.filter(|&r| r >= 1) {
                for c in cols.clone().filter(|&c| c >= 1) {
                    painter.circle_filled(
                        Pos2::new(origin.x + c as f32 * step, origin.y + r as f32 * step),
                        radius,
                        col,
                    );
                }
            }
        }
    }
}

fn paint_stroke(painter: &egui::Painter, origin: Pos2, zoom: f32, ann: &PageAnnotation) {
    let col = ann_color(ann);
    let width = (ann.stroke_width * zoom).max(0.75);
    let stroke = Stroke::new(width, col);
    let corners = |ann: &PageAnnotation| -> Option<(Pos2, Pos2)> {
        (ann.points.len() >= 2).then(|| {
            (
                to_screen(origin, zoom, ann.points[0]),
                to_screen(origin, zoom, *ann.points.last().unwrap()),
            )
        })
    };

    match ann.kind {
        AnnotationKind::Freehand => {
            let pts: Vec<Pos2> = ann
                .points
                .iter()
                .map(|&p| to_screen(origin, zoom, p))
                .collect();
            annotations::pen::paint_freehand(painter, &pts, width, &ann.widths, col);
        }
        AnnotationKind::Line => {
            if let Some((a, b)) = corners(ann) {
                painter.line_segment([a, b], stroke);
            }
        }
        AnnotationKind::Arrow => {
            if let Some((a, b)) = corners(ann) {
                painter.line_segment([a, b], stroke);
                let dir = b - a;
                let len = dir.length();
                if len > 4.0 {
                    let u = dir / len;
                    let perp = vec2(-u.y, u.x);
                    let head = (width * 4.2).clamp(8.0 * zoom, 18.0 * zoom.max(1.0));
                    painter.line_segment([b, b - u * head + perp * (head * 0.55)], stroke);
                    painter.line_segment([b, b - u * head - perp * (head * 0.55)], stroke);
                }
            }
        }
        AnnotationKind::Rect => {
            if let Some((a, b)) = corners(ann) {
                painter.rect_stroke(
                    Rect::from_two_pos(a, b),
                    CornerRadius::same(2),
                    stroke,
                    StrokeKind::Middle,
                );
            }
        }
        AnnotationKind::Circle => {
            if let Some((a, b)) = corners(ann) {
                let r = Rect::from_two_pos(a, b);
                painter.circle_stroke(r.center(), r.width().min(r.height()) * 0.5, stroke);
            }
        }
        AnnotationKind::TextBox => {
            if ann.text.is_empty() {
                return;
            }
            let Some(&top_left) = ann.points.first() else {
                return;
            };
            let galley = painter.layout(
                ann.text.clone(),
                text_font(ann, zoom),
                col,
                text_wrap_width(ann, zoom),
            );
            painter.galley(to_screen(origin, zoom, top_left), galley, col);
        }
        // Not available in the sketch.
        AnnotationKind::Highlight
        | AnnotationKind::Underline
        | AnnotationKind::Tape
        | AnnotationKind::Image => {}
    }
}

/// Whether the eraser touches `ann` (the geometry is shared with the PDF pages, see
/// [`annotations::ink`]).
fn eraser_hits(
    painter: &egui::Painter,
    origin: Pos2,
    zoom: f32,
    ann: &PageAnnotation,
    probe: &annotations::ink::EraserProbe,
) -> bool {
    let points: Vec<Pos2> = ann
        .points
        .iter()
        .map(|&q| to_screen(origin, zoom, q))
        .collect();
    let text = (ann.kind == AnnotationKind::TextBox)
        .then(|| text_rect(painter, origin, zoom, ann))
        .flatten();
    annotations::ink::eraser_touches(
        ann.kind,
        &points,
        (ann.stroke_width * zoom * ann.max_width_factor()).max(0.75),
        text,
        probe,
    )
}

/// Screen rectangle of a text box, from its laid-out size.
fn text_rect(
    painter: &egui::Painter,
    origin: Pos2,
    zoom: f32,
    ann: &PageAnnotation,
) -> Option<Rect> {
    let &top_left = ann.points.first()?;
    let galley = painter.layout(
        if ann.text.is_empty() {
            " ".to_string()
        } else {
            ann.text.clone()
        },
        text_font(ann, zoom),
        Color32::BLACK,
        text_wrap_width(ann, zoom),
    );
    Some(Rect::from_min_size(
        to_screen(origin, zoom, top_left),
        galley.size(),
    ))
}

/// Same pointers as on the PDF page.
#[allow(clippy::too_many_arguments)]
fn paint_cursor(
    ui: &egui::Ui,
    st: &SketchState,
    page: u32,
    sketches: &HashMap<u32, SketchPage>,
    origin: Pos2,
    painter: &egui::Painter,
    pointer: Option<Pos2>,
    ink: &annotations::ink::InkPrefs,
) {
    use crate::annotations::AnnotationTool;
    let (tool, glyph) = match st.tool {
        SketchTool::Hand => return ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
        // The selection picks its own pointer.
        SketchTool::Select => return,
        SketchTool::Pen => (AnnotationTool::Draw, ""),
        SketchTool::Eraser => (AnnotationTool::Eraser, ""),
        SketchTool::Line => (AnnotationTool::Shape, ""),
        SketchTool::Arrow => (AnnotationTool::Shape, ""),
        SketchTool::Rect => (AnnotationTool::Shape, ""),
        SketchTool::Circle => (AnnotationTool::Shape, ""),
        SketchTool::Text => (AnnotationTool::TextBox, ""),
    };
    let Some(pos) = pointer else {
        return;
    };
    let over_text = st.tool == SketchTool::Text
        && sketches.get(&page).is_some_and(|sheet| {
            sheet.strokes.iter().any(|a| {
                a.kind == AnnotationKind::TextBox
                    && text_rect(painter, origin, st.zoom, a)
                        .is_some_and(|r| r.expand(3.0).contains(pos))
            })
        });
    if over_text {
        return ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);
    if tool == AnnotationTool::Eraser {
        painter.circle_stroke(
            pos,
            ink.eraser_reach(Viewport {
                zoom: st.zoom,
                pixels_per_point: ui.ctx().pixels_per_point(),
            }),
            Stroke::new(1.0, Color32::from_black_alpha(140)),
        );
        return;
    }
    let color = Color32::from_rgb(st.color[0], st.color[1], st.color[2]);
    crate::workspace::paint_tool_cursor(ui.ctx(), ui.layer_id(), pos, tool, color, glyph);
}

/// Makes room after writing near an edge. It waits for a pause, so the canvas never moves from
/// under the pen, and any new input from the person cancels it.
fn auto_pan(
    ui: &egui::Ui,
    st: &mut SketchState,
    page: u32,
    origin: Pos2,
    content: Vec2,
    draw_hold: &crate::shortcuts::ShortcutBinding,
) {
    let view = ui.clip_rect();
    let (now, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.1)));
    let ended = st.stroke_end.take();
    if !st.auto_pan {
        st.pan = None;
        return;
    }
    if let Some(end) = ended {
        let end = to_screen(origin, st.zoom, end);
        // The zone and target shrink with the panel, so a small panel does not pan at once.
        let room = |end: f32, min: f32, size: f32| {
            if end > min + size - PAN_EDGE_PX.min(size * 0.25) {
                end - (min + size * PAN_TARGET)
            } else {
                0.0
            }
        };
        let wanted = vec2(
            room(end.x, view.left(), view.width()),
            room(end.y, view.top(), view.height()),
        );
        st.pan = (wanted != Vec2::ZERO).then_some(AutoPan {
            page,
            due: now + PAN_DELAY_SECS,
            remaining: wanted,
            started: false,
        });
        if st.pan.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(PAN_DELAY_SECS));
        }
        return;
    }

    let interrupted = st.active.is_some()
        || st.edit.is_some()
        || st.pending_scroll.is_some()
        || ui.input(|i| {
            i.pointer.any_pressed()
                || i.pointer.any_down()
                || i.smooth_scroll_delta != Vec2::ZERO
                || draw_hold.is_held(i)
        });
    let Some(pan) = st.pan.as_mut() else {
        return;
    };
    // A pan whose time passed while the sketch was hidden is stale.
    if interrupted || pan.page != page || (!pan.started && now > pan.due + 1.0) {
        st.pan = None;
        return;
    }
    if now < pan.due {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(pan.due - now));
        return;
    }
    pan.started = true;
    let mut step = pan.remaining * (1.0 - (-10.0 * dt).exp());
    if pan.remaining.length() < 1.0 {
        step = pan.remaining;
    }
    pan.remaining -= step;
    let done = pan.remaining == Vec2::ZERO;
    let max = (content - view.size()).max(Vec2::ZERO);
    st.pending_scroll = Some((view.min - origin + step).clamp(Vec2::ZERO, max));
    if done {
        st.pan = None;
    }
    ui.ctx().request_repaint();
}

/// While a selection box or transform is dragged at or beyond an edge of the canvas, scrolls it.
/// The drag is anchored to the canvas, so the selection stays under the pointer.
fn scroll_with_selection(ui: &egui::Ui, st: &mut SketchState, origin: Pos2, content: Vec2) {
    if !st.selection.is_dragging() {
        return;
    }
    let view = ui.clip_rect();
    let (pointer, down, dt) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_down(),
            i.stable_dt.min(0.1),
        )
    });
    let Some(pointer) = pointer.filter(|_| down) else {
        return;
    };
    let speed = annotations::selection::edge_scroll_speed(view, pointer);
    let offset = view.min - origin;
    let max = (content - view.size()).max(Vec2::ZERO);
    // Never pulls back an offset that is already past the end.
    let next = (offset + speed * dt).clamp(Vec2::ZERO, max.max(offset));
    if next != offset {
        st.pending_scroll = Some(next);
        ui.ctx().request_repaint();
    }
}

fn select_input(
    ui: &egui::Ui,
    st: &mut SketchState,
    page: u32,
    sketches: &mut HashMap<u32, SketchPage>,
    resp: &egui::Response,
    origin: Pos2,
    painter: &egui::Painter,
) -> bool {
    let zoom = st.zoom;
    let map = annotations::selection::Mapping {
        origin,
        scale: Vec2::splat(zoom),
        px_per_pt: zoom,
        max: Vec2::INFINITY,
    };
    let text = |ann: &PageAnnotation| text_rect(painter, origin, zoom, ann);
    let mut empty = Vec::new();
    let list = match sketches.get_mut(&page) {
        Some(sheet) => &mut sheet.strokes,
        None => &mut empty,
    };
    let area = painter.clip_rect();
    let before = st.selection.interact(ui, resp, page, list, map, area, &text);
    st.selection.paint(ui, painter, page, list, map, area, &text);
    st.selection.context_menu(resp, st.can_paste);
    match before {
        Some(before) => {
            st.push_undo(page, before);
            true
        }
        None => false,
    }
}

/// Whether the press now on the canvas must not draw.
fn swallow_press(ui: &egui::Ui, st: &mut SketchState, page: u32, resp: &egui::Response) -> bool {
    let (pressed, held) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down() || i.pointer.primary_released(),
        )
    });
    if !held {
        st.swallowing = false;
    }
    let draws = !matches!(st.tool, SketchTool::Hand | SketchTool::Select);
    // Tool shortcuts follow the pointer onto the sketch.
    if resp.contains_pointer() {
        st.focused_page = Some(page);
    }
    if pressed && draws && resp.contains_pointer() && st.busy {
        st.swallowing = true;
        st.dismiss_popups = true;
        st.focused_page = Some(page);
    }
    st.swallowing
}

fn canvas_area(
    ui: &mut egui::Ui,
    st: &mut SketchState,
    page: u32,
    sketches: &mut HashMap<u32, SketchPage>,
    draw_hold: &crate::shortcuts::ShortcutBinding,
    ink: &annotations::ink::InkPrefs,
) -> bool {
    let paper = sketches.get(&page).map(|s| s.paper).unwrap_or(st.new_paper);
    let extent = sketches
        .get(&page)
        .map(|s| extent_of(&s.strokes))
        .unwrap_or(Vec2::ZERO);
    let view = ui.available_size();

    let mut scroll = egui::ScrollArea::both()
        .id_salt(("sketch_scroll", page))
        .auto_shrink([false, false])
        .wheel_scroll_multiplier(vec2(WHEEL_SPEED, WHEEL_SPEED))
        .scroll_source(
            egui::containers::scroll_area::ScrollSource::MOUSE_WHEEL
                | egui::containers::scroll_area::ScrollSource::SCROLL_BAR,
        );
    if let Some(offset) = st.pending_scroll.take() {
        scroll = scroll.scroll_offset(offset);
    }

    let output = scroll.show(ui, |ui| {
        let mut changed = false;
        let zoom = st.zoom;
        let viewport = ui.clip_rect();

        // The canvas is at least as big as the panel, and keeps free room around the drawing.
        let content = vec2(
            view.x.max((extent.x + GROW) * zoom),
            view.y.max((extent.y + GROW) * zoom),
        );
        let (outer, _) = ui.allocate_exact_size(content, Sense::hover());
        let origin = outer.min;
        let resp = ui.interact(
            outer,
            ui.make_persistent_id(("sketch_canvas", page)),
            Sense::click_and_drag(),
        );
        st.hovered = resp.hovered() || resp.dragged();

        // Zoom: toolbar request, or pinch / Ctrl + wheel while the pointer is over the canvas.
        let pointer = ui.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
        let mut factor = 1.0_f32;
        let mut anchor = viewport.center();
        match st.zoom_request.take() {
            Some(ZoomRequest::Step(f)) => factor = f,
            Some(ZoomRequest::Reset) => factor = 1.0 / zoom,
            None => {}
        }
        if resp.hovered() {
            let (z, scroll_y, ctrl) = ui.input(|i| {
                (
                    i.zoom_delta(),
                    i.smooth_scroll_delta.y,
                    i.modifiers.command || i.modifiers.ctrl,
                )
            });
            if (z - 1.0).abs() > 1e-4 {
                factor *= z;
            } else if ctrl && scroll_y.abs() > 0.0 {
                factor *= 1.0 + scroll_y * 0.002;
            }
            if (factor - 1.0).abs() > 1e-4 {
                anchor = pointer.unwrap_or(anchor);
            }
        }
        if (factor - 1.0).abs() > 1e-4 {
            let new_zoom = (zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
            let ratio = new_zoom / zoom;
            if (ratio - 1.0).abs() > 1e-4 {
                // Keep the point under the anchor where it is.
                let offset = viewport.min - origin;
                let anchor_in_view = anchor - viewport.min;
                let next = (offset + anchor_in_view) * ratio - anchor_in_view;
                st.zoom = new_zoom;
                st.pending_scroll = Some(vec2(next.x.max(0.0), next.y.max(0.0)));
                ui.ctx().request_repaint();
            }
        }

        // Painting.
        let painter = ui.painter_at(viewport.intersect(outer));
        paint_paper(&painter, outer.intersect(viewport), origin, zoom, paper);

        let editing_idx = st.edit.as_ref().filter(|e| e.page == page).map(|e| e.index);
        if let Some(sheet) = sketches.get(&page) {
            for (i, ann) in sheet.strokes.iter().enumerate() {
                if Some(i) == editing_idx {
                    continue;
                }
                paint_stroke(&painter, origin, zoom, ann);
            }
        }
        if let Some(active) = &st.active {
            paint_stroke(&painter, origin, zoom, active);
        }

        // In-place text editing.
        let mut commit_edit = false;
        if let Some(edit) = st.edit.as_mut().filter(|e| e.page == page) {
            if let Some(ann) = sketches.get(&page).and_then(|s| s.strokes.get(edit.index)) {
                let font = text_font(ann, zoom);
                let top_left = to_screen(
                    origin,
                    zoom,
                    ann.points.first().copied().unwrap_or((0.0, 0.0)),
                );
                let width = text_wrap_width(ann, zoom);
                let box_rect = Rect::from_min_size(top_left, vec2(width, font.size * 1.4));
                let id = ui.make_persistent_id(("sketch_text_edit", page, edit.index));
                if edit.focus_requested {
                    egui::TextEdit::store_state(
                        ui.ctx(),
                        id,
                        egui::text_edit::TextEditState::default(),
                    );
                }
                let te = egui::TextEdit::multiline(&mut edit.buf)
                    .id(id)
                    .font(font)
                    .text_color(ann_color(ann))
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_width(width)
                    .desired_rows(1)
                    .lock_focus(true);
                let out = ui.put(box_rect, te);
                ui.painter().rect_stroke(
                    out.rect.expand(2.0),
                    CornerRadius::same(2),
                    Stroke::new(1.0, ui.visuals().selection.stroke.color),
                    StrokeKind::Outside,
                );
                if edit.focus_requested {
                    out.request_focus();
                    edit.focus_requested = false;
                } else if out.lost_focus() {
                    commit_edit = true;
                }
            } else {
                commit_edit = true;
            }
        }
        if commit_edit {
            changed |= st.commit_pending(sketches);
        }

        st.pointer_at = pointer
            .filter(|_| resp.hovered())
            .map(|p| to_unit(origin, zoom, p));
        if st.tool == SketchTool::Select {
            changed |= select_input(ui, st, page, sketches, &resp, origin, &painter);
            scroll_with_selection(ui, st, origin, content);
        }

        // The hand tool, or a middle-button drag, moves the canvas.
        let panning = resp.dragged_by(PointerButton::Middle)
            || (st.tool == SketchTool::Hand && resp.dragged_by(PointerButton::Primary));
        if panning {
            ui.scroll_with_delta(resp.drag_delta() * PAN_SPEED);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if resp.hovered() && !crate::workspace::cursor_hidden(ui.ctx()) {
            paint_cursor(ui, st, page, sketches, origin, &painter, pointer, ink);
        }

        changed |= finish_on_tool_change(ui, st, page, sketches, draw_hold, ink);
        let inert;
        let input = if swallow_press(ui, st, page, &resp) {
            inert = ui.interact(resp.rect, resp.id.with("swallowed"), Sense::hover());
            &inert
        } else {
            &resp
        };
        let view = Viewport {
            zoom,
            pixels_per_point: ui.ctx().pixels_per_point(),
        };
        let width = st.stroke_width();
        st.new_widths = Some((
            ink.sizing.pen.resolve(width, view),
            ink.sizing.shapes.resolve(width, view),
        ));
        changed |= handle_input(
            ui, st, page, sketches, input, origin, zoom, &painter, draw_hold, ink,
        );
        auto_pan(ui, st, page, origin, content, draw_hold);
        changed
    });
    st.scroll_offset = output.state.clamped_offset();
    output.inner
}

#[allow(clippy::too_many_arguments)]
fn handle_input(
    ui: &egui::Ui,
    st: &mut SketchState,
    page: u32,
    sketches: &mut HashMap<u32, SketchPage>,
    resp: &egui::Response,
    origin: Pos2,
    zoom: f32,
    painter: &egui::Painter,
    draw_hold: &crate::shortcuts::ShortcutBinding,
    ink: &annotations::ink::InkPrefs,
) -> bool {
    let mut changed = false;
    let primary = PointerButton::Primary;
    let pos = resp.interact_pointer_pos().or(resp.hover_pos());
    // No mouse button is pressed during a hold-key gesture, so press_origin() is
    // None. Start at the hovered pointer position instead of requiring a drag.
    // Ignore the hold key while editing a text box inside the sketch itself:
    // the Markdown editor may retain keyboard focus after switching tabs.
    let held = ui.input(|i| draw_hold.is_held(i));
    st.hold_blocked &= held;
    let space_down = held
        && !st.hold_blocked
        && st.edit.is_none()
        && (resp.hovered() || st.active.is_some());
    let space_start = space_down && st.active.is_none();
    let space_stop = !space_down && st.active.is_some()
        && !ui.input(|i| i.pointer.button_down(primary));
    let press = if space_start {
        pos
    } else {
        ui.input(|i| i.pointer.press_origin())
            .or(resp.interact_pointer_pos())
    };
    let drawing = resp.dragged_by(primary) || (space_down && pos.is_some());
    if space_start {
        st.focused_page = Some(page);
    }

    if (resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.button_down(primary)))
        || resp.clicked_by(primary)
    {
        st.focused_page = Some(page);
        // Otherwise an editor left focused would swallow the plain-key tool shortcuts.
        if st.edit.is_none() {
            ui.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    }

    // The canvas never scrolls on its own while a stroke is in progress: it would move the page
    // from under the pen. Wheel, hand tool and scroll bars still move it.
    // Follow the pen from the moment it touches down: egui only reports a drag after a few
    // pixels of movement, and the start of the stroke would be lost.
    // Every reading of the pen during this frame, with its pressure when the device has one (a
    // pen reports faster than the screen refreshes, so there can be several).
    let pen_samples: Vec<annotations::pen::TracePoint> = if st.tool == SketchTool::Pen {
        let mut samples: Vec<_> = ui
            .input(annotations::pen::frame_samples)
            .into_iter()
            .map(|s| annotations::pen::TracePoint {
                pt: to_unit(origin, zoom, s.pos),
                pressure: s.pressure,
            })
            .collect();
        if samples.is_empty()
            && let Some(p) = pos
        {
            samples.push(annotations::pen::TracePoint {
                pt: to_unit(origin, zoom, p),
                pressure: None,
            });
        }
        samples
    } else {
        Vec::new()
    };
    if st.tool == SketchTool::Pen {
        let on_canvas = resp.is_pointer_button_down_on();
        let (pressed, down) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        st.pen_trace
            .track(pressed && on_canvas, down && on_canvas, &pen_samples);
    }

    match st.tool {
        SketchTool::Select => {} // handled by `select_input`
        SketchTool::Hand => {} // handled with the middle button, see `canvas_area`
        SketchTool::Pen => {
            if resp.drag_started_by(primary) || space_start {
                if let Some(p) = press {
                    let pt = to_unit(origin, zoom, p);
                    // Start from the path since the pen touched down (a held space bar draws
                    // without touching: nothing to take from it).
                    let trace = st.pen_trace.take();
                    let trace = if space_start { Vec::new() } else { trace };
                    let mut stroke = new_annotation(st, AnnotationKind::Freehand, Vec::new());
                    annotations::pen::seed_stroke(&mut stroke, &trace, pt, ink);
                    st.active = Some(stroke);
                    st.hold = ink
                        .hold_to_snap
                        .then(|| annotations::snap::Hold::new(p, ui.input(|i| i.time)));
                }
            } else if drawing && let Some(active) = st.active.as_mut() {
                if !st.hold.as_ref().is_some_and(|h| h.snapped()) {
                    for sample in &pen_samples {
                        annotations::pen::extend_stroke(active, *sample, ink);
                    }
                }
                if let (Some(hold), Some(p)) = (&mut st.hold, pos) {
                    let map = annotations::selection::Mapping {
                        origin,
                        scale: Vec2::splat(zoom),
                        px_per_pt: zoom,
                        max: Vec2::INFINITY,
                    };
                    hold.update(ui.ctx(), p, active, map);
                }
            }
            if resp.drag_stopped_by(primary) || space_stop {
                if let Some(stroke) = st.active.take() {
                    changed |= complete_stroke(st, page, sketches, stroke, zoom, ink);
                }
            } else if resp.clicked_by(primary)
                && let Some(p) = pos
            {
                let pt = to_unit(origin, zoom, p);
                let trace = st.pen_trace.take();
                let mut dot = new_annotation(st, AnnotationKind::Freehand, Vec::new());
                annotations::pen::tap_stroke(&mut dot, &trace, pt, ink);
                changed |= commit_stroke(st, page, sketches, dot);
            }
        }
        SketchTool::Line | SketchTool::Arrow | SketchTool::Rect | SketchTool::Circle => {
            let kind = st.tool.shape_kind().unwrap_or(AnnotationKind::Line);
            if resp.drag_started_by(primary) || space_start {
                if let Some(p) = press {
                    let pt = to_unit(origin, zoom, p);
                    st.active = Some(new_annotation(st, kind, vec![pt, pt]));
                }
            } else if drawing
                && let (Some(p), Some(active)) = (pos, st.active.as_mut())
            {
                let pt = to_unit(origin, zoom, p);
                if let Some(last) = active.points.last_mut() {
                    *last = pt;
                }
            }
            if (resp.drag_stopped_by(primary) || space_stop)
                && let Some(shape) = st.active.take()
            {
                changed |= complete_stroke(st, page, sketches, shape, zoom, ink);
            }
        }
        SketchTool::Eraser => {
            let erasing = resp.drag_started_by(primary)
                || drawing
                || resp.clicked_by(primary);
            if erasing && let Some(p) = pos {
                // Test the path since the previous frame, so a quick sweep cannot jump over a
                // stroke.
                let delta = if drawing {
                    ui.input(|i| i.pointer.delta())
                } else {
                    Vec2::ZERO
                };
                let reach = ink.eraser_reach(Viewport {
                    zoom,
                    pixels_per_point: ui.ctx().pixels_per_point(),
                });
                let probe = annotations::ink::EraserProbe::sweep(p, delta, reach);
                // Each stroke under the eraser, with what is left of it.
                let hit: Vec<(usize, Vec<PageAnnotation>)> = sketches
                    .get(&page)
                    .map(|s| {
                        s.strokes
                            .iter()
                            .enumerate()
                            .filter_map(|(i, a)| {
                                if ink.erase_whole_strokes || a.kind != AnnotationKind::Freehand {
                                    return eraser_hits(painter, origin, zoom, a, &probe)
                                        .then(|| (i, Vec::new()));
                                }
                                let points: Vec<Pos2> = a
                                    .points
                                    .iter()
                                    .map(|&p| to_screen(origin, zoom, p))
                                    .collect();
                                let width = a.stroke_width * zoom * a.max_width_factor();
                                annotations::ink::erase_freehand(a, &points, width, &probe)
                                    .map(|left| (i, left))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if !hit.is_empty() {
                    st.commit_pending(sketches);
                    let before = sketches[&page].strokes.clone();
                    if !st.erase_snapshot_taken {
                        st.push_undo(page, before);
                        st.erase_snapshot_taken = true;
                    }
                    let sheet = st.sheet_mut(sketches, page);
                    for (i, left) in hit.into_iter().rev() {
                        sheet.strokes.splice(i..=i, left);
                    }
                    changed = true;
                }
            }
            if !drawing {
                st.erase_snapshot_taken = false;
            }
        }
        SketchTool::Text => {
            if resp.clicked_by(primary)
                && let Some(p) = pos
            {
                changed |= st.commit_pending(sketches);
                let existing = sketches.get(&page).and_then(|s| {
                    s.strokes.iter().position(|a| {
                        a.kind == AnnotationKind::TextBox
                            && text_rect(painter, origin, zoom, a)
                                .is_some_and(|r| r.expand(3.0).contains(p))
                    })
                });
                let before = sketches
                    .get(&page)
                    .map(|s| s.strokes.clone())
                    .unwrap_or_default();
                match existing {
                    Some(index) => {
                        let text = sketches[&page].strokes[index].text.clone();
                        st.edit = Some(TextEditState {
                            page,
                            index,
                            buf: text.clone(),
                            original: text,
                            before,
                            focus_requested: true,
                        });
                    }
                    None => {
                        let (x, y) = to_unit(origin, zoom, p);
                        let mut ann = new_annotation(
                            st,
                            AnnotationKind::TextBox,
                            vec![(x, y), (x + TEXT_BOX_W, y)],
                        );
                        ann.font_size = st.font_size();
                        // The click is the middle of the box's left edge, so the line being
                        // typed starts right at the pointer.
                        if let Some(rect) = text_rect(painter, origin, zoom, &ann) {
                            let up = rect.height() * 0.5 / zoom;
                            for point in &mut ann.points {
                                point.1 -= up;
                            }
                        }
                        let sheet = st.sheet_mut(sketches, page);
                        sheet.strokes.push(ann);
                        let index = sheet.strokes.len() - 1;
                        st.edit = Some(TextEditState {
                            page,
                            index,
                            buf: String::new(),
                            original: String::new(),
                            before,
                            focus_requested: true,
                        });
                    }
                }
            }
        }
    }
    changed
}

fn new_annotation(
    st: &SketchState,
    kind: AnnotationKind,
    points: Vec<(f32, f32)>,
) -> PageAnnotation {
    PageAnnotation {
        kind,
        color: st.color,
        points,
        text: String::new(),
        font_size: st.font_size(),
        bold: false,
        italic: false,
        stroke_width: match st.new_widths {
            Some((pen, _)) if kind == AnnotationKind::Freehand => pen,
            Some((_, shape)) => shape,
            None => st.stroke_width(),
        },
        widths: Vec::new(),
        native_source: None,
    }
}

/// Saves a finished pen stroke or shape as one undo step.
fn complete_stroke(
    st: &mut SketchState,
    page: u32,
    sketches: &mut HashMap<u32, SketchPage>,
    mut stroke: PageAnnotation,
    zoom: f32,
    ink: &annotations::ink::InkPrefs,
) -> bool {
    let snapped = st.hold.take().is_some_and(|h| h.snapped());
    if stroke.kind == AnnotationKind::Freehand {
        // Smoothing would round the corners of a snapped outline.
        if !snapped {
            annotations::pen::finish_stroke(&mut stroke, (zoom, zoom), ink);
        }
    } else {
        // A shape of no size is a stray press.
        let (Some(&a), Some(&b)) = (stroke.points.first(), stroke.points.last()) else {
            return false;
        };
        if ((b.0 - a.0) * zoom).hypot((b.1 - a.1) * zoom) < 3.0 {
            return false;
        }
    }
    commit_stroke(st, page, sketches, stroke)
}

/// A shortcut can change the tool in the middle of a stroke. What is drawn so far is saved, and
/// the rest of the gesture does nothing, so that an eraser cannot take it straight back.
fn finish_on_tool_change(
    ui: &egui::Ui,
    st: &mut SketchState,
    page: u32,
    sketches: &mut HashMap<u32, SketchPage>,
    draw_hold: &crate::shortcuts::ShortcutBinding,
    ink: &annotations::ink::InkPrefs,
) -> bool {
    // A pen stroke that snapped to a line or shape is still the pen's.
    let snapped = st.hold.as_ref().is_some_and(|h| h.snapped());
    let interrupted = st.active.as_ref().is_some_and(|stroke| match st.tool {
        SketchTool::Pen => stroke.kind != AnnotationKind::Freehand && !snapped,
        tool => tool.shape_kind() != Some(stroke.kind),
    });
    if !interrupted {
        return false;
    }
    let Some(stroke) = st.active.take() else {
        return false;
    };
    st.swallowing = ui.input(|i| i.pointer.primary_down() || i.pointer.primary_released());
    st.hold_blocked = ui.input(|i| draw_hold.is_held(i));
    let zoom = st.zoom;
    complete_stroke(st, page, sketches, stroke, zoom, ink)
}

fn commit_stroke(
    st: &mut SketchState,
    page: u32,
    sketches: &mut HashMap<u32, SketchPage>,
    stroke: PageAnnotation,
) -> bool {
    let before = sketches
        .get(&page)
        .map(|s| s.strokes.clone())
        .unwrap_or_default();
    st.push_undo(page, before);
    st.stroke_end = stroke
        .points
        .iter()
        .copied()
        .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)));
    st.sheet_mut(sketches, page).strokes.push(stroke);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    struct Harness {
        ctx: egui::Context,
        st: SketchState,
        sketches: HashMap<u32, SketchPage>,
        size: egui::Vec2,
        time: f64,
        changed: bool,
        ink: annotations::ink::InkPrefs,
        shapes: Vec<egui::epaint::ClippedShape>,
    }

    impl Harness {
        fn new(width: f32, height: f32) -> Self {
            let mut h = Self {
                ctx: egui::Context::default(),
                st: SketchState::default(),
                sketches: HashMap::new(),
                size: vec2(width, height),
                time: 0.0,
                changed: false,
                ink: annotations::ink::InkPrefs::default(),
                shapes: Vec::new(),
            };
            // Widgets are hit-tested against the previous frame: let the layout settle first.
            h.frame(vec![]);
            h.frame(vec![]);
            h
        }

        fn frame(&mut self, events: Vec<Event>) {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            self.time += 0.05;
            let (st, sketches, changed) = (&mut self.st, &mut self.sketches, &mut self.changed);
            let draw_hold = crate::shortcuts::ShortcutsConfig::default().trackpad_draw_hold;
            let ink = &mut self.ink;
            let mut out = self.ctx.run_ui(raw, |ui| {
                *changed |= show(ui, st, 1, sketches, &draw_hold, ink);
            });
            out.textures_delta.clear(); // not rendered in tests
            self.shapes = out.shapes;
        }

        fn moved(&mut self, x: f32, y: f32) {
            self.frame(vec![Event::PointerMoved(Pos2::new(x, y))]);
        }

        fn button(&mut self, x: f32, y: f32, pressed: bool) {
            self.frame(vec![Event::PointerButton {
                pos: Pos2::new(x, y),
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }

        fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
            self.moved(from.0, from.1);
            self.button(from.0, from.1, true);
            for i in 1..=4 {
                let t = i as f32 / 4.0;
                self.moved(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            }
            self.button(to.0, to.1, false);
            self.frame(vec![]);
        }

        fn click(&mut self, x: f32, y: f32) {
            self.moved(x, y);
            self.button(x, y, true);
            self.button(x, y, false);
            self.frame(vec![]);
        }

        fn strokes(&self) -> &[PageAnnotation] {
            self.sketches.get(&1).map_or(&[][..], |s| &s.strokes)
        }
    }

    #[test]
    fn the_canvas_stays_still_while_drawing_at_its_edge() {
        let mut h = Harness::new(400.0, 600.0);
        make_scrollable(&mut h);
        let base = h.st.scroll_offset;
        h.st.tool = SketchTool::Pen;
        h.moved(200.0, 200.0);
        h.button(200.0, 200.0, true);
        for _ in 0..10 {
            h.moved(200.0, 596.0);
        }
        assert_eq!(h.st.scroll_offset, base);
        h.button(200.0, 596.0, false);
    }

    #[test]
    fn pen_draws_a_smoothed_stroke_on_the_canvas() {
        let mut h = Harness::new(400.0, 600.0);
        h.drag((150.0, 250.0), (250.0, 350.0));
        assert_eq!(h.strokes().len(), 1, "one stroke committed");
        let s = &h.strokes()[0];
        assert_eq!(s.kind, AnnotationKind::Freehand);
        assert!(s.points.len() >= 2);
        assert!(s.points.iter().all(|&(x, y)| x >= 0.0 && y >= 0.0));
        assert!(h.changed);
    }

    #[test]
    fn a_click_with_the_pen_leaves_a_dot() {
        let mut h = Harness::new(400.0, 600.0);
        h.click(200.0, 300.0);
        assert_eq!(h.strokes().len(), 1);
        assert_eq!(h.strokes()[0].points.len(), 2);
    }

    #[test]
    fn a_tiny_stroke_below_the_click_distance_is_kept_with_its_direction() {
        let mut h = Harness::new(400.0, 600.0);
        // 4 px of movement: egui calls it a click, which used to leave a plain dot.
        h.moved(200.0, 300.0);
        h.button(200.0, 300.0, true);
        h.moved(204.0, 301.0);
        h.button(204.0, 301.0, false);
        h.frame(vec![]);
        assert_eq!(h.strokes().len(), 1);
        let pts = &h.strokes()[0].points;
        let (first, last) = (pts[0], *pts.last().unwrap());
        assert!(
            (last.0 - first.0 - 4.0).abs() < 0.1 && (last.1 - first.1 - 1.0).abs() < 0.1,
            "{pts:?}"
        );
    }

    #[test]
    fn the_first_pixels_of_a_stroke_are_not_lost() {
        let mut h = Harness::new(400.0, 600.0);
        // Slow start: 3 px steps, the first ones inside egui's click distance.
        let path = [
            (150.0, 250.0),
            (153.0, 252.0),
            (156.0, 255.0),
            (159.0, 259.0),
            (163.0, 264.0),
            (170.0, 270.0),
            (180.0, 272.0),
        ];
        h.moved(path[0].0, path[0].1);
        h.button(path[0].0, path[0].1, true);
        for &(x, y) in &path[1..] {
            h.moved(x, y);
        }
        h.button(180.0, 272.0, false);
        h.frame(vec![]);
        let pts = &h.strokes()[0].points;
        let (ox, oy) = (pts[0].0 - path[0].0, pts[0].1 - path[0].1);
        let polyline: Vec<Pos2> = pts.iter().map(|&(x, y)| Pos2::new(x, y)).collect();
        for &(x, y) in &path {
            let p = Pos2::new(x + ox, y + oy);
            let d = polyline
                .windows(2)
                .map(|w| annotations::ink::dist_to_segment(p, w[0], w[1]))
                .fold(f32::MAX, f32::min);
            assert!(d < 0.75, "({x}, {y}) is {d} px away from the stored stroke");
        }
    }

    fn pen_events(
        phase: egui::TouchPhase,
        readings: &[(f32, f32, f32)],
        button: Option<bool>,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        for &(x, y, force) in readings {
            let pos = Pos2::new(x, y);
            events.push(Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(1),
                phase,
                pos,
                force: Some(force),
            });
            events.push(Event::PointerMoved(pos));
        }
        if let (Some(pressed), Some(&(x, y, _))) = (button, readings.last()) {
            events.push(Event::PointerButton {
                pos: Pos2::new(x, y),
                button: PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        events
    }

    fn pen_stroke(h: &mut Harness, from: f32, to: f32) {
        let n = 60;
        let reading = |i: usize| {
            let t = i as f32 / (n - 1) as f32;
            (80.0 + 240.0 * t, 250.0 + 10.0 * (t * 8.0).sin(), from + (to - from) * t)
        };
        h.frame(pen_events(egui::TouchPhase::Start, &[reading(0)], Some(true)));
        for f in 0..20 {
            let chunk: Vec<_> = (f * 3..(f + 1) * 3).map(reading).collect();
            h.frame(pen_events(egui::TouchPhase::Move, &chunk, None));
        }
        h.frame(pen_events(egui::TouchPhase::End, &[reading(n - 1)], Some(false)));
        h.frame(vec![]);
    }

    #[test]
    fn the_sketch_pen_follows_the_pressure_like_the_pdf_page() {
        let mut h = Harness::new(400.0, 600.0);
        h.ink.pressure_sensitivity = 1.0;
        pen_stroke(&mut h, 0.15, 0.9);
        let stroke = &h.strokes()[0];
        assert!(stroke.has_varying_width());
        assert_eq!(stroke.widths.len(), stroke.points.len());
        let (first, last) = (stroke.widths[0], *stroke.widths.last().unwrap());
        assert!(first < 0.7 && last > 1.6, "{first} -> {last}");
        assert!(
            h.shapes.iter().any(|s| matches!(s.shape, egui::epaint::Shape::Mesh(_))),
            "painted as a ribbon"
        );
        // The same stroke with pressure switched off is a plain line.
        let mut off = Harness::new(400.0, 600.0);
        off.ink.pressure = false;
        pen_stroke(&mut off, 0.15, 0.9);
        assert!(off.strokes()[0].widths.is_empty());
        assert!(!off.shapes.iter().any(|s| matches!(s.shape, egui::epaint::Shape::Mesh(_))));
    }

    #[test]
    fn a_mouse_in_the_sketch_draws_the_same_width_everywhere() {
        let mut h = Harness::new(400.0, 600.0);
        h.drag((80.0, 250.0), (320.0, 260.0));
        assert!(h.strokes()[0].widths.is_empty());
    }

    #[test]
    fn the_eraser_and_its_circle_scale_with_the_zoom() {
        for (zoom, ring) in [(0.5_f32, 3.5_f32), (1.0, 7.0), (2.0, 14.0)] {
            let mut h = Harness::new(400.0, 600.0);
            h.st.zoom = zoom;
            h.st.tool = SketchTool::Eraser;
            h.ink.sizing.eraser = crate::annotations::sizing::SizingMode::DocumentRelative;
            h.moved(200.0, 300.0);
            h.moved(201.0, 300.0);
            assert!(
                h.shapes.iter().any(|s| matches!(s.shape,
                    egui::epaint::Shape::Circle(ref c) if (c.radius - ring).abs() < 0.01)),
                "zoom {zoom}: the eraser circle must have radius {ring}"
            );
        }
    }

    #[test]
    fn text_keeps_its_size_relative_to_the_canvas_when_zoomed_out() {
        let ann = new_text_for_test();
        // 18 units at 25 % zoom is 4.5 px, not the 6 px floor the old code applied.
        assert!((text_font(&ann, 0.25).size - 4.5).abs() < 1e-4);
        assert!((text_font(&ann, 2.0).size - 36.0).abs() < 1e-4);
        let narrow = (text_wrap_width(&ann, 0.25), text_wrap_width(&ann, 1.0));
        assert!((narrow.0 * 4.0 - narrow.1).abs() < 1e-3, "{narrow:?}: wraps the same at any zoom");
    }

    fn new_text_for_test() -> PageAnnotation {
        PageAnnotation {
            kind: AnnotationKind::TextBox,
            color: [0, 0, 0],
            points: vec![(10.0, 10.0), (14.0, 40.0)],
            text: "x".into(),
            font_size: 18.0,
            bold: false,
            italic: false,
            stroke_width: 2.5,
            widths: Vec::new(),
            native_source: None,
        }
    }

    #[test]
    fn the_eraser_size_is_the_configured_one() {
        let mut h = Harness::new(400.0, 600.0);
        h.st.tool = SketchTool::Line;
        h.drag((100.0, 300.0), (300.0, 300.0));
        h.st.tool = SketchTool::Eraser;
        // 20 px away: out of reach with the default eraser, in reach with a big one.
        h.click(200.0, 320.0);
        assert_eq!(h.strokes().len(), 1);
        let mut ink = annotations::ink::InkPrefs::default();
        ink.eraser_px = 25.0;
        h.ink = ink;
        h.click(200.0, 320.0);
        assert!(h.strokes().is_empty());
    }

    #[test]
    fn shapes_need_a_minimum_size_and_keep_their_kind() {
        let mut h = Harness::new(400.0, 600.0);
        for (tool, kind) in [
            (SketchTool::Line, AnnotationKind::Line),
            (SketchTool::Arrow, AnnotationKind::Arrow),
            (SketchTool::Rect, AnnotationKind::Rect),
            (SketchTool::Circle, AnnotationKind::Circle),
        ] {
            h.st.tool = tool;
            h.sketches.clear();
            h.drag((120.0, 220.0), (260.0, 360.0));
            assert_eq!(h.strokes().len(), 1, "{tool:?}");
            assert_eq!(h.strokes()[0].kind, kind);
        }
        // A tap does not create a zero-size shape.
        h.sketches.clear();
        h.st.tool = SketchTool::Rect;
        h.click(200.0, 300.0);
        assert!(h.strokes().is_empty());
    }

    #[test]
    fn eraser_removes_the_touched_stroke_and_undo_brings_it_back() {
        let mut h = Harness::new(400.0, 600.0);
        h.st.tool = SketchTool::Line;
        h.drag((100.0, 300.0), (300.0, 300.0));
        h.drag((100.0, 450.0), (300.0, 450.0));
        assert_eq!(h.strokes().len(), 2);

        h.st.tool = SketchTool::Eraser;
        h.click(200.0, 300.0);
        assert_eq!(h.strokes().len(), 1, "only the touched line is erased");
        assert!(h.st.can_undo(1));

        assert!(h.st.undo(1, &mut h.sketches));
        assert_eq!(h.strokes().len(), 2);
        assert!(h.st.redo(1, &mut h.sketches));
        assert_eq!(h.strokes().len(), 1);
    }

    #[test]
    fn dragging_the_eraser_is_a_single_undo_step() {
        let mut h = Harness::new(400.0, 600.0);
        h.st.tool = SketchTool::Line;
        h.drag((100.0, 300.0), (300.0, 300.0));
        h.drag((100.0, 320.0), (300.0, 320.0));
        h.st.tool = SketchTool::Eraser;
        h.drag((200.0, 280.0), (200.0, 340.0));
        assert!(h.strokes().is_empty());
        assert!(h.st.undo(1, &mut h.sketches));
        assert_eq!(
            h.strokes().len(),
            2,
            "one undo restores everything the drag erased"
        );
    }

    #[test]
    fn a_new_text_box_is_centered_on_the_click() {
        let mut h = Harness::new(400.0, 600.0);
        // A dot with the pen at the spot tells where the click is in sketch coordinates.
        h.st.tool = SketchTool::Pen;
        h.click(120.0, 200.0);
        let dot = h.strokes()[0].points[0];
        h.st.tool = SketchTool::Text;
        h.click(120.0, 200.0);
        let tb = h.strokes().iter().find(|a| a.kind == AnnotationKind::TextBox).expect("a box").clone();
        let zoom = h.st.zoom;
        let mut height = 0.0;
        h.ctx
            .run_ui(RawInput::default(), |ui| {
                height = text_rect(ui.painter(), Pos2::ZERO, zoom, &tb).unwrap().height();
            })
            .drop_without_applying_deltas();
        assert!(height > 5.0);
        assert!((tb.points[0].0 - dot.0).abs() < 1e-3, "the left edge is at the click");
        assert!(
            (dot.1 - tb.points[0].1 - height / zoom / 2.0).abs() < 1e-2,
            "the middle of the left edge is at the click: {tb:?} {dot:?} {height}"
        );
        assert!((tb.points[1].1 - tb.points[0].1).abs() < 1e-6, "the second point keeps the same height");
    }

    #[test]
    fn text_box_is_edited_in_place_and_kept() {
        let mut h = Harness::new(400.0, 600.0);
        h.st.tool = SketchTool::Text;
        h.click(120.0, 200.0);
        assert!(
            h.st.edit.is_some(),
            "clicking with the text tool opens a box"
        );
        h.frame(vec![]);
        h.frame(vec![Event::Text("hello".into())]);
        h.frame(vec![]);
        // Switching tool and finishing the edit stores the text.
        let changed = h.st.commit_pending(&mut h.sketches);
        assert!(changed);
        assert_eq!(h.strokes().len(), 1);
        assert_eq!(h.strokes()[0].kind, AnnotationKind::TextBox);
        assert_eq!(h.strokes()[0].text, "hello");
        assert!(h.st.can_undo(1));
    }

    #[test]
    fn an_empty_text_box_leaves_no_trace() {
        let mut h = Harness::new(400.0, 600.0);
        h.st.tool = SketchTool::Text;
        h.click(120.0, 200.0);
        assert_eq!(h.strokes().len(), 1, "box exists while editing");
        let changed = h.st.commit_pending(&mut h.sketches);
        assert!(!changed);
        assert!(h.strokes().is_empty());
        assert!(!h.st.can_undo(1));
    }

    #[test]
    fn clicking_elsewhere_commits_the_text_and_starts_a_new_box() {
        let mut h = Harness::new(400.0, 600.0);
        h.st.tool = SketchTool::Text;
        h.click(120.0, 200.0);
        h.frame(vec![]);
        h.frame(vec![Event::Text("one".into())]);
        h.frame(vec![]);
        h.click(150.0, 450.0);
        h.frame(vec![]);
        h.st.commit_pending(&mut h.sketches); // closes the second, empty box
        let texts: Vec<&str> = h.strokes().iter().map(|a| a.text.as_str()).collect();
        assert_eq!(texts, vec!["one"]);
    }

    #[test]
    fn works_in_a_very_narrow_and_a_very_wide_panel() {
        for (w, hgt) in [
            (96.0_f32, 400.0_f32),
            (140.0, 300.0),
            (1600.0, 500.0),
            (1800.0, 160.0),
        ] {
            let mut h = Harness::new(w, hgt);
            let cx = w * 0.5;
            // The sheet is centered (or starts at the left edge when it is wider than the panel).
            h.st.tool = SketchTool::Pen;
            h.drag((cx - 20.0, hgt * 0.62), (cx + 20.0, hgt * 0.78));
            h.st.tool = SketchTool::Rect;
            h.drag((cx - 30.0, hgt * 0.6), (cx + 30.0, hgt * 0.85));
            assert_eq!(h.strokes().len(), 2, "drawing works in a {w}x{hgt} panel");
            for s in h.strokes() {
                assert!(s.points.iter().all(|&(x, y)| x >= 0.0 && y >= 0.0));
            }
        }
    }

    #[test]
    fn paper_is_remembered_for_new_sheets() {
        let mut h = Harness::new(400.0, 600.0);
        h.st.new_paper = BlankPageStyle::Grid;
        h.drag((150.0, 250.0), (250.0, 300.0));
        assert_eq!(h.sketches[&1].paper, BlankPageStyle::Grid);
    }

    #[test]
    fn strokes_are_in_sketch_units_and_do_not_depend_on_the_panel_size() {
        let mut spans = Vec::new();
        for w in [160.0_f32, 400.0, 1400.0] {
            let mut h = Harness::new(w, 600.0);
            h.st.tool = SketchTool::Line;
            h.drag((60.0, 200.0), (150.0, 320.0));
            let s = &h.strokes()[0];
            let (a, b) = (s.points[0], *s.points.last().unwrap());
            spans.push((b.0 - a.0, b.1 - a.1));
        }
        for (dx, dy) in spans {
            assert!(
                (dx - 90.0).abs() < 1.0 && (dy - 120.0).abs() < 1.0,
                "{dx} x {dy}"
            );
        }
    }

    #[test]
    fn zoom_changes_the_screen_size_but_not_the_stored_units() {
        let mut h = Harness::new(400.0, 600.0);
        h.st.zoom = 2.0;
        h.st.tool = SketchTool::Line;
        h.drag((60.0, 200.0), (160.0, 300.0));
        let s = &h.strokes()[0];
        let (a, b) = (s.points[0], *s.points.last().unwrap());
        assert!(
            ((b.0 - a.0) - 50.0).abs() < 1.0,
            "100 px at 200 % are 50 units"
        );
    }

    #[test]
    fn zoom_requests_are_clamped_and_keep_the_view_anchored() {
        let mut h = Harness::new(400.0, 600.0);
        for _ in 0..40 {
            h.st.zoom_request = Some(ZoomRequest::Step(1.2));
            h.frame(vec![]);
            h.frame(vec![]);
        }
        assert!((h.st.zoom - MAX_ZOOM).abs() < 1e-3);
        h.st.zoom_request = Some(ZoomRequest::Reset);
        h.frame(vec![]);
        h.frame(vec![]);
        assert!((h.st.zoom - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_canvas_grows_with_the_drawing() {
        let e = extent_of(&[]);
        assert_eq!(e, Vec2::ZERO);
        let mut h = Harness::new(300.0, 400.0);
        h.st.tool = SketchTool::Line;
        h.drag((100.0, 300.0), (250.0, 380.0));
        let ext = extent_of(h.strokes());
        assert!(ext.x > 200.0 && ext.y > 300.0);
        // Still drawable after the content grew (and scrolled areas exist).
        h.drag((100.0, 100.0), (200.0, 120.0));
        assert_eq!(h.strokes().len(), 2);
    }

    /// A line low on the canvas, so that there is something to scroll to.
    fn make_scrollable(h: &mut Harness) {
        let tool = h.st.tool;
        h.st.tool = SketchTool::Line;
        h.drag((100.0, 560.0), (240.0, 590.0));
        h.st.tool = tool;
        h.frame(vec![]);
        h.frame(vec![]);
    }

    #[test]
    fn the_hand_tool_moves_the_canvas_without_drawing() {
        let mut h = Harness::new(400.0, 600.0);
        make_scrollable(&mut h);
        let before = h.strokes().len();
        let base = h.st.scroll_offset.y;

        h.st.tool = SketchTool::Hand;
        h.drag((200.0, 400.0), (200.0, 300.0));
        h.frame(vec![]);
        h.frame(vec![]);
        assert!(
            h.st.scroll_offset.y > base + 50.0,
            "scrolled from {base} to {:?}",
            h.st.scroll_offset
        );
        assert_eq!(h.strokes().len(), before, "the hand never draws");
    }

    #[test]
    fn the_middle_button_also_moves_the_canvas() {
        let mut h = Harness::new(400.0, 600.0);
        make_scrollable(&mut h);
        let base = h.st.scroll_offset.y;
        h.moved(200.0, 400.0);
        h.frame(vec![Event::PointerButton {
            pos: Pos2::new(200.0, 400.0),
            button: PointerButton::Middle,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        for i in 1..=4 {
            h.moved(200.0, 400.0 - 25.0 * i as f32);
        }
        h.frame(vec![Event::PointerButton {
            pos: Pos2::new(200.0, 300.0),
            button: PointerButton::Middle,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        h.frame(vec![]);
        h.frame(vec![]);
        assert!(
            h.st.scroll_offset.y > base + 50.0,
            "scrolled from {base} to {:?}",
            h.st.scroll_offset
        );
        assert_eq!(
            h.strokes().len(),
            1,
            "only the line made by make_scrollable"
        );
    }

    /// Lets `seconds` pass without input.
    fn wait(h: &mut Harness, seconds: f64) {
        for _ in 0..(seconds / 0.05).ceil() as usize {
            h.frame(vec![]);
        }
    }

    #[test]
    fn the_canvas_pans_after_a_pause_following_a_stroke_near_the_edge() {
        let mut h = Harness::new(400.0, 600.0);
        h.drag((100.0, 450.0), (150.0, 580.0));
        wait(&mut h, 0.3);
        assert_eq!(h.st.scroll_offset, Vec2::ZERO, "not before the pause is over");
        wait(&mut h, 2.0);
        assert!(h.st.scroll_offset.y > 100.0, "{:?}", h.st.scroll_offset);
        assert_eq!(h.st.scroll_offset.x, 0.0);
    }

    #[test]
    fn a_new_stroke_or_the_setting_cancels_the_pan() {
        let mut h = Harness::new(400.0, 600.0);
        h.drag((100.0, 450.0), (150.0, 580.0));
        h.drag((100.0, 200.0), (150.0, 220.0));
        wait(&mut h, 2.0);
        assert_eq!(h.st.scroll_offset, Vec2::ZERO);

        h.st.auto_pan = false;
        h.drag((100.0, 450.0), (150.0, 580.0));
        wait(&mut h, 2.0);
        assert_eq!(h.st.scroll_offset, Vec2::ZERO);
    }

    #[test]
    fn a_drawn_stroke_can_be_selected_and_moved() {
        let mut h = Harness::new(400.0, 600.0);
        h.drag((100.0, 200.0), (200.0, 200.0));
        let before = h.strokes()[0].points[0];
        h.st.set_tool(SketchTool::Select);
        h.drag((150.0, 200.0), (180.0, 260.0));
        let after = h.strokes()[0].points[0];
        assert!((after.0 - before.0 - 30.0).abs() < 0.5, "{before:?} {after:?}");
        assert!((after.1 - before.1 - 60.0).abs() < 0.5, "{before:?} {after:?}");
        assert_eq!(h.strokes().len(), 1);
        assert!(h.st.undo(1, &mut h.sketches));
        assert_eq!(h.strokes()[0].points[0], before);
    }

    #[test]
    fn the_first_press_draws_unless_it_only_closes_a_menu() {
        let mut h = Harness::new(400.0, 600.0);
        // Nothing was focused before: the stroke is drawn at once.
        h.drag((100.0, 200.0), (200.0, 200.0));
        assert_eq!(h.strokes().len(), 1);
        assert!(h.st.is_in_use(), "shortcuts now act on the sketch");

        h.st.busy = true;
        h.drag((100.0, 400.0), (200.0, 400.0));
        assert_eq!(h.strokes().len(), 1);
        assert!(h.st.dismiss_popups);
    }

    #[test]
    fn a_selection_is_resized_by_dragging_its_corner_handle() {
        let mut h = Harness::new(400.0, 600.0);
        h.drag((100.0, 200.0), (200.0, 260.0));
        h.st.set_tool(SketchTool::Select);
        h.drag((150.0, 230.0), (150.0, 230.0));
        let width = |h: &Harness| {
            let points = &h.strokes()[0].points;
            points.last().unwrap().0 - points[0].0
        };
        h.button(150.0, 230.0, true);
        h.button(150.0, 230.0, false);
        let before = width(&h);
        // The bottom-right handle sits 8 px outside the stroke.
        h.drag((208.0, 268.0), (308.0, 328.0));
        assert!(width(&h) > before * 1.7, "{before} -> {}", width(&h));
        assert_eq!(h.strokes().len(), 1);
    }

    #[test]
    fn picking_the_pen_again_does_not_interrupt_the_stroke() {
        let mut h = Harness::new(400.0, 600.0);
        h.moved(100.0, 200.0);
        h.button(100.0, 200.0, true);
        h.moved(150.0, 200.0);
        h.st.set_tool(SketchTool::Pen);
        h.moved(220.0, 200.0);
        h.button(220.0, 200.0, false);
        assert_eq!(h.strokes().len(), 1);
        let points = &h.strokes()[0].points;
        let (first, last) = (points[0].0, points.last().unwrap().0);
        assert!((last - first - 120.0).abs() < 1.0, "the whole path: {first}..{last}");
    }

    #[test]
    fn another_tool_mid_stroke_saves_it_and_ends_the_gesture() {
        for tool in [SketchTool::Line, SketchTool::Eraser, SketchTool::Select] {
            let mut h = Harness::new(400.0, 600.0);
            h.moved(100.0, 200.0);
            h.button(100.0, 200.0, true);
            h.moved(150.0, 200.0);
            h.moved(200.0, 200.0);
            h.st.set_tool(tool);
            // Still held, and moving back over what was drawn.
            h.moved(150.0, 200.0);
            h.moved(300.0, 260.0);
            h.button(300.0, 260.0, false);
            assert_eq!(h.strokes().len(), 1, "{tool:?}");
            let points = &h.strokes()[0].points;
            assert!((points.last().unwrap().0 - points[0].0 - 100.0).abs() < 1.0, "{tool:?}");
            assert!(h.st.undo(1, &mut h.sketches));
            assert!(h.strokes().is_empty(), "{tool:?}: one undo step");
        }
    }

    /// Draws through `path` with the button held, then rests there long enough to snap.
    fn draw_and_rest(h: &mut Harness, path: &[(f32, f32)]) {
        h.moved(path[0].0, path[0].1);
        h.button(path[0].0, path[0].1, true);
        for w in path.windows(2) {
            for i in 1..=12 {
                let t = i as f32 / 12.0;
                h.moved(
                    w[0].0 + (w[1].0 - w[0].0) * t,
                    w[0].1 + (w[1].1 - w[0].1) * t,
                );
            }
        }
        wait(h, 0.8);
    }

    #[test]
    fn resting_snaps_a_line_that_can_still_be_aimed() {
        let mut h = Harness::new(500.0, 600.0);
        draw_and_rest(&mut h, &[(100.0, 200.0), (250.0, 204.0)]);
        // Picking the pen again must not end the line.
        h.st.set_tool(SketchTool::Pen);
        h.moved(300.0, 320.0);
        h.button(300.0, 320.0, false);
        let strokes = h.strokes();
        assert_eq!(strokes.len(), 1);
        assert_eq!(strokes[0].kind, AnnotationKind::Line);
        let (a, b) = (strokes[0].points[0], strokes[0].points[1]);
        assert!(((b.0 - a.0) - 200.0).abs() < 2.0 && ((b.1 - a.1) - 120.0).abs() < 2.0, "{a:?} {b:?}");
        assert!(h.st.undo(1, &mut h.sketches));
        assert!(h.strokes().is_empty(), "one undo step");
    }

    #[test]
    fn resting_snaps_a_rectangle_unless_the_setting_is_off() {
        let path = [
            (100.0, 150.0),
            (300.0, 153.0),
            (297.0, 250.0),
            (101.0, 247.0),
            (102.0, 154.0),
        ];
        for enabled in [true, false] {
            let mut h = Harness::new(500.0, 600.0);
            h.ink.hold_to_snap = enabled;
            draw_and_rest(&mut h, &path);
            h.button(102.0, 154.0, false);
            let strokes = h.strokes();
            assert_eq!(strokes.len(), 1);
            let expected = if enabled {
                AnnotationKind::Rect
            } else {
                AnnotationKind::Freehand
            };
            assert_eq!(strokes[0].kind, expected);
        }
    }

    #[test]
    fn a_selection_dragged_to_the_edge_scrolls_the_canvas_and_follows_the_pointer() {
        let mut h = Harness::new(400.0, 500.0);
        h.drag((100.0, 200.0), (160.0, 240.0));
        h.st.set_tool(SketchTool::Select);
        let before = h.strokes()[0].points[0];
        h.moved(130.0, 220.0);
        h.button(130.0, 220.0, true);
        h.moved(200.0, 300.0);
        wait(&mut h, 0.3);
        assert_eq!(h.st.scroll_offset, Vec2::ZERO, "still inside the view");

        h.moved(200.0, 540.0);
        wait(&mut h, 0.5);
        let scrolled = h.st.scroll_offset.y;
        assert!(scrolled > 100.0, "{scrolled}");
        // The stroke moved by the pointer's path plus what was scrolled.
        h.moved(200.0, 300.0);
        wait(&mut h, 0.3);
        let resting = h.st.scroll_offset.y;
        let moved = h.strokes()[0].points[0];
        assert!((moved.1 - before.1 - (80.0 + resting)).abs() < 1.0, "{moved:?} {resting}");
        assert!((moved.0 - before.0 - 70.0).abs() < 1.0, "{moved:?}");
        wait(&mut h, 0.5);
        assert_eq!(h.st.scroll_offset.y, resting, "back inside: stops");

        h.button(200.0, 300.0, false);
        assert!(h.st.undo(1, &mut h.sketches));
        assert_eq!(h.strokes()[0].points[0], before, "one undo step");
    }

    #[test]
    fn resizing_and_box_selecting_scroll_the_canvas_too() {
        let mut h = Harness::new(400.0, 500.0);
        h.drag((100.0, 200.0), (200.0, 300.0));
        h.st.set_tool(SketchTool::Select);
        h.drag((150.0, 250.0), (150.0, 250.0));
        h.button(150.0, 250.0, true);
        h.button(150.0, 250.0, false);
        // The bottom-right handle, dragged past the bottom edge and held there.
        h.moved(208.0, 308.0);
        h.button(208.0, 308.0, true);
        h.moved(300.0, 400.0);
        h.moved(300.0, 540.0);
        wait(&mut h, 0.3);
        let height = |h: &Harness| {
            let p = &h.strokes()[0].points;
            p.last().unwrap().1 - p[0].1
        };
        let (first_scroll, first_height) = (h.st.scroll_offset.y, height(&h));
        wait(&mut h, 0.3);
        assert!(h.st.scroll_offset.y > first_scroll && first_scroll > 0.0);
        assert!(height(&h) > first_height, "the shape keeps up with the scroll");
        h.button(300.0, 540.0, false);
        let after = h.st.scroll_offset;
        wait(&mut h, 0.3);
        assert_eq!(h.st.scroll_offset, after, "released: stops");
    }

    #[test]
    fn only_the_primary_button_draws() {
        let mut h = Harness::new(400.0, 600.0);
        h.moved(150.0, 250.0);
        h.frame(vec![Event::PointerButton {
            pos: Pos2::new(150.0, 250.0),
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        h.moved(220.0, 320.0);
        h.frame(vec![Event::PointerButton {
            pos: Pos2::new(220.0, 320.0),
            button: PointerButton::Secondary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        h.frame(vec![]);
        assert!(h.strokes().is_empty());
    }

    #[test]
    fn all_paper_styles_paint() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            let painter = ui.painter().clone();
            for style in [
                BlankPageStyle::Blank,
                BlankPageStyle::Ruled,
                BlankPageStyle::Grid,
                BlankPageStyle::Dotted,
            ] {
                let area = Rect::from_min_size(Pos2::new(5.0, 5.0), vec2(300.0, 424.0));
                paint_paper(&painter, area, area.min, 1.0, style);
                paint_paper(&painter, area, area.min, 0.3, style);
            }
        });
        out.textures_delta.clear();
    }
}
