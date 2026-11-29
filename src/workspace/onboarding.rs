//! Access to the native tutorial from Home.

use super::*;

impl Lapis {
    pub(super) fn render_tutorial_offer(&mut self, ui: &mut egui::Ui) {
        if !self.show_tutorial_offer {
            return;
        }
        if !self.app_state.tutorial_offer_seen {
            self.app_state.tutorial_offer_seen = true;
            if let Err(error) = self.app_state.try_save() {
                self.audio_toast(format!("Could not remember the tutorial offer: {error}"));
            }
        }

        let width = (ui.ctx().content_rect().width() - 56.0).clamp(160.0, 364.0);
        let modal = egui::Modal::new(ui.make_persistent_id("tutorial_offer"))
            .frame(self.modal_glass_frame(255).inner_margin(egui::Margin::same(22)))
            .show(ui.ctx(), |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    let (icon, _) =
                        ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                    ui.painter().rect_filled(icon, 9, rgb(self.theme.bg_widget));
                    ui.painter().text(
                        icon.center(),
                        egui::Align2::CENTER_CENTER,
                        "󰂺",
                        egui::FontId::proportional(22.0),
                        rgb(self.theme.fg_primary),
                    );
                    ui.add_space(4.0);
                    ui.heading(egui::RichText::new("New to Lapis?").size(21.0));
                });
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(
                        "Learn how to mark up a PDF, take notes, and set up Lapis the way you like it.",
                    )
                    .size(14.0),
                );
                ui.add_space(18.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let primary = crate::theme::selected_button(
                        egui::RichText::new("Open tutorial").strong(),
                        true,
                        ui.visuals(),
                    )
                    .min_size(egui::vec2(104.0, 34.0))
                    .corner_radius(7);
                    let open = ui
                        .add(primary)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked();
                    let skip = ui
                        .add(egui::Button::new("Skip").frame(false).min_size(egui::vec2(40.0, 34.0)))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked();
                    (open, skip)
                })
                .inner
            });
        let (open, skip) = modal.inner;
        if open || skip || modal.should_close() {
            self.show_tutorial_offer = false;
        }
        if open {
            self.open_tutorial(ui.ctx());
        }
    }

    pub(super) fn render_tutorial_button(&mut self, ui: &mut egui::Ui) {
        let label = egui::RichText::new("󰂺  Tutorial")
            .size(12.0)
            .color(rgb(self.theme.fg_primary));
        let button = egui::Button::new(label)
            .corner_radius(6)
            .min_size(egui::vec2(92.0, 30.0));
        if ui
            .add(button)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.open_tutorial(ui.ctx());
        }
    }

    fn open_tutorial(&mut self, ctx: &egui::Context) {
        match crate::tutorial::PracticeSession::start() {
            Ok(session) => {
                self.open_pdf_with_tutorial(session.pdf_path(), ctx, Some(Arc::new(session)));
            }
            Err(error) => self.audio_toast(format!("Could not open the tutorial: {error}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{check_pdf_with_qpdf, isolated_dir};

    #[test]
    fn the_first_launch_popup_only_appears_once_and_the_button_opens_a_fresh_copy() {
        let _root = isolated_dir!(
            the_first_launch_popup_only_appears_once_and_the_button_opens_a_fresh_copy
        );
        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        assert!(app.show_tutorial_offer);
        assert!(!app.app_state.tutorial_offer_seen);
        let mut frame = eframe::Frame::_new_kittest();
        let mut draw = |app: &mut Lapis, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(560.0, 400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    eframe::App::ui(app, ui, &mut frame);
                },
            );
            output.textures_delta.clear();
            output.shapes
        };
        let center = |shapes: &[egui::epaint::ClippedShape], suffix: &str| {
            shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text().ends_with(suffix) => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
        };
        draw(&mut app, vec![]);
        let shapes = draw(&mut app, vec![]);
        assert!(center(&shapes, "New to Lapis?").is_some());
        let skip = center(&shapes, "Skip").unwrap();
        let open = center(&shapes, "Open tutorial").unwrap();
        assert!(skip.x < open.x && (skip.y - open.y).abs() <= 2.0);
        assert!(AppState::load().tutorial_offer_seen);
        let pointer_event = |pos, pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        draw(&mut app, pointer_event(skip, true));
        draw(&mut app, pointer_event(skip, false));
        assert!(!app.show_tutorial_offer);
        assert!(!crate::paths::data_dir().join("tutorials").exists());

        let mut restarted = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        assert!(!restarted.show_tutorial_offer);
        let shapes = draw(&mut restarted, vec![]);
        assert!(center(&shapes, "New to Lapis?").is_none());
        let tutorial = center(&shapes, "Tutorial").unwrap();
        let settings = center(&shapes, "Settings").unwrap();
        assert!((tutorial.y - settings.y).abs() <= 2.0);
        assert!(tutorial.x < settings.x && settings.x - tutorial.x < 120.0);

        for _ in 0..2 {
            draw(&mut restarted, vec![]);
            draw(&mut restarted, pointer_event(tutorial, true));
            draw(&mut restarted, pointer_event(tutorial, false));
            let path = restarted.pdf_path.clone();
            assert_eq!(path.file_name().unwrap(), "Lapis Tutorial.pdf");
            assert_eq!(path.parent().unwrap().file_name().unwrap(), "session");
            assert_eq!(restarted.current_page, 1);
            assert!(restarted.app_state.recent_files.is_empty());
            restarted.request_pdf_save(AfterPdfSave::Home, &ctx);
            draw(&mut restarted, vec![]);
            assert!(!path.parent().unwrap().exists());
        }
    }

    #[test]
    fn upgrading_config_and_older_backups_do_not_trigger_the_offer() {
        let _root = isolated_dir!(upgrading_config_and_older_backups_do_not_trigger_the_offer);
        let state_path = AppState::config_path();
        std::fs::write(&state_path, "{}").unwrap();
        assert!(AppState::load().tutorial_offer_seen);

        std::fs::remove_file(state_path).unwrap();
        let data_root = crate::paths::data_dir();
        std::fs::create_dir_all(data_root.join("notes")).unwrap();
        std::fs::write(data_root.join("notes/older-backup.json"), "{}").unwrap();
        assert!(AppState::load().tutorial_offer_seen);
    }

    #[test]
    fn tutorial_discards_practice_data_and_reuses_one_working_path() {
        let root = isolated_dir!(tutorial_discards_practice_data_and_reuses_one_working_path);
        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        app.open_tutorial(&ctx);
        assert_eq!(app.total_pages, 14);
        assert_eq!(app.outline.len(), 3);
        assert_eq!(app.outline[1].title, "Reading and study");
        assert_eq!(app.outline[1].children.len(), 8);
        assert_eq!(app.outline[1].children[2].page, Some(4));
        assert_eq!(app.outline[2].title, "More tools");
        assert_eq!(app.outline[2].children.len(), 5);
        let first = app.pdf_path.clone();
        let first_key = crate::docid::resolve_key(&first);
        assert_eq!(
            notes::read_trailing_doc_id(&first).as_deref(),
            Some(first_key.as_str())
        );
        assert_eq!(app.annotations[&4].len(), 1);
        assert_eq!(app.sketches[&5].strokes.len(), 2);
        let cards = flashcards::extract_flashcards_from_notes(&app.notes);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[1].back, "Wind and surface temperature.");
        assert_eq!(cards[1].alternatives.len(), 2);
        let clean_note = app.notes[&3].clone();
        assert!(clean_note.contains(r"$\Delta T = 32 - 24 = 8$"));
        let pdf = lopdf::Document::load(&first).unwrap();
        let pages = pdf.get_pages();
        let cover_links = pdf.get_page_annotations(pages[&1]).unwrap();
        assert_eq!(cover_links.len(), 14);
        assert!(cover_links.iter().any(|link| {
            link.get(b"A")
                .and_then(lopdf::Object::as_dict)
                .and_then(|action| action.get(b"URI"))
                .and_then(lopdf::Object::as_str)
                .is_ok_and(|url| {
                    url == b"https://github.com/EnricoDiMaria/lapis/blob/HEAD/docs/USER_GUIDE.md"
                })
        }));
        assert_eq!(pdf.get_page_annotations(pages[&14]).unwrap().len(), 2);
        check_pdf_with_qpdf(&first);
        assert!(app.app_state.find_entry(&first).is_none());
        assert!(crate::tutorial::PracticeSession::start().is_err());

        app.go_to_page(3, &ctx);
        app.current_note = "My own tutorial note".into();
        app.mark_study_changed();
        app.sync_local_checkpoint().unwrap();
        app.flush_session_state();
        app.add_or_update_bookmark(3, "My practice bookmark".into());
        let media = AudioDocIndex::media_dir_for_pdf(&first);
        std::fs::write(media.join("example.wav"), b"practice media").unwrap();
        let export = root.join("practice.md");
        app.finish_export_notes(export.clone());
        assert!(
            std::fs::read_to_string(&export)
                .unwrap()
                .contains("My own tutorial note")
        );
        assert!(AppState::load().find_entry(&first).is_none());
        let exported_pdf = root.join("practice.pdf");
        app.finish_export(exported_pdf.clone(), &ctx);
        assert!(app.complete_pdf_save(AfterPdfSave::Home, &ctx));
        let exported_path = app
            .export_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap()
            .unwrap();
        assert_eq!(exported_path, exported_pdf);
        check_pdf_with_qpdf(&exported_pdf);
        let dir = first.parent().unwrap();
        assert!(!dir.exists());
        assert!(export.is_file());

        // Remnants of an interrupted session must also be thrown away.
        std::fs::create_dir_all(&media).unwrap();
        std::fs::write(media.join("example.wav"), b"stale media").unwrap();
        std::fs::write(&first, b"interrupted tutorial PDF").unwrap();

        app.open_tutorial(&ctx);
        assert_eq!(app.pdf_path, first);
        assert_eq!(app.current_page, 1);
        assert_eq!(app.notes[&3], clean_note);
        assert!(app.user_bookmarks.is_empty());
        assert!(!media.join("example.wav").exists());
        check_pdf_with_qpdf(&first);

        let ordinary = root.join("Lapis Tutorial.pdf");
        notes::create_blank_study_notebook(&ordinary).unwrap();
        assert!(app.complete_pdf_save(AfterPdfSave::Open(ordinary.clone()), &ctx));
        assert!(!dir.exists());
        let ordinary_entry = AppState::load().find_entry(&ordinary).unwrap().clone();

        let numbered = dir.with_file_name("2").join("Lapis Tutorial (2).pdf");
        std::fs::create_dir_all(numbered.parent().unwrap()).unwrap();
        std::fs::copy(&ordinary, &numbered).unwrap();
        app.app_state.recent_files.push_front(RecentFileEntry {
            path: numbered.clone(),
            ..ordinary_entry
        });
        app.app_state.try_save().unwrap();
        let reloaded = AppState::load();
        assert_eq!(reloaded.recent_files.len(), 1);
        assert!(reloaded.find_entry(&ordinary).is_some());
        assert!(numbered.is_file());
    }
}
