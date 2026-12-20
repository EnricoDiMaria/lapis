//! Images pasted into notes, and how they are referenced so that they can travel with the PDF.
//!
//! In memory (and on screen, and in exports) a note refers to its image with the `file://` URI of
//! a file in the media folder of this device. That is what every renderer understands, but it
//! means nothing on another device. In the PDF the same reference is written as
//! `lapis-media:NAME`, a name that does not depend on the device, and the image file itself is
//! carried by the PDF (see `notes.rs`). Loading turns the portable form back into the path of this
//! device's media folder.
//!
//! The two forms are converted at the border of the saved data only. A reference is recognised as
//! a Lapis image by where it points: a file in a `screenshots` folder inside a `media` folder.
//! Other images (any file the user linked) are left exactly as written.

use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Prefix of the portable reference to an image of the media folder.
pub(crate) const SCHEME: &str = "lapis-media:";

/// A stored image: its name in the media folder and where it is on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MediaRef {
    pub name: String,
    pub path: PathBuf,
}

/// Whether `name` is the name of a stored image: a plain file name, never a path, so that a
/// stored reference cannot point outside the media folder.
pub(crate) fn is_media_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// The byte ranges of the destinations of the images (`![alt](destination)`) in `text`, outside
/// code. A title after the destination and `<...>` around it are not part of the range.
fn image_destinations(text: &str) -> Vec<Range<usize>> {
    let code = crate::markdown::code_and_math_ranges(text);
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] != b'!' || bytes[i + 1] != b'[' || crate::markdown::in_ranges(&code, i) {
            i += 1;
            continue;
        }
        // The end of the alt text, then the opening parenthesis straight after it.
        let Some(close) = text[i + 2..].find(']').map(|p| i + 2 + p) else {
            break;
        };
        if bytes.get(close + 1) != Some(&b'(') {
            i = close + 1;
            continue;
        }
        let start = close + 2;
        // The matching closing parenthesis.
        let mut depth = 1;
        let mut end = None;
        for (offset, b) in bytes[start..].iter().enumerate() {
            match b {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(start + offset);
                        break;
                    }
                }
                b'\n' => break,
                _ => {}
            }
        }
        let Some(end) = end else {
            i = close + 1;
            continue;
        };
        let inner = &text[start..end];
        let lead = inner.len() - inner.trim_start().len();
        let mut from = start + lead;
        let to;
        let trimmed = inner.trim();
        if let Some(rest) = trimmed.strip_prefix('<')
            && let Some(close) = rest.find('>')
        {
            from += 1;
            to = from + close;
        } else if let Some(space) = trimmed.find(char::is_whitespace) {
            // `url "title"`
            to = from + space;
        } else {
            to = from + trimmed.len();
        }
        if from < to {
            found.push(from..to);
        }
        i = end + 1;
    }
    found
}

/// The name of a stored image when `path` is in the media folder of Lapis, which is a `media`
/// folder holding (directly, or in a folder for the document) a `screenshots` folder.
fn media_name_in_path(path: &Path) -> Option<String> {
    // A path that climbs out of a folder is not what it looks like.
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::CurDir))
    {
        return None;
    }
    let parts: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let n = parts.len();
    if n < 3 || parts[n - 2] != "screenshots" {
        return None;
    }
    let in_media = parts[n - 3] == "media" || (n >= 4 && parts[n - 4] == "media");
    (in_media && is_media_name(&parts[n - 1])).then(|| parts[n - 1].clone())
}

/// The name of the stored image a destination refers to, in either form.
fn media_name_of(dest: &str) -> Option<String> {
    if let Some(name) = dest.strip_prefix(SCHEME) {
        return is_media_name(name).then(|| name.to_owned());
    }
    media_name_in_path(&crate::export::note_image_path(dest)?)
}

/// `text` with the destinations in `ranges` replaced by `replace(destination)` where it returns
/// something.
fn rewrite<'a>(
    text: &'a str,
    ranges: &[Range<usize>],
    mut replace: impl FnMut(&str) -> Option<String>,
) -> Cow<'a, str> {
    let mut out = String::new();
    let mut last = 0;
    for range in ranges {
        if let Some(new) = replace(&text[range.clone()]) {
            out.push_str(&text[last..range.start]);
            out.push_str(&new);
            last = range.end;
        }
    }
    if last == 0 && out.is_empty() {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[last..]);
    Cow::Owned(out)
}

/// The note as it is saved in the PDF: images of the media folder are referred to by name.
pub(crate) fn portable_note(text: &str) -> Cow<'_, str> {
    if !text.contains("![") {
        return Cow::Borrowed(text);
    }
    rewrite(text, &image_destinations(text), |dest| {
        if dest.starts_with(SCHEME) {
            return None;
        }
        media_name_in_path(&crate::export::note_image_path(dest)?).map(|name| format!("{SCHEME}{name}"))
    })
}

/// The note as it is used on this device: references by name point into `screenshots_dir`.
pub(crate) fn local_note<'a>(text: &'a str, screenshots_dir: &Path) -> Cow<'a, str> {
    if !text.contains(SCHEME) {
        return Cow::Borrowed(text);
    }
    rewrite(text, &image_destinations(text), |dest| {
        let name = dest.strip_prefix(SCHEME).filter(|name| is_media_name(name))?;
        Some(crate::paths::file_uri(&screenshots_dir.join(name)).replace(' ', "%20"))
    })
}

/// Whether two notes are the same, however their images are written.
pub(crate) fn same_note(a: &str, b: &str) -> bool {
    a == b || portable_note(a) == portable_note(b)
}

/// The names of the stored images a note refers to, in order, without repeats.
pub(crate) fn note_media_names(text: &str) -> Vec<String> {
    if !text.contains("![") {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    image_destinations(text)
        .into_iter()
        .filter_map(|range| media_name_of(&text[range]))
        .filter(|name| seen.insert(name.clone()))
        .collect()
}

/// The stored images a note refers to that exist as files, found in `screenshots_dir` or, for a
/// path written out in full, where that path points.
pub(crate) fn note_media(text: &str, screenshots_dir: &Path) -> Vec<MediaRef> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for range in image_destinations(text) {
        let dest = &text[range];
        let Some(name) = media_name_of(dest) else { continue };
        if !seen.insert(name.clone()) {
            continue;
        }
        let local = screenshots_dir.join(&name);
        let written = crate::export::note_image_path(dest).filter(|path| path.is_file());
        if let Some(path) = written.or_else(|| local.is_file().then_some(local)) {
            found.push(MediaRef { name, path });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIR: &str = "/home/me/.local/share/lapis/media/abc123/screenshots";

    fn shot(name: &str) -> String {
        format!("{DIR}/{name}")
    }

    fn note_with(name: &str) -> String {
        format!("Intro\n![image](file://{})\nOutro", shot(name))
    }

    #[test]
    fn names_are_plain_file_names() {
        assert!(is_media_name("shot_1700000000000.png"));
        assert!(is_media_name("shot_17_2.png"));
        for bad in ["", ".hidden.png", "../x.png", "a/b.png", "a\\b.png", "sp ace.png", "x\u{e9}.png", &"a".repeat(300)] {
            assert!(!is_media_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn an_image_of_the_media_folder_becomes_a_name_and_back() {
        let note = note_with("shot_1.png");
        let portable = portable_note(&note);
        assert_eq!(portable, "Intro\n![image](lapis-media:shot_1.png)\nOutro");
        // On this device the name leads to the media folder again.
        let local = local_note(&portable, Path::new(DIR));
        assert_eq!(local, note);
        // Already portable and untouched text are returned as they are.
        assert!(matches!(portable_note(&portable), Cow::Borrowed(_)));
        assert!(matches!(portable_note("no images"), Cow::Borrowed(_)));
        assert!(matches!(local_note("no images", Path::new(DIR)), Cow::Borrowed(_)));
    }

    #[test]
    fn the_same_reference_is_found_whatever_the_device() {
        // The path of another device's media folder is recognised too, so that notes written by
        // an older version become portable the next time they are saved.
        let windows = "![image](file:///C:/Users/me/AppData/Local/lapis/media/abc/screenshots/shot_2.png)";
        assert_eq!(portable_note(windows), "![image](lapis-media:shot_2.png)");
        // A session of the tutorial keeps its media folder next to its notes.
        let session = "![image](file:///tmp/session/media/screenshots/shot_3.png)";
        assert_eq!(portable_note(session), "![image](lapis-media:shot_3.png)");
        // The destination is found in a title or with brackets too.
        let titled = format!("![a](file://{} \"title\")", shot("shot_4.png"));
        assert_eq!(portable_note(&titled), "![a](lapis-media:shot_4.png \"title\")");
        let bracketed = format!("![a](<file://{}>)", shot("shot_5.png"));
        assert_eq!(portable_note(&bracketed), "![a](<lapis-media:shot_5.png>)");
        // Several, and spaces written as %20.
        let two = format!("![a](file://{})\n![b](file://{})", shot("shot_6.png"), shot("shot_7.png"));
        assert_eq!(portable_note(&two), "![a](lapis-media:shot_6.png)\n![b](lapis-media:shot_7.png)");
    }

    #[test]
    fn other_images_and_code_are_left_alone() {
        for same in [
            "![pic](file:///home/me/Pictures/holiday.png)",
            "![pic](file:///home/me/screenshots/holiday.png)", // not in a media folder
            "![pic](https://example.org/media/screenshots/x.png)", // not a local file
            "![pic](relative/media/screenshots/x.png)",
            "![pic](file:///a/media/x/screenshots/../../evil.png)",
            "[not an image](file:///a/media/x/screenshots/shot_1.png)",
            "```\n![image](file:///a/media/x/screenshots/shot_1.png)\n```",
            "`![image](file:///a/media/x/screenshots/shot_1.png)`",
        ] {
            assert_eq!(portable_note(same), same, "{same}");
        }
        // A name that is not a plain file name is never turned into a path.
        let sneaky = "![x](lapis-media:../../etc/passwd)";
        assert_eq!(local_note(sneaky, Path::new(DIR)), sneaky);
        assert!(note_media_names(sneaky).is_empty());
    }

    #[test]
    fn notes_are_the_same_however_their_images_are_written() {
        let absolute = note_with("shot_1.png");
        let portable = portable_note(&absolute).into_owned();
        assert!(same_note(&absolute, &portable));
        assert!(same_note(&portable, &absolute));
        assert!(!same_note(&absolute, &note_with("shot_2.png")));
        assert!(!same_note(&absolute, "Intro\nOutro"));
        assert!(same_note("plain", "plain"));
    }

    #[test]
    fn the_images_of_a_note_are_listed_once_in_order() {
        let text = format!(
            "![a](file://{})\n![b](lapis-media:shot_2.png)\n![again](lapis-media:shot_1.png)\n![x](file:///home/me/x.png)",
            shot("shot_1.png")
        );
        assert_eq!(note_media_names(&text), ["shot_1.png", "shot_2.png"]);
        assert!(note_media_names("nothing").is_empty());
    }

    #[test]
    fn only_images_that_exist_are_found_on_disk() {
        let dir = tempfile_dir("only_images_that_exist");
        std::fs::write(dir.join("shot_1.png"), b"png").unwrap();
        let text = "![a](lapis-media:shot_1.png)\n![b](lapis-media:shot_9.png)";
        let found = note_media(text, &dir);
        assert_eq!(found, vec![MediaRef { name: "shot_1.png".into(), path: dir.join("shot_1.png") }]);
        // A path written out in full is read where it points; if that file is gone the media
        // folder of this device is tried.
        let media = dir.join("media").join("abc").join("screenshots");
        std::fs::create_dir_all(&media).unwrap();
        std::fs::write(media.join("shot_5.png"), b"png").unwrap();
        let written = format!("![c]({})", crate::paths::file_uri(&media.join("shot_5.png")));
        assert_eq!(note_media(&written, &dir).len(), 1);
        let gone = format!("![c]({})", crate::paths::file_uri(&dir.join("media").join("old").join("screenshots").join("shot_1.png")));
        let found = note_media(&gone, &dir);
        assert_eq!(found.len(), 1, "falls back to this device's copy");
        assert_eq!(found[0].path, dir.join("shot_1.png"));
    }

    fn tempfile_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lapis_media_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
