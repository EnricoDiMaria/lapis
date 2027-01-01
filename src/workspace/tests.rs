use super::*;

#[cfg(test)]
mod fit_notes_layout_tests {
    use super::{Lapis, ZoomMode};

    #[test]
    fn divider_double_click_needs_no_adjustment_when_fitted() {
        assert!(!Lapis::notes_layout_needs_fit(
            ZoomMode::FitPage,
            350.0,
            350.0
        ));
        assert!(!Lapis::notes_layout_needs_fit(
            ZoomMode::FitPage,
            350.0,
            352.0
        ));
        assert!(Lapis::notes_layout_needs_fit(
            ZoomMode::FitPage,
            350.0,
            354.0
        ));
        assert!(Lapis::notes_layout_needs_fit(
            ZoomMode::FitPage,
            354.0,
            350.0
        ));
        assert!(Lapis::notes_layout_needs_fit(
            ZoomMode::Custom,
            350.0,
            350.0
        ));
        assert!(Lapis::notes_layout_needs_fit(
            ZoomMode::FitWidth,
            350.0,
            350.0
        ));
    }

    #[test]
    fn gives_unused_width_to_notes() {
        assert_eq!(
            Lapis::fitted_notes_width(1600.0, 802.0, 1.0, 1, 250.0, 1500.0),
            798.0
        );
    }

    #[test]
    fn preserves_minimum_notes_width() {
        assert_eq!(
            Lapis::fitted_notes_width(1200.0, 802.0, 2.0, 1, 250.0, 1100.0),
            250.0
        );
    }

    #[test]
    fn accounts_for_book_spine() {
        assert_eq!(
            Lapis::fitted_notes_width(1800.0, 802.0, 0.75, 2, 250.0, 1700.0),
            596.0
        );
    }
}

#[cfg(test)]
mod touch_pan_tests {
    use super::{SinglePageWheel, TouchPan, wheel_page_target};
    use eframe::egui::{Vec2, vec2};
    use std::collections::HashSet;

    /// A drag that has just started on the page, with the Cursor tool.
    fn dragging() -> TouchPan {
        let mut pan = TouchPan::default();
        pan.update(true, true, false, true);
        pan.update(true, false, false, true); // the frame after the touch landed
        pan
    }

    /// Feeds a drag of `frames` frames of `delta` each to the page turning, like the page view
    /// does, with the page scrolled to `offset` of `max_offset`; returns the pages turned.
    fn drag(pan: &mut TouchPan, delta: Vec2, frames: usize, offset: f32, max_offset: f32) -> i32 {
        let mut wheel = SinglePageWheel::default();
        let mut turned = 0;
        for frame in 0..frames {
            if let Some(d) = pan.flip_delta(delta) {
                let steps = wheel.update(1.0 + frame as f64 * 0.016, d, offset, max_offset);
                if steps != 0 {
                    turned += steps;
                    pan.page_turned();
                }
            }
        }
        turned
    }

    #[test]
    fn a_touch_on_the_page_starts_a_drag_and_lifting_ends_it() {
        let mut pan = TouchPan::default();
        assert!(!pan.active());
        pan.update(true, true, false, true);
        assert!(pan.active());
        pan.update(true, false, false, true); // still down, moving
        assert!(pan.active());
        pan.update(true, false, true, false); // lifted
        assert!(!pan.active());
        // A tap (touch and lift in the same frame) is no drag.
        pan.update(true, true, true, false);
        assert!(!pan.active());
        // A pen that vanished without a lift (the button is up) does not leave the page stuck.
        pan.update(true, true, false, true);
        pan.update(true, false, false, false);
        assert!(!pan.active());
    }

    #[test]
    fn the_jump_of_the_pointer_to_a_new_touch_is_not_a_movement_of_the_hand() {
        let mut pan = TouchPan::default();
        // The frame the touch lands: the pointer came from far away.
        pan.update(true, true, false, true);
        assert!(pan.active());
        assert_eq!(pan.pan(vec2(400.0, -300.0)), Vec2::ZERO);
        assert_eq!(pan.flip_delta(vec2(0.0, 300.0)), None);
        // From the next frame on, it follows the hand.
        pan.update(true, false, false, true);
        assert_eq!(pan.pan(vec2(4.0, -3.0)), vec2(4.0, -3.0));
        assert_eq!(pan.flip_delta(vec2(0.0, 3.0)), Some(3.0));
    }

    #[test]
    fn a_mouse_never_drags_the_page() {
        // A mouse has no touch: the primary button is down, but nothing started.
        let mut pan = TouchPan::default();
        pan.update(true, false, false, true);
        pan.update(true, false, false, true);
        assert!(!pan.active());
        assert_eq!(pan.pan(vec2(5.0, 5.0)), Vec2::ZERO);
        assert_eq!(pan.flip_delta(vec2(0.0, 5.0)), None);
    }

    #[test]
    fn only_the_cursor_tool_and_the_setting_allow_it() {
        let mut pan = dragging();
        // Another tool, the setting off, or a slideshow: not allowed, and a drag in progress ends.
        pan.update(false, false, false, true);
        assert!(!pan.active());
        pan.update(false, true, false, true);
        assert!(!pan.active(), "a touch while not allowed does nothing");
        // Allowed again, but a drag has to start with a new touch.
        pan.update(true, false, false, true);
        assert!(!pan.active());
    }

    #[test]
    fn the_page_follows_the_pen_exactly() {
        let pan = dragging();
        assert_eq!(pan.pan(vec2(3.0, -7.5)), vec2(3.0, -7.5));
        assert_eq!(TouchPan::default().pan(vec2(3.0, -7.5)), Vec2::ZERO);
    }

    #[test]
    fn pulling_down_from_the_top_turns_to_the_previous_page_once_per_drag() {
        let mut pan = dragging();
        // A fitted page (nothing to scroll): 120 px of dragging down would be 2 turns with a
        // wheel, but one drag turns one page.
        let turned = drag(&mut pan, vec2(0.0, 6.0), 20, 0.0, 0.0);
        assert_eq!(turned, -1);
        assert_eq!(wheel_page_target(5, 10, &HashSet::new(), turned), 4);
        // Lifting the pen and dragging again turns once more.
        pan.update(true, false, true, false);
        pan.update(true, true, false, true);
        pan.update(true, false, false, true); // the frame after the touch landed
        assert_eq!(drag(&mut pan, vec2(0.0, 6.0), 20, 0.0, 0.0), -1);
    }

    #[test]
    fn pulling_up_from_the_bottom_turns_to_the_next_page() {
        let mut pan = dragging();
        let turned = drag(&mut pan, vec2(0.0, -6.0), 20, 300.0, 300.0);
        assert_eq!(turned, 1);
        assert_eq!(wheel_page_target(5, 10, &HashSet::new(), turned), 6);
    }

    #[test]
    fn a_zoomed_page_is_scrolled_before_it_turns() {
        // In the middle of a tall page the drag only scrolls: nothing is turned.
        let mut pan = dragging();
        assert_eq!(drag(&mut pan, vec2(0.0, 6.0), 20, 150.0, 300.0), 0);
        assert_eq!(drag(&mut pan, vec2(0.0, -6.0), 20, 150.0, 300.0), 0);
        // Dragging towards the content at the top (the page moves up) turns nothing either.
        assert_eq!(drag(&mut pan, vec2(0.0, -6.0), 20, 0.0, 300.0), 0);
    }

    #[test]
    fn a_short_pull_or_a_sideways_drag_does_not_turn_the_page() {
        let mut pan = dragging();
        assert_eq!(drag(&mut pan, vec2(0.0, 6.0), 5, 0.0, 0.0), 0, "30 px is not enough");
        assert_eq!(dragging().flip_delta(vec2(10.0, 3.0)), None, "mostly sideways");
        assert_eq!(dragging().flip_delta(vec2(3.0, 10.0)), Some(10.0));
        let mut pan = dragging();
        assert_eq!(drag(&mut pan, vec2(12.0, 5.0), 40, 0.0, 0.0), 0, "panning a zoomed page sideways");
    }
}

#[cfg(test)]
mod single_page_wheel_tests {
    use super::{SinglePageWheel, wheel_page_target};
    use std::collections::HashSet;

    #[test]
    fn turns_only_at_the_requested_edge() {
        let mut wheel = SinglePageWheel::default();
        assert_eq!(wheel.update(1.0, -96.0, 20.0, 100.0), 0);
        assert_eq!(wheel.update(1.1, 96.0, 100.0, 100.0), 0);
        assert_eq!(wheel.update(1.2, -96.0, 100.0, 100.0), 2);
        assert_eq!(wheel.update(1.21, 48.0, 0.0, 100.0), -1);
    }

    #[test]
    fn preserves_remainder_without_a_cooldown() {
        let mut wheel = SinglePageWheel::default();
        assert_eq!(wheel.update(1.0, -120.0, 0.0, 0.0), 2);
        assert_eq!(wheel.update(1.01, -24.0, 0.0, 0.0), 1);
        assert_eq!(wheel.update(1.02, -48.0, 0.0, 0.0), 1);
    }

    #[test]
    fn small_trackpad_events_accumulate_like_one_large_event() {
        let mut wheel = SinglePageWheel::default();
        let turns: i32 = (0..24)
            .map(|i| wheel.update(1.0 + f64::from(i) * 0.01, -8.0, 0.0, 0.0))
            .sum();
        assert_eq!(turns, 4);
        let mut wheel = SinglePageWheel::default();
        assert_eq!(wheel.update(1.0, -192.0, 0.0, 0.0), turns);
    }

    #[test]
    fn idle_and_reversal_discard_partial_distance() {
        let mut wheel = SinglePageWheel::default();
        assert_eq!(wheel.update(1.0, -30.0, 0.0, 0.0), 0);
        assert_eq!(wheel.update(1.4, -30.0, 0.0, 0.0), 0);
        assert_eq!(wheel.update(1.41, 30.0, 0.0, 0.0), 0);
        assert_eq!(wheel.update(1.42, 18.0, 0.0, 0.0), -1);
    }

    #[test]
    fn skips_hidden_pages_and_stops_at_document_boundaries() {
        let hidden = HashSet::from([3, 5, 9]);
        assert_eq!(wheel_page_target(2, 9, &hidden, 3), 7);
        assert_eq!(wheel_page_target(7, 9, &hidden, -3), 2);
        assert_eq!(wheel_page_target(7, 9, &hidden, 100), 8);
        assert_eq!(wheel_page_target(2, 9, &hidden, -100), 1);
        assert_eq!(wheel_page_target(8, 9, &hidden, 1), 8);
    }
}

#[cfg(test)]
mod release_correctness_tests {
    use super::*;
    use crate::docid;
    use crate::test_support::isolated_dir;
    use crate::workspace::audio_session::replace_asr_channel;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn invalid_candidate_keeps_active_document_until_successful_switch() {
        let root = isolated_dir!(invalid_candidate_keeps_active_document_until_successful_switch);
        let first = root.join("first.pdf");
        let second = root.join("second.pdf");
        let invalid = root.join("invalid.pdf");
        notes::create_blank_study_notebook(&first).unwrap();
        notes::create_blank_study_notebook(&second).unwrap();
        std::fs::write(&invalid, b"not a PDF").unwrap();

        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        assert!(app.open_pdf(first.clone(), &ctx));
        app.current_note = "Only in the first document".into();
        app.sync_local_checkpoint().unwrap();
        let (old_tx, old_cancel) = app.new_asr_job();

        assert!(!app.open_pdf(invalid.clone(), &ctx));
        assert_eq!(app.pdf_path, first);
        assert_eq!(app.current_note, "Only in the first document");
        assert!(!old_cancel.load(Ordering::Relaxed));
        assert!(matches!(
            doc_lock::acquire(&first),
            Err(doc_lock::LockError::Busy)
        ));
        assert!(doc_lock::acquire(&invalid).is_ok());

        old_tx.send(audio::AsrJobResult::Cancelled).unwrap();
        assert!(app.open_pdf(second.clone(), &ctx));
        assert_eq!(app.pdf_path, second);
        assert!(app.current_note.is_empty());
        assert!(old_cancel.load(Ordering::Relaxed));
        assert!(old_tx.send(audio::AsrJobResult::Cancelled).is_err());
        assert!(app.asr_rx.try_recv().is_err());
        assert!(doc_lock::acquire(&first).is_ok());
        assert!(matches!(
            doc_lock::acquire(&second),
            Err(doc_lock::LockError::Busy)
        ));
        assert_eq!(
            notes::load_doc_data(&first).notes[&1],
            "Only in the first document"
        );
    }

    #[test]
    fn failed_audio_index_write_keeps_document_open_until_retry() {
        let root = isolated_dir!(failed_audio_index_write_keeps_document_open_until_retry);
        let pdf = root.join("lecture.pdf");
        notes::create_blank_study_notebook(&pdf).unwrap();
        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        assert!(app.open_pdf(pdf.clone(), &ctx));

        let media_dir = AudioDocIndex::media_dir_for_pdf(&pdf);
        let index = media_dir.join("audio_index.json");
        app.audio_index.lecture_title = "Saved title".into();
        app.persist_audio_index().unwrap();
        let before = std::fs::read(&index).unwrap();
        let blocked = media_dir.join(format!("audio_index.json.{}.tmp", std::process::id()));
        std::fs::create_dir(&blocked).unwrap();

        app.audio_index.lecture_title = "Pending title".into();
        assert!(app.persist_audio_index().is_err());
        assert!(!app.complete_pdf_save(AfterPdfSave::Home, &ctx));
        assert!(app.audio_index_pending);
        assert_eq!(app.pdf_path, pdf);
        assert_eq!(std::fs::read(&index).unwrap(), before);
        assert!(matches!(
            doc_lock::acquire(&pdf),
            Err(doc_lock::LockError::Busy)
        ));

        std::fs::remove_dir(&blocked).unwrap();
        assert!(app.complete_pdf_save(AfterPdfSave::Home, &ctx));
        assert!(!app.has_pdf());
        assert!(doc_lock::acquire(&pdf).is_ok());
        assert_eq!(AudioDocIndex::load(&pdf).lecture_title, "Pending title");
    }

    #[test]
    fn late_image_jobs_cannot_cross_document_or_page_changes() {
        let root = isolated_dir!(late_image_jobs_cannot_cross_document_or_page_changes);
        let first = root.join("first.pdf");
        let second = root.join("second.pdf");
        notes::create_blank_study_notebook(&first).unwrap();
        notes::create_blank_study_notebook(&second).unwrap();
        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        assert!(app.open_pdf(first, &ctx));
        let target = ShotTarget::Note { page: 1, cursor: 0 };
        let switched = app.shots.pending_for_test(target.clone());
        assert!(app.open_pdf(second.clone(), &ctx));
        assert!(switched.send(ShotRead::default()).is_err());
        let reopened = app.shots.pending_for_test(target.clone());
        assert!(app.open_pdf(second, &ctx));
        assert!(reopened.send(ShotRead::default()).is_err());

        app.insert_blank_page_after(1, notes::BlankPageStyle::Blank, &ctx);
        assert_eq!(app.total_pages, 2);
        app.push_undo_snapshot(1);
        app.selected_textbox = Some(0);
        let moved = app.shots.pending_for_test(target.clone());
        app.reorder_pdf_page(1, 2, &ctx);
        assert_eq!(app.current_page, 1);
        assert!(app.undo_stack.is_empty());
        assert!(app.selected_textbox.is_none());
        assert!(moved.send(ShotRead::default()).is_err());
        let closed = app.shots.pending_for_test(target);
        assert!(app.complete_pdf_save(AfterPdfSave::Home, &ctx));
        assert!(closed.send(ShotRead::default()).is_err());
    }

    #[test]
    fn deleting_a_custom_page_with_only_a_sketch_or_memo_requires_confirmation() {
        let root =
            isolated_dir!(deleting_a_custom_page_with_only_a_sketch_or_memo_requires_confirmation);
        let pdf = root.join("study.pdf");
        notes::create_blank_study_notebook(&pdf).unwrap();
        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        assert!(app.open_pdf(pdf, &ctx));
        app.insert_blank_page_after(1, notes::BlankPageStyle::Blank, &ctx);
        assert!(app.is_disposable_blank_page(2));

        let mut sketch = notes::SketchPage::new(notes::BlankPageStyle::Blank);
        sketch.strokes.push(annotations::PageAnnotation {
            kind: annotations::AnnotationKind::Freehand,
            color: [0, 0, 0],
            points: vec![(10.0, 20.0), (20.0, 30.0)],
            text: String::new(),
            font_size: 18.0,
            bold: false,
            italic: false,
            stroke_width: 2.5,
            widths: Vec::new(),
            native_source: None,
        });
        app.sketches.insert(2, sketch);
        app.request_delete_page(2, &ctx);
        assert_eq!(app.pending_delete_page, Some(2));
        assert_eq!(app.total_pages, 2);

        app.pending_delete_page = None;
        app.sketches.clear();
        app.audio_index.page_memos.insert(
            2,
            vec![audio::VoiceMemoEntry {
                id: "memo".into(),
                filename: "memo.wav".into(),
                duration_ms: 100,
                transcript: None,
                title: None,
            }],
        );
        app.request_delete_page(2, &ctx);
        assert_eq!(app.pending_delete_page, Some(2));
        assert_eq!(app.total_pages, 2);
    }

    #[test]
    fn failed_media_updates_preserve_the_recording_and_published_index() {
        let root = isolated_dir!(failed_media_updates_preserve_the_recording_and_published_index);
        let pdf = root.join("lecture.pdf");
        notes::create_blank_study_notebook(&pdf).unwrap();
        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        assert!(app.open_pdf(pdf.clone(), &ctx));
        let dir = AudioDocIndex::media_dir_for_pdf(&pdf);
        let lecture = dir.join("original.wav");
        let mut wav = hound::WavWriter::create(
            &lecture,
            hound::WavSpec {
                channels: 1,
                sample_rate: 16000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for sample in 0..64_000 {
            let voice = !(11_200..52_800).contains(&sample);
            wav.write_sample(if voice { 1000i16 } else { 0 }).unwrap();
        }
        wav.finalize().unwrap();
        app.audio_index.lecture_wav = Some("original.wav".into());
        app.audio_index.lecture_duration_ms = 4_000;
        app.audio_index.timeline = vec![(0, 1)];
        app.audio_index.segments = vec![audio::TranscriptSegment {
            start_ms: 0,
            end_ms: 150,
            page: 1,
            text: "Existing transcript".into(),
        }];
        app.audio_index.page_memos.insert(
            1,
            vec![audio::VoiceMemoEntry {
                id: "memo".into(),
                filename: "original.wav".into(),
                duration_ms: 4_000,
                transcript: Some("Existing memo".into()),
                title: None,
            }],
        );
        app.persist_audio_index().unwrap();
        let original = std::fs::read(&lecture).unwrap();
        let index_path = dir.join("audio_index.json");
        let before = std::fs::read(&index_path).unwrap();

        app.finish_import_lecture_media(root.join("no-input.wav"), &dir);
        assert_eq!(std::fs::read(&lecture).unwrap(), original);
        assert_eq!(std::fs::read(&index_path).unwrap(), before);
        let blocked = dir.join(format!("audio_index.json.{}.tmp", std::process::id()));
        std::fs::create_dir(&blocked).unwrap();
        let replacement = dir.join("candidate.wav");
        std::fs::copy(&lecture, &replacement).unwrap();
        assert!(
            app.install_imported_lecture(&dir, &replacement, 4_000)
                .is_err()
        );
        app.trim_start_ms = 0;
        app.trim_end_ms = 100;
        app.apply_audio_trim(&lecture);
        app.remove_lecture_silence(&dir, &lecture);
        assert!(app.delete_memo_recording(&dir, 1, 0).is_err());
        assert_eq!(std::fs::read(&lecture).unwrap(), original);
        assert_eq!(std::fs::read(&index_path).unwrap(), before);
        assert_eq!(app.audio_index.segments[0].text, "Existing transcript");
        assert_eq!(
            app.audio_index.page_memos[&1][0].transcript.as_deref(),
            Some("Existing memo")
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4);

        std::fs::remove_dir(&blocked).unwrap();
        app.install_imported_lecture(&dir, &replacement, 4_000)
            .unwrap();
        assert!(lecture.exists(), "the memo still references this WAV");
        app.delete_memo_recording(&dir, 1, 0).unwrap();
        assert!(!lecture.exists());
        assert_eq!(
            AudioDocIndex::load(&pdf).lecture_wav.as_deref(),
            Some("candidate.wav")
        );
    }

    #[test]
    fn retired_transcription_cannot_reach_the_next_job() {
        let (old_tx, mut rx) = channel();
        let old_cancel = Arc::new(AtomicBool::new(false));
        let mut cancel = old_cancel.clone();
        assert!(old_tx.send(audio::AsrJobResult::Cancelled).is_ok());
        let new_tx = replace_asr_channel(&mut rx, &mut cancel);
        assert!(old_cancel.load(Ordering::Relaxed));
        assert!(!cancel.load(Ordering::Relaxed));
        assert!(old_tx.send(audio::AsrJobResult::Cancelled).is_err());
        assert!(rx.try_recv().is_err());
        assert!(
            new_tx
                .send(audio::AsrJobResult::Error("new job".into()))
                .is_ok()
        );
        assert!(matches!(rx.try_recv(), Ok(audio::AsrJobResult::Error(s)) if s == "new job"));
        let _third = replace_asr_channel(&mut rx, &mut cancel);
        assert!(new_tx.send(audio::AsrJobResult::Cancelled).is_err());
    }

    #[test]
    fn import_refreshes_the_locked_note_page_not_the_pdf_page() {
        let mut notes = HashMap::from([(1, "old one".to_owned()), (2, "old two".to_owned())]);
        let editor = merge_imported_notes(&mut notes, [(1, "new one".to_owned())], 2);
        assert_eq!(editor, "old two");
        assert_eq!(notes.get(&1).unwrap(), "new one");
        let editor = merge_imported_notes(&mut notes, [(2, "new two".to_owned())], 2);
        assert_eq!(editor, "new two");
    }

    #[test]
    fn sketch_or_memo_is_study_content() {
        let mut sketch = notes::SketchPage::new(notes::BlankPageStyle::Blank);
        assert!(!has_extra_study_content(Some(&sketch), None));
        sketch.strokes.push(annotations::PageAnnotation {
            kind: annotations::AnnotationKind::Freehand,
            color: [0, 0, 0],
            points: vec![(1.0, 1.0), (4.0, 4.0)],
            text: String::new(),
            font_size: 18.0,
            bold: false,
            italic: false,
            stroke_width: 2.5,
            widths: Vec::new(),
            native_source: None,
        });
        assert!(has_extra_study_content(Some(&sketch), None));
        let memos = vec![audio::VoiceMemoEntry {
            id: "Memo #1".into(),
            filename: "memo.wav".into(),
            duration_ms: 100,
            transcript: None,
            title: None,
        }];
        assert!(has_extra_study_content(None, Some(&memos)));
        assert!(!has_extra_study_content(None, None));
    }

    #[test]
    fn notes_dot_includes_sketches_and_respects_locked_editor() {
        let notes = HashMap::from([(1, "saved text".to_owned())]);
        let mut sketches =
            HashMap::from([(2, notes::SketchPage::new(notes::BlankPageStyle::Blank))]);
        assert!(!page_has_notes_or_sketch(
            2,
            1,
            "editing page one",
            &notes,
            &sketches
        ));
        assert!(page_has_notes_or_sketch(
            1,
            1,
            "editing page one",
            &notes,
            &sketches
        ));
        assert!(!page_has_notes_or_sketch(1, 1, " ", &notes, &sketches));
        assert!(page_has_notes_or_sketch(1, 2, "", &notes, &sketches));
        sketches
            .get_mut(&2)
            .unwrap()
            .strokes
            .push(annotations::PageAnnotation {
                kind: annotations::AnnotationKind::Freehand,
                color: [0, 0, 0],
                points: vec![(1.0, 1.0), (4.0, 4.0)],
                text: String::new(),
                font_size: 18.0,
                bold: false,
                italic: false,
                stroke_width: 2.5,
                widths: Vec::new(),
                native_source: None,
            });
        assert!(page_has_notes_or_sketch(2, 1, "", &notes, &sketches));
    }

    #[test]
    fn opening_rejects_bad_or_empty_pdf_but_accepts_valid_pdf() {
        use lopdf::{Object, dictionary};
        let dir = std::env::temp_dir().join(format!("lapis-open-test-{}", docid::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.pdf");
        assert!(inspect_pdf(&path).is_err());
        std::fs::write(&path, b"not a PDF").unwrap();
        assert!(inspect_pdf(&path).is_err());
        for count in [0, 1] {
            let mut doc = lopdf::Document::with_version("1.5");
            let pages = doc.new_object_id();
            let mut kids = Vec::new();
            if count == 1 {
                let page = doc.add_object(dictionary! {
                    "Type" => "Page", "Parent" => Object::Reference(pages),
                    "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                    "Resources" => dictionary! {},
                });
                kids.push(Object::Reference(page));
            }
            doc.objects.insert(
                pages,
                Object::Dictionary(dictionary! {
                    "Type" => "Pages", "Kids" => kids, "Count" => Object::Integer(count),
                }),
            );
            let root = doc.add_object(
                dictionary! { "Type" => "Catalog", "Pages" => Object::Reference(pages) },
            );
            doc.trailer.set("Root", root);
            doc.save(&path).unwrap();
            let result = inspect_pdf(&path);
            if count == 0 {
                assert!(result.is_err());
            } else {
                assert_eq!(result.unwrap().0, 1);
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
#[ignore = "manual benchmark using a dense document"]
fn workspace_performance_fixture() {
    use crate::test_support::isolated_dir;
    use std::hint::black_box;
    use std::time::Instant;

    let root = isolated_dir!(workspace_performance_fixture);
    let pdf = root.join("workspace.pdf");
    notes::tests::write_save_fixture_pdf(&pdf, 420, 1500, true);
    let mut data = notes::DocData::default();
    let mut stroke = notes::tests::sample_textbox(
        "",
        (0..40)
            .map(|i| (0.05 + 0.02 * i as f32, 0.4 + 0.01 * (i % 5) as f32))
            .collect(),
    );
    stroke.kind = AnnotationKind::Freehand;
    for page in 1..=420 {
        data.notes.insert(page, "Example study notes.\n".repeat(48));
        data.annotations.insert(page, vec![stroke.clone(); 20]);
        if page % 7 == 1 {
            let mut sketch = notes::SketchPage::new(notes::BlankPageStyle::Grid);
            sketch.strokes.push(stroke.clone());
            data.sketches.insert(page, sketch);
        }
    }
    notes::save_doc_data(
        &pdf,
        &data.notes,
        &data.annotations,
        data.blank_pages,
        &data.sketches,
    )
    .unwrap();

    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(pdf.clone()),
    );
    app.sync_local_checkpoint().unwrap();
    fn timed(label: &str, work: impl FnOnce()) {
        let start = Instant::now();
        work();
        println!(
            "workspace,{label},{:.6}",
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
    timed("120 idle checkpoint checks", || {
        for _ in 0..120 {
            black_box(&mut app).checkpoint_after_frame(black_box(&ctx));
        }
    });
    timed("30 reading position updates and flush", || {
        for page in 2..=31 {
            app.current_page = page;
            app.save_session_state();
        }
        app.flush_session_state();
    });
    assert_eq!(AppState::load().find_entry(&pdf).unwrap().last_page, 31);
    let search_started = Instant::now();
    timed("first PDF search index request", || {
        app.ensure_pdf_search_index(&ctx)
    });
    app.pdf_search_index.wait_for_result();
    println!(
        "workspace,first PDF search index ready,{:.6}",
        search_started.elapsed().as_secs_f64() * 1000.0
    );
}

#[test]
fn checkpoint_tracks_completed_edits_and_retries_a_failed_write() {
    use crate::test_support::isolated_dir;
    use std::time::{Duration, Instant};

    let root = isolated_dir!(checkpoint_tracks_completed_edits_and_retries_a_failed_write);
    let pdf = root.join("checkpoint.pdf");
    notes::create_blank_study_notebook(&pdf).unwrap();
    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(pdf.clone()),
    );
    app.current_note = "Before the failed write".into();
    app.checkpoint_after_frame(&ctx);
    assert!(!app.has_uncheckpointed_edits());

    let backup = notes::get_backup_path(&pdf);
    let blocked = backup.with_extension("json.tmp");
    std::fs::create_dir(&blocked).unwrap();
    app.current_note = "Edited before leaving this note".into();
    app.checkpoint_after_frame(&ctx);
    assert!(app.checkpoint_failed_at.is_some());
    assert!(app.has_uncheckpointed_edits());
    assert_eq!(
        notes::load_doc_data(&pdf).notes[&1],
        "Before the failed write"
    );

    std::fs::remove_dir(&blocked).unwrap();
    app.checkpoint_failed_at = Some(Instant::now() - Duration::from_secs(3));
    app.checkpoint_after_frame(&ctx);
    assert!(!app.has_uncheckpointed_edits());
    assert_eq!(
        notes::load_doc_data(&pdf).notes[&1],
        "Edited before leaving this note"
    );

    app.push_undo_snapshot(1);
    let stroke = notes::tests::sample_textbox("Annotation", vec![(0.1, 0.1), (0.3, 0.3)]);
    app.annotations.insert(1, vec![stroke]);
    app.mark_study_changed();
    app.checkpoint_after_frame(&ctx);
    assert_eq!(notes::load_doc_data(&pdf).annotations[&1].len(), 1);
    app.undo_annotation(1);
    assert!(!app.has_uncheckpointed_edits());
    assert!(notes::load_doc_data(&pdf).annotations.is_empty());
}

#[test]
fn reading_position_updates_coalesce_and_flush_before_document_switch() {
    use crate::test_support::isolated_dir;

    let root = isolated_dir!(reading_position_updates_coalesce_and_flush_before_document_switch);
    let first = root.join("first.pdf");
    let second = root.join("second.pdf");
    notes::tests::write_save_fixture_pdf(&first, 8, 0, false);
    notes::create_blank_study_notebook(&second).unwrap();
    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(first.clone()),
    );
    assert!(app.session_save_due.is_none());

    for page in 2..=7 {
        app.go_to_page(page, &ctx);
    }
    assert_eq!(AppState::load().find_entry(&first).unwrap().last_page, 1);
    assert_eq!(app.app_state.find_entry(&first).unwrap().last_page, 7);
    assert!(app.session_save_due.is_some());
    assert!(app.open_pdf(second.clone(), &ctx));
    let state = AppState::load();
    assert_eq!(state.find_entry(&first).unwrap().last_page, 7);
    assert_eq!(
        state.recent_files.front().unwrap().path,
        dunce::canonicalize(&second).unwrap()
    );
    assert!(app.session_save_due.is_none());
    app.save_session_state();
    assert!(app.session_save_due.is_none());
}

#[test]
fn leaving_waits_for_edits_made_after_the_pdf_snapshot() {
    use crate::test_support::isolated_dir;
    use std::time::{Duration, Instant};

    let root = isolated_dir!(leaving_waits_for_edits_made_after_the_pdf_snapshot);
    let pdf = root.join("leave.pdf");
    notes::create_blank_study_notebook(&pdf).unwrap();
    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(pdf.clone()),
    );
    let service = |app: &mut Lapis| {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.service_pdf_save(ui);
        });
        output.textures_delta.clear();
    };

    // Both real MuPDF workers must have opened the file before the first save.
    app.viewer.render_first_page_for_test();
    app.current_note = "First snapshot".into();
    app.request_pdf_save(AfterPdfSave::Home, &ctx);
    service(&mut app);
    assert!(app.pdf_save_job.is_some());
    app.current_note = "Edited while the PDF was saving".into();
    app.checkpoint_after_frame(&ctx);

    let deadline = Instant::now() + Duration::from_secs(10);
    while app.has_pdf() && app.pdf_save_failure.is_none() && Instant::now() < deadline {
        service(&mut app);
        std::thread::sleep(Duration::from_millis(5));
    }
    if let Some(failure) = &app.pdf_save_failure {
        panic!("Saving before leaving failed: {}", failure.message);
    }
    assert!(
        !app.has_pdf(),
        "The newest snapshot must be committed before leaving"
    );
    std::fs::remove_file(notes::get_backup_path(&pdf)).unwrap();
    assert_eq!(
        notes::load_doc_data(&pdf).notes[&1],
        "Edited while the PDF was saving"
    );
}

#[test]
fn pdf_controls_and_focused_sketch_history_use_their_own_pages() {
    use crate::test_support::isolated_dir;

    let root = isolated_dir!(pdf_controls_and_focused_sketch_history_use_their_own_pages);
    let pdf = root.join("history.pdf");
    notes::tests::write_save_fixture_pdf(&pdf, 3, 0, false);
    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(pdf),
    );
    app.note_page = 1;
    app.lock_note_page = true;
    app.show_notes = true;
    app.note_mode = NoteMode::Sketch;
    app.go_to_page(2, &ctx);
    assert_eq!(app.current_page, 2);
    assert_eq!(app.note_page, 1);

    let annotation = notes::tests::sample_textbox("PDF annotation", vec![(0.1, 0.1), (0.3, 0.3)]);
    app.push_undo_snapshot(2);
    app.annotations.insert(2, vec![annotation.clone()]);
    let sketch = app.sketches.entry(1).or_default();
    sketch.strokes.push(annotation);
    app.sketch.seed_undo_for_test(1);

    app.apply_history_shortcut(false);
    assert!(app.sketches[&1].strokes.is_empty());
    assert!(app.can_undo_annotation(2));
    assert_eq!(app.annotations[&2].len(), 1);
    app.apply_history_shortcut(true);
    assert_eq!(app.sketches[&1].strokes.len(), 1);

    app.undo_annotation(2);
    assert!(!app.annotations.contains_key(&2));
    assert_eq!(app.sketches[&1].strokes.len(), 1);
    assert!(!app.can_undo_annotation(2));
    assert!(app.can_redo_annotation(2));
    app.redo_annotation(2);

    app.sketch.seed_undo_for_test(1);
    app.lock_note_page = false;
    app.go_to_page(3, &ctx);
    app.apply_history_shortcut(false);
    assert_eq!(app.sketches[&1].strokes.len(), 1);
    assert_eq!(app.annotations[&2].len(), 1);
}

#[test]
fn note_editors_keep_history_on_their_page_and_document() {
    use crate::test_support::isolated_dir;

    let root = isolated_dir!(note_editors_keep_history_on_their_page_and_document);
    let first = root.join("two-pages.pdf");
    let second = root.join("other.pdf");
    notes::tests::write_save_fixture_pdf(&first, 2, 0, false);
    notes::create_blank_study_notebook(&second).unwrap();
    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(first),
    );
    let page_one = app.note_editor_id();
    app.go_to_page(2, &ctx);
    assert_ne!(app.note_editor_id(), page_one);
    app.go_to_page(1, &ctx);
    assert_eq!(app.note_editor_id(), page_one);
    assert!(app.open_pdf(second, &ctx));
    assert_ne!(app.note_editor_id(), page_one);
}

#[test]
fn undo_in_a_focused_markdown_editor_leaves_pdf_history_alone() {
    use crate::test_support::isolated_dir;

    let root = isolated_dir!(undo_in_a_focused_markdown_editor_leaves_pdf_history_alone);
    let pdf = root.join("editor.pdf");
    notes::create_blank_study_notebook(&pdf).unwrap();
    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(pdf),
    );
    app.show_notes = true;
    app.note_mode = NoteMode::Edit;
    app.focus_note_editor = true;
    app.push_undo_snapshot(1);
    app.annotations.insert(
        1,
        vec![notes::tests::sample_textbox(
            "PDF",
            vec![(0.1, 0.1), (0.4, 0.2)],
        )],
    );

    let mut frame = eframe::Frame::_new_kittest();
    let mut draw = |app: &mut Lapis, events| {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 720.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        output.textures_delta.clear();
    };
    draw(&mut app, vec![]);
    assert!(ctx.memory(|m| m.has_focus(app.note_editor_id())));
    draw(&mut app, vec![egui::Event::Text("Typed note".into())]);
    assert_eq!(app.current_note, "Typed note");

    let modifiers = egui::Modifiers::COMMAND | egui::Modifiers::CTRL;
    draw(
        &mut app,
        vec![
            egui::Event::ModifiersChanged(modifiers),
            egui::Event::Key {
                key: egui::Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            },
        ],
    );
    assert!(app.current_note.is_empty());
    assert!(app.can_undo_annotation(1));
    assert_eq!(app.annotations[&1].len(), 1);
}

#[test]
fn slideshow_divider_fit_updates_only_the_presentation_panel_and_keeps_reading_zoom() {
    use crate::test_support::isolated_dir;

    let root = isolated_dir!(
        slideshow_divider_fit_updates_only_the_presentation_panel_and_keeps_reading_zoom
    );
    let pdf = root.join("presentation.pdf");
    notes::create_blank_study_notebook(&pdf).unwrap();
    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(pdf),
    );
    app.view_mode = ViewMode::SlideshowWithNotes;
    app.zoom_mode = ZoomMode::Custom;
    app.zoom_scale = 1.5;
    app.panel_sizes.right = Some(280.0);
    app.page_dims = (960, 540);
    app.current_note = "Speaker notes".into();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 600.0));
    let mut frame = eframe::Frame::_new_kittest();
    let mut draw = |app: &mut Lapis, time, events| {
        let mut panel_rect = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| {
                let panel_id = ui
                    .scope_id()
                    .with_salt(egui::IdSalt::new("slideshow_notes_panel"));
                eframe::App::ui(app, ui, &mut frame);
                panel_rect = egui::PanelState::load(&ctx, panel_id).unwrap().outer_rect;
            },
        );
        out.textures_delta.clear();
        panel_rect
    };
    let start = draw(&mut app, 0.0, vec![]);
    let pos = egui::pos2(start.left(), start.center().y);
    for (i, pressed) in [true, false, true, false].into_iter().enumerate() {
        draw(
            &mut app,
            0.05 * (i + 1) as f64,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    let fitted = draw(&mut app, 0.25, vec![]);
    assert!(fitted.width() > start.width());
    assert!(app.panel_sizes.slideshow.unwrap() > 300.0);
    assert_eq!(app.panel_sizes.right, Some(280.0));
    assert_eq!(app.zoom_mode, ZoomMode::Custom);
    assert_eq!(app.zoom_scale, 1.5);
}

#[test]
fn browser_image_pastes_once_per_gesture_in_notes_and_on_the_pdf() {
    use crate::test_support::isolated_dir;

    let dir = isolated_dir!(browser_image_pastes_once_per_gesture_in_notes_and_on_the_pdf);
    let pdf = dir.join("browser-paste.pdf");
    notes::create_blank_study_notebook(&pdf).unwrap();
    let ctx = egui::Context::default();
    let mut app = Lapis::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Some(pdf),
    );
    app.show_notes = true;
    app.view_mode = ViewMode::Continuous;
    app.current_note = "a selected word".into();
    let mut state = egui::text_edit::TextEditState::default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(2),
            egui::text::CCursor::new(10),
        )));
    state.store(&ctx, app.note_editor_id());
    app.canvas_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 500.0));
    let image = Arc::new(egui::ColorImage::filled([10, 10], egui::Color32::RED));
    let release = egui::Event::Key {
        key: egui::Key::V,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    let paste = [
        egui::Event::Paste("https://example.com/image.webp".into()),
        egui::Event::PasteImage(image),
    ];
    let draw = |app: &mut Lapis, note: bool, events: Vec<egui::Event>| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |_| {
                let id = app.note_editor_id();
                ctx.memory_mut(|m| {
                    if note {
                        m.request_focus(id);
                    } else {
                        m.surrender_focus(id);
                    }
                });
                app.process_screenshots(&ctx, false);
            },
        );
        output.textures_delta.clear();
    };
    for _ in 0..2 {
        draw(&mut app, true, paste.to_vec());
        draw(&mut app, true, vec![release.clone()]);
    }
    assert_eq!(app.current_note.matches("![image]").count(), 2);
    assert!(!app.current_note.contains("selected"));
    assert!(!app.current_note.contains("https://example.com"));

    let mut canvas_paste = vec![egui::Event::PointerMoved(egui::pos2(200.0, 200.0))];
    canvas_paste.extend_from_slice(&paste);
    draw(&mut app, false, canvas_paste);
    draw(&mut app, false, vec![release]);
    assert_eq!(app.annotations[&1].len(), 1);

    // Some browsers publish a description as plain text alongside image MIME types.
    let web_image = || {
        Some(screenshots::Shot {
            width: 2,
            height: 2,
            rgba: vec![255; 16],
        })
    };
    let description = egui::Event::Paste("Web image description\nhttps://example.com/".into());
    app.shots.clipboard_for_test.push_back(web_image());
    draw(&mut app, false, vec![description.clone()]);
    draw(&mut app, false, vec![]);
    assert_eq!(app.annotations[&1].len(), 2);

    app.shots.clipboard_for_test.push_back(web_image());
    draw(&mut app, true, vec![description]);
    draw(&mut app, true, vec![]);
    assert_eq!(app.current_note.matches("![image]").count(), 3);
    assert!(!app.current_note.contains("Web image description"));

    app.shots.clipboard_for_test.push_back(None);
    draw(
        &mut app,
        true,
        vec![egui::Event::Paste("Plain text".into())],
    );
    draw(&mut app, true, vec![]);
    assert!(app.current_note.contains("Plain text"));

    let tap = |pressed| egui::Event::Key {
        key: egui::Key::V,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    app.shots
        .clipboard_for_test
        .extend([web_image(), web_image()]);
    draw(&mut app, false, vec![tap(true)]);
    draw(&mut app, false, vec![]);
    assert_eq!(app.annotations[&1].len(), 3, "key-down starts the read");
    draw(&mut app, false, vec![tap(false)]);
    draw(&mut app, false, vec![]);
    assert_eq!(app.annotations[&1].len(), 3, "key-up does not paste again");
    draw(&mut app, false, vec![tap(true), tap(false)]);
    draw(&mut app, false, vec![]);
    assert_eq!(
        app.annotations[&1].len(),
        4,
        "a fast press and release still pastes"
    );
}

#[test]
fn slideshow_laser_toggle_restores_the_reading_tool_in_both_modes() {
    let ctx = egui::Context::default();
    let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx), None);
    app.annotation_tool = AnnotationTool::Highlight;
    for mode in [ViewMode::Slideshow, ViewMode::SlideshowWithNotes] {
        app.set_view_mode(mode);
        app.toggle_slideshow_laser();
        assert!(app.annotation_tool == AnnotationTool::Laser);
        app.toggle_slideshow_laser();
        assert!(app.annotation_tool == AnnotationTool::Highlight);
        app.toggle_slideshow_laser();
        app.set_view_mode(ViewMode::SinglePage);
        assert!(app.annotation_tool == AnnotationTool::Highlight);
    }
}

#[test]
fn leaving_slideshow_with_notes_opens_notes_in_each_reading_view() {
    let ctx = egui::Context::default();
    let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx), None);
    for mode in [
        ViewMode::SinglePage,
        ViewMode::Continuous,
        ViewMode::TwoPage,
    ] {
        app.show_notes = false;
        app.set_view_mode(ViewMode::SlideshowWithNotes);
        app.set_view_mode(mode);
        assert!(app.show_notes);
    }
}

#[cfg(test)]
mod touch_pan_page_view_tests {
    use super::*;

    /// A pen (or finger) on the page view: touches with a force, the emulated pointer events and
    /// the button, as egui-winit reports them.
    fn touch(phase: egui::TouchPhase, x: f32, y: f32, button: Option<bool>) -> Vec<egui::Event> {
        let pos = egui::pos2(x, y);
        let mut events = vec![
            egui::Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(1),
                phase,
                pos,
                force: Some(0.4),
            },
            egui::Event::PointerMoved(pos),
        ];
        if let Some(pressed) = button {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        events
    }

    struct View {
        ctx: egui::Context,
        app: Lapis,
        frame: eframe::Frame,
        time: f64,
        /// Pointer shape asked for by the last frame.
        cursor: egui::CursorIcon,
        shapes: Vec<egui::epaint::ClippedShape>,
    }

    impl View {
        fn new(root: &std::path::Path, pages: u32) -> Self {
            let pdf = root.join("pan.pdf");
            notes::tests::write_save_fixture_pdf(&pdf, pages, 0, false);
            let ctx = egui::Context::default();
            let mut app = Lapis::new(
                &eframe::CreationContext::_new_kittest(ctx.clone()),
                Some(pdf),
            );
            app.annotation_tool = AnnotationTool::Cursor;
            let mut view = Self { ctx, app, frame: eframe::Frame::_new_kittest(), time: 0.0, cursor: Default::default(), shapes: Vec::new() };
            for _ in 0..4 {
                view.draw(vec![]);
            }
            view
        }

        fn draw(&mut self, events: Vec<egui::Event>) {
            self.time += 0.016;
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 720.0))),
                time: Some(self.time),
                events,
                // As on real hardware: a zoomed page render can exceed the 2048 px default.
                max_texture_side: Some(8192),
                ..Default::default()
            };
            let (app, frame) = (&mut self.app, &mut self.frame);
            let mut out = self.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, frame));
            out.textures_delta.clear();
            self.cursor = out.platform_output.cursor_icon;
            self.shapes = out.shapes;
        }

        /// Draws until the viewer has a sharp render of `page` (rendered by a worker thread).
        fn wait_for_render(&mut self, page: u32) {
            for _ in 0..600 {
                self.draw(vec![]);
                if self.app.viewer.page(page).is_some() {
                    self.draw(vec![]);
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("page {page} was never rendered");
        }

        /// Draws until the page stops moving on its own (egui animates the scroll after a
        /// zoom change), so that what moves it afterwards is the drag.
        fn settle(&mut self) {
            let mut still = 0;
            let mut last = self.app.pdf_scroll_offset;
            for _ in 0..300 {
                self.draw(vec![]);
                if self.app.pdf_scroll_offset == last {
                    still += 1;
                    if still >= 5 {
                        return;
                    }
                } else {
                    still = 0;
                    last = self.app.pdf_scroll_offset;
                }
            }
            panic!("the page never settled");
        }

        /// The canvas center, where the drags happen.
        fn center(&self) -> (f32, f32) {
            let c = self.app.canvas_rect.center();
            (c.x, c.y)
        }

        /// Puts the pen down at the center and drags it by (`dx`, `dy`) in `frames` frames, then
        /// lifts it. Returns the page scroll offset reached just before the lift.
        fn pen_drag(&mut self, dx: f32, dy: f32, frames: usize) -> egui::Vec2 {
            let (x, y) = self.center();
            self.draw(touch(egui::TouchPhase::Start, x, y, Some(true)));
            for i in 1..=frames {
                let t = i as f32 / frames as f32;
                self.draw(touch(egui::TouchPhase::Move, x + dx * t, y + dy * t, None));
            }
            // The offset is recorded before a frame moves the page: let the last move show.
            self.draw(vec![]);
            let reached = self.app.pdf_scroll_offset;
            self.draw(touch(egui::TouchPhase::End, x + dx, y + dy, Some(false)));
            reached
        }
    }

    fn single_page_zoomed(view: &mut View) {
        view.app.set_view_mode(ViewMode::SinglePage);
        view.app.zoom_mode = ZoomMode::Custom;
        view.app.zoom_scale = 3.0; // much larger than the 1200 x 720 window
        view.settle();
    }

    #[test]
    fn the_pen_drags_the_page_like_a_hand_with_the_cursor_tool() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_pen_drags_the_page_like_a_hand_with_the_cursor_tool);
        let mut view = View::new(&root, 3);
        single_page_zoomed(&mut view);
        let start = view.app.pdf_scroll_offset;
        assert!(start.x > 100.0 && start.y > 100.0, "room to move the page: {start:?}");
        // The page follows the pen exactly: dragging it down and to the right moves the page
        // down and to the right, so the view moves up and to the left by as much as the pen did.
        let reached = view.pen_drag(60.0, 90.0, 6);
        assert!((start.y - reached.y - 90.0).abs() < 0.5, "{start:?} -> {reached:?}");
        assert!((start.x - reached.x - 60.0).abs() < 0.5, "{start:?} -> {reached:?}");
        assert!(!view.app.touch_pan.active(), "lifting the pen ends the drag");
        assert_eq!(view.app.current_page, 1, "a zoomed page is scrolled before it is turned");
        // And back: up and to the left.
        let back = view.pen_drag(-60.0, -90.0, 6);
        assert!((back.y - reached.y - 90.0).abs() < 0.5, "{reached:?} -> {back:?}");
    }

    #[test]
    fn the_pointer_is_a_grabbing_hand_while_the_pen_drags_the_page() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_pointer_is_a_grabbing_hand_while_the_pen_drags_the_page);
        let mut view = View::new(&root, 3);
        single_page_zoomed(&mut view);
        let (x, y) = view.center();
        view.draw(touch(egui::TouchPhase::Start, x, y, Some(true)));
        for step in 1..=4 {
            view.draw(touch(egui::TouchPhase::Move, x, y - 20.0 * step as f32, None));
        }
        assert_eq!(view.cursor, egui::CursorIcon::Grabbing);
        view.draw(touch(egui::TouchPhase::End, x, y - 80.0, Some(false)));
        view.draw(vec![]);
        assert_ne!(view.cursor, egui::CursorIcon::Grabbing);
    }

    #[test]
    fn reversed_finger_scrolling_leaves_the_pen_alone() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(reversed_finger_scrolling_leaves_the_pen_alone);
        let mut view = View::new(&root, 3);
        single_page_zoomed(&mut view);
        view.app.app_state.settings.reverse_finger_scroll = true;
        let (x, y) = view.center();
        // Drags 80 px up and returns how far the view moved; `force` is what a pen reports.
        let mut drag = |force: Option<f32>| {
            view.settle();
            let start = view.app.pdf_scroll_offset.y;
            let with_force = |mut events: Vec<egui::Event>| {
                for event in &mut events {
                    if let egui::Event::Touch { force: f, .. } = event {
                        *f = force;
                    }
                }
                events
            };
            view.draw(with_force(touch(egui::TouchPhase::Start, x, y, Some(true))));
            for step in 1..=4 {
                let to = y - 20.0 * step as f32;
                view.draw(with_force(touch(egui::TouchPhase::Move, x, to, None)));
            }
            view.draw(with_force(touch(egui::TouchPhase::End, x, y - 80.0, Some(false))));
            view.draw(vec![]);
            view.app.pdf_scroll_offset.y - start
        };
        let pen = drag(Some(0.4));
        let finger = drag(None);
        assert!(pen > 40.0, "the page follows the pen: {pen}");
        assert!(finger < -40.0, "the finger scrolls the other way: {finger}");
    }

    #[test]
    fn fit_width_and_fit_page_keep_the_reading_position() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(fit_width_and_fit_page_keep_the_reading_position);
        for mode in [ViewMode::Continuous, ViewMode::SinglePage] {
            let dir = root.join(format!("{mode:?}"));
            std::fs::create_dir_all(&dir).unwrap();
            let mut view = View::new(&dir, 3);
            view.app.set_view_mode(mode);
            view.app.zoom_mode = ZoomMode::Custom;
            view.app.zoom_scale = 2.0;
            // The worker reports the page's real proportions a moment after opening.
            for _ in 0..40 {
                view.draw(vec![]);
            }
            view.settle();
            // Scroll part of the way down the first page.
            let (x, y) = view.center();
            view.draw(vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
            view.draw(vec![egui::Event::MouseWheel {
                source: egui::MouseWheelSource::Unknown,
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -300.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
            }]);
            view.settle();
            let place = |view: &View| view.app.pdf_scroll_offset.y / view.app.last_layout.1;
            let before = place(&view);
            assert!(before > 0.05, "{mode:?}: scrolled {before}");

            view.app.zoom_mode = ZoomMode::FitWidth;
            view.settle();
            let fitted = place(&view);
            assert!((fitted - before).abs() < 0.03, "{mode:?} W: {before} -> {fitted}");

            view.app.zoom_mode = ZoomMode::FitPage;
            view.settle();
            view.app.zoom_mode = ZoomMode::FitWidth;
            view.settle();
            let back = place(&view);
            assert!((back - before).abs() < 0.03, "{mode:?} F then W: {before} -> {back}");
        }
    }

    /// Icons alone in a button that are not in its middle: (icon, offset, button).
    fn off_center_icons(view: &View) -> Vec<String> {
        fn walk<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
            match shape {
                egui::Shape::Vec(list) => list.iter().for_each(|s| walk(s, out)),
                other => out.push(other),
            }
        }
        let mut shapes = Vec::new();
        view.shapes.iter().for_each(|c| walk(&c.shape, &mut shapes));
        let buttons: Vec<egui::Rect> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r) if r.rect.width() < 70.0 && r.rect.height() < 50.0 => {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        let mut off = Vec::new();
        for shape in &shapes {
            let egui::Shape::Text(text) = shape else {
                continue;
            };
            let label = text.galley.text().trim();
            let icon = |c: char| ('\u{E000}'..='\u{F8FF}').contains(&c);
            if label.chars().count() == 0 || !label.chars().all(icon) || label.chars().count() > 1 {
                continue;
            }
            let glyph = text.visual_bounding_rect();
            let button = buttons
                .iter()
                .filter(|b| b.expand(1.0).contains_rect(glyph) && b.width() >= 16.0)
                .min_by(|a, b| a.area().total_cmp(&b.area()));
            if let Some(button) = button {
                let d = glyph.center() - button.center();
                if d.x.abs() > 1.5 || d.y.abs() > 2.0 {
                    let code = label.chars().next().unwrap() as u32;
                    off.push(format!("U+{code:04X} {d:?} in {button:?}"));
                }
            }
        }
        off
    }

    #[test]
    fn icons_sit_in_the_middle_of_their_buttons() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(icons_sit_in_the_middle_of_their_buttons);
        let mut view = View::new(&root, 3);
        view.app.show_tools_rail = true;
        view.app.show_notes = true;
        let mut off = Vec::new();
        for mode in [NoteMode::Edit, NoteMode::Sketch] {
            view.app.note_mode = mode;
            view.settle();
            off.extend(off_center_icons(&view));
        }
        view.app.close_pdf();
        view.settle();
        off.extend(off_center_icons(&view));
        off.sort();
        off.dedup();
        assert!(off.is_empty(), "{}", off.join("\n"));
    }

    #[test]
    fn the_enlarged_interface_leaves_the_page_size_and_icons_centred() {
        use crate::state::UiDensity;
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_enlarged_interface_leaves_the_page_size_and_icons_centred);
        let mut view = View::new(&root, 3);
        view.app.show_tools_rail = true;
        view.app.show_notes = true;
        view.app.zoom_mode = ZoomMode::Custom;
        view.app.zoom_scale = 1.25;
        view.settle();
        // Wait for the worker to report the page's real proportions.
        for _ in 0..40 {
            view.draw(vec![]);
        }
        view.settle();
        let page = (view.app.last_layout.0, view.app.last_layout.1);

        view.app.app_state.settings.ui_density = UiDensity::Enlarged;
        let ctx = view.ctx.clone();
        view.app.apply_fonts(&ctx);
        for mode in [NoteMode::Edit, NoteMode::Sketch] {
            view.app.note_mode = mode;
            view.settle();
            let off = off_center_icons(&view);
            assert!(off.is_empty(), "{}", off.join("\n"));
        }
        assert_eq!(view.app.zoom_scale, 1.25);
        let now = (view.app.last_layout.0, view.app.last_layout.1);
        assert_eq!(now, page, "the page keeps its size");
    }

    #[test]
    fn slideshows_hide_a_resting_pointer_until_it_moves() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(slideshows_hide_a_resting_pointer_until_it_moves);
        let mut view = View::new(&root, 3);
        let (x, y) = view.center();
        let move_to = |view: &mut View, x| {
            view.draw(vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
        };
        // Frames are far apart enough in this harness for 200 to cover well over 2.5 s.
        let rest = |view: &mut View| {
            for _ in 0..200 {
                view.draw(vec![]);
            }
        };
        move_to(&mut view, x);
        rest(&mut view);
        assert_ne!(view.cursor, egui::CursorIcon::None, "not outside a slideshow");

        for mode in [ViewMode::Slideshow, ViewMode::SlideshowWithNotes] {
            view.app.set_view_mode(mode);
            move_to(&mut view, x + 1.0);
            assert_ne!(view.cursor, egui::CursorIcon::None, "{mode:?}: just moved");
            rest(&mut view);
            assert_eq!(view.cursor, egui::CursorIcon::None, "{mode:?}: resting");
            move_to(&mut view, x + 40.0);
            assert_ne!(view.cursor, egui::CursorIcon::None, "{mode:?}: moved again");
        }
    }

    /// Font sizes of the drawn text that starts with `start`.
    fn drawn_sizes(view: &View, start: &str) -> Vec<f32> {
        fn walk(shape: &egui::Shape, start: &str, out: &mut Vec<f32>) {
            match shape {
                egui::Shape::Vec(list) => list.iter().for_each(|s| walk(s, start, out)),
                egui::Shape::Text(text) if text.galley.text().starts_with(start) => {
                    out.extend(text.galley.job.sections.iter().map(|s| s.format.font_id.size));
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        view.shapes.iter().for_each(|c| walk(&c.shape, start, &mut out));
        out
    }

    #[test]
    fn the_notes_placeholder_has_the_editors_font_size() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_notes_placeholder_has_the_editors_font_size);
        let mut view = View::new(&root, 3);
        view.app.show_notes = true;
        view.app.note_mode = NoteMode::Edit;
        view.app.app_state.settings.note_font_size = 23.0;
        view.settle();
        assert_eq!(drawn_sizes(&view, "Write your Markdown"), [23.0]);
    }

    #[test]
    fn the_notes_editor_follows_the_page_while_typing_unless_locked() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_notes_editor_follows_the_page_while_typing_unless_locked);
        let mut view = View::new(&root, 4);
        view.app.show_notes = true;
        view.app.note_mode = NoteMode::Edit;
        view.app.set_view_mode(ViewMode::Continuous);
        view.app.zoom_mode = ZoomMode::Custom;
        view.app.zoom_scale = 1.5;
        for _ in 0..40 {
            view.draw(vec![]);
        }
        view.app.focus_note_editor = true;
        view.settle();
        let focused = |view: &View| {
            let editor = view.app.note_editor_id();
            view.ctx.memory(|m| m.has_focus(editor))
        };
        let note = |view: &View, page| view.app.notes.get(&page).cloned().unwrap_or_default();
        let type_text = |view: &mut View, text: &str| {
            view.draw(vec![egui::Event::Text(text.into())]);
        };
        type_text(&mut view, "first");
        assert_eq!(note(&view, 1), "first");

        let (x, y) = view.center();
        let scroll = |view: &mut View| {
            view.draw(vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
            for _ in 0..3 {
                view.draw(vec![egui::Event::MouseWheel {
                    source: egui::MouseWheelSource::Unknown,
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -400.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            view.settle();
        };
        scroll(&mut view);
        let page = view.app.current_page;
        assert!(page > 1, "the PDF scrolled");
        assert_eq!(view.app.note_page, page, "the notes followed");
        assert!(focused(&view), "and kept the keyboard");

        // Undo on a page not yet typed in must not bring over the other page's text.
        let undo = egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        view.draw(vec![undo]);
        assert_eq!((note(&view, 1), note(&view, page)), ("first".into(), String::new()));
        type_text(&mut view, "second");
        assert_eq!((note(&view, 1), note(&view, page)), ("first".into(), "second".into()));

        view.app.lock_note_page = true;
        scroll(&mut view);
        assert!(view.app.current_page > page);
        assert_eq!(view.app.note_page, page, "locked notes stay");
        type_text(&mut view, " more");
        assert_eq!(note(&view, page), "second more");
    }

    #[test]
    fn a_selection_dragged_past_the_notes_view_scrolls_it() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(a_selection_dragged_past_the_notes_view_scrolls_it);
        let mut view = View::new(&root, 2);
        view.app.show_notes = true;
        view.app.note_mode = NoteMode::Edit;
        view.app.current_note = (0..200).map(|i| format!("line {i}\n")).collect();
        view.app.notes.insert(1, view.app.current_note.clone());
        for _ in 0..40 {
            view.draw(vec![]);
        }
        view.settle();
        let id = view.app.note_editor_id();
        let editor = |view: &View| view.ctx.read_response(id).expect("the editor");
        let top = |view: &View| editor(view).rect.top();
        let selected = |view: &View| {
            egui::TextEdit::load_state(&view.ctx, id)
                .and_then(|state| state.cursor.char_range())
                .map_or(0, |r| r.primary.index.0.abs_diff(r.secondary.index.0))
        };
        let visible = editor(&view).interact_rect;
        let x = visible.left() + 30.0;
        let button = |view: &mut View, pos, pressed| {
            view.draw(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        };
        // Holds the pointer at `y` and returns how far the text moved up.
        let hold = |view: &mut View, y: f32| {
            view.draw(vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
            // Positions are read back a frame after they are laid out.
            for _ in 0..3 {
                view.draw(vec![]);
            }
            let before = top(view);
            for _ in 0..10 {
                view.draw(vec![]);
            }
            before - top(view)
        };

        let start = egui::pos2(x, visible.top() + 20.0);
        view.draw(vec![egui::Event::PointerMoved(start)]);
        button(&mut view, start, true);
        assert_eq!(hold(&mut view, visible.center().y), 0.0, "inside: still");
        let short = selected(&view);

        let near = hold(&mut view, visible.bottom() + 5.0);
        let far = hold(&mut view, visible.bottom() + 80.0);
        assert!(near > 0.0 && far > near * 2.0, "faster farther out: {near} {far}");
        assert!(selected(&view) > short + 200, "the selection grew: {}", selected(&view));

        assert!(hold(&mut view, visible.center().y).abs() < 1.0, "back inside: stops");
        assert!(hold(&mut view, visible.top() - 40.0) < 0.0, "above: scrolls back");
        button(&mut view, egui::pos2(x, visible.bottom() + 80.0), false);
        assert_eq!(hold(&mut view, visible.bottom() + 80.0), 0.0, "released: still");
    }

    #[test]
    fn a_zoomed_page_does_not_take_shortcuts_from_the_sketch_beside_it() {
        use crate::sketch::SketchTool;
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(a_zoomed_page_does_not_take_shortcuts_from_the_sketch_beside_it);
        let mut view = View::new(&root, 2);
        view.app.show_notes = true;
        view.app.note_mode = NoteMode::Sketch;
        view.app.set_view_mode(ViewMode::Continuous);
        view.app.zoom_mode = ZoomMode::Custom;
        view.app.zoom_scale = 2.5;
        for _ in 0..40 {
            view.draw(vec![]);
        }
        view.settle();
        let pdf = view.app.canvas_rect;
        let page = view.app.last_slide_rects[0].1;
        assert!(page.right() > pdf.right() + 100.0, "the page reaches under the panel");

        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        // Across the sketch, from its left side to its right.
        for x in [pdf.right() + 30.0, pdf.right() + 80.0, 1180.0] {
            view.app.sketch.set_tool(SketchTool::Pen);
            view.app.annotation_tool = AnnotationTool::Cursor;
            let at = egui::pos2(x, pdf.center().y + 100.0);
            view.draw(vec![egui::Event::PointerMoved(at)]);
            view.draw(vec![]);
            view.draw(vec![key(egui::Key::E)]);
            let mut release = key(egui::Key::E);
            if let egui::Event::Key { pressed, .. } = &mut release {
                *pressed = false;
            }
            view.draw(vec![release]);
            assert_eq!(
                (view.app.sketch.tool, view.app.annotation_tool),
                (SketchTool::Eraser, AnnotationTool::Cursor),
                "at x = {x}"
            );
        }
        // Holding the drawing key there must not draw on the hidden part of the page either.
        view.app.sketch.clear_focus();
        view.app.annotation_tool = AnnotationTool::Draw;
        let start = egui::pos2(pdf.right() + 40.0, page.center().y.min(pdf.bottom() - 40.0));
        view.draw(vec![egui::Event::PointerMoved(start)]);
        view.draw(vec![key(egui::Key::Space)]);
        view.draw(vec![egui::Event::PointerMoved(start + egui::vec2(20.0, 20.0))]);
        view.draw(vec![]);
        assert!(!view.app.trackpad_drawing_active, "not over the visible page");
    }

    #[test]
    fn only_a_pen_or_finger_drags_not_a_mouse_other_tools_or_the_setting_off() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(only_a_pen_or_finger_drags_not_a_mouse_other_tools_or_the_setting_off);
        let mut view = View::new(&root, 3);
        single_page_zoomed(&mut view);
        let (x, y) = view.center();
        // A mouse: a press and a drag without touches.
        view.draw(vec![
            egui::Event::PointerMoved(egui::pos2(x, y)),
            egui::Event::PointerButton {
                pos: egui::pos2(x, y),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        view.draw(vec![egui::Event::PointerMoved(egui::pos2(x, y - 80.0))]);
        assert!(!view.app.touch_pan.active(), "a mouse does not drag the page");
        view.draw(vec![egui::Event::PointerButton {
            pos: egui::pos2(x, y - 80.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        // Another tool, and the setting off.
        view.app.annotation_tool = AnnotationTool::Draw;
        view.draw(touch(egui::TouchPhase::Start, x, y, Some(true)));
        assert!(!view.app.touch_pan.active(), "the pen draws with the pen tool");
        view.draw(touch(egui::TouchPhase::End, x, y, Some(false)));
        view.app.annotation_tool = AnnotationTool::Cursor;
        view.app.app_state.settings.touch_pans_page = false;
        view.draw(touch(egui::TouchPhase::Start, x, y, Some(true)));
        assert!(!view.app.touch_pan.active(), "switched off in the settings");
        view.draw(touch(egui::TouchPhase::End, x, y, Some(false)));
        view.app.app_state.settings.touch_pans_page = true;
        view.draw(touch(egui::TouchPhase::Start, x, y, Some(true)));
        assert!(view.app.touch_pan.active(), "and on again");
    }

    #[test]
    fn dragging_a_fitted_page_turns_it_once_per_drag() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(dragging_a_fitted_page_turns_it_once_per_drag);
        let mut view = View::new(&root, 6);
        view.app.set_view_mode(ViewMode::SinglePage);
        view.app.zoom_mode = ZoomMode::FitPage;
        for _ in 0..4 {
            view.draw(vec![]);
        }
        view.app.go_to_page(3, &view.ctx.clone());
        for _ in 0..4 {
            view.draw(vec![]);
        }
        assert_eq!(view.app.current_page, 3);
        // Pulling down turns to the previous page, however far the drag goes.
        view.pen_drag(0.0, 300.0, 30);
        assert_eq!(view.app.current_page, 2, "one drag turns one page");
        // Pulling up turns to the next one.
        view.pen_drag(0.0, -300.0, 30);
        assert_eq!(view.app.current_page, 3);
        // A short pull is only a nudge.
        view.pen_drag(0.0, 20.0, 4);
        assert_eq!(view.app.current_page, 3);
    }

    #[test]
    fn a_drag_in_the_continuous_view_scrolls_through_the_pages() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(a_drag_in_the_continuous_view_scrolls_through_the_pages);
        let mut view = View::new(&root, 6);
        view.app.set_view_mode(ViewMode::Continuous);
        view.app.zoom_mode = ZoomMode::FitWidth;
        for _ in 0..6 {
            view.draw(vec![]);
        }
        assert_eq!(view.app.current_page, 1);
        // Pen strokes upwards, again and again: like scrolling, the view reaches later pages.
        for _ in 0..12 {
            view.pen_drag(0.0, -400.0, 8);
        }
        assert!(view.app.current_page >= 3, "reached page {}", view.app.current_page);
        // And back down.
        let reached = view.app.current_page;
        for _ in 0..12 {
            view.pen_drag(0.0, 400.0, 8);
        }
        assert!(view.app.current_page < reached, "{} -> {}", reached, view.app.current_page);
    }

    /// The split-view pane, as wide as it opens: it is the right panel of the 1200 px window.
    const PANE_X: f32 = 1000.0;

    impl View {
        /// Drags the pen inside the split-view pane by (`dx`, `dy`) in `frames` frames and lifts
        /// it; returns the scroll of the pane just before the lift.
        fn pane_drag(&mut self, dx: f32, dy: f32, frames: usize) -> f32 {
            let (x, y) = (PANE_X, 400.0);
            self.draw(touch(egui::TouchPhase::Start, x, y, Some(true)));
            for i in 1..=frames {
                let t = i as f32 / frames as f32;
                self.draw(touch(egui::TouchPhase::Move, x + dx * t, y + dy * t, None));
            }
            // egui applies a frame's scroll at the start of a later one: let the last move land.
            for _ in 0..3 {
                self.draw(vec![]);
            }
            let reached = self.app.split_scroll_y;
            self.draw(touch(egui::TouchPhase::End, x + dx, y + dy, Some(false)));
            reached
        }
    }

    #[test]
    fn the_pen_drags_the_split_pane_and_turns_its_page_not_the_main_page() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_pen_drags_the_split_pane_and_turns_its_page_not_the_main_page);
        let mut view = View::new(&root, 6);
        view.app.toggle_split_view(3);
        assert_eq!(view.app.split_secondary_page, 3);
        view.wait_for_render(3);
        for _ in 0..4 {
            view.draw(vec![]);
        }
        assert!(view.app.split_shown.is_some(), "the pane shows the page");

        // Zoomed in, the page is scrolled by exactly as much as the pen moves.
        view.app.split_secondary_zoom = 3.0;
        view.wait_for_render(3);
        for _ in 0..6 {
            view.draw(vec![]);
        }
        let before = view.app.split_scroll_y;
        let reached = view.pane_drag(0.0, -80.0, 8);
        assert!((reached - before - 80.0).abs() < 0.5, "{before} -> {reached}");
        assert_eq!(view.app.split_secondary_page, 3, "scrolling first");
        assert_eq!(view.app.current_page, 1, "the main page is not touched");

        // A fitted page turns once per drag, in the pane only.
        view.app.split_secondary_zoom = 1.0;
        for _ in 0..8 {
            view.draw(vec![]);
        }
        view.pane_drag(0.0, 300.0, 30);
        assert_eq!(view.app.split_secondary_page, 2);
        view.pane_drag(0.0, -300.0, 30);
        assert_eq!(view.app.split_secondary_page, 3);
        assert_eq!(view.app.current_page, 1);
        // The pane's page is remembered for the session file.
        view.draw(vec![]);
        assert_eq!(view.app.split_saved.1, 3);
    }

    #[test]
    fn the_page_shown_in_the_pane_stays_until_the_next_one_is_rendered() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_page_shown_in_the_pane_stays_until_the_next_one_is_rendered);
        let mut view = View::new(&root, 6);
        view.app.toggle_split_view(2);
        view.wait_for_render(2);
        let shown = view.app.split_shown.as_ref().map(|(t, _)| t.id());
        assert!(shown.is_some());
        // Going to a page that is not rendered yet keeps the previous image instead of a spinner.
        view.app.split_secondary_page = 5;
        view.draw(vec![]);
        assert!(view.app.viewer.page(5).is_none() || view.app.split_shown.is_some());
        assert!(view.app.split_shown.is_some(), "never empty while a page loads");
        view.wait_for_render(5);
        let after = view.app.split_shown.as_ref().map(|(t, _)| t.id());
        assert!(after.is_some() && after != shown, "the new page replaced it once rendered");
    }

    #[test]
    fn the_split_view_is_remembered_when_the_document_is_reopened() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_split_view_is_remembered_when_the_document_is_reopened);
        let pdf = root.join("pan.pdf");
        {
            let mut view = View::new(&root, 6);
            assert!(!view.app.split_view_enabled);
            view.app.toggle_split_view(3);
            view.app.split_secondary_page = 5;
            view.app.split_secondary_zoom = 1.75;
            view.draw(vec![]); // the change is noticed
            view.app.flush_session_state();
            let entry = AppState::load().find_entry(&pdf).cloned().expect("saved");
            assert!(entry.split_view);
            assert_eq!(entry.split_page, 5);
            assert!((entry.split_zoom - 1.75).abs() < 1e-6);
        }
        // Reopened: the pane is back, on the same page and zoom.
        {
            let mut view = View::new(&root, 6);
            assert!(view.app.split_view_enabled, "the pane was open");
            assert_eq!(view.app.split_secondary_page, 5);
            assert!((view.app.split_secondary_zoom - 1.75).abs() < 1e-6);
            // Closing it keeps the page: it was open in the last session, and closed now.
            view.app.toggle_split_view(1);
            assert!(!view.app.split_view_enabled);
            view.draw(vec![]);
            view.app.flush_session_state();
            let entry = AppState::load().find_entry(&pdf).cloned().unwrap();
            assert!(!entry.split_view);
            assert_eq!(entry.split_page, 5, "the page is remembered while the pane is closed");
        }
        // Reopened with the pane closed; opening it brings back page 5, not the main page + 1.
        {
            let mut view = View::new(&root, 6);
            assert!(!view.app.split_view_enabled);
            view.app.toggle_split_view(view.app.current_page + 1);
            assert!(view.app.split_view_enabled);
            assert_eq!(view.app.split_secondary_page, 5);
        }
    }

    #[test]
    fn the_first_time_the_pane_opens_on_the_page_after_the_main_one() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_first_time_the_pane_opens_on_the_page_after_the_main_one);
        let mut view = View::new(&root, 6);
        view.app.toggle_split_view(view.app.current_page + 1);
        assert_eq!(view.app.split_secondary_page, 2);
        // Closed and opened again in the same session: it stays where it was left.
        view.app.split_secondary_page = 4;
        view.app.toggle_split_view(view.app.current_page + 1);
        view.app.toggle_split_view(view.app.current_page + 1);
        assert_eq!(view.app.split_secondary_page, 4);
        // Past the end of a short document it is kept inside it.
        let mut one = View::new(&isolated_dir!(the_first_time_the_pane_opens_short), 1);
        one.app.toggle_split_view(one.app.current_page + 1);
        assert_eq!(one.app.split_secondary_page, 1);
    }

    #[test]
    fn the_split_pane_is_rendered_for_the_size_it_has() {
        use crate::test_support::isolated_dir;
        let root = isolated_dir!(the_split_pane_is_rendered_for_the_size_it_has);
        let mut view = View::new(&root, 3);
        view.app.page_pt = (612.0, 792.0);
        view.app.display_w_pt = 600.0;
        let main_only = view.app.page_render_scale(1.0);
        // Closed, the pane changes nothing.
        view.app.split_display_w = 3000.0;
        assert_eq!(view.app.page_render_scale(1.0), main_only);
        // Open and zoomed far beyond the main view: pages are rendered sharp enough for it.
        view.app.split_view_enabled = true;
        assert!(view.app.page_render_scale(1.0) > main_only);
        // Open but small: the main view's scale still rules.
        view.app.split_display_w = 100.0;
        assert_eq!(view.app.page_render_scale(1.0), main_only);
    }
}

#[test]
fn a_read_only_pdf_is_left_alone_and_can_be_copied() {
    use crate::test_support::isolated_dir;
    let root = isolated_dir!(a_read_only_pdf_is_left_alone_and_can_be_copied);
    let plain = root.join("plain.pdf");
    crate::notes::tests::write_save_fixture_pdf(&plain, 2, 0, false);
    let pdf = root.join("locked.pdf");
    let mut options = mupdf::pdf::PdfWriteOptions::default();
    options
        .set_encryption(mupdf::pdf::Encryption::Rc4_128)
        .set_owner_password("owner")
        .set_permissions(mupdf::pdf::Permission::PRINT | mupdf::pdf::Permission::ANNOTATE);
    mupdf::pdf::PdfDocument::open(plain.to_str().unwrap())
        .unwrap()
        .save_with_options(pdf.to_str().unwrap(), options)
        .unwrap();
    let before = std::fs::read(&pdf).unwrap();

    let ctx = egui::Context::default();
    let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
    assert!(app.open_pdf(pdf.clone(), &ctx));
    assert!(app.protection.is_some());
    app.current_note = "local only".into();
    app.request_pdf_save(AfterPdfSave::Stay, &ctx);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        app.service_pdf_save(ui);
    });
    output.textures_delta.clear();
    assert!(app.show_protection_notice);
    assert!(app.pdf_save_job.is_none() && app.pdf_save_failure.is_none());
    assert_eq!(std::fs::read(&pdf).unwrap(), before);

    let copy = root.join("editable.pdf");
    app.write_editable_copy(&copy).unwrap();
    assert!(app.open_pdf(copy, &ctx));
    assert_eq!(app.protection, None);
    assert_eq!(app.notes.get(&1).map(String::as_str), Some("local only"));
    assert_eq!(std::fs::read(&pdf).unwrap(), before);

    // The original keeps its local edits.
    assert!(app.open_pdf(pdf, &ctx));
    assert_eq!(app.notes.get(&1).map(String::as_str), Some("local only"));
}

#[test]
fn a_stripped_and_renamed_pdf_can_be_relinked_to_its_backup() {
    use crate::test_support::isolated_dir;
    let root = isolated_dir!(a_stripped_and_renamed_pdf_can_be_relinked_to_its_backup);
    let old = root.join("old.pdf");
    crate::notes::tests::write_save_fixture_pdf(&old, 2, 0, false);
    let ctx = egui::Context::default();
    let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
    assert!(app.open_pdf(old.clone(), &ctx));
    app.current_note = "keep me".into();
    app.sync_local_checkpoint().unwrap();
    app.close_pdf();

    // Another editor saves the PDF under a new name, without any Lapis data.
    std::fs::remove_file(&old).unwrap();
    let new = root.join("new.pdf");
    crate::notes::tests::write_save_fixture_pdf(&new, 2, 90, false);
    assert!(app.open_pdf(new.clone(), &ctx));
    assert!(app.notes.is_empty(), "nothing is attached without asking");
    assert_eq!(app.relink_offer.len(), 1);
    let id = app.relink_offer[0].id.clone();
    // Even after the PDF was saved in the meantime, the chosen backup wins.
    notes::commit_doc_data(&new, &app.notes, &app.annotations, Default::default(), &app.sketches)
        .unwrap();
    app.restore_backup(&id, &ctx);
    assert_eq!(app.notes.get(&1).map(String::as_str), Some("keep me"));

    // Losing docs.json does not lose the link to a file that stayed in place.
    app.close_pdf();
    std::fs::remove_file(crate::paths::data_dir().join("docs.json")).unwrap();
    crate::docid::forget_cached(&new);
    crate::notes::tests::write_save_fixture_pdf(&new, 2, 180, false);
    assert!(app.open_pdf(new, &ctx));
    assert_eq!(app.notes.get(&1).map(String::as_str), Some("keep me"));
}

/// What an editor that drops private data does: remove Lapis keys and metadata, rewrite.
fn strip_lapis_data(from: &std::path::Path, to: &std::path::Path) {
    let mut d = lopdf::Document::load(from).unwrap();
    let ids: Vec<_> = d.objects.keys().copied().collect();
    for id in ids {
        let o = d.objects.get_mut(&id).unwrap();
        if let lopdf::Object::Stream(s) = o {
            let c = s.decompressed_content().unwrap_or_else(|_| s.content.clone());
            if c.windows(5).any(|w| w.eq_ignore_ascii_case(b"lapis")) && c.windows(6).any(|w| w == b"doc_id") {
                d.objects.remove(&id);
                continue;
            }
        }
        if let Ok(dict) = d.objects.get_mut(&id).unwrap().as_dict_mut() {
            let keys: Vec<Vec<u8>> = dict.iter().map(|(k, _)| k.clone()).filter(|k| k.starts_with(b"Lapis")).collect();
            for k in keys { dict.remove(&k); }
        }
    }
    d.prune_objects();
    d.save(to).unwrap();
}

#[test]
fn annotations_an_editor_kept_are_not_duplicated() {
    use crate::test_support::isolated_dir;
    use crate::annotations::{AnnotationKind::*, PageAnnotation};
    let root = isolated_dir!(annotations_an_editor_kept_are_not_duplicated);
    let kinds = [Highlight, Underline, Freehand, TextBox, Rect, Circle, Line, Arrow, Tape];
    let all: Vec<_> = kinds.into_iter().enumerate().map(|(i, kind)| {
        let y = 0.05 + i as f32 * 0.09;
        PageAnnotation {
            kind, color: [200, 30, 30], points: vec![(0.1234, y), (0.5, y + 0.05)], widths: vec![],
            text: if kind == TextBox { "text long enough to wrap in its box".into() } else { String::new() },
            font_size: 16.0, bold: false, italic: false, stroke_width: 2.5, native_source: None,
        }
    }).collect();
    let pdf = root.join("kept.pdf");
    crate::notes::tests::write_save_fixture_pdf(&pdf, 1, 0, false);
    let _ = crate::notes::load_doc_data(&pdf);
    let anns = std::collections::HashMap::from([(1, all.clone())]);
    crate::notes::commit_doc_data(&pdf, &Default::default(), &anns, Default::default(), &Default::default()).unwrap();
    strip_lapis_data(&pdf, &pdf);
    crate::docid::forget_cached(&pdf);
    assert!(crate::notes::read_trailing_doc_id(&pdf).is_none());
    assert_eq!(crate::notes::load_doc_data(&pdf).annotations[&1], all);
}

#[test]
fn hiding_another_page_keeps_the_reader_on_the_same_page() {
    use crate::test_support::isolated_dir;
    let root = isolated_dir!(hiding_another_page_keeps_the_reader_on_the_same_page);
    let pdf = root.join("pages.pdf");
    crate::notes::tests::write_save_fixture_pdf(&pdf, 20, 0, false);
    let ctx = egui::Context::default();
    let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
    assert!(app.open_pdf(pdf, &ctx));

    let mut frame = eframe::Frame::_new_kittest();
    let mut run = |app: &mut Lapis| {
        for _ in 0..12 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            output.textures_delta.clear();
        }
    };

    for mode in [ViewMode::Continuous, ViewMode::SinglePage, ViewMode::TwoPage] {
        app.hidden_pages.clear();
        app.set_view_mode(mode);
        app.go_to_page(1, &ctx);
        run(&mut app);
        app.go_to_page(10, &ctx);
        run(&mut app);
        assert_eq!(app.current_page, 10, "{mode:?}: setup");

        // Before, after and next to the current page, then showing one again.
        for page in [8, 2, 15, 9, 11, 8] {
            // As after scrolling by hand: nothing holds the page in place.
            app.jump_lock_y = None;
            app.toggle_hide_page(page, &ctx);
            run(&mut app);
            assert_eq!(app.current_page, 10, "{mode:?}: toggled page {page}");
        }

        // Hiding the current page moves forward.
        app.toggle_hide_page(10, &ctx);
        run(&mut app);
        assert_eq!(app.current_page, 12, "{mode:?}: next visible");
    }

    // With nothing visible after it, it moves back.
    for mode in [ViewMode::Continuous, ViewMode::SinglePage] {
        app.hidden_pages.clear();
        app.set_view_mode(mode);
        // Let the view take in the restored pages before jumping to the end.
        run(&mut app);
        app.go_to_page(20, &ctx);
        run(&mut app);
        // Showing a page again makes the document longer than in the previous frame.
        // Where the view sits relative to the top of page 20, which must not change.
        let within = |app: &Lapis| {
            let above = (1..20).filter(|p| !app.hidden_pages.contains(p)).count() as f32;
            app.pdf_scroll_offset.y - above * (app.last_layout.1 + CONTINUOUS_GAP)
        };
        for page in [5, 5] {
            let before = within(&app);
            app.jump_lock_y = None;
            app.toggle_hide_page(page, &ctx);
            run(&mut app);
            assert_eq!(app.current_page, 20, "{mode:?}: toggled page {page} at the end");
            if mode == ViewMode::Continuous {
                assert!((within(&app) - before).abs() < 2.0, "the view moved: {page}");
            }
        }
        app.jump_lock_y = None;
        app.toggle_hide_page(19, &ctx);
        run(&mut app);
        assert_eq!(app.current_page, 20, "{mode:?}: before the last page");
        app.toggle_hide_page(20, &ctx);
        run(&mut app);
        assert_eq!(app.current_page, 18, "{mode:?}: previous visible");
    }
}

#[test]
fn the_stylus_eraser_borrows_the_tool_and_gives_it_back() {
    let ctx = egui::Context::default();
    let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
    let mut frame = eframe::Frame::_new_kittest();
    let mut flip = |app: &mut Lapis, pressed| {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: crate::shortcuts::ERASER_KEY,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        output.textures_delta.clear();
    };
    app.annotation_tool = AnnotationTool::Draw;
    app.sketch.tool = SketchTool::Rect;
    flip(&mut app, true);
    assert_eq!(app.annotation_tool, AnnotationTool::Eraser);
    assert_eq!(app.sketch.tool, SketchTool::Eraser);
    flip(&mut app, false);
    assert_eq!(app.annotation_tool, AnnotationTool::Draw);
    assert_eq!(app.sketch.tool, SketchTool::Rect);

    flip(&mut app, true);
    app.annotation_tool = AnnotationTool::Highlight;
    flip(&mut app, false);
    assert_eq!(app.annotation_tool, AnnotationTool::Highlight);
}

#[test]
fn swapping_moves_the_notes_left_and_the_thumbnails_right() {
    use crate::test_support::isolated_dir;
    let root = isolated_dir!(swapping_moves_the_notes_left_and_the_thumbnails_right);
    let pdf = root.join("pages.pdf");
    crate::notes::tests::write_save_fixture_pdf(&pdf, 2, 0, false);
    let ctx = egui::Context::default();
    let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
    assert!(app.open_pdf(pdf, &ctx));
    (app.show_toc, app.show_notes) = (true, true);

    let mut frame = eframe::Frame::_new_kittest();
    // Space left of and right of the page view.
    let mut margins = |app: &mut Lapis, swapped| {
        app.app_state.settings.swap_side_panels = swapped;
        for _ in 0..6 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 800.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            output.textures_delta.clear();
        }
        (app.canvas_rect.left(), 1400.0 - app.canvas_rect.right())
    };
    let (left, right) = margins(&mut app, false);
    assert!(left > 100.0 && right > left, "{left} {right}");
    let (left, right) = margins(&mut app, true);
    assert!(right > 100.0 && left > right, "{left} {right}");
}

/// Drives the app with real pointer input, to drag the panel edges.
struct ResizeRig {
    ctx: egui::Context,
    app: Lapis,
    frame: eframe::Frame,
}

impl ResizeRig {
    fn step(&mut self, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1500.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let (app, frame) = (&mut self.app, &mut self.frame);
        let mut output = self.ctx.run_ui(input, |ui| eframe::App::ui(app, ui, frame));
        output.textures_delta.clear();
    }

    fn settle(&mut self) {
        for _ in 0..10 {
            self.step(Vec::new());
        }
    }

    fn wheel(&mut self, dy: f32) {
        let over = self.app.canvas_rect.center();
        self.step(vec![egui::Event::PointerMoved(over)]);
        self.step(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            source: egui::MouseWheelSource::Unknown,
            phase: egui::TouchPhase::Move,
            modifiers: Default::default(),
        }]);
        for _ in 0..40 {
            self.step(Vec::new());
        }
    }

    fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    /// Drags a panel edge by `dx` in `steps` frames, then lets go.
    fn drag(&mut self, left_edge: bool, dx: f32, steps: u32) {
        let rect = self.app.canvas_rect;
        // One point inside the panel: the boundary itself belongs to the page view.
        let x = if left_edge { rect.left() - 1.0 } else { rect.right() + 1.0 };
        let start = egui::pos2(x, 500.0);
        let width = rect.width();
        self.step(vec![egui::Event::PointerMoved(start)]);
        // The handle reacts to hover before it can be pressed.
        self.settle();
        self.step(vec![Self::button(start, true)]);
        for i in 1..=steps {
            let pos = start + egui::vec2(dx * i as f32 / steps as f32, 0.0);
            self.step(vec![egui::Event::PointerMoved(pos)]);
        }
        self.step(vec![Self::button(start + egui::vec2(dx, 0.0), false)]);
        self.settle();
        assert!((self.app.canvas_rect.width() - width).abs() > 5.0, "the panel did not move: {left_edge} {dx} {rect:?} {:?}", self.app.canvas_rect);
    }

    /// The document point at the top edge: row, and fraction of the page height.
    fn top(&self) -> (f32, f32) {
        // The two-page view has its own scroll area and page size.
        let (y, height) = match self.app.paged_anchor {
            Some(a) if self.app.view_mode == ViewMode::TwoPage => (a.seen.y, a.page_size.y),
            _ => (self.app.pdf_scroll_offset.y, self.app.last_layout.1),
        };
        let pitch = height + CONTINUOUS_GAP;
        let row = if self.app.view_mode == ViewMode::Continuous {
            (y / pitch).floor()
        } else {
            0.0
        };
        (row, (y - row * pitch) / height)
    }
}

#[test]
fn resizing_a_side_panel_keeps_the_top_line() {
    use crate::test_support::isolated_dir;
    let root = isolated_dir!(resizing_a_side_panel_keeps_the_top_line);
    let pdf = root.join("pages.pdf");
    crate::notes::tests::write_save_fixture_pdf(&pdf, 30, 0, false);
    let ctx = egui::Context::default();
    let app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
    let mut rig = ResizeRig { ctx, app, frame: eframe::Frame::_new_kittest() };
    assert!(rig.app.open_pdf(pdf, &rig.ctx));
    (rig.app.show_toc, rig.app.show_notes) = (true, true);
    let mut failures = Vec::new();

    for mode in [ViewMode::Continuous, ViewMode::SinglePage, ViewMode::TwoPage] {
        rig.app.set_view_mode(mode);
        rig.app.zoom_mode = ZoomMode::FitWidth;
        if mode == ViewMode::TwoPage {
            // A fitted spread is shorter than the view: zoom in so that it scrolls.
            (rig.app.zoom_mode, rig.app.zoom_scale) = (ZoomMode::Custom, 2.5);
        }
        rig.settle();
        for (name, page) in [("middle", 20), ("end", 30)] {
            let ctx = rig.ctx.clone();
            rig.app.go_to_page(page, &ctx);
            rig.settle();
            // Single page: scroll down the page. Continuous: go back up off the clamp.
            rig.wheel(if mode == ViewMode::Continuous { 137.0 } else { -233.0 });
            let before = rig.top();
            // Fast and slow drags, both edges, there and back.
            for (left_edge, dx, steps) in [
                (true, 90.0, 6),
                (true, -90.0, 6),
                (false, -160.0, 5),
                (false, 160.0, 5),
                (true, 30.0, 100),
                (true, -30.0, 100),
                (false, 200.0, 20),
                (false, -200.0, 20),
            ] {
                rig.drag(left_edge, dx, steps);
            }
            let after = rig.top();
            let height = match rig.app.paged_anchor {
                Some(a) if mode == ViewMode::TwoPage => a.page_size.y,
                _ => rig.app.last_layout.1,
            };
            assert!(before.1 > 0.05, "{mode:?} {name}: not scrolled, {before:?}");
            // Panels may come back a point or two off, so compare document positions.
            let drift = (after.0 - before.0) * (height + CONTINUOUS_GAP) + (after.1 - before.1) * height;
            if drift.abs() > 1.5 {
                failures.push(format!("{mode:?} {name}: {before:?} -> {after:?} ({drift:.1} pt)"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
