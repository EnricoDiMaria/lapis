//! PDF validation and table of contents extraction.

use mupdf::Document;
use std::path::Path;

#[derive(Clone)]
pub(crate) struct TocItem {
    pub(crate) title: String,
    pub(crate) page: Option<u32>,
    pub(crate) children: Vec<Self>,
}

/// Validate a candidate before replacing the active document or its lock.
pub(crate) fn inspect_pdf(path: &Path) -> Result<(u32, Vec<TocItem>, (f32, f32)), String> {
    let doc =
        Document::open(path.to_str().ok_or("Invalid file path")?).map_err(|e| e.to_string())?;
    if !doc.is_pdf() {
        return Err("The selected file is not a PDF".into());
    }
    if doc.needs_password().map_err(|e| e.to_string())? {
        return Err("Password-protected PDFs must be unlocked before opening".into());
    }
    let count = doc.page_count().map_err(|e| e.to_string())?;
    if count <= 0 {
        return Err("The PDF has no pages".into());
    }
    let bounds = doc
        .load_page(0)
        .and_then(|p| p.bounds())
        .map_err(|e| e.to_string())?;
    let (w, h) = (bounds.x1 - bounds.x0, bounds.y1 - bounds.y0);
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return Err("The first PDF page has invalid dimensions".into());
    }
    Ok((count as u32, outline(&doc), (w, h)))
}

pub(crate) fn outline(doc: &Document) -> Vec<TocItem> {
    fn item(node: mupdf::Outline) -> TocItem {
        TocItem {
            title: node.title,
            page: node
                .dest
                .and_then(|dest| dest.loc.page_number.checked_add(1)),
            children: node.down.into_iter().map(item).collect(),
        }
    }
    doc.outlines()
        .unwrap_or_default()
        .into_iter()
        .map(item)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_keeps_nested_bookmarks_and_their_destinations() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(outline_keeps_nested_bookmarks_and_their_destinations);
        let path = root.join("outline.pdf");
        crate::notes::tests::write_save_fixture_pdf(&path, 3, 0, false);
        let mut doc = lopdf::Document::load(&path).unwrap();
        let pages = doc.get_pages();
        let chapter = doc.add_bookmark(
            lopdf::Bookmark::new("Chapter".into(), [0.0; 3], 0, pages[&1]),
            None,
        );
        let section = doc.add_bookmark(
            lopdf::Bookmark::new("Section".into(), [0.0; 3], 0, pages[&2]),
            Some(chapter),
        );
        doc.add_bookmark(
            lopdf::Bookmark::new("Topic".into(), [0.0; 3], 0, pages[&3]),
            Some(section),
        );
        let outline_id = doc.build_outline().unwrap();
        doc.catalog_mut().unwrap().set("Outlines", outline_id);
        doc.save(&path).unwrap();
        let (_, tree, _) = inspect_pdf(&path).unwrap();
        assert_eq!(tree[0].page, Some(1));
        assert_eq!(tree[0].children[0].page, Some(2));
        let topic = &tree[0].children[0].children[0];
        assert_eq!(topic.title, "Topic");
        assert_eq!(topic.page, Some(3));
    }
}
