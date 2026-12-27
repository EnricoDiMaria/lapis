//! Embedded Unicode glyphs for printable notes and math.

use super::*;
use std::collections::BTreeSet;
use std::fmt::Write as _;

// Monospaced like the Courier it stands in for, with the same advance, and already bundled by egui.
const FONT: &[u8] = epaint_default_fonts::HACK_REGULAR;
const FONT_NAME: &str = "Hack-Regular";

pub(super) struct UnicodeNoteFont {
    pub(super) id: Option<ObjectId>,
    codes: HashMap<char, u16>,
}

impl UnicodeNoteFont {
    pub(super) fn new(pdf: &mut LoDocument, notes: Option<&HashMap<u32, String>>) -> Self {
        let mut result = Self {
            id: None,
            codes: HashMap::new(),
        };
        let Some(notes) = notes else {
            return result;
        };
        let characters: BTreeSet<_> = notes
            .values()
            .flat_map(|note| markdown_layout::note_characters(note))
            .filter(|ch| !uses_base_font(*ch) && !ch.is_control())
            .collect();
        if characters.is_empty() {
            return result;
        }
        let Ok(font) = mupdf::Font::from_bytes(FONT_NAME, FONT) else {
            return result;
        };
        let mut glyphs = vec![0, 0];
        let mut entries = Vec::new();
        for ch in characters {
            let Some(glyph) = font
                .encode_character(ch as i32)
                .ok()
                .and_then(|glyph| u16::try_from(glyph).ok())
                .filter(|&glyph| glyph != 0)
            else {
                continue;
            };
            let Ok(code) = u16::try_from(entries.len() + 1) else {
                break;
            };
            result.codes.insert(ch, code);
            glyphs.extend(glyph.to_be_bytes());
            entries.push((code, ch));
        }
        if entries.is_empty() {
            return result;
        }

        let cid_map = pdf.add_object(Stream::new(dictionary! {}, glyphs));
        let font_file = pdf.add_object(Stream::new(
            dictionary! { "Length1" => FONT.len() as i64 },
            FONT.to_vec(),
        ));
        let descriptor = pdf.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => FONT_NAME, "Flags" => 5,
            "FontBBox" => real_array(&[-600.0, -400.0, 1600.0, 1200.0]),
            "ItalicAngle" => 0, "Ascent" => 1000, "Descent" => -300,
            "CapHeight" => 730, "StemV" => 80, "FontFile2" => font_file,
        });
        let descendant = pdf.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => FONT_NAME,
            "CIDSystemInfo" => dictionary! {
                "Registry" => Object::string_literal("Adobe"),
                "Ordering" => Object::string_literal("Identity"), "Supplement" => 0,
            },
            "FontDescriptor" => descriptor, "DW" => 600, "CIDToGIDMap" => cid_map,
        });
        let mut cmap = String::from(concat!(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n",
            "/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n",
            "/CMapName /LapisNoteUnicode def\n/CMapType 2 def\n",
            "1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n"
        ));
        for chunk in entries.chunks(100) {
            let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
            for &(code, ch) in chunk {
                let _ = write!(cmap, "<{code:04X}> <");
                for unit in ch.encode_utf16(&mut [0; 2]) {
                    let _ = write!(cmap, "{unit:04X}");
                }
                cmap.push_str(">\n");
            }
            cmap.push_str("endbfchar\n");
        }
        cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        let to_unicode = pdf.add_object(Stream::new(dictionary! {}, cmap.into_bytes()));
        result.id = Some(pdf.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type0", "BaseFont" => FONT_NAME,
            "Encoding" => "Identity-H", "DescendantFonts" => vec![Object::Reference(descendant)],
            "ToUnicode" => to_unicode,
        }));
        result
    }

    pub(super) fn prepare(&self, text: &str) -> String {
        let mut prepared = String::with_capacity(text.len());
        for ch in text.chars() {
            if uses_base_font(ch) || self.codes.contains_key(&ch) {
                prepared.push(ch);
            } else if ch.is_whitespace() {
                prepared.push(' ');
            } else {
                let normalized = normalize_for_pdf(ch.encode_utf8(&mut [0; 4]));
                if normalized.is_empty() {
                    prepared.push('?');
                } else {
                    prepared.push_str(&normalized);
                }
            }
        }
        prepared
    }

    pub(super) fn draw(
        &self,
        ops: &mut Vec<Operation>,
        text: &str,
        mut x: f64,
        y: f64,
        size: f64,
        color: (f64, f64, f64),
        style: SpanStyle,
    ) -> f64 {
        let mut start = 0;
        let mut unicode = text
            .chars()
            .next()
            .is_some_and(|ch| self.codes.contains_key(&ch));
        for (index, ch) in text.char_indices() {
            let next = self.codes.contains_key(&ch);
            if next != unicode {
                x = self.draw_run(ops, &text[start..index], unicode, x, y, size, color, style);
                start = index;
                unicode = next;
            }
        }
        self.draw_run(ops, &text[start..], unicode, x, y, size, color, style)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_run(
        &self,
        ops: &mut Vec<Operation>,
        text: &str,
        unicode: bool,
        x: f64,
        y: f64,
        size: f64,
        color: (f64, f64, f64),
        style: SpanStyle,
    ) -> f64 {
        if unicode {
            let bytes = text
                .chars()
                .flat_map(|ch| self.codes[&ch].to_be_bytes())
                .collect();
            push_pdf_text(
                ops,
                Object::String(bytes, lopdf::StringFormat::Hexadecimal),
                b"F4",
                x,
                y,
                size,
                color,
            );
            x + text.chars().count() as f64 * size * 0.60
        } else {
            push_styled_span(ops, text, x, y, size, color, style, true)
        }
    }
}

fn uses_base_font(ch: char) -> bool {
    matches!(ch, ' '..='~' | '\u{A0}'..='\u{FF}')
}
