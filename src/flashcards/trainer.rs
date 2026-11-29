use super::*;

#[derive(Clone, Copy)]
enum Rating {
    Again,
    Good,
    Easy,
}

const CHOICE_KEYS: [egui::Key; 9] = [
    egui::Key::Num1,
    egui::Key::Num2,
    egui::Key::Num3,
    egui::Key::Num4,
    egui::Key::Num5,
    egui::Key::Num6,
    egui::Key::Num7,
    egui::Key::Num8,
    egui::Key::Num9,
];

fn flashcard_key_index(ui: &egui::Ui, keys: &[egui::Key]) -> Option<usize> {
    if egui::Popup::is_any_open(ui.ctx()) {
        return None;
    }
    ui.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
                ..
            } => keys.iter().position(|candidate| candidate == key),
            _ => None,
        })
    })
}

fn flashcard_instructions(ui: &mut egui::Ui) {
    ui.label("Write cards in any page's Markdown notes, then use Refresh to load them.");
    ui.add_space(8.0);
    ui.strong("Free recall");
    ui.monospace("Fit Width :: Zoom to the width of the PDF");
    ui.label("A Q: block with one A: also uses Show Answer.");
    ui.add_space(8.0);
    ui.strong("Multiple choice");
    ui.monospace("Q: How many pages does Book View show?\nA: Two\nA: One\nA: Three");
    ui.label("Write each choice on its own A: line. The first choice is correct. The trainer shuffles the choices each time you see the card.");
    ui.label("Press 1–9 to select the matching choice, then Enter for the next card.");
    ui.label("Separate cards with a blank line.");
}

impl Lapis {
    pub(super) fn export_anki_dialog(&mut self, ctx: &egui::Context) {
        let default_name = format!("{}_anki_cards.tsv", self.pdf_name.trim_end_matches(".pdf"));
        self.dialogs.open(
            ctx,
            DialogKind::ExportAnki,
            DialogSpec::save_file()
                .file_name(default_name)
                .filter("Anki TSV Deck", &["tsv", "txt"]),
        );
    }

    pub(super) fn finish_export_anki(&mut self, path: PathBuf) {
        if self.tutorial_session.is_some() && !self.can_export_to(&path) {
            return;
        }
        self.sync_and_save();
        let cards = flashcards::extract_flashcards_from_notes(&self.notes);
        match flashcards::export_flashcards_anki_tsv(&path, &self.pdf_name, &cards) {
            Ok(_) => {
                self.toast_message = Some((
                    format!("󰄬 Exported {} cards", cards.len()),
                    std::time::Instant::now(),
                ));
            }
            Err(e) => {
                self.toast_message =
                    Some((format!("󰅚 Export error: {}", e), std::time::Instant::now()));
            }
        }
    }

    pub(super) fn open_flashcards_trainer(&mut self) {
        self.sync_and_save();
        self.flashcards_deck = flashcards::extract_flashcards_from_notes(&self.notes);
        self.flashcard_idx = 0;
        self.prepare_flashcard();
        self.flashcard_stats = (0, 0, 0);
        self.show_flashcards_modal = true;
    }

    /// Opens the flashcards modal, resuming an active session if one is in progress,
    /// or scanning the document to start a new session if empty/finished.
    pub(super) fn toggle_flashcards_modal(&mut self) {
        if self.show_flashcards_modal {
            self.show_flashcards_modal = false;
            return;
        }

        let session_in_progress =
            !self.flashcards_deck.is_empty() && self.flashcard_idx < self.flashcards_deck.len();

        if session_in_progress {
            if self.flashcard_selected_choice.is_none() && !self.flashcard_revealed {
                self.prepare_flashcard();
            }
            self.show_flashcards_modal = true;
        } else {
            // Deck is empty or session was finished -> scan notes and start fresh
            self.open_flashcards_trainer();
        }
    }

    pub(super) fn prepare_flashcard(&mut self) {
        self.flashcard_attempt = self.flashcard_attempt.wrapping_add(1);
        self.flashcard_revealed = false;
        self.flashcard_selected_choice = None;
        self.flashcard_choices = self
            .flashcards_deck
            .get(self.flashcard_idx)
            .map_or_else(Vec::new, flashcards::Flashcard::shuffled_choices);
    }

    fn rate_flashcard(&mut self, rating: Rating) -> Option<u32> {
        match rating {
            Rating::Again => {
                self.flashcard_stats.0 += 1;
                let card = self.flashcards_deck.remove(self.flashcard_idx);
                self.flashcards_deck.push(card);
            }
            Rating::Good => {
                self.flashcard_stats.1 += 1;
                self.flashcard_idx += 1;
            }
            Rating::Easy => {
                self.flashcard_stats.2 += 1;
                self.flashcard_idx += 1;
            }
        }
        self.prepare_flashcard();
        if self.flashcard_sync_slide {
            self.flashcards_deck
                .get(self.flashcard_idx)
                .map(|card| card.page)
        } else {
            None
        }
    }

    /// Returns true if any page in the document has at least one flashcard.
    pub(super) fn document_has_flashcards(&self) -> bool {
        self.notes
            .values()
            .any(|text| flashcards::page_has_flashcards(text))
    }

    fn render_flashcard_choices(&mut self, ui: &mut egui::Ui, card: &flashcards::Flashcard) {
        let mut keyboard_choice = None;
        if self.flashcard_selected_choice.is_none() {
            let keys = &CHOICE_KEYS[..self.flashcard_choices.len().min(CHOICE_KEYS.len())];
            keyboard_choice =
                flashcard_key_index(ui, keys).map(|position| self.flashcard_choices[position]);
            self.flashcard_selected_choice = keyboard_choice;
        }
        let selected = self.flashcard_selected_choice;
        for (position, &index) in self.flashcard_choices.iter().enumerate() {
            let verdict = match selected {
                Some(_) if index == 0 => Some(("Correct answer", "✓", self.theme.success)),
                Some(choice) if choice == index => Some(("Your choice", "×", self.theme.error)),
                _ => None,
            };
            let border = verdict.map_or(self.theme.border, |(_, _, color)| color);
            let row = egui::Frame::NONE
                .fill(rgb(self.theme.bg_widget))
                .stroke(egui::Stroke::new(1.0, rgb(border)))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(9, 5))
                .show(ui, |ui| {
                    ui.take_available_width();
                    ui.horizontal(|ui| {
                        let (badge, tooltip) = match verdict {
                            Some((label, glyph, color)) => {
                                (egui::RichText::new(glyph).strong().color(rgb(color)), label)
                            }
                            None => (
                                egui::RichText::new((position + 1).to_string())
                                    .color(rgb(self.theme.fg_muted)),
                                "Choose this answer",
                            ),
                        };
                        let button = egui::Button::new(badge)
                            .frame(false)
                            .min_size(egui::vec2(24.0, 23.0));
                        let clicked = ui
                            .add_enabled(selected.is_none(), button)
                            .on_hover_text(tooltip)
                            .on_disabled_hover_text(tooltip)
                            .clicked();

                        ui.vertical(|ui| {
                            ui.take_available_width();
                            ui.style_mut().interaction.selectable_labels = false;
                            let answer = markdown::preprocess_markdown_view(card.choice(index));
                            egui_commonmark::CommonMarkViewer::new().show(
                                ui,
                                &mut self.commonmark_cache,
                                &answer,
                            );
                        });
                        clicked
                    })
                    .inner
                });

            if keyboard_choice == Some(index) {
                row.response.scroll_to_me(None);
            }
            let row_clicked = selected.is_none()
                && row
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked();
            if row.inner || row_clicked {
                self.flashcard_selected_choice = Some(index);
            }
        }
    }

    fn render_flashcard_body(&mut self, ui: &mut egui::Ui, card: &flashcards::Flashcard) {
        ui.spacing_mut().item_spacing.y = 5.0;
        egui::Frame::NONE
            .fill(rgb(self.theme.bg_panel))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.take_available_width();
                if let Some(font) = ui.style_mut().text_styles.get_mut(&egui::TextStyle::Body) {
                    font.size += 2.0;
                }
                let question = markdown::preprocess_markdown_view(
                    &flashcards::escape_stray_asterisks(&card.front),
                );
                egui_commonmark::CommonMarkViewer::new().show(
                    ui,
                    &mut self.commonmark_cache,
                    &question,
                );
            });

        if !self.flashcard_choices.is_empty() {
            self.render_flashcard_choices(ui, card);
        } else if self.flashcard_revealed {
            egui::Frame::NONE
                .fill(rgb(self.theme.bg_panel))
                .stroke(egui::Stroke::new(1.0, rgb(self.theme.border)))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.take_available_width();
                    ui.strong("Answer");
                    let answer = markdown::preprocess_markdown_view(&card.back);
                    egui_commonmark::CommonMarkViewer::new().show(
                        ui,
                        &mut self.commonmark_cache,
                        &answer,
                    );
                });
        }
    }

    fn render_flashcard_footer(&mut self, ui: &mut egui::Ui, advance_key: bool) -> Option<Rating> {
        if !self.flashcard_choices.is_empty() {
            return ui
                .horizontal(|ui| {
                    let selected = self.flashcard_selected_choice;
                    let (message, color, rating) = match selected {
                        Some(0) => ("Correct", self.theme.success, Rating::Good),
                        Some(_) => (
                            "Incorrect · Try again later",
                            self.theme.error,
                            Rating::Again,
                        ),
                        None => (
                            "Press 1–9 or click an answer",
                            self.theme.fg_muted,
                            Rating::Good,
                        ),
                    };
                    ui.label(egui::RichText::new(message).strong().color(rgb(color)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let enabled = selected.is_some();
                        let next =
                            crate::theme::selected_button("Next card", enabled, ui.visuals())
                                .min_size(egui::vec2(102.0, 30.0));
                        (ui.add_enabled(enabled, next)
                            .on_hover_text("Next card [Enter]")
                            .clicked()
                            || advance_key)
                            .then_some(rating)
                    })
                    .inner
                })
                .inner;
        }

        if !self.flashcard_revealed {
            let flip_key = ui.input(|input| {
                input.key_pressed(egui::Key::Space) || input.key_pressed(egui::Key::Enter)
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let reveal =
                    crate::theme::selected_button("Show Answer [Space]", true, ui.visuals())
                        .min_size(egui::vec2(160.0, 30.0));
                if ui.add(reveal).clicked() || flip_key {
                    self.flashcard_revealed = true;
                }
            });
            return None;
        }

        let keys = ui.input(|input| {
            [
                input.key_pressed(egui::Key::Num1),
                input.key_pressed(egui::Key::Num2) || input.key_pressed(egui::Key::ArrowRight),
                input.key_pressed(egui::Key::Num3),
            ]
        });
        ui.columns(3, |cols| {
            let buttons = [
                (Rating::Again, "Again [1]", self.theme.error),
                (Rating::Good, "Good [2 / →]", self.theme.accent),
                (Rating::Easy, "Easy [3]", self.theme.success),
            ];
            let mut chosen = None;
            for (((rating, label, color), key), col) in buttons.into_iter().zip(keys).zip(cols) {
                let button =
                    egui::Button::new(egui::RichText::new(label).strong().color(rgb(color)));
                let clicked = col
                    .add_sized([col.available_width(), 30.0], button)
                    .clicked();
                chosen = chosen.or((clicked || key).then_some(rating));
            }
            chosen
        })
    }

    pub(super) fn render_flashcards_modal(&mut self, ui: &mut egui::Ui) {
        let screen_rect = ui.ctx().content_rect();
        let mut jump_to_page = None;
        let frame = egui::Frame::window(ui.style())
            .fill(rgb(self.theme.bg_elevated))
            .stroke(egui::Stroke::new(1.0, rgb(self.theme.border)))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(16));
        let modal = egui::Modal::new(ui.make_persistent_id("flashcards_trainer_card"))
            .frame(frame)
            .show(ui.ctx(), |ui| {
                let width = (screen_rect.width() - 56.0).clamp(240.0, 600.0);
                let height = (screen_rect.height() - 60.0).clamp(220.0, 508.0);
                ui.set_min_size(egui::vec2(width, height));
                ui.set_max_width(width);
                ui.spacing_mut().item_spacing.y = 5.0;
                let panel_bottom = ui.cursor().top() + height;

                // Top Header Bar — allocate remaining width explicitly so right-to-left never overlaps title
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("󰘸  Flashcards")
                            .strong()
                            .size(16.5)
                            .color(rgb(self.theme.fg_primary)),
                    );

                    let remaining = ui.available_size_before_wrap();
                    ui.allocate_ui_with_layout(
                        remaining,
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui
                                .add_sized([26.0, 24.0], egui::Button::new("󰅖"))
                                .on_hover_text("Close [Esc]")
                                .clicked()
                            {
                                self.show_flashcards_modal = false;
                            }

                            ui.add_space(4.0);

                            if !self.flashcards_deck.is_empty()
                                && ui
                                    .add_sized(
                                        [118.0, 24.0],
                                        egui::Button::new(
                                            egui::RichText::new("󰈇 Export Anki").size(12.0),
                                        ),
                                    )
                                    .on_hover_text(
                                        "Export deck (.tsv) for Anki Desktop / AnkiDroid",
                                    )
                                    .clicked()
                            {
                                self.export_anki_dialog(ui.ctx());
                            }

                            if ui
                                .add_sized(
                                    [80.0, 24.0],
                                    egui::Button::new(egui::RichText::new("󰑐 Refresh").size(12.0)),
                                )
                                .on_hover_text("Re-scan document notes for flashcards")
                                .clicked()
                            {
                                self.open_flashcards_trainer();
                            }

                            ui.menu_button("Help", |ui| {
                                ui.set_max_width(350.0);
                                flashcard_instructions(ui);
                            })
                            .response
                            .on_hover_text("How to write flashcards");
                        },
                    );
                });

                ui.add_space(6.0);
                ui.separator();

                // Empty Deck State
                if self.flashcards_deck.is_empty() {
                    ui.add_space(22.0);
                    ui.heading("No flashcards found");
                    ui.add_space(8.0);
                    egui::Frame::NONE
                        .fill(rgb(self.theme.bg_panel))
                        .stroke(egui::Stroke::new(1.0, rgb(self.theme.border)))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, flashcard_instructions);
                    return;
                }

                // Completed Session State
                if self.flashcard_idx >= self.flashcards_deck.len() {
                    ui.add_space(28.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("󰄬  Deck Review Complete!")
                                .strong()
                                .size(19.0)
                                .color(rgb(self.theme.success)),
                        );
                        ui.add_space(14.0);

                        let (hard, good, easy) = self.flashcard_stats;
                        egui::Frame::NONE
                            .fill(rgb(self.theme.bg_panel))
                            .stroke(egui::Stroke::new(1.0, rgb(self.theme.border)))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(20, 12))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("Again: {}", hard))
                                            .strong()
                                            .color(rgb(self.theme.error)),
                                    );
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new(format!("Good: {}", good))
                                            .strong()
                                            .color(rgb(self.theme.accent)),
                                    );
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new(format!("Easy: {}", easy))
                                            .strong()
                                            .color(rgb(self.theme.success)),
                                    );
                                });
                            });

                        ui.add_space(22.0);
                        if ui
                            .add_sized(
                                [190.0, 36.0],
                                egui::Button::new(
                                    egui::RichText::new("󰑐  Restart Session").strong(),
                                ),
                            )
                            .clicked()
                        {
                            self.open_flashcards_trainer();
                        }
                    });
                    return;
                }

                let total_cards = self.flashcards_deck.len();
                let card = self.flashcards_deck[self.flashcard_idx].clone();
                let progress = (self.flashcard_idx + 1) as f32 / total_cards as f32;

                ui.add_space(6.0);

                // Progress & Page Sync Bar
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Card {} of {}",
                            self.flashcard_idx + 1,
                            total_cards
                        ))
                        .strong()
                        .color(rgb(self.theme.accent)),
                    );

                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);

                    if ui
                        .small_button(format!("󰈙 Go to Page {}", card.page))
                        .on_hover_text(
                            "Jump to this page and hide modal to read (session progress is saved)",
                        )
                        .clicked()
                    {
                        jump_to_page = Some(card.page);
                        self.show_flashcards_modal = false; // Hides modal so you can read the page immediately!
                    }

                    let remaining = ui.available_size_before_wrap();
                    ui.allocate_ui_with_layout(
                        remaining,
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui
                                .checkbox(&mut self.flashcard_sync_slide, "Auto-sync page")
                                .changed()
                                && self.flashcard_sync_slide
                            {
                                jump_to_page = Some(card.page);
                            }
                        },
                    );
                });
                ui.add_space(6.0);

                // Sleek thin progress bar
                let (prog_rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 4.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(
                    prog_rect,
                    egui::CornerRadius::same(2),
                    rgb(self.theme.bg_panel),
                );
                let mut fill_rect = prog_rect;
                fill_rect.set_width(prog_rect.width() * progress.clamp(0.0, 1.0));
                ui.painter().rect_filled(
                    fill_rect,
                    egui::CornerRadius::same(2),
                    rgb(self.theme.accent),
                );

                ui.add_space(5.0);

                // Reserve space for the footer including its separator and spacing.
                const FOOTER_HEIGHT: f32 = 49.0;
                let body_height = (panel_bottom - ui.cursor().top() - FOOTER_HEIGHT).max(32.0);
                let advance_key = self.flashcard_selected_choice.is_some()
                    && flashcard_key_index(ui, &[egui::Key::Enter]).is_some();
                egui::ScrollArea::vertical()
                    .id_salt(("flashcard_body", self.flashcard_attempt))
                    .auto_shrink([false, false])
                    .min_scrolled_height(32.0)
                    .max_height(body_height)
                    .show(ui, |ui| self.render_flashcard_body(ui, &card));

                ui.add_space(4.0);
                ui.separator();
                if let Some(rating) = self.render_flashcard_footer(ui, advance_key)
                    && let Some(page) = self.rate_flashcard(rating)
                {
                    jump_to_page = Some(page);
                }
            });

        if modal.should_close() {
            self.show_flashcards_modal = false;
        }

        if let Some(target_p) = jump_to_page {
            self.go_to_page(target_p, ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(
        app: &mut Lapis,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> Vec<egui::epaint::ClippedShape> {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(560.0, 400.0),
                )),
                events,
                ..Default::default()
            },
            |ui| app.render_flashcards_modal(ui),
        );
        output.textures_delta.clear();
        output.shapes
    }

    fn text_center(shapes: &[egui::epaint::ClippedShape], text: &str) -> egui::Pos2 {
        shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(label) if label.galley.text() == text => {
                    let center = label.pos + label.galley.size() * 0.5;
                    shape.clip_rect.contains(center).then_some(center)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Could not find visible text {text:?}"))
    }

    fn click(app: &mut Lapis, ctx: &egui::Context, pos: egui::Pos2) {
        for pressed in [true, false] {
            draw(
                app,
                ctx,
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
    }

    fn press_key(app: &mut Lapis, ctx: &egui::Context, key: egui::Key) {
        for pressed in [true, false] {
            draw(
                app,
                ctx,
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
    }

    #[test]
    fn multiple_choice_grades_by_answer_and_retries_missed_cards() {
        let _root = crate::test_support::isolated_dir!(
            multiple_choice_grades_by_answer_and_retries_missed_cards
        );
        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        app.notes.insert(
            1,
            "Q: Pick a color\nA: Blue\nA: Violet\nA: Green\nA: Red".into(),
        );
        app.open_flashcards_trainer();
        let first_attempt = app.flashcard_attempt;
        let first_order = app.flashcard_choices.clone();

        draw(&mut app, &ctx, vec![]);
        let shapes = draw(&mut app, &ctx, vec![]);
        click(&mut app, &ctx, text_center(&shapes, "Help"));
        let shapes = draw(&mut app, &ctx, vec![]);
        text_center(&shapes, "Multiple choice");
        click(&mut app, &ctx, text_center(&shapes, "Help"));

        let shapes = draw(&mut app, &ctx, vec![]);
        let wrong = text_center(&shapes, "Violet");
        let next = text_center(&shapes, "Next card");
        let help = text_center(&shapes, "Help");
        let positions = ["Blue", "Violet", "Green", "Red"].map(|name| text_center(&shapes, name));
        assert_eq!(first_order, app.flashcard_choices);
        click(&mut app, &ctx, wrong);
        assert_eq!(app.flashcard_selected_choice, Some(1));
        let shapes = draw(&mut app, &ctx, vec![]);
        text_center(&shapes, "✓");
        assert_eq!(text_center(&shapes, "Next card"), next);
        assert_eq!(text_center(&shapes, "Help"), help);
        assert_eq!(
            ["Blue", "Violet", "Green", "Red"].map(|name| text_center(&shapes, name)),
            positions
        );

        click(&mut app, &ctx, text_center(&shapes, "Next card"));
        assert_eq!(app.flashcard_stats, (1, 0, 0));
        assert_eq!(app.flashcard_idx, 0);
        assert_eq!(app.flashcard_attempt, first_attempt + 1);
        assert_eq!(app.flashcard_selected_choice, None);

        press_key(&mut app, &ctx, egui::Key::Num9);
        assert_eq!(app.flashcard_selected_choice, None);

        // Number keys follow the display order, even when the correct answer moves.
        app.flashcard_choices = vec![3, 0, 1, 2];
        press_key(&mut app, &ctx, egui::Key::Num2);
        assert_eq!(app.flashcard_selected_choice, Some(0));
        press_key(&mut app, &ctx, egui::Key::Num1);
        assert_eq!(app.flashcard_selected_choice, Some(0));
        press_key(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(app.flashcard_stats, (1, 1, 0));
        assert_eq!(app.flashcard_idx, 1);
    }

    #[test]
    fn overflowing_cards_scroll_inside_a_fixed_panel() {
        let _root =
            crate::test_support::isolated_dir!(overflowing_cards_scroll_inside_a_fixed_panel);
        let ctx = egui::Context::default();
        let mut app = Lapis::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        let mut notes =
            String::from("Q: Short question\nA: Yes\nA: No\n\nQ: Long question\nA: First choice");
        for number in 2..=12 {
            notes.push_str(&format!("\nA: Choice {number}"));
        }
        notes.push_str("\n\nFree recall :: One answer");
        app.notes.insert(1, notes);
        app.open_flashcards_trainer();
        draw(&mut app, &ctx, vec![]);
        let initial = draw(&mut app, &ctx, vec![]);
        let help = text_center(&initial, "Help");
        let next = text_center(&initial, "Next card");
        let stable_controls = |shapes: &[egui::epaint::ClippedShape]| {
            assert_eq!(text_center(shapes, "Help"), help);
            assert_eq!(text_center(shapes, "Next card"), next);
        };

        app.rate_flashcard(Rating::Good);
        let long = draw(&mut app, &ctx, vec![]);
        stable_controls(&long);
        let question = text_center(&long, "Long question");
        draw(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(question),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -200.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let scrolled = draw(&mut app, &ctx, vec![]);
        stable_controls(&scrolled);
        assert!(scrolled.iter().all(|shape| match &shape.shape {
            egui::Shape::Text(label) if label.galley.text() == "Long question" => {
                !shape
                    .clip_rect
                    .contains(label.pos + label.galley.size() * 0.5)
            }
            _ => true,
        }));

        app.rate_flashcard(Rating::Good);
        let recall = draw(&mut app, &ctx, vec![]);
        assert_eq!(text_center(&recall, "Help"), help);
        let reveal = text_center(&recall, "Show Answer [Space]");
        assert!((reveal.y - next.y).abs() < 1.0);
        click(&mut app, &ctx, reveal);
        let revealed = draw(&mut app, &ctx, vec![]);
        text_center(&revealed, "One answer");
        assert!((text_center(&revealed, "Easy [3]").y - next.y).abs() < 1.0);
    }
}
