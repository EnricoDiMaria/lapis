//! Highlights and underlines that follow the page's text layer.
//!
//! One annotation is made per selected line. A highlight is the line's box (two points). A text
//! underline has three: baseline start, top start, baseline end. The first and last give the
//! visible line, the middle one the height of the PDF markup quad. A hand-drawn underline always
//! has two points.
use super::{AnnotationKind, PageAnnotation};
use crate::viewer::PageText;

/// Whether a drag starting here means the text: on a line, or within a line's height of one.
/// Farther away (a figure, a blank area) the tool draws freely.
pub(crate) fn near_text(text: &PageText, nx: f32, ny: f32) -> bool {
    text.lines.iter().any(|line| {
        let [x0, y0, x1, y1] = line.bbox;
        let reach = y1 - y0;
        nx >= x0 - reach && nx <= x1 + reach && ny >= y0 - reach && ny <= y1 + reach
    })
}

/// The marks for the characters between two caret positions, in either order.
pub(crate) fn text_markup(
    kind: AnnotationKind,
    color: [u8; 3],
    stroke_width: f32,
    text: &PageText,
    (anchor, focus): (usize, usize),
) -> Vec<PageAnnotation> {
    let (lo, hi) = (anchor.min(focus), anchor.max(focus).min(text.chars.len()));
    let mut marks = Vec::new();
    for line in &text.lines {
        let (from, to) = (line.start.max(lo), line.end.min(hi));
        if from >= to || text.chars[from..to].iter().all(|c| c.ch.is_whitespace()) {
            continue;
        }
        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
        for c in &text.chars[from..to] {
            x0 = x0.min(c.rect[0]);
            x1 = x1.max(c.rect[2]);
        }
        let (top, bottom) = (line.bbox[1], line.bbox[3]);
        let points = if kind == AnnotationKind::Underline {
            vec![(x0, bottom), (x0, top), (x1, bottom)]
        } else {
            vec![(x0, top), (x1, bottom)]
        };
        marks.push(PageAnnotation {
            kind,
            color,
            points,
            widths: Vec::new(),
            text: String::new(),
            font_size: 16.0,
            bold: false,
            italic: false,
            stroke_width,
            native_source: None,
        });
    }
    marks
}
