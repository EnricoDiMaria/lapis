//! Per-document state, one JSON file per document id (`<data_dir>/documents/<id>.json`).
//!
//! `state.json` keeps only the recent list, which is short, can be cleared and is matched by path.
//! These records have none of those limits and follow the document id across renames (see
//! `docid.rs`). One file per document also means windows cannot overwrite each other's records:
//! a document is open in one window at a time.

use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::RecentFileEntry;

/// Choices that apply to one document only. Unset values follow the global settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocOverrides {
    pub pen_width: Option<f32>,
    pub eraser_px: Option<f32>,
    /// Spellcheck switched off for this document.
    pub spellcheck_off: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocRecord {
    /// Reading position, layout, bookmarks, hidden pages.
    pub entry: RecentFileEntry,
    #[serde(default)]
    pub overrides: DocOverrides,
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
