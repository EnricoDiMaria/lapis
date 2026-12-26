//! The one place that converts between screen and document sizes.
//!
//! Tool settings hold preferred sizes and how to read them, a [`Viewport`] knows the zoom, the
//! tools convert when they create something, and the model only ever stores document units (PDF
//! points on a page, canvas units in the sketch). Renderers multiply by the zoom again.
use serde::{Deserialize, Serialize};

/// Limits of a stored stroke width, in points. Much wider than the settings sliders, because a
/// screen size divided by a high zoom is a very thin line.
pub const MIN_DOC_WIDTH: f32 = 0.05;
pub const MAX_DOC_WIDTH: f32 = 200.0;

/// How a preferred tool size is read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizingMode {
    /// Device pixels: looks the same on screen at any zoom.
    #[default]
    ScreenRelative,
    /// Points on the page: the same on paper at any zoom.
    DocumentRelative,
}

#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    /// Logical screen points per document unit.
    pub zoom: f32,
    /// Device pixels per logical screen point (display scaling).
    pub pixels_per_point: f32,
}

impl Viewport {
    /// A document length as logical screen points, for drawing.
    pub fn to_screen(self, document: f32) -> f32 {
        document * self.zoom
    }
}

/// An interaction size in device pixels.
#[derive(Debug, Clone, Copy)]
pub struct ToolSize {
    pub screen_px: f32,
}

impl ToolSize {
    pub fn to_document(self, zoom: f32, pixels_per_point: f32) -> f32 {
        let scale = zoom * pixels_per_point;
        if scale.is_finite() && scale > 0.0 {
            self.screen_px / scale
        } else {
            self.screen_px
        }
    }
}

impl SizingMode {
    /// The document size of a preferred size, in the view where it is being used.
    pub fn resolve(self, preferred: f32, view: Viewport) -> f32 {
        match self {
            Self::ScreenRelative => ToolSize {
                screen_px: preferred,
            }
            .to_document(view.zoom, view.pixels_per_point),
            Self::DocumentRelative => preferred,
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::ScreenRelative => " px",
            Self::DocumentRelative => " pt",
        }
    }
}

/// The sizing mode of each family of tools. Text is always document-relative.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SizingPrefs {
    pub pen: SizingMode,
    pub eraser: SizingMode,
    /// Lines, arrows, rectangles, circles and underlines.
    pub shapes: SizingMode,
}

impl Default for SizingPrefs {
    fn default() -> Self {
        Self {
            pen: SizingMode::ScreenRelative,
            eraser: SizingMode::ScreenRelative,
            shapes: SizingMode::DocumentRelative,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_sizes_shrink_on_the_page_as_the_view_zooms_in() {
        let view = |zoom| Viewport {
            zoom,
            pixels_per_point: 2.0,
        };
        let screen = SizingMode::ScreenRelative;
        assert_eq!(screen.resolve(8.0, view(1.0)), 4.0);
        assert_eq!(screen.resolve(8.0, view(4.0)), 1.0);
        // Back on screen it covers the same 8 device pixels.
        assert_eq!(view(4.0).to_screen(1.0) * 2.0, 8.0);
        assert_eq!(SizingMode::DocumentRelative.resolve(8.0, view(4.0)), 8.0);
    }
}
