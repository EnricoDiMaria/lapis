//! Slideshows hide the pointer once it has rested, and bring it back as soon as it moves.
use super::*;

/// How long the pointer must rest.
const IDLE_SECS: f64 = 1.5;

fn flag_id() -> egui::Id {
    egui::Id::unique("idle_cursor_hidden")
}

/// Whether the pointer is hidden now; painted tool cursors check this too.
pub(crate) fn hidden(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(flag_id()).unwrap_or(false))
}

/// Widgets choose pointer shapes all through a frame, so hiding has to come after all of them.
pub(super) fn install(ctx: &egui::Context) {
    ctx.on_end_pass(
        "hide-idle-cursor",
        std::sync::Arc::new(|ui: &mut egui::Ui| {
            if hidden(ui.ctx()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
        }),
    );
}

#[derive(Default)]
pub(super) struct IdleCursor {
    position: Option<egui::Pos2>,
    active_at: f64,
}

impl Lapis {
    /// Call at the start of every frame.
    pub(super) fn update_idle_cursor(&mut self, ctx: &egui::Context) {
        let (now, position, used) = ctx.input(|i| {
            let used = i.pointer.any_down()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::PointerButton { .. }
                            | egui::Event::MouseWheel { .. }
                            | egui::Event::Touch { .. }
                    )
                });
            (i.time, i.pointer.latest_pos(), used)
        });
        let slideshow = matches!(
            self.view_mode,
            ViewMode::Slideshow | ViewMode::SlideshowWithNotes
        );
        // A menu or dialog is being read, and the laser pointer is there to be seen.
        let needed = !slideshow
            || self.annotation_tool == AnnotationTool::Laser
            || self.show_settings
            || self.show_command_palette
            || self.radial_menu_pos.is_some()
            || egui::Popup::is_any_open(ctx);
        let idle = &mut self.idle_cursor;
        if needed || used || position != idle.position {
            idle.position = position;
            idle.active_at = now;
        }
        let rested = now - idle.active_at;
        let hide = !needed && rested >= IDLE_SECS;
        ctx.data_mut(|d| d.insert_temp(flag_id(), hide));
        if !needed && !hide {
            // Nothing else may wake the app up to hide it.
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(IDLE_SECS - rested));
        }
    }
}
