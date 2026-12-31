//! eframe (`persistence` feature) saves and restores the window. This fills two gaps: it only
//! refreshes the windowed geometry when it saves, and it would also reopen in fullscreen.

use eframe::egui;
use std::time::Duration;

/// eframe's storage key for the window settings.
const WINDOW_KEY: &str = "window";

/// How often eframe may save while the app is repainting.
pub const SAVE_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct WindowTracker {
    /// Maximized state the last time the window was not fullscreen.
    maximized: bool,
    rects: Option<(egui::Rect, Option<egui::Rect>)>,
}

impl WindowTracker {
    pub fn new(storage: Option<&dyn eframe::Storage>) -> Self {
        let saved = storage.and_then(|s| s.get_string(WINDOW_KEY));
        Self {
            maximized: saved.is_some_and(|s| s.contains("maximized:true")),
            rects: None,
        }
    }

    /// Ask for one more frame after a resize or move, so that eframe saves the result.
    pub fn watch(&mut self, ctx: &egui::Context) {
        let rects = Some(ctx.input(|i| (i.viewport_rect(), i.viewport().outer_rect)));
        if self.rects != rects {
            self.rects = rects;
            ctx.request_repaint_after(SAVE_INTERVAL + Duration::from_millis(100));
        }
    }

    /// Runs after eframe has stored the settings. Fullscreen belongs to F11 and slideshows,
    /// so the app reopens in the windowed or maximized mode it had before.
    pub fn on_save(&mut self, storage: &mut dyn eframe::Storage) {
        // eframe keeps the settings fields private, so patch the serialized text.
        let Some(saved) = storage.get_string(WINDOW_KEY) else {
            return;
        };
        if !saved.contains("fullscreen:true") {
            self.maximized = saved.contains("maximized:true");
            return;
        }
        let maximized = format!("maximized:{}", self.maximized);
        let saved = saved
            .replace("fullscreen:true", "fullscreen:false")
            .replace("maximized:true", &maximized)
            .replace("maximized:false", &maximized);
        storage.set_string(WINDOW_KEY, saved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::Storage as _;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Memory(HashMap<String, String>);

    impl eframe::Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    fn settings(fullscreen: bool, maximized: bool) -> String {
        format!("(normal_geometry:(),fullscreen:{fullscreen},maximized:{maximized})")
    }

    #[test]
    fn fullscreen_is_replaced_by_the_mode_before_it() {
        for maximized in [true, false] {
            let mut storage = Memory::default();
            let mut tracker = WindowTracker::default();
            tracker.on_save(&mut storage);
            assert!(storage.0.is_empty());

            storage.set_string(WINDOW_KEY, settings(false, maximized));
            tracker.on_save(&mut storage);
            // Some window managers drop the maximized flag while fullscreen.
            storage.set_string(WINDOW_KEY, settings(true, !maximized));
            tracker.on_save(&mut storage);
            assert_eq!(storage.0[WINDOW_KEY], settings(false, maximized));
        }
    }

    #[test]
    fn the_saved_mode_is_loaded_at_startup() {
        let mut storage = Memory::default();
        storage.set_string(WINDOW_KEY, settings(false, true));
        assert!(WindowTracker::new(Some(&storage)).maximized);
    }
}
