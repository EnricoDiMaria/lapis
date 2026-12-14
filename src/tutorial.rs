//! The bundled lesson PDF and its disposable practice session.

use crate::annotations::{AnnotationKind, PageAnnotation};
use crate::doc_lock;
use crate::notes::{self, BlankPageStyle, SketchPage};
use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const TEMPLATE: &[u8] = include_bytes!("../assets/tutorial/Lapis Tutorial.pdf");
const PDF_NAME: &str = "Lapis Tutorial.pdf";
const SESSION_DIR: &str = "session";

fn directory() -> PathBuf {
    crate::paths::data_dir().join("tutorials")
}

fn is_tutorial_root(path: &Path) -> bool {
    let root = directory();
    path == root || dunce::canonicalize(root).is_ok_and(|root| path == root)
}

pub(crate) fn session_dir_for(pdf: &Path) -> Option<&Path> {
    let dir = pdf.parent()?;
    (pdf.file_name()? == PDF_NAME
        && dir.file_name()? == SESSION_DIR
        && is_tutorial_root(dir.parent()?))
    .then_some(dir)
}

pub(crate) fn is_practice_copy(path: &Path) -> bool {
    if session_dir_for(path).is_some() {
        return true;
    }
    // Recognize numbered practice files created by older builds.
    let Some(dir) = path.parent() else {
        return false;
    };
    let Some(number) = dir
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.parse::<u32>().ok())
    else {
        return false;
    };
    let name = if number == 1 {
        PDF_NAME.to_string()
    } else {
        format!("Lapis Tutorial ({number}).pdf")
    };
    path.file_name().is_some_and(|file| file == name.as_str())
        && dir.parent().is_some_and(is_tutorial_root)
}

pub(crate) struct PracticeSession {
    dir: PathBuf,
    // The lock is outside the disposable directory.
    _lock: doc_lock::DocLock,
}

impl PracticeSession {
    pub(crate) fn start() -> io::Result<Self> {
        let root = directory();
        fs::create_dir_all(&root)?;
        let root = dunce::canonicalize(root)?;
        let lock = doc_lock::acquire(&root.join("practice.lock")).map_err(|error| match error {
            doc_lock::LockError::Busy => io::Error::other("The tutorial is still in use"),
            doc_lock::LockError::Io(error) => error,
        })?;
        let session = Self {
            dir: root.join(SESSION_DIR),
            _lock: lock,
        };
        remove_session_dir(&session.dir)?;
        fs::create_dir(&session.dir)?;
        let path = session.pdf_path();
        crate::paths::write_atomic(&path, TEMPLATE)?;
        seed(&path)?;
        Ok(session)
    }

    pub(crate) fn pdf_path(&self) -> PathBuf {
        self.dir.join(PDF_NAME)
    }

    pub(crate) fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.dir)
            || path
                .parent()
                .is_some_and(|parent| doc_lock::canonical(parent).starts_with(&self.dir))
    }
}

impl Drop for PracticeSession {
    fn drop(&mut self) {
        if let Err(error) = remove_session_dir(&self.dir) {
            eprintln!("Lapis: could not discard the tutorial session: {error}");
        }
    }
}

fn remove_session_dir(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn seed(path: &Path) -> io::Result<()> {
    let notes = HashMap::from([
        (3, "## Shade and temperature\n\n**Observation:** Shade was cooler.\n\n$\\Delta T = 32 - 24 = 8$\n\n- Was the wind the same?".into()),
        (6, "## Courtyard field note\n\nWhat was the difference between the two readings? :: 8 degrees.\n\nQ: What did the field note leave out?\nA: Wind and surface temperature.\nA: The time of day.\nA: The air temperature in the shade.".into()),
    ]);
    let highlight = mark(
        AnnotationKind::Highlight,
        [250, 204, 21],
        [
            (43.0 / 760.0, 202.0 / 540.0),
            (482.0 / 760.0, 221.0 / 540.0),
        ],
    );
    let mut sketch = SketchPage::new(BlankPageStyle::Grid);
    sketch.strokes = [
        [(28.0, 40.0), (28.0, 148.0)],
        [(28.0, 148.0), (192.0, 148.0)],
    ]
    .into_iter()
    .map(|points| mark(AnnotationKind::Freehand, [37, 99, 235], points))
    .collect();

    // Establish the observed revision before committing the sample edits.
    let _ = notes::load_doc_data(path);
    notes::commit_doc_data(
        path,
        &notes,
        &HashMap::from([(4, vec![highlight])]),
        Default::default(),
        &HashMap::from([(5, sketch)]),
    )
}

fn mark(kind: AnnotationKind, color: [u8; 3], points: [(f32, f32); 2]) -> PageAnnotation {
    PageAnnotation {
        kind,
        color,
        points: points.into(),
        text: String::new(),
        font_size: 18.0,
        bold: false,
        italic: false,
        stroke_width: 3.0,
        widths: Vec::new(),
        native_source: None,
    }
}
