//! The document point at the top of the page view, kept across layout changes.
//!
//! It is re-read only when the reader moves the view. An offset that was clamped at an end, or
//! produced by re-anchoring, never replaces it, so resizing there and back returns exactly.

use super::*;
use super::navigation::zoom_scroll_offset;

#[derive(Clone, Copy, Debug)]
pub(super) struct TopAnchor {
    /// Top of the view as a fraction of the page height.
    pub(super) frac: f32,
    /// Points below the page, when the top edge is in the gap before the next one.
    pub(super) gap: f32,
}

impl TopAnchor {
    /// `within` is the offset from the top of the page's row.
    pub(super) fn capture(within: f32, page_height: f32) -> Self {
        let height = page_height.max(1.0);
        Self {
            frac: (within / height).clamp(0.0, 1.0),
            gap: (within - height).max(0.0),
        }
    }

    pub(super) fn within(self, page_height: f32) -> f32 {
        self.frac * page_height + self.gap
    }
}

/// Whether a scroll offset differs from the one the anchor stands for, which near the end of
/// the document is clamped to `max`.
pub(super) fn view_moved(actual: f32, anchored: f32, max: f32) -> bool {
    (actual - anchored.min(max).max(0.0)).abs() > 0.5
}

/// Anchor of the single and two-page views, with the layout it was read from.
#[derive(Clone, Copy, Debug)]
pub(super) struct PagedAnchor {
    page: u32,
    two_page: bool,
    top: TopAnchor,
    /// Unclamped vertical offset that `top` stands for.
    offset: f32,
    /// The scroll position and sizes actually shown in the last frame.
    pub(super) seen: egui::Vec2,
    pub(super) page_size: egui::Vec2,
    visible_w: f32,
}

impl Lapis {
    fn paged_anchor_for_view(&self) -> Option<PagedAnchor> {
        let two_page = self.view_mode == ViewMode::TwoPage;
        self.paged_anchor
            .filter(|a| a.page == self.current_page && a.two_page == two_page)
    }

    /// A resized panel changes the page size under an unchanged offset: scrolls to where the
    /// same line now is. Call before showing the area; `name` identifies it.
    pub(super) fn keep_top_line(
        &mut self,
        mut area: egui::ScrollArea,
        name: &'static str,
        page_size: egui::Vec2,
        visible_w: f32,
        zoom_changed: bool,
    ) -> egui::ScrollArea {
        if let Some(anchor) = self.paged_anchor_for_view()
            && !zoom_changed
            && (anchor.page_size - page_size).length() > 0.01
        {
            let x = zoom_scroll_offset(
                anchor.seen.x,
                visible_w * 0.5,
                anchor.visible_w,
                visible_w,
                anchor.page_size.x,
                page_size.x,
            );
            let y = anchor.top.within(page_size.y);
            self.paged_anchor = Some(PagedAnchor { offset: y, ..anchor });
            // A fresh scroll state: the old content size would pull the view back.
            self.scroll_epoch = self.scroll_epoch.wrapping_add(1);
            area = area.scroll_offset(egui::vec2(x, y));
        }
        area.id_salt((name, self.scroll_epoch))
    }

    /// Records what the area showed. The anchor itself moves only if the view did.
    pub(super) fn note_top_line<R>(
        &mut self,
        out: &egui::scroll_area::ScrollAreaOutput<R>,
        page_size: egui::Vec2,
        visible_w: f32,
        zoom_changed: bool,
    ) {
        let seen = out.state.clamped_offset();
        let max_y = (out.content_size.y - out.inner_rect.height()).max(0.0);
        let kept = self
            .paged_anchor_for_view()
            .filter(|a| !zoom_changed && !view_moved(seen.y, a.offset, max_y));
        let (top, offset) = kept.map_or_else(
            || (TopAnchor::capture(seen.y, page_size.y), seen.y),
            |a| (a.top, a.offset),
        );
        self.paged_anchor = Some(PagedAnchor {
            page: self.current_page,
            two_page: self.view_mode == ViewMode::TwoPage,
            top,
            offset,
            seen,
            page_size,
            visible_w,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_anchor_scales_with_the_page_but_not_the_gap() {
        let inside = TopAnchor::capture(250.0, 1000.0);
        assert_eq!(inside.within(600.0), 150.0);
        let gap = TopAnchor::capture(1008.0, 1000.0);
        assert_eq!(gap.within(600.0), 608.0);
    }

    #[test]
    fn a_clamped_offset_is_not_a_move() {
        assert!(!view_moved(500.0, 800.0, 500.0));
        assert!(view_moved(420.0, 800.0, 500.0));
    }
}
