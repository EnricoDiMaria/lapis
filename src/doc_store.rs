//! Per-document state, one JSON file per document id (`<data_dir>/documents/<id>.json`).
//!
//! `state.json` keeps only the recent list, which is short, can be cleared and is matched by path.
//! These records have none of those limits and follow the document id across renames (see
//! `docid.rs`). One file per document also means windows cannot overwrite each other's records:
//! a document is open in one window at a time.

use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::{BookmarkItem, RecentFileEntry};

/// Choices that apply to one document only. Unset values follow the global settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocOverrides {
    pub pen_width: Option<f32>,
    pub eraser_px: Option<f32>,
    /// Spellcheck switched off for this document.
    pub spellcheck_off: bool,
    /// The template last picked for new blank pages in this file.
    pub blank_style: Option<crate::notes::BlankPageStyle>,
    /// Tool colours picked in this file, in the order of `AnnotationTool::color_slot`.
    pub colors: [Option<[u8; 3]>; 6],
    pub shape_kind: Option<crate::annotations::ShapeKind>,
    pub text_size: Option<f32>,
    pub text_bold: Option<bool>,
    pub text_italic: Option<bool>,
    pub sketch_color: Option<[u8; 3]>,
    pub sketch_size: Option<u8>,
    pub sketch_paper: Option<crate::notes::BlankPageStyle>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocRecord {
    /// Reading position, layout, bookmarks, hidden pages.
    pub entry: RecentFileEntry,
    #[serde(default)]
    pub overrides: DocOverrides,
}

/// The part of a record that belongs to the document rather than to this computer. It is also
/// embedded in the PDF, with the notes, so it travels with the file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocStudy {
    pub hidden_pages: BTreeSet<u32>,
    pub bookmarks: Vec<BookmarkItem>,
    pub overrides: DocOverrides,
}

impl DocStudy {
    /// Follows a page insertion, deletion or reorder; `map` returns `None` for a removed page.
    pub fn remap(&mut self, map: &dyn Fn(u32) -> Option<u32>) {
        self.hidden_pages = self.hidden_pages.iter().filter_map(|&p| map(p)).collect();
        self.bookmarks.retain_mut(|b| match map(b.page) {
            Some(page) => {
                b.page = page;
                true
            }
            None => false,
        });
    }
}

impl DocRecord {
    pub fn study(&self) -> DocStudy {
        DocStudy {
            hidden_pages: self.entry.hidden_pages.iter().copied().collect(),
            bookmarks: self.entry.bookmarks.clone(),
            overrides: self.overrides,
        }
    }
}

fn dir() -> PathBuf {
    crate::paths::data_dir().join("documents")
}

fn record_path(key: &str) -> PathBuf {
    dir().join(format!("{key}.json"))
}

pub fn load(key: &str) -> Option<DocRecord> {
    let path = record_path(key);
    let bytes = fs::read(&path).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(record) => Some(record),
        Err(_) => {
            // Keep the unreadable file before any later save.
            crate::paths::quarantine_corrupt(&path);
            None
        }
    }
}

pub fn save(key: &str, record: &DocRecord) -> io::Result<()> {
    fs::create_dir_all(dir())?;
    let json = serde_json::to_vec_pretty(record)?;
    crate::paths::write_atomic(&record_path(key), &json)
}

/// Runs once, on the first start with per-document records: copies the recent list, so that its
/// entries survive after they drop off that list.
pub fn migrate_recent(recent: &VecDeque<RecentFileEntry>) {
    if dir().exists() || fs::create_dir_all(dir()).is_err() {
        return;
    }
    for entry in recent.iter().filter(|e| Path::new(&e.path).is_file()) {
        let record = DocRecord {
            entry: entry.clone(),
            overrides: DocOverrides::default(),
        };
        if let Err(err) = save(&crate::docid::resolve_key(&entry.path), &record) {
            eprintln!("Lapis: could not migrate the state of {}: {err}", entry.name);
        }
    }
}
