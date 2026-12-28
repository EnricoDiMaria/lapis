//! Focus follows the pointer: the first press on a canvas always acts, unless it only closes an
//! open menu. The notes editor is the exception: it takes the keyboard with a click and keeps it
//! until a click elsewhere.
use super::*;

#[derive(Default)]
pub(super) struct ClickGuard {
    /// A menu or popup was open when this frame began.
    pub busy: bool,
    /// Set every frame by the hand-made popups (bookmarks, file menu) while they are open.
    pub popup_seen: bool,
    /// Asks those popups to close during this frame.
    pub dismiss: bool,
    dismiss_next: bool,
    /// The press in progress on the page draws nothing.
    pub swallowing: bool,
}

fn draws(tool: AnnotationTool) -> bool {
    !matches!(
        tool,
        AnnotationTool::Cursor | AnnotationTool::Select | AnnotationTool::Laser
    )
}

impl Lapis {
    /// Records the state from before this frame's input can change it.
    pub(super) fn begin_click_guard(&mut self, ctx: &egui::Context) {
        let held = ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released());
        let guard = &mut self.click_guard;
        if !held {
            guard.swallowing = false;
        }
        guard.dismiss = std::mem::take(&mut guard.dismiss_next);
        let popup = std::mem::take(&mut guard.popup_seen);
        guard.busy =
            popup || self.radial_menu_pos.is_some() || egui::Popup::is_any_open(ctx);
    }

    pub(super) fn dismiss_popups(&mut self, ctx: &egui::Context) {
        egui::Popup::close_all(ctx);
        self.radial_menu_pos = None;
        // Picked up by the hand-made popups on the next frame.
        self.click_guard.dismiss_next = true;
        ctx.request_repaint();
    }

    /// Whether the press now on this page must not draw.
    pub(super) fn swallow_page_press(&mut self, ui: &egui::Ui, page_rect: egui::Rect) -> bool {
        let pressed_at = ui.input(|i| {
            i.pointer
                .primary_pressed()
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        // A menu lying over the page is another layer: pressing it is not pressing the page.
        if let Some(pos) = pressed_at
            && page_rect.contains(pos)
            && ui.ctx().layer_id_at(pos) == Some(ui.layer_id())
            && draws(self.annotation_tool)
            && self.click_guard.busy
        {
            self.click_guard.swallowing = true;
            self.dismiss_popups(ui.ctx());
        }
        // Tool shortcuts follow the pointer from the sketch back to the page.
        if ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| {
            page_rect.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id())
        }) {
            self.sketch.clear_focus();
        }
        self.click_guard.swallowing
    }

    /// While the notes editor has the keyboard it stays on its page, so that scrolling the PDF
    /// does not take the text away from under the cursor. It catches up after a click elsewhere.
    pub(super) fn update_note_hold(&mut self, ctx: &egui::Context) {
        let id = self.note_editor_id();
        if ctx.memory(|m| m.has_focus(id)) {
            self.note_hold = true;
        } else if self.note_hold && !ctx.input(|i| i.pointer.any_down()) {
            self.note_hold = false;
            if !self.lock_note_page && self.note_page != self.current_page {
                self.note_page = self.current_page;
                self.current_note = self
                    .notes
                    .get(&self.note_page)
                    .cloned()
                    .unwrap_or_default();
            }
        }
    }

    /// Whether the notes move along when the PDF page changes.
    pub(super) fn notes_follow_page(&self) -> bool {
        !self.lock_note_page && !self.note_hold
    }
}
