//! Annotation data and drawing tools shared by the viewer, sketchpad, and export.

pub(crate) mod cursor;
pub mod ink;
pub(crate) mod markup;
pub mod pen;
pub mod sizing;
pub(crate) mod selection;
pub(crate) mod snap;

use crate::shortcuts::ShortcutsConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum AnnotationKind {
    Highlight,
    Underline,
    Freehand,
    TextBox,
    Rect,
    Circle,
    Line,
    Arrow,
    Tape,
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageAnnotation {
    pub kind: AnnotationKind,
    pub color: [u8; 3],
    pub points: Vec<(f32, f32)>,
    /// Width of a freehand stroke at each of its points, as a factor of `stroke_width` (`1.0` is
    /// that width): a pen that follows the pressure makes it vary along the stroke. Empty means
    /// the width is the same everywhere; otherwise there is one factor per point.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub widths: Vec<f32>,
    #[serde(default)]
    pub text: String,
    #[serde(default = "default_textbox_size")]
    pub font_size: f32,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default = "default_annotation_stroke_width")]
    pub stroke_width: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) native_source: Option<NativeAnnotationSource>,
}

impl PageAnnotation {
    /// Whether the width of the stroke varies along it.
    pub fn has_varying_width(&self) -> bool {
        self.widths.len() == self.points.len() && self.widths.len() >= 2
    }

    /// The widest the stroke gets, as a factor of `stroke_width`.
    pub fn max_width_factor(&self) -> f32 {
        if self.has_varying_width() {
            self.widths.iter().copied().fold(0.0, f32::max).max(0.01)
        } else {
            1.0
        }
    }

    /// The average width of the stroke, as a factor of `stroke_width`.
    pub fn mean_width_factor(&self) -> f32 {
        if self.has_varying_width() {
            self.widths.iter().sum::<f32>() / self.widths.len() as f32
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct NativeAnnotationSource {
    pub(crate) key: String,
    pub(crate) part: usize,
    pub(crate) projection: String,
}

fn default_textbox_size() -> f32 {
    18.0
}

/// The tools the radial menu can offer, in ring order. Settings hides them by the name of the
/// tool.
pub(crate) const RADIAL_TOOLS: [(AnnotationTool, &str, &str); 11] = [
    (AnnotationTool::Cursor, "", "Cursor"),
    (AnnotationTool::Select, "", "Select"),
    (AnnotationTool::Highlight, "", "Highlight"),
    (AnnotationTool::Underline, "", "Underline"),
    (AnnotationTool::Draw, "", "Pen"),
    (AnnotationTool::Shape, "", "Shapes"),
    (AnnotationTool::TextBox, "", "Text"),
    (AnnotationTool::Tape, "", "Tape"),
    (AnnotationTool::Snip, "", "Snip"),
    (AnnotationTool::Laser, "", "Laser"),
    (AnnotationTool::Eraser, "", "Eraser"),
];
/// The same for the menu's paste button.
pub(crate) const RADIAL_PASTE: &str = "Paste";

pub const DEFAULT_ANNOTATION_STROKE_WIDTH: f32 = 2.5;
/// Thinnest and thickest stroke width that can be chosen, in points of the page. The default sits
/// a little below the middle of this range on the (logarithmic) sliders, so there is room to go
/// both thinner and thicker.
pub const MIN_STROKE_WIDTH: f32 = 0.5;
pub const MAX_STROKE_WIDTH: f32 = 18.0;

fn default_annotation_stroke_width() -> f32 {
    DEFAULT_ANNOTATION_STROKE_WIDTH
}

/// Annotation tools anchored at the bottom of the Notes panel.
#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) enum AnnotationTool {
    Cursor,
    /// Select, move and copy existing drawings.
    Select,
    Highlight,
    Underline,
    Draw,
    Shape,
    TextBox,
    Eraser,
    Tape,
    Snip,
    Laser,
}

impl AnnotationTool {
    pub(crate) fn color_slot(self) -> Option<usize> {
        match self {
            Self::Draw => Some(0),
            Self::Highlight => Some(1),
            Self::TextBox => Some(2),
            Self::Underline => Some(3),
            Self::Shape => Some(4),
            Self::Tape => Some(5),
            _ => None,
        }
    }
}

pub(crate) fn annotation_shortcut_hint(
    sc: &ShortcutsConfig,
    tool: AnnotationTool,
    label: &str,
) -> String {
    let binding = match tool {
        AnnotationTool::Cursor => &sc.select_cursor,
        AnnotationTool::Select => &sc.select_selection,
        AnnotationTool::Draw => &sc.select_pen,
        AnnotationTool::Highlight => &sc.select_highlighter,
        AnnotationTool::TextBox => &sc.select_textbox,
        AnnotationTool::Underline => &sc.select_underline,
        AnnotationTool::Eraser => &sc.select_eraser,
        AnnotationTool::Snip => &sc.select_snip,
        AnnotationTool::Tape => &sc.select_tape,
        AnnotationTool::Shape | AnnotationTool::Laser => return label.to_owned(),
    };
    binding.hint(label)
}

pub(crate) fn shape_shortcut_hint(sc: &ShortcutsConfig, shape: ShapeKind, label: &str) -> String {
    match shape {
        ShapeKind::Rect => &sc.select_rectangle,
        ShapeKind::Circle => &sc.select_circle,
        ShapeKind::Line => &sc.select_line,
        ShapeKind::Arrow => &sc.select_arrow,
    }
    .hint(label)
}

pub(crate) fn annotation_kind_color_slot(kind: AnnotationKind) -> Option<usize> {
    match kind {
        AnnotationKind::Freehand => AnnotationTool::Draw.color_slot(),
        AnnotationKind::Highlight => AnnotationTool::Highlight.color_slot(),
        AnnotationKind::TextBox => AnnotationTool::TextBox.color_slot(),
        AnnotationKind::Underline => AnnotationTool::Underline.color_slot(),
        AnnotationKind::Rect
        | AnnotationKind::Circle
        | AnnotationKind::Line
        | AnnotationKind::Arrow => AnnotationTool::Shape.color_slot(),
        AnnotationKind::Tape => AnnotationTool::Tape.color_slot(),
        AnnotationKind::Image => None,
    }
}

#[derive(Debug, Default, PartialEq, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(crate) enum ShapeKind {
    #[default]
    Rect,
    Circle,
    Line,
    Arrow,
}
pub(crate) const ANNOTATION_PALETTE: [([u8; 3], &str); 8] = [
    ([17, 24, 39], "Black"),
    ([156, 163, 175], "Gray"),
    ([255, 255, 255], "White"),
    ([250, 204, 21], "Yellow"),
    ([220, 38, 38], "Red"),
    ([22, 163, 74], "Green"),
    ([37, 99, 235], "Blue"),
    ([192, 132, 252], "Lavender"),
];
