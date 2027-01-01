//! MuPDF rasterization and the document-owned page and thumbnail workers.

use super::text::{PageText, extract_text};
use eframe::egui;
use mupdf::{Colorspace, Document, Matrix};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

const SCALE_STEP: f32 = 0.25;
const MIN_RENDER_SCALE: f32 = 0.5;
const MAX_RENDER_SCALE: f32 = 4.0;
const MAX_PAGE_PIXELS: f32 = 12_000_000.0;
const MAX_TEXTURE_SIDE: f32 = 8192.0;
const MAX_THUMBNAIL_SIDE: f32 = 256.0;
/// Previews that may wait for upload, so they never delay a sharp page for long.
const MAX_QUEUED_PREVIEWS: usize = 4;

/// MuPDF scale for the on-screen width, quantized upwards and capped by texture limits.
pub(crate) fn render_scale(
    (pw, ph): (f32, f32),
    display_width: f32,
    pixels_per_point: f32,
    presenting: bool,
) -> f32 {
    if pw <= 0.0 || ph <= 0.0 || display_width <= 0.0 {
        return 1.5;
    }
    let ideal = display_width * pixels_per_point / pw;
    let cap = (MAX_TEXTURE_SIDE / pw.max(ph)).min((MAX_PAGE_PIXELS / (pw * ph)).sqrt());
    let cap = if presenting {
        cap
    } else {
        cap.min(MAX_RENDER_SCALE)
    };
    let quantized = (ideal / SCALE_STEP).ceil() * SCALE_STEP;
    quantized.max(MIN_RENDER_SCALE).min(cap)
}

pub(super) fn scale_key(scale: f32) -> u32 {
    (scale * 100.0).round() as u32
}

/// Pages to render (0-based) in priority order. A newer request always REPLACES an older
/// one (latest-wins), so the UI just describes what it needs right now.
pub(super) struct RenderRequest {
    pub(super) scale: f32,
    pub(super) pages: Vec<i32>,
    pub(super) dark_mode: bool,
    /// Leading previews that do not wait for sharp pages (unused by the page worker).
    pub(super) urgent: usize,
    /// Thumbnails shown large: page indices and the long side in pixels to render them at.
    pub(super) large: Option<(std::ops::Range<i32>, u32)>,
}

/// Scheduling state shared by the two workers and the UI.
#[derive(Default)]
pub(super) struct Gate {
    /// The page worker is rendering sharp pages.
    busy: AtomicBool,
    queued: AtomicUsize,
}

impl Gate {
    pub(super) fn preview_received(&self) {
        // Only the UI thread subtracts, so the count cannot drop below zero in between.
        if self.queued.load(Ordering::Relaxed) > 0 {
            self.queued.fetch_sub(1, Ordering::Relaxed);
        }

    }
}

pub(super) struct RenderResult {
    pub(super) page_idx: i32,
    /// `scale * 100`, rounded: tells the UI at which resolution this texture was rendered.
    pub(super) scale_key: u32,
    /// Page size in PDF points (used to pick the render scale for the display size).
    pub(super) page_pt: (f32, f32),
    /// Already converted to Color32 on the worker thread.
    pub(super) image: egui::ColorImage,
    pub(super) is_thumb: bool,
    pub(super) dark_mode: bool,
    pub(super) links: Vec<PdfLinkZone>,
}

/// Messages from the workers to the UI.
pub(super) enum WorkerMsg {
    Page(RenderResult),
    /// Selectable text of a page. Sent once per page, right AFTER its first image, so
    /// text extraction never delays the first paint.
    Text {
        page_idx: i32,
        text: Arc<PageText>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct PdfLinkZone {
    /// Normalized bounding box `[x0, y0, x1, y1]` in `0.0..=1.0`
    pub(crate) rect: [f32; 4],
    /// Target 1-based page number if internal link, or external URL
    pub(crate) target_page: Option<u32>,
    pub(crate) external_uri: Option<String>,
}

fn extract_page_links(doc: &Document, page: &mupdf::Page, pw: f32, ph: f32) -> Vec<PdfLinkZone> {
    let mut out = Vec::new();
    if pw <= 0.0 || ph <= 0.0 {
        return out;
    }
    if let Ok(links) = page.links() {
        for link in links {
            let b = link.bounds;
            let rect = [
                (b.x0 / pw).clamp(0.0, 1.0),
                (b.y0 / ph).clamp(0.0, 1.0),
                (b.x1 / pw).clamp(0.0, 1.0),
                (b.y1 / ph).clamp(0.0, 1.0),
            ];
            let uri = link.uri.trim();
            if uri.starts_with("http://")
                || uri.starts_with("https://")
                || uri.starts_with("mailto:")
            {
                out.push(PdfLinkZone {
                    rect,
                    target_page: None,
                    external_uri: Some(uri.to_string()),
                });
            } else {
                let parsed_p = uri
                    .strip_prefix("#page=")
                    .or_else(|| uri.strip_prefix('#'))
                    .and_then(|s| s.split(&['&', ','][..]).next())
                    .and_then(|s| s.parse::<u32>().ok())
                    .or_else(|| {
                        doc.resolve_link(uri)
                            .ok()
                            .flatten()
                            .map(|dest| dest.loc.page_number + 1)
                    });

                if let Some(tp) = parsed_p {
                    out.push(PdfLinkZone {
                        rect,
                        target_page: Some(tp),
                        external_uri: None,
                    });
                }
            }
        }
    }
    out
}

pub(crate) fn render_to_image(
    doc: &Document,
    idx: i32,
    scale: f32,
    dark_mode: bool,
) -> Option<((f32, f32), egui::ColorImage, Vec<PdfLinkZone>)> {
    render_page(doc, idx, scale, dark_mode, false, None)
}

fn render_page(
    doc: &Document,
    idx: i32,
    scale: f32,
    dark_mode: bool,
    thumbnail: bool,
    large_side: Option<u32>,
) -> Option<((f32, f32), egui::ColorImage, Vec<PdfLinkZone>)> {
    let page = doc.load_page(idx).ok()?;
    let b = page.bounds().ok()?;
    let pw = b.x1 - b.x0;
    let ph = b.y1 - b.y0;
    let scale = if let Some(side) = large_side {
        side as f32 / pw.max(ph)
    } else if thumbnail {
        scale.min(MAX_THUMBNAIL_SIDE / pw.max(ph))
    } else {
        scale
    };

    let pix = page
        .to_pixmap(
            &Matrix::new_scale(scale, scale),
            &Colorspace::device_rgb(),
            false,
            false, // show_extras=false: do not paint PDF annotation appearances; Lapis draws its own layer.
        )
        .ok()?;
    let size = [pix.width() as usize, pix.height() as usize];
    let samples = pix.samples();
    let image = if dark_mode {
        let mut dark_rgb = Vec::with_capacity(samples.len());
        for chunk in samples.as_chunks::<3>().0 {
            let r = 22 + ((255 - chunk[0]) as u16 * 215 / 255) as u8;
            let g = 24 + ((255 - chunk[1]) as u16 * 215 / 255) as u8;
            let b_col = 31 + ((255 - chunk[2]) as u16 * 212 / 255) as u8;
            dark_rgb.extend_from_slice(&[r, g, b_col]);
        }
        egui::ColorImage::from_rgb(size, &dark_rgb)
    } else {
        egui::ColorImage::from_rgb(size, samples)
    };

    let links = extract_page_links(doc, &page, pw, ph);
    Some(((pw, ph), image, links))
}

/// One MuPDF worker with its own `Document`. Newer requests replace older ones; the check
/// happens between pages, so rapid scrolling never renders pages nobody looks at anymore.
fn spawn_worker(
    path: PathBuf,
    res_tx: Sender<WorkerMsg>,
    ctx: egui::Context,
    is_thumb: bool,
    gate: Arc<Gate>,
) -> (Sender<RenderRequest>, thread::JoinHandle<()>) {
    let (req_tx, req_rx) = channel::<RenderRequest>();

    let worker = thread::spawn(move || {
        let Some(path_str) = path.to_str() else {
            eprintln!("Non-UTF-8 PDF path: {:?}", path);
            return;
        };
        // Keep the disposable PDF out of the worker's open file handles.
        let opened = if crate::tutorial::session_dir_for(&path).is_some() {
            std::fs::read(&path)
                .map_err(mupdf::Error::from)
                .and_then(|bytes| Document::from_bytes(&bytes, "pdf"))
        } else {
            Document::open(path_str)
        };
        let doc = match opened {
            Ok(d) => d,
            Err(e) => {
                eprintln!("Error opening PDF in worker: {:?}", e);
                return;
            }
        };

        let mut pending: Option<RenderRequest> = None;
        let mut text_done: std::collections::HashSet<i32> = std::collections::HashSet::new();

        'outer: loop {
            let mut req = match pending.take() {
                Some(r) => r,
                None => match req_rx.recv() {
                    Ok(r) => r,
                    Err(_) => break,
                },
            };
            while let Ok(newer) = req_rx.try_recv() {
                req = newer;
            }
            let key = scale_key(req.scale);
            if !is_thumb {
                gate.busy.store(true, Ordering::Relaxed);
            }

            for (position, idx) in req.pages.iter().copied().enumerate() {
                // Previews give way: to a full upload queue, and for background pages also to
                // sharp rendering. A newer request or a closed document ends the wait.
                while is_thumb
                    && (gate.queued.load(Ordering::Relaxed) >= MAX_QUEUED_PREVIEWS
                        || (position >= req.urgent && gate.busy.load(Ordering::Relaxed)))
                {
                    match req_rx.try_recv() {
                        Ok(newer) => {
                            pending = Some(newer);
                            continue 'outer;
                        }
                        Err(TryRecvError::Disconnected) => break 'outer,
                        Err(TryRecvError::Empty) => {
                            thread::sleep(std::time::Duration::from_millis(5));
                        }
                    }
                }
                match req_rx.try_recv() {
                    Ok(newer) => {
                        pending = Some(newer);
                        continue 'outer;
                    }
                    Err(TryRecvError::Disconnected) => break 'outer,
                    Err(TryRecvError::Empty) => {}
                }
                let large_side = req
                    .large
                    .as_ref()
                    .filter(|(pages, _)| pages.contains(&idx))
                    .map(|(_, side)| *side);
                if let Some((page_pt, image, links)) =
                    render_page(&doc, idx, req.scale, req.dark_mode, is_thumb, large_side)
                {
                    let res = RenderResult {
                        page_idx: idx,
                        scale_key: if is_thumb { large_side.unwrap_or(0) } else { key },
                        page_pt,
                        image,
                        is_thumb,
                        dark_mode: req.dark_mode,
                        links,
                    };
                    if is_thumb {
                        gate.queued.fetch_add(1, Ordering::Relaxed);
                    }
                    if res_tx.send(WorkerMsg::Page(res)).is_err() {
                        break 'outer; // UI gone / document closed
                    }
                    ctx.request_repaint();
                }
                // Text comes after the image and only once per page.
                if !is_thumb
                    && text_done.insert(idx)
                    && let Some(text) = extract_text(&doc, idx)
                {
                    let msg = WorkerMsg::Text {
                        page_idx: idx,
                        text: Arc::new(text),
                    };
                    if res_tx.send(msg).is_err() {
                        break 'outer;
                    }
                    ctx.request_repaint();
                }
            }
            if !is_thumb {
                gate.busy.store(false, Ordering::Relaxed);
            }
        }
    });

    (req_tx, worker)
}

/// The request and result channels belong to one open PDF.
pub(super) struct RenderWorkers {
    pub(super) page_requests: Sender<RenderRequest>,
    pub(super) thumbnail_requests: Sender<RenderRequest>,
    pub(super) results: Receiver<WorkerMsg>,
    pub(super) gate: Arc<Gate>,
    pub(super) threads: Vec<thread::JoinHandle<()>>,
}

impl RenderWorkers {
    pub(super) fn start(path: PathBuf, ctx: egui::Context) -> Self {
        let (results_tx, results) = channel();
        let gate = Arc::new(Gate::default());
        let (page_requests, page_thread) = spawn_worker(
            path.clone(),
            results_tx.clone(),
            ctx.clone(),
            false,
            gate.clone(),
        );
        let (thumbnail_requests, thumbnail_thread) =
            spawn_worker(path, results_tx, ctx, true, gate.clone());
        Self {
            page_requests,
            thumbnail_requests,
            results,
            gate,
            threads: vec![page_thread, thumbnail_thread],
        }
    }

    pub(super) fn try_result(&self) -> Option<WorkerMsg> {
        self.results.try_recv().ok()
    }
}
