//! The first press on a canvas that was not in use only dismisses menus and restores focus.
use super::*;

/// How soon after the window regains focus a press still counts as the one that focused it.
const REFOCUS_SECS: f64 = 0.25;

#[derive(Default)]
pub(super) struct ClickGuard {
    /// A menu or popup was open, a text field had the keyboard, or the window had just been
    /// focused when this frame began.
    pub busy: bool,
    /// Set every frame by the hand-made popups (bookmarks, file menu) while they are open.
    pub popup_seen: bool,
    /// Asks those popups to close during this frame.
    pub dismiss: bool,
    dismiss_next: bool,
    refocused_at: Option<f64>,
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
        let (now, refocused, held) = ctx.input(|i| {
            (
                i.time,
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::WindowFocused(true))),
                i.pointer.primary_down() || i.pointer.primary_released(),
            )
        });
        let guard = &mut self.click_guard;
        if refocused {
            guard.refocused_at = Some(now);
        }
        if !held {
            guard.swallowing = false;
        }
        guard.dismiss = std::mem::take(&mut guard.dismiss_next);
        let popup = std::mem::take(&mut guard.popup_seen);
        guard.busy = popup
            || self.radial_menu_pos.is_some()
            || egui::Popup::is_any_open(ctx)
            || ctx.text_edit_focused()
            || guard.refocused_at.is_some_and(|t| now - t < REFOCUS_SECS);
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
        {
            let other_canvas = self.sketch_focused();
            if self.click_guard.busy || other_canvas {
                self.click_guard.swallowing = true;
                self.sketch.clear_focus();
                self.dismiss_popups(ui.ctx());
            }
        }
        self.click_guard.swallowing
    }
}
