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

    /// Stores an edit made next to the page (annotation bar, sketch). The eraser size belongs to
    /// the open document; the other ink options are global.
    pub(super) fn apply_ink_edit(&mut self, mut edited: InkPrefs) {
        let current = self.ink();
        if self.has_pdf() {
            if edited.eraser_px != current.eraser_px {
                self.doc_overrides.eraser_px = Some(edited.eraser_px);
            }
            edited.eraser_px = self.app_state.settings.ink.eraser_px;
        }
        if edited != self.app_state.settings.ink {
            self.app_state.settings.ink = edited;
            self.app_state.save();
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
    }

    /// The template of the next blank page: the one last picked in this file, else the global
    /// default.
    pub(super) fn blank_page_style(&self) -> notes::BlankPageStyle {
        self.doc_overrides
            .blank_style
            .unwrap_or(self.app_state.settings.default_page_style)
    }

    /// Restores the global tool choices at startup.
    pub(super) fn restore_tool_prefs(&mut self) {
        let tools = self.app_state.tools;
        self.shape_kind = tools.shape_kind;
        self.textbox_font_size = tools.textbox_font_size;
        self.textbox_bold = tools.textbox_bold;
        self.textbox_italic = tools.textbox_italic;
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
        let tools = state::ToolPrefs {
            pen_width: self.app_state.tools.pen_width,
            shape_kind: self.shape_kind,
            textbox_font_size: self.textbox_font_size,
            textbox_bold: self.textbox_bold,
            textbox_italic: self.textbox_italic,
            book_cover_mode: self.book_cover_mode,
            flashcard_sync_slide: self.flashcard_sync_slide,
            sidebar_outline: self.sidebar_tab == SidebarTab::Outline,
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
