//! Copy, cut, paste and delete of selected annotations, on the page or in the sketch.
use super::*;
use crate::annotations::selection::{CLIPBOARD_MARKER, Command, Mapping};
use crate::annotations::{AnnotationKind, PageAnnotation};

/// Copied annotations, with coordinates and text sizes in points so that they keep their size
/// between pages of different formats and between a page and the sketch.
pub(super) struct AnnotationClipboard {
    items: Vec<PageAnnotation>,
    /// Pictures refer to files of this document only.
    source: PathBuf,
}

/// Multiplies coordinates and text size.
fn rescale(items: &mut [PageAnnotation], points: (f32, f32), font: f32) {
    for item in items {
        for p in &mut item.points {
            *p = (p.0 * points.0, p.1 * points.1);
        }
        item.font_size *= font;
    }
}

impl Lapis {
    /// Point size of the page, and the factor from stored text size to points (page text is
    /// sized relative to a page 800 units high).
    fn page_units(&self) -> ((f32, f32), f32) {
        let (w, h) = self.page_pt;
        if w > 1.0 && h > 1.0 {
            ((w, h), h / 800.0)
        } else {
            ((595.0, 842.0), 842.0 / 800.0)
        }
    }

    /// Mapping of a page onto itself in stored units, for pasting.
    fn page_mapping(&self) -> Mapping {
        let ((w, h), _) = self.page_units();
        Mapping {
            origin: egui::Pos2::ZERO,
            scale: egui::vec2(w, h),
            px_per_pt: 1.0,
            scales_text: false,
            max: egui::vec2(1.0, 1.0),
        }
    }

    /// The radial menu's paste button offers the copied drawings.
    pub(super) fn radial_pastes_drawings(&self) -> bool {
        self.annotation_tool == AnnotationTool::Select && self.annotation_clipboard.is_some()
    }

    fn selection_tool_active(&self) -> bool {
        if self.sketch_focused() {
            self.sketch.tool == SketchTool::Select
        } else {
            self.annotation_tool == AnnotationTool::Select
        }
    }

    /// Ctrl+C, Ctrl+X, Delete and Escape on a selection. Runs before the other shortcuts and only
    /// takes the keys when there is a selection to act on.
    pub(super) fn handle_selection_keys(&mut self, ctx: &egui::Context) {
        // A selection lasts as long as its tool.
        if self.annotation_tool != AnnotationTool::Select {
            self.selection.clear();
        }
        if self.show_settings
            || self.show_command_palette
            || self.show_flashcards_modal
            || egui::Popup::is_any_open(ctx)
            || ctx.memory(|m| m.focused().is_some())
            || !self.selection_tool_active()
        {
            return;
        }
        let sketch = self.sketch_focused();
        let empty = if sketch {
            self.sketch.selection.is_empty()
        } else {
            self.selection.is_empty()
        };
        if empty {
            return;
        }
        let mut command = None;
        let mut escape = false;
        ctx.input_mut(|i| {
            i.events.retain(|event| {
                let found = match event {
                    egui::Event::Copy => Command::Copy,
                    egui::Event::Cut => Command::Cut,
                    _ => return true,
                };
                command = Some(found);
                false
            });
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
            {
                command = Some(Command::Delete);
            }
            escape = i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        });
        if escape {
            self.selection.clear();
            self.sketch.selection.clear();
        }
        if let Some(command) = command {
            self.run_selection_command(sketch, command, None);
        }
    }

    pub(super) fn run_selection_command(
        &mut self,
        sketch: bool,
        command: Command,
        at: Option<(f32, f32)>,
    ) {
        if command == Command::Paste {
            self.paste_annotations(sketch, at);
            return;
        }
        let page = if sketch {
            self.sketch.selection.page
        } else {
            self.selection.page
        };
        if command != Command::Delete {
            self.copy_selection(sketch, page);
        }
        if command == Command::Copy {
            return;
        }
        if sketch {
            let Some(sheet) = self.sketches.get_mut(&page) else {
                return;
            };
            let before = sheet.strokes.clone();
            if self.sketch.selection.remove(&mut sheet.strokes) {
                self.sketch.push_undo(page, before);
                self.save_study_edit();
            }
        } else {
            let Some(list) = self.annotations.get_mut(&page) else {
                return;
            };
            let before = list.clone();
            if self.selection.remove(list) {
                self.finish_selection_edit(page, before);
            }
        }
    }

    /// Undo, save and reset of index-based page state after the selection changed a page.
    pub(super) fn finish_selection_edit(&mut self, page: u32, before: Vec<PageAnnotation>) {
        self.record_annotation_undo(page, before);
        self.selected_textbox = None;
        self.selected_image = None;
        self.textbox_epoch = self.textbox_epoch.wrapping_add(1);
        self.revealed_tapes.retain(|&(p, _)| p != page);
        self.save_study_edit();
    }

    fn copy_selection(&mut self, sketch: bool, page: u32) {
        let (mut items, points, font) = if sketch {
            let items = self
                .sketches
                .get(&page)
                .map(|s| self.sketch.selection.selected(&s.strokes));
            (items, (1.0, 1.0), 1.0)
        } else {
            let items = self
                .annotations
                .get(&page)
                .map(|list| self.selection.selected(list));
            let (points, font) = self.page_units();
            (items, points, font)
        };
        let Some(mut items) = items.take().filter(|items| !items.is_empty()) else {
            return;
        };
        rescale(&mut items, points, font);
        self.annotation_clipboard = Some(AnnotationClipboard {
            items,
            source: self.pdf_path.clone(),
        });
        self.clipboard.set_text(CLIPBOARD_MARKER);
        self.toast_message = Some(("󰆏 Copied".into(), std::time::Instant::now()));
    }

    fn paste_annotations(&mut self, sketch: bool, at: Option<(f32, f32)>) {
        let Some(clip) = &self.annotation_clipboard else {
            return;
        };
        let mut items = clip.items.clone();
        let count = items.len();
        let same_document = clip.source == self.pdf_path;
        items.retain(|a| match a.kind {
            AnnotationKind::Image => same_document && !sketch,
            // The sketch has no text to mark and nothing to hide.
            AnnotationKind::Highlight | AnnotationKind::Underline | AnnotationKind::Tape => !sketch,
            _ => true,
        });
        if items.len() < count {
            let message = "Some items cannot be pasted here";
            self.toast_message = Some((message.into(), std::time::Instant::now()));
        }
        if items.is_empty() {
            return;
        }
        if sketch {
            let page = self.note_page;
            self.sketch.set_tool(SketchTool::Select);
            let before = self
                .sketches
                .get(&page)
                .map(|s| s.strokes.clone())
                .unwrap_or_default();
            let map = Mapping {
                origin: egui::Pos2::ZERO,
                scale: egui::vec2(1.0, 1.0),
                px_per_pt: 1.0,
                scales_text: true,
                max: egui::Vec2::INFINITY,
            };
            let at = at.or(self.sketch.pointer_at);
            self.sketch.push_undo(page, before);
            let paper = self.sketch.new_paper;
            let sheet = self
                .sketches
                .entry(page)
                .or_insert_with(|| notes::SketchPage::new(paper));
            self.sketch
                .selection
                .paste(page, &mut sheet.strokes, items, at, map);
            self.save_study_edit();
        } else {
            let ((w, h), font) = self.page_units();
            rescale(&mut items, (1.0 / w, 1.0 / h), 1.0 / font);
            // Ctrl+V lands on the page under the pointer, else on the current one.
            let hovered = self.pointer_on_page;
            let (page, at) = match (at, hovered) {
                (Some(at), _) => (self.selection.page, Some(at)),
                (None, Some((page, at))) => (page, Some(at)),
                (None, None) => (self.current_page, None),
            };
            let map = self.page_mapping();
            self.annotation_tool = AnnotationTool::Select;
            let list = self.annotations.entry(page).or_default();
            let before = list.clone();
            self.selection.paste(page, list, items, at, map);
            self.finish_selection_edit(page, before);
        }
    }

    /// Ctrl+V, while the selection tool is active and the last thing copied was a drawing.
    pub(super) fn try_paste_annotations(
        &mut self,
        ctx: &egui::Context,
        text: Option<&str>,
    ) -> bool {
        if self.annotation_clipboard.is_none()
            || !self.has_pdf()
            || ctx.memory(|m| m.focused().is_some())
            || !self.selection_tool_active()
        {
            return false;
        }
        let ours = match text {
            Some(text) => text == CLIPBOARD_MARKER,
            None => self.clipboard.get_text().as_deref() == Some(CLIPBOARD_MARKER),
        };
        if ours {
            self.paste_annotations(self.sketch_focused(), None);
        }
        ours
    }
}
