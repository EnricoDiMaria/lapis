//! CommonMark blocks and inline styles for paginated PDF notes.

use super::*;
use pulldown_cmark::{Alignment, Event, Options, Parser, Tag};

pub(super) struct MarkdownResources<'a> {
    pub pdf: &'a mut LoDocument,
    pub images: &'a mut HashMap<String, ObjectId>,
    pub source_dir: &'a Path,
    pub font: &'a UnicodeNoteFont,
}

#[derive(Clone)]
pub(super) struct TableCell {
    pub(super) spans: Vec<StyledSpan>,
    pub(super) alignment: Alignment,
}

enum Node<'a> {
    Group(Tag<'a>, Vec<Self>),
    Leaf(Event<'a>),
}

fn nodes<'a>(events: &mut impl Iterator<Item = Event<'a>>) -> Vec<Node<'a>> {
    let mut output = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::Start(tag) => output.push(Node::Group(tag, nodes(events))),
            Event::End(_) => break,
            event => output.push(Node::Leaf(event)),
        }
    }
    output
}

fn parser(markdown: &str) -> Parser<'_> {
    Parser::new_ext(
        markdown,
        egui_commonmark_backend::pulldown::parser_options() | Options::ENABLE_MATH,
    )
}

pub(super) fn note_characters(markdown: &str) -> Vec<char> {
    let mut characters = Vec::new();
    for event in parser(&printable_markdown(markdown)) {
        match event {
            Event::Text(text)
            | Event::Code(text)
            | Event::Html(text)
            | Event::InlineHtml(text)
            | Event::FootnoteReference(text)
            | Event::Start(Tag::FootnoteDefinition(text)) => characters.extend(text.chars()),
            Event::InlineMath(math) | Event::DisplayMath(math) => {
                characters.extend(crate::markdown::format_latex_expr(&math).chars())
            }
            _ => {}
        }
    }
    characters
}

fn printable_markdown(note: &str) -> String {
    crate::flashcards::notes_with_flashcard_blocks(&compatible_image_links(note), str::to_owned)
}

// Older versions wrote absolute image paths with spaces as bare destinations.
fn compatible_image_links(note: &str) -> String {
    let code = crate::markdown::code_and_math_ranges(note);
    let mut output = String::with_capacity(note.len());
    let mut offset = 0;
    for line in note.split_inclusive('\n') {
        let at = offset + line.len() - line.trim_start().len();
        if let Some((alt, url)) = parse_markdown_image(line.trim())
            && url.contains(' ')
            && !url.starts_with('<')
            && note_image_path(url).is_some()
            && !crate::markdown::in_ranges(&code, at)
        {
            output.push_str(&line[..at - offset]);
            output.push_str(&format!("![{alt}]({})\n", url.replace(' ', "%20")));
        } else {
            output.push_str(line);
        }
        offset += line.len();
    }
    output
}

pub(super) fn comment_and_images(raw: &str, source_dir: &Path) -> (String, String) {
    let note = compatible_image_links(raw);
    let mut text = String::new();
    let mut images = String::new();
    let mut cursor = 0;
    for (event, range) in parser(&note).into_offset_iter() {
        if let Event::Start(Tag::Image { dest_url, .. }) = event
            && range.start >= cursor
            && local_image_path(&dest_url, source_dir).is_some_and(|path| path.is_file())
        {
            text.push_str(&note[cursor..range.start]);
            text.push_str("[Image on the following page]");
            // Use the resolved destination so reference-style images need no copied definitions.
            let escaped = dest_url.replace('>', "%3E").replace('<', "%3C");
            images.push_str(&format!("![Image](<{escaped}>)\n\n"));
            cursor = range.end;
        }
    }
    text.push_str(&note[cursor..]);
    (text, images)
}

pub(super) fn layout_note_markdown(
    note: &str,
    width: f64,
    font_scale: f64,
    resources: &mut MarkdownResources<'_>,
) -> Vec<LayoutLine> {
    layout_markdown(note, width, font_scale, resources, None).0
}

/// Lay out the first column, then reflow the remainder at the continuation page's width.
pub(super) fn layout_split_markdown(
    note: &str,
    first_width: f64,
    continuation_width: f64,
    font_scale: f64,
    resources: &mut MarkdownResources<'_>,
) -> (Vec<LayoutLine>, Vec<LayoutLine>) {
    let (mut lines, split) = layout_markdown(
        note,
        first_width,
        font_scale,
        resources,
        Some(continuation_width),
    );
    let continuation = lines.split_off(split.unwrap_or(lines.len()).min(lines.len()));
    (lines, continuation)
}

fn layout_markdown(
    note: &str,
    width: f64,
    font_scale: f64,
    resources: &mut MarkdownResources<'_>,
    continuation_width: Option<f64>,
) -> (Vec<LayoutLine>, Option<usize>) {
    let markdown = printable_markdown(note);
    let document = nodes(&mut parser(&markdown));
    let mut layout = MarkdownLayout {
        lines: Vec::new(),
        width,
        body: (12.0 * font_scale).clamp(8.0, 24.0),
        resources,
        loaded_images: HashMap::new(),
        continuation_width,
        first_column_height_left: column_top_y() - MARGIN,
        split: None,
    };
    layout.blocks(&document, BlockStyle::default(), None);
    while layout
        .lines
        .last()
        .is_some_and(|line| matches!(line.kind, NoteLineKind::Blank))
    {
        layout.lines.pop();
    }
    (layout.lines, layout.split)
}

#[derive(Clone, Copy, Default)]
struct BlockStyle {
    indent: f64,
}

struct MarkdownLayout<'a, 'b> {
    lines: Vec<LayoutLine>,
    width: f64,
    body: f64,
    resources: &'a mut MarkdownResources<'b>,
    loaded_images: HashMap<String, Option<NoteImage>>,
    continuation_width: Option<f64>,
    first_column_height_left: f64,
    split: Option<usize>,
}

impl MarkdownLayout<'_, '_> {
    fn advance_column(&mut self, height: f64) {
        if height > self.first_column_height_left + 1e-7
            && let Some(width) = self.continuation_width.take()
        {
            self.width = width;
            self.split = Some(self.lines.len());
        }
    }

    fn push(&mut self, kind: NoteLineKind, size: f64, height: f64) {
        self.advance_column(height);
        self.first_column_height_left -= height;
        self.lines.push(LayoutLine {
            kind,
            font_size: size,
            height,
            quote_indent: None,
        });
    }

    fn gap(&mut self) {
        let spacing = self.body * 0.52;
        if self.continuation_width.is_some() && spacing > self.first_column_height_left {
            return;
        }
        if self
            .lines
            .last()
            .is_some_and(|line| !matches!(line.kind, NoteLineKind::Blank))
        {
            self.push(NoteLineKind::Blank, 0.0, spacing);
        }
    }

    fn block(
        &mut self,
        tag: &Tag<'_>,
        children: &[Node<'_>],
        style: BlockStyle,
        prefix: &mut Option<String>,
    ) {
        match tag {
            Tag::Paragraph => {
                self.inline_block(children, style, self.body, SpanStyle::default(), prefix)
            }
            Tag::Heading { level, .. } => {
                let size = self.body * (1.52 - 0.08 * *level as u8 as f64);
                self.inline_block(
                    children,
                    style,
                    size,
                    SpanStyle {
                        bold: true,
                        ..Default::default()
                    },
                    prefix,
                );
            }
            Tag::BlockQuote(_) => {
                let start = self.lines.len();
                self.blocks(
                    children,
                    BlockStyle {
                        indent: style.indent + 10.0,
                    },
                    prefix.take(),
                );
                for line in &mut self.lines[start..] {
                    line.quote_indent = Some(style.indent);
                }
            }
            Tag::List(start) => {
                if let Some(marker) = prefix.take() {
                    self.inline_block(
                        &[],
                        style,
                        self.body,
                        SpanStyle::default(),
                        &mut Some(marker),
                    );
                }
                for (index, child) in children.iter().enumerate() {
                    if let Node::Group(Tag::Item, item) = child {
                        let marker = start.map_or_else(
                            || "- ".to_string(),
                            |first| format!("{}. ", first.saturating_add(index as u64)),
                        );
                        self.blocks(
                            item,
                            BlockStyle {
                                indent: style.indent + 10.0,
                            },
                            Some(marker),
                        );
                    }
                }
            }
            Tag::CodeBlock(_) => {
                let mut text = String::new();
                plain_text(children, &mut text);
                let size = self.body * 0.92;
                let max = ((self.text_width(style.indent) - 12.0) / (size * 0.605))
                    .floor()
                    .max(1.0) as usize;
                for line in text.lines() {
                    let line = self.resources.font.prepare(&line.replace('\t', "    "));
                    let chars: Vec<_> = line.chars().collect();
                    if chars.is_empty() {
                        self.push(
                            NoteLineKind::CodeLine(style.indent, String::new()),
                            size,
                            size * 1.32,
                        );
                    }
                    for segment in chars.chunks(max) {
                        self.push(
                            NoteLineKind::CodeLine(style.indent, segment.iter().collect()),
                            size,
                            size * 1.32,
                        );
                    }
                }
            }
            Tag::Table(alignments) if !alignments.is_empty() => {
                self.table(alignments, children, style.indent)
            }
            Tag::FootnoteDefinition(name) => {
                self.blocks(children, style, Some(format!("[{name}] ")))
            }
            Tag::DefinitionList => self.blocks(children, style, prefix.take()),
            Tag::DefinitionListTitle => self.inline_block(
                children,
                style,
                self.body,
                SpanStyle {
                    bold: true,
                    ..Default::default()
                },
                prefix,
            ),
            Tag::DefinitionListDefinition => self.blocks(
                children,
                BlockStyle {
                    indent: style.indent + 12.0,
                },
                prefix.take(),
            ),
            Tag::HtmlBlock => self.inline_block(
                children,
                style,
                self.body,
                SpanStyle {
                    code: true,
                    ..Default::default()
                },
                prefix,
            ),
            _ => {}
        }
    }

    fn blocks(&mut self, children: &[Node<'_>], style: BlockStyle, mut prefix: Option<String>) {
        let mut start = 0;
        for (index, node) in children.iter().enumerate() {
            let is_block = matches!(
                node,
                Node::Group(
                    Tag::Paragraph
                        | Tag::Heading { .. }
                        | Tag::BlockQuote(_)
                        | Tag::List(_)
                        | Tag::CodeBlock(_)
                        | Tag::Table(_)
                        | Tag::FootnoteDefinition(_)
                        | Tag::DefinitionList
                        | Tag::DefinitionListTitle
                        | Tag::DefinitionListDefinition
                        | Tag::HtmlBlock,
                    _
                ) | Node::Leaf(Event::Rule)
            );
            if !is_block {
                continue;
            }
            if start < index {
                self.inline_block(
                    &children[start..index],
                    style,
                    self.body,
                    SpanStyle::default(),
                    &mut prefix,
                );
            }
            match node {
                Node::Group(tag, children) => {
                    self.block(tag, children, style, &mut prefix);
                }
                Node::Leaf(Event::Rule) => {
                    self.push(NoteLineKind::Rule, self.body, self.body * 1.25)
                }
                _ => unreachable!(),
            }
            self.gap();
            start = index + 1;
        }
        if start < children.len() || prefix.is_some() {
            self.inline_block(
                &children[start..],
                style,
                self.body,
                SpanStyle::default(),
                &mut prefix,
            );
        }
    }

    fn text_width(&self, indent: f64) -> f64 {
        (self.width - indent.min(self.width * 0.45)).max(8.0)
    }

    fn inline_block(
        &mut self,
        nodes: &[Node<'_>],
        style: BlockStyle,
        size: f64,
        base: SpanStyle,
        prefix: &mut Option<String>,
    ) {
        let mut spans = Vec::new();
        if let Some(marker) = prefix.take() {
            push_or_merge_span(&mut spans, &marker, base, &None);
        }
        let mut inline = Vec::new();
        inlines(nodes, base, &None, &mut inline);
        for part in inline {
            match part {
                Inline::Span(span) => {
                    push_or_merge_span(
                        &mut spans,
                        &self.resources.font.prepare(&span.text),
                        span.style,
                        &span.link,
                    );
                }
                Inline::Break => self.text_lines(&mut spans, style, size),
                Inline::Image { alt, url, link } => {
                    if let Some(image) = self.image(&url) {
                        self.text_lines(&mut spans, style, size);
                        self.push_image(image, style.indent, link);
                    } else {
                        let alt = if alt.is_empty() { "Image" } else { &alt };
                        let link = link.or_else(|| external_link(&url));
                        push_or_merge_span(
                            &mut spans,
                            &self.resources.font.prepare(alt),
                            SpanStyle {
                                italic: true,
                                ..base
                            },
                            &link,
                        );
                    }
                }
            }
        }
        self.text_lines(&mut spans, style, size);
    }

    fn text_lines(&mut self, spans: &mut Vec<StyledSpan>, style: BlockStyle, size: f64) {
        if spans.is_empty() {
            return;
        }
        let height = size * 1.32;
        let width_for = |width: f64| (width - style.indent.min(width * 0.45)).max(8.0);
        let first_width = width_for(self.width);
        let widths = if let Some(next) = self.continuation_width {
            let first_lines = ((self.first_column_height_left + 1e-7) / height)
                .floor()
                .max(0.0) as usize;
            (first_lines, width_for(next))
        } else {
            (usize::MAX, first_width)
        };
        for spans in wrap_styled_spans_with_width(
            spans,
            |line| {
                if line < widths.0 {
                    first_width
                } else {
                    widths.1
                }
            },
            size,
        ) {
            self.advance_column(height);
            self.push(
                NoteLineKind::Text {
                    spans,
                    indent: style.indent.min(self.width * 0.45),
                },
                size,
                height,
            );
        }
        spans.clear();
    }

    fn table(&mut self, alignments: &[Alignment], rows: &[Node<'_>], indent: f64) {
        self.advance_column(self.body * 0.90 * 1.5);
        let indent = indent.min(self.width * 0.45);
        let width = self.text_width(indent);
        let cell_width = width / alignments.len() as f64;
        let padding = (cell_width * 0.15).min(4.0);
        let size = (self.body * 0.90)
            .min((cell_width - 2.0 * padding) / 0.605)
            .max(1.0);
        for row in rows {
            let Node::Group(tag @ (Tag::TableHead | Tag::TableRow), cells) = row else {
                continue;
            };
            let header = matches!(tag, Tag::TableHead);
            let mut columns = Vec::new();
            let mut images = Vec::new();
            for cell in cells {
                let Node::Group(Tag::TableCell, body) = cell else {
                    continue;
                };
                let mut parts = Vec::new();
                inlines(
                    body,
                    SpanStyle {
                        bold: header,
                        ..Default::default()
                    },
                    &None,
                    &mut parts,
                );
                let mut spans = Vec::new();
                for part in parts {
                    match part {
                        Inline::Span(mut span) => {
                            span.text = self.resources.font.prepare(&span.text);
                            spans.push(span);
                        }
                        Inline::Break => {
                            push_or_merge_span(&mut spans, " ", SpanStyle::default(), &None)
                        }
                        Inline::Image { alt, url, link } => {
                            if let Some(image) = self.image(&url) {
                                images.push((image, link));
                            }
                            push_or_merge_span(
                                &mut spans,
                                &self.resources.font.prepare(&alt),
                                SpanStyle::default(),
                                &None,
                            );
                        }
                    }
                }
                columns.push(wrap_styled_spans(&spans, cell_width - 2.0 * padding, size));
            }
            let row_len = columns.iter().map(Vec::len).max().unwrap_or(1);
            for line in 0..row_len {
                let cells = alignments
                    .iter()
                    .enumerate()
                    .map(|(i, alignment)| TableCell {
                        spans: columns
                            .get_mut(i)
                            .and_then(|column| column.get_mut(line))
                            .map(std::mem::take)
                            .unwrap_or_default(),
                        alignment: *alignment,
                    })
                    .collect();
                self.push(
                    NoteLineKind::Table {
                        cells,
                        header,
                        indent,
                        width,
                        padding,
                    },
                    size,
                    size * 1.5,
                );
            }
            for (image, link) in images {
                self.push_image(image, indent, link);
            }
        }
    }

    fn push_image(&mut self, image: NoteImage, indent: f64, link: Option<Arc<str>>) {
        let dimensions = |width: f64| {
            let scale = (width / image.px_w)
                .min((CANVAS_H * 0.72) / image.px_h)
                .min(1.0);
            (image.px_w * scale, image.px_h * scale)
        };
        self.advance_column(dimensions(self.text_width(indent)).1 + 5.0);
        let (w, h) = dimensions(self.text_width(indent));
        self.push(
            NoteLineKind::Image {
                name: image.name,
                id: image.id,
                w,
                h,
                indent: indent.min(self.width * 0.45),
                link,
            },
            h,
            h + 5.0,
        );
    }

    fn image(&mut self, url: &str) -> Option<NoteImage> {
        self.loaded_images
            .entry(url.to_owned())
            .or_insert_with(|| load_note_image(self.resources, url))
            .clone()
    }
}

enum Inline {
    Span(StyledSpan),
    Break,
    Image {
        alt: String,
        url: String,
        link: Option<Arc<str>>,
    },
}

fn inlines(
    nodes: &[Node<'_>],
    style: SpanStyle,
    link: &Option<Arc<str>>,
    output: &mut Vec<Inline>,
) {
    for node in nodes {
        let (text, style) = match node {
            Node::Group(Tag::Image { dest_url, .. }, alt) => {
                let mut text = String::new();
                plain_text(alt, &mut text);
                output.push(Inline::Image {
                    alt: text,
                    url: dest_url.to_string(),
                    link: link.clone(),
                });
                continue;
            }
            Node::Group(Tag::Link { dest_url, .. }, children) => {
                inlines(children, style, &external_link(dest_url), output);
                continue;
            }
            Node::Group(tag, children) => {
                let mut next = style;
                next.bold |= matches!(tag, Tag::Strong);
                next.italic |= matches!(tag, Tag::Emphasis);
                next.strike |= matches!(tag, Tag::Strikethrough);
                inlines(children, next, link, output);
                continue;
            }
            Node::Leaf(Event::Text(text)) => (text.to_string(), style),
            Node::Leaf(Event::Code(text)) => (
                text.to_string(),
                SpanStyle {
                    code: true,
                    ..style
                },
            ),
            Node::Leaf(Event::InlineMath(math)) if math.starts_with('@') => {
                (format!("${math}$"), style)
            }
            Node::Leaf(Event::InlineMath(math)) => (
                crate::markdown::format_latex_expr(math),
                SpanStyle {
                    code: true,
                    ..style
                },
            ),
            Node::Leaf(Event::DisplayMath(math)) => {
                output.push(Inline::Break);
                output.push(Inline::Span(StyledSpan {
                    text: crate::markdown::format_latex_expr(math),
                    style: SpanStyle {
                        bold: true,
                        code: true,
                        ..style
                    },
                    link: link.clone(),
                }));
                output.push(Inline::Break);
                continue;
            }
            Node::Leaf(Event::SoftBreak | Event::HardBreak) => {
                output.push(Inline::Break);
                continue;
            }
            Node::Leaf(Event::TaskListMarker(checked)) => {
                (if *checked { "[x] " } else { "[ ] " }.into(), style)
            }
            Node::Leaf(Event::FootnoteReference(name)) => (format!("[{name}]"), style),
            Node::Leaf(Event::Html(html) | Event::InlineHtml(html))
                if !html.trim_start().starts_with("<!--") =>
            {
                (html.trim_end_matches('\n').to_string(), style)
            }
            _ => continue,
        };
        output.push(Inline::Span(StyledSpan {
            text,
            style,
            link: link.clone(),
        }));
    }
}

fn plain_text(nodes: &[Node<'_>], output: &mut String) {
    for node in nodes {
        match node {
            Node::Group(_, children) => plain_text(children, output),
            Node::Leaf(Event::Text(text) | Event::Code(text)) => output.push_str(text),
            Node::Leaf(Event::SoftBreak | Event::HardBreak) => output.push('\n'),
            _ => {}
        }
    }
}

fn external_link(url: &str) -> Option<Arc<str>> {
    let (scheme, _) = url.split_once(':')?;
    ["https", "http", "mailto"]
        .iter()
        .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
        .then(|| Arc::from(url))
}

fn local_image_path(url: &str, source_dir: &Path) -> Option<std::path::PathBuf> {
    note_image_path(url).or_else(|| {
        (!url.contains(':') && !url.starts_with(['#', '?']))
            .then(|| source_dir.join(percent_decode(url)))
    })
}

fn load_note_image(resources: &mut MarkdownResources<'_>, url: &str) -> Option<NoteImage> {
    let path = local_image_path(url, resources.source_dir)?;
    let (w, h) = image::image_dimensions(&path).ok()?;
    if w == 0 || h == 0 {
        return None;
    }
    let key = format!("note:{}", path.display());
    let id = if let Some(id) = resources.images.get(&key) {
        *id
    } else {
        let shot = crate::screenshots::Shot::from_file(&path).filter(|shot| !shot.is_empty())?;
        let id = crate::notes::add_image_xobject(resources.pdf, &shot);
        resources.images.insert(key, id);
        id
    };
    Some(NoteImage {
        name: format!("LapisNote{}", id.0),
        id,
        px_w: w as f64,
        px_h: h as f64,
    })
}
