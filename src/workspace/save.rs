use super::*;
use crate::persistence::Completion;
use std::time::{Duration, Instant};

const SESSION_SAVE_INTERVAL: Duration = Duration::from_millis(250);
const SAVE_RETRY_INTERVAL: Duration = Duration::from_secs(2);

pub(super) struct PdfSaveJob {
    pub(super) worker: thread::JoinHandle<std::io::Result<()>>,
    pub(super) after: AfterPdfSave,
    pub(super) snapshot_revision: u64,
}

pub(super) struct PdfSaveFailure {
    pub(super) after: AfterPdfSave,
    pub(super) message: String,
    pub(super) checkpoint_ok: bool,
}

impl Lapis {
    pub(super) fn retire_windows_pdf_readers(&mut self) -> Vec<thread::JoinHandle<()>> {
        if !cfg!(windows) {
            return Vec::new();
        }
        let mut readers = self.viewer.retire_workers();
        readers.extend(self.pdf_search_index.retire_worker());
        readers
    }

    pub(super) fn save_session_state(&mut self) {
        if !self.has_pdf() {
            return;
        }
        let view_mode = self.reading_view_mode();
        self.saved_view_mode = view_mode;
        if self.tutorial_session.is_some() {
            return;
        }
        let entry = RecentFileEntry {
            path: self.pdf_path.clone(),
            name: self.pdf_name.clone(),
            last_page: self.current_page,
            total_pages: self.total_pages,
            zoom_mode: self.zoom_mode,
            zoom_scale: self.zoom_scale,
            show_notes: self.show_notes,
            show_toc: self.show_toc,
            bookmarks: self.user_bookmarks.clone(),
            hidden_pages: self.hidden_pages.clone(),
            view_mode,
            pdf_dark_mode: self.pdf_dark_mode,
            panel_sizes: self.panel_sizes,
            split_view: self.split_view_enabled,
            split_page: if self.split_page_chosen { self.split_secondary_page } else { 0 },
            split_zoom: self.split_secondary_zoom,
        };
        let record = DocRecord {
            entry,
            overrides: self.doc_overrides,
        };
        // Called after every frame: do nothing unless something changed.
        if self.saved_record.as_ref() == Some(&record) {
            return;
        }
        // Hidden pages, bookmarks and overrides also go into the PDF.
        if self
            .saved_record
            .as_ref()
            .is_some_and(|old| old.study() != record.study())
        {
            self.mark_study_changed();
        }
        self.app_state.upsert_recent(record.entry.clone());
        self.saved_record = Some(record);
        self.record_dirty = true;
        self.session_save_due
            .get_or_insert_with(|| Instant::now() + SESSION_SAVE_INTERVAL);
    }

    fn write_session(&mut self) -> std::io::Result<()> {
        if self.record_dirty
            && let (Some(key), Some(record)) = (&self.doc_key, &self.saved_record)
        {
            doc_store::save(key, record)?;
            self.record_dirty = false;
        }
        self.app_state.try_save()
    }

    /// Opens or closes the split-view pane. The first time, it shows `first_page`; after that it
    /// shows the page it was last left on, also after the document was closed and reopened.
    pub(super) fn toggle_split_view(&mut self, first_page: u32) {
        self.split_view_enabled = !self.split_view_enabled;
        if self.split_view_enabled {
            if !self.split_page_chosen {
                self.split_secondary_page = first_page.clamp(1, self.total_pages.max(1));
            }
            self.split_page_chosen = true;
        }
    }

    /// Saves the session when the split-view pane changed (opened, closed, other page or zoom),
    /// so that it is remembered however the document ends up closed.
    pub(super) fn save_split_view_changes(&mut self) {
        let now = (
            self.split_view_enabled,
            self.split_secondary_page,
            self.split_secondary_zoom.to_bits(),
        );
        if now != self.split_saved {
            self.split_saved = now;
            self.save_session_state();
        }
    }

    pub(super) fn flush_session_state(&mut self) {
        if self.session_save_due.take().is_some()
            && let Err(err) = self.write_session()
        {
            eprintln!("Lapis: could not save session state: {err}");
            self.session_save_due = Some(Instant::now() + SAVE_RETRY_INTERVAL);
        }
    }

    pub(super) fn service_session_state(&mut self, ctx: &egui::Context) {
        if self
            .session_save_due
            .is_some_and(|due| due <= Instant::now())
        {
            self.flush_session_state();
        }
        if let Some(due) = self.session_save_due {
            ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
        }
    }

    pub(super) fn mark_study_changed(&mut self) {
        self.study_revision = self.study_revision.wrapping_add(1);
    }

    pub(super) fn save_study_edit(&mut self) {
        self.mark_study_changed();
        self.sync_and_save();
    }

    fn editor_has_changes(&self) -> bool {
        match self.notes.get(&self.note_page) {
            Some(saved) => *saved != self.current_note,
            None => !self.current_note.trim().is_empty(),
        }
    }

    pub(super) fn has_uncheckpointed_edits(&self) -> bool {
        self.checkpointed_revision != Some(self.study_revision) || self.editor_has_changes()
    }

    pub(super) fn checkpoint_after_frame(&mut self, ctx: &egui::Context) {
        if !self.has_pdf() || !self.has_uncheckpointed_edits() {
            return;
        }
        // Completed edits reach the local backup before the next frame.
        if let Some(left) = self
            .checkpoint_failed_at
            .and_then(|at| SAVE_RETRY_INTERVAL.checked_sub(at.elapsed()))
        {
            ctx.request_repaint_after(left);
        } else {
            self.sync_and_save();
        }
    }

    pub(super) fn sync_and_save(&mut self) {
        if !self.has_pdf() || !self.has_uncheckpointed_edits() {
            return;
        }
        match self.sync_local_checkpoint() {
            Ok(()) => self.checkpoint_failed_at = None,
            Err(err) => {
                eprintln!("Lapis: failed to checkpoint document locally: {err}");
                if self.checkpoint_failed_at.is_none() {
                    self.toast_message = Some((
                        format!(" Local backup failed: {err}"),
                        std::time::Instant::now(),
                    ));
                }
                self.checkpoint_failed_at = Some(std::time::Instant::now());
            }
        }
    }

    /// Page edits rebuild the PDF from the local backup, so it must be current first.
    pub(super) fn checkpoint_before_structure_change(&mut self) -> bool {
        if self.protection.is_some() {
            self.toast_message = Some((
                "Read-only PDF: save an editable copy to change its pages".into(),
                std::time::Instant::now(),
            ));
            return false;
        }
        let checkpoint = self
            .sync_local_checkpoint()
            .and_then(|()| AudioDocIndex::recover_page_change(&self.pdf_path));
        match checkpoint {
            Ok(()) => {
                for reader in self.retire_windows_pdf_readers() {
                    let _ = reader.join();
                }
                true
            }
            Err(err) => {
                self.toast_message = Some((
                    format!(" Page change cancelled: local backup failed ({err})"),
                    std::time::Instant::now(),
                ));
                false
            }
        }
    }

    /// Checkpoint the imported annotations before acknowledging the source revision.
    pub(super) fn merge_external_into_model(&mut self) -> std::io::Result<()> {
        self.finish_sketch_edit();
        self.mark_study_changed();
        let observed = notes::merge_external_annotations(&self.pdf_path, &mut self.annotations)?;
        self.sync_local_checkpoint()?;
        notes::mark_pdf_observed(&self.pdf_path, observed)?;
        self.undo_stack.clear();
        self.redo_stack.clear();
        Ok(())
    }

    pub(super) fn sync_local_checkpoint(&mut self) -> std::io::Result<()> {
        if !self.has_pdf() {
            return Ok(());
        }
        // The checkpoint reads the shared part from the record, so write that first.
        self.save_session_state();
        self.flush_session_state();
        if self.editor_has_changes() {
            if self.current_note.trim().is_empty() {
                self.notes.remove(&self.note_page);
            } else {
                self.notes.insert(self.note_page, self.current_note.clone());
            }
            self.mark_study_changed();
        }
        notes::save_doc_data(
            &self.pdf_path,
            &self.notes,
            &self.annotations,
            self.blank_pages.clone(),
            &self.sketches,
        )?;
        self.checkpointed_revision = Some(self.study_revision);
        self.checkpoint_failed_at = None;
        Ok(())
    }

    // Start next frame, after all edits in this frame have been checkpointed.
    pub(super) fn request_pdf_save(&mut self, after: AfterPdfSave, ctx: &egui::Context) {
        if !self.has_pdf() {
            return;
        }
        if let Some(failure) = &mut self.pdf_save_failure {
            persistence::request_during_failure(&mut failure.after, after);
        } else if let Some(job) = &mut self.pdf_save_job {
            persistence::request_during_job(&mut job.after, &mut self.queued_pdf_save, after);
        } else {
            persistence::request_when_idle(&mut self.queued_pdf_save, after);
        }
        ctx.request_repaint();
    }

    fn start_pdf_save(&mut self, after: AfterPdfSave, ctx: &egui::Context) {
        if self.tutorial_session.is_some() && !matches!(&after, AfterPdfSave::Stay) {
            self.complete_pdf_save(after, ctx);
            return;
        }
        self.finish_sketch_edit();
        self.save_session_state();
        if self.has_uncheckpointed_edits()
            && let Err(err) = self.sync_local_checkpoint()
        {
            self.pdf_save_failed(after, err.to_string(), false);
            return;
        }
        self.save_session_state();
        self.flush_session_state();
        if let Err(err) = AudioDocIndex::recover_page_change(&self.pdf_path) {
            self.pdf_save_failed(
                after,
                format!("Could not recover the audio page mapping: {err}"),
                true,
            );
            return;
        }
        let path = self.pdf_path.clone();
        // Checked again at each save: permissions and locks can change while the file is open.
        if self.tutorial_session.is_none() {
            self.protection = crate::protection::detect(&path);
        }
        if self.protection.is_some() {
            self.keep_local_only(after, ctx);
            return;
        }
        let snapshot = match notes::prepare_pdf_commit(
            &path,
            &self.notes,
            &self.annotations,
            self.blank_pages.clone(),
            &self.sketches,
        ) {
            Ok(data) => data,
            Err(err) => {
                self.pdf_save_failed(after, err.to_string(), true);
                return;
            }
        };
        let snapshot_revision = self.study_revision;
        let repaint = ctx.clone();
        let readers = self.retire_windows_pdf_readers();
        match thread::Builder::new()
            .name("lapis-pdf-save".into())
            .spawn(move || {
                // MuPDF's Windows file handles can prevent the atomic replacement.
                // Wait here so the UI can continue displaying cached pages.
                for reader in readers {
                    let _ = reader.join();
                }
                let result = notes::commit_pdf_snapshot(&path, snapshot);
                repaint.request_repaint();
                result
            }) {
            Ok(worker) => {
                self.pdf_save_job = Some(PdfSaveJob {
                    worker,
                    after,
                    snapshot_revision,
                });
                self.toast_message = Some(("Saving PDF…".into(), std::time::Instant::now()));
            }
            Err(err) => self.pdf_save_failed(after, err.to_string(), true),
        }
    }

    /// The edits are already in the local backup: finish without touching the PDF.
    fn keep_local_only(&mut self, after: AfterPdfSave, ctx: &egui::Context) {
        if matches!(&after, AfterPdfSave::Stay) {
            self.show_protection_notice = true;
            ctx.request_repaint();
        } else if self.complete_pdf_save(after, ctx) {
            self.toast_message = Some((
                "Read-only PDF: changes kept in the local backup".into(),
                std::time::Instant::now(),
            ));
        }
    }

    fn protection_notice(&mut self, ui: &mut egui::Ui) {
        let Some(protection) = self.protection.filter(|_| self.show_protection_notice) else {
            return;
        };
        let mut save_copy = false;
        let mut dismiss = false;
        let response = egui::Modal::new(ui.make_persistent_id("pdf_protection_notice"))
            .frame(self.modal_glass_frame(242))
            .show(ui.ctx(), |ui| {
                ui.set_max_width(440.0);
                ui.heading("Read-only PDF");
                ui.label(protection.reason());
                ui.weak("The original was not changed. Your edits are saved in the local backup only.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    save_copy = ui.button("Save as copy…").clicked();
                    dismiss = ui.button("OK").clicked();
                });
            });
        if save_copy {
            self.prompt_editable_copy(ui.ctx());
        }
        if save_copy || dismiss || response.should_close() {
            self.show_protection_notice = false;
        }
    }

    fn prompt_editable_copy(&mut self, ctx: &egui::Context) {
        let stem = self
            .pdf_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document");
        let name = format!("{stem}_editable.pdf");
        self.dialogs.open(
            ctx,
            DialogKind::SaveEditableCopy,
            DialogSpec::save_file()
                .file_name(name)
                .filter("PDF Document", &["pdf"]),
        );
    }

    pub(super) fn finish_editable_copy(&mut self, dest: PathBuf, ctx: &egui::Context) {
        if !self.can_export_to(&dest) {
            return;
        }
        match self.write_editable_copy(&dest) {
            // Carry on in the copy, so that the next saves go into it.
            Ok(()) => {
                if self.open_pdf(dest, ctx) {
                    self.toast_message = Some((
                        "Now editing the new copy".into(),
                        std::time::Instant::now(),
                    ));
                }
            }
            Err(err) => {
                self.toast_message = Some((
                    format!("Could not save the copy: {err}"),
                    std::time::Instant::now(),
                ));
            }
        }
    }

    /// Copies the PDF with its notes, annotations, sketches, pictures and bookmarks.
    pub(super) fn write_editable_copy(&mut self, dest: &std::path::Path) -> std::io::Result<()> {
        self.finish_sketch_edit();
        self.sync_local_checkpoint()?;
        crate::protection::write_unprotected_copy(&self.pdf_path, dest)?;
        crate::docid::forget_cached(dest);
        // Same first step as opening the copy: imports the annotations it already has.
        notes::load_doc_data(dest);
        if let Some(record) = &self.saved_record {
            doc_store::save(&crate::docid::resolve_key(dest), record)?;
        }

        // Pictures are stored per document, so the copy needs its own.
        let from = AudioDocIndex::media_dir_for_pdf(&self.pdf_path).join("screenshots");
        let to = AudioDocIndex::media_dir_for_pdf(dest).join("screenshots");
        if from.is_dir() {
            std::fs::create_dir_all(&to)?;
            for entry in std::fs::read_dir(&from)? {
                let entry = entry?;
                std::fs::copy(entry.path(), to.join(entry.file_name()))?;
            }
        }
        let notes = self
            .notes
            .iter()
            .map(|(page, text)| {
                let portable = crate::media::portable_note(text);
                (*page, crate::media::local_note(&portable, &to).into_owned())
            })
            .collect();
        notes::commit_doc_data(
            dest,
            &notes,
            &self.annotations,
            self.blank_pages.clone(),
            &self.sketches,
        )
    }

    /// Notes, sketches or bookmarks of its own; annotations may just come from the PDF.
    pub(super) fn has_no_notes(&self) -> bool {
        self.notes.is_empty() && self.sketches.is_empty() && self.user_bookmarks.is_empty()
    }

    /// The manual way in, listing every backup whose PDF is gone.
    pub(super) fn offer_relink(&mut self) {
        self.relink_offer = crate::relink::candidates(&self.pdf_path, self.total_pages, false);
        if self.relink_offer.is_empty() {
            self.toast_message = Some((
                "No backups are waiting for a PDF".into(),
                std::time::Instant::now(),
            ));
        }
    }

    fn relink_dialog(&mut self, ui: &mut egui::Ui) {
        if self.relink_offer.is_empty() {
            return;
        }
        let mut chosen = None;
        let mut dismiss = false;
        let response = egui::Modal::new(ui.make_persistent_id("relink_backup"))
            .frame(self.modal_glass_frame(242))
            .show(ui.ctx(), |ui| {
                ui.set_max_width(480.0);
                ui.heading("Restore notes from a backup?");
                ui.label("These backups belong to PDFs that were renamed, moved or deleted. Restore one only if it is this document.");
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for candidate in &self.relink_offer {
                        ui.add_space(8.0);
                        ui.label(candidate.old_path.to_string_lossy());
                        ui.weak(format!(
                            "Pages with notes: {} · annotations: {} · sketches: {}",
                            candidate.notes, candidate.annotations, candidate.sketches
                        ));
                        if ui.button("Restore this backup").clicked() {
                            chosen = Some(candidate.id.clone());
                        }
                    }
                });
                ui.add_space(10.0);
                dismiss = ui.button("Not now").clicked();
            });
        if let Some(id) = chosen {
            self.restore_backup(&id, ui.ctx());
        } else if dismiss || response.should_close() {
            self.relink_offer.clear();
        }
    }

    pub(super) fn restore_backup(&mut self, id: &str, ctx: &egui::Context) {
        self.relink_offer.clear();
        let path = self.pdf_path.clone();
        // Close first, so nothing of the empty document is written over the restored one.
        self.close_pdf();
        let result = crate::docid::adopt(&path, id);
        if self.open_pdf(path, ctx) {
            let message = match result {
                Ok(()) => "Notes restored from the backup".into(),
                Err(err) => format!("Could not restore the backup: {err}"),
            };
            self.toast_message = Some((message, std::time::Instant::now()));
        }
    }

    fn pdf_save_failed(&mut self, after: AfterPdfSave, message: String, checkpoint_ok: bool) {
        if matches!(&after, AfterPdfSave::Stay) {
            self.toast_message = Some((
                format!("PDF save failed: {message}"),
                std::time::Instant::now(),
            ));
        } else {
            self.pdf_save_failure = Some(PdfSaveFailure {
                after,
                message,
                checkpoint_ok,
            });
        }
    }

    pub(super) fn complete_pdf_save(&mut self, after: AfterPdfSave, ctx: &egui::Context) -> bool {
        if matches!(&after, AfterPdfSave::Home | AfterPdfSave::Exit)
            && !self.finish_audio_before_transition()
        {
            ctx.request_repaint();
            return false;
        }
        match after {
            AfterPdfSave::Stay => {
                self.toast_message = Some((" Saved".into(), std::time::Instant::now()));
            }
            AfterPdfSave::Home => {
                let tutorial = self.tutorial_session.is_some();
                self.close_pdf();
                self.toast_message =
                    (!tutorial).then(|| (" Saved".into(), std::time::Instant::now()));
            }
            AfterPdfSave::Open(path) => {
                if self.tutorial_session.is_none() {
                    self.toast_message = Some((" Saved".into(), std::time::Instant::now()));
                }
                return self.open_pdf(path, ctx);
            }
            AfterPdfSave::Exit => {
                if self.tutorial_session.is_some() {
                    self.close_pdf();
                } else {
                    self.save_session_state();
                    self.flush_session_state();
                    self.remember_document_content();
                }
                // Send Close in the next frame, separate from any CancelClose command.
                self.allow_window_close = true;
            }
        }
        ctx.request_repaint();
        true
    }

    // Keep the workspace live while the worker commits an immutable snapshot.
    pub(super) fn service_pdf_save(&mut self, ui: &mut egui::Ui) -> bool {
        let ctx = ui.ctx().clone();
        if self.allow_window_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return true;
        }
        if self.has_pdf() && ui.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if let Some(failure) = &mut self.pdf_save_failure {
                failure.after = AfterPdfSave::Exit;
            } else {
                self.request_pdf_save(AfterPdfSave::Exit, &ctx);
            }
        }
        if self
            .pdf_save_job
            .as_ref()
            .is_some_and(|job| job.worker.is_finished())
        {
            let job = self.pdf_save_job.take().unwrap();
            let queued = self.queued_pdf_save.take().is_some();
            match job.worker.join() {
                Ok(Ok(())) => {
                    if !matches!(&job.after, AfterPdfSave::Stay) || queued {
                        self.finish_sketch_edit();
                    }
                    let current_revision =
                        (!self.editor_has_changes()).then_some(self.study_revision);
                    match persistence::on_commit_success(
                        &job.after,
                        queued,
                        Some(job.snapshot_revision),
                        current_revision,
                    ) {
                        Completion::Followup => self.request_pdf_save(job.after, &ctx),
                        Completion::Done { newer_edits } => {
                            if self.complete_pdf_save(job.after, &ctx) && newer_edits {
                                self.toast_message = Some((
                                    " PDF saved; newer edits are local".into(),
                                    std::time::Instant::now(),
                                ));
                            }
                        }
                    }
                }
                Ok(Err(err)) if notes::is_external_modification(&err) => {
                    let repeated = self
                        .last_external_merge
                        .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(5));
                    self.last_external_merge = Some(std::time::Instant::now());
                    match self.merge_external_into_model() {
                        Ok(()) if !repeated => {
                            self.toast_message = Some((
                                "PDF changed outside Lapis; its annotations were merged".into(),
                                std::time::Instant::now(),
                            ));
                            self.request_pdf_save(job.after, &ctx);
                        }
                        Ok(()) => self.pdf_save_failed(job.after, err.to_string(), true),
                        Err(merge_err) => {
                            self.pdf_save_failed(job.after, merge_err.to_string(), false)
                        }
                    }
                }
                Ok(Err(err)) => self.pdf_save_failed(job.after, err.to_string(), true),
                Err(_) => {
                    self.pdf_save_failed(job.after, "Save worker stopped unexpectedly".into(), true)
                }
            }
            if self.allow_window_close {
                return true;
            }
        }
        if self.pdf_save_job.is_none() && self.pdf_save_failure.is_none() {
            if let Some(after) = self.queued_pdf_save.take() {
                self.start_pdf_save(after, &ctx);
            }
        }
        if self.pdf_save_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        } else if cfg!(windows)
            && self.has_pdf()
            && self.viewer.resume_workers(&self.pdf_path, &ctx)
            && self.show_search
            && !self.search_query.trim().is_empty()
        {
            self.ensure_pdf_search_index(&ctx);
        }
        self.protection_notice(ui);
        self.relink_dialog(ui);
        if let Some(failure) = self.pdf_save_failure.take() {
            let mut retry = false;
            let mut keep_working = false;
            let mut continue_local = false;
            egui::Modal::new(ui.make_persistent_id("pdf_save_failure"))
                .frame(self.modal_glass_frame(242))
                .show(&ctx, |ui| {
                ui.set_max_width(440.0);
                ui.heading("Could not save PDF");
                ui.label(&failure.message);
                if failure.checkpoint_ok {
                    ui.weak("Your edits are in the local backup, but may not be embedded in the PDF.");
                } else {
                    ui.weak("The local backup could not be updated. Retry or keep working.");
                }
                ui.add_space(10.0);
                retry = ui.button("Retry Save").clicked();
                keep_working = ui.button("Keep working").clicked();
                if failure.checkpoint_ok {
                    continue_local = ui.button("Continue with local backup only").clicked();
                }
            });
            if retry {
                self.request_pdf_save(failure.after, &ctx);
            } else if continue_local {
                self.finish_sketch_edit();
                match self.sync_local_checkpoint() {
                    Ok(()) => {
                        self.save_session_state();
                        if self.complete_pdf_save(failure.after, &ctx) {
                            self.toast_message = Some((
                                " PDF not saved; local backup kept".into(),
                                std::time::Instant::now(),
                            ));
                        }
                    }
                    Err(err) => self.pdf_save_failed(failure.after, err.to_string(), false),
                }
            } else if !keep_working {
                self.pdf_save_failure = Some(failure);
            }
            if retry || continue_local || keep_working {
                ctx.request_repaint();
            }
            return self.allow_window_close;
        }
        false
    }
}
