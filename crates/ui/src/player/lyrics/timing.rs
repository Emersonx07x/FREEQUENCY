use crate::player::PlayerUi;
use gtk::glib;
use playback::TransportStatus;
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
impl PlayerUi {
    pub fn cancel_scheduled_lyrics_highlight(&self) {
        let Some(lyrics) = self.selected_lyrics() else {
            return;
        };
        if let Some(source) = lyrics.timing_source.borrow_mut().take() {
            source.remove();
        }
    }
    pub fn schedule_next_lyrics_highlight(
        self: &Rc<Self>,
        position_millis: u64,
        observed_at: Instant,
        lyrics_position_millis: i128,
    ) {
        if !self.lyrics_surface_visible() {
            return;
        }
        // Receiver positions anchor the same animation clock as local playback;
        // waiting for every remote poll makes karaoke advance in visible steps.
        let Some(rate) = self
            .selected_playback()
            .as_deref()
            .filter(|player| player.transport.state == TransportStatus::Playing)
            .map(|player| player.transport.playback_rate)
        else {
            return;
        };

        if self.visible_lyrics().is_none() {
            return;
        }
        let Some(lyrics) = self.selected_lyrics() else {
            return;
        };
        let Some(shell) = self.shell() else {
            return;
        };
        let karaoke = shell
            .settings
            .current
            .borrow()
            .lyrics
            .preferences
            .karaoke_mode;
        let next_position = match &*lyrics.projection.borrow() {
            rufin_core::lyrics::CurrentLyrics::Ready {
                content: Some(rufin_core::lyrics::CurrentLyricsContent::Document { prepared, .. }),
                ..
            } => prepared.timing.next_after(lyrics_position_millis, karaoke),
            _ => None,
        };
        let Some(next_position_millis) = next_position else {
            return;
        };
        // Compute the deadline from the original playback anchor, not from
        // the earlier highlight calculation. Updating the rows may have taken
        // time, especially on a busy fullscreen surface.
        drop(lyrics);
        let anchor_lyrics_position = self.lyrics_position_millis(position_millis);
        let Some(delay) = deadline_delay(
            next_position_millis,
            anchor_lyrics_position,
            observed_at.elapsed(),
            rate,
        ) else {
            return;
        };

        let shell = Rc::clone(self);
        let source = glib::timeout_add_local_once(delay, move || {
            let Some(lyrics) = shell.selected_lyrics() else {
                return;
            };
            let _source = lyrics.timing_source.borrow_mut().take();
            drop(lyrics);
            // Keep the original position/time anchor across ticks. Adding the
            // requested delay loses time whenever the GTK main loop runs late.
            shell.update_lyrics_highlight_at(position_millis, observed_at);
        });
        let Some(lyrics) = self.selected_lyrics() else {
            source.remove();
            return;
        };
        if let Some(previous_source) = lyrics.timing_source.borrow_mut().replace(source) {
            previous_source.remove();
        }
    }
}

/// Remaining real time to the next lyric timestamp, based on the original
/// playback anchor. A late frame must not add its processing cost to the timer.
fn deadline_delay(
    next_position_millis: u64,
    anchor_lyrics_position: i128,
    elapsed: Duration,
    rate: f64,
) -> Option<Duration> {
    if !rate.is_finite() || rate <= 0.0 {
        return None;
    }
    let interval =
        u64::try_from((i128::from(next_position_millis) - anchor_lyrics_position).max(0)).ok()?;
    let deadline = Duration::from_millis(interval).div_f64(rate);
    // GLib timers have millisecond granularity; avoid a zero-delay retry when
    // a fractional millisecond remains.
    Some(
        deadline
            .saturating_sub(elapsed)
            .max(Duration::from_millis(1)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lyric_deadline_accounts_for_ui_work() {
        assert_eq!(
            deadline_delay(1_500, 1_000, Duration::from_millis(120), 1.0),
            Some(Duration::from_millis(380)),
        );
        assert_eq!(
            deadline_delay(1_500, 1_000, Duration::from_millis(550), 1.0),
            Some(Duration::from_millis(1)),
        );
    }

    #[test]
    fn lyric_deadline_respects_rate_and_offset_anchor() {
        assert_eq!(
            deadline_delay(2_000, 1_200, Duration::from_millis(150), 2.0),
            Some(Duration::from_millis(250)),
        );
        assert_eq!(
            deadline_delay(200, -100, Duration::from_millis(100), 0.5),
            Some(Duration::from_millis(500)),
        );
        assert_eq!(deadline_delay(200, 0, Duration::ZERO, 0.0), None);
    }
}
