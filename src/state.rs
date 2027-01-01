use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use crate::annotations::ShapeKind;
use crate::shortcuts::ShortcutsConfig;
use crate::workspace::{ViewMode, ZoomMode};

const MAX_RECENT_FILES: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SlideshowEmptyMode {
    /// 1. Keeps the previous annotated page's note visible (zero layout shifts)
    AutoHold,
    /// 2. Shows Whisper audio transcript & preview of the next upcoming note (zero layout shifts)
    ContextDashboard,
    /// 3. Automatically skips unannotated pages when navigating with arrows in Slideshow
    SkipEmpty,
    /// 4. Hides the right panel on empty pages so the page expands to 100% fullscreen
    ExpandFull,
    /// 5. Keeps the right panel fixed and displays "No notes for this page."
    #[default]
    StaticEmpty,
}

/// What the exported PDF contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExportContent {
    /// The original pages with the drawn annotations on top (no notes).
    Annotations,
    /// Pages with notes get the "page | notes" layout; no annotations are drawn.
    Notes,
    /// Annotations and notes.
    #[default]
    AnnotationsAndNotes,
}

impl ExportContent {
    pub const ALL: [ExportContent; 3] = [
        ExportContent::AnnotationsAndNotes,
        ExportContent::Annotations,
        ExportContent::Notes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExportContent::Annotations => "Annotations only",
            ExportContent::Notes => "Notes only",
            ExportContent::AnnotationsAndNotes => "Annotations + notes",
        }
    }

    /// Short text for the FILE menu button.
    pub fn short_label(self) -> &'static str {
        match self {
            ExportContent::Annotations => "annot.",
            ExportContent::Notes => "notes",
            ExportContent::AnnotationsAndNotes => "annot. + notes",
        }
    }

    pub fn file_suffix(self) -> &'static str {
        match self {
            ExportContent::Annotations => "_annotated",
            ExportContent::Notes => "_notes",
            ExportContent::AnnotationsAndNotes => "_annotated_notes",
        }
    }

    pub fn includes_annotations(self) -> bool {
        matches!(
            self,
            ExportContent::Annotations | ExportContent::AnnotationsAndNotes
        )
    }

    pub fn includes_notes(self) -> bool {
        matches!(
            self,
            ExportContent::Notes | ExportContent::AnnotationsAndNotes
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportNotesLayout {
    #[default]
    SideBySide,
    SideBySideNotesOnlyOverflow,
    FollowingPage,
    BelowSlide,
    PdfComments,
}

impl ExportNotesLayout {
    pub const ALL: [Self; 5] = [
        Self::SideBySide,
        Self::SideBySideNotesOnlyOverflow,
        Self::FollowingPage,
        Self::BelowSlide,
        Self::PdfComments,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SideBySide => "Side by side",
            Self::SideBySideNotesOnlyOverflow => "Side by side, then notes only",
            Self::FollowingPage => "Following page",
            Self::BelowSlide => "Below original page",
            Self::PdfComments => "PDF comments",
        }
    }

    pub fn is_side_by_side(self) -> bool {
        matches!(self, Self::SideBySide | Self::SideBySideNotesOnlyOverflow)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    /// Base font size in points for exported notes (valid range: 12.0..=32.0)
    pub base_font_size: f32,
    /// Percentage of the page width occupied by the page when notes are present (valid range: 40.0..=80.0)
    pub slide_width_pct: f32,
    /// What to export: annotations, notes or both.
    pub content: ExportContent,
    pub notes_layout: ExportNotesLayout,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            base_font_size: 20.0,
            slide_width_pct: 75.0,
            content: ExportContent::AnnotationsAndNotes,
            notes_layout: ExportNotesLayout::SideBySide,
        }
    }
}

impl ExportSettings {
    pub fn clamp_valid(&mut self) {
        self.base_font_size = self.base_font_size.clamp(12.0, 32.0);
        self.slide_width_pct = self.slide_width_pct.clamp(40.0, 80.0);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookmarkItem {
    pub title: String,
    pub page: u32,
}

/// Notes panels whose size is remembered per document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelSlot {
    Right,
    Bottom,
    Slideshow,
}

/// Saved panel sizes in points. `None` keeps the default size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelSizes {
    pub right: Option<f32>,
    pub bottom: Option<f32>,
    pub slideshow: Option<f32>,
}

impl PanelSizes {
    pub fn get(&self, slot: PanelSlot) -> Option<f32> {
        match slot {
            PanelSlot::Right => self.right,
            PanelSlot::Bottom => self.bottom,
            PanelSlot::Slideshow => self.slideshow,
        }
    }

    pub fn set(&mut self, slot: PanelSlot, size: f32) {
        match slot {
            PanelSlot::Right => self.right = Some(size),
            PanelSlot::Bottom => self.bottom = Some(size),
            PanelSlot::Slideshow => self.slideshow = Some(size),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentFileEntry {
    pub path: PathBuf,
    pub name: String,
    pub last_page: u32,
    pub total_pages: u32,
    pub zoom_mode: ZoomMode,
    pub zoom_scale: f32,
    pub view_mode: ViewMode,
    pub show_notes: bool,
    pub show_toc: bool,
    #[serde(default)]
    pub bookmarks: Vec<BookmarkItem>,
    pub hidden_pages: HashSet<u32>,
    #[serde(default)]
    pub pdf_dark_mode: bool,
    #[serde(default)]
    pub panel_sizes: PanelSizes,
    /// Whether the split-view pane was open.
    #[serde(default)]
    pub split_view: bool,
    /// The page shown in the split-view pane; 0 when the pane was never used on this document.
    #[serde(default)]
    pub split_page: u32,
    /// The zoom of the split-view pane, relative to fitting the page in it.
    #[serde(default = "default_split_zoom")]
    pub split_zoom: f32,
}

fn default_split_zoom() -> f32 {
    1.0
}

/// How tightly the whole interface is packed: bars, panels, spacing and text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum UiDensity {
    /// Larger than Standard.
    Enlarged,
    #[default]
    Standard,
    Compact,
    Ultra,
}

impl<'de> Deserialize<'de> for UiDensity {
    /// Also reads the former `compact_topbar` boolean (`true` meant Compact).
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Flag(bool),
            Name(String),
        }
        Ok(match Repr::deserialize(deserializer)? {
            Repr::Flag(true) => Self::Compact,
            Repr::Flag(false) => Self::Standard,
            Repr::Name(name) => match name.as_str() {
                "Enlarged" => Self::Enlarged,
                "Compact" => Self::Compact,
                "Ultra" => Self::Ultra,
                _ => Self::Standard,
            },
        })
    }
}

/// Where the topbar is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TopbarPosition {
    #[default]
    Top,
    Bottom,
}

/// Main topbar sizes.
pub struct BarMetrics {
    pub row_h: f32,
    pub margin_y: i8,
    pub pad_y: f32,
    pub dot_radius: f32,
    pub dot_inset: f32,
}

/// Annotation sub-topbar sizes.
pub struct SubBarMetrics {
    pub height: f32,
    pub margin_y: i8,
    pub spacing: f32,
    pub pad_y: f32,
    pub btn: [f32; 2],
    pub icon: f32,
    pub swatch_box: f32,
    pub swatch_fill: f32,
    pub swatch_ring: f32,
    pub shape_btn_h: f32,
}

/// Annotation vertical rail sizes.
pub struct RailMetrics {
    pub width: f32,
    pub margin: [i8; 2],
    pub spacing: f32,
    pub pad_y: f32,
    pub btn: [f32; 2],
    pub icon: f32,
}

/// egui-wide spacing and text sizes. Standard matches egui's own defaults.
pub struct GlobalMetrics {
    pub item_spacing: [f32; 2],
    /// Upper bounds for the theme's button padding.
    pub pad: [f32; 2],
    pub interact_y: f32,
    pub window_margin: i8,
    pub menu_margin: i8,
    pub indent: f32,
    pub icon_width: f32,
    pub icon_inner: f32,
    pub font_scale: f32,
}

/// How much larger than Standard the Enlarged interface is.
const ENLARGED: f32 = 1.18;

impl UiDensity {
    /// Factor for fixed sizes in panels (button heights, margins).
    pub fn scale(self) -> f32 {
        match self {
            Self::Enlarged => ENLARGED,
            Self::Standard => 1.0,
            Self::Compact => 0.88,
            Self::Ultra => 0.78,
        }
    }

    /// Extra size of every interface glyph. The other tiers shrink egui's text styles; this one
    /// scales the fonts, so that text and icons with fixed sizes grow too.
    pub fn glyph_scale(self) -> f32 {
        if self == Self::Enlarged { ENLARGED } else { 1.0 }
    }

    pub fn global(self) -> GlobalMetrics {
        let (item_spacing, pad, interact_y, window_margin, menu_margin) = match self {
            Self::Enlarged => ([6.0, 5.0], [8.0, 4.0], 22.0, 8, 8),
            Self::Standard => ([5.0, 4.0], [6.0, 3.0], 18.0, 6, 6),
            Self::Compact => ([4.0, 3.0], [5.0, 2.0], 17.0, 5, 4),
            Self::Ultra => ([3.0, 2.0], [4.0, 1.0], 15.0, 4, 3),
        };
        let (indent, icon_width, icon_inner, font_scale) = match self {
            // Text grows through `glyph_scale` instead.
            Self::Enlarged => (21.0, 17.0, 9.5, 1.0),
            Self::Standard => (18.0, 14.0, 8.0, 1.0),
            Self::Compact => (15.0, 13.0, 7.0, 0.93),
            Self::Ultra => (12.0, 12.0, 6.5, 0.86),
        };
        GlobalMetrics {
            item_spacing,
            pad,
            interact_y,
            window_margin,
            menu_margin,
            indent,
            icon_width,
            icon_inner,
            font_scale,
        }
    }

    pub fn bar(self) -> BarMetrics {
        let (row_h, margin_y, pad_y, dot_radius, dot_inset) = match self {
            Self::Enlarged => (32.0, 4, 4.0, 4.0, 2.0),
            Self::Standard => (27.0, 3, 3.0, 3.5, 2.0),
            Self::Compact => (22.0, 2, 1.0, 3.0, 2.5),
            Self::Ultra => (20.0, 1, 0.0, 2.5, 2.5),
        };
        BarMetrics { row_h, margin_y, pad_y, dot_radius, dot_inset }
    }

    pub fn sub_bar(self) -> SubBarMetrics {
        match self {
            Self::Enlarged => SubBarMetrics {
                height: 44.0, margin_y: 5, spacing: 5.0, pad_y: 4.0, btn: [34.0, 32.0], icon: 14.5,
                swatch_box: 24.0, swatch_fill: 9.0, swatch_ring: 11.0, shape_btn_h: 28.0,
            },
            Self::Standard => SubBarMetrics {
                height: 36.0, margin_y: 4, spacing: 4.0, pad_y: 3.0, btn: [28.0, 26.0], icon: 14.5,
                swatch_box: 20.0, swatch_fill: 7.5, swatch_ring: 9.0, shape_btn_h: 24.0,
            },
            Self::Compact => SubBarMetrics {
                height: 28.0, margin_y: 2, spacing: 3.0, pad_y: 1.0, btn: [26.0, 22.0], icon: 13.5,
                swatch_box: 18.0, swatch_fill: 6.5, swatch_ring: 8.0, shape_btn_h: 20.0,
            },
            Self::Ultra => SubBarMetrics {
                height: 24.0, margin_y: 1, spacing: 2.0, pad_y: 0.0, btn: [24.0, 20.0], icon: 12.5,
                swatch_box: 16.0, swatch_fill: 5.5, swatch_ring: 7.0, shape_btn_h: 18.0,
            },
        }
    }

    pub fn rail(self) -> RailMetrics {
        match self {
            Self::Enlarged => RailMetrics {
                width: 52.0, margin: [6, 9], spacing: 6.0, pad_y: 4.0, btn: [38.0, 36.0], icon: 15.5,
            },
            Self::Standard => RailMetrics {
                width: 44.0, margin: [5, 8], spacing: 5.0, pad_y: 3.0, btn: [32.0, 30.0], icon: 15.5,
            },
            Self::Compact => RailMetrics {
                width: 40.0, margin: [4, 5], spacing: 3.0, pad_y: 1.0, btn: [30.0, 25.0], icon: 14.5,
            },
            Self::Ultra => RailMetrics {
                width: 36.0, margin: [3, 4], spacing: 2.0, pad_y: 0.0, btn: [28.0, 22.0], icon: 13.5,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ToolsLayoutMode {
    VerticalRail, // Floating vertical pill on the right edge
    SubTopbar,    // Horizontal annotation toolbar
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Font size in the Notes Editor & Preview (default: 14.0 pt)
    pub note_font_size: f32,
    /// Extra space between the letters of the notes, in points.
    pub notes_letter_spacing: f32,
    /// The user's interface font (.ttf / .otf). The name predates the separate notes font.
    pub custom_font_path: Option<PathBuf>,
    /// The user's font for the notes editor and preview.
    pub notes_font_path: Option<PathBuf>,
    /// Size of the interface text; 1.0 is egui's own size.
    pub ui_font_scale: f32,
    /// Installed Hunspell dictionary pairs (stored by .aff path), or legacy .txt lists
    pub extra_dictionaries: Vec<PathBuf>,
    pub spellcheck_enabled: bool,
    /// The bundled dictionary can be disabled without uninstalling it.
    pub english_dictionary_enabled: bool,
    /// Installed dictionaries omitted from spellchecking; files are retained.
    pub disabled_dictionaries: Vec<PathBuf>,
    pub slideshow_empty_mode: SlideshowEmptyMode,
    pub tools_layout: ToolsLayoutMode,
    /// None keeps the horizontal toolbar on the topbar edge.
    pub annotation_bar_position: Option<TopbarPosition>,
    pub tools_button: bool,
    /// Return to Cursor / Select when the annotation bar is closed.
    pub reset_tool_on_bar_close: bool,
    pub radial_menu_enabled: bool,
    /// Entries left out of the radial menu (tool names, or "Paste").
    pub radial_hidden: std::collections::BTreeSet<String>,
    pub flash_button: bool,
    /// Show the document-wide flashcard indicator dot on the toolbar.
    pub flash_notification_dot: bool,
    pub restore_show_notes: bool,
    pub restore_show_toc: bool,
    pub audio_dock: bool,
    pub audio_notes: bool,
    pub bottom_notes: bool,
    /// Notes / Sketch panel on the left, thumbnails / outline on the right.
    pub swap_side_panels: bool,
    pub default_page_style: crate::notes::BlankPageStyle,
    /// Show the per-page Sketch tab in the notes panel (and include sketches in exports).
    pub sketch_enabled: bool,
    /// Move the sketch canvas after a stroke ends near its right or bottom edge.
    pub sketch_auto_pan: bool,
    /// The highlighter follows the page's text where there is some; off, it draws a box.
    pub highlight_snaps_to_text: bool,
    /// The same for underlines; off, they are drawn by hand.
    pub underline_snaps_to_text: bool,
    /// Density of the whole interface (`compact_topbar` was the former boolean key).
    #[serde(alias = "compact_topbar", alias = "topbar_density")]
    pub ui_density: UiDensity,
    /// Hide the topbar; reveal it by hovering the top edge or with the shortcut.
    pub topbar_auto_hide: bool,
    /// Top or bottom edge of the window.
    pub topbar_position: TopbarPosition,
    /// Multiplier for mouse-wheel and trackpad scrolling, the same in every page view.
    pub wheel_scroll_speed: f32,
    /// Page movement per pixel of middle-button dragging, the same in every page view.
    pub pan_scroll_speed: f32,
    /// Eraser size and stroke smoothing, the same on the PDF pages and in the sketch.
    pub ink: crate::annotations::ink::InkPrefs,
    /// With the Cursor tool, a pen or a finger drags the page (and turns it at its edges) instead
    /// of selecting text. A mouse is not affected.
    pub touch_pans_page: bool,
    /// A finger drag moves the view like a touchpad scroll instead of carrying the page along.
    /// For the touch pad of a drawing tablet; the pen is not affected.
    pub reverse_finger_scroll: bool,
}

/// Default mouse-wheel scroll multiplier (the former Continuous Scroll value).
pub const DEFAULT_WHEEL_SCROLL_SPEED: f32 = 2.2;
/// Default middle-button drag multiplier (between the former 3.5 and 4.8).
pub const DEFAULT_PAN_SCROLL_SPEED: f32 = 4.0;

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            note_font_size: 14.0,
            notes_letter_spacing: 0.0,
            custom_font_path: None,
            notes_font_path: None,
            ui_font_scale: crate::fonts::DEFAULT_UI_SCALE,
            extra_dictionaries: Vec::new(),
            spellcheck_enabled: true,
            english_dictionary_enabled: true,
            disabled_dictionaries: Vec::new(),
            slideshow_empty_mode: SlideshowEmptyMode::StaticEmpty,
            tools_layout: ToolsLayoutMode::SubTopbar,
            annotation_bar_position: None,
            tools_button: true,
            reset_tool_on_bar_close: true,
            radial_menu_enabled: true,
            radial_hidden: ["Tape", "Snip", "Laser"].map(String::from).into(),
            flash_button: true,
            flash_notification_dot: true,
            restore_show_notes: true,
            restore_show_toc: true,
            audio_dock: true,
            audio_notes: true,
            bottom_notes: true,
            swap_side_panels: false,
            default_page_style: crate::notes::BlankPageStyle::Ruled,
            sketch_enabled: true,
            sketch_auto_pan: true,
            highlight_snaps_to_text: true,
            underline_snaps_to_text: true,
            ui_density: UiDensity::Standard,
            topbar_auto_hide: false,
            topbar_position: TopbarPosition::Top,
            wheel_scroll_speed: DEFAULT_WHEEL_SCROLL_SPEED,
            pan_scroll_speed: DEFAULT_PAN_SCROLL_SPEED,
            ink: Default::default(),
            touch_pans_page: true,
            reverse_finger_scroll: false,
        }
    }
}

impl AppSettings {
    pub fn annotation_bar_edge(&self) -> TopbarPosition {
        self.annotation_bar_position.unwrap_or(self.topbar_position)
    }
}

/// One custom font used to serve the interface and the notes: a file saved then keeps it in both.
fn split_fonts(saved: &[u8], settings: &mut AppSettings) {
    let has_notes_font = serde_json::from_slice::<Value>(saved)
        .is_ok_and(|v| v["settings"].get("notes_font_path").is_some());
    if !has_notes_font {
        settings.notes_font_path = settings.custom_font_path.clone();
    }
}

/// Global defaults of the tools, changed only in Settings; documents override them. The view
/// switches at the end are remembered as they are used.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolPrefs {
    /// Default pen width; a document can override it.
    pub pen_width: f32,
    pub shape_kind: ShapeKind,
    pub textbox_font_size: f32,
    pub textbox_bold: bool,
    pub textbox_italic: bool,
    /// Sketch colour, thickness step (0 to 3) and paper of files that have none of their own.
    pub sketch_color: [u8; 3],
    pub sketch_size: u8,
    pub sketch_paper: crate::notes::BlankPageStyle,
    pub book_cover_mode: bool,
    pub flashcard_sync_slide: bool,
    /// The sidebar shows the outline rather than the thumbnails.
    pub sidebar_outline: bool,
}

impl Default for ToolPrefs {
    fn default() -> Self {
        Self {
            pen_width: crate::annotations::DEFAULT_ANNOTATION_STROKE_WIDTH,
            shape_kind: ShapeKind::default(),
            textbox_font_size: 12.0,
            textbox_bold: false,
            textbox_italic: false,
            sketch_color: crate::sketch::PALETTE[0],
            sketch_size: 1,
            sketch_paper: crate::notes::BlankPageStyle::Blank,
            book_cover_mode: true,
            flashcard_sync_slide: false,
            sidebar_outline: false,
        }
    }
}

/// Three-way merge of saved state: a value this window changed since `base` wins, any other value
/// comes from `disk`, where another window may have written it.
fn merge_state(base: &Value, ours: &Value, disk: &Value) -> Value {
    if ours == base {
        return disk.clone();
    }
    match (base, ours, disk) {
        (Value::Object(base), Value::Object(ours), Value::Object(disk)) => Value::Object(
            ours.iter()
                .map(|(key, value)| {
                    let merged = match (base.get(key), disk.get(key)) {
                        (Some(b), Some(d)) if key == "recent_files" => merge_recent(b, value, d),
                        (Some(b), Some(d)) => merge_state(b, value, d),
                        _ => value.clone(),
                    };
                    (key.clone(), merged)
                })
                .collect(),
        ),
        _ => ours.clone(),
    }
}

/// Keeps our list and appends the files another window added since `base`.
fn merge_recent(base: &Value, ours: &Value, disk: &Value) -> Value {
    if ours == base {
        return disk.clone();
    }
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let has = |items: &[Value], entry: &Value| items.iter().any(|e| e["path"] == entry["path"]);
    let (base, mut merged) = (list(base), list(ours));
    for entry in list(disk) {
        if !has(&base, &entry) && !has(&merged, &entry) {
            merged.push(entry);
        }
    }
    merged.truncate(MAX_RECENT_FILES);
    Value::Array(merged)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub recent_files: VecDeque<RecentFileEntry>,
    // Older state files represent installations that already used Lapis.
    #[serde(default = "existing_tutorial_offer")]
    pub tutorial_offer_seen: bool,
    #[serde(default = "default_home_grid_view")]
    pub home_grid_view: bool,
    pub export_settings: ExportSettings,
    pub shortcuts: ShortcutsConfig,
    pub settings: AppSettings,
    pub tools: ToolPrefs,
    /// The state as this window last read or wrote it, to merge with other windows.
    #[serde(skip)]
    synced: Option<Value>,
    #[serde(default = "default_annotation_colors")]
    pub annotation_colors: [[u8; 3]; 6],
}

fn default_annotation_colors() -> [[u8; 3]; 6] {
    [
        [37, 99, 235], // Pen
        [250, 204, 21], // Highlighter
        [17, 24, 39], // Textbox
        [17, 24, 39], // Underline
        [17, 24, 39], // Shapes
        [17, 24, 39], // Tape
    ]
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            recent_files: VecDeque::new(),
            tutorial_offer_seen: false,
            home_grid_view: false,
            export_settings: ExportSettings::default(),
            shortcuts: ShortcutsConfig::default(),
            settings: AppSettings::default(),
            tools: ToolPrefs::default(),
            synced: None,
            annotation_colors: default_annotation_colors(),
        }
    }
}

fn default_home_grid_view() -> bool {
    true
}

fn existing_tutorial_offer() -> bool {
    true
}

impl AppState {
    pub fn config_path() -> PathBuf {
        crate::paths::config_dir().join("state.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let tutorial_offer_seen = match fs::read_to_string(&path) {
            Ok(content) => {
                match serde_json::from_str::<Self>(&content) {
                    Ok(mut state) => {
                        state.shortcuts.migrate_layout();
                        state.shortcuts.yield_new_bindings();
                        split_fonts(content.as_bytes(), &mut state.settings);
                        state.synced = serde_json::to_value(&state).ok();
                        state.recent_files.retain(|entry| {
                            entry.path.exists() && !crate::tutorial::is_practice_copy(&entry.path)
                        });
                        return state;
                    }
                    Err(_) => {
                        // Keep the unreadable file before any later save.
                        crate::paths::quarantine_corrupt(&path);
                    }
                }
                true
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                crate::paths::has_document_history()
            }
            Err(_) => true,
        };
        let mut state = Self {
            home_grid_view: true,
            tutorial_offer_seen,
            ..Self::default()
        };
        state.synced = serde_json::to_value(&state).ok();
        state
    }

    pub fn save(&mut self) {
        let _ = self.try_save();
    }

    pub(crate) fn try_save(&mut self) -> std::io::Result<()> {
        let path = Self::config_path();
        let ours = serde_json::to_value(&*self)?;
        // Read through the struct, so that both sides of the comparison have the same form.
        let disk = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .and_then(|state| serde_json::to_value(state).ok());
        let merged = match (&self.synced, disk) {
            (Some(base), Some(disk)) => merge_state(base, &ours, &disk),
            _ => ours.clone(),
        };
        // Serialize through the struct to keep the field order of the file.
        let json = serde_json::to_vec_pretty(&serde_json::from_value::<Self>(merged)?)?;
        crate::paths::write_atomic(&path, &json)?;
        self.synced = Some(ours);
        Ok(())
    }

    pub fn find_entry(&self, pdf_path: &Path) -> Option<&RecentFileEntry> {
        let canonical = dunce::canonicalize(pdf_path).unwrap_or_else(|_| pdf_path.to_path_buf());
        self.recent_files
            .iter()
            .find(|e| e.path == canonical || e.path == pdf_path)
    }

    pub fn upsert_recent(&mut self, mut entry: RecentFileEntry) -> bool {
        if entry.path.as_os_str().is_empty() {
            return false;
        }
        if let Ok(canon) = dunce::canonicalize(&entry.path) {
            entry.path = canon;
        }
        if crate::tutorial::is_practice_copy(&entry.path) {
            return false;
        }
        if self.recent_files.front() == Some(&entry) {
            return false;
        }
        self.recent_files.retain(|e| e.path != entry.path);
        self.recent_files.push_front(entry);
        self.recent_files.truncate(MAX_RECENT_FILES);
        true
    }

    pub fn remove_recent(&mut self, path: &Path) {
        self.recent_files.retain(|e| e.path != path);
        self.save();
    }
}

#[cfg(test)]
mod ui_density_tests {
    use super::*;

    #[test]
    fn reads_the_former_keys_and_new_names() {
        let read = |json: &str| serde_json::from_str::<AppSettings>(json).unwrap().ui_density;
        assert_eq!(read(r#"{"compact_topbar": true}"#), UiDensity::Compact);
        assert_eq!(read(r#"{"compact_topbar": false}"#), UiDensity::Standard);
        assert_eq!(read(r#"{"topbar_density": "Ultra"}"#), UiDensity::Ultra);
        assert_eq!(read(r#"{"ui_density": "Compact"}"#), UiDensity::Compact);
        assert_eq!(read("{}"), UiDensity::Standard);
    }

    #[test]
    fn density_round_trips() {
        let settings = AppSettings {
            ui_density: UiDensity::Ultra,
            ..AppSettings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let back: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.ui_density, UiDensity::Ultra);
    }

    #[test]
    fn denser_levels_are_strictly_smaller() {
        use UiDensity::*;
        assert!(Enlarged.bar().row_h > Standard.bar().row_h);
        assert!(Enlarged.sub_bar().height > Standard.sub_bar().height);
        assert!(Enlarged.rail().btn[1] > Standard.rail().btn[1]);
        assert!(Enlarged.scale() > Standard.scale());
        assert!(Enlarged.glyph_scale() > Standard.glyph_scale());
        let saved = serde_json::to_string(&Enlarged).unwrap();
        assert_eq!(serde_json::from_str::<UiDensity>(&saved).unwrap(), Enlarged);
        assert!(Standard.bar().row_h > Compact.bar().row_h);
        assert!(Compact.bar().row_h > Ultra.bar().row_h);
        assert!(Standard.sub_bar().height > Compact.sub_bar().height);
        assert!(Compact.sub_bar().height > Ultra.sub_bar().height);
        assert!(Standard.rail().btn[1] > Compact.rail().btn[1]);
        assert!(Compact.rail().btn[1] > Ultra.rail().btn[1]);
        assert!(Standard.scale() > Compact.scale() && Compact.scale() > Ultra.scale());
        assert!(Standard.global().item_spacing[1] > Compact.global().item_spacing[1]);
        assert!(Compact.global().item_spacing[1] > Ultra.global().item_spacing[1]);
        assert!(Standard.global().font_scale > Compact.global().font_scale);
        assert!(Compact.global().font_scale > Ultra.global().font_scale);
        // Each button fits inside its bar after the margins.
        for d in [Enlarged, Standard, Compact, Ultra] {
            let s = d.sub_bar();
            assert!(s.btn[1] + 2.0 * f32::from(s.margin_y) <= s.height);
        }
    }
}

#[cfg(test)]
mod scroll_speed_tests {
    use super::*;

    #[test]
    fn older_settings_get_the_default_speeds() {
        let settings: AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.wheel_scroll_speed, DEFAULT_WHEEL_SCROLL_SPEED);
        assert_eq!(settings.pan_scroll_speed, DEFAULT_PAN_SCROLL_SPEED);
    }

    #[test]
    fn saved_speeds_round_trip() {
        let settings = AppSettings {
            wheel_scroll_speed: 3.5,
            pan_scroll_speed: 1.0,
            ..AppSettings::default()
        };
        let back: AppSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!((back.wheel_scroll_speed, back.pan_scroll_speed), (3.5, 1.0));
    }
}

#[cfg(test)]
mod topbar_position_tests {
    use super::*;

    #[test]
    fn annotation_bar_position_is_independent_and_saved() {
        let mut settings: AppSettings = serde_json::from_str(r#"{"topbar_position":"Bottom"}"#).unwrap();
        assert_eq!(settings.annotation_bar_edge(), TopbarPosition::Bottom);
        settings.annotation_bar_position = Some(TopbarPosition::Top);
        let mut back: AppSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(back.annotation_bar_edge(), TopbarPosition::Top);
        back.topbar_position = TopbarPosition::Top;
        back.annotation_bar_position = Some(TopbarPosition::Bottom);
        assert_eq!(back.annotation_bar_edge(), TopbarPosition::Bottom);
    }

    #[test]
    fn the_topbar_defaults_to_the_top_and_the_choice_is_saved() {
        let settings: AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.topbar_position, TopbarPosition::Top);
        let moved = AppSettings {
            topbar_position: TopbarPosition::Bottom,
            ..AppSettings::default()
        };
        let back: AppSettings = serde_json::from_str(&serde_json::to_string(&moved).unwrap()).unwrap();
        assert_eq!(back.topbar_position, TopbarPosition::Bottom);
    }
}

#[cfg(test)]
mod ink_settings_tests {
    use super::*;
    use crate::annotations::ink::{DEFAULT_ERASER_PX, DEFAULT_SMOOTHING, InkPrefs};

    #[test]
    fn settings_saved_before_the_ink_options_get_the_defaults() {
        let settings: AppSettings = serde_json::from_str(r#"{"note_font_size": 16.0}"#).unwrap();
        assert_eq!(settings.ink, InkPrefs::default());
        assert_eq!(settings.ink.eraser_px, DEFAULT_ERASER_PX);
        assert_eq!(settings.ink.smoothing, DEFAULT_SMOOTHING);
        // A partial entry keeps the other value at its default.
        let settings: AppSettings =
            serde_json::from_str(r#"{"ink": {"eraser_px": 12.0}}"#).unwrap();
        assert_eq!(settings.ink.eraser_px, 12.0);
        assert_eq!(settings.ink.smoothing, DEFAULT_SMOOTHING);
    }

    #[test]
    fn saved_documents_without_split_view_info_load_with_the_pane_closed() {
        let entry = RecentFileEntry {
            path: "doc.pdf".into(),
            name: "doc".into(),
            last_page: 3,
            total_pages: 9,
            zoom_mode: ZoomMode::FitWidth,
            zoom_scale: 1.0,
            view_mode: ViewMode::SinglePage,
            show_notes: false,
            show_toc: false,
            bookmarks: Vec::new(),
            hidden_pages: HashSet::new(),
            pdf_dark_mode: false,
            panel_sizes: PanelSizes::default(),
            split_view: true,
            split_page: 4,
            split_zoom: 1.5,
        };
        let json = serde_json::to_value(&entry).unwrap();
        assert_eq!(json["split_page"], 4);
        // An entry saved before the pane was remembered has no such fields.
        let mut old = json.clone();
        for key in ["split_view", "split_page", "split_zoom"] {
            old.as_object_mut().unwrap().remove(key);
        }
        let loaded: RecentFileEntry = serde_json::from_value(old).unwrap();
        assert!(!loaded.split_view);
        assert_eq!(loaded.split_page, 0, "never used");
        assert_eq!(loaded.split_zoom, 1.0);
        let back: RecentFileEntry = serde_json::from_value(json).unwrap();
        assert_eq!(back, entry);
    }

    #[test]
    fn dragging_the_page_with_a_pen_is_on_unless_switched_off() {
        let settings: AppSettings = serde_json::from_str(r#"{"note_font_size": 16.0}"#).unwrap();
        assert!(settings.touch_pans_page);
        let off: AppSettings = serde_json::from_str(r#"{"touch_pans_page": false}"#).unwrap();
        assert!(!off.touch_pans_page);
    }

    #[test]
    fn the_radial_menu_choice_defaults_and_persists() {
        // Settings saved by an earlier version get the defaults.
        let old: AppSettings = serde_json::from_str("{}").unwrap();
        let hidden: Vec<_> = old.radial_hidden.iter().map(String::as_str).collect();
        assert_eq!(hidden, ["Laser", "Snip", "Tape"]);
        // Every name hidden by default belongs to a real entry.
        for name in &hidden {
            assert!(
                crate::annotations::RADIAL_TOOLS
                    .iter()
                    .any(|(tool, ..)| format!("{tool:?}") == *name)
            );
        }
        let mut chosen = old;
        chosen.radial_hidden.clear();
        let saved = serde_json::to_string(&chosen).unwrap();
        let back: AppSettings = serde_json::from_str(&saved).unwrap();
        assert!(back.radial_hidden.is_empty(), "showing everything is remembered");
    }

    #[test]
    fn a_single_custom_font_from_before_is_kept_for_both() {
        let mut settings = AppSettings {
            custom_font_path: Some("mine.ttf".into()),
            ..AppSettings::default()
        };
        split_fonts(br#"{"settings":{"custom_font_path":"mine.ttf"}}"#, &mut settings);
        assert_eq!(settings.notes_font_path, Some("mine.ttf".into()));
        // Once chosen separately, "use the built-in font" stays.
        settings.notes_font_path = None;
        split_fonts(br#"{"settings":{"notes_font_path":null}}"#, &mut settings);
        assert_eq!(settings.notes_font_path, None);
    }

    #[test]
    fn the_ink_options_are_saved() {
        let settings = AppSettings {
            ink: InkPrefs {
                eraser_px: 15.0,
                smoothing: 0.0,
                pressure: false,
                pressure_sensitivity: 0.4,
                ..InkPrefs::default()
            },
            ..AppSettings::default()
        };
        let back: AppSettings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(back.ink, settings.ink);
    }
}
