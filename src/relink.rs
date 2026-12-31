//! Finds local backups that lost their PDF: an editor stripped the embedded id and the file was
//! also renamed or moved, so only the user can say whether they belong together.

use std::path::{Path, PathBuf};

pub(crate) struct Candidate {
    pub(crate) id: String,
    /// Where the PDF of this backup used to be.
    pub(crate) old_path: PathBuf,
    pub(crate) notes: usize,
    pub(crate) annotations: usize,
    pub(crate) sketches: usize,
    same_name: bool,
    same_pages: bool,
}

/// Backups whose PDF is gone, best match first. With `likely_only`, only those with the same
/// file name or page count as `pdf`.
pub(crate) fn candidates(pdf: &Path, pages: u32, likely_only: bool) -> Vec<Candidate> {
    let mut found: Vec<_> = crate::docid::known_documents()
        .into_iter()
        .filter(|(_, old_path)| !old_path.exists())
        .filter_map(|(id, old_path)| {
            let data = crate::notes::read_backup(&id)?;
            let notes = data.notes.len();
            let annotations = data.annotations.values().map(Vec::len).sum();
            let sketches = data.sketches.len();
            if notes + annotations + sketches == 0 {
                return None;
            }
            let same_name = old_path.file_name() == pdf.file_name();
            let same_pages = crate::doc_store::load(&id).is_some_and(|r| r.entry.total_pages == pages);
            (!likely_only || same_name || same_pages).then_some(Candidate {
                id,
                old_path,
                notes,
                annotations,
                sketches,
                same_name,
                same_pages,
            })
        })
        .collect();
    found.sort_by_key(|c| (!c.same_name, !c.same_pages));
    found
}
