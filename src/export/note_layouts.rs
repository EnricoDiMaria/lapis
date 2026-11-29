//! Additional note layouts shared by vector and raster exports.

use super::*;
use crate::state::ExportNotesLayout;

type Fonts = (ObjectId, ObjectId, ObjectId);

fn transformed_rect(rect: [f64; 4], [a, b, c, d, e, f]: [f64; 6]) -> Object {
    let [left, bottom, right, top] = rect;
    let (x0, y0) = (a * left + c * bottom + e, b * left + d * bottom + f);
    let (x1, y1) = (a * right + c * top + e, b * right + d * top + f);
    real_array(&[x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
}

fn append_annotations(
    pdf: &mut LoDocument,
    page: ObjectId,
    ids: impl IntoIterator<Item = ObjectId>,
) -> lopdf::Result<()> {
    let mut annots = pdf
        .get_dictionary(page)?
        .get(b"Annots")
        .ok()
        .and_then(|obj| {
            crate::notes::resolve_obj(pdf, obj.clone())
                .as_array()
                .ok()
                .cloned()
        })
        .unwrap_or_default();
    annots.extend(ids.into_iter().map(Object::Reference));
    pdf.get_object_mut(page)?
        .as_dict_mut()?
        .set("Annots", annots);
    Ok(())
}

pub(super) fn register_note_links(
    pdf: &mut LoDocument,
    page: ObjectId,
    links: Vec<NoteLink>,
    transform: [f64; 6],
) -> lopdf::Result<()> {
    if links.is_empty() {
        return Ok(());
    }
    let ids: Vec<_> = links
        .into_iter()
        .map(|link| {
            pdf.add_object(dictionary! {
                "Type" => "Annot",
                "Subtype" => "Link",
                "P" => page,
                "Rect" => transformed_rect(link.rect, transform),
                "Border" => real_array(&[0.0, 0.0, 0.0]),
                "A" => dictionary! {
                    "S" => "URI",
                    "URI" => Object::string_literal(link.uri.as_ref()),
                },
            })
        })
        .collect();
    append_annotations(pdf, page, ids)
}

pub(super) fn source_links(pdf: &LoDocument, page: ObjectId) -> Vec<lopdf::Dictionary> {
    pdf.get_page_annotations(page)
        .unwrap_or_default()
        .into_iter()
        .filter(|annotation| {
            annotation
                .get(b"Subtype")
                .and_then(Object::as_name)
                .is_ok_and(|kind| kind == b"Link")
        })
        .cloned()
        .collect()
}

pub(super) fn register_source_links(
    pdf: &mut LoDocument,
    page: ObjectId,
    links: Vec<lopdf::Dictionary>,
    transform: [f64; 6],
) -> lopdf::Result<()> {
    let mut ids = Vec::new();
    for mut annotation in links {
        let Ok(rect) = annotation.get(b"Rect").and_then(Object::as_array) else {
            continue;
        };
        let [x0, y0, x1, y1] = rect.as_slice() else {
            continue;
        };
        let [Some(x0), Some(y0), Some(x1), Some(y1)] = [x0, y0, x1, y1].map(obj_num) else {
            continue;
        };
        annotation.set("Rect", transformed_rect([x0, y0, x1, y1], transform));
        if let Ok(points) = annotation.get(b"QuadPoints").and_then(Object::as_array) {
            let [a, b, c, d, e, f] = transform;
            let coordinates = points
                .chunks_exact(2)
                .filter_map(|pair| {
                    let (x, y) = (obj_num(&pair[0])?, obj_num(&pair[1])?);
                    Some([a * x + c * y + e, b * x + d * y + f])
                })
                .flatten()
                .collect::<Vec<_>>();
            if coordinates.len() == points.len() {
                annotation.set("QuadPoints", real_array(&coordinates));
            } else {
                annotation.remove(b"QuadPoints");
            }
        }
        ids.push(pdf.add_object(annotation));
    }
    if !ids.is_empty() {
        append_annotations(pdf, page, ids)?;
    }
    Ok(())
}

pub(super) fn notes_header(
    ops: &mut Vec<Operation>,
    page: u32,
    part: usize,
    parts: usize,
    x: f64,
    top: f64,
    width: f64,
) -> f64 {
    let title = if parts > 1 {
        format!("Notes / Page {page} / {part} of {parts}")
    } else {
        format!("Notes / Page {page}")
    };
    push_styled_span(
        ops,
        &title,
        x,
        top - 10.0,
        9.0,
        LIGHT.text,
        SpanStyle {
            bold: true,
            ..Default::default()
        },
        false,
    );
    fill_rect(ops, x, top - 17.0, width, 0.5, LIGHT.divider);
    top - 26.0
}

fn notes_resources(
    fonts: Fonts,
    lines: &[LayoutLine],
    unicode: &UnicodeNoteFont,
) -> lopdf::Dictionary {
    let mut images = lopdf::Dictionary::new();
    for line in lines {
        if let NoteLineKind::Image { name, id, .. } = &line.kind {
            images.set(name.as_str(), *id);
        }
    }
    dictionary! {
        "Font" => note_font_resources(fonts, unicode),
        "XObject" => images,
    }
}

/// Keep the page's coordinates, including live links and rotated page geometry.
fn extend_below_slide(
    pdf: &mut LoDocument,
    page_id: ObjectId,
    geo: &PageGeo,
    notes_form: ObjectId,
    height: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    let page = make_slide_form(pdf, page_id, geo)?;
    crate::notes::register_xobject_on_page(pdf, page_id, "LpOriginal", page)?;
    crate::notes::register_xobject_on_page(pdf, page_id, "LpBelowNotes", notes_form)?;
    let [a, b, c, d, e, f] = geo.inv;
    let ops = vec![
        Operation::new("q", vec![]),
        op_cm(a, b, c, d, e, f),
        op_do("LpOriginal"),
        op_cm(1.0, 0.0, 0.0, 1.0, 0.0, -height),
        op_do("LpBelowNotes"),
        Operation::new("Q", vec![]),
    ];
    let content = pdf.add_object(Stream::new(
        dictionary! {},
        Content { operations: ops }.encode()?,
    ));
    let (x, y) = (c * -height + e, d * -height + f);
    let (right, top) = (x + a * geo.dw, y + b * geo.dw);
    let [x0, y0, x1, y1] = geo.bbox;
    let bounds = real_array(&[
        x0.min(x).min(right),
        y0.min(y).min(top),
        x1.max(x).max(right),
        y1.max(y).max(top),
    ]);
    let page = pdf.get_object_mut(page_id)?.as_dict_mut()?;
    page.set("MediaBox", bounds.clone());
    page.set("CropBox", bounds);
    page.set("Contents", content);
    Ok(())
}

fn add_note_comment(
    pdf: &mut LoDocument,
    page_id: ObjectId,
    geo: &PageGeo,
    text: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let rect = [
        0.02 * geo.dw,
        (geo.dh - 32.0).max(0.0),
        32.0_f64.min(geo.dw),
        (geo.dh - 12.0).max(1.0),
    ];
    let contents = [0xfe, 0xff]
        .into_iter()
        .chain(text.encode_utf16().flat_map(u16::to_be_bytes))
        .collect::<Vec<_>>();
    let annot = pdf.add_object(dictionary! {
        "Type" => "Annot",
        "Subtype" => "Text",
        "Name" => "Note",
        "M" => Object::from(chrono::Utc::now()),
        "P" => page_id,
        "Rect" => transformed_rect(rect, geo.inv),
        "Contents" => Object::String(contents, lopdf::StringFormat::Hexadecimal),
        "Open" => false,
    });
    append_annotations(pdf, page_id, [annot])?;
    Ok(())
}

pub(super) struct NotePrintArea {
    scale: f64,
    canvas_width: f64,
    pub(super) width: f64,
}

impl NotePrintArea {
    pub(super) fn new(page_width: f64, page_height: f64) -> Self {
        let scale = page_height / CANVAS_H;
        let canvas_width = page_width / scale;
        let margin = MARGIN.min(canvas_width * 0.08);
        Self {
            scale,
            canvas_width,
            width: (canvas_width - 2.0 * margin).min(670.0),
        }
    }

    fn bounds(&self, height: f64) -> Object {
        real_array(&[
            0.0,
            0.0,
            self.canvas_width * self.scale,
            height * self.scale,
        ])
    }

    fn page(
        &self,
        parent: ObjectId,
        content: ObjectId,
        resources: lopdf::Dictionary,
    ) -> lopdf::Dictionary {
        let bounds = self.bounds(CANVAS_H);
        dictionary! {
            "Type" => "Page", "Parent" => parent, "MediaBox" => bounds.clone(),
            "CropBox" => bounds, "Rotate" => 0, "Resources" => resources, "Contents" => content,
        }
    }

    fn render(
        &self,
        height: f64,
        page: u32,
        part: usize,
        total: usize,
        chunk: &[LayoutLine],
        unicode: &UnicodeNoteFont,
    ) -> lopdf::Result<(Vec<u8>, Vec<NoteLink>)> {
        let scale = self.scale;
        let width = self.width;
        let x = (self.canvas_width - width) * 0.5;
        let mut ops = vec![
            Operation::new("q", vec![]),
            op_cm(scale, 0.0, 0.0, scale, 0.0, 0.0),
        ];
        fill_rect(&mut ops, 0.0, 0.0, self.canvas_width, height, LIGHT.page_bg);
        let mut y = notes_header(&mut ops, page, part, total, x, height - MARGIN, width);
        let mut links = Vec::new();
        for line in chunk {
            y -= line.font_size;
            render_layout_line(&mut ops, line, x, y, width, &LIGHT, &mut links, unicode);
            y -= line.height - line.font_size;
        }
        ops.push(Operation::new("Q", vec![]));
        Ok((Content { operations: ops }.encode()?, links))
    }
}

pub(super) fn side_note_chunks(
    note: &str,
    side_width: f64,
    overflow: Option<&NotePrintArea>,
    font_scale: f64,
    resources: &mut MarkdownResources<'_>,
) -> (Vec<Vec<LayoutLine>>, Vec<Vec<LayoutLine>>) {
    let max_height = column_top_y() - MARGIN;
    if let Some(area) = overflow {
        let (first, rest) =
            layout_split_markdown(note, side_width, area.width, font_scale, resources);
        let overflow = if rest.is_empty() {
            Vec::new()
        } else {
            paginate_note_lines(&rest, max_height)
        };
        (vec![first], overflow)
    } else {
        let lines = layout_note_markdown(note, side_width, font_scale, resources);
        (paginate_note_lines(&lines, max_height), Vec::new())
    }
}

/// Make a notes-only page. Its caller inserts it into the page tree.
#[allow(clippy::too_many_arguments)]
pub(super) fn add_printed_note_page(
    pdf: &mut LoDocument,
    parent: ObjectId,
    area: &NotePrintArea,
    fonts: Fonts,
    page: u32,
    part: usize,
    total: usize,
    lines: &[LayoutLine],
    unicode: &UnicodeNoteFont,
) -> lopdf::Result<ObjectId> {
    let (bytes, links) = area.render(CANVAS_H, page, part, total, lines, unicode)?;
    let content = pdf.add_object(Stream::new(dictionary! {}, bytes));
    let id = pdf.add_object(area.page(parent, content, notes_resources(fonts, lines, unicode)));
    let scale = area.scale;
    register_note_links(pdf, id, links, [scale, 0.0, 0.0, scale, 0.0, 0.0])?;
    Ok(id)
}

/// Returns any additional note pages in order. The caller owns the page tree.
#[allow(clippy::too_many_arguments)]
pub(super) fn add_notes_layout(
    pdf: &mut LoDocument,
    page_id: ObjectId,
    geo: &PageGeo,
    fonts: Fonts,
    page: u32,
    raw_note: &str,
    layout: ExportNotesLayout,
    font_scale: f64,
    image_cache: &mut HashMap<String, ObjectId>,
    source_dir: &Path,
    unicode: &UnicodeNoteFont,
) -> Result<Vec<ObjectId>, Box<dyn std::error::Error>> {
    let parent = page_parent(pdf, page_id)?;
    let image_note;
    let note = if layout == ExportNotesLayout::PdfComments {
        let (comment, images) = markdown_layout::comment_and_images(raw_note, source_dir);
        if !comment.trim().is_empty() {
            add_note_comment(pdf, page_id, geo, comment.trim())?;
        }
        image_note = images;
        &image_note
    } else {
        raw_note
    };
    if note.trim().is_empty() {
        return Ok(Vec::new());
    }

    let area = NotePrintArea::new(geo.dw, geo.dh);
    let scale = area.scale;
    let width = area.width;
    let lines = layout_note_markdown(
        note,
        width,
        font_scale,
        &mut MarkdownResources {
            pdf,
            images: image_cache,
            source_dir,
            font: unicode,
        },
    );
    let chunks = paginate_note_lines(&lines, CANVAS_H - 2.0 * MARGIN - 26.0);
    let parts = chunks.len();
    let mut following = Vec::new();

    for (i, chunk) in chunks.into_iter().enumerate() {
        let below = i == 0 && layout == ExportNotesLayout::BelowSlide;
        let height = if below {
            (2.0 * MARGIN + 26.0 + chunk.iter().map(|line| line.height).sum::<f64>())
                .clamp(96.0, CANVAS_H)
        } else {
            CANVAS_H
        };
        if below {
            let (bytes, links) = area.render(height, page, i + 1, parts, &chunk, unicode)?;
            let resources = notes_resources(fonts, &chunk, unicode);
            let form = pdf.add_object(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "BBox" => area.bounds(height),
                    "Resources" => resources,
                },
                bytes,
            ));
            extend_below_slide(pdf, page_id, geo, form, height * scale)?;
            let [a, b, c, d, e, f] = geo.inv;
            register_note_links(
                pdf,
                page_id,
                links,
                [
                    a * scale,
                    b * scale,
                    c * scale,
                    d * scale,
                    e - c * height * scale,
                    f - d * height * scale,
                ],
            )?;
        } else {
            following.push(add_printed_note_page(
                pdf,
                parent,
                &area,
                fonts,
                page,
                i + 1,
                parts,
                &chunk,
                unicode,
            )?);
        }
    }
    Ok(following)
}
