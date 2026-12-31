//! Occlusion tapes: which are uncovered, and their Peek, cover and delete buttons.
use super::*;
use crate::annotations::{AnnotationKind, PageAnnotation};

/// A tape is known by its page and corners, never by its place in the page's list, which shifts
/// when something before it is erased.
pub(super) type TapeKey = (u32, [u32; 4]);

pub(super) fn key(page: u32, ann: &PageAnnotation) -> TapeKey {
    let (a, b) = (
        ann.points.first().copied().unwrap_or_default(),
        ann.points.last().copied().unwrap_or_default(),
    );
    (page, [a.0, a.1, b.0, b.1].map(f32::to_bits))
}

/// How far around a tape its delete button appears and stays.
const HOVER_REACH: f32 = 18.0;
const CORNER: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum TapeAction {
    Peek,
    Cover,
    Delete,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct TapeButton {
    pub key: TapeKey,
    pub action: TapeAction,
    pub rect: egui::Rect,
}

impl Lapis {
    /// The tape buttons of a page, in screen space. Delete shows only near the pointer.
    fn tape_buttons(
        &self,
        page: u32,
        page_rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) -> Vec<TapeButton> {
        let mut buttons = Vec::new();
        let tapes = self.annotations.get(&page).into_iter().flatten();
        for ann in tapes.filter(|a| a.kind == AnnotationKind::Tape && a.points.len() >= 2) {
            let at = |p: (f32, f32)| {
                page_rect.min + egui::vec2(p.0 * page_rect.width(), p.1 * page_rect.height())
            };
            let tape = egui::Rect::from_two_pos(at(ann.points[0]), at(ann.points[ann.points.len() - 1]));
            let key = key(page, ann);
            // A small button straddling a corner, outside the content, kept on the page.
            let corner = |p: egui::Pos2, dx: f32| {
                let c = p + egui::vec2(dx, -CORNER * 0.4);
                let inside = page_rect.shrink(CORNER * 0.5);
                egui::Rect::from_center_size(c.clamp(inside.min, inside.max), egui::Vec2::splat(CORNER))
            };
            let mut push = |action, rect| buttons.push(TapeButton { key, action, rect });
            // Listed first wins where buttons of a tiny tape overlap.
            if pointer.is_some_and(|p| tape.expand(HOVER_REACH).contains(p)) {
                push(TapeAction::Delete, corner(tape.left_top(), -CORNER * 0.4));
            }
            if self.revealed_tapes.contains(&key) {
                push(TapeAction::Cover, corner(tape.right_top(), CORNER * 0.4));
            } else {
                let size = if tape.width() >= 68.0 && tape.height() >= 24.0 {
                    egui::vec2(62.0, 22.0)
                } else {
                    // Only the eye, shrunk to fit a small tape.
                    egui::Vec2::splat(tape.width().min(tape.height()).clamp(12.0, 22.0))
                };
                push(TapeAction::Peek, egui::Rect::from_center_size(tape.center(), size));
            }
        }
        buttons
    }

    /// Call before anything on the page reacts to the pointer. A press on a tape button belongs
    /// to the button: no tool draws, erases or writes with it.
    pub(super) fn handle_tape_buttons(&mut self, ui: &egui::Ui, page: u32, page_rect: egui::Rect, visible: egui::Rect) {
        let (pressed, released, down, pos) = ui.input(|i| {
            let p = &i.pointer;
            (p.primary_pressed(), p.primary_released(), p.primary_down(), p.interact_pos())
        });
        let on_page = |p: egui::Pos2| visible.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id());
        if pressed
            && !self.click_guard.swallowing
            && let Some(p) = pos.filter(|&p| on_page(p))
            && let Some(button) = self
                .tape_buttons(page, page_rect, Some(p))
                .into_iter()
                .find(|b| b.rect.contains(p))
        {
            self.tape_press = Some(button);
        }
        let Some(held) = self.tape_press.filter(|b| b.key.0 == page) else {
            return;
        };
        self.click_guard.swallowing = true;
        if released || !down {
            self.tape_press = None;
            // Sliding off the button before letting go cancels, as for any button.
            if pos.is_some_and(|p| held.rect.expand(4.0).contains(p)) {
                self.press_tape_button(held);
            }
            ui.ctx().request_repaint();
        }
    }

    fn press_tape_button(&mut self, button: TapeButton) {
        match button.action {
            TapeAction::Peek => {
                self.revealed_tapes.insert(button.key);
            }
            TapeAction::Cover => {
                self.revealed_tapes.remove(&button.key);
            }
            TapeAction::Delete => {
                let page = button.key.0;
                let Some(index) = self.annotations.get(&page).and_then(|list| {
                    list.iter()
                        .position(|a| a.kind == AnnotationKind::Tape && key(page, a) == button.key)
                }) else {
                    return;
                };
                self.push_undo_snapshot(page);
                if let Some(list) = self.annotations.get_mut(&page) {
                    list.remove(index);
                }
                self.revealed_tapes.remove(&button.key);
                self.save_study_edit();
            }
        }
    }

    /// Draws the buttons over the page. Their own light fill and dark rim keep them readable on
    /// a tape of any colour, black included.
    pub(super) fn paint_tape_buttons(&self, ui: &egui::Ui, painter: &egui::Painter, page: u32, page_rect: egui::Rect) {
        let pointer = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|&p| ui.ctx().layer_id_at(p) == Some(ui.layer_id()));
        let rim = egui::Color32::from_gray(40);
        for button in self.tape_buttons(page, page_rect, pointer) {
            let hovered = pointer.is_some_and(|p| button.rect.contains(p));
            let fill = egui::Color32::from_gray(if hovered { 255 } else { 232 });
            let radius = button.rect.height() * 0.5;
            painter.rect_filled(button.rect, radius, fill);
            painter.rect_stroke(button.rect, radius, egui::Stroke::new(1.5, rim), egui::StrokeKind::Inside);
            let text = match button.action {
                TapeAction::Peek if button.rect.width() > 40.0 => "\u{e220} Peek",
                TapeAction::Peek => "\u{e220}",
                TapeAction::Cover => "\u{e224}",
                TapeAction::Delete => "\u{e4f6}",
            };
            let color = if button.action == TapeAction::Delete {
                egui::Color32::from_rgb(190, 30, 30)
            } else {
                rim
            };
            let size = (button.rect.height() * 0.6).min(12.5);
            painter.text(
                button.rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::new(size, crate::fonts::canvas()),
                color,
            );
            if hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
    }
}
