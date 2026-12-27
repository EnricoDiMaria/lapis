//! All font loading. Three families are used:
//!
//! * `Proportional` (interface): the icons, the user's interface font, Inter, the fallbacks.
//! * [`notes()`] (notes editor and preview): the icons, the user's notes font, Literata, Inter,
//!   the fallbacks.
//! * `Monospace` (code): the icons, egui's Hack, the fallbacks.
//!
//! The icon font comes first because Inter and many user fonts have their own glyphs at the same
//! private-use codepoints. It is a subset holding only the icons Lapis uses (see
//! `assets/fonts/README.md`), so it cannot shadow any text.
use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::path::Path;
use std::sync::Arc;

const ICONS: &[u8] = include_bytes!("../assets/fonts/PhosphorIcons-subset.ttf");
const INTER: &[u8] = include_bytes!("../assets/fonts/Inter-Variable.ttf");
const LITERATA: &[u8] = include_bytes!("../assets/fonts/Literata-Variable.ttf");
const MATH: &[u8] = include_bytes!("../assets/fonts/NotoSansMath-Regular.ttf");
const SYMBOLS: &[u8] = include_bytes!("../assets/fonts/NotoSansSymbols2-Regular.ttf");

/// Size of the interface text relative to egui's sizes, unless the user chooses another.
pub const DEFAULT_UI_SCALE: f32 = 1.1;
pub const UI_SCALES: [f32; 6] = [0.9, 1.0, 1.1, 1.2, 1.3, 1.4];

/// Text that belongs to a document (page text boxes, sketch text): the interface fonts at their
/// natural size, so that changing the interface size never changes a document.
pub fn canvas() -> FontFamily {
    FontFamily::Name("canvas".into())
}

/// The family of the notes editor and preview.
pub fn notes() -> FontFamily {
    FontFamily::Name("notes".into())
}

/// A user font, only if egui can read it: it panics on data it cannot parse.
fn load_user_font(path: &Path) -> Option<Vec<u8>> {
    use skrifa::MetadataProvider as _;
    let bytes = std::fs::read(path).ok()?;
    let readable = skrifa::FontRef::from_index(&bytes, 0)
        .is_ok_and(|font| font.charmap().mappings().next().is_some());
    readable.then_some(bytes)
}

/// Whether `path` is a font Lapis can use.
pub fn is_usable(path: &Path) -> bool {
    load_user_font(path).is_some()
}

fn definitions(
    interface: Option<&Path>,
    notes_font: Option<&Path>,
    ui_scale: f32,
) -> FontDefinitions {
    let ui_scale = if ui_scale.is_finite() {
        // The text size setting, times what the Enlarged density adds.
        ui_scale.clamp(UI_SCALES[0], UI_SCALES[5] * 1.2)
    } else {
        DEFAULT_UI_SCALE
    };
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, data: FontData| {
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        name.to_owned()
    };
    let icons = add("icons", FontData::from_static(ICONS));
    let inter = add("inter", FontData::from_static(INTER));
    let literata = add("literata", FontData::from_static(LITERATA));
    let math = add("math", FontData::from_static(MATH));
    let symbols = add("symbols", FontData::from_static(SYMBOLS));
    let user_interface = interface
        .and_then(load_user_font)
        .map(|b| add("user-interface", FontData::from_owned(b)));
    let user_notes = notes_font
        .and_then(load_user_font)
        .map(|b| add("user-notes", FontData::from_owned(b)));

    // egui's own fonts stay at the end of every chain, for emoji.
    let chain = |first: Vec<Option<String>>, rest: &[String]| -> Vec<String> {
        let mut chain: Vec<String> = first.into_iter().flatten().collect();
        for name in rest {
            if !chain.contains(name) {
                chain.push(name.clone());
            }
        }
        chain
    };
    let default_of = |family| fonts.families.get(&family).cloned().unwrap_or_default();
    let (proportional, monospace) = (
        default_of(FontFamily::Proportional),
        default_of(FontFamily::Monospace),
    );
    let fallback = [vec![math, symbols], proportional].concat();

    let canvas_chain = chain(
        vec![
            Some(icons.clone()),
            user_interface.clone(),
            Some(inter.clone()),
        ],
        &fallback,
    );
    let notes_chain = chain(
        vec![Some(icons.clone()), user_notes, Some(literata), Some(inter)],
        &fallback,
    );
    let mut code_chain = vec![Some(icons)];
    code_chain.extend(monospace.first().cloned().map(Some));
    let code_chain = chain(code_chain, &fallback);

    // The interface is the same chain, with scaled copies of its fonts.
    let interface_chain = canvas_chain
        .iter()
        .map(|name| {
            let scaled = format!("ui-{name}");
            if let Some(data) = fonts.font_data.get(name) {
                let mut data = FontData::clone(data);
                data.tweak.scale *= ui_scale;
                fonts.font_data.insert(scaled.clone(), Arc::new(data));
            }
            scaled
        })
        .collect();

    fonts
        .families
        .insert(FontFamily::Proportional, interface_chain);
    fonts.families.insert(canvas(), canvas_chain);
    fonts.families.insert(FontFamily::Monospace, code_chain);
    fonts.families.insert(notes(), notes_chain);
    fonts
}

pub fn install(
    ctx: &Context,
    interface: Option<&Path>,
    notes_font: Option<&Path>,
    ui_scale: f32,
) {
    ctx.set_fonts(definitions(interface, notes_font, ui_scale));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, FontId};

    /// Every private-use character written in the sources: the icons.
    fn icons_in_sources(dir: &Path, out: &mut Vec<char>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                icons_in_sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let source = std::fs::read_to_string(path).unwrap();
                let literal = source.chars();
                let escaped = source.split("\\u{").skip(1).filter_map(|rest| {
                    let code = u32::from_str_radix(rest.split('}').next()?, 16).ok()?;
                    char::from_u32(code)
                });
                // The ends of the range appear in the PDF export's filter.
                out.extend(literal.chain(escaped).filter(|c| {
                    ('\u{E000}'..='\u{F8FF}').contains(c) && !matches!(c, '\u{E000}' | '\u{F8FF}')
                }));
            }
        }
    }

    fn loaded(definitions: FontDefinitions) -> egui::Context {
        let ctx = egui::Context::default();
        ctx.set_fonts(definitions);
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        ctx
    }

    #[test]
    fn every_icon_and_script_has_a_glyph() {
        let ctx = loaded(definitions(None, None, DEFAULT_UI_SCALE));
        let mut icons = Vec::new();
        icons_in_sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut icons,
        );
        assert!(icons.len() > 100);
        // The icon font itself must have each one: another font's private glyph is not enough.
        let subset = skrifa::FontRef::from_index(ICONS, 0).unwrap();
        let charmap = skrifa::MetadataProvider::charmap(&subset);
        for icon in icons {
            assert!(
                charmap.map(icon).is_some(),
                "no icon for U+{:04X}",
                icon as u32
            );
        }
        for family in [FontFamily::Proportional, canvas(), notes(), FontFamily::Monospace] {
            let font = FontId::new(14.0, family.clone());
            for c in "Aé αβγΩ Жд ∑∫√≤ →⇒ ★✓".chars() {
                assert!(
                    ctx.fonts_mut(|f| f.has_glyph(&font, c)),
                    "{family:?} lacks {c}"
                );
            }
        }
    }

    /// Icons are square and centre themselves: fractional spaces would push them off centre.
    #[test]
    fn labels_are_not_padded_with_fractional_spaces() {
        fn check(dir: &Path) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    check(&path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let source = std::fs::read_to_string(&path).unwrap();
                    let padded = |c: char| ('\u{2000}'..='\u{200A}').contains(&c);
                    assert!(!source.contains(padded), "{}", path.display());
                }
            }
        }
        check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    }

    /// The interface size scales interface text only.
    #[test]
    fn the_interface_size_leaves_document_text_alone() {
        let width = |scale, family: FontFamily| {
            let ctx = loaded(definitions(None, None, scale));
            let font = FontId::new(20.0, family);
            ctx.fonts_mut(|f| {
                f.layout_no_wrap("Interface".into(), font, egui::Color32::WHITE)
                    .size()
                    .x
            })
        };
        let (small, large) = (
            width(1.0, FontFamily::Proportional),
            width(1.4, FontFamily::Proportional),
        );
        assert!(large > small * 1.3, "{small} {large}");
        assert_eq!(width(1.0, canvas()), width(1.4, canvas()));
    }

    /// egui places glyphs by their side bearing: a wrong one pushes an icon off centre.
    #[test]
    fn icon_side_bearings_match_their_outlines() {
        use skrifa::MetadataProvider as _;
        let font = skrifa::FontRef::from_index(ICONS, 0).unwrap();
        let metrics = font.glyph_metrics(
            skrifa::instance::Size::unscaled(),
            skrifa::instance::LocationRef::default(),
        );
        for (code, glyph) in font.charmap().mappings() {
            let (Some(bearing), Some(bounds)) =
                (metrics.left_side_bearing(glyph), metrics.bounds(glyph))
            else {
                continue;
            };
            assert_eq!(bearing, bounds.x_min, "U+{code:04X}");
        }
    }

    #[test]
    fn an_unreadable_user_font_is_ignored() {
        let root = crate::test_support::isolated_dir!(an_unreadable_user_font_is_ignored);
        let bad = root.join("bad.ttf");
        std::fs::write(&bad, b"not a font").unwrap();
        assert!(!is_usable(&bad));
        // Loading it must not panic.
        loaded(definitions(Some(&bad), Some(&bad), 1.0));
    }
}
