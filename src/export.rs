use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use lopdf::content::{Content, Operation};
use lopdf::{Document as LoDocument, Object, ObjectId, Stream, dictionary};
use mupdf::{Colorspace, Document as MuDocument, Matrix, Page as MuPage, TextPageFlags};

use crate::annotations::{AnnotationKind, PageAnnotation};
use crate::notes::{BlankPageStyle, SketchPage, prepare_image_xobjects};
use crate::state::{ExportNotesLayout, ExportSettings};

mod markdown_layout;
mod note_font;
mod note_layouts;
use markdown_layout::{MarkdownResources, TableCell, layout_note_markdown, layout_split_markdown};
use note_font::UnicodeNoteFont;
use note_layouts::{
    NotePrintArea, add_notes_layout, add_printed_note_page, notes_header, side_note_chunks,
};

pub const CANVAS_W: f64 = 960.0;
pub const CANVAS_H: f64 = 540.0;
const MARGIN: f64 = 18.0;

#[derive(Clone, Copy)]
struct Palette {
    page_bg: (f64, f64, f64),
    panel_bg: Option<(f64, f64, f64)>, // None = stesso colore della pagina
    divider: (f64, f64, f64),
    text: (f64, f64, f64),
    muted: (f64, f64, f64),
    code_bg: (f64, f64, f64),
}

const LIGHT: Palette = Palette {
    page_bg: (1.0, 1.0, 1.0),
    panel_bg: None,
    divider: (0.88, 0.89, 0.91),
    text: (0.12, 0.13, 0.16),
    muted: (0.48, 0.50, 0.56),
    code_bg: (0.95, 0.955, 0.965),
};
const DARK: Palette = Palette {
    page_bg: (0.075, 0.082, 0.110),
    panel_bg: Some((0.105, 0.114, 0.153)),
    divider: (0.22, 0.25, 0.35),
    text: (0.86, 0.89, 0.95),
    muted: (0.60, 0.64, 0.74),
    code_bg: (0.16, 0.19, 0.28),
};

fn fill_rect(ops: &mut Vec<Operation>, x: f64, y: f64, w: f64, h: f64, c: (f64, f64, f64)) {
    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new(
        "rg",
        vec![c.0.into(), c.1.into(), c.2.into()],
    ));
    ops.push(Operation::new(
        "re",
        vec![x.into(), y.into(), w.into(), h.into()],
    ));
    ops.push(Operation::new("f", vec![]));
    ops.push(Operation::new("Q", vec![]));
}

#[derive(Clone, Copy, Default, PartialEq)]
struct SpanStyle {
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
}

#[derive(Clone)]
struct StyledSpan {
    text: String,
    style: SpanStyle,
    link: Option<Arc<str>>,
}

struct NoteLink {
    rect: [f64; 4],
    uri: Arc<str>,
}

#[derive(Clone)]
enum NoteLineKind {
    Blank,
    Rule,
    Text {
        spans: Vec<StyledSpan>,
        indent: f64,
    },
    CodeLine(f64, String),
    Table {
        cells: Vec<TableCell>,
        header: bool,
        indent: f64,
        width: f64,
        padding: f64,
    },
    /// A screenshot or a snip (`![alt](file:///...)`) drawn at `w` x `h` canvas units.
    Image {
        name: String,
        id: ObjectId,
        w: f64,
        h: f64,
        indent: f64,
        link: Option<Arc<str>>,
    },
}

#[derive(Clone)]
struct LayoutLine {
    kind: NoteLineKind,
    height: f64,
    quote_indent: Option<f64>,
    font_size: f64,
}

/// Computes exact split coordinates so notes never overflow the right edge of the 16:9 page.
pub fn compute_export_geometry(slide_width_pct: f32) -> (f64, f64, f64) {
    let slide_ratio = (slide_width_pct as f64 / 100.0).clamp(0.40, 0.80);
    let split_x = (CANVAS_W * slide_ratio).round();
    let text_x = split_x + MARGIN;
    let avail_text_w = (CANVAS_W - text_x - MARGIN).max(100.0);
    (split_x, text_x, avail_text_w)
}

/// Fallback: every page is rasterised on a fixed 16:9 canvas (used only when the source PDF
/// cannot be processed by `export_vector`).
fn export_rasterized(
    source_pdf: &Path,
    output_pdf: &Path,
    notes: &HashMap<u32, String>,
    annotations: &HashMap<u32, Vec<PageAnnotation>>,
    sketches: &HashMap<u32, SketchPage>,
    settings: &ExportSettings,
    hidden_pages: &std::collections::HashSet<u32>,
) -> Result<(), Box<dyn std::error::Error>> {
    let no_notes = HashMap::new();
    let no_anns = HashMap::new();
    let notes = if settings.content.includes_notes() {
        notes
    } else {
        &no_notes
    };
    let annotations = if settings.content.includes_annotations() {
        annotations
    } else {
        &no_anns
    };
    let src_str = source_pdf
        .to_str()
        .ok_or("Invalid UTF-8 path for source PDF")?;
    let mu_doc = MuDocument::open(src_str)?;
    let total_pages = mu_doc.page_count()?.max(1) as u32;

    let mut pdf = LoDocument::with_version("1.5");
    let pages_id = pdf.new_object_id();

    // Standard monospace fonts for the WinAnsi range; other characters use the embedded font.
    let font_regular_id = embed_monospace_font(&mut pdf, "JetBrainsMono-Regular")?;
    let font_bold_id = embed_monospace_font(&mut pdf, "JetBrainsMono-Bold")?;
    let font_italic_id = embed_monospace_font(&mut pdf, "JetBrainsMono-Italic")?;

    let unicode =
        UnicodeNoteFont::new(&mut pdf, settings.content.includes_notes().then_some(notes));
    let source_dir = source_pdf.parent().unwrap_or_else(|| Path::new("."));
    let (split_x, text_x, avail_text_w) = compute_export_geometry(settings.slide_width_pct);
    // Base font size 20.0 maps to 13.0pt PDF body size so 12..32pt scales smoothly
    let font_scale = (settings.base_font_size as f64 / 20.0).clamp(0.60, 1.65);

    let mut page_ids: Vec<ObjectId> = Vec::new();
    let media_dir = crate::audio::AudioDocIndex::media_dir_for_pdf(source_pdf).join("screenshots");
    let mut img_cache = std::collections::HashMap::new();
    for p_num in 1..=total_pages {
        if hidden_pages.contains(&p_num) {
            continue;
        }
        let mu_page = mu_doc.load_page((p_num - 1) as i32)?;
        let raw_note = notes.get(&p_num).map(String::as_str).unwrap_or("");
        let has_note = !raw_note.trim().is_empty() && settings.notes_layout.is_side_by_side();
        let pal = if !raw_note.trim().is_empty() {
            LIGHT
        } else {
            DARK
        };
        let page_anns = annotations.get(&p_num).map(|v| v.as_slice()).unwrap_or(&[]);
        let textboxes = page_textboxes(page_anns);

        let prepared = prepare_image_xobjects(&mut pdf, page_anns, &media_dir, &mut img_cache);
        // Render slide to RGB pixmap at crisp 2.0x scale and compress into an Image XObject
        let (img_id, pix_w, pix_h) = render_slide_xobject(&mut pdf, &mu_page, 2.0)?;

        if !has_note {
            let avail_w = CANVAS_W - (MARGIN * 2.0); // Oppure CANVAS_W puro se vuoi zero margini
            let avail_h = CANVAS_H - (MARGIN * 2.0); // Oppure CANVAS_H puro
            let (sx, sy, sw, sh) =
                fit_rect_in_box(0.0, 0.0, CANVAS_W, CANVAS_H, avail_w, avail_h, pix_w, pix_h);

            let mut ops = Vec::new();
            draw_background(&mut ops, false, split_x, &pal);
            draw_slide_xobject(&mut ops, sx, sy, sw, sh);
            append_selectable_pdf_text_ops(&mut ops, &mu_page, sx, sy, sw, sh);
            draw_pdf_annotations(
                &mut ops,
                page_anns,
                &prepared.names,
                sx,
                sy,
                sw,
                sh,
                sw / (pix_w / 2.0),
            );

            let page_id = add_export_page(
                &mut pdf,
                pages_id,
                img_id,
                font_regular_id,
                font_bold_id,
                font_italic_id,
                ops,
            )?;
            prepared.register_on(&mut pdf, page_id);
            register_fitted_textboxes(&mut pdf, page_id, &textboxes, sx, sy, sw, sh)?;
            page_ids.push(page_id);
            if !raw_note.trim().is_empty() {
                let geo = page_geo(&pdf, page_id).ok_or("invalid raster page size")?;
                page_ids.extend(add_notes_layout(
                    &mut pdf,
                    page_id,
                    &geo,
                    (font_regular_id, font_bold_id, font_italic_id),
                    p_num,
                    raw_note,
                    settings.notes_layout,
                    font_scale,
                    &mut img_cache,
                    source_dir,
                    &unicode,
                )?);
            }
        } else {
            // Side-by-side 16:9 split layout: Slide on the left, paginated Markdown notes on the right
            let left_box_w = (split_x - MARGIN * 2.0).max(120.0);
            let left_box_h = CANVAS_H - MARGIN * 2.0;
            let (sx, sy, sw, sh) = fit_rect_in_box(
                0.0, 0.0, split_x, CANVAS_H, left_box_w, left_box_h, pix_w, pix_h,
            );

            let area = NotePrintArea::new(CANVAS_W, CANVAS_H);
            let overflow = (settings.notes_layout
                == ExportNotesLayout::SideBySideNotesOnlyOverflow)
                .then_some(&area);
            let (note_chunks, overflow_chunks) = side_note_chunks(
                raw_note,
                avail_text_w,
                overflow,
                font_scale,
                &mut MarkdownResources {
                    pdf: &mut pdf,
                    images: &mut img_cache,
                    source_dir,
                    font: &unicode,
                },
            );
            let side_parts = note_chunks.len();
            let total_parts = side_parts + overflow_chunks.len();

            for (part_idx, chunk) in note_chunks.into_iter().enumerate() {
                let chunk_lines = chunk.clone();
                let mut ops = Vec::new();
                draw_background(&mut ops, true, split_x, &pal);
                draw_slide_xobject(&mut ops, sx, sy, sw, sh);
                ops.push(Operation::new("q", vec![]));
                ops.push(Operation::new(
                    "RG",
                    vec![
                        pal.divider.0.into(),
                        pal.divider.1.into(),
                        pal.divider.2.into(),
                    ],
                ));
                ops.push(Operation::new("w", vec![0.6.into()]));
                ops.push(Operation::new(
                    "re",
                    vec![sx.into(), sy.into(), sw.into(), sh.into()],
                ));
                ops.push(Operation::new("S", vec![]));
                ops.push(Operation::new("Q", vec![]));
                append_selectable_pdf_text_ops(&mut ops, &mu_page, sx, sy, sw, sh);
                draw_pdf_annotations(
                    &mut ops,
                    page_anns,
                    &prepared.names,
                    sx,
                    sy,
                    sw,
                    sh,
                    sw / (pix_w / 2.0),
                );

                let mut cur_y = notes_header(
                    &mut ops,
                    p_num,
                    part_idx + 1,
                    total_parts,
                    text_x,
                    CANVAS_H - MARGIN,
                    avail_text_w,
                );
                let mut links = Vec::new();
                for line in chunk {
                    cur_y -= line.font_size;
                    render_layout_line(
                        &mut ops,
                        &line,
                        text_x,
                        cur_y,
                        avail_text_w,
                        &pal,
                        &mut links,
                        &unicode,
                    );
                    cur_y -= line.height - line.font_size;
                }

                let page_id = add_export_page(
                    &mut pdf,
                    pages_id,
                    img_id,
                    font_regular_id,
                    font_bold_id,
                    font_italic_id,
                    ops,
                )?;
                prepared.register_on(&mut pdf, page_id);
                register_fitted_textboxes(&mut pdf, page_id, &textboxes, sx, sy, sw, sh)?;
                register_line_images(&mut pdf, page_id, &chunk_lines);
                if let Some(font) = unicode.id {
                    pdf.get_dictionary_mut(page_id)?
                        .get_mut(b"Resources")?
                        .as_dict_mut()?
                        .get_mut(b"Font")?
                        .as_dict_mut()?
                        .set("F4", font);
                }
                note_layouts::register_note_links(
                    &mut pdf,
                    page_id,
                    links,
                    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                )?;
                page_ids.push(page_id);
            }
            for (i, chunk) in overflow_chunks.iter().enumerate() {
                page_ids.push(add_printed_note_page(
                    &mut pdf,
                    pages_id,
                    &area,
                    (font_regular_id, font_bold_id, font_italic_id),
                    p_num,
                    side_parts + i + 1,
                    total_parts,
                    chunk,
                    &unicode,
                )?);
            }
        }

        // The fallback layout is fixed, so a sketch always gets a page of its own.
        if settings.content.includes_notes()
            && let Some(sk) = sketches.get(&p_num).and_then(prepare_sketch)
        {
            let ops = sketch_page_ops(&sk, CANVAS_W, CANVAS_H, p_num, total_pages);
            let page_id = add_export_page(
                &mut pdf,
                pages_id,
                img_id,
                font_regular_id,
                font_bold_id,
                font_italic_id,
                ops,
            )?;
            page_ids.push(page_id);
        }
    }

    let kids: Vec<Object> = page_ids.iter().copied().map(Object::Reference).collect();
    pdf.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => page_ids.len() as i64,
        }),
    );

    let catalog_id = pdf.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    pdf.trailer.set("Root", catalog_id);
    pdf.compress();
    pdf.save(output_pdf)?;

    Ok(())
}

fn embed_monospace_font(
    pdf: &mut LoDocument,
    base_name: &str,
) -> Result<ObjectId, Box<dyn std::error::Error>> {
    // Standard Courier / WinAnsi metrics ensure 100% compatibility and crisp monospace kerning
    let ps_font = if base_name.contains("Bold") {
        "Courier-Bold"
    } else if base_name.contains("Italic") {
        "Courier-Oblique"
    } else {
        "Courier"
    };

    let font_id = pdf.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => ps_font,
        "Encoding" => "WinAnsiEncoding",
    });
    Ok(font_id)
}

fn render_slide_xobject(
    pdf: &mut LoDocument,
    page: &MuPage,
    scale: f32,
) -> Result<(ObjectId, f64, f64), Box<dyn std::error::Error>> {
    let pix = page.to_pixmap(
        &Matrix::new_scale(scale, scale),
        &Colorspace::device_rgb(),
        false,
        false,
    )?;
    let w = pix.width() as usize;
    let h = pix.height() as usize;
    let samples = pix.samples();

    // MuPDF RGB pixmap might have stride padding; pack tight 3-byte RGB rows
    let stride = pix.stride() as usize;
    let mut rgb_tight = Vec::with_capacity(w * h * 3);
    for row in 0..h {
        let start = row * stride;
        let end = start + w * 3;
        if end <= samples.len() {
            rgb_tight.extend_from_slice(&samples[start..end]);
        }
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&rgb_tight)?;
    let compressed = encoder.finish()?;

    let img_dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => w as i64,
        "Height" => h as i64,
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
        "Filter" => "FlateDecode",
    };

    let img_id = pdf.add_object(Stream::new(img_dict, compressed));
    Ok((img_id, w as f64, h as f64))
}

fn fit_rect_in_box(
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    max_w: f64,
    max_h: f64,
    img_w: f64,
    img_h: f64,
) -> (f64, f64, f64, f64) {
    let ar = (img_w / img_h.max(1.0)).max(0.1);
    let mut w = max_w;
    let mut h = w / ar;
    if h > max_h {
        h = max_h;
        w = h * ar;
    }
    let sx = box_x + (box_w - w) * 0.5;
    let sy = box_y + (box_h - h) * 0.5;
    (sx, sy, w, h)
}

fn draw_background(ops: &mut Vec<Operation>, split: bool, split_x: f64, pal: &Palette) {
    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new(
        "rg",
        vec![
            pal.page_bg.0.into(),
            pal.page_bg.1.into(),
            pal.page_bg.2.into(),
        ],
    ));
    ops.push(Operation::new(
        "re",
        vec![0.into(), 0.into(), CANVAS_W.into(), CANVAS_H.into()],
    ));
    ops.push(Operation::new("f", vec![]));

    if split {
        if let Some(pbg) = pal.panel_bg {
            ops.push(Operation::new(
                "rg",
                vec![pbg.0.into(), pbg.1.into(), pbg.2.into()],
            ));
            ops.push(Operation::new(
                "re",
                vec![
                    split_x.into(),
                    0.into(),
                    (CANVAS_W - split_x).into(),
                    CANVAS_H.into(),
                ],
            ));
            ops.push(Operation::new("f", vec![]));
        }

        // Vertical separator line at `split_x`
        ops.push(Operation::new(
            "RG",
            vec![
                pal.divider.0.into(),
                pal.divider.1.into(),
                pal.divider.2.into(),
            ],
        ));
        ops.push(Operation::new("w", vec![0.6.into()]));
        ops.push(Operation::new("m", vec![split_x.into(), 24.0.into()]));
        ops.push(Operation::new(
            "l",
            vec![split_x.into(), (CANVAS_H - 24.0).into()],
        ));
        ops.push(Operation::new("S", vec![]));
    }
    ops.push(Operation::new("Q", vec![]));
}

fn draw_slide_xobject(ops: &mut Vec<Operation>, sx: f64, sy: f64, sw: f64, sh: f64) {
    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new(
        "cm",
        vec![
            sw.into(),
            0.into(),
            0.into(),
            sh.into(),
            sx.into(),
            sy.into(),
        ],
    ));
    ops.push(Operation::new("Do", vec![Object::Name(b"Im0".to_vec())]));
    ops.push(Operation::new("Q", vec![]));
}

/// Injects an invisible (`3 Tr`) selectable and searchable text layer over the slide rect
/// so exported PDFs preserve 100% of the original PDF's selectable text!
fn append_selectable_pdf_text_ops(
    ops: &mut Vec<Operation>,
    page: &MuPage,
    slide_x: f64,
    slide_y: f64,
    slide_w: f64,
    slide_h: f64,
) {
    let Ok(bounds) = page.bounds() else { return };
    let pw = (bounds.x1 - bounds.x0) as f64;
    let ph = (bounds.y1 - bounds.y0) as f64;
    if pw <= 0.0 || ph <= 0.0 {
        return;
    }
    let Ok(tp) = page.to_text_page(TextPageFlags::empty()) else {
        return;
    };

    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new("Tr", vec![Object::Integer(3)])); // 3 = Invisible selectable text

    for block in tp.blocks() {
        for line in block.lines() {
            let mut line_str = String::new();
            let mut first_quad = None;
            let mut last_quad = None;

            for ch in line.chars() {
                if let Some(c) = ch.char() {
                    if first_quad.is_none() {
                        first_quad = Some(ch.quad());
                    }
                    last_quad = Some(ch.quad());
                    line_str.push(c);
                }
            }

            let trimmed = line_str.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let (Some(fq), Some(lq)) = (first_quad, last_quad) {
                let nx = ((fq.ll.x - bounds.x0) as f64 / pw).clamp(0.0, 1.0);
                let ny = ((fq.ll.y - bounds.y0) as f64 / ph).clamp(0.0, 1.0);
                let span_w_norm = (((lq.lr.x - fq.ll.x).abs() as f64) / pw).clamp(0.005, 1.0);
                let char_h_pt =
                    (((fq.ll.y - fq.ul.y).abs() as f64 / ph) * slide_h).clamp(5.0, 42.0);

                let pdf_x = slide_x + nx * slide_w;
                let pdf_y = slide_y + (1.0 - ny) * slide_h;

                let win_bytes = encode_winansi_lossy(trimmed);
                if win_bytes.is_empty() {
                    continue;
                }

                // Adjust horizontal scaling (`Tz`) so the invisible Courier span matches the exact width of the PDF line
                let natural_w = (win_bytes.len() as f64) * char_h_pt * 0.60;
                let target_w = span_w_norm * slide_w;
                let h_scale = if natural_w > 1.0 {
                    ((target_w / natural_w) * 100.0).clamp(40.0, 220.0)
                } else {
                    100.0
                };

                ops.push(Operation::new(
                    "Tf",
                    vec![Object::Name(b"F1".to_vec()), (char_h_pt as f32).into()],
                ));
                ops.push(Operation::new("Tz", vec![(h_scale as f32).into()]));
                ops.push(Operation::new(
                    "Tm",
                    vec![
                        1.0.into(),
                        0.0.into(),
                        0.0.into(),
                        1.0.into(),
                        (pdf_x as f32).into(),
                        (pdf_y as f32).into(),
                    ],
                ));
                ops.push(Operation::new(
                    "Tj",
                    vec![Object::string_literal(win_bytes)],
                ));
            }
        }
    }

    ops.push(Operation::new("ET", vec![]));
    ops.push(Operation::new("Q", vec![]));
}

fn draw_pdf_annotations(
    ops: &mut Vec<Operation>,
    anns: &[PageAnnotation],
    images: &std::collections::HashMap<String, String>,
    sx: f64,
    sy: f64,
    sw: f64,
    sh: f64,
    k: f64,
) {
    draw_pdf_annotations_scaled(ops, anns, images, sx, sy, sw, sh, k, None);
}

/// Sketches supply a text scale for their drawn labels. Page textboxes are PDF annotations.
fn draw_pdf_annotations_scaled(
    ops: &mut Vec<Operation>,
    anns: &[PageAnnotation],
    images: &std::collections::HashMap<String, String>,
    sx: f64,
    sy: f64,
    sw: f64,
    sh: f64,
    k: f64,
    text_unit: Option<f64>,
) {
    if anns.is_empty() {
        return;
    }

    let to_pdf = |(nx, ny): (f32, f32)| -> (f64, f64) {
        (sx + (nx as f64) * sw, sy + (1.0 - (ny as f64)) * sh)
    };

    // Screenshots go first, like on screen, so that text boxes and ink always end up above them.
    let images_first = anns
        .iter()
        .filter(|a| a.kind == AnnotationKind::Image)
        .chain(anns.iter().filter(|a| a.kind != AnnotationKind::Image));
    for ann in images_first {
        let r = (ann.color[0] as f64) / 255.0;
        let g = (ann.color[1] as f64) / 255.0;
        let b = (ann.color[2] as f64) / 255.0;
        // Pen/shape width: the width chosen in the app, scaled with the slide (k = 1 on original pages).
        let lw = (ann.stroke_width as f64 * k).max(0.05);
        match ann.kind {
            AnnotationKind::Highlight => {
                if ann.points.len() >= 2 {
                    let (x1, y1) = to_pdf(ann.points[0]);
                    let (x2, y2) = to_pdf(*ann.points.last().unwrap());
                    let rx = x1.min(x2);
                    let ry = y1.min(y2);
                    let rw = (x2 - x1).abs().max(2.0 * k);
                    let rh = (y2 - y1).abs().max(4.0 * k);
                    // Semi-transparent fill, like on screen.
                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new("gs", vec![Object::Name(b"GsHl".to_vec())]));
                    ops.push(Operation::new("rg", vec![r.into(), g.into(), b.into()]));
                    ops.push(Operation::new(
                        "re",
                        vec![rx.into(), ry.into(), rw.into(), rh.into()],
                    ));
                    ops.push(Operation::new("f", vec![]));
                    ops.push(Operation::new("Q", vec![]));
                }
            }
            AnnotationKind::Underline => {
                if ann.points.len() >= 2 {
                    let (x1, y1) = to_pdf(ann.points[0]);
                    let (x2, _) = to_pdf(*ann.points.last().unwrap());
                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new("RG", vec![r.into(), g.into(), b.into()]));
                    ops.push(Operation::new("w", vec![lw.into()]));
                    ops.push(Operation::new("J", vec![1.into()]));
                    ops.push(Operation::new("j", vec![1.into()]));
                    ops.push(Operation::new("m", vec![x1.into(), y1.into()]));
                    ops.push(Operation::new("l", vec![x2.into(), y1.into()]));
                    ops.push(Operation::new("S", vec![]));
                    ops.push(Operation::new("Q", vec![]));
                }
            }
            AnnotationKind::Freehand => {
                if ann.points.len() >= 2 {
                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new("RG", vec![r.into(), g.into(), b.into()]));
                    ops.push(Operation::new("w", vec![lw.into()]));
                    ops.push(Operation::new("J", vec![1.into()]));
                    ops.push(Operation::new("j", vec![1.into()]));
                    if ann.has_varying_width() {
                        // A stroke whose width follows the pressure: one segment per pair of
                        // points, each as wide as the stroke is there. The round caps and joins
                        // hide the seams between segments, and a dot is a zero-length segment.
                        let base = ann.stroke_width as f64 * k;
                        for (i, pair) in ann.points.windows(2).enumerate() {
                            let factor = (ann.widths[i] + ann.widths[i + 1]) as f64 * 0.5;
                            let (x0, y0) = to_pdf(pair[0]);
                            let (x1, y1) = to_pdf(pair[1]);
                            ops.push(Operation::new("w", vec![(base * factor).max(0.4).into()]));
                            ops.push(Operation::new("m", vec![x0.into(), y0.into()]));
                            ops.push(Operation::new("l", vec![x1.into(), y1.into()]));
                            ops.push(Operation::new("S", vec![]));
                        }
                    } else {
                        let (x0, y0) = to_pdf(ann.points[0]);
                        ops.push(Operation::new("m", vec![x0.into(), y0.into()]));
                        for &pt in &ann.points[1..] {
                            let (px, py) = to_pdf(pt);
                            ops.push(Operation::new("l", vec![px.into(), py.into()]));
                        }
                        ops.push(Operation::new("S", vec![]));
                    }
                    ops.push(Operation::new("Q", vec![]));
                }
            }
            AnnotationKind::Rect => {
                if ann.points.len() >= 2 {
                    let (x1, y1) = to_pdf(ann.points[0]);
                    let (x2, y2) = to_pdf(*ann.points.last().unwrap());
                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new("RG", vec![r.into(), g.into(), b.into()]));
                    ops.push(Operation::new("w", vec![lw.into()]));
                    ops.push(Operation::new("J", vec![1.into()]));
                    ops.push(Operation::new("j", vec![1.into()]));
                    ops.push(Operation::new(
                        "re",
                        vec![
                            x1.min(x2).into(),
                            y1.min(y2).into(),
                            (x2 - x1).abs().into(),
                            (y2 - y1).abs().into(),
                        ],
                    ));
                    ops.push(Operation::new("S", vec![]));
                    ops.push(Operation::new("Q", vec![]));
                }
            }
            AnnotationKind::Circle => {
                if ann.points.len() >= 2 {
                    let (x1, y1) = to_pdf(ann.points[0]);
                    let (x2, y2) = to_pdf(*ann.points.last().unwrap());
                    let cx = (x1 + x2) * 0.5;
                    let cy = (y1 + y2) * 0.5;
                    let rad = (x2 - x1).abs().min((y2 - y1).abs()) * 0.5;
                    let k = 0.5522847498;
                    let ox = rad * k;
                    let oy = rad * k;

                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new("RG", vec![r.into(), g.into(), b.into()]));
                    ops.push(Operation::new("w", vec![lw.into()]));
                    ops.push(Operation::new("J", vec![1.into()]));
                    ops.push(Operation::new("j", vec![1.into()]));
                    ops.push(Operation::new("m", vec![(cx + rad).into(), cy.into()]));
                    ops.push(Operation::new(
                        "c",
                        vec![
                            (cx + rad).into(),
                            (cy + oy).into(),
                            (cx + ox).into(),
                            (cy + rad).into(),
                            cx.into(),
                            (cy + rad).into(),
                        ],
                    ));
                    ops.push(Operation::new(
                        "c",
                        vec![
                            (cx - ox).into(),
                            (cy + rad).into(),
                            (cx - rad).into(),
                            (cy + oy).into(),
                            (cx - rad).into(),
                            cy.into(),
                        ],
                    ));
                    ops.push(Operation::new(
                        "c",
                        vec![
                            (cx - rad).into(),
                            (cy - oy).into(),
                            (cx - ox).into(),
                            (cy - rad).into(),
                            cx.into(),
                            (cy - rad).into(),
                        ],
                    ));
                    ops.push(Operation::new(
                        "c",
                        vec![
                            (cx + ox).into(),
                            (cy - rad).into(),
                            (cx + rad).into(),
                            (cy - oy).into(),
                            (cx + rad).into(),
                            cy.into(),
                        ],
                    ));
                    ops.push(Operation::new("S", vec![]));
                    ops.push(Operation::new("Q", vec![]));
                }
            }
            AnnotationKind::Line | AnnotationKind::Arrow => {
                if ann.points.len() >= 2 {
                    let (x1, y1) = to_pdf(ann.points[0]);
                    let (x2, y2) = to_pdf(*ann.points.last().unwrap());
                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new("RG", vec![r.into(), g.into(), b.into()]));
                    ops.push(Operation::new("w", vec![lw.into()]));
                    ops.push(Operation::new("J", vec![1.into()]));
                    ops.push(Operation::new("j", vec![1.into()]));
                    ops.push(Operation::new("m", vec![x1.into(), y1.into()]));
                    ops.push(Operation::new("l", vec![x2.into(), y2.into()]));

                    if ann.kind == AnnotationKind::Arrow {
                        let dx = x2 - x1;
                        let dy = y2 - y1;
                        let len = (dx * dx + dy * dy).sqrt();
                        if len > 4.0 {
                            let ux = dx / len;
                            let uy = dy / len;
                            let px = -uy;
                            let py = ux;
                            let hl = (lw * 4.2).clamp(9.0 * k, 18.0 * k);
                            let w1x = x2 - ux * hl + px * (hl * 0.55);
                            let w1y = y2 - uy * hl + py * (hl * 0.55);
                            let w2x = x2 - ux * hl - px * (hl * 0.55);
                            let w2y = y2 - uy * hl - py * (hl * 0.55);
                            ops.push(Operation::new("m", vec![x2.into(), y2.into()]));
                            ops.push(Operation::new("l", vec![w1x.into(), w1y.into()]));
                            ops.push(Operation::new("m", vec![x2.into(), y2.into()]));
                            ops.push(Operation::new("l", vec![w2x.into(), w2y.into()]));
                        }
                    }
                    ops.push(Operation::new("S", vec![]));
                    ops.push(Operation::new("Q", vec![]));
                }
            }

            AnnotationKind::TextBox => {
                let Some(text_unit) = text_unit else {
                    continue;
                };
                if let Some(&pt) = ann.points.first() {
                    let (bg_mode, clean_text) =
                        if let Some(rest) = ann.text.strip_prefix('\u{200B}') {
                            (1u8, rest)
                        } else if let Some(rest) = ann.text.strip_prefix('\u{200C}') {
                            (2u8, rest)
                        } else {
                            (0u8, ann.text.as_str())
                        };
                    if clean_text.trim().is_empty() {
                        continue;
                    }

                    let (tx, ty_top) = to_pdf(pt);
                    let right_x = ann
                        .points
                        .get(1)
                        .map(|&p| to_pdf(p).0)
                        .unwrap_or(tx + sw * 0.30);
                    let box_w = (right_x - tx).max(20.0);

                    let pdf_sz = ((ann.font_size as f64) * text_unit).clamp(1.0, 200.0);
                    let pad = (pdf_sz * 0.35).round().clamp(2.0, 64.0);
                    let avail = (box_w - 2.0 * pad).max(10.0);
                    let line_step = pdf_sz * 1.2;
                    let base_style = SpanStyle {
                        bold: ann.bold,
                        italic: ann.italic,
                        ..SpanStyle::default()
                    };

                    // 1. Pre-calcola le righe wrappate tenendo traccia di __ (underline) e ~~ (strike)
                    // Usiamo due flag temporanei codificati dentro un prefisso invisibile dello span
                    // così `wrap_styled_spans` spezza le parole correttamente senza cambiare struct!
                    let mut all_wrapped_lines: Vec<Vec<(StyledSpan, bool, bool)>> = Vec::new();
                    let mut u_on = false;
                    let mut s_on = false;
                    let mut max_line_w: f64 = 0.0;

                    for raw_line in clean_text.split('\n') {
                        let line_str = if let Some(rest) = raw_line.strip_prefix("- ") {
                            format!("• {rest}")
                        } else {
                            raw_line.to_string()
                        };

                        // Spezza la riga sui token __ e ~~
                        let mut segs: Vec<(String, bool, bool)> = Vec::new();
                        let bytes = line_str.as_bytes();
                        let mut i = 0;
                        let mut cur = String::new();
                        while i < bytes.len() {
                            if i + 1 < bytes.len() && bytes[i] == b'_' && bytes[i + 1] == b'_' {
                                if !cur.is_empty() {
                                    segs.push((std::mem::take(&mut cur), u_on, s_on));
                                }
                                u_on = !u_on;
                                i += 2;
                            } else if i + 1 < bytes.len()
                                && bytes[i] == b'~'
                                && bytes[i + 1] == b'~'
                            {
                                if !cur.is_empty() {
                                    segs.push((std::mem::take(&mut cur), u_on, s_on));
                                }
                                s_on = !s_on;
                                i += 2;
                            } else if let Some(ch) = line_str[i..].chars().next() {
                                cur.push(ch);
                                i += ch.len_utf8();
                            } else {
                                break;
                            }
                        }
                        if !cur.is_empty() || segs.is_empty() {
                            segs.push((cur, u_on, s_on));
                        }

                        // Passiamo ogni segmento a wrap_styled_spans codificando (u, s) in style.code / bold
                        // oppure wrappando gli StyledSpan e mappando (u, s)
                        let spans: Vec<StyledSpan> = segs
                            .iter()
                            .map(|(t, u, s)| StyledSpan {
                                // Prefisso di 1 char invisibile di controllo per trasportare u/s attraverso wrap_styled_spans
                                text: match (*u, *s) {
                                    (false, false) => t.clone(),
                                    (true, false) => format!("\u{200C}{t}"),
                                    (false, true) => format!("\u{200D}{t}"),
                                    (true, true) => format!("\u{2060}{t}"),
                                },
                                style: base_style,
                                link: None,
                            })
                            .collect();

                        let mut cur_u = segs.first().is_some_and(|x| x.1);
                        let mut cur_s = segs.first().is_some_and(|x| x.2);

                        for wrapped in wrap_styled_spans(&spans, avail, pdf_sz) {
                            let mut row: Vec<(StyledSpan, bool, bool)> = Vec::new();
                            let mut row_chars = 0usize;
                            for mut sp in wrapped {
                                if let Some(rest) = sp.text.strip_prefix('\u{200C}') {
                                    cur_u = true;
                                    cur_s = false;
                                    sp.text = rest.to_string();
                                } else if let Some(rest) = sp.text.strip_prefix('\u{200D}') {
                                    cur_u = false;
                                    cur_s = true;
                                    sp.text = rest.to_string();
                                } else if let Some(rest) = sp.text.strip_prefix('\u{2060}') {
                                    cur_u = true;
                                    cur_s = true;
                                    sp.text = rest.to_string();
                                }
                                row_chars += sp.text.chars().count();
                                row.push((sp, cur_u, cur_s));
                            }
                            max_line_w = max_line_w.max((row_chars as f64) * pdf_sz * 0.60);
                            all_wrapped_lines.push(row);
                        }
                    }

                    // 2. Sfondo (se attivo con il pulsante Bg)
                    if bg_mode != 0 {
                        let (br, bg_c, bb) = if bg_mode == 1 {
                            (0.16, 0.17, 0.20) // grigetto scuro
                        } else {
                            (0.95, 0.95, 0.97) // chiaro
                        };
                        let bg_w = (max_line_w + 2.0 * pad).min(box_w).max(16.0);
                        let bg_h = (all_wrapped_lines.len() as f64) * line_step + 2.0 * pad;
                        let bg_y = ty_top - bg_h;

                        ops.push(Operation::new("q", vec![]));
                        ops.push(Operation::new(
                            "rg",
                            vec![br.into(), bg_c.into(), bb.into()],
                        ));
                        ops.push(Operation::new(
                            "re",
                            vec![tx.into(), bg_y.into(), bg_w.into(), bg_h.into()],
                        ));
                        ops.push(Operation::new("f", vec![]));
                        ops.push(Operation::new("Q", vec![]));
                    }

                    // 3. Disegno testo + linee di sottolineato e barrato
                    let mut y = ty_top - pad - pdf_sz;
                    let stroke_w = (pdf_sz * 0.065).max(0.8);

                    for wrapped in &all_wrapped_lines {
                        let mut cx = tx + pad;
                        for (sp, is_u, is_s) in wrapped {
                            let next_cx = push_styled_span(
                                ops,
                                &sp.text,
                                cx,
                                y,
                                pdf_sz,
                                (r, g, b),
                                sp.style,
                                true,
                            );
                            if (*is_u || *is_s) && next_cx > cx {
                                ops.push(Operation::new("q", vec![]));
                                ops.push(Operation::new("RG", vec![r.into(), g.into(), b.into()]));
                                ops.push(Operation::new("w", vec![stroke_w.into()]));
                                if *is_u {
                                    let uy = y - pdf_sz * 0.12;
                                    ops.push(Operation::new("m", vec![cx.into(), uy.into()]));
                                    ops.push(Operation::new("l", vec![next_cx.into(), uy.into()]));
                                    ops.push(Operation::new("S", vec![]));
                                }
                                if *is_s {
                                    let sy_line = y + pdf_sz * 0.28;
                                    ops.push(Operation::new("m", vec![cx.into(), sy_line.into()]));
                                    ops.push(Operation::new(
                                        "l",
                                        vec![next_cx.into(), sy_line.into()],
                                    ));
                                    ops.push(Operation::new("S", vec![]));
                                }
                                ops.push(Operation::new("Q", vec![]));
                            }
                            cx = next_cx;
                        }
                        y -= line_step;
                    }
                }
            }
            AnnotationKind::Image => {
                if ann.points.len() >= 2
                    && let Some(name) = images.get(&ann.text)
                {
                    let (x1, y1) = to_pdf(ann.points[0]);
                    let (x2, y2) = to_pdf(ann.points[1]);
                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new(
                        "cm",
                        vec![
                            (x2 - x1).abs().into(),
                            0.into(),
                            0.into(),
                            (y2 - y1).abs().into(),
                            x1.min(x2).into(),
                            y1.min(y2).into(),
                        ],
                    ));
                    ops.push(Operation::new(
                        "Do",
                        vec![lopdf::Object::Name(name.as_bytes().to_vec())],
                    ));
                    ops.push(Operation::new("Q", vec![]));
                }
            }
            AnnotationKind::Tape => {
                if ann.points.len() >= 2 {
                    let (x1, y1) = to_pdf(ann.points[0]);
                    let (x2, y2) = to_pdf(*ann.points.last().unwrap());
                    let rx = x1.min(x2);
                    let ry = y1.min(y2);
                    let rw = (x2 - x1).abs().max(2.0 * k);
                    let rh = (y2 - y1).abs().max(4.0 * k);
                    // Occlusion tape: (almost) opaque fill with a white border.
                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new("gs", vec![Object::Name(b"GsTape".to_vec())]));
                    ops.push(Operation::new("rg", vec![r.into(), g.into(), b.into()]));
                    ops.push(Operation::new(
                        "re",
                        vec![rx.into(), ry.into(), rw.into(), rh.into()],
                    ));
                    ops.push(Operation::new("f", vec![]));
                    ops.push(Operation::new("Q", vec![]));
                    ops.push(Operation::new("q", vec![]));
                    ops.push(Operation::new(
                        "RG",
                        vec![1.0.into(), 1.0.into(), 1.0.into()],
                    ));
                    ops.push(Operation::new("w", vec![(1.5 * k).into()]));
                    ops.push(Operation::new(
                        "re",
                        vec![rx.into(), ry.into(), rw.into(), rh.into()],
                    ));
                    ops.push(Operation::new("S", vec![]));
                    ops.push(Operation::new("Q", vec![]));
                }
            }
        }
    }
}

// ───────────────────────────────── sketches ─────────────────────────────────
//
// A sketch is an unbounded canvas, so it is exported cropped to its drawing (plus a margin) and
// scaled to fit. It goes (1) to the right of the slide when the page has no notes, (2) under the
// notes when they are short enough to leave room, (3) on a page of its own after the slide and its
// notes otherwise.

/// Smallest / largest scale (export units per sketch unit) at which a sketch is placed in the
/// notes column. Below the minimum it would be hard to read, so it gets its own page.
const SKETCH_MIN_SCALE: f64 = 0.4;
const SKETCH_MAX_SCALE: f64 = 1.3;
/// Largest scale on a page of its own.
const SKETCH_PAGE_MAX_SCALE: f64 = 1.6;
/// Space reserved for the small "Sketch" caption above a sketch in the notes column.
const SKETCH_LABEL_H: f64 = 14.0;
/// Margin kept around the drawing, in sketch units.
const SKETCH_CROP_PAD: f64 = 12.0;

/// A sketch prepared for export.
struct SketchLayout {
    paper: BlankPageStyle,
    /// Top-left corner of the exported area, in sketch units (the paper pattern is anchored to the
    /// canvas origin, not to the crop).
    origin: (f64, f64),
    /// Size of the exported area, in sketch units.
    w: f64,
    h: f64,
    /// Strokes with their points normalized to the exported area.
    strokes: Vec<PageAnnotation>,
}

/// Height of a text box once laid out for the export (monospace font, wrapped to its width).
fn sketch_text_height(ann: &PageAnnotation, width: f64) -> f64 {
    let font = ann.font_size as f64;
    let pad = (font * 0.35).round().clamp(2.0, 64.0);
    let per_line = (((width - 2.0 * pad) / (font * 0.6)).floor()).max(1.0) as usize;
    let lines: usize = ann
        .text
        .split('\n')
        .map(|l| l.chars().count().max(1).div_ceil(per_line))
        .sum();
    lines as f64 * font * 1.2 + 2.0 * pad
}

/// Crops a sketch to its drawing. `None` when there is nothing to draw.
fn prepare_sketch(sketch: &SketchPage) -> Option<SketchLayout> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut kept: Vec<PageAnnotation> = Vec::new();
    for ann in &sketch.strokes {
        let mut grow = |x: f64, y: f64, pad: f64| {
            x0 = x0.min(x - pad);
            y0 = y0.min(y - pad);
            x1 = x1.max(x + pad);
            y1 = y1.max(y + pad);
        };
        match ann.kind {
            AnnotationKind::Freehand
            | AnnotationKind::Line
            | AnnotationKind::Arrow
            | AnnotationKind::Rect
            | AnnotationKind::Circle => {
                if ann.points.is_empty() {
                    continue;
                }
                let pad = ann.stroke_width as f64 * 0.5
                    + if ann.kind == AnnotationKind::Arrow {
                        18.0
                    } else {
                        0.0
                    };
                for &(x, y) in &ann.points {
                    grow(x as f64, y as f64, pad);
                }
                kept.push(ann.clone());
            }
            AnnotationKind::TextBox => {
                let Some(&(x, y)) = ann.points.first() else {
                    continue;
                };
                if ann.text.trim().is_empty() {
                    continue;
                }
                let width = ann
                    .points
                    .get(1)
                    .map(|p| (p.0 - x) as f64)
                    .filter(|w| *w > 8.0)
                    .unwrap_or(240.0);
                let height = sketch_text_height(ann, width);
                grow(x as f64, y as f64, 0.0);
                grow(x as f64 + width, y as f64 + height, 0.0);
                let mut text = ann.clone();
                text.points = vec![(x, y), (x + width as f32, y)];
                kept.push(text);
            }
            _ => {}
        }
    }
    if kept.is_empty() {
        return None;
    }
    let ox = (x0 - SKETCH_CROP_PAD).max(0.0);
    let oy = (y0 - SKETCH_CROP_PAD).max(0.0);
    let w = (x1 + SKETCH_CROP_PAD - ox).max(40.0);
    let h = (y1 + SKETCH_CROP_PAD - oy).max(40.0);
    for ann in &mut kept {
        for p in &mut ann.points {
            *p = (
                ((p.0 as f64 - ox) / w) as f32,
                ((p.1 as f64 - oy) / h) as f32,
            );
        }
    }
    Some(SketchLayout {
        paper: sketch.paper,
        origin: (ox, oy),
        w,
        h,
        strokes: kept,
    })
}

fn stroke_line(
    ops: &mut Vec<Operation>,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    w: f64,
    c: (f64, f64, f64),
) {
    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new(
        "RG",
        vec![c.0.into(), c.1.into(), c.2.into()],
    ));
    ops.push(Operation::new("w", vec![w.into()]));
    ops.push(Operation::new("m", vec![x1.into(), y1.into()]));
    ops.push(Operation::new("l", vec![x2.into(), y2.into()]));
    ops.push(Operation::new("S", vec![]));
    ops.push(Operation::new("Q", vec![]));
}

/// Draws a sketch with its top-left corner at (`x`, `y_top`), `scale` export units per sketch unit.
fn draw_sketch_box(
    ops: &mut Vec<Operation>,
    sk: &SketchLayout,
    x: f64,
    y_top: f64,
    scale: f64,
    pal: &Palette,
) {
    let bw = sk.w * scale;
    let bh = sk.h * scale;
    let y = y_top - bh;
    fill_rect(ops, x, y, bw, bh, (0.992, 0.992, 0.984));

    // Paper pattern, clipped to the box and anchored to the canvas origin like on screen.
    if sk.paper != BlankPageStyle::Blank {
        let step = crate::notes::SKETCH_GRID_STEP as f64;
        if step * scale >= 4.0 {
            ops.push(Operation::new("q", vec![]));
            ops.push(Operation::new(
                "re",
                vec![x.into(), y.into(), bw.into(), bh.into()],
            ));
            ops.push(Operation::new("W", vec![]));
            ops.push(Operation::new("n", vec![]));
            let first = |o: f64| ((o / step).ceil()).max(1.0) as i64;
            let to_y = |unit_y: f64| y_top - (unit_y - sk.origin.1) * scale;
            let to_x = |unit_x: f64| x + (unit_x - sk.origin.0) * scale;
            let rows = first(sk.origin.1)..=((sk.origin.1 + sk.h) / step).floor() as i64;
            let cols = first(sk.origin.0)..=((sk.origin.0 + sk.w) / step).floor() as i64;
            match sk.paper {
                BlankPageStyle::Blank => {}
                BlankPageStyle::Ruled => {
                    for r in rows {
                        let py = to_y(r as f64 * step);
                        stroke_line(ops, x, py, x + bw, py, 0.4, (0.84, 0.88, 0.93));
                    }
                }
                BlankPageStyle::Grid => {
                    for r in rows {
                        let py = to_y(r as f64 * step);
                        stroke_line(ops, x, py, x + bw, py, 0.4, (0.89, 0.90, 0.93));
                    }
                    for c in cols {
                        let px = to_x(c as f64 * step);
                        stroke_line(ops, px, y, px, y + bh, 0.4, (0.89, 0.90, 0.93));
                    }
                }
                BlankPageStyle::Dotted => {
                    let d = (1.6 * scale).max(0.7);
                    for r in rows {
                        for c in cols.clone() {
                            let (px, py) = (to_x(c as f64 * step), to_y(r as f64 * step));
                            fill_rect(ops, px - d * 0.5, py - d * 0.5, d, d, (0.69, 0.72, 0.77));
                        }
                    }
                }
            }
            ops.push(Operation::new("Q", vec![]));
        }
    }

    // Border.
    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new(
        "RG",
        vec![
            pal.divider.0.into(),
            pal.divider.1.into(),
            pal.divider.2.into(),
        ],
    ));
    ops.push(Operation::new("w", vec![0.5.into()]));
    ops.push(Operation::new(
        "re",
        vec![x.into(), y.into(), bw.into(), bh.into()],
    ));
    ops.push(Operation::new("S", vec![]));
    ops.push(Operation::new("Q", vec![]));

    let no_images = std::collections::HashMap::new();
    draw_pdf_annotations_scaled(
        ops,
        &sk.strokes,
        &no_images,
        x,
        y,
        bw,
        bh,
        scale,
        Some(scale),
    );
}

/// Scale at which a sketch fits a column of `col_w` x `col_h`, or `None` if it would be too small.
fn plan_sketch_scale(sk: &SketchLayout, col_w: f64, col_h: f64) -> Option<f64> {
    if col_w < 40.0 || col_h < 40.0 {
        return None;
    }
    let s = (col_w / sk.w).min(col_h / sk.h).min(SKETCH_MAX_SCALE);
    (s >= SKETCH_MIN_SCALE).then_some(s)
}

/// Where the notes (or the sketch, on a page without notes) start in the right column.
fn column_top_y() -> f64 {
    CANVAS_H - MARGIN - 26.0
}

/// Free height for a sketch in the right column once the notes (if any) end at `notes_end_y`.
fn sketch_column_height(notes_end_y: f64) -> f64 {
    notes_end_y - MARGIN - 6.0 - SKETCH_LABEL_H
}

/// Width of the right column of a page whose slide takes `ratio` of the width.
fn right_column_width(geo: &PageGeo, ratio: f64) -> f64 {
    let base_s_c = CANVAS_H / geo.dh;
    let w_total = (geo.dw * base_s_c).round();
    let sw_c = geo.dw * base_s_c * ratio;
    (w_total - sw_c - 2.0 * MARGIN).max(16.0)
}

/// Page with just the sketch (canvas units, origin at the lower-left corner).
fn sketch_page_ops(
    sk: &SketchLayout,
    w: f64,
    h: f64,
    p_num: u32,
    total_pages: u32,
) -> Vec<Operation> {
    let pal = LIGHT;
    let mut ops = Vec::new();
    fill_rect(&mut ops, 0.0, 0.0, w, h, pal.page_bg);
    let header_y = h - MARGIN - 11.0;
    push_styled_span(
        &mut ops,
        &format!("Page {} / {}  (Sketch)", p_num, total_pages),
        MARGIN,
        header_y,
        8.5,
        pal.muted,
        SpanStyle::default(),
        false,
    );
    let div_y = header_y - 6.0;
    fill_rect(
        &mut ops,
        MARGIN,
        div_y - 0.25,
        w - 2.0 * MARGIN,
        0.5,
        pal.divider,
    );
    let top = div_y - 14.0;
    let region_w = (w - 2.0 * MARGIN).max(40.0);
    let region_h = (top - MARGIN).max(40.0);
    let scale = (region_w / sk.w)
        .min(region_h / sk.h)
        .min(SKETCH_PAGE_MAX_SCALE);
    let x = MARGIN + (region_w - sk.w * scale) / 2.0;
    draw_sketch_box(&mut ops, sk, x, top, scale, &pal);
    ops
}

/// Adds a sketch page after `after` (vector export; the page has the size of the slide page).
fn append_sketch_page(
    pdf: &mut LoDocument,
    after: ObjectId,
    geo: &PageGeo,
    fonts: (ObjectId, ObjectId, ObjectId),
    p_num: u32,
    total_pages: u32,
    sk: &SketchLayout,
) -> Result<ObjectId, Box<dyn std::error::Error>> {
    let h_c = CANVAS_H;
    let w_total = (geo.dw * (h_c / geo.dh)).round();
    let k = geo.dh / h_c;
    let mut ops = vec![Operation::new("q", vec![]), op_cm(k, 0.0, 0.0, k, 0.0, 0.0)];
    ops.extend(sketch_page_ops(sk, w_total, h_c, p_num, total_pages));
    ops.push(Operation::new("Q", vec![]));

    let bytes = Content { operations: ops }.encode()?;
    let content_id = pdf.add_object(Stream::new(dictionary! {}, bytes));
    let resources = dictionary! {
        "Font" => dictionary! { "F1" => fonts.0, "F2" => fonts.1, "F3" => fonts.2 },
    };
    let parent_id = page_parent(pdf, after)?;
    let new_id = pdf.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => parent_id,
        "MediaBox" => real_array(&[0.0, 0.0, w_total * k, h_c * k]),
        "Resources" => resources,
        "Contents" => content_id,
    });
    insert_page_after(pdf, after, new_id)?;
    Ok(new_id)
}

// ───────────────────────────── images inside the notes ─────────────────────────────
//
// Screenshots and snips are stored in the notes as `![alt](file:///path/to/image.png)`. They are
// loaded once per file, embedded as image XObjects and laid out as a line as tall as the image.

/// An image referenced by the notes, ready to be drawn.
#[derive(Clone)]
struct NoteImage {
    name: String,
    id: ObjectId,
    px_w: f64,
    px_h: f64,
}

/// `![alt](url)` occupying a whole (trimmed) line -> `(alt, url)`.
fn parse_markdown_image(trimmed: &str) -> Option<(&str, &str)> {
    let rest = trimmed.strip_prefix("![")?;
    let (alt, tail) = rest.split_once("](")?;
    let url = tail.strip_suffix(')')?.trim();
    // Optional title: `![alt](url "title")`.
    let url = url.split_once(" \"").map_or(url, |(u, _)| u).trim();
    if url.is_empty() {
        return None;
    }
    Some((alt, url))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && b[i + 1].is_ascii_hexdigit()
            && b[i + 2].is_ascii_hexdigit()
        {
            let hex = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
            out.push(hex(b[i + 1]) * 16 + hex(b[i + 2]));
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Local path of an image URL used in the notes (`file://` URIs, with or without `%20`, and
/// absolute paths). Remote images are not exported.
pub(crate) fn note_image_path(url: &str) -> Option<std::path::PathBuf> {
    let url = url.trim();
    if let Some(rest) = url.strip_prefix("file://") {
        let dec = percent_decode(rest);
        let b = dec.as_bytes();
        // `/C:/dir/x.png` (Windows drive) -> `C:/dir/x.png`
        if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
            return Some(std::path::PathBuf::from(&dec[1..]));
        }
        if dec.starts_with('/') {
            return Some(std::path::PathBuf::from(dec));
        }
        // UNC: `server/share/x.png`
        return Some(std::path::PathBuf::from(format!("//{dec}")));
    }
    if url.contains("://") {
        return None;
    }
    let p = std::path::PathBuf::from(percent_decode(url));
    p.is_absolute().then_some(p)
}

/// Registers on `page_id` the images drawn by `lines`.
fn register_line_images(pdf: &mut LoDocument, page_id: ObjectId, lines: &[LayoutLine]) {
    for line in lines {
        if let NoteLineKind::Image { name, id, .. } = &line.kind {
            let _ = crate::notes::register_xobject_on_page(pdf, page_id, name, *id);
        }
    }
}

/// Word-wraps styled spans strictly within `avail_w` (using Courier 0.60em glyph width)
/// so no word is ever clipped off the right side of the page!
fn wrap_styled_spans(spans: &[StyledSpan], avail_w: f64, font_size: f64) -> Vec<Vec<StyledSpan>> {
    wrap_styled_spans_with_width(spans, |_| avail_w, font_size)
}

fn wrap_styled_spans_with_width(
    spans: &[StyledSpan],
    line_width: impl Fn(usize) -> f64,
    font_size: f64,
) -> Vec<Vec<StyledSpan>> {
    // Courier Type1 glyph advance width is exactly 0.60 * font_size
    let char_w = font_size * 0.605;
    let cols = |line| ((line_width(line) / char_w).floor() as usize).max(1);

    // Flatten into `(word_or_space, SpanStyle)` tokens
    let mut tokens: Vec<(String, SpanStyle, Option<Arc<str>>)> = Vec::new();
    for sp in spans {
        let mut cur_tok = String::new();
        let mut in_space = false;
        for ch in sp.text.chars() {
            let is_sp = ch.is_whitespace();
            if !cur_tok.is_empty() && is_sp != in_space {
                tokens.push((std::mem::take(&mut cur_tok), sp.style, sp.link.clone()));
            }
            in_space = is_sp;
            cur_tok.push(ch);
        }
        if !cur_tok.is_empty() {
            tokens.push((cur_tok, sp.style, sp.link.clone()));
        }
    }

    let mut lines: Vec<Vec<StyledSpan>> = Vec::new();
    let mut cur_line: Vec<StyledSpan> = Vec::new();
    let mut cur_cols = 0usize;
    let mut max_cols = cols(0);

    for (tok, st, link) in tokens {
        let norm_tok = tok;
        let tok_len = norm_tok.chars().count();

        if cur_cols == 0 && norm_tok.trim().is_empty() {
            continue;
        }

        if cur_cols + tok_len <= max_cols {
            push_or_merge_span(&mut cur_line, &norm_tok, st, &link);
            cur_cols += tok_len;
        } else if tok_len > max_cols {
            // Very long unbroken token (e.g. URL or long formula): split cleanly at `max_cols`
            let mut rem: Vec<char> = norm_tok.chars().collect();
            while !rem.is_empty() {
                let space_left = max_cols.saturating_sub(cur_cols);
                if space_left == 0 {
                    lines.push(std::mem::take(&mut cur_line));
                    max_cols = cols(lines.len());
                    cur_cols = 0;
                    continue;
                }
                let take_n = space_left.min(rem.len());
                let chunk: String = rem.drain(..take_n).collect();
                push_or_merge_span(&mut cur_line, &chunk, st, &link);
                cur_cols += take_n;
                if !rem.is_empty() {
                    lines.push(std::mem::take(&mut cur_line));
                    max_cols = cols(lines.len());
                    cur_cols = 0;
                }
            }
        } else {
            if !cur_line.is_empty() {
                lines.push(std::mem::take(&mut cur_line));
                max_cols = cols(lines.len());
            }
            let trimmed_start = norm_tok.trim_start();
            if !trimmed_start.is_empty() {
                cur_cols = trimmed_start.chars().count();
                push_or_merge_span(&mut cur_line, trimmed_start, st, &link);
            } else {
                cur_cols = 0;
            }
        }
    }

    if !cur_line.is_empty() {
        lines.push(cur_line);
    }
    if lines.is_empty() {
        lines.push(Vec::new());
    }
    lines
}

fn push_or_merge_span(
    line: &mut Vec<StyledSpan>,
    text: &str,
    style: SpanStyle,
    link: &Option<Arc<str>>,
) {
    if let Some(last) = line.last_mut()
        && last.style == style
        && last.link == *link
    {
        last.text.push_str(text);
        return;
    }
    line.push(StyledSpan {
        text: text.to_string(),
        style,
        link: link.clone(),
    });
}

fn paginate_note_lines(lines: &[LayoutLine], max_col_h: f64) -> Vec<Vec<LayoutLine>> {
    let mut pages = Vec::new();
    let mut cur_page = Vec::new();
    let mut used_h = 0.0;

    for line in lines {
        if used_h + line.height > max_col_h && !cur_page.is_empty() {
            pages.push(std::mem::take(&mut cur_page));
            used_h = 0.0;
        }
        used_h += line.height;
        cur_page.push(line.clone());
    }
    if !cur_page.is_empty() {
        pages.push(cur_page);
    }
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    pages
}

#[allow(clippy::too_many_arguments)]
fn render_layout_line(
    ops: &mut Vec<Operation>,
    line: &LayoutLine,
    text_x: f64,
    y: f64,
    avail_w: f64,
    pal: &Palette,
    links: &mut Vec<NoteLink>,
    font: &UnicodeNoteFont,
) {
    let sz = line.font_size;
    if let Some(indent) = line.quote_indent {
        let inset = indent.min(avail_w * 0.45);
        let bottom = y + sz - line.height;
        fill_rect(
            ops,
            text_x + inset,
            bottom,
            avail_w - inset,
            line.height,
            pal.code_bg,
        );
        fill_rect(ops, text_x + inset, bottom, 1.2, line.height, pal.muted);
    }
    let char_w = sz * 0.60;
    let mut draw_spans = |ops: &mut Vec<Operation>, items: &[StyledSpan], mut x, color| {
        for item in items {
            let width = item.text.chars().count() as f64 * char_w;
            if item.style.code {
                fill_rect(ops, x, y - 2.0, width, sz * 1.15, pal.code_bg);
            }
            let end = font.draw(ops, &item.text, x, y, sz, color, item.style);
            if item.style.strike {
                fill_rect(ops, x, y + sz * 0.30, width, 0.6, color);
            }
            if let Some(uri) = &item.link
                && end > x
            {
                fill_rect(ops, x, y - 1.5, width, 0.6, color);
                links.push(NoteLink {
                    rect: [x, y - 2.0, end, y + sz],
                    uri: Arc::clone(uri),
                });
            }
            x = end;
        }
    };
    match &line.kind {
        NoteLineKind::Blank => {}
        NoteLineKind::Rule => fill_rect(ops, text_x, y + sz * 0.4, avail_w, 0.6, pal.divider),
        NoteLineKind::Text { spans, indent } => draw_spans(ops, spans, text_x + indent, pal.text),
        NoteLineKind::CodeLine(indent, code) => {
            let indent = indent.min(avail_w * 0.45);
            fill_rect(
                ops,
                text_x + indent,
                y - 3.0,
                avail_w - indent,
                line.height,
                pal.code_bg,
            );
            font.draw(
                ops,
                code,
                text_x + indent + 6.0,
                y,
                sz,
                pal.text,
                SpanStyle::default(),
            );
        }
        NoteLineKind::Table {
            cells,
            header,
            indent,
            width,
            padding,
        } => {
            use pulldown_cmark::Alignment;
            let start = text_x + indent;
            let cell_width = width / cells.len() as f64;
            let bottom = y - line.height + sz;
            if *header {
                fill_rect(ops, start, bottom, *width, line.height, pal.code_bg);
            }
            fill_rect(ops, start, bottom, *width, 0.45, pal.divider);
            for (i, cell) in cells.iter().enumerate() {
                let left = start + i as f64 * cell_width;
                let text_width = cell
                    .spans
                    .iter()
                    .map(|span| span.text.chars().count())
                    .sum::<usize>() as f64
                    * char_w;
                let free = (cell_width - 2.0 * padding - text_width).max(0.0);
                let offset = match cell.alignment {
                    Alignment::Right => free,
                    Alignment::Center => free * 0.5,
                    _ => 0.0,
                };
                fill_rect(ops, left, bottom, 0.45, line.height, pal.divider);
                draw_spans(ops, &cell.spans, left + padding + offset, pal.text);
            }
            fill_rect(ops, start + width, bottom, 0.45, line.height, pal.divider);
        }
        NoteLineKind::Image {
            name,
            w,
            h,
            indent,
            link,
            ..
        } => {
            let x = text_x + indent;
            ops.push(Operation::new("q", vec![]));
            ops.push(op_cm(*w, 0.0, 0.0, *h, x, y));
            ops.push(op_do(name));
            ops.push(Operation::new("Q", vec![]));
            if let Some(uri) = link {
                links.push(NoteLink {
                    rect: [x, y, x + w, y + h],
                    uri: Arc::clone(uri),
                });
            }
        }
    }
}

fn note_font_resources(
    fonts: (ObjectId, ObjectId, ObjectId),
    unicode: &UnicodeNoteFont,
) -> lopdf::Dictionary {
    let mut resources = dictionary! { "F1" => fonts.0, "F2" => fonts.1, "F3" => fonts.2 };
    if let Some(font) = unicode.id {
        resources.set("F4", font);
    }
    resources
}

#[allow(clippy::too_many_arguments)]
fn push_styled_span(
    ops: &mut Vec<Operation>,
    text: &str,
    x: f64,
    y: f64,
    font_size: f64,
    rgb: (f64, f64, f64),
    style: SpanStyle,
    already_normalized: bool,
) -> f64 {
    let norm = if already_normalized {
        text.to_string()
    } else {
        normalize_for_pdf(text)
    };
    let bytes = encode_winansi_lossy(&norm);
    let advance = (bytes.len() as f64) * font_size * 0.60;
    if bytes.is_empty() {
        return x;
    }

    let font_key: &[u8] = if style.bold {
        b"F2"
    } else if style.italic {
        b"F3"
    } else {
        b"F1"
    };

    push_pdf_text(
        ops,
        Object::string_literal(bytes),
        font_key,
        x,
        y,
        font_size,
        rgb,
    );
    x + advance
}

fn push_pdf_text(
    ops: &mut Vec<Operation>,
    text: Object,
    font_key: &[u8],
    x: f64,
    y: f64,
    font_size: f64,
    rgb: (f64, f64, f64),
) {
    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new(
        "rg",
        vec![rgb.0.into(), rgb.1.into(), rgb.2.into()],
    ));
    ops.push(Operation::new(
        "Tf",
        vec![Object::Name(font_key.to_vec()), (font_size as f32).into()],
    ));
    ops.push(Operation::new(
        "Tm",
        vec![
            1.0.into(),
            0.0.into(),
            0.0.into(),
            1.0.into(),
            (x as f32).into(),
            (y as f32).into(),
        ],
    ));
    ops.push(Operation::new("Tj", vec![text]));
    ops.push(Operation::new("ET", vec![]));
    ops.push(Operation::new("Q", vec![]));
}

/// Converts Unicode mathematical symbols outside WinAnsi (CP1252) into clean readable equivalents
/// so Type1 PDF WinAnsi fonts never print '?' for math formulas!
fn normalize_for_pdf(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            // Superscripts & Subscripts inside WinAnsi or readable ASCII
            '⁰' => out.push_str("^0"),
            '¹' => out.push('¹'),
            '²' => out.push('²'),
            '³' => out.push('³'),
            '⁴' => out.push_str("^4"),
            '⁵' => out.push_str("^5"),
            '⁶' => out.push_str("^6"),
            '⁷' => out.push_str("^7"),
            '⁸' => out.push_str("^8"),
            '⁹' => out.push_str("^9"),
            '⁺' => out.push_str("^+"),
            '⁻' => out.push_str("^-"),
            'ⁿ' => out.push_str("^n"),
            'ⁱ' => out.push_str("^i"),
            '₀' => out.push_str("_0"),
            '₁' => out.push_str("_1"),
            '₂' => out.push_str("_2"),
            '₃' => out.push_str("_3"),
            '₄' => out.push_str("_4"),
            '₅' => out.push_str("_5"),
            '₆' => out.push_str("_6"),
            '₇' => out.push_str("_7"),
            '₈' => out.push_str("_8"),
            '₉' => out.push_str("_9"),
            'ᵢ' => out.push_str("_i"),
            'ⱼ' => out.push_str("_j"),
            'ₖ' => out.push_str("_k"),
            'ₙ' => out.push_str("_n"),
            'ₓ' => out.push_str("_x"),
            // Arrows & Logic
            '→' | '⟶' => out.push_str("->"),
            '←' | '⟵' => out.push_str("<-"),
            '↔' => out.push_str("<->"),
            '⇒' | '⟹' => out.push_str("=>"),
            '⇐' | '⟸' => out.push_str("<="),
            '⇔' | '⟺' => out.push_str("<=>"),
            '↦' | '⟼' => out.push_str("|->"),
            // Relations & Calculus
            '≤' | '⩽' => out.push_str("<="),
            '≥' | '⩾' => out.push_str(">="),
            '≠' => out.push_str("!="),
            '≈' | '≃' => out.push_str("~="),
            '≡' => out.push_str("=="),
            '∞' => out.push_str("inf"),
            '∀' => out.push_str("forall "),
            '∃' => out.push_str("exists "),
            '∄' => out.push_str("!exists "),
            '∈' => out.push_str(" in "),
            '∉' => out.push_str(" !in "),
            '⊂' => out.push_str(" subset "),
            '⊆' => out.push_str(" subseteq "),
            '∪' => out.push_str(" U "),
            '∩' => out.push_str(" ^ "),
            '∅' => out.push_str("{}"),
            '∑' => out.push_str("sum"),
            '∏' => out.push_str("prod"),
            '∫' => out.push_str("int"),
            '∂' => out.push('d'),
            '∇' => out.push_str("grad"),
            '√' => out.push_str("sqrt"),
            // Blackboard sets & Greek letters
            'ℝ' => out.push('R'),
            'ℕ' => out.push('N'),
            'ℤ' => out.push('Z'),
            'ℚ' => out.push('Q'),
            'ℂ' => out.push('C'),
            'α' => out.push_str("alpha"),
            'β' => out.push_str("beta"),
            'γ' => out.push_str("gamma"),
            'Γ' => out.push_str("Gamma"),
            'δ' => out.push_str("delta"),
            'Δ' => out.push_str("Delta"),
            'ε' | 'ϵ' => out.push_str("eps"),
            'θ' | 'ϑ' => out.push_str("theta"),
            'Θ' => out.push_str("Theta"),
            'λ' => out.push_str("lambda"),
            'Λ' => out.push_str("Lambda"),
            'μ' => out.push('µ'), // 0xB5 in WinAnsi!
            'π' => out.push_str("pi"),
            'Π' => out.push_str("Pi"),
            'ρ' => out.push_str("rho"),
            'σ' => out.push_str("sigma"),
            'Σ' => out.push_str("Sigma"),
            'τ' => out.push_str("tau"),
            'φ' | 'ϕ' => out.push_str("phi"),
            'Φ' => out.push_str("Phi"),
            'ψ' => out.push_str("psi"),
            'ω' => out.push_str("omega"),
            'Ω' => out.push_str("Omega"),
            // Standard typography
            '“' | '”' => out.push('"'),
            '‘' | '’' => out.push('\''),
            '—' | '–' => out.push('-'),
            '…' => out.push_str("..."),
            c if (c as u32) <= 0xFF => out.push(c),
            // Strip private-use icon characters cleanly in PDF export
            c if ('\u{e000}'..='\u{f8ff}').contains(&c)
                || ('\u{f0000}'..='\u{fffff}').contains(&c) => {}
            _ => {}
        }
    }
    out
}

fn encode_winansi_lossy(s: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        if (0x20..=0x7E).contains(&code) || (0xA0..=0xFF).contains(&code) {
            bytes.push(code as u8);
        } else {
            bytes.push(b' ');
        }
    }
    bytes
}

#[allow(clippy::too_many_arguments)]
fn add_export_page(
    pdf: &mut LoDocument,
    pages_id: ObjectId,
    img_id: ObjectId,
    font_reg: ObjectId,
    font_bold: ObjectId,
    font_italic: ObjectId,
    ops: Vec<Operation>,
) -> Result<ObjectId, Box<dyn std::error::Error>> {
    let content = Content { operations: ops };
    let content_bytes = content.encode()?;

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&content_bytes)?;
    let compressed = encoder.finish()?;

    let stream = Stream::new(
        dictionary! {
            "Filter" => "FlateDecode",
        },
        compressed,
    );
    let content_id = pdf.add_object(stream);

    let resources = dictionary! {
        "Font" => dictionary! {
            "F1" => font_reg,
            "F2" => font_bold,
            "F3" => font_italic,
        },
        "XObject" => dictionary! {
            "Im0" => img_id,
        },
        "ExtGState" => ext_gstates(),
    };

    let page_id = pdf.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), CANVAS_W.into(), CANVAS_H.into()],
        "Resources" => resources,
        "Contents" => content_id,
    });

    Ok(page_id)
}

// ───────────────────── vector export: the original pages are reused ─────────────────────
//
// The source PDF is opened with lopdf and modified in place:
//  * pages without notes stay byte-for-byte the original page (same size, vector content,
//    selectable text, links) with the annotations drawn on top in an extra layer;
//  * pages with notes are rebuilt as "slide on the left (original size, no margins) + notes on
//    the right", where the slide is the original page embedded as a Form XObject (still vector).
// If lopdf cannot handle the source (encrypted/damaged files) the caller falls back to the
// rasterised export below.

struct PageGeo {
    /// Visible box (CropBox ∩ MediaBox) in the page's own user space.
    bbox: [f64; 4],
    /// Maps the user space to the "display space" (origin at the lower-left corner, after /Rotate).
    m: [f64; 6],
    /// Inverse of `m`.
    inv: [f64; 6],
    /// Displayed width / height in points.
    dw: f64,
    dh: f64,
}

fn es(e: lopdf::Error) -> String {
    e.to_string()
}

fn obj_num(o: &Object) -> Option<f64> {
    match o {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r as f64),
        _ => None,
    }
}

fn page_rect(doc: &LoDocument, page_id: ObjectId, key: &[u8]) -> Option<[f64; 4]> {
    let o = crate::notes::resolve_obj(doc, crate::notes::page_inherited(doc, page_id, key)?);
    let a = o.as_array().ok()?;
    if a.len() < 4 {
        return None;
    }
    let mut v = [0.0f64; 4];
    for (i, item) in a.iter().take(4).enumerate() {
        v[i] = obj_num(&crate::notes::resolve_obj(doc, item.clone()))?;
    }
    Some([
        v[0].min(v[2]),
        v[1].min(v[3]),
        v[0].max(v[2]),
        v[1].max(v[3]),
    ])
}

fn invert_affine(m: [f64; 6]) -> [f64; 6] {
    let det = m[0] * m[3] - m[1] * m[2];
    let det = if det.abs() < 1e-12 { 1.0 } else { det };
    [
        m[3] / det,
        -m[1] / det,
        -m[2] / det,
        m[0] / det,
        (m[2] * m[5] - m[3] * m[4]) / det,
        (m[1] * m[4] - m[0] * m[5]) / det,
    ]
}

fn page_geo(doc: &LoDocument, page_id: ObjectId) -> Option<PageGeo> {
    let media = page_rect(doc, page_id, b"MediaBox")?;
    let mut b = media;
    if let Some(c) = page_rect(doc, page_id, b"CropBox") {
        let x0 = media[0].max(c[0]);
        let y0 = media[1].max(c[1]);
        let x1 = media[2].min(c[2]);
        let y1 = media[3].min(c[3]);
        if x1 > x0 && y1 > y0 {
            b = [x0, y0, x1, y1];
        }
    }
    let rot = crate::notes::page_inherited(doc, page_id, b"Rotate")
        .map(|o| crate::notes::resolve_obj(doc, o))
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    let rot = (((rot % 360) + 360) % 360) / 90 * 90;
    let (x0, y0, x1, y1) = (b[0], b[1], b[2], b[3]);
    let (w, h) = (x1 - x0, y1 - y0);
    let (m, dw, dh) = match rot {
        0 => ([1.0, 0.0, 0.0, 1.0, -x0, -y0], w, h),
        90 => ([0.0, -1.0, 1.0, 0.0, -y0, x1], h, w),
        180 => ([-1.0, 0.0, 0.0, -1.0, x1, y1], w, h),
        _ => ([0.0, 1.0, -1.0, 0.0, y1, -x0], h, w),
    };
    if dw <= 0.0 || dh <= 0.0 {
        return None;
    }
    Some(PageGeo {
        bbox: b,
        m,
        inv: invert_affine(m),
        dw,
        dh,
    })
}

fn real_array(v: &[f64]) -> Object {
    Object::Array(v.iter().map(|x| Object::Real(*x as f32)).collect())
}

/// The original page as a Form XObject whose display space is [0,dw]x[0,dh] (rotation applied).
fn make_slide_form(
    pdf: &mut LoDocument,
    page_id: ObjectId,
    geo: &PageGeo,
) -> Result<ObjectId, String> {
    let content = pdf.get_page_content(page_id);
    let resources = match crate::notes::page_inherited(pdf, page_id, b"Resources")
        .map(|o| crate::notes::resolve_obj(pdf, o))
    {
        Some(Object::Dictionary(d)) => d,
        _ => lopdf::Dictionary::new(),
    };
    let dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "BBox" => real_array(&geo.bbox),
        "Matrix" => real_array(&geo.m),
        "Resources" => Object::Dictionary(resources),
    };
    Ok(pdf.add_object(Stream::new(dict, content)))
}

/// Annotation layer as a Form XObject of size `w` x `h` (display units); `k` scales stroke widths.
fn make_annotation_form(
    pdf: &mut LoDocument,
    anns: &[PageAnnotation],
    prepared: &crate::notes::PreparedImages,
    fonts: (ObjectId, ObjectId, ObjectId),
    w: f64,
    h: f64,
    k: f64,
) -> Result<ObjectId, Box<dyn std::error::Error>> {
    let mut ops = Vec::new();
    draw_pdf_annotations(&mut ops, anns, &prepared.names, 0.0, 0.0, w, h, k);
    let bytes = Content { operations: ops }.encode()?;
    let mut xobjects = lopdf::Dictionary::new();
    for (name, id) in prepared.xobject_entries() {
        xobjects.set(name.as_str(), *id);
    }
    let resources = dictionary! {
        "Font" => dictionary! { "F1" => fonts.0, "F2" => fonts.1, "F3" => fonts.2 },
        "XObject" => xobjects,
        "ExtGState" => ext_gstates(),
    };
    let dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "BBox" => real_array(&[0.0, 0.0, w, h]),
        "Resources" => resources,
    };
    Ok(pdf.add_object(Stream::new(dict, bytes)))
}

/// Transparency used by highlights and occlusion tapes (same alphas as the on-screen view).
fn ext_gstates() -> lopdf::Dictionary {
    dictionary! {
        "GsHl" => dictionary! { "Type" => "ExtGState", "ca" => Object::Real(95.0 / 255.0), "CA" => Object::Real(95.0 / 255.0) },
        "GsTape" => dictionary! { "Type" => "ExtGState", "ca" => Object::Real(248.0 / 255.0), "CA" => Object::Real(248.0 / 255.0) },
    }
}

/// Draws the annotation layer on top of an untouched original page.
fn overlay_page(
    pdf: &mut LoDocument,
    page_id: ObjectId,
    geo: &PageGeo,
    ann_form: ObjectId,
) -> Result<(), String> {
    crate::notes::register_xobject_on_page(pdf, page_id, "LpAnn", ann_form)?;
    let pre = pdf.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));
    let i = geo.inv;
    let post_src = format!(
        "\nQ\nq {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} cm /LpAnn Do Q\n",
        i[0], i[1], i[2], i[3], i[4], i[5]
    );
    let post = pdf.add_object(Stream::new(dictionary! {}, post_src.into_bytes()));

    let existing: Vec<Object> = match pdf.get_dictionary(page_id).map_err(es)?.get(b"Contents") {
        Ok(Object::Reference(id)) => match pdf.get_object(*id) {
            Ok(Object::Array(a)) => a.clone(),
            _ => vec![Object::Reference(*id)],
        },
        Ok(Object::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    let mut all = vec![Object::Reference(pre)];
    all.extend(existing);
    all.push(Object::Reference(post));
    pdf.get_object_mut(page_id)
        .and_then(|o| o.as_dict_mut())
        .map_err(es)?
        .set("Contents", Object::Array(all));
    Ok(())
}

fn with_kids<R>(
    pdf: &mut LoDocument,
    parent: ObjectId,
    f: impl FnOnce(&mut Vec<Object>) -> R,
) -> Result<R, String> {
    let kids = pdf
        .get_dictionary(parent)
        .map_err(es)?
        .get(b"Kids")
        .map_err(es)?
        .clone();
    match kids {
        Object::Reference(id) => {
            let arr = pdf
                .get_object_mut(id)
                .map_err(es)?
                .as_array_mut()
                .map_err(es)?;
            Ok(f(arr))
        }
        Object::Array(_) => {
            let d = pdf
                .get_object_mut(parent)
                .map_err(es)?
                .as_dict_mut()
                .map_err(es)?;
            let arr = d.get_mut(b"Kids").map_err(es)?.as_array_mut().map_err(es)?;
            Ok(f(arr))
        }
        _ => Err("page tree without Kids".to_string()),
    }
}

fn bump_count(pdf: &mut LoDocument, mut node: ObjectId, delta: i64) {
    loop {
        let Ok(d) = pdf.get_object_mut(node).and_then(|o| o.as_dict_mut()) else {
            break;
        };
        if let Ok(c) = d.get(b"Count").and_then(Object::as_i64) {
            d.set("Count", c + delta);
        }
        match d.get(b"Parent").and_then(Object::as_reference) {
            Ok(p) => node = p,
            Err(_) => break,
        }
    }
}

fn page_parent(pdf: &LoDocument, page_id: ObjectId) -> Result<ObjectId, String> {
    pdf.get_dictionary(page_id)
        .map_err(es)?
        .get(b"Parent")
        .and_then(Object::as_reference)
        .map_err(es)
}

fn detach_page(pdf: &mut LoDocument, page_id: ObjectId) -> Result<(), String> {
    let parent = page_parent(pdf, page_id)?;
    with_kids(pdf, parent, |kids| {
        kids.retain(|o| o.as_reference().ok() != Some(page_id))
    })?;
    bump_count(pdf, parent, -1);
    pdf.delete_object(page_id);
    Ok(())
}

fn insert_page_after(
    pdf: &mut LoDocument,
    after: ObjectId,
    new_page: ObjectId,
) -> Result<(), String> {
    let parent = page_parent(pdf, after)?;
    with_kids(pdf, parent, |kids| {
        match kids
            .iter()
            .position(|o| o.as_reference().ok() == Some(after))
        {
            Some(pos) => kids.insert(pos + 1, Object::Reference(new_page)),
            None => kids.push(Object::Reference(new_page)),
        }
    })?;
    bump_count(pdf, parent, 1);
    Ok(())
}

fn op_do(name: &str) -> Operation {
    Operation::new("Do", vec![Object::Name(name.as_bytes().to_vec())])
}

fn op_cm(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Operation {
    Operation::new(
        "cm",
        vec![a.into(), b.into(), c.into(), d.into(), e.into(), f.into()],
    )
}

/// Rebuilds `page_id` as "slide | notes" (the slide keeps its original size and has no margins);
/// notes that do not fit continue on additional pages that repeat the slide.
#[allow(clippy::too_many_arguments)]
fn build_notes_pages(
    pdf: &mut LoDocument,
    page_id: ObjectId,
    geo: &PageGeo,
    slide_form: ObjectId,
    ann_form: Option<ObjectId>,
    textboxes: &[&PageAnnotation],
    fonts: (ObjectId, ObjectId, ObjectId),
    p_num: u32,
    raw_note: &str,
    sketch: Option<&SketchLayout>,
    ratio: f64,
    font_scale: f64,
    img_cache: &mut HashMap<String, ObjectId>,
    notes_only_overflow: bool,
    source_dir: &Path,
    unicode: &UnicodeNoteFont,
) -> Result<(ObjectId, bool), Box<dyn std::error::Error>> {
    let pal = LIGHT;
    let h_c = CANVAS_H;
    let base_s_c = h_c / geo.dh;
    let s_c = base_s_c * ratio;
    let sw_c = geo.dw * s_c;
    let sh_c = geo.dh * s_c;
    let w_total = (geo.dw * base_s_c).round().max(sw_c + 2.0 * MARGIN + 16.0);
    let text_x = sw_c + MARGIN;
    let slide_y = (h_c - sh_c) / 2.0;
    let avail_text_w = w_total - text_x - MARGIN;
    let k = geo.dh / h_c; // canvas units -> points: the slide is drawn at exactly its original size
    let parent_id = page_parent(pdf, page_id)?;

    let area = NotePrintArea::new(geo.dw, geo.dh);
    let (chunks, overflow_chunks) = side_note_chunks(
        raw_note,
        avail_text_w,
        notes_only_overflow.then_some(&area),
        font_scale,
        &mut MarkdownResources {
            pdf,
            images: img_cache,
            source_dir,
            font: unicode,
        },
    );
    let side_parts = chunks.len();
    let total_parts = side_parts + overflow_chunks.len();

    // A sketch goes under the notes when they fit one page and leave enough room.
    let sketch_scale = match sketch {
        Some(sk) if total_parts == 1 => {
            let notes_end_y = column_top_y() - chunks[0].iter().map(|l| l.height).sum::<f64>();
            plan_sketch_scale(sk, avail_text_w, sketch_column_height(notes_end_y))
        }
        _ => None,
    };

    let mut last_id = page_id;
    let mut original_links = note_layouts::source_links(pdf, page_id);
    for (part_idx, chunk) in chunks.into_iter().enumerate() {
        let chunk_lines = chunk.clone();
        let mut ops = vec![Operation::new("q", vec![]), op_cm(k, 0.0, 0.0, k, 0.0, 0.0)];
        fill_rect(&mut ops, 0.0, 0.0, w_total, h_c, pal.page_bg);
        ops.push(Operation::new("q", vec![]));
        ops.push(op_cm(s_c, 0.0, 0.0, s_c, 0.0, slide_y));
        ops.push(op_do("LpSlide"));
        ops.push(Operation::new("Q", vec![]));
        if ann_form.is_some() {
            ops.push(Operation::new("q", vec![]));
            ops.push(op_cm(s_c, 0.0, 0.0, s_c, 0.0, slide_y));
            ops.push(op_do("LpAnn"));
            ops.push(Operation::new("Q", vec![]));
        }
        fill_rect(&mut ops, sw_c - 0.3, 0.0, 0.6, h_c, pal.divider);

        let mut cur_y = notes_header(
            &mut ops,
            p_num,
            part_idx + 1,
            total_parts,
            text_x,
            h_c - MARGIN,
            avail_text_w,
        );
        let mut links = Vec::new();
        for line in chunk {
            cur_y -= line.font_size;
            render_layout_line(
                &mut ops,
                &line,
                text_x,
                cur_y,
                avail_text_w,
                &pal,
                &mut links,
                unicode,
            );
            cur_y -= line.height - line.font_size;
        }
        if let (Some(sk), Some(scale)) = (sketch, sketch_scale) {
            push_styled_span(
                &mut ops,
                "Sketch",
                text_x,
                cur_y - 10.0,
                7.5,
                pal.muted,
                SpanStyle::default(),
                false,
            );
            draw_sketch_box(&mut ops, sk, text_x, cur_y - SKETCH_LABEL_H, scale, &pal);
        }
        ops.push(Operation::new("Q", vec![]));

        let bytes = Content { operations: ops }.encode()?;
        let content_id = pdf.add_object(Stream::new(dictionary! {}, bytes));
        let mut xobjects = dictionary! { "LpSlide" => slide_form };
        if let Some(a) = ann_form {
            xobjects.set("LpAnn", a);
        }
        for line in &chunk_lines {
            if let NoteLineKind::Image { name, id, .. } = &line.kind {
                xobjects.set(name.as_str(), *id);
            }
        }
        let resources = dictionary! {
            "Font" => note_font_resources(fonts, unicode),
            "XObject" => xobjects,
        };
        let bounds = real_array(&[0.0, 0.0, w_total * k, h_c * k]);
        let page_dict = dictionary! {
            "Type" => "Page",
            "Parent" => parent_id,
            "MediaBox" => bounds.clone(),
            "CropBox" => bounds,
            "Rotate" => 0,
            "Resources" => resources,
            "Contents" => content_id,
        };
        if part_idx == 0 {
            // Same object id: bookmarks and links that point to this page keep working.
            pdf.objects.insert(page_id, Object::Dictionary(page_dict));
            let [a, b, c, d, e, f] = geo.m;
            let scale = k * s_c;
            note_layouts::register_source_links(
                pdf,
                page_id,
                std::mem::take(&mut original_links),
                [
                    a * scale,
                    b * scale,
                    c * scale,
                    d * scale,
                    e * scale,
                    f * scale + slide_y * k,
                ],
            )?;
        } else {
            let new_id = pdf.add_object(page_dict);
            insert_page_after(pdf, last_id, new_id)?;
            last_id = new_id;
        }
        note_layouts::register_note_links(pdf, last_id, links, [k, 0.0, 0.0, k, 0.0, 0.0])?;
        register_fitted_textboxes(
            pdf,
            last_id,
            textboxes,
            0.0,
            slide_y * k,
            sw_c * k,
            sh_c * k,
        )?;
    }
    for (i, chunk) in overflow_chunks.iter().enumerate() {
        let page = add_printed_note_page(
            pdf,
            parent_id,
            &area,
            fonts,
            p_num,
            side_parts + i + 1,
            total_parts,
            chunk,
            unicode,
        )?;
        insert_page_after(pdf, last_id, page)?;
        last_id = page;
    }
    Ok((last_id, sketch_scale.is_some()))
}

fn page_textboxes(annotations: &[PageAnnotation]) -> Vec<&PageAnnotation> {
    annotations
        .iter()
        .filter(|annotation| annotation.kind == AnnotationKind::TextBox)
        .collect()
}

fn register_fitted_textboxes(
    pdf: &mut LoDocument,
    page: ObjectId,
    textboxes: &[&PageAnnotation],
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> lopdf::Result<()> {
    if textboxes.is_empty() {
        return Ok(());
    }
    let bounds = [x, y, x + width, y + height].map(|coord| coord as f32);
    crate::notes::export_textboxes(pdf, page, textboxes, Some(bounds))
}

fn export_vector(
    source_pdf: &Path,
    output_pdf: &Path,
    notes: &HashMap<u32, String>,
    annotations: &HashMap<u32, Vec<PageAnnotation>>,
    sketches: &HashMap<u32, SketchPage>,
    settings: &ExportSettings,
    hidden_pages: &std::collections::HashSet<u32>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pdf = crate::notes::load_clean_pdf(source_pdf)?;
    let pages: Vec<(u32, ObjectId)> = pdf.get_pages().into_iter().collect();
    if pages.is_empty() {
        return Err("the source PDF has no pages".into());
    }
    let include_ann = settings.content.includes_annotations();
    let include_notes = settings.content.includes_notes();

    for (n, id) in &pages {
        if hidden_pages.contains(n) {
            detach_page(&mut pdf, *id)?;
        }
    }

    let fonts = (
        embed_monospace_font(&mut pdf, "JetBrainsMono-Regular")?,
        embed_monospace_font(&mut pdf, "JetBrainsMono-Bold")?,
        embed_monospace_font(&mut pdf, "JetBrainsMono-Italic")?,
    );
    let unicode = UnicodeNoteFont::new(&mut pdf, include_notes.then_some(notes));
    let source_dir = source_pdf.parent().unwrap_or_else(|| Path::new("."));
    let ratio = (settings.slide_width_pct as f64 / 100.0).clamp(0.40, 0.80);
    let font_scale = (settings.base_font_size as f64 / 20.0).clamp(0.60, 1.65);
    let total_pages = pages.len() as u32;
    let media_dir = crate::audio::AudioDocIndex::media_dir_for_pdf(source_pdf).join("screenshots");
    let mut img_cache = HashMap::new();

    for (p_num, page_id) in pages {
        if hidden_pages.contains(&p_num) {
            continue;
        }
        let raw_note = if include_notes {
            notes.get(&p_num).map(String::as_str).unwrap_or("")
        } else {
            ""
        };
        let page_anns: &[PageAnnotation] = if include_ann {
            annotations.get(&p_num).map(|v| v.as_slice()).unwrap_or(&[])
        } else {
            &[]
        };
        let textboxes = page_textboxes(page_anns);
        // Sketches are part of the notes: they are exported whenever the notes are.
        let sketch = if include_notes {
            sketches.get(&p_num).and_then(prepare_sketch)
        } else {
            None
        };
        if raw_note.trim().is_empty() && page_anns.is_empty() && sketch.is_none() {
            crate::notes::export_textboxes(&mut pdf, page_id, &textboxes, None)?;
            continue; // untouched: identical to the original page
        }
        let geo = page_geo(&pdf, page_id).ok_or("cannot read the page size")?;
        let prepared = prepare_image_xobjects(&mut pdf, page_anns, &media_dir, &mut img_cache);

        // Without notes, a sketch that fits goes to the right of the slide.
        let sketch_beside_slide = settings.notes_layout.is_side_by_side()
            && raw_note.trim().is_empty()
            && sketch.as_ref().is_some_and(|sk| {
                plan_sketch_scale(
                    sk,
                    right_column_width(&geo, ratio),
                    sketch_column_height(column_top_y()),
                )
                .is_some()
            });
        let mut last_page = page_id;
        let mut sketch_placed = false;

        if !settings.notes_layout.is_side_by_side()
            || raw_note.trim().is_empty() && !sketch_beside_slide
        {
            crate::notes::export_textboxes(&mut pdf, page_id, &textboxes, None)?;
            if !page_anns.is_empty() {
                let form = make_annotation_form(
                    &mut pdf, page_anns, &prepared, fonts, geo.dw, geo.dh, 1.0,
                )?;
                overlay_page(&mut pdf, page_id, &geo, form)?;
            }
            if !raw_note.trim().is_empty() {
                for id in add_notes_layout(
                    &mut pdf,
                    page_id,
                    &geo,
                    fonts,
                    p_num,
                    raw_note,
                    settings.notes_layout,
                    font_scale,
                    &mut img_cache,
                    source_dir,
                    &unicode,
                )? {
                    insert_page_after(&mut pdf, last_page, id)?;
                    last_page = id;
                }
            }
        } else {
            let slide_form = make_slide_form(&mut pdf, page_id, &geo)?;
            let s_c = CANVAS_H / geo.dh;
            let ann_form = if page_anns.is_empty() {
                None
            } else {
                Some(make_annotation_form(
                    &mut pdf,
                    page_anns,
                    &prepared,
                    fonts,
                    geo.dw * s_c,
                    geo.dh * s_c,
                    s_c,
                )?)
            };
            let (last, placed) = build_notes_pages(
                &mut pdf,
                page_id,
                &geo,
                slide_form,
                ann_form,
                &textboxes,
                fonts,
                p_num,
                raw_note,
                sketch.as_ref(),
                ratio,
                font_scale,
                &mut img_cache,
                settings.notes_layout == ExportNotesLayout::SideBySideNotesOnlyOverflow,
                source_dir,
                &unicode,
            )?;
            last_page = last;
            sketch_placed = placed;
        }

        // Too big for the column (or the notes are long): a page of its own after the slide.
        if let (Some(sk), false) = (&sketch, sketch_placed) {
            append_sketch_page(&mut pdf, last_page, &geo, fonts, p_num, total_pages, sk)?;
        }
    }

    pdf.prune_objects();
    pdf.compress();
    pdf.save(output_pdf)?;
    Ok(())
}

pub(crate) fn publish_export(
    source: &Path,
    output: &Path,
    expected: &crate::notes::PdfStamp,
    observed_digest: Option<&str>,
    export: impl FnOnce(&Path) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let staged = output.with_file_name(format!(".lapis-export-{}.pdf", crate::docid::new_id()));
    let result = (|| {
        let check_source = || {
            if &crate::notes::pdf_stamp(source)? != expected {
                return Err(std::io::Error::other(
                    "The source PDF changed during export. Export again.",
                ));
            }
            Ok(())
        };
        check_source()?;
        if let Some(digest) = observed_digest
            && crate::notes::current_pdf_digest(source)? != digest
        {
            return Err(std::io::Error::other(
                "The source PDF changed since it was opened. Save to merge changes or reopen it before exporting.",
            ).into());
        }
        export(&staged)?;
        std::fs::OpenOptions::new()
            .write(true)
            .open(&staged)?
            .sync_all()?;
        crate::paths::replace_file_checked(&staged, output, check_source)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result
}

pub fn export_slides_with_notes(
    source_pdf: &Path,
    output_pdf: &Path,
    notes: &HashMap<u32, String>,
    annotations: &HashMap<u32, Vec<PageAnnotation>>,
    sketches: &HashMap<u32, SketchPage>,
    settings: &ExportSettings,
    hidden_pages: &std::collections::HashSet<u32>,
) -> Result<(), Box<dyn std::error::Error>> {
    match export_vector(
        source_pdf,
        output_pdf,
        notes,
        annotations,
        sketches,
        settings,
        hidden_pages,
    ) {
        Ok(()) => Ok(()),
        Err(e) => {
            eprintln!("Vector export failed ({e}); falling back to the rasterised export.");
            export_rasterized(
                source_pdf,
                output_pdf,
                notes,
                annotations,
                sketches,
                settings,
                hidden_pages,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ExportContent;
    use crate::test_support::{check_pdf_with_qpdf, isolated_dir};

    fn sample_pdf(path: &Path) {
        let mut doc = LoDocument::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(
            dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"},
        );
        let mut kids: Vec<Object> = Vec::new();
        // (width, height, /Rotate)
        for (i, (w, h, rot)) in [
            (612.0f32, 792.0f32, 0i64),
            (612.0, 792.0, 90),
            (400.0, 300.0, 0),
        ]
        .into_iter()
        .enumerate()
        {
            let ops = vec![
                Operation::new("rg", vec![0.7.into(), 0.85.into(), 1.0.into()]),
                Operation::new("re", vec![40.into(), 40.into(), 200.into(), 100.into()]),
                Operation::new("f", vec![]),
                Operation::new("BT", vec![]),
                Operation::new("rg", vec![0.into(), 0.into(), 0.into()]),
                Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), 24.into()]),
                Operation::new("Td", vec![50.into(), (h - 80.0).into()]),
                Operation::new(
                    "Tj",
                    vec![Object::string_literal(format!("Page {}", i + 1))],
                ),
                Operation::new("ET", vec![]),
            ];
            let content_id = doc.add_object(Stream::new(
                dictionary! {},
                Content { operations: ops }.encode().unwrap(),
            ));
            let mut page = dictionary! {
                "Type" => "Page", "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), w.into(), h.into()],
                "Resources" => dictionary! {"Font" => dictionary! {"F1" => font_id}},
                "Contents" => content_id,
            };
            if rot != 0 {
                page.set("Rotate", rot);
            }
            kids.push(doc.add_object(page).into());
        }
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {"Type" => "Pages", "Kids" => kids, "Count" => 3}),
        );
        let cat = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        doc.trailer.set("Root", cat);
        doc.save(path).unwrap();
    }

    fn page_sizes(path: &Path) -> Vec<(f32, f32)> {
        let d = MuDocument::open(path.to_str().unwrap()).unwrap();
        (0..d.page_count().unwrap())
            .map(|i| {
                let b = d.load_page(i).unwrap().bounds().unwrap();
                (b.x1 - b.x0, b.y1 - b.y0)
            })
            .collect()
    }

    /// (width, height, stride, RGB samples) at 1 px = 1 pt.
    fn render(path: &Path, index: i32) -> (usize, usize, usize, Vec<u8>) {
        let d = MuDocument::open(path.to_str().unwrap()).unwrap();
        let p = d.load_page(index).unwrap();
        let pix = p
            .to_pixmap(
                &Matrix::new_scale(1.0, 1.0),
                &Colorspace::device_rgb(),
                false,
                false,
            )
            .unwrap();
        (
            pix.width() as usize,
            pix.height() as usize,
            pix.stride() as usize,
            pix.samples().to_vec(),
        )
    }

    fn px(img: &(usize, usize, usize, Vec<u8>), x: usize, y: usize) -> (u8, u8, u8) {
        let i = y * img.2 + x * 3;
        (img.3[i], img.3[i + 1], img.3[i + 2])
    }

    fn ann(kind: AnnotationKind, color: [u8; 3], pts: &[(f32, f32)], width: f32) -> PageAnnotation {
        PageAnnotation {
            kind,
            color,
            points: pts.to_vec(),
            text: String::new(),
            font_size: 18.0,
            bold: false,
            italic: false,
            stroke_width: width,
            widths: Vec::new(),
            native_source: None,
        }
    }

    fn stroke_for_export(widths: Vec<f32>) -> PageAnnotation {
        PageAnnotation {
            kind: AnnotationKind::Freehand,
            color: [10, 20, 30],
            points: vec![(0.1, 0.5), (0.3, 0.5), (0.5, 0.5), (0.7, 0.5)],
            widths,
            text: String::new(),
            font_size: 18.0,
            bold: false,
            italic: false,
            stroke_width: 4.0,
            native_source: None,
        }
    }

    fn line_widths(ann: &PageAnnotation, k: f64) -> Vec<f64> {
        let mut ops = Vec::new();
        draw_pdf_annotations(&mut ops, std::slice::from_ref(ann), &Default::default(), 0.0, 0.0, 200.0, 100.0, k);
        ops.iter()
            .filter(|op| op.operator == "w")
            .map(|op| op.operands[0].as_float().unwrap() as f64)
            .collect()
    }

    #[test]
    fn a_pressure_stroke_is_exported_with_its_varying_width() {
        // Constant width: one line width for the stroke, as before.
        assert_eq!(line_widths(&stroke_for_export(Vec::new()), 1.0), vec![4.0]);
        // Varying width: one per segment, the mean of its two ends, scaled with the page.
        let varying = stroke_for_export(vec![0.5, 1.0, 1.5, 2.0]);
        // (The first width is the nominal one, set before the segments set their own.)
        let widths = line_widths(&varying, 1.0);
        assert_eq!(widths.len(), 4, "{widths:?}");
        for (got, want) in widths[1..].iter().zip([3.0, 5.0, 7.0]) {
            assert!((got - want).abs() < 1e-3, "{widths:?}");
        }
        let scaled = line_widths(&varying, 2.0);
        assert!((scaled.last().unwrap() - 14.0).abs() < 1e-3, "{scaled:?}");
        // A pressure dot is a zero-length segment, as wide as it was pressed.
        let mut dot = stroke_for_export(vec![1.5, 1.5]);
        dot.points = vec![(0.4, 0.4), (0.4, 0.4)];
        assert_eq!(line_widths(&dot, 1.0).last(), Some(&6.0));
    }

    #[test]
    fn vector_export_keeps_pages_sizes_widths_and_modes() {
        let root = isolated_dir!(vector_export_keeps_pages_sizes_widths_and_modes);
        let src = root.join("src.pdf");
        sample_pdf(&src);

        let mut notes = HashMap::new();
        notes.insert(
            2u32,
            "# Title\n\nSome **bold** note about page two.".to_string(),
        );
        let mut anns: HashMap<u32, Vec<PageAnnotation>> = HashMap::new();
        anns.insert(
            1,
            vec![
                ann(
                    AnnotationKind::Freehand,
                    [255, 0, 0],
                    &[(0.1, 0.5), (0.9, 0.5)],
                    10.0,
                ),
                ann(
                    AnnotationKind::Highlight,
                    [255, 255, 0],
                    &[(0.1, 0.2), (0.5, 0.25)],
                    2.0,
                ),
                ann(
                    AnnotationKind::Tape,
                    [0, 0, 255],
                    &[(0.6, 0.6), (0.9, 0.7)],
                    2.0,
                ),
            ],
        );
        anns.insert(
            2,
            vec![ann(
                AnnotationKind::Rect,
                [0, 200, 0],
                &[(0.1, 0.1), (0.3, 0.2)],
                6.0,
            )],
        );
        let hidden = std::collections::HashSet::new();
        let run = |content: ExportContent,
                   hidden: &std::collections::HashSet<u32>,
                   notes: &HashMap<u32, String>| {
            let out = root.join(format!("out_{:?}.pdf", content));
            let cfg = ExportSettings {
                notes_layout: ExportNotesLayout::SideBySide,
                content,
                ..Default::default()
            };
            export_slides_with_notes(&src, &out, notes, &anns, &HashMap::new(), &cfg, hidden)
                .unwrap();
            out
        };

        // ── annotations + notes ──
        let out = run(ExportContent::AnnotationsAndNotes, &hidden, &notes);
        check_pdf_with_qpdf(&out);
        let sizes = page_sizes(&out);
        assert_eq!(sizes.len(), 3);
        assert_eq!(
            sizes[0],
            (612.0, 792.0),
            "page without notes keeps the original size"
        );
        assert_eq!(sizes[2], (400.0, 300.0));
        // page 2 is /Rotate 90 -> displayed 792 x 612; the page keeps its size and the slide is
        // scaled to the configured share of the width (75 % by default)
        assert!(
            (sizes[1].0 - 792.0).abs() < 1.0,
            "width = original page width: {:?}",
            sizes[1]
        );
        assert!(
            (sizes[1].1 - 612.0).abs() < 0.6,
            "height = original page height: {:?}",
            sizes[1]
        );

        // untouched page 3 is pixel-identical to the original
        assert_eq!(render(&out, 2).3, render(&src, 2).3);

        // page 1: pen width = the width chosen in the app (10 pt), full-opacity colour
        let p1 = render(&out, 0);
        let red_rows = (380..412)
            .filter(|&y| {
                let (r, g, b) = px(&p1, 306, y);
                r > 200 && g < 80 && b < 80
            })
            .count();
        assert!((9..=12).contains(&red_rows), "pen thickness {red_rows}");
        // highlight: translucent (yellow tint over white, not opaque yellow)
        let (_, _, hb) = px(&p1, 183, 178);
        assert!(
            (120..200).contains(&hb),
            "highlight alpha, blue channel = {hb}"
        );
        // occlusion tape: (almost) opaque
        let (tr, _, tb) = px(&p1, 459, 515);
        assert!(tr < 25 && tb > 230, "tape should cover the page: {tr},{tb}");

        // page 2 composite: the slide (light-blue rectangle of 200 x 100 pt on the original) is
        // drawn at 75 % of its size in the left part, nothing of it is in the notes column
        let comp = render(&out, 1);
        let split = (792.0 * 0.75) as usize;
        let is_blue =
            |p: (u8, u8, u8)| p.0 > 150 && p.0 < 210 && p.1 > 200 && p.1 < 240 && p.2 > 240;
        let blue_left = (0..comp.1)
            .flat_map(|y| (0..split - 4).map(move |x| (x, y)))
            .filter(|&(x, y)| is_blue(px(&comp, x, y)))
            .count();
        let blue_right = (0..comp.1)
            .flat_map(|y| (split + 4..comp.0).map(move |x| (x, y)))
            .filter(|&(x, y)| is_blue(px(&comp, x, y)))
            .count();
        let expected = 200.0 * 100.0 * 0.75 * 0.75;
        assert!(
            (blue_left as f64 - expected).abs() < expected * 0.15,
            "scaled slide: {blue_left} blue px, expected about {expected}"
        );
        assert_eq!(blue_right, 0, "the slide stays out of the notes column");

        // ── annotations only: notes are not exported, page 2 keeps its size and shows the annotation
        //    exactly where it belongs even though the page is rotated ──
        let out = run(ExportContent::Annotations, &hidden, &notes);
        let sizes = page_sizes(&out);
        assert_eq!(sizes[1], (792.0, 612.0));
        let r = render(&out, 1);
        let green = (55..68).any(|y| {
            let (rr, g, b) = px(&r, 158, y);
            rr < 60 && g > 150 && b < 60
        });
        assert!(green, "rect annotation on the rotated page");
        let o = render(&src, 1);
        assert!(!(55..68).any(|y| px(&o, 158, y).1 > 150 && px(&o, 158, y).0 < 60));

        // ── notes only: annotations are not drawn, page 1 stays identical ──
        let out = run(ExportContent::Notes, &hidden, &notes);
        assert_eq!(render(&out, 0).3, render(&src, 0).3);
        assert!((page_sizes(&out)[1].1 - 612.0).abs() < 0.6);

        // ── hidden pages are removed ──
        let mut hide = std::collections::HashSet::new();
        hide.insert(3u32);
        let out = run(ExportContent::AnnotationsAndNotes, &hide, &notes);
        assert_eq!(page_sizes(&out).len(), 2);

        // ── long notes continue on extra pages ──
        let mut long = HashMap::new();
        long.insert(
            2u32,
            (0..220)
                .map(|i| format!("line number {i}"))
                .collect::<Vec<_>>()
                .join("\n\n"),
        );
        let out = run(ExportContent::Notes, &hidden, &long);
        assert!(page_sizes(&out).len() > 3);

        // ── fallback (used for files lopdf cannot process) still produces a valid PDF ──
        let fb = root.join("fallback.pdf");
        let cfg = ExportSettings::default();
        export_rasterized(&src, &fb, &notes, &anns, &HashMap::new(), &cfg, &hidden).unwrap();
        check_pdf_with_qpdf(&fb);
        let fb_sizes = page_sizes(&fb);
        assert_eq!(fb_sizes.len(), 3);
        assert!(fb_sizes.iter().all(|s| *s == (960.0, 540.0)));
    }

    #[test]
    fn export_keeps_previous_output_if_source_changes_during_the_job() {
        use std::io::Write as _;

        let root = isolated_dir!(export_keeps_previous_output_if_source_changes_during_the_job);
        let source = root.join("source.pdf");
        let output = root.join("output.pdf");
        sample_pdf(&source);
        std::fs::write(&output, b"previous export").unwrap();
        let expected = crate::notes::pdf_stamp(&source).unwrap();
        let observed = crate::notes::current_pdf_digest(&source).unwrap();
        let result = publish_export(&source, &output, &expected, None, |staged| {
            std::fs::copy(&source, staged)?;
            std::fs::OpenOptions::new()
                .append(true)
                .open(&source)?
                .write_all(b"\n")?;
            Ok(())
        });
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("changed during export")
        );
        assert_eq!(std::fs::read(&output).unwrap(), b"previous export");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
        let current_stamp = crate::notes::pdf_stamp(&source).unwrap();
        let result = publish_export(&source, &output, &current_stamp, Some(&observed), |_| {
            panic!("A stale study snapshot was passed to the exporter");
        });
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("changed since it was opened")
        );
        assert_eq!(std::fs::read(&output).unwrap(), b"previous export");
    }

    // ───────────────────────────── sketches in the export ─────────────────────────────

    fn sketch_with(strokes: Vec<PageAnnotation>) -> SketchPage {
        let mut sk = SketchPage::default();
        sk.strokes = strokes;
        sk
    }

    /// A thick red horizontal bar, `len` units wide.
    fn red_bar(len: f32) -> Vec<PageAnnotation> {
        vec![ann(
            AnnotationKind::Line,
            [255, 0, 0],
            &[(20.0, 40.0), (20.0 + len, 40.0)],
            14.0,
        )]
    }

    fn is_red(p: (u8, u8, u8)) -> bool {
        p.0 > 200 && p.1 < 70 && p.2 < 70
    }

    fn has_red(
        img: &(usize, usize, usize, Vec<u8>),
        xs: std::ops::Range<usize>,
        ys: std::ops::Range<usize>,
    ) -> bool {
        ys.into_iter()
            .any(|y| xs.clone().any(|x| is_red(px(img, x, y))))
    }

    struct SketchEnv {
        root: std::path::PathBuf,
        src: std::path::PathBuf,
    }

    fn sketch_env(root: std::path::PathBuf) -> SketchEnv {
        let src = root.join("src.pdf");
        sample_pdf(&src);
        SketchEnv { root, src }
    }

    fn export_with(
        env: &SketchEnv,
        name: &str,
        content: ExportContent,
        notes: &HashMap<u32, String>,
        sketches: &HashMap<u32, SketchPage>,
    ) -> std::path::PathBuf {
        let out = env.root.join(format!("{name}.pdf"));
        let cfg = ExportSettings {
            content,
            ..Default::default()
        };
        export_slides_with_notes(
            &env.src,
            &out,
            notes,
            &HashMap::new(),
            sketches,
            &cfg,
            &std::collections::HashSet::new(),
        )
        .unwrap();
        out
    }

    #[test]
    fn prepare_sketch_crops_to_the_drawing_and_normalizes() {
        let mut sk = sketch_with(vec![
            ann(
                AnnotationKind::Line,
                [0, 0, 0],
                &[(100.0, 200.0), (300.0, 200.0)],
                4.0,
            ),
            // Unsupported kinds and empty text boxes are ignored.
            ann(
                AnnotationKind::Highlight,
                [0, 0, 0],
                &[(900.0, 900.0), (950.0, 950.0)],
                2.0,
            ),
        ]);
        let mut empty_text = ann(
            AnnotationKind::TextBox,
            [0, 0, 0],
            &[(800.0, 800.0), (900.0, 800.0)],
            2.0,
        );
        empty_text.text = "  ".into();
        sk.strokes.push(empty_text);

        let lay = prepare_sketch(&sk).unwrap();
        assert!((lay.origin.0 - (100.0 - 2.0 - SKETCH_CROP_PAD)).abs() < 0.01);
        assert!((lay.w - (200.0 + 4.0 + 2.0 * SKETCH_CROP_PAD)).abs() < 0.01);
        assert_eq!(lay.strokes.len(), 1);
        assert!(
            lay.strokes[0]
                .points
                .iter()
                .all(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y))
        );

        assert!(
            prepare_sketch(&SketchPage::default()).is_none(),
            "an empty sketch is not exported"
        );
    }

    #[test]
    fn text_boxes_are_part_of_the_cropped_area() {
        let mut t = ann(
            AnnotationKind::TextBox,
            [0, 0, 0],
            &[(50.0, 50.0), (290.0, 50.0)],
            2.0,
        );
        t.text = "a fairly long text that will wrap on several lines inside its box ".repeat(3);
        t.font_size = 16.0;
        let lay = prepare_sketch(&sketch_with(vec![t])).unwrap();
        assert!(
            lay.h > 100.0,
            "the height of the wrapped text counts: {}",
            lay.h
        );
    }

    #[test]
    fn small_sketches_fit_the_column_and_big_ones_do_not() {
        let small = prepare_sketch(&sketch_with(red_bar(100.0))).unwrap();
        let big = prepare_sketch(&sketch_with(red_bar(1500.0))).unwrap();
        assert!(plan_sketch_scale(&small, 200.0, 300.0).is_some());
        assert!(plan_sketch_scale(&big, 200.0, 300.0).is_none());
        assert!(
            plan_sketch_scale(&small, 200.0, 20.0).is_none(),
            "no height left"
        );
    }

    #[test]
    fn sketch_without_notes_goes_to_the_right_of_the_slide() {
        let env = sketch_env(isolated_dir!(sketch_without_notes_goes_to_the_right_of_the_slide));
        let mut sketches = HashMap::new();
        sketches.insert(3u32, sketch_with(red_bar(120.0)));
        let out = export_with(
            &env,
            "o",
            ExportContent::AnnotationsAndNotes,
            &HashMap::new(),
            &sketches,
        );
        assert_eq!(page_sizes(&out).len(), 3, "no extra page");
        let size = page_sizes(&out)[2];
        assert!(
            (size.0 - 400.0).abs() < 1.0 && (size.1 - 300.0).abs() < 0.6,
            "same page size: {size:?}"
        );
        let img = render(&out, 2);
        let split = (400.0 * 0.75) as usize; // the slide takes 75 % of the width by default
        assert!(
            has_red(&img, split + 4..396, 10..290),
            "sketch in the right column"
        );
        assert!(!has_red(&img, 0..split - 4, 0..300), "none on the slide");
    }

    #[test]
    fn sketch_goes_under_short_notes_on_the_same_page() {
        let env = sketch_env(isolated_dir!(sketch_goes_under_short_notes_on_the_same_page));
        let mut notes = HashMap::new();
        notes.insert(1u32, "A short note.".to_string());
        let mut sketches = HashMap::new();
        sketches.insert(1u32, sketch_with(red_bar(60.0)));
        let out = export_with(
            &env,
            "o",
            ExportContent::AnnotationsAndNotes,
            &notes,
            &sketches,
        );
        assert_eq!(page_sizes(&out).len(), 3);
        let img = render(&out, 0);
        let split = (612.0 * 0.75) as usize;
        assert!(has_red(&img, split + 4..608, 60..780));
        // The note text comes first: the top of the column holds no sketch ink.
        assert!(!has_red(&img, split + 4..608, 0..40));
    }

    #[test]
    fn long_notes_move_the_sketch_to_a_page_after() {
        let env = sketch_env(isolated_dir!(long_notes_move_the_sketch_to_a_page_after));
        let mut notes = HashMap::new();
        notes.insert(
            1u32,
            (0..220)
                .map(|i| format!("line number {i}"))
                .collect::<Vec<_>>()
                .join("\n\n"),
        );
        let mut sketches = HashMap::new();
        sketches.insert(1u32, sketch_with(red_bar(60.0)));
        let without = export_with(&env, "a", ExportContent::Notes, &notes, &HashMap::new());
        let with = export_with(&env, "b", ExportContent::Notes, &notes, &sketches);
        let (n0, n1) = (page_sizes(&without).len(), page_sizes(&with).len());
        assert_eq!(n1, n0 + 1, "exactly one page more");
        // It comes right after the last notes page of that slide, and holds the sketch.
        let notes_pages = n0 - 2; // pages 2 and 3 are not part of slide 1
        let sketch_page = render(&with, notes_pages as i32);
        assert!(has_red(&sketch_page, 0..sketch_page.0, 0..sketch_page.1));
        assert!(!has_red(
            &render(&with, notes_pages as i32 - 1),
            0..400,
            0..780
        ));
        // Pages of the other slides keep their order.
        assert_eq!(page_sizes(&with)[n1 - 1], (400.0, 300.0));
    }

    #[test]
    fn a_big_sketch_gets_a_page_of_its_own_after_its_slide() {
        let env = sketch_env(isolated_dir!(a_big_sketch_gets_a_page_of_its_own_after_its_slide));
        let mut sketches = HashMap::new();
        sketches.insert(1u32, sketch_with(red_bar(1500.0)));
        let out = export_with(
            &env,
            "o",
            ExportContent::AnnotationsAndNotes,
            &HashMap::new(),
            &sketches,
        );
        let sizes = page_sizes(&out);
        assert_eq!(sizes.len(), 4);
        // Same size as the slide page (the canvas width is rounded to whole units).
        assert!(
            (sizes[1].0 - 612.0).abs() < 1.0 && (sizes[1].1 - 792.0).abs() < 0.6,
            "{:?}",
            sizes[1]
        );
        let img = render(&out, 1);
        assert!(has_red(&img, 0..img.0, 0..img.1));
        // The slide page itself is untouched.
        assert_eq!(render(&out, 0).3, render(&env.src, 0).3);
    }

    #[test]
    fn sketches_follow_the_notes_in_the_export_settings() {
        let env = sketch_env(isolated_dir!(sketches_follow_the_notes_in_the_export_settings));
        let mut sketches = HashMap::new();
        sketches.insert(3u32, sketch_with(red_bar(120.0)));
        let out = export_with(
            &env,
            "o",
            ExportContent::Annotations,
            &HashMap::new(),
            &sketches,
        );
        assert_eq!(page_sizes(&out).len(), 3);
        // Annotations only: the page stays pixel-identical to the original.
        assert_eq!(render(&out, 2).3, render(&env.src, 2).3);
        // And nothing is added when there are no sketches at all.
        let out = export_with(
            &env,
            "p",
            ExportContent::AnnotationsAndNotes,
            &HashMap::new(),
            &HashMap::new(),
        );
        assert_eq!(render(&out, 2).3, render(&env.src, 2).3);
    }

    // ───────────────────────── screenshots and snips in the notes ─────────────────────────

    fn write_png(path: &Path, w: u32, h: u32, rgb: [u8; 3]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let buf: Vec<u8> = (0..w * h).flat_map(|_| rgb).collect();
        image::save_buffer(path, &buf, w, h, image::ColorType::Rgb8).unwrap();
    }

    #[test]
    fn markdown_images_are_parsed_and_resolved() {
        assert_eq!(
            parse_markdown_image("![Snip p.3](file:///a/b.png)"),
            Some(("Snip p.3", "file:///a/b.png"))
        );
        assert_eq!(
            parse_markdown_image("![x](/a/b.png \"title\")"),
            Some(("x", "/a/b.png"))
        );
        assert_eq!(parse_markdown_image("text ![x](y)"), None);
        assert_eq!(parse_markdown_image("![x]()"), None);

        assert_eq!(
            note_image_path("file:///home/me/My%20Docs/a.png").unwrap(),
            Path::new("/home/me/My Docs/a.png")
        );
        assert_eq!(
            note_image_path("file:///home/me/My Docs/a.png").unwrap(),
            Path::new("/home/me/My Docs/a.png")
        );
        assert_eq!(
            note_image_path("file:///C:/Users/me/a.png").unwrap(),
            Path::new("C:/Users/me/a.png")
        );
        assert!(note_image_path("https://example.com/a.png").is_none());
        assert!(note_image_path("relative/a.png").is_none());
    }

    #[test]
    fn screenshots_and_snips_in_the_notes_are_exported() {
        let env = sketch_env(isolated_dir!(screenshots_and_snips_in_the_notes_are_exported));
        // A folder with a space, as the app writes it (the snip link is not percent-encoded).
        let shot = env.root.join("my shots").join("shot.png");
        let snip = env.root.join("my shots").join("snip.png");
        write_png(&shot, 200, 200, [255, 0, 0]);
        write_png(&snip, 200, 200, [255, 0, 0]);
        // Use the same URI builders as the app, including Windows drive-letter paths.
        let encoded = crate::screenshots::markdown_image(&shot);
        let raw = format!("![Snip p.1]({})", crate::paths::file_uri(&snip));
        // Verify both forms resolve to the original files before testing the rendering.
        for (markdown, original) in [(&encoded, &shot), (&raw, &snip)] {
            let (_, url) = parse_markdown_image(markdown).unwrap();
            let resolved = note_image_path(url).unwrap();
            assert_eq!(
                std::fs::canonicalize(&resolved).unwrap(),
                std::fs::canonicalize(original).unwrap()
            );
        }

        // Only the screenshot (percent-encoded) and a missing file.
        let mut notes = HashMap::new();
        notes.insert(
            1u32,
            format!("Intro\n\n{encoded}\n\n![gone](file:///does/not/exist.png)\n"),
        );
        let out = export_with(
            &env,
            "a",
            ExportContent::AnnotationsAndNotes,
            &notes,
            &HashMap::new(),
        );
        let img = render(&out, 0);
        let split = (612.0 * 0.75) as usize;
        assert!(
            has_red(&img, split + 4..608, 30..780),
            "screenshot in the notes column"
        );
        assert!(!has_red(&img, 0..split - 4, 0..792), "nothing on the slide");

        // Only the snip (raw path with a space).
        notes.insert(1u32, format!("{raw}\n"));
        let out = export_with(&env, "b", ExportContent::Notes, &notes, &HashMap::new());
        assert!(
            has_red(&render(&out, 0), split + 4..608, 30..780),
            "snip in the notes column"
        );

        // Without notes in the export the images are not exported either.
        let out = export_with(
            &env,
            "c",
            ExportContent::Annotations,
            &notes,
            &HashMap::new(),
        );
        assert_eq!(render(&out, 0).3, render(&env.src, 0).3);

        // The rasterised fallback draws them too.
        let fb = env.root.join("fb.pdf");
        export_rasterized(
            &env.src,
            &fb,
            &notes,
            &HashMap::new(),
            &HashMap::new(),
            &ExportSettings::default(),
            &std::collections::HashSet::new(),
        )
        .unwrap();
        let (split_x, _, _) = compute_export_geometry(ExportSettings::default().slide_width_pct);
        let img = render(&fb, 0);
        assert!(
            has_red(&img, split_x as usize + 10..950, 30..520),
            "image in the fallback export"
        );
    }

    #[test]
    fn notes_layouts_keep_images_text_links_and_sketches_in_vector_and_raster_exports() {
        let env = sketch_env(isolated_dir!(
            notes_layouts_keep_images_text_links_and_sketches_in_vector_and_raster_exports
        ));
        let mut source = LoDocument::load(&env.src).unwrap();
        let page = source.get_pages()[&2];
        let source_link = source.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Link",
            "Rect" => real_array(&[40.0, 30.0, 80.0, 50.0]),
            "Border" => real_array(&[0.0, 0.0, 0.0]),
            "A" => dictionary! {
                "S" => "URI",
                "URI" => Object::string_literal("https://example.com/slide"),
            },
        });
        source
            .get_object_mut(page)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("Annots", vec![Object::Reference(source_link)]);
        source.save(&env.src).unwrap();
        let image = env.root.join("note.png");
        write_png(&image, 80, 60, [0, 255, 0]);
        let image_md = crate::screenshots::markdown_image(&image);
        let notes = HashMap::from([(
            2,
            format!(
                "# Integration notes\n\n**Bold** and *italic* with $x^2$. [Reference](https://example.com/item(2))\n\n~~~sh\necho ok\n~~~\n\n{image_md}"
            ),
        )]);
        let sketches = HashMap::from([(2, sketch_with(red_bar(95.0)))]);
        let none = HashMap::new();
        let hidden = std::collections::HashSet::new();
        for raster in [false, true] {
            for layout in ExportNotesLayout::ALL {
                let cfg = ExportSettings {
                    notes_layout: layout,
                    ..Default::default()
                };
                let out = env.root.join(format!("{raster}-{layout:?}.pdf"));
                let export = if raster {
                    export_rasterized
                } else {
                    export_vector
                };
                export(&env.src, &out, &notes, &none, &sketches, &cfg, &hidden).unwrap();
                check_pdf_with_qpdf(&out);
                let doc = LoDocument::load(&out).unwrap();
                let sizes = page_sizes(&out);
                let old_slide_size = if raster {
                    (960.0, 540.0)
                } else {
                    (792.0, 612.0)
                };
                let mupdf = MuDocument::open(out.to_str().unwrap()).unwrap();
                let copied_text = (0..mupdf.page_count().unwrap())
                    .map(|i| {
                        mupdf
                            .load_page(i)
                            .unwrap()
                            .text(mupdf::TextExtractOptions::default())
                            .unwrap()
                    })
                    .collect::<String>();
                let annots: Vec<_> = doc
                    .get_pages()
                    .into_values()
                    .flat_map(|id| doc.get_page_annotations(id).unwrap_or_default())
                    .collect();
                if !raster {
                    let slide = doc.get_pages()[&2];
                    let slide_annots = doc.get_page_annotations(slide).unwrap();
                    let link = slide_annots
                        .iter()
                        .find(|annot| {
                            annot
                                .get(b"A")
                                .and_then(Object::as_dict)
                                .and_then(|action| action.get(b"URI"))
                                .and_then(Object::as_str)
                                .is_ok_and(|uri| uri == b"https://example.com/slide")
                        })
                        .expect("source slide link survives vector export");
                    let rect: Vec<_> = link
                        .get(b"Rect")
                        .unwrap()
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter_map(obj_num)
                        .collect();
                    if layout.is_side_by_side() {
                        assert_ne!(rect, [40.0, 30.0, 80.0, 50.0]);
                    } else {
                        assert_eq!(rect, [40.0, 30.0, 80.0, 50.0]);
                    }
                }
                if layout == ExportNotesLayout::PdfComments {
                    assert_eq!(sizes[1], old_slide_size);
                    let comment = annots
                        .iter()
                        .find(|annot| {
                            annot.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Text")
                        })
                        .unwrap();
                    assert!(comment.get(b"T").is_err());
                    assert!(comment.get(b"M").unwrap().as_datetime().is_some());
                    let bytes = comment.get(b"Contents").unwrap().as_str().unwrap();
                    assert!(bytes.starts_with(&[0xfe, 0xff]));
                    let text = String::from_utf16(
                        &bytes[2..]
                            .chunks_exact(2)
                            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                            .collect::<Vec<_>>(),
                    )
                    .unwrap();
                    assert!(text.contains("Integration notes"));
                    assert!(text.contains("following page"));
                    assert_eq!(sizes.len(), 5, "image and sketch get following pages");
                } else {
                    let text = copied_text.split_whitespace().collect::<Vec<_>>().join(" ");
                    assert!(
                        text.contains("Integration notes"),
                        "{raster} {layout:?}: {text}"
                    );
                    assert!(text.contains("Bold and italic with x²"), "{text}");
                    assert!(text.contains("echo ok"));
                    assert!(annots.iter().any(|annot| {
                        annot
                            .get(b"A")
                            .and_then(Object::as_dict)
                            .and_then(|action| action.get(b"URI"))
                            .and_then(Object::as_str)
                            .is_ok_and(|uri| uri == b"https://example.com/item(2)")
                    }));
                    if layout == ExportNotesLayout::BelowSlide {
                        assert_eq!(sizes[1].0, old_slide_size.0);
                        assert!(sizes[1].1 > old_slide_size.1);
                        if !raster {
                            let original = render(&env.src, 1);
                            let extended = render(&out, 1);
                            assert_eq!(original.2, extended.2);
                            assert_eq!(original.3.as_slice(), &extended.3[..original.3.len()]);
                        }
                    } else if layout == ExportNotesLayout::FollowingPage {
                        assert_eq!(sizes[1], old_slide_size);
                        assert_eq!(sizes.len(), 5, "one notes page and one sketch page");
                    }
                }
                let study_pages: Vec<_> = (1..sizes.len() - 1)
                    .map(|i| render(&out, i as i32))
                    .collect();
                for color in [[0, 255, 0], [255, 0, 0]] {
                    assert!(
                        study_pages
                            .iter()
                            .any(|page| page.3.chunks_exact(3).any(|px| px == color)),
                        "{raster} {layout:?}: missing {color:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn print_export_renders_commonmark_blocks_and_embeds_math_symbols() {
        let env = sketch_env(isolated_dir!(
            print_export_renders_commonmark_blocks_and_embeds_math_symbols
        ));
        let note = r#"    echo '$x$'

Setext title
============

> A **bold quote** with ~~crossed text~~.

4. First ordered item
   - [x] Nested task

| Symbol | Value |
|:-------|------:|
| Greek  | $\alpha + \beta$ |

A reference link [Example][ref] and a note[^proof].

Flashcard front :: Flashcard answer.

Q: Which city is the capital?
A: Rome
A: Turin

$$\frac{1}{\sqrt{x^2}}$$

[^proof]: Footnote body.

[ref]: https://example.com/reference
"#;
        for raster in [false, true] {
            let output = env.root.join(format!("markdown-{raster}.pdf"));
            let settings = ExportSettings {
                notes_layout: ExportNotesLayout::FollowingPage,
                ..Default::default()
            };
            let export = if raster {
                export_rasterized
            } else {
                export_vector
            };
            export(
                &env.src,
                &output,
                &HashMap::from([(1, note.to_string())]),
                &HashMap::new(),
                &HashMap::new(),
                &settings,
                &Default::default(),
            )
            .unwrap();
            check_pdf_with_qpdf(&output);
            let doc = MuDocument::open(output.to_str().unwrap()).unwrap();
            let text = (0..doc.page_count().unwrap())
                .map(|i| {
                    doc.load_page(i)
                        .unwrap()
                        .text(mupdf::TextExtractOptions::default())
                        .unwrap()
                })
                .collect::<String>();
            let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                compact.contains("Flashcard front Flashcard answer."),
                "{text}"
            );
            assert!(!text.contains("Flashcard front ::"));
            for expect in [
                "echo '$x$'",
                "Setext title",
                "bold quote with crossed text",
                "4. First ordered item",
                "[x] Nested task",
                "Symbol",
                "Value",
                "Which city is the capital?",
                "Correct answer",
                "Rome",
                "Other choices",
                "Turin",
                "α + β",
                "(1/√(x²))",
                "Footnote body",
            ] {
                assert!(
                    compact.contains(expect),
                    "{raster} missing {expect:?} in {text:?}"
                );
            }
            let pdf = LoDocument::load(&output).unwrap();
            assert!(
                pdf.get_pages()
                    .into_values()
                    .flat_map(|page| pdf.get_page_annotations(page).unwrap())
                    .any(|annotation| {
                        annotation
                            .get(b"A")
                            .and_then(Object::as_dict)
                            .and_then(|action| action.get(b"URI"))
                            .and_then(Object::as_str)
                            .is_ok_and(|uri| uri == b"https://example.com/reference")
                    })
            );
        }
    }

    #[test]
    fn export_includes_each_textbox_once_as_a_native_annotation() {
        let env = sketch_env(isolated_dir!(
            export_includes_each_textbox_once_as_a_native_annotation
        ));
        let notes = HashMap::from([(1, "A page note".to_string())]);
        let mut annotation = ann(
            AnnotationKind::TextBox,
            [10, 10, 10],
            &[(0.2, 0.2), (0.6, 0.4)],
            2.0,
        );
        annotation.text = "NativeOnlyTextbox".into();
        let annotations = HashMap::from([(1, vec![annotation])]);
        let _ = crate::notes::load_doc_data(&env.src);
        crate::notes::commit_doc_data(
            &env.src,
            &notes,
            &annotations,
            Default::default(),
            &HashMap::new(),
        )
        .unwrap();
        for raster in [false, true] {
            let export = if raster {
                export_rasterized
            } else {
                export_vector
            };
            for layout in ExportNotesLayout::ALL {
                let settings = ExportSettings {
                    notes_layout: layout,
                    ..Default::default()
                };
                let path = env.root.join(format!("textboxes-{raster}-{layout:?}.pdf"));
                export(
                    &env.src,
                    &path,
                    &notes,
                    &annotations,
                    &HashMap::new(),
                    &settings,
                    &Default::default(),
                )
                .unwrap();
                check_pdf_with_qpdf(&path);
                let pdf = LoDocument::load(&path).unwrap();
                let page = pdf.get_pages()[&1];
                let native = pdf.get_page_annotations(page).unwrap();
                let textboxes = native
                    .iter()
                    .filter(|dict| {
                        dict.get(b"Subtype")
                            .and_then(Object::as_name)
                            .is_ok_and(|kind| kind == b"FreeText")
                    })
                    .collect::<Vec<_>>();
                assert_eq!(textboxes.len(), 1, "{raster} {layout:?}");
                assert!(textboxes[0].get(b"AP").is_ok());
                let appearances = pdf
                    .objects
                    .values()
                    .filter_map(|obj| obj.as_stream().ok())
                    .filter(|stream| {
                        stream.get_plain_content().is_ok_and(|data| {
                            memchr::memmem::find(&data, b"NativeOnlyTextbox").is_some()
                        })
                    })
                    .count();
                assert_eq!(
                    appearances, 1,
                    "the native appearance is the only rendered text"
                );
                let popup_count = native
                    .iter()
                    .filter(|dict| {
                        dict.get(b"Subtype")
                            .and_then(Object::as_name)
                            .is_ok_and(|kind| kind == b"Text")
                    })
                    .count();
                assert_eq!(
                    popup_count,
                    usize::from(layout == ExportNotesLayout::PdfComments)
                );
            }
        }
    }

    #[test]
    fn side_by_side_overflow_reflows_notes_and_keeps_the_original_page_once() {
        let env = sketch_env(isolated_dir!(
            side_by_side_overflow_reflows_notes_and_keeps_the_original_page_once
        ));
        let note = (1..=120)
            .map(|i| format!("Item{i:03}"))
            .collect::<Vec<_>>()
            .join(" ");
        let settings = ExportSettings {
            notes_layout: ExportNotesLayout::SideBySideNotesOnlyOverflow,
            slide_width_pct: 75.0,
            ..Default::default()
        };
        for raster in [false, true] {
            let out = env.root.join(format!("continuation-{raster}.pdf"));
            let export = if raster {
                export_rasterized
            } else {
                export_vector
            };
            export(
                &env.src,
                &out,
                &HashMap::from([(1, note.clone())]),
                &HashMap::new(),
                &HashMap::new(),
                &settings,
                &Default::default(),
            )
            .unwrap();
            check_pdf_with_qpdf(&out);
            let doc = MuDocument::open(out.to_str().unwrap()).unwrap();
            let first = doc
                .load_page(0)
                .unwrap()
                .text(mupdf::TextExtractOptions::default())
                .unwrap();
            assert!(first.contains("Item001"));
            assert!(!first.contains("Item120"));
            let pdf = LoDocument::load(&out).unwrap();
            let pages = pdf.get_pages();
            assert!(pages.len() > 3, "{raster} did not produce overflow pages");
            let mut all_notes = first;
            for i in 1..pages.len() - 2 {
                let id = pages[&(i as u32 + 1)];
                let content = pdf.get_and_decode_page_content(id).unwrap();
                assert!(
                    content.operations.iter().all(|op| op.operator != "Do"),
                    "no embedded source page on continuation"
                );
                let text = doc
                    .load_page(i as i32)
                    .unwrap()
                    .text(mupdf::TextExtractOptions::default())
                    .unwrap();
                assert!(
                    text.lines().any(|line| line.matches("Item").count() > 4),
                    "notes should reflow across the page: {text}"
                );
                all_notes.push_str(&text);
            }
            for i in 1..=120 {
                assert_eq!(
                    all_notes.matches(&format!("Item{i:03}")).count(),
                    1,
                    "{raster}: item {i}"
                );
            }
        }
    }

    #[test]
    fn below_slide_puts_long_notes_on_continuation_pages() {
        let env = sketch_env(isolated_dir!(
            below_slide_puts_long_notes_on_continuation_pages
        ));
        let out = env.root.join("long.pdf");
        let note = format!(
            "{}\nFinal paragraph.",
            "A paragraph with enough text.\n\n".repeat(50)
        );
        let cfg = ExportSettings {
            notes_layout: ExportNotesLayout::BelowSlide,
            ..Default::default()
        };
        export_slides_with_notes(
            &env.src,
            &out,
            &HashMap::from([(1, note)]),
            &HashMap::new(),
            &HashMap::new(),
            &cfg,
            &Default::default(),
        )
        .unwrap();
        check_pdf_with_qpdf(&out);
        let sizes = page_sizes(&out);
        assert!(sizes[0].1 > 792.0);
        assert!(sizes.len() > 4);
        assert_eq!(sizes[sizes.len() - 2], (792.0, 612.0));
        let doc = MuDocument::open(out.to_str().unwrap()).unwrap();
        assert!((1..doc.page_count().unwrap() - 2).any(|i| {
            doc.load_page(i)
                .unwrap()
                .text(mupdf::TextExtractOptions::default())
                .unwrap()
                .contains("Final paragraph")
        }));
    }

    #[test]
    fn the_fallback_export_adds_a_page_for_a_sketch() {
        let env = sketch_env(isolated_dir!(the_fallback_export_adds_a_page_for_a_sketch));
        let mut sketches = HashMap::new();
        sketches.insert(1u32, sketch_with(red_bar(200.0)));
        let fb = env.root.join("fb.pdf");
        export_rasterized(
            &env.src,
            &fb,
            &HashMap::new(),
            &HashMap::new(),
            &sketches,
            &ExportSettings::default(),
            &std::collections::HashSet::new(),
        )
        .unwrap();
        let sizes = page_sizes(&fb);
        assert_eq!(sizes.len(), 4);
        let img = render(&fb, 1);
        assert!(has_red(&img, 0..img.0, 0..img.1));
    }
}
