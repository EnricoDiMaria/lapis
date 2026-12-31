//! Global defaults, per-document overrides and their persistence.
use super::*;
use crate::annotations::ink::InkPrefs;
use crate::annotations::{MAX_STROKE_WIDTH, MIN_STROKE_WIDTH};

impl Lapis {
    /// Ink settings in effect: the global ones, with this document's eraser size if it has one.
    pub(super) fn ink(&self) -> InkPrefs {
        let mut ink = self.app_state.settings.ink;
        if let Some(px) = self.doc_overrides.eraser_px {
            ink.eraser_px = px;
        }
        ink
    }

    /// Stores an edit made next to the page (annotation bar, sketch). Only the eraser size can
    /// be changed there, and it belongs to the open document.
    pub(super) fn apply_ink_edit(&mut self, edited: InkPrefs) {
        if self.has_pdf() && edited.eraser_px != self.ink().eraser_px {
            self.doc_overrides.eraser_px = Some(edited.eraser_px);
        }
    }

    /// Applies "global default unless this document overrides it" to the live values.
    pub(super) fn apply_effective_prefs(&mut self) {
        let width = self
            .doc_overrides
            .pen_width
            .unwrap_or(self.app_state.tools.pen_width);
        self.stroke_width = if width.is_finite() {
            width.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH)
        } else {
            crate::annotations::DEFAULT_ANNOTATION_STROKE_WIDTH
        };
        self.spellchecker.enabled =
            self.app_state.settings.spellcheck_enabled && !self.doc_overrides.spellcheck_off;
        let (tools, own) = (self.app_state.tools, self.doc_overrides);
        self.shape_kind = own.shape_kind.unwrap_or(tools.shape_kind);
        self.textbox_font_size = own.text_size.unwrap_or(tools.textbox_font_size);
        self.textbox_bold = own.text_bold.unwrap_or(tools.textbox_bold);
        self.textbox_italic = own.text_italic.unwrap_or(tools.textbox_italic);
        self.sketch.color = own.sketch_color.unwrap_or(tools.sketch_color);
        self.sketch.size_idx = usize::from(own.sketch_size.unwrap_or(tools.sketch_size).min(3));
        self.sketch.new_paper = own.sketch_paper.unwrap_or(tools.sketch_paper);
    }

    /// The colour of a tool slot: this file's, else the global default.
    pub(super) fn slot_color(&self, slot: usize) -> [u8; 3] {
        self.doc_overrides.colors[slot].unwrap_or(self.app_state.annotation_colors[slot])
    }

    /// A colour chosen on the annotation bar or the radial menu.
    pub(super) fn pick_color(&mut self, color: [u8; 3]) {
        match self.annotation_tool.color_slot() {
            Some(slot) if self.has_pdf() => {
                self.doc_overrides.colors[slot] = Some(color);
                self.pending_annotation_color = None;
            }
            _ => self.pending_annotation_color = Some(color),
        }
    }

    /// A newly opened file starts from the defaults, not from what the last file was using.
    pub(super) fn reset_session_tools(&mut self) {
        self.pending_annotation_color = None;
        self.last_annotation_color = self.app_state.annotation_colors[0];
        self.annotation_tool = AnnotationTool::Cursor;
        self.sketch.set_tool(SketchTool::Pen);
    }

    /// The template of the next blank page: the one last picked in this file, else the global
    /// default.
    pub(super) fn blank_page_style(&self) -> notes::BlankPageStyle {
        self.doc_overrides
            .blank_style
            .unwrap_or(self.app_state.settings.default_page_style)
    }

    /// Settings section for the tool defaults: the only place where they change.
    pub(super) fn tool_defaults_ui(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        fn swatches(ui: &mut egui::Ui, current: &mut [u8; 3], palette: &[[u8; 3]]) -> bool {
            let before = *current;
            for &color in palette {
                let fill = theme::rgb(color);
                let mark = if *current == color { "●" } else { " " };
                let ink = if u32::from(color[0]) + u32::from(color[1]) > 300 {
                    egui::Color32::BLACK
                } else {
                    egui::Color32::WHITE
                };
                let button = egui::Button::new(egui::RichText::new(mark).color(ink))
                    .fill(fill)
                    .min_size(egui::vec2(20.0, 20.0));
                if ui.add(button).clicked() {
                    *current = color;
                }
            }
            *current != before
        }

        let palette: Vec<[u8; 3]> = crate::annotations::ANNOTATION_PALETTE
            .iter()
            .map(|(color, _)| *color)
            .collect();
        ui.label("Default tool settings for files that have none of their own:");
        let names = ["Pen", "Highlighter", "Text", "Underline", "Shapes", "Tape"];
        for (slot, name) in names.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(name);
                *changed |= swatches(ui, &mut self.app_state.annotation_colors[slot], &palette);
            });
        }
        let tools = &mut self.app_state.tools;
        ui.horizontal(|ui| {
            ui.label("Shape");
            for (shape, name) in [
                (ShapeKind::Rect, "Rectangle"),
                (ShapeKind::Circle, "Circle"),
                (ShapeKind::Line, "Line"),
                (ShapeKind::Arrow, "Arrow"),
            ] {
                *changed |= ui
                    .selectable_value(&mut tools.shape_kind, shape, name)
                    .changed();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Text");
            let size = egui::DragValue::new(&mut tools.textbox_font_size)
                .range(2.0..=144.0)
                .suffix(" pt");
            *changed |= ui.add(size).changed();
            *changed |= ui.checkbox(&mut tools.textbox_bold, "Bold").changed();
            *changed |= ui.checkbox(&mut tools.textbox_italic, "Italic").changed();
        });
        ui.horizontal(|ui| {
            ui.label("Sketch colour");
            *changed |= swatches(ui, &mut tools.sketch_color, &crate::sketch::PALETTE);
        });
        ui.horizontal(|ui| {
            ui.label("Sketch thickness");
            for (step, name) in ["Fine", "Medium", "Thick", "Broad"].into_iter().enumerate() {
                *changed |= ui
                    .selectable_value(&mut tools.sketch_size, step as u8, name)
                    .changed();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Sketch paper");
            use notes::BlankPageStyle as Paper;
            for paper in [Paper::Blank, Paper::Ruled, Paper::Grid, Paper::Dotted] {
                let name = format!("{paper:?}");
                *changed |= ui
                    .selectable_value(&mut tools.sketch_paper, paper, name)
                    .changed();
            }
        });
        let own = &mut self.doc_overrides;
        let has_own = own.colors.iter().any(Option::is_some)
            || own.shape_kind.is_some()
            || own.text_size.is_some()
            || own.text_bold.is_some()
            || own.text_italic.is_some()
            || own.sketch_color.is_some()
            || own.sketch_size.is_some()
            || own.sketch_paper.is_some();
        if has_own && ui.button("Use the defaults in this document").clicked() {
            *own = DocOverrides {
                pen_width: own.pen_width,
                eraser_px: own.eraser_px,
                spellcheck_off: own.spellcheck_off,
                blank_style: own.blank_style,
                ..DocOverrides::default()
            };
        }
        // At once, so that the end-of-frame comparison does not take this for a tool change.
        self.apply_effective_prefs();
    }

    /// Restores the global tool choices at startup.
    pub(super) fn restore_tool_prefs(&mut self) {
        let tools = self.app_state.tools;
        self.book_cover_mode = tools.book_cover_mode;
        self.flashcard_sync_slide = tools.flashcard_sync_slide;
        self.sidebar_tab = if tools.sidebar_outline {
            SidebarTab::Outline
        } else {
            SidebarTab::Thumbnails
        };
        self.apply_effective_prefs();
    }

    /// Saves whatever changed during the frame. Comparing the values here covers every button,
    /// menu and shortcut, so none of them has to remember to save.
    pub(super) fn sync_preferences(&mut self) {
        // A tool that now differs from what is in effect was changed by hand: it belongs to this
        // file. Settings applies its own changes at once, so they never end up here.
        if self.has_pdf() {
            let size = self.sketch.size_idx.min(3) as u8;
            let (tools, own) = (self.app_state.tools, &mut self.doc_overrides);
            macro_rules! keep {
                ($field:ident, $value:expr, $default:expr) => {
                    if $value != own.$field.unwrap_or($default) {
                        own.$field = Some($value);
                    }
                };
            }
            keep!(shape_kind, self.shape_kind, tools.shape_kind);
            keep!(text_size, self.textbox_font_size, tools.textbox_font_size);
            keep!(text_bold, self.textbox_bold, tools.textbox_bold);
            keep!(text_italic, self.textbox_italic, tools.textbox_italic);
            keep!(sketch_color, self.sketch.color, tools.sketch_color);
            keep!(sketch_size, size, tools.sketch_size);
            keep!(sketch_paper, self.sketch.new_paper, tools.sketch_paper);
        }
        // View switches, which are not tool settings, stay global.
        let tools = state::ToolPrefs {
            book_cover_mode: self.book_cover_mode,
            flashcard_sync_slide: self.flashcard_sync_slide,
            sidebar_outline: self.sidebar_tab == SidebarTab::Outline,
            ..self.app_state.tools
        };
        if tools != self.app_state.tools {
            self.app_state.tools = tools;
            self.app_state.save();
        }
        self.save_session_state();
    }

    /// Records what the open file looks like now, to recognise it after a rename.
    pub(super) fn remember_document_content(&self) {
        if self.has_pdf() && self.tutorial_session.is_none() {
            crate::docid::remember_content(&self.pdf_path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use crate::test_support::isolated_dir;

    fn app(ctx: &egui::Context) -> Lapis {
        Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None)
    }

    /// A small PDF; `tag` makes its bytes unique.
    fn pdf(path: &Path, tag: &str) {
        let mut doc = mupdf::pdf::PdfDocument::new();
        for _ in 0..3 {
            doc.new_page(mupdf::Size::A4).unwrap();
        }
        doc.save(path.to_str().unwrap()).unwrap();
        let mut bytes = std::fs::read(path).unwrap();
        bytes.extend_from_slice(format!("\n%{tag}\n").as_bytes());
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn state_outlives_the_recent_list() {
        let root = isolated_dir!(state_outlives_the_recent_list);
        let ctx = egui::Context::default();
        let mut app = app(&ctx);
        let first = root.join("first.pdf");
        pdf(&first, "first");
        assert!(app.open_pdf(first.clone(), &ctx));
        app.hidden_pages.insert(2);
        app.close_pdf();
        // More documents than the recent list holds, then the list is cleared.
        for i in 0..16 {
            let other = root.join(format!("{i}.pdf"));
            pdf(&other, &i.to_string());
            assert!(app.open_pdf(other, &ctx));
            app.close_pdf();
        }
        app.app_state.recent_files.clear();
        assert!(app.open_pdf(first, &ctx));
        assert!(app.hidden_pages.contains(&2));
    }

    #[test]
    fn renamed_and_moved_files_keep_their_state() {
        let root = isolated_dir!(renamed_and_moved_files_keep_their_state);
        let ctx = egui::Context::default();
        let mut first_run = app(&ctx);
        let old = root.join("old.pdf");
        pdf(&old, "moving");
        assert!(first_run.open_pdf(old.clone(), &ctx));
        first_run.current_page = 3;
        first_run.hidden_pages.insert(1);
        first_run.doc_overrides.spellcheck_off = true;
        first_run.close_pdf();
        drop(first_run);

        std::fs::create_dir(root.join("sub")).unwrap();
        let new = root.join("sub").join("new.pdf");
        std::fs::rename(&old, &new).unwrap();
        let mut second_run = app(&ctx);
        assert!(second_run.open_pdf(new, &ctx));
        assert_eq!(second_run.current_page, 3);
        assert!(second_run.hidden_pages.contains(&1));
        assert!(!second_run.spellchecker.enabled);
    }

    #[test]
    fn documents_override_the_global_sizes_and_spellcheck() {
        let root = isolated_dir!(documents_override_the_global_sizes_and_spellcheck);
        let ctx = egui::Context::default();
        let mut app = app(&ctx);
        let (a, b) = (root.join("a.pdf"), root.join("b.pdf"));
        pdf(&a, "a");
        pdf(&b, "b");
        app.app_state.tools.pen_width = 4.0;
        app.app_state.settings.ink.eraser_px = 20.0;

        assert!(app.open_pdf(a.clone(), &ctx));
        assert_eq!((app.stroke_width, app.ink().eraser_px), (4.0, 20.0));
        app.doc_overrides.pen_width = Some(9.0);
        let mut ink = app.ink();
        ink.eraser_px = 30.0;
        app.apply_ink_edit(ink);
        app.doc_overrides.spellcheck_off = true;
        app.apply_effective_prefs();

        assert!(app.open_pdf(b, &ctx));
        assert_eq!((app.stroke_width, app.ink().eraser_px), (4.0, 20.0));
        assert!(app.spellchecker.enabled);

        assert!(app.open_pdf(a, &ctx));
        assert_eq!((app.stroke_width, app.ink().eraser_px), (9.0, 30.0));
        assert!(!app.spellchecker.enabled);
    }

    #[test]
    fn hidden_pages_and_bookmarks_travel_inside_the_pdf() {
        let root = isolated_dir!(hidden_pages_and_bookmarks_travel_inside_the_pdf);
        let ctx = egui::Context::default();
        let mut first_run = app(&ctx);
        let original = root.join("original.pdf");
        pdf(&original, "shared");
        assert!(first_run.open_pdf(original.clone(), &ctx));
        first_run.hidden_pages.insert(2);
        first_run.add_or_update_bookmark(3, "Exam".into());
        first_run.doc_overrides.spellcheck_off = true;
        commit(&mut first_run);
        first_run.close_pdf();
        drop(first_run);

        // Another computer: the file arrives, none of the local data does.
        let copy = root.join("copy.pdf");
        std::fs::copy(&original, &copy).unwrap();
        std::fs::remove_dir_all(crate::paths::data_dir()).unwrap();
        std::fs::remove_dir_all(crate::paths::config_dir()).unwrap();
        let mut other = app(&ctx);
        assert!(other.open_pdf(copy.clone(), &ctx));
        assert!(other.hidden_pages.contains(&2));
        assert_eq!(other.user_bookmarks[0].title, "Exam");
        assert!(other.doc_overrides.spellcheck_off);

        // Removing them is saved in the file too.
        other.hidden_pages.clear();
        other.remove_bookmark(3);
        commit(&mut other);
        other.close_pdf();
        std::fs::remove_dir_all(crate::paths::data_dir()).unwrap();
        let mut third = app(&ctx);
        assert!(third.open_pdf(copy, &ctx));
        assert!(third.hidden_pages.is_empty() && third.user_bookmarks.is_empty());
    }

    #[test]
    fn tool_choices_go_to_the_sketch_or_the_page_in_use() {
        let root = isolated_dir!(tool_choices_go_to_the_sketch_or_the_page_in_use);
        let ctx = egui::Context::default();
        let mut app = app(&ctx);
        let file = root.join("a.pdf");
        pdf(&file, "tools");
        assert!(app.open_pdf(file, &ctx));
        app.show_notes = true;
        app.note_mode = NoteMode::Sketch;
        app.annotation_tool = AnnotationTool::Cursor;

        app.sketch.seed_undo_for_test(app.note_page);
        app.choose_tool(AnnotationTool::Eraser);
        assert_eq!(app.sketch.tool, SketchTool::Eraser);
        app.choose_shape(ShapeKind::Arrow);
        assert_eq!(app.sketch.tool, SketchTool::Arrow);
        app.choose_tool(AnnotationTool::Highlight);
        assert_eq!(app.sketch.tool, SketchTool::Arrow);
        assert_eq!(app.annotation_tool, AnnotationTool::Cursor);

        // Turning the page does not hand the shortcuts back to the PDF.
        app.note_page += 1;
        app.choose_tool(AnnotationTool::Eraser);
        assert_eq!(app.sketch.tool, SketchTool::Eraser);
        app.choose_shape(ShapeKind::Arrow);

        app.sketch.clear_focus();
        app.choose_tool(AnnotationTool::Draw);
        assert_eq!(app.annotation_tool, AnnotationTool::Draw);
        assert_eq!(app.sketch.tool, SketchTool::Arrow);
    }

    #[test]
    fn the_picked_blank_page_style_stays_with_its_file() {
        use crate::notes::BlankPageStyle::{Grid, Ruled};
        let root = isolated_dir!(the_picked_blank_page_style_stays_with_its_file);
        let ctx = egui::Context::default();
        let mut app = app(&ctx);
        let (a, b) = (root.join("a.pdf"), root.join("b.pdf"));
        pdf(&a, "style-a");
        pdf(&b, "style-b");
        app.app_state.settings.default_page_style = Ruled;

        assert!(app.open_pdf(a.clone(), &ctx));
        assert_eq!(app.blank_page_style(), Ruled);
        app.doc_overrides.blank_style = Some(Grid);
        app.insert_blank_page_after(1, Grid, &ctx);

        assert!(app.open_pdf(b, &ctx));
        assert_eq!(app.blank_page_style(), Ruled, "another file is not affected");
        assert!(app.open_pdf(a, &ctx));
        assert_eq!(app.blank_page_style(), Grid);
    }

    #[test]
    fn tool_choices_stay_in_their_file() {
        let root = isolated_dir!(tool_choices_stay_in_their_file);
        let ctx = egui::Context::default();
        let mut app = app(&ctx);
        let (a, b) = (root.join("a.pdf"), root.join("b.pdf"));
        pdf(&a, "tools-a");
        pdf(&b, "tools-b");
        let colors = app.app_state.annotation_colors;
        let tools = app.app_state.tools;
        let red = [220, 38, 38];
        // Everything that the two bars, the radial menu and the sketch can change.
        let state = |app: &Lapis| {
            (
                (app.slot_color(0), app.slot_color(1), app.shape_kind),
                (app.textbox_font_size, app.textbox_bold, app.textbox_italic),
                (app.sketch.color, app.sketch.size_idx, app.sketch.new_paper),
            )
        };

        assert!(app.open_pdf(a.clone(), &ctx));
        let untouched = state(&app);
        app.annotation_tool = AnnotationTool::Draw;
        app.pick_color(red);
        app.annotation_tool = AnnotationTool::Highlight;
        app.pick_color(red);
        app.shape_kind = ShapeKind::Arrow;
        app.textbox_font_size = 31.0;
        app.textbox_bold = true;
        app.textbox_italic = true;
        app.sketch.color = red;
        app.sketch.size_idx = 3;
        app.sketch.new_paper = notes::BlankPageStyle::Grid;
        app.sketch.set_tool(SketchTool::Eraser);
        app.sync_preferences();
        let changed = state(&app);

        assert!(app.open_pdf(b, &ctx));
        app.sync_preferences();
        assert_eq!(state(&app), untouched, "nothing carried over");
        assert_eq!(app.sketch.tool, SketchTool::Pen);
        assert_eq!(app.annotation_tool, AnnotationTool::Cursor);
        assert_eq!(app.app_state.annotation_colors, colors);
        assert_eq!(app.app_state.tools, tools);

        assert!(app.open_pdf(a, &ctx));
        assert_eq!(state(&app), changed, "the file keeps its own");

        // A default changed in Settings reaches files without their own choice only.
        app.app_state.annotation_colors[2] = red;
        app.apply_effective_prefs();
        assert_eq!(app.slot_color(2), red);
        app.app_state.annotation_colors[0] = [1, 2, 3];
        assert_eq!(app.slot_color(0), red);
    }

    /// What Save and closing do, without the background worker.
    fn commit(app: &mut Lapis) {
        app.sync_local_checkpoint().unwrap();
        notes::commit_doc_data(
            &app.pdf_path,
            &app.notes,
            &app.annotations,
            app.blank_pages.clone(),
            &app.sketches,
        )
        .unwrap();
    }

    #[test]
    fn a_second_window_does_not_undo_the_first() {
        let root = isolated_dir!(a_second_window_does_not_undo_the_first);
        let mut first = AppState::load();
        first.save();
        let mut second = AppState::load();
        first.tools.pen_width = 7.0;
        first.save();
        second.settings.note_font_size = 19.0;
        second.save();
        let saved = AppState::load();
        assert_eq!(saved.tools.pen_width, 7.0);
        assert_eq!(saved.settings.note_font_size, 19.0);
        drop(root);
    }
}
