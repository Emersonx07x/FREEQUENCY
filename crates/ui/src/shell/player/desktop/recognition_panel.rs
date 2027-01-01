//! One on-demand recognition controller for all three entry points. This stage
//! reads the local transport and active Windows media-session metadata; it does not record audio.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

use adw::prelude::*;
use desktop_integration::recognition::{ExternalTrack, RecognitionBatch, RecognitionError, identify_external_sessions, merge_own_session, supplied_track};
use gtk::{gdk, gio, glib};
use localization::tr;
use library::{Catalog, RecognitionMatch, RecognitionQuery, TrackView};
use rufin_core::playback::{PlayRequest, QueuePlacement};
use rufin_core::settings::app::{FreequencyDiscovery, FREEQUENCY_RECOGNITION_CLOSE_OPTIONS};
use rufin_core::artwork::ArtworkBinding;
use std::time::Duration;

use crate::shell::shell::Shell;

#[derive(Default)]
pub(super) struct RecognitionState {
    panel: RefCell<Option<Rc<RecognitionPanel>>>,
    running: RefCell<Option<Arc<AtomicBool>>>,
}

enum RecognitionHost {
    Anchored(gtk::Popover),
    Tray(gtk::Window),
}

struct RecognitionPanel {
    host: RecognitionHost,
    anchor: Cell<Option<(i32, i32, i32, i32)>>,
    result_generation: Cell<u64>,
    status: gtk::Label,
    results: gtk::Box,
    scroller: gtk::ScrolledWindow,
    retry: gtk::Button,
    cancel: gtk::Button,
    history: gtk::Button,
    history_search: gtk::SearchEntry,
    history_cards: RefCell<Vec<(FreequencyDiscovery, gtk::Box)>>,
    history_mode: Cell<bool>,
    radio_mode: Cell<bool>,
    pinned: Cell<bool>,
    hovered: Cell<bool>,
    auto_close_ready: Cell<bool>,
    close_timer: RefCell<Option<glib::SourceId>>,
}

struct LocalRecognitionResult {
    status: RecognitionMatch,
    track: Option<TrackView>,
}

impl LocalRecognitionResult {
    fn unavailable() -> Self {
        Self { status: RecognitionMatch::Unavailable, track: None }
    }
}

fn recognition_query(track: &ExternalTrack) -> RecognitionQuery {
    RecognitionQuery { title: track.title.clone(), artist: track.artist.clone(), album: track.album.clone() }
}

type OwnSnapshot = (playback::CurrentMediaId, ExternalTrack);

/// Use the actual local playback owner, not the selected controller's
/// possibly remote view. Do not report stopped/paused/buffering media.
fn own_metadata(transport: &playback::TransportView) -> Option<OwnSnapshot> {
    if transport.effective_state() != playback::TransportStatus::Playing { return None; }
    let media = transport.current.as_ref()?;
    let metadata = &media.row.track.metadata;
    let track = if let Some(live) = &media.live {
        if !live.announced { return None; }
        // The station is represented as the source, never as the song album.
        let source = format!("{} · {}", tr("Radio"), live.station);
        supplied_track(&source, &metadata.title, &metadata.artist, "")?
    } else {
        supplied_track("FREEQUENCY", &metadata.title, &metadata.artist, &metadata.album)?
    };
    Some((media.id.clone(), track))
}

fn own_session_snapshot(shell: &Shell) -> Option<OwnSnapshot> {
    let view = shell.products.playback.updates.current()?;
    own_metadata(&view.transport)
}

/// The focused radio entry point must never identify a station name or a
/// queued track. Its current announcement must also be valid at completion.
fn radio_announcement(shell: &Shell) -> Option<OwnSnapshot> {
    let view = shell.products.playback.updates.current()?;
    let media = view.transport.current.as_ref()?;
    media.live.as_ref().filter(|live| live.announced)?;
    own_metadata(&view.transport)
}

/// Only the resident library is consulted; no server/plugin query, audio
/// fingerprint, artwork download or change to the current search session.
async fn resolve_local_matches(
    catalog: Arc<Catalog>, external: Vec<ExternalTrack>, cancelled: Arc<AtomicBool>,
) -> Vec<LocalRecognitionResult> {
    let unavailable = || (0..external.len()).map(|_| LocalRecognitionResult::unavailable()).collect();
    if cancelled.load(Ordering::Relaxed)
        || tokio::time::timeout(Duration::from_secs(2), catalog.loaded()).await.is_err()
    { return unavailable(); }
    let queries = external.iter().map(recognition_query).collect::<Vec<_>>();
    let match_catalog = catalog.clone();
    let match_cancelled = cancelled.clone();
    let statuses = tokio::task::spawn_blocking(move ||
        match_catalog.recognition_local_matches(&queries, || match_cancelled.load(Ordering::Relaxed))).await;
    let Ok(statuses) = statuses else { return unavailable(); };
    if cancelled.load(Ordering::Relaxed) { return unavailable(); }
    let keys = statuses.iter().filter_map(|status| match status {
        RecognitionMatch::Unique(key) => Some(*key),
        _ => None,
    }).collect::<Vec<_>>();
    let read = library::ReadCancellation::new();
    let tracks = if keys.is_empty() { Vec::new() } else {
        match tokio::time::timeout(Duration::from_secs(2), catalog.tracks(&keys, &read)).await {
            Ok(Ok(tracks)) => tracks,
            _ => { read.cancel(); Vec::new() }
        }
    };
    external.iter().zip(statuses).map(|(external, status)| {
        let track = match status {
            RecognitionMatch::Unique(key) => tracks.iter().find(|track| track.track_key == key)
                .filter(|track| {
                    let query = recognition_query(external);
                    query.matches_metadata(&track.metadata.title, &track.metadata.artist, &track.metadata.album)
                        && catalog.recognition_local_track_is_current(key, &query)
                }).cloned(),
            _ => None,
        };
        let status = if matches!(status, RecognitionMatch::Unique(_)) && track.is_none() {
            RecognitionMatch::Unavailable
        } else { status };
        LocalRecognitionResult { status, track }
    }).collect()
}

/// Logical size caps and a valid anchor even when the scorpion is unavailable
/// (hidden sidebar, fullscreen or an allocation still settling).
fn dock_geometry(
    parent_width: i32, parent_height: i32, anchor: Option<(i32, i32, i32, i32)>,
) -> ((i32, i32, i32, i32), i32, i32) {
    let parent_width = parent_width.max(1);
    let parent_height = parent_height.max(1);
    let (x, y, width, height) = anchor.unwrap_or((8, 42, 1, 1));
    let x = x.clamp(0, parent_width - 1);
    let y = y.clamp(0, parent_height - 1);
    let point = (x, y, width.clamp(1, parent_width - x), height.clamp(1, parent_height - y));
    // Prefer the space to the right. If it is too narrow, let GTK flip the
    // popover instead of obscuring the anchor with an unusable tiny panel.
    let right_room = parent_width - x - point.2 - 16;
    let width = if right_room >= 300 { 420.min(right_room) } else { 420.min((parent_width - 24).max(1)) };
    (point, width, 380.min((parent_height - 170).max(1)))
}

fn blocked(shell: &Shell) -> bool {
    shell.quitting.get() || shell.settings.current.borrow().no_third_parties()
}

/// A timer is only owned by a successful, visible result. A historical view,
/// pointer hover, pin or ongoing user action must never cause it to expire.
fn auto_close_allowed(ready: bool, pinned: bool, hovered: bool, history: bool, seconds: u32) -> bool {
    ready && !pinned && !hovered && !history && seconds > 0
}

impl RecognitionState {
    pub(super) fn open(shell: &Rc<Shell>) {
        if shell.quitting.get() {
            return;
        }
        let state = &shell.desktop.recognition;
        let existing = state.panel.borrow().clone();
        if let Some(panel) = existing {
            if (panel.history_mode.get() || panel.radio_mode.get()) && state.running.borrow().is_none() {
                panel.radio_mode.set(false);
                Self::start(shell);
            }
            panel.present(shell);
            return;
        }
        let panel = RecognitionPanel::new(shell);
        *state.panel.borrow_mut() = Some(Rc::clone(&panel));
        Self::start(shell);
        panel.present(shell);
    }

    pub(super) fn open_radio(shell: &Rc<Shell>) {
        if shell.quitting.get() { return; }
        let state = &shell.desktop.recognition;
        let existing = state.panel.borrow().clone();
        let panel = existing.unwrap_or_else(|| {
            let panel = RecognitionPanel::new(shell);
            *state.panel.borrow_mut() = Some(panel.clone());
            panel
        });
        if state.running.borrow().is_none() {
            panel.radio_mode.set(true);
            Self::start(shell);
        }
        panel.present(shell);
    }

    pub(super) fn open_history(shell: &Rc<Shell>) {
        if blocked(shell) { return; }
        let state = &shell.desktop.recognition;
        let existing = state.panel.borrow().clone();
        if let Some(panel) = existing {
            if state.running.borrow().is_none() {
                panel.show_history(shell);
            }
            panel.present(shell);
            return;
        }
        let panel = RecognitionPanel::new(shell);
        *state.panel.borrow_mut() = Some(panel.clone());
        panel.show_history(shell);
        panel.present(shell);
    }

    fn start(shell: &Rc<Shell>) {
        let state = &shell.desktop.recognition;
        let Some(panel) = state.panel.borrow().clone() else { return };
        panel.clear_results();
        panel.history_mode.set(false);
        panel.history_search.set_visible(false);
        panel.retry.set_label(&tr("Retry"));
        if blocked(shell) {
            panel.set_status(&tr("Music identification is unavailable in private or offline mode"), false, true);
            return;
        }
        // Reopening immediately after cancel must not create another worker.
        if state.running.borrow().is_some() {
            panel.set_status(&tr("Cancelling identification..."), false, false);
            return;
        }
        let radio = panel.radio_mode.get();
        let announced = if radio { radio_announcement(shell) } else { None };
        let own = if radio { announced.clone() } else { own_session_snapshot(shell) };
        if radio && announced.is_none() {
            let playing = shell.products.playback.updates.current().is_some_and(|view|
                view.transport.effective_state() == playback::TransportStatus::Playing);
            panel.set_status(&tr(if playing {
                "The station has not announced a song. Acoustic identification is not available."
            } else { "Nothing plays now" }), false, true);
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *state.running.borrow_mut() = Some(Arc::clone(&cancel));
        shell.set_recognition_indicator(true);
        panel.set_status(&tr("Identifying music..."), true, false);
        let worker_cancel = Arc::clone(&cancel);
        let radio_track = announced.as_ref().map(|(_, track)| track.clone());
        let worker = shell.products.runtime.spawn_blocking(move || {
            if let Some(track) = radio_track {
                if worker_cancel.load(Ordering::Relaxed) { return Err(RecognitionError::Cancelled); }
                Ok(RecognitionBatch { tracks: vec![track], incomplete: false })
            } else {
                identify_external_sessions(&worker_cancel)
            }
        });
        let catalog = shell.products.library.clone();
        let runtime = shell.products.runtime.clone();
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        glib::spawn_future_local(async move {
            let external = worker.await.unwrap_or(Err(RecognitionError::Unavailable));
            let mut result = if radio { external } else {
                merge_own_session(own.as_ref().map(|(_, track)| track.clone()), external)
            };
            let mut matches = if let Ok(batch) = &result {
                if !cancel.load(Ordering::Relaxed) && !batch.tracks.is_empty() {
                    let external = batch.tracks.clone();
                    let local_cancel = cancel.clone();
                    runtime.spawn(resolve_local_matches(catalog, external, local_cancel))
                        .await.unwrap_or_default()
                } else { Vec::new() }
            } else { Vec::new() };
            let Some(shell) = weak_shell.upgrade() else { return };
            let state = &shell.desktop.recognition;
            let mut running = state.running.borrow_mut();
            if !running.as_ref().is_some_and(|current| Arc::ptr_eq(current, &cancel)) {
                return;
            }
            *running = None;
            drop(running);
            shell.set_recognition_indicator(false);
            let Some(current) = state.panel.borrow().clone() else { return };
            if blocked(&shell) {
                state.close(&shell);
                return;
            }
            // A reopened history view is intentionally independent of the old attempt.
            if current.history_mode.get() { return; }
            // The only panel allowed to display results is the one that
            // requested them. A closed/reopened panel shows cancellation.
            if cancel.load(Ordering::Relaxed)
                || weak_panel.upgrade().is_none_or(|old| !Rc::ptr_eq(&old, &current))
            {
                current.set_status(&tr("Identification cancelled"), false, true);
                return;
            }
            if radio && radio_announcement(&shell) != announced {
                current.set_status(&tr("The radio song changed. Try again."), false, true);
                return;
            }
            // A local song may change while the Windows/catalog workers run.
            // Drop only that stale first row and its positional match, keeping
            // independent external results intact. Never write stale history.
            if !radio && own.is_some() && own_session_snapshot(&shell) != own {
                if let Ok(batch) = &mut result {
                    if !batch.tracks.is_empty() { batch.tracks.remove(0); }
                    if !matches.is_empty() { matches.remove(0); }
                    if batch.tracks.is_empty() {
                        current.set_status(&tr("Playback changed. Try again."), false, true);
                        return;
                    }
                }
            }
            match result {
                Ok(batch) => current.show_results(&shell, batch, matches),
                Err(RecognitionError::Cancelled) => current.set_status(&tr("Identification cancelled"), false, true),
                Err(RecognitionError::TimedOut) => current.set_status(&tr("Media session lookup timed out"), false, true),
                Err(RecognitionError::Unavailable) => current.set_status(&tr("Windows media sessions are unavailable"), false, true),
            }
        });
    }

    fn cancel(&self, shell: &Shell) {
        shell.set_recognition_indicator(false);
        if let Some(cancel) = self.running.borrow().as_ref() {
            cancel.store(true, Ordering::Relaxed);
        }
        if let Some(panel) = self.panel.borrow().as_ref() {
            panel.clear_results();
            panel.set_status(&tr("Cancelling identification..."), false, false);
        }
    }

    pub(super) fn close(&self, shell: &Shell) {
        shell.set_recognition_indicator(false);
        if let Some(cancel) = self.running.borrow().as_ref() {
            cancel.store(true, Ordering::Relaxed);
        }
        let panel = self.panel.borrow_mut().take();
        if let Some(panel) = panel {
            panel.clear_results();
            panel.dismiss();
        }
    }

    pub(super) fn place(&self, shell: &Shell) {
        let panel = self.panel.borrow().clone();
        if let Some(panel) = panel {
            panel.place(shell);
        }
    }

    pub(super) fn close_anchored(&self, shell: &Shell) {
        let anchored = self.panel.borrow().as_ref().is_some_and(|panel|
            matches!(&panel.host, RecognitionHost::Anchored(_)));
        if anchored { self.close(shell); }
    }

    pub(super) fn privacy_changed(&self, shell: &Shell) {
        if blocked(shell) {
            self.close(shell);
        }
    }
}

impl RecognitionPanel {
    fn new(shell: &Rc<Shell>) -> Rc<Self> {
        // The ordinary player uses its own surface; only a hidden or
        // minimized player needs the independent tray companion window.
        let host = if shell.tray_window_open() {
            let popover = gtk::Popover::new();
            popover.set_autohide(false);
            popover.set_position(gtk::PositionType::Right);
            popover.set_has_arrow(true);
            popover.add_css_class("freequency-recognition-dock");
            popover.set_parent(&shell.chrome.topbar.window_content);
            RecognitionHost::Anchored(popover)
        } else {
            let window = gtk::Window::builder()
                .title(format!("FREEQUENCY · {}", tr("Identify music")))
                .default_width(440)
                .resizable(true)
                .build();
            window.add_css_class("freequency-recognition-panel");
            window.set_titlebar(Some(&gtk::HeaderBar::new()));
            RecognitionHost::Tray(window)
        };
        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.set_margin_top(12);
        root.set_margin_bottom(12);
        root.set_margin_start(12);
        root.set_margin_end(12);
        let heading = gtk::Label::new(Some(&tr("Identify music")));
        heading.add_css_class("title-3");
        heading.set_xalign(0.0);
        heading.set_hexpand(true);
        heading.set_wrap(true);
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let history = gtk::Button::with_label(&tr("Discovery history"));
        let pin = gtk::ToggleButton::with_label(&tr("Keep open"));
        pin.set_tooltip_text(Some(&tr("Keep the recognition panel open until closed")));
        header.append(&heading);
        header.append(&pin);
        root.append(&header);
        let preferences = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let auto_close_label = gtk::Label::new(Some(&tr("Close result after")));
        auto_close_label.set_hexpand(true);
        auto_close_label.set_xalign(0.0);
        auto_close_label.set_wrap(true);
        let labels = [tr("Off"), tr("10 seconds"), tr("15 seconds"), tr("30 seconds"), tr("60 seconds")];
        let names = labels.iter().map(String::as_str).collect::<Vec<_>>();
        let auto_close = gtk::DropDown::from_strings(&names);
        let selected = shell.settings.current.borrow().freequency_recognition.auto_close_seconds;
        auto_close.set_selected(FREEQUENCY_RECOGNITION_CLOSE_OPTIONS.iter()
            .position(|value| *value == selected).unwrap_or(2) as u32);
        let accessible_label = tr("Close result after");
        auto_close.update_property(&[gtk::accessible::Property::Label(&accessible_label)]);
        preferences.append(&auto_close_label);
        preferences.append(&auto_close);
        root.append(&preferences);
        let description = gtk::Label::new(Some(&tr("Reads music metadata from FREEQUENCY and active Windows apps. No audio is recorded or uploaded.")));
        description.set_wrap(true);
        description.set_xalign(0.0);
        description.add_css_class("dim-label");
        root.append(&description);
        let status = gtk::Label::new(None);
        status.set_wrap(true);
        status.set_xalign(0.0);
        status.add_css_class("heading");
        root.append(&status);
        let history_search = gtk::SearchEntry::new();
        history_search.set_placeholder_text(Some(&tr("Search discoveries")));
        history_search.set_visible(false);
        root.append(&history_search);
        let results = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .max_content_height(380)
            .propagate_natural_height(true)
            .child(&results)
            .build();
        scroller.set_visible(false);
        root.append(&scroller);
        let buttons = adw::WrapBox::new();
        buttons.set_child_spacing(8);
        buttons.set_line_spacing(6);
        buttons.set_halign(gtk::Align::End);
        let cancel = gtk::Button::with_label(&tr("Cancel"));
        let retry = gtk::Button::with_label(&tr("Retry"));
        retry.add_css_class("suggested-action");
        let close = gtk::Button::with_label(&tr("Close"));
        buttons.append(&cancel);
        buttons.append(&retry);
        buttons.append(&close);
        root.append(&buttons);
        root.append(&history);
        match &host {
            RecognitionHost::Anchored(popover) => popover.set_child(Some(&root)),
            RecognitionHost::Tray(window) => window.set_child(Some(&root)),
        }
        let panel = Rc::new(Self {
            host, anchor: Cell::new(None), result_generation: Cell::new(0), status, results,
            scroller, retry, cancel, history, history_search,
            history_cards: RefCell::new(Vec::new()),
            history_mode: Cell::new(false), radio_mode: Cell::new(false),
            pinned: Cell::new(false), hovered: Cell::new(false),
            auto_close_ready: Cell::new(false), close_timer: RefCell::new(None),
        });

        let weak_panel = Rc::downgrade(&panel);
        panel.history_search.connect_search_changed(move |_| {
            if let Some(panel) = weak_panel.upgrade() {
                panel.filter_history();
            }
        });
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        panel.history.connect_clicked(move |_| {
            let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return; };
            if !blocked(&shell) && shell.desktop.recognition.running.borrow().is_none() {
                panel.show_history(&shell);
            }
        });
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        pin.connect_toggled(move |pin| {
            let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return; };
            panel.pinned.set(pin.is_active());
            panel.schedule_close(&shell);
        });
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        auto_close.connect_selected_notify(move |dropdown| {
            let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return; };
            let Some(seconds) = FREEQUENCY_RECOGNITION_CLOSE_OPTIONS.get(dropdown.selected() as usize).copied() else { return; };
            if blocked(&shell) { return; }
            let _ = shell.settings.set_app_setting("FREEQUENCY recognition auto-close", seconds,
                |settings| &mut settings.freequency_recognition.auto_close_seconds);
            let committed = shell.settings.current.borrow().freequency_recognition.auto_close_seconds;
            if committed != seconds {
                dropdown.set_selected(FREEQUENCY_RECOGNITION_CLOSE_OPTIONS.iter()
                    .position(|value| *value == committed).unwrap_or(2) as u32);
            }
            panel.schedule_close(&shell);
        });

        let motion = gtk::EventControllerMotion::new();
        let weak_panel = Rc::downgrade(&panel);
        motion.connect_enter(move |_, _, _| {
            if let Some(panel) = weak_panel.upgrade() {
                panel.hovered.set(true);
                panel.remove_close_timer();
            }
        });
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        motion.connect_leave(move |_| {
            let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return; };
            panel.hovered.set(false);
            panel.schedule_close(&shell);
        });
        root.add_controller(motion);
        // The dropdown may open its own child popover outside root hover.
        // Don't expire the result while the user is choosing a preference.
        let choice_press = gtk::GestureClick::new();
        choice_press.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak_panel = Rc::downgrade(&panel);
        choice_press.connect_pressed(move |_, _, _, _| {
            if let Some(panel) = weak_panel.upgrade() { panel.stop_auto_close(); }
        });
        auto_close.add_controller(choice_press);

        let weak = Rc::downgrade(shell);
        panel.retry.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() { RecognitionState::start(&shell); }
        });
        let weak = Rc::downgrade(shell);
        panel.cancel.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() { shell.desktop.recognition.cancel(&shell); }
        });
        let weak = Rc::downgrade(shell);
        close.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() { shell.desktop.recognition.close(&shell); }
        });
        let weak = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        match &panel.host {
            RecognitionHost::Anchored(popover) => {
                popover.connect_closed(move |_| {
                    let (Some(shell), Some(panel)) = (weak.upgrade(), weak_panel.upgrade()) else { return; };
                    let belongs = shell.desktop.recognition.panel.borrow().as_ref()
                        .is_some_and(|current| Rc::ptr_eq(current, &panel));
                    if belongs { shell.desktop.recognition.close(&shell); }
                });
            }
            RecognitionHost::Tray(window) => {
                window.connect_close_request(move |_| {
                    let (Some(shell), Some(panel)) = (weak.upgrade(), weak_panel.upgrade()) else {
                        return glib::Propagation::Proceed;
                    };
                    let state = &shell.desktop.recognition;
                    let belongs = state.panel.borrow().as_ref().is_some_and(|current| Rc::ptr_eq(current, &panel));
                    if belongs {
                        state.cancel(&shell);
                        *state.panel.borrow_mut() = None;
                    }
                    glib::Propagation::Proceed
                });
            }
        }
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        keys.connect_key_pressed(move |_, key, _, _| {
            if let Some(panel) = weak_panel.upgrade() { panel.stop_auto_close(); }
            if key == gdk::Key::Escape {
                if let Some(shell) = weak.upgrade() { shell.desktop.recognition.close(&shell); }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        root.add_controller(keys);
        panel
    }

    fn present(&self, shell: &Shell) {
        match &self.host {
            RecognitionHost::Anchored(popover) => {
                self.place(shell);
                popover.popup();
            }
            RecognitionHost::Tray(window) => window.present(),
        }
    }

    /// Reuse the shell's existing allocation pass; no polling or frame timer.
    fn place(&self, shell: &Shell) {
        let RecognitionHost::Anchored(popover) = &self.host else { return; };
        let parent = &shell.chrome.topbar.window_content;
        let (point, width, height) = dock_geometry(
            parent.width(), parent.height(), shell.recognition_anchor_bounds());
        if self.anchor.replace(Some(point)) != Some(point) {
            let (x, y, width, height) = point;
            popover.set_pointing_to(Some(&gdk::Rectangle::new(x, y, width, height)));
        }
        if popover.width_request() != width { popover.set_width_request(width); }
        if self.scroller.max_content_height() != height { self.scroller.set_max_content_height(height); }
    }

    fn dismiss(&self) {
        match &self.host {
            RecognitionHost::Anchored(popover) => {
                popover.popdown();
                if popover.parent().is_some() { popover.unparent(); }
            }
            RecognitionHost::Tray(window) => window.destroy(),
        }
    }

    fn dialog_parent(&self, shell: &Shell) -> gtk::Window {
        match &self.host {
            RecognitionHost::Anchored(_) => shell.chrome.window.clone().upcast(),
            RecognitionHost::Tray(window) => window.clone(),
        }
    }

    fn remove_close_timer(&self) {
        if let Some(timer) = self.close_timer.borrow_mut().take() { timer.remove(); }
    }

    fn stop_auto_close(&self) {
        self.auto_close_ready.set(false);
        self.remove_close_timer();
    }

    fn schedule_close(self: &Rc<Self>, shell: &Rc<Shell>) {
        self.remove_close_timer();
        let seconds = shell.settings.current.borrow().freequency_recognition.auto_close_seconds;
        if blocked(shell) || !auto_close_allowed(self.auto_close_ready.get(), self.pinned.get(),
            self.hovered.get(), self.history_mode.get(), seconds) { return; }
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(self);
        let generation = self.result_generation.get();
        let timer = glib::timeout_add_local_once(Duration::from_secs(u64::from(seconds)), move || {
            let Some(panel) = weak_panel.upgrade() else { return; };
            // The one-shot is already dispatching; never remove its expired ID.
            let _ = panel.close_timer.borrow_mut().take();
            let Some(shell) = weak_shell.upgrade() else { return; };
            let current = shell.desktop.recognition.panel.borrow().as_ref()
                .is_some_and(|current| Rc::ptr_eq(current, &panel));
            if current && !blocked(&shell) && panel.result_generation.get() == generation
                && auto_close_allowed(panel.auto_close_ready.get(), panel.pinned.get(),
                    panel.hovered.get(), panel.history_mode.get(), seconds)
            {
                shell.desktop.recognition.close(&shell);
            }
        });
        *self.close_timer.borrow_mut() = Some(timer);
    }

    fn clear_results(&self) {
        self.stop_auto_close();
        self.result_generation.set(self.result_generation.get().wrapping_add(1));
        self.history_cards.borrow_mut().clear();
        while let Some(row) = self.results.first_child() {
            self.results.remove(&row);
        }
        self.scroller.set_visible(false);
    }

    fn set_status(&self, message: &str, running: bool, retry: bool) {
        self.status.set_text(message);
        self.cancel.set_visible(running);
        self.retry.set_sensitive(retry);
        self.retry.set_visible(retry);
        self.history.set_sensitive(!running && retry && !self.history_mode.get());
    }

    fn show_results(self: &Rc<Self>, shell: &Rc<Shell>, batch: RecognitionBatch, matches: Vec<LocalRecognitionResult>) {
        self.clear_results();
        self.set_status(
            &if self.radio_mode.get() {
                tr("Song announced by the station (metadata)")
            } else { match (batch.tracks.is_empty(), batch.incomplete) {
                (true, true) => tr("No identifiable title. Some media sessions could not be read."),
                (true, false) => tr("No active music metadata found"),
                (false, true) => tr("Music metadata results (partial)"),
                (false, false) => tr("Music metadata results"),
            } },
            false,
            true,
        );
        let discoveries = batch.tracks.iter().map(|track| FreequencyDiscovery {
            title: track.title.clone(), artist: track.artist.clone(), album: track.album.clone(),
        }).collect::<Vec<_>>();
        if !discoveries.is_empty() && !blocked(shell) {
            let _ = shell.settings.update_app_settings("FREEQUENCY discovery history", move |settings| {
                !settings.no_third_parties() && settings.freequency_recognition.remember(discoveries)
            });
        }
        let mut matches = matches.into_iter();
        for track in batch.tracks {
            let local = matches.next().unwrap_or_else(LocalRecognitionResult::unavailable);
            self.results.append(&self.result_card(shell, track, local, false));
        }
        let has_results = self.results.first_child().is_some();
        self.scroller.set_visible(has_results);
        self.auto_close_ready.set(has_results);
        self.schedule_close(shell);
    }

    fn show_history(self: &Rc<Self>, shell: &Rc<Shell>) {
        self.clear_results();
        self.history_mode.set(true);
        self.history_search.set_visible(true);
        self.radio_mode.set(false);
        self.retry.set_label(&tr("Identify music"));
        let entries = shell.settings.current.borrow().freequency_recognition.history.clone();
        self.set_status(&tr(if entries.is_empty() { "No saved discoveries" } else {
            "Discovery history — search again to verify local tracks"
        }), false, true);
        if !entries.is_empty() {
            let clear = gtk::Button::with_label(&tr("Clear discovery history"));
            clear.add_css_class("destructive-action");
            let weak_shell = Rc::downgrade(shell);
            let weak_panel = Rc::downgrade(self);
            let confirm = Cell::new(false);
            let generation = self.result_generation.get();
            clear.connect_clicked(move |button| {
                let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return; };
                let current = shell.desktop.recognition.panel.borrow().as_ref()
                    .is_some_and(|current| Rc::ptr_eq(current, &panel));
                if blocked(&shell) || !current || !panel.history_mode.get()
                    || panel.result_generation.get() != generation { return; }
                if !confirm.replace(true) {
                    button.set_label(&tr("Confirm clearing discovery history"));
                    return;
                }
                let _ = shell.settings.update_app_settings("FREEQUENCY clear discovery history", |settings| {
                    if settings.no_third_parties() || settings.freequency_recognition.history.is_empty() { return false; }
                    settings.freequency_recognition.history.clear();
                    true
                });
                panel.show_history(&shell);
            });
            self.results.append(&clear);
        }
        for entry in &entries {
            let track = ExternalTrack {
                title: entry.title.clone(), artist: entry.artist.clone(), album: entry.album.clone(),
                source: String::new(),
            };
            // Past metadata is not a current library match; no direct playback action.
            let card = self.result_card(shell, track, LocalRecognitionResult::unavailable(), true);
            self.history_cards.borrow_mut().push((entry.clone(), card.clone()));
            self.results.append(&card);
        }
        self.scroller.set_visible(!entries.is_empty());
        self.filter_history();
    }

    fn filter_history(&self) {
        if !self.history_mode.get() { return; }
        let query = self.history_search.text();
        let cards = self.history_cards.borrow();
        let mut shown = 0;
        for (entry, card) in cards.iter() {
            let visible = entry.matches_search(&query);
            card.set_visible(visible);
            shown += usize::from(visible);
        }
        self.set_status(&tr(if cards.is_empty() { "No saved discoveries" }
            else if shown == 0 { "No matching discoveries" }
            else { "Discovery history — search again to verify local tracks" }), false, true);
    }

    fn connect_local_action(
        self: &Rc<Self>, shell: &Rc<Shell>, button: &gtk::Button, query: RecognitionQuery,
        key: library::TrackKey, placement: QueuePlacement, busy: Rc<Cell<bool>>,
    ) {
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(self);
        let generation = self.result_generation.get();
        button.connect_clicked(move |button| {
            let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return; };
            if blocked(&shell) || panel.result_generation.get() != generation || busy.replace(true) { return; }
            panel.stop_auto_close();
            button.set_sensitive(false);
            let catalog = shell.products.library.clone();
            let query = query.clone();
            let task = shell.products.runtime.spawn(async move {
                // The catalog identity and local playable file must still exist.
                let Ok(Ok(Some(playable))) = tokio::time::timeout(Duration::from_secs(2),
                    catalog.playable(key)).await else { return false; };
                if playable.source_kind.as_deref() != Some(library::SourceKind::Local.name()) { return false; }
                let Some(path) = playable.local_uri().as_deref().and_then(library::file_media_path) else { return false; };
                tokio::time::timeout(Duration::from_secs(3), tokio::task::spawn_blocking(move ||
                    path.is_file() && catalog.recognition_local_track_is_current(key, &query)))
                    .await.is_ok_and(|result| result.unwrap_or(false))
            });
            let weak_shell = weak_shell.clone();
            let weak_panel = weak_panel.clone();
            let button = button.downgrade();
            let busy = busy.clone();
            glib::spawn_future_local(async move {
                let valid = task.await.unwrap_or(false);
                busy.set(false);
                if let Some(button) = button.upgrade() { button.set_sensitive(true); }
                let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return; };
                let current = shell.desktop.recognition.panel.borrow().as_ref()
                    .is_some_and(|current| Rc::ptr_eq(current, &panel));
                if blocked(&shell) || !current || panel.result_generation.get() != generation { return; }
                if !valid {
                    panel.set_status(&tr("Local track is no longer available or does not match"), false, true);
                    return;
                }
                // Only an explicit click reaches the existing playback owner.
                shell.products.playback.play_selection(PlayRequest::track(key, placement));
                panel.set_status(&tr(if placement == QueuePlacement::End {
                    "Queue request sent"
                } else { "Playback requested" }), false, true);
            });
        });
    }

    fn result_card(self: &Rc<Self>, shell: &Rc<Shell>, track: ExternalTrack, local: LocalRecognitionResult, history: bool) -> gtk::Box {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("freequency-recognition-result");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let texture = local.track.as_ref().and_then(|track| track.artwork_binding.as_deref())
            .and_then(|binding| shell.artwork.drag_preview_texture(&ArtworkBinding::opaque(binding)));
        if let Some(texture) = texture {
            let cover = gtk::Picture::for_paintable(&texture);
            cover.set_size_request(64, 64);
            cover.set_can_shrink(true);
            cover.set_content_fit(gtk::ContentFit::Cover);
            cover.set_valign(gtk::Align::Start);
            cover.add_css_class("card");
            row.append(&cover);
        } else {
            let icon = gtk::Image::from_icon_name("rufin-audio-x-generic-symbolic");
            icon.set_pixel_size(48);
            icon.set_valign(gtk::Align::Center);
            row.append(&icon);
        }
        let metadata = gtk::Box::new(gtk::Orientation::Vertical, 2);
        metadata.set_hexpand(true);
        for (value, class) in [
            (track.title.as_str(), "title-3"),
            (track.artist.as_str(), ""),
            (track.album.as_str(), "dim-label"),
            (track.source.as_str(), "dim-label"),
        ] {
            if value.is_empty() { continue; }
            let label = gtk::Label::new(Some(value));
            label.set_wrap(true);
            label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            label.set_max_width_chars(37);
            label.set_xalign(0.0);
            if !class.is_empty() { label.add_css_class(class); }
            metadata.append(&label);
        }
        if !history {
            let match_label = gtk::Label::new(Some(&tr(match local.status {
                RecognitionMatch::Unique(_) => "Exact metadata match in local library",
                RecognitionMatch::MissingMetadata => "Insufficient metadata for a local match",
                RecognitionMatch::NoMatch => "No exact match in local library",
                RecognitionMatch::Ambiguous => "Multiple local matches — search to choose",
                RecognitionMatch::Unavailable => "Local match could not be verified",
            })));
            match_label.set_wrap(true);
            match_label.set_xalign(0.0);
            match_label.add_css_class("dim-label");
            metadata.append(&match_label);
        }
        if let Some(year) = local.track.as_ref().and_then(|track| track.metadata.year) {
            let year = year.to_string();
            let label = gtk::Label::new(Some(&localization::tr_with("Local release year: {year}", &[("year", &year)])));
            label.set_xalign(0.0);
            label.add_css_class("dim-label");
            metadata.append(&label);
        }
        row.append(&metadata);
        card.append(&row);
        if let Some(matched) = &local.track {
            let local_actions = adw::WrapBox::new();
            local_actions.set_child_spacing(8);
            local_actions.set_line_spacing(6);
            let play = gtk::Button::with_label(&tr("Play"));
            let queue = gtk::Button::with_label(&tr("Add to queue"));
            play.add_css_class("suggested-action");
            let busy = Rc::new(Cell::new(false));
            for (button, placement) in [(&play, QueuePlacement::Replace { anchor_index: 0 }),
                (&queue, QueuePlacement::End)] {
                self.connect_local_action(shell, button, recognition_query(&track), matched.track_key,
                    placement, busy.clone());
                local_actions.append(button);
            }
            card.append(&local_actions);
        }
        let actions = adw::WrapBox::new();
        actions.set_child_spacing(8);
        actions.set_line_spacing(6);
        let search = gtk::Button::with_label(&tr("Search in library"));
        let save = gtk::Button::with_label(&tr("Save discovery"));
        let export = gtk::Button::with_label(&tr("Export discovery (TXT)"));
        let discovery = FreequencyDiscovery {
            title: track.title.clone(), artist: track.artist.clone(), album: track.album.clone(),
        };
        if history {
            let remove = gtk::Button::with_label(&tr("Delete"));
            remove.add_css_class("destructive-action");
            let weak = Rc::downgrade(shell);
            let weak_panel = Rc::downgrade(self);
            let generation = self.result_generation.get();
            let entry = discovery.clone();
            remove.connect_clicked(move |_| {
                let (Some(shell), Some(panel)) = (weak.upgrade(), weak_panel.upgrade()) else { return; };
                let current = shell.desktop.recognition.panel.borrow().as_ref()
                    .is_some_and(|current| Rc::ptr_eq(current, &panel));
                if blocked(&shell) || !current || !panel.history_mode.get()
                    || panel.result_generation.get() != generation { return; }
                let _ = shell.settings.update_app_settings("FREEQUENCY delete discovery", |settings| {
                    !settings.no_third_parties() && settings.freequency_recognition.remove_discovery(&entry)
                });
                panel.show_history(&shell);
            });
            actions.append(&remove);
        } else {
            let already_saved = shell.settings.current.borrow().freequency_recognition.contains_discovery(&discovery);
            if already_saved {
                save.set_label(&tr("Saved"));
                save.set_sensitive(false);
                save.set_tooltip_text(Some(&tr("Discovery saved")));
            }
            let weak = Rc::downgrade(shell);
            let weak_panel = Rc::downgrade(self);
            let generation = self.result_generation.get();
            save.connect_clicked(move |button| {
                let (Some(shell), Some(panel)) = (weak.upgrade(), weak_panel.upgrade()) else { return; };
                let current = shell.desktop.recognition.panel.borrow().as_ref()
                    .is_some_and(|current| Rc::ptr_eq(current, &panel));
                if blocked(&shell) || !current || panel.result_generation.get() != generation { return; }
                panel.stop_auto_close();
                let _ = shell.settings.update_app_settings("FREEQUENCY save discovery", |settings| {
                    !settings.no_third_parties() && settings.freequency_recognition.remember(vec![discovery.clone()])
                });
                if shell.settings.current.borrow().freequency_recognition.contains_discovery(&discovery) {
                    button.set_label(&tr("Saved"));
                    button.set_sensitive(false);
                    panel.set_status(&tr("Discovery saved"), false, true);
                } else {
                    panel.set_status(&tr("Could not save discovery"), false, true);
                }
            });
            actions.append(&save);
        }
        let weak = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(self);
        let generation = self.result_generation.get();
        let title = track.title.clone();
        search.connect_clicked(move |_| {
            let (Some(shell), Some(panel)) = (weak.upgrade(), weak_panel.upgrade()) else { return; };
            let current = shell.desktop.recognition.panel.borrow().as_ref()
                .is_some_and(|current| Rc::ptr_eq(current, &panel));
            if blocked(&shell) || !current || panel.result_generation.get() != generation { return; }
            shell.desktop.recognition.close(&shell);
            shell.present_from_tray();
            shell.search_session.set_mode(library::SearchMode::Title);
            shell.search_session.set_section(library::SearchSection::Tracks);
            shell.search_session.set_query(&title);
            shell.search_session.submit();
            shell.navigate(rufin_core::route::Route::Search);
        });
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(self);
        let generation = self.result_generation.get();
        export.connect_clicked(move |_| {
            let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return };
            if blocked(&shell) || panel.result_generation.get() != generation { return; }
            panel.stop_auto_close();
            let contents = format!("{}\n{}\n{}\n{}\n", track.title, track.artist, track.album, track.source);
            let weak_shell = weak_shell.clone();
            let weak_panel = weak_panel.clone();
            glib::spawn_future_local(async move {
                let chooser = gtk::FileDialog::builder()
                    .title(tr("Export discovery (TXT)"))
                    .initial_name("FREEQUENCY-descoberta.txt")
                    .build();
                let Some(shell) = weak_shell.upgrade() else { return; };
                let parent = panel.dialog_parent(&shell);
                drop(shell);
                let Ok(file) = chooser.save_future(Some(&parent)).await else { return };
                let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return };
                let current = shell.desktop.recognition.panel.borrow().as_ref().is_some_and(|current| Rc::ptr_eq(current, &panel));
                if blocked(&shell) || !current || file.path().is_none() { return; }
                if panel.result_generation.get() != generation { return; }
                let result = file.replace_contents_future(
                    contents.into_bytes(), None, false, gio::FileCreateFlags::REPLACE_DESTINATION,
                ).await;
                if !blocked(&shell) && panel.result_generation.get() == generation
                    && shell.desktop.recognition.running.borrow().is_none()
                    && shell.desktop.recognition.panel.borrow().as_ref()
                    .is_some_and(|current| Rc::ptr_eq(current, &panel))
                {
                    panel.set_status(&if result.is_ok() { tr("Discovery exported") } else { tr("Could not export discovery") }, false, true);
                }
            });
        });
        actions.append(&search);
        actions.append(&export);
        card.append(&actions);
        card
    }
}

impl Drop for RecognitionPanel {
    fn drop(&mut self) {
        if let Some(timer) = self.close_timer.get_mut().take() { timer.remove(); }
    }
}

#[cfg(test)]
mod tests {
    use super::{dock_geometry, auto_close_allowed, own_metadata};

    #[test]
    fn freequency_recognition_dock_own_metadata_requires_playing_and_announced_radio() {
        use playback::{CurrentMedia, CurrentMediaId, TransportStatus, TransportView, LiveStream};
        let media = CurrentMedia {
            id: CurrentMediaId { run: None, media_uri: "file:///test".into() },
            stream: None,
            row: std::sync::Arc::new(library::QueueRow {
                occurrence_id: None,
                position: 0,
                track: library::TrackView {
                    track_key: library::TrackKey::from_raw(1),
                    source_key: None, source_id: None, object_id: None,
                    media_uri: "file:///test".into(),
                    metadata: library::TrackMetadata {
                        title: "Song".into(), artist: "Artist".into(), album: "Album".into(),
                        ..Default::default()
                    },
                    state: Default::default(), access: Default::default(),
                    links: Default::default(), artwork_binding: None,
                },
                provenance: library::QueueProvenance::Manual,
            }),
            live: None,
        };
        let mut view = TransportView { current: Some(media), state: TransportStatus::Playing,
            desired_playing: true, ..Default::default() };
        let (_, own) = own_metadata(&view).unwrap();
        assert_eq!((own.source.as_str(), own.album.as_str()), ("FREEQUENCY", "Album"));
        view.desired_playing = false;
        assert!(own_metadata(&view).is_none());
        view.desired_playing = true;
        view.current.as_mut().unwrap().live = Some(LiveStream {
            station: "Station".into(), announced: false, also_titled: Vec::new(),
            also_credited: Vec::new(), codec: None, bitrate: None, timed: false,
        });
        assert!(own_metadata(&view).is_none());
        view.current.as_mut().unwrap().live.as_mut().unwrap().announced = true;
        let (_, radio) = own_metadata(&view).unwrap();
        assert_eq!(radio.title, "Song");
        assert!(radio.source.ends_with("Station") && radio.album.is_empty());
    }

    #[test]
    fn freequency_recognition_dock_auto_close_requires_live_unpinned_success() {
        assert!(auto_close_allowed(true, false, false, false, 15));
        for state in [(false, false, false, false, 15), (true, true, false, false, 15),
            (true, false, true, false, 15), (true, false, false, true, 15),
            (true, false, false, false, 0)] {
            assert!(!auto_close_allowed(state.0, state.1, state.2, state.3, state.4));
        }
    }

    #[test]
    fn freequency_recognition_dock_anchor_tracks_sidebar_and_stays_bounded() {
        let full = dock_geometry(1920, 1080, Some((12, 40, 180, 144)));
        let rail = dock_geometry(1920, 1080, Some((12, 40, 48, 48)));
        assert_eq!(full, ((12, 40, 180, 144), 420, 380));
        assert_eq!(rail, ((12, 40, 48, 48), 420, 380));
        assert_eq!(dock_geometry(650, 600, Some((280, 40, 1, 48))).1, 353);
        assert_eq!(dock_geometry(3440, 1440, None), ((8, 42, 1, 1), 420, 380));
        assert_eq!(dock_geometry(280, 240, Some((265, -10, 50, 500))),
            ((265, 0, 15, 240), 256, 70));
        assert_eq!(dock_geometry(0, 0, None), ((0, 0, 1, 1), 1, 1));
    }
}
