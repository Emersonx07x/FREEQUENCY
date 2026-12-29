//! The bottom bar's sleep timer: its button, with the time left while it runs, and its popover.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adw::prelude::*;
use gtk::glib;
use localization::{tr, tr_with};
use playback::{SleepTimerChoice, SleepTimerView};
use rufin_core::playback::{
    SLEEP_TIMER_MINUTES, SLEEP_TIMER_MOST_MINUTES, SLEEP_TIMER_MOST_TRACKS, SLEEP_TIMER_TRACKS,
    SleepTimerRequest, sleep_timer_text,
};

use rufin_core::settings::app::FreequencySleepTimerPreferences;

use crate::widgets::localization::{bind_widget_accessible_label, bind_widget_tooltip};

/// What the popover holds before a choice: 30 minutes, or the end of this track.
const DEFAULT_MINUTES: u32 = 30;
const DEFAULT_TRACKS: u32 = 1;

/// Separate session drafts: switching units never overwrites the other value.
#[derive(Clone, Copy)]
struct TimerDraft {
    minutes: u32,
    tracks: u32,
    finish_track: bool,
}

impl Default for TimerDraft {
    fn default() -> Self {
        Self { minutes: DEFAULT_MINUTES, tracks: DEFAULT_TRACKS, finish_track: false }
    }
}

impl TimerDraft {
    fn remember(&mut self, choice: SleepTimerChoice) {
        match choice {
            SleepTimerChoice::Minutes { minutes } => self.minutes = minutes,
            SleepTimerChoice::Tracks { tracks } => self.tracks = tracks,
        }
    }
    fn value(self, tracks: bool) -> u32 {
        if tracks { self.tracks } else { self.minutes }
    }
}

pub struct SleepTimerControl {
    button: gtk::MenuButton,
    popover: gtk::Popover,
    editor: gtk::Widget,
    active_indicator_only: Cell<bool>,
    label: gtk::Label,
    title: gtk::Label,
    running: gtk::Box,
    countdown: gtk::Label,
    caption: gtk::Label,
    extend: gtk::Button,
    mode: adw::ToggleGroup,
    presets: gtk::Grid,
    /// The preset buttons and their values; the one matching the value is highlighted.
    preset_buttons: RefCell<Vec<(u32, gtk::Button)>>,
    custom: gtk::SpinButton,
    custom_row: adw::ActionRow,
    finish_track: adw::SwitchRow,
    fade: adw::SwitchRow,
    preset_edit: gtk::Button,
    preferences: RefCell<FreequencySleepTimerPreferences>,
    save_preferences: RefCell<Option<Box<dyn Fn(FreequencySleepTimerPreferences) -> FreequencySleepTimerPreferences>>>,
    warning: RefCell<Option<Box<dyn Fn()>>>,
    warned: Cell<bool>,
    timer: Cell<Option<SleepTimerView>>,
    draft: Cell<TimerDraft>,
    /// The room the bar leaves beside its actions, for the time left beside the moon.
    spare: Cell<i32>,
    updating: Cell<bool>,
    tick: RefCell<Option<glib::SourceId>>,
    request: RefCell<Option<Box<dyn Fn(SleepTimerRequest)>>>,
}

fn now_unix_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

fn counts_tracks(mode: &adw::ToggleGroup) -> bool {
    mode.active_name().as_deref() == Some("tracks")
}

fn timer_indicator_visible(active_only: bool, active: bool) -> bool {
    !active_only || active
}

impl SleepTimerControl {
    pub fn new(button: &gtk::MenuButton) -> Rc<Self> {
        let resource = "player/sleep_timer.ui";
        let builder = crate::ui_resource::builder(resource);
        crate::objects!(builder, resource, {
            popover: gtk::Popover,
            title: gtk::Label,
            running: gtk::Box,
            countdown: gtk::Label,
            caption: gtk::Label,
            extend: gtk::Button,
            off: gtk::Button,
            mode: adw::ToggleGroup,
            presets: gtk::Grid,
            custom: gtk::SpinButton,
            custom_row: adw::ActionRow,
            start: gtk::Button,
            finish_track: adw::SwitchRow,
            fade: adw::SwitchRow,
            preset_edit: gtk::Button,
        });
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        content.set_halign(gtk::Align::Center);
        content.append(&gtk::Image::from_icon_name("rufin-sleep-timer-symbolic"));
        let label = gtk::Label::new(None);
        label.add_css_class("sleep-timer-button-label");
        label.add_css_class("numeric");
        label.set_visible(false);
        content.append(&label);
        button.set_child(Some(&content));
        button.set_popover(Some(&popover));
        let editor = popover.child().expect("sleep timer editor");
        bind_widget_tooltip(button, "Sleep timer");
        bind_widget_accessible_label(button, "Sleep timer");

        let control = Rc::new(Self {
            button: button.clone(),
            popover: popover.clone(),
            editor,
            active_indicator_only: Cell::new(false),
            label,
            title,
            running,
            countdown,
            caption,
            extend: extend.clone(),
            mode: mode.clone(),
            presets,
            preset_buttons: RefCell::new(Vec::new()),
            custom: custom.clone(),
            custom_row: custom_row.clone(),
            finish_track: finish_track.clone(),
            fade: fade.clone(),
            preset_edit: preset_edit.clone(),
            preferences: RefCell::new(FreequencySleepTimerPreferences::default()),
            save_preferences: RefCell::new(None),
            warning: RefCell::new(None),
            warned: Cell::new(false),
            timer: Cell::new(None),
            draft: Cell::new(TimerDraft::default()),
            spare: Cell::new(0),
            updating: Cell::new(false),
            tick: RefCell::new(None),
            request: RefCell::new(None),
        });
        let weak = Rc::downgrade(&control);
        let on = move |apply: fn(&Self)| {
            let weak = weak.clone();
            move || {
                if let Some(control) = weak.upgrade() {
                    apply(&control);
                }
            }
        };
        let extend_action = on(|control| control.send(SleepTimerRequest::Extend));
        extend.connect_clicked(move |_| extend_action());
        let off_action = on(|control| {
            control.dismiss_editor();
            control.send(SleepTimerRequest::Off);
        });
        off.connect_clicked(move |_| off_action());
        let start_action = on(Self::start_custom);
        start.connect_clicked(move |_| start_action());
        let preset_action = on(Self::toggle_custom_preset);
        preset_edit.connect_clicked(move |_| preset_action());
        let value_action = on(Self::custom_changed);
        custom.connect_value_changed(move |_| value_action());
        let mode_action = on(Self::show_mode);
        mode.connect_active_name_notify(move |_| mode_action());
        let finish_action = on(Self::finish_track_changed);
        finish_track.connect_active_notify(move |_| finish_action());
        // Opening shows the running timer's kind.
        let opened = on(|control| {
            control.restore_editor();
            control.show_timer_kind();
        });
        popover.connect_show(move |_| opened());
        control.show_mode();
        control.update(None);
        control
    }

    pub fn button(&self) -> &gtk::MenuButton {
        &self.button
    }

    /// Extras borrows the original editor; both entries share one timer,
    /// one draft and one set of callbacks. Never attach a widget twice.
    pub(super) fn lend_editor(&self, host: &gtk::Box) {
        if self.editor.parent().as_ref() == Some(host.upcast_ref()) {
            return;
        }
        self.button.popdown();
        self.restore_editor();
        self.popover.set_child(None::<&gtk::Widget>);
        host.append(&self.editor);
        self.show_timer_kind();
        self.refresh();
    }

    fn restore_editor(&self) {
        if self.popover.child().as_ref() == Some(&self.editor) {
            return;
        }
        if let Some(host) = self.editor.parent().and_downcast::<gtk::Box>() {
            host.remove(&self.editor);
        }
        if self.editor.parent().is_none() {
            self.popover.set_child(Some(&self.editor));
        }
    }

    /// An old Extras popup must not reclaim an editor from a newer popup.
    pub(super) fn restore_from_extras(&self, host: &gtk::Box) {
        if self.editor.parent().as_ref() == Some(host.upcast_ref()) {
            self.restore_editor();
        }
    }

    fn dismiss_editor(&self) {
        if let Some(popup) = self.editor.ancestor(gtk::Popover::static_type())
            .and_downcast::<gtk::Popover>()
        {
            popup.popdown();
        }
    }

    /// The desktop dock uses Extras while idle; other layouts keep their
    /// original direct access until their own layout integration.
    pub(super) fn set_active_indicator_only(&self, enabled: bool) {
        self.active_indicator_only.set(enabled);
        self.sync_indicator_visibility();
    }

    fn sync_indicator_visibility(&self) {
        self.button.set_visible(timer_indicator_visible(
            self.active_indicator_only.get(), self.timer.get().is_some(),
        ));
    }

    pub fn connect_request(&self, request: impl Fn(SleepTimerRequest) + 'static) {
        *self.request.borrow_mut() = Some(Box::new(request));
    }

    pub(super) fn bind_preferences(
        &self,
        mut preferences: FreequencySleepTimerPreferences,
        save: impl Fn(FreequencySleepTimerPreferences) -> FreequencySleepTimerPreferences + 'static,
        warning: impl Fn() + 'static,
    ) {
        preferences.sanitize();
        self.draft.set(TimerDraft {
            minutes: preferences.minutes, tracks: preferences.tracks,
            finish_track: preferences.finish_track,
        });
        self.fade.set_active(preferences.fade);
        let tracks = preferences.tracks_mode;
        self.preferences.replace(preferences);
        self.save_preferences.replace(Some(Box::new(save)));
        self.warning.replace(Some(Box::new(warning)));
        self.mode.set_active_name(Some(if tracks { "tracks" } else { "time" }));
        self.show_mode();
    }

    fn save_preferences(&self, preferences: FreequencySleepTimerPreferences) {
        let committed = self.save_preferences.borrow().as_ref()
            .map(|save| save(preferences.clone())).unwrap_or(preferences);
        self.preferences.replace(committed);
    }

    fn toggle_custom_preset(&self) {
        let tracks = counts_tracks(&self.mode);
        let value = self.custom.value().round() as u32;
        let mut preferences = self.preferences.borrow().clone();
        preferences.toggle_preset(tracks, value);
        self.save_preferences(preferences);
        self.show_mode();
        self.custom.set_value(f64::from(value));
    }

    fn send(&self, request: SleepTimerRequest) {
        if let Some(send) = self.request.borrow().as_ref() {
            send(request);
        }
    }

    fn start(&self, choice: SleepTimerChoice) {
        let mut draft = self.draft.get();
        draft.remember(choice);
        if matches!(choice, SleepTimerChoice::Minutes { .. }) {
            draft.finish_track = self.finish_track.is_active();
        }
        self.draft.set(draft);
        let mut preferences = self.preferences.borrow().clone();
        preferences.minutes = draft.minutes;
        preferences.tracks = draft.tracks;
        preferences.finish_track = draft.finish_track;
        preferences.tracks_mode = matches!(choice, SleepTimerChoice::Tracks { .. });
        preferences.fade = self.fade.is_active();
        self.save_preferences(preferences);
        self.warned.set(false);
        self.dismiss_editor();
        let finish_track = matches!(choice, SleepTimerChoice::Minutes { .. })
            && self.finish_track.is_active();
        self.send(if self.fade.is_active() {
            SleepTimerRequest::Start { choice, finish_track }
        } else {
            SleepTimerRequest::StartWithoutFade { choice, finish_track }
        });
    }

    fn start_custom(&self) {
        let value = self.custom.value().round().max(1.0) as u32;
        self.start(if counts_tracks(&self.mode) {
            SleepTimerChoice::Tracks { tracks: value }
        } else {
            SleepTimerChoice::Minutes { minutes: value }
        });
    }

    fn finish_track_changed(&self) {
        if self.updating.get() {
            return;
        }
        let mut draft = self.draft.get();
        draft.finish_track = self.finish_track.is_active();
        self.fade.set_sensitive(!draft.finish_track);
        self.draft.set(draft);
        if let Some(SleepTimerView {
            choice: SleepTimerChoice::Minutes { .. },
            ..
        }) = self.timer.get()
        {
            self.send(SleepTimerRequest::FinishTrack {
                enabled: self.finish_track.is_active(),
            });
        }
    }

    /// The presets and the custom value of the chosen kind.
    fn show_mode(&self) {
        let tracks = counts_tracks(&self.mode);
        while let Some(child) = self.presets.first_child() {
            self.presets.remove(&child);
        }
        self.preset_buttons.borrow_mut().clear();
        let mut column = 0;
        let mut row = 0;
        let mut choices: Vec<(SleepTimerChoice, String)> = if tracks {
            SLEEP_TIMER_TRACKS
                .iter()
                .map(|&tracks| {
                    let label = if tracks == 1 {
                        tr("End of this track")
                    } else {
                        tracks.to_string()
                    };
                    (SleepTimerChoice::Tracks { tracks }, label)
                })
                .collect()
        } else {
            SLEEP_TIMER_MINUTES
                .iter()
                .map(|&minutes| {
                    (
                        SleepTimerChoice::Minutes { minutes },
                        tr_with("{minutes} min", &[("minutes", &minutes.to_string())]),
                    )
                })
                .collect()
        };
        choices.extend(self.preferences.borrow().custom_presets(tracks).iter().map(|&value| {
            if tracks {
                (SleepTimerChoice::Tracks { tracks: value }, value.to_string())
            } else {
                (SleepTimerChoice::Minutes { minutes: value },
                    tr_with("{minutes} min", &[("minutes", &value.to_string())]))
            }
        }));
        for (choice, label) in choices {
            let width = if choice == (SleepTimerChoice::Tracks { tracks: 1 }) {
                2
            } else {
                1
            };
            if column + width > 4 {
                column = 0;
                row += 1;
            }
            let value = match choice {
                SleepTimerChoice::Minutes { minutes } => minutes,
                SleepTimerChoice::Tracks { tracks } => tracks,
            };
            let button = gtk::Button::with_label(&label);
            // A preset fills the value; Start starts it.
            let custom = self.custom.downgrade();
            button.connect_clicked(move |_| {
                if let Some(custom) = custom.upgrade() {
                    custom.set_value(f64::from(value));
                }
            });
            self.presets.attach(&button, column, row, width, 1);
            self.preset_buttons.borrow_mut().push((value, button));
            column += width;
        }
        // The running timer's value, or the independent session draft.
        let value = match self.timer.get().map(|timer| timer.choice) {
            Some(SleepTimerChoice::Minutes { minutes }) if !tracks => minutes,
            Some(SleepTimerChoice::Tracks { tracks: count }) if tracks => count,
            _ => self.draft.get().value(tracks),
        };
        self.updating.set(true);
        self.custom.adjustment().set_upper(f64::from(if tracks {
            SLEEP_TIMER_MOST_TRACKS
        } else {
            SLEEP_TIMER_MOST_MINUTES
        }));
        self.custom.set_value(f64::from(value));
        self.custom_row
            .set_title(&tr(if tracks { "Tracks" } else { "Minutes" }));
        self.finish_track.set_visible(!tracks);
        self.fade.set_visible(!tracks);
        if !tracks {
            let finish = self.timer.get()
                .filter(|timer| matches!(timer.choice, SleepTimerChoice::Minutes { .. }))
                .map_or(self.draft.get().finish_track, |timer| timer.finish_track);
            self.finish_track.set_active(finish);
            self.fade.set_sensitive(!finish);
        }
        self.updating.set(false);
        self.highlight_preset();
    }

    fn custom_changed(&self) {
        if self.updating.get() {
            return;
        }
        let value = self.custom.value().round().max(1.0) as u32;
        let mut draft = self.draft.get();
        draft.remember(if counts_tracks(&self.mode) {
            SleepTimerChoice::Tracks { tracks: value }
        } else {
            SleepTimerChoice::Minutes { minutes: value }
        });
        self.draft.set(draft);
        self.highlight_preset();
    }

    fn highlight_preset(&self) {
        let value = self.custom.value().round() as u32;
        let tracks = counts_tracks(&self.mode);
        let preferences = self.preferences.borrow();
        let saved = preferences.custom_presets(tracks);
        let builtin = if tracks { SLEEP_TIMER_TRACKS.contains(&value) }
            else { SLEEP_TIMER_MINUTES.contains(&value) };
        let removable = saved.contains(&value);
        self.preset_edit.set_label(&tr(if removable { "Remove timer preset" } else { "Save timer preset" }));
        self.preset_edit.set_sensitive(!builtin &&
            (removable || saved.len() < FreequencySleepTimerPreferences::MAX_CUSTOM_PRESETS));
        for (preset, button) in self.preset_buttons.borrow().iter() {
            if *preset == value {
                button.add_css_class("suggested-action");
            } else {
                button.remove_css_class("suggested-action");
            }
        }
    }

    fn show_timer_kind(&self) {
        if let Some(timer) = self.timer.get() {
            let kind = match timer.choice {
                SleepTimerChoice::Minutes { .. } => "time",
                SleepTimerChoice::Tracks { .. } => "tracks",
            };
            if self.mode.active_name().as_deref() != Some(kind) {
                // The mode's notify shows its presets.
                self.mode.set_active_name(Some(kind));
                return;
            }
        }
        self.show_mode();
    }

    pub fn set_spare_width(&self, spare: i32) {
        self.spare.set(spare);
        self.refresh();
    }

    pub fn update(self: &Rc<Self>, timer: Option<SleepTimerView>) {
        let changed = self.timer.get().map(|timer| timer.choice) != timer.map(|timer| timer.choice);
        let previous = self.timer.replace(timer);
        if changed || match (previous, timer) {
            (Some(old), Some(new)) => new.tracks_left > old.tracks_left
                || (matches!(new.choice, SleepTimerChoice::Minutes { .. })
                    && new.ends_at_unix_millis > old.ends_at_unix_millis),
            _ => false,
        } {
            self.warned.set(false);
        }
        self.sync_indicator_visibility();
        self.running.set_visible(timer.is_some());
        self.title.set_visible(timer.is_none());
        self.updating.set(true);
        if let Some(timer) = timer {
            let mut draft = self.draft.get();
            if changed {
                draft.remember(timer.choice);
            }
            if matches!(timer.choice, SleepTimerChoice::Minutes { .. }) {
                draft.finish_track = timer.finish_track;
                self.finish_track.set_active(timer.finish_track);
            }
            self.draft.set(draft);
        }
        self.updating.set(false);
        if changed {
            self.show_timer_kind();
        }
        let ticking = timer.is_some_and(|timer| timer.ends_at_unix_millis.is_some());
        let mut tick = self.tick.borrow_mut();
        if ticking && tick.is_none() {
            let weak = Rc::downgrade(self);
            *tick = Some(glib::timeout_add_local(
                Duration::from_secs(1),
                move || match weak.upgrade() {
                    Some(control) => {
                        control.refresh();
                        glib::ControlFlow::Continue
                    }
                    None => glib::ControlFlow::Break,
                },
            ));
        } else if !ticking && let Some(source) = tick.take() {
            source.remove();
        }
        drop(tick);
        self.refresh();
    }

    fn refresh(&self) {
        let Some(timer) = self.timer.get() else {
            self.button.remove_css_class("sleep-timer-active");
            self.button.remove_css_class("sleep-timer-wide");
            self.label.set_visible(false);
            bind_widget_tooltip(&self.button, "Sleep timer");
            return;
        };
        let now = now_unix_millis();
        if !self.warned.get() && warning_due(timer, now) {
            self.warned.set(true);
            if let Some(warning) = self.warning.borrow().as_ref() {
                warning();
            }
        }
        let text = sleep_timer_text(timer, now);
        self.button.add_css_class("sleep-timer-active");
        // The pill adds the text, its gap and its padding to the round button.
        let (text_width, _) = self
            .label
            .create_pango_layout(Some(&text.short))
            .pixel_size();
        let wide = !text.short.is_empty() && self.spare.get() >= text_width + 6 + 18;
        if wide {
            self.button.add_css_class("sleep-timer-wide");
        } else {
            self.button.remove_css_class("sleep-timer-wide");
        }
        self.label.set_text(&text.short);
        self.label.set_visible(wide);
        self.button
            .set_tooltip_text(Some(&format!("{}\n{}", tr("Sleep timer"), text.caption)));
        self.countdown.set_text(&text.countdown);
        self.caption.set_text(&text.caption);
        self.caption.set_visible(!text.caption.is_empty());
        self.extend.set_label(&text.extend);
    }
}

/// Only a known countdown within its last minute. Unknown track durations
/// and paused track timers do not produce speculative warnings.
fn warning_due(timer: SleepTimerView, now: i64) -> bool {
    timer.ends_at_unix_millis.is_some_and(|end| {
        let remaining = end.saturating_sub(now);
        remaining > 0 && remaining <= 60_000
    })
}

impl Drop for SleepTimerControl {
    fn drop(&mut self) {
        if let Some(source) = self.tick.take() {
            source.remove();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_sleep_timer_warning_threshold() {
        let timer = SleepTimerView {
            choice: SleepTimerChoice::Minutes { minutes: 5 },
            finish_track: false, tracks_left: 0, ends_at_unix_millis: Some(300_000),
        };
        assert!(!warning_due(timer, 239_999));
        assert!(warning_due(timer, 240_000));
        assert!(!warning_due(timer, 300_000));
    }

    #[test]
    fn freequency_sleep_timer_indicator_keeps_legacy_access_and_hides_idle_dock_moon() {
        assert!(timer_indicator_visible(false, false));
        assert!(timer_indicator_visible(false, true));
        assert!(!timer_indicator_visible(true, false));
        assert!(timer_indicator_visible(true, true));
    }

    #[test]
    fn freequency_sleep_timer_session_drafts_keep_independent_units() {
        let mut draft = TimerDraft::default();
        assert_eq!((draft.value(false), draft.value(true)), (30, 1));
        draft.remember(SleepTimerChoice::Minutes { minutes: 47 });
        draft.finish_track = true;
        draft.remember(SleepTimerChoice::Tracks { tracks: 5 });
        assert_eq!((draft.value(false), draft.value(true)), (47, 5));
        assert!(draft.finish_track);
    }
}
