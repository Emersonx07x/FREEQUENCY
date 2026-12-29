use super::Shell;
use adw::prelude::*;
use rufin_core::settings::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH, sanitized_window_size};

pub(crate) fn initial_window_size(width: Option<i32>, height: Option<i32>) -> (i32, i32) {
    sanitized_window_size(width, height).unwrap_or((DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT))
}

/// Keep the pre-fullscreen state independent of fullscreen's allocated size.
/// A new mode request invalidates an older deferred restoration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FullscreenReturn {
    Maximized,
    Normal(Option<(i32, i32)>),
}

impl FullscreenReturn {
    pub(super) fn capture(maximized: bool, width: i32, height: i32) -> Self {
        if maximized {
            Self::Maximized
        } else {
            Self::Normal(sanitized_window_size(Some(width), Some(height)))
        }
    }
}

#[derive(Default)]
pub(super) struct FullscreenRestore {
    target: Option<FullscreenReturn>,
    generation: u64,
}

impl FullscreenRestore {
    pub(super) fn entering(&mut self, target: FullscreenReturn) {
        self.generation = self.generation.wrapping_add(1);
        // A quick re-entry before the previous exit settles must not capture
        // the intermediate fullscreen geometry as the normal window size.
        if self.target.is_none() {
            self.target = Some(target);
        }
    }

    pub(super) fn pending(&self) -> Option<u64> {
        self.target.map(|_| self.generation)
    }

    pub(super) fn finish(&mut self, generation: u64) -> Option<FullscreenReturn> {
        if self.generation != generation {
            return None;
        }
        self.target.take()
    }
}

impl Shell {
    pub(crate) fn save_window_state(&self) {
        self.player_ui.save_sidebar_panel_sizes();
        if self.chrome.window.is_maximized() || self.chrome.window.is_fullscreen() {
            return;
        }
        let Some((width, height)) = sanitized_window_size(
            Some(self.chrome.window.width()),
            Some(self.chrome.window.height()),
        ) else {
            return;
        };

        self.settings
            .update_app_settings("window state", |settings| {
                if settings.window_width == Some(width) && settings.window_height == Some(height) {
                    return false;
                }
                settings.window_width = Some(width);
                settings.window_height = Some(height);
                true
            });
    }
}

#[cfg(test)]
mod tests {
    use super::{FullscreenRestore, FullscreenReturn};

    #[test]
    fn freequency_window_fullscreen_preserves_maximized_and_normal_size() {
        let mut state = FullscreenRestore::default();
        state.entering(FullscreenReturn::capture(true, 1920, 1080));
        let generation = state.pending().unwrap();
        assert_eq!(state.finish(generation), Some(FullscreenReturn::Maximized));
        assert_eq!(state.finish(generation), None);
        state.entering(FullscreenReturn::capture(false, 1200, 720));
        let generation = state.pending().unwrap();
        assert_eq!(
            state.finish(generation),
            Some(FullscreenReturn::Normal(Some((1200, 720))))
        );
        assert_eq!(
            FullscreenReturn::capture(false, 1, 1),
            FullscreenReturn::Normal(None)
        );
    }

    #[test]
    fn freequency_window_fullscreen_ignores_stale_exit_after_reentry() {
        let mut state = FullscreenRestore::default();
        state.entering(FullscreenReturn::capture(true, 1920, 1080));
        let stale = state.pending().unwrap();
        state.entering(FullscreenReturn::capture(false, 1920, 1080));
        assert_eq!(state.finish(stale), None);
        let current = state.pending().unwrap();
        assert_eq!(state.finish(current), Some(FullscreenReturn::Maximized));
    }
}
