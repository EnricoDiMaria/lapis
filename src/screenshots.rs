//! Screenshot: reading from the clipboard or a file, saving as PNG, Markdown support for notes,
//! and asynchronous handling (reading from the clipboard may invoke external programs
//! and must not block the UI).

use eframe::egui;
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// Non-premultiplied RGBA8 image.
pub struct Shot {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Shot {
    pub fn from_bytes(bytes: &[u8]) -> Option<Shot> {
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        Some(Shot {
            width: img.width(),
            height: img.height(),
            rgba: img.into_raw(),
        })
    }

    pub fn from_file(path: &Path) -> Option<Shot> {
        Shot::from_bytes(&std::fs::read(path).ok()?)
    }

    pub fn downscaled(self, max_width: u32) -> Shot {
        if self.width <= max_width || self.width == 0 {
            return self;
        }
        let nh = ((self.height as f64) * (max_width as f64) / (self.width as f64))
            .round()
            .max(1.0) as u32;
        let Some(img) = image::RgbaImage::from_raw(self.width, self.height, self.rgba) else {
            return Shot {
                width: 0,
                height: 0,
                rgba: Vec::new(),
            };
        };
        let small =
            image::imageops::resize(&img, max_width, nh, image::imageops::FilterType::Triangle);
        Shot {
            width: small.width(),
            height: small.height(),
            rgba: small.into_raw(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0
            || self.height == 0
            || self.rgba.len() < (self.width as usize) * (self.height as usize) * 4
    }
}

pub fn is_image_path(p: &Path) -> bool {
    matches!(
        p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif")
    )
}

/// Reads an image from the system clipboard (blocking: must be called from a thread).
/// 1) arboard (X11 and, with the `wayland-data-control` feature, Wayland)
/// 2) External commands, as you already do for text: wl-paste (Wayland) and xclip (X11)
fn read_clipboard_image() -> Option<Shot> {
    // On Wayland the compositor can supply the browser's encoded image directly.
    // Consult its advertised types before probing through arboard's X11 fallback.
    #[cfg(target_os = "linux")]
    let wayland_types = std::env::var_os("WAYLAND_DISPLAY")
        .and_then(|_| crate::clipboard::clip_run_capture(9, "wl-paste", &["--list-types"]));
    #[cfg(target_os = "linux")]
    if let Some(types) = &wayland_types
        && let Some(shot) = read_advertised_image("wl-paste", types)
    {
        return Some(shot);
    }
    if let Ok(mut cb) = arboard::Clipboard::new()
        && let Ok(img) = cb.get_image()
    {
        let shot = Shot {
            width: img.width as u32,
            height: img.height as u32,
            rgba: img.bytes.into_owned(),
        };
        if !shot.is_empty() {
            return Some(shot);
        }
    }
    #[cfg(target_os = "linux")]
    {
        let skip_wayland = wayland_types.is_some();
        external_clipboard_types(skip_wayland)
            .find_map(|(cmd, types)| read_advertised_image(cmd, &types))
    }
    #[cfg(not(target_os = "linux"))]
    None
}

#[cfg(target_os = "linux")]
fn read_advertised_image(cmd: &str, types: &str) -> Option<Shot> {
    for mime in ["image/png", "image/jpeg", "image/webp"] {
        if !types.lines().any(|kind| kind.trim() == mime) {
            continue;
        }
        let args: &[&str] = if cmd == "wl-paste" {
            &["--type", mime]
        } else {
            &["-selection", "clipboard", "-t", mime, "-o"]
        };
        if let Ok(out) = Command::new(cmd)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            && out.status.success()
            && let Some(shot) = Shot::from_bytes(&out.stdout)
        {
            return Some(shot);
        }
    }
    None
}

/// Windows and macOS use the native clipboard to show the radial image action.
#[cfg(not(target_os = "linux"))]
pub fn clipboard_has_image() -> bool {
    arboard::Clipboard::new()
        .ok()
        .map_or(false, |mut cb| cb.get_image().is_ok())
}

#[cfg(target_os = "linux")]
pub fn clipboard_has_image() -> bool {
    if arboard::Clipboard::new()
        .ok()
        .is_some_and(|mut cb| cb.get_image().is_ok())
    {
        return true;
    }
    external_clipboard_types(false)
        .any(|(_, types)| types.lines().any(|line| line.trim().starts_with("image/")))
}

#[cfg(target_os = "linux")]
fn external_clipboard_types(skip_wayland: bool) -> impl Iterator<Item = (&'static str, String)> {
    let attempts: [(&str, &[&str]); 2] = [
        ("wl-paste", &["--list-types"]),
        ("xclip", &["-selection", "clipboard", "-t", "TARGETS", "-o"]),
    ];
    attempts
        .into_iter()
        .skip(usize::from(skip_wayland))
        .filter_map(|(cmd, args)| {
            Command::new(cmd)
                .args(args)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| (cmd, String::from_utf8_lossy(&out.stdout).into_owned()))
        })
}

pub fn is_image_placeholder(text: &str) -> bool {
    let t = text.trim();
    let Some(rest) = t.strip_prefix('\u{25A8}') else {
        return false;
    };
    let rest = rest.trim();
    let mut it = rest.splitn(2, 'x');
    matches!(
        (
            it.next().map(|a| a.trim().parse::<u32>()),
            it.next().map(|b| b.trim().parse::<u32>())
        ),
        (Some(Ok(_)), Some(Ok(_)))
    )
}

pub fn save_png(shot: &Shot, dir: &Path) -> io::Result<PathBuf> {
    use image::{
        ExtendedColorType, ImageEncoder,
        codecs::png::{CompressionType, FilterType, PngEncoder},
    };
    use std::io::Write as _;
    std::fs::create_dir_all(dir)?;
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut path = dir.join(format!("shot_{millis}.png"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("shot_{millis}_{n}.png"));
        n += 1;
    }
    let mut file = io::BufWriter::new(std::fs::File::create(&path)?);
    PngEncoder::new_with_quality(&mut file, CompressionType::Fast, FilterType::Sub)
        .write_image(
            &shot.rgba,
            shot.width,
            shot.height,
            ExtendedColorType::Rgba8,
        )
        .map_err(io::Error::other)?;
    file.flush()?;
    Ok(path)
}

/// The PNG file of a picture, as `save_png` writes it.
pub fn encode_png(shot: &Shot) -> io::Result<Vec<u8>> {
    use image::{
        ExtendedColorType, ImageEncoder,
        codecs::png::{CompressionType, FilterType, PngEncoder},
    };
    let mut bytes = Vec::new();
    PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Sub)
        .write_image(&shot.rgba, shot.width, shot.height, ExtendedColorType::Rgba8)
        .map_err(io::Error::other)?;
    Ok(bytes)
}

pub fn markdown_image(path: &Path) -> String {
    let clean = crate::paths::file_uri(path).replace(' ', "%20");
    format!("![image]({clean})")
}

#[derive(Clone, Debug)]
pub enum ShotTarget {
    Pdf {
        page: u32,
        center: (f32, f32),
    },
    Note {
        page: u32,
        cursor: usize,
    },
    NoteClipboard {
        page: u32,
        cursor: usize,
        selected: String,
        text: Option<String>,
    },
    Editor {
        id: egui::Id,
    },
}

#[derive(Default)]
pub struct ShotRead {
    pub image: Option<Shot>,
    pub text: Option<String>,
}

#[derive(Default)]
pub struct ShotJobs {
    pending: VecDeque<(ShotTarget, Receiver<ShotRead>)>,
    #[cfg(test)]
    pub(crate) clipboard_for_test: VecDeque<Option<Shot>>,
}

impl ShotJobs {
    pub fn cancel_pending(&mut self) {
        self.pending.clear();
    }

    #[cfg(test)]
    pub(crate) fn pending_for_test(
        &mut self,
        target: ShotTarget,
    ) -> std::sync::mpsc::Sender<ShotRead> {
        let (tx, rx) = channel();
        self.pending.push_back((target, rx));
        tx
    }

    pub fn request_clipboard(&mut self, ctx: &egui::Context, target: ShotTarget) -> bool {
        #[cfg(test)]
        if let Some(result) = self.clipboard_for_test.pop_front() {
            return self
                .pending_for_test(target)
                .send(ShotRead {
                    image: result,
                    text: None,
                })
                .is_ok();
        }
        let wants_image = !matches!(target, ShotTarget::Editor { .. });
        let wants_text = matches!(
            target,
            ShotTarget::NoteClipboard { text: None, .. } | ShotTarget::Editor { .. }
        );
        self.spawn(ctx, target, move || {
            let image = wants_image
                .then(read_clipboard_image)
                .flatten()
                .map(|shot| shot.downscaled(1600));
            let text = if image.is_none() && wants_text {
                crate::clipboard::SystemClipboard::new()
                    .get_text()
                    .filter(|text| !is_image_placeholder(text))
            } else {
                None
            };
            ShotRead { image, text }
        })
    }

    pub fn request_file(&mut self, ctx: &egui::Context, target: ShotTarget, path: PathBuf) -> bool {
        self.spawn(ctx, target, move || ShotRead {
            image: Shot::from_file(&path).map(|shot| shot.downscaled(1600)),
            text: None,
        })
    }

    fn spawn(
        &mut self,
        ctx: &egui::Context,
        target: ShotTarget,
        f: impl FnOnce() -> ShotRead + Send + 'static,
    ) -> bool {
        if self.pending.len() >= 8 {
            return false;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
        self.pending.push_back((target, rx));
        true
    }

    pub fn poll(&mut self) -> Option<(ShotTarget, ShotRead)> {
        let res = match self.pending.front()?.1.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => ShotRead::default(),
        };
        let (target, _) = self.pending.pop_front()?;
        Some((target, res))
    }
}

#[derive(Default)]
pub struct ClipboardPaste {
    pub image: Option<std::sync::Arc<egui::ColorImage>>,
    pub text: Option<String>,
}

fn paste_key(key: egui::Key, modifiers: egui::Modifiers) -> bool {
    key == egui::Key::Paste
        || (key == egui::Key::V && modifiers.command_only())
        || (cfg!(target_os = "windows") && modifiers.shift && key == egui::Key::Insert)
}

/// eframe's automatic translation is disabled so it cannot read the system clipboard
/// synchronously. Preserve the ordinary egui Cut/Copy events for focused widgets.
pub fn translate_cut_and_copy(ctx: &egui::Context) {
    use egui::{Event, Key};
    ctx.input_mut(|input| {
        for event in &mut input.events {
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = *event
            {
                if key == Key::Cut
                    || (key == Key::X && modifiers.command_only())
                    || (cfg!(target_os = "windows") && modifiers.shift && key == Key::Delete)
                {
                    *event = Event::Cut;
                } else if key == Key::Copy
                    || (key == Key::C && modifiers.command_only())
                    || (cfg!(target_os = "windows") && modifiers.ctrl && key == Key::Insert)
                {
                    *event = Event::Copy;
                }
            }
        }
    });
}

pub fn take_pastes(ctx: &egui::Context) -> Vec<ClipboardPaste> {
    ctx.input_mut(|input| take_paste_events(&mut input.events))
}

fn take_paste_events(events: &mut Vec<egui::Event>) -> Vec<ClipboardPaste> {
    use egui::Event;
    let mut keys = 0;
    let mut native: Vec<ClipboardPaste> = Vec::new();
    events.retain_mut(|event| match event {
        Event::Key {
            key,
            pressed: true,
            repeat,
            modifiers,
            ..
        } if paste_key(*key, *modifiers) => {
            keys += usize::from(!*repeat);
            false
        }
        // Native accessibility actions can still supply a paste directly.
        Event::Paste(text) => {
            if let Some(last) = native.last_mut().filter(|last| last.text.is_none()) {
                last.text = Some(std::mem::take(text));
            } else {
                native.push(ClipboardPaste {
                    text: Some(std::mem::take(text)),
                    image: None,
                });
            }
            false
        }
        Event::PasteImage(image) => {
            if let Some(last) = native.last_mut().filter(|last| last.image.is_none()) {
                last.image = Some(image.clone());
            } else {
                native.push(ClipboardPaste {
                    image: Some(image.clone()),
                    text: None,
                });
            }
            false
        }
        _ => true,
    });
    if native.len() < keys {
        native.resize_with(keys, ClipboardPaste::default);
    }
    native
}

impl Shot {
    pub fn from_color_image(image: &egui::ColorImage) -> Self {
        Self {
            width: image.size[0] as u32,
            height: image.size[1] as u32,
            rgba: image
                .pixels
                .iter()
                .flat_map(|pixel| pixel.to_srgba_unmultiplied())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_uses_each_key_down_even_when_both_taps_arrive_in_one_frame() {
        let key = |pressed, repeat| egui::Event::Key {
            key: egui::Key::V,
            physical_key: None,
            pressed,
            repeat,
            modifiers: egui::Modifiers::COMMAND,
        };
        assert_eq!(take_paste_events(&mut vec![key(true, false)]).len(), 1);
        assert!(take_paste_events(&mut vec![key(false, false)]).is_empty());
        assert_eq!(
            take_paste_events(&mut vec![
                key(true, false),
                key(false, false),
                key(true, false),
                key(true, true),
                key(false, false)
            ])
            .len(),
            2
        );
    }

    #[test]
    fn native_image_and_its_companion_text_share_one_paste() {
        let image = std::sync::Arc::new(egui::ColorImage::filled([2, 2], egui::Color32::RED));
        let mut events = vec![
            egui::Event::Paste("https://example.com/image.jpg".into()),
            egui::Event::PasteImage(image),
        ];
        let pastes = take_paste_events(&mut events);
        assert!(matches!(
            pastes.as_slice(),
            [ClipboardPaste {
                image: Some(_),
                text: Some(_)
            }]
        ));
        assert!(events.is_empty());
    }
}
