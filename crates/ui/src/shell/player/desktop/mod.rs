pub(crate) mod lifecycle;
#[cfg(any(target_os = "windows", test))]
mod window_restore;
#[cfg(target_os = "windows")]
mod quick_panel;
#[cfg(target_os = "windows")]
mod recognition_panel;

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use adw::prelude::*;
#[cfg(target_os = "linux")]
use ashpd::desktop::background::Background;
use gtk::glib;
use playback::{CurrentMedia, PlaybackView, PositionDiscontinuity, TransportStatus};
use tracing::{info, warn};

use crate::shell::shell::Shell;
use crate::widgets::artwork::THUMB_COVER_SIZE;
use rufin_core::settings::Settings as UiSettings;

/// Shells show media-control art large and read it from our cache with no size limit.
const MEDIA_CONTROLS_ARTWORK_SIZE: u32 = 512;
const TRAY_POLL_INTERVAL: Duration = Duration::from_millis(120);
const QUIT_POLL_INTERVAL: Duration = Duration::from_millis(50);
const QUIT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PendingQuitAction {
    Wait,
    ReportSlow,
    LegacyDeadline,
}

/// Windows must not leave an invisible process by quitting GTK before its
/// storage worker is finished. Resets on every platform must also finish.
fn pending_quit_action(
    elapsed: Duration,
    resetting: bool,
    windows: bool,
    warned: bool,
) -> PendingQuitAction {
    if elapsed < QUIT_TIMEOUT {
        PendingQuitAction::Wait
    } else if !windows && !resetting {
        PendingQuitAction::LegacyDeadline
    } else if !warned {
        PendingQuitAction::ReportSlow
    } else {
        PendingQuitAction::Wait
    }
}

/// Preserve single-click restore while recognizing a Windows double click as a
/// single visibility toggle. Drain the native events before delivering a due click.
#[cfg(any(target_os = "windows", test))]
#[derive(Default)]
struct TrayClickState {
    deadline: Option<Instant>,
    suppress_up: bool,
}

#[cfg(any(target_os = "windows", test))]
impl TrayClickState {
    fn down(&mut self) {
        self.suppress_up = false;
    }

    fn up(&mut self, now: Instant, interval: Duration) {
        if !std::mem::take(&mut self.suppress_up) {
            self.deadline = Some(now + interval);
        }
    }

    fn double(&mut self) {
        self.deadline = None;
        self.suppress_up = true;
    }

    fn cancel(&mut self) {
        self.deadline = None;
    }

    fn take_due(&mut self, now: Instant) -> bool {
        if self.deadline.is_some_and(|deadline| now >= deadline) {
            self.deadline = None;
            true
        } else {
            false
        }
    }
}

#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BackgroundAccess {
    Unavailable,
    Pending,
    Granted,
    Denied,
}

pub(crate) struct DesktopState {
    pub(crate) media_controls: Rc<desktop_integration::MediaControls>,
    pub(crate) notifications: Rc<desktop_integration::Notifications>,
    tray: RefCell<Option<desktop_integration::Tray>>,
    tray_command_source: RefCell<Option<glib::SourceId>>,
    #[cfg(target_os = "windows")]
    tray_playback: RefCell<Option<desktop_integration::TrayPlayback>>,
    #[cfg(target_os = "windows")]
    quick_panel: RefCell<Option<Rc<quick_panel::QuickPanel>>>,
    #[cfg(target_os = "windows")]
    recognition: recognition_panel::RecognitionState,
    /// GTK's cookie while playback keeps the computer from suspending; 0 when GTK refused.
    suspend_inhibit: Cell<Option<u32>>,
    #[cfg(target_os = "windows")]
    restore_frame: RefCell<Option<gtk::TickCallbackId>>,
    #[cfg(target_os = "linux")]
    background_access: Cell<BackgroundAccess>,
    pub(crate) global_keys: crate::shell::shell::global_shortcuts::GlobalKeys,
}

impl DesktopState {
    pub(crate) fn new(
        application: &adw::Application,
        transport: std::sync::Arc<rufin_core::playback::PlaybackOwner>,
    ) -> Self {
        let weak = application.downgrade();
        let favorite_application = application.downgrade();
        Self {
            media_controls: desktop_integration::MediaControls::start(
                transport,
                move |uri| {
                    if let Some(application) = weak.upgrade() {
                        application.open(&[gtk::gio::File::for_uri(uri)], "");
                    }
                },
                move || {
                    // The main window keeps its actions while it is closed to the tray.
                    let Some(application) = favorite_application.upgrade() else {
                        return;
                    };
                    if let Some(window) = application.windows().into_iter().find_map(|window| {
                        window
                            .downcast::<gtk::ApplicationWindow>()
                            .ok()
                            .filter(|window| window.has_action("toggle-favorite"))
                    }) {
                        gtk::gio::prelude::ActionGroupExt::activate_action(
                            &window,
                            "toggle-favorite",
                            None,
                        );
                    }
                },
            ),
            notifications: desktop_integration::Notifications::new(application.clone().upcast()),
            tray: RefCell::new(None),
            tray_command_source: RefCell::new(None),
            #[cfg(target_os = "windows")]
            tray_playback: RefCell::new(None),
            #[cfg(target_os = "windows")]
            quick_panel: RefCell::new(None),
            #[cfg(target_os = "windows")]
            recognition: Default::default(),
            suspend_inhibit: Cell::new(None),
            #[cfg(target_os = "windows")]
            restore_frame: RefCell::new(None),
            #[cfg(target_os = "linux")]
            background_access: Cell::new(BackgroundAccess::Unavailable),
            global_keys: Default::default(),
        }
    }
}

pub(crate) fn now_playing_notification_can_send(
    settings: &UiSettings,
    player: Option<&PlaybackView>,
) -> bool {
    desktop_integration::now_playing_notification_can_send(settings.allows_notifications(), player)
}

pub(crate) fn now_playing_notification_should_withdraw(
    settings: &UiSettings,
    player: Option<&PlaybackView>,
) -> bool {
    desktop_integration::now_playing_notification_should_withdraw(
        settings.allows_notifications(),
        player,
    )
}

impl Shell {
    pub(crate) fn request_quit(self: &Rc<Self>, reason: &'static str) {
        if self.quitting.replace(true) {
            return;
        }
        info!(reason, "stopping Rufin");
        self.player_ui.dismiss_player_value_previews();
        // Stop accepting new commands before the last queue/settings save.
        #[cfg(target_os = "windows")]
        drop(self.local_commands.replace(None));
        self.web_controller.stop();
        self.save_window_state();
        crate::widgets::media_drag::cancel_native_media_drag_for_window(&self.chrome.window);
        if !cfg!(target_os = "windows") {
            self.chrome.window.set_visible(false);
        }
        self.shutdown_tray();
        #[cfg(target_os = "windows")]
        {
            self.desktop.recognition.close(self);
            desktop_integration::jump_list::clear();
            self.withdraw_now_playing_notification();
            if let Some(cookie) = self.desktop.suspend_inhibit.take() {
                if cookie != 0 {
                    self.chrome.application.uninhibit(cookie);
                }
            }
        }

        let products = self.products.clone();
        let storage_reset = Rc::clone(&self.storage_reset);
        let resetting = storage_reset.borrow().is_some();
        let (completed, completion) = channel();
        if let Err(error) = std::thread::Builder::new()
            .name("rufin-shutdown".to_string())
            .spawn(move || {
                let result = products.shutdown(resetting);
                // Do not run Windows updates while storage is still being
                // written, after a failed save, or during a storage reset.
                if cfg!(target_os = "windows") && !resetting && result.is_ok() {
                    if let Err(error) = products.release_updates.install_on_exit() {
                        warn!(%error, "could not start update on exit");
                    }
                }
                let _ = completed.send(result);
            })
        {
            if resetting {
                storage_reset.replace(Some(Err(error.to_string())));
            }
            warn!(%error, "could not start playback shutdown");
            // The regular application-shutdown fallback still owns saving in
            // this exceptional case; it must not mistake this for a worker.
            self.quitting.set(false);
            self.chrome.application.quit();
            return;
        }

        #[cfg(target_os = "windows")]
        {
            self.desktop.media_controls.begin_shutdown();
            // Keep the actual taskbar window until the data worker reports.
            // Stop interactive edits and display the existing saving status.
            self.chrome.window.set_sensitive(false);
            let saving = localization::tr("Saving...");
            self.chrome.window.set_title(Some(&format!(
                "{} — {saving}",
                app_identity::DISPLAY_NAME
            )));
            self.control_feedback.show_feedback_toast(saving);
        }

        let application = self.chrome.application.clone();
        let hold = application.hold();
        #[cfg(target_os = "windows")]
        let media_controls = Rc::clone(&self.desktop.media_controls);
        let started_at = Instant::now();
        let mut warned = false;
        let mut result = None;
        glib::timeout_add_local(QUIT_POLL_INTERVAL, move || {
            // The hold keeps the main loop alive even if the last window is
            // unmapped by the window manager while shutdown is in progress.
            let _hold = &hold;
            if result.is_none() {
                result = match completion.try_recv() {
                    Ok(result) => Some(result),
                    Err(TryRecvError::Disconnected) => {
                        Some(Err("Rufin could not finish closing its storage".into()))
                    }
                    Err(TryRecvError::Empty) => {
                        match pending_quit_action(
                            started_at.elapsed(),
                            resetting,
                            cfg!(target_os = "windows"),
                            warned,
                        ) {
                            PendingQuitAction::Wait => {}
                            PendingQuitAction::ReportSlow => {
                                warned = true;
                                warn!(
                                    elapsed_ms = started_at.elapsed().as_millis(),
                                    "shutdown still saving; waiting for the storage worker"
                                );
                            }
                            PendingQuitAction::LegacyDeadline => {
                                warn!("playback shutdown did not finish before the quit deadline");
                                application.quit();
                                return glib::ControlFlow::Break;
                            }
                        }
                        return glib::ControlFlow::Continue;
                    }
                };
            }

            #[cfg(target_os = "windows")]
            if !media_controls.shutdown_complete() {
                if started_at.elapsed() < QUIT_TIMEOUT {
                    return glib::ControlFlow::Continue;
                }
                // The native media session has no user data to persist, so
                // do not let an unresponsive WinRT action prevent exit after
                // the data worker has already returned.
                warn!("Windows media shutdown did not finish before its grace deadline");
            }

            if let Some(Err(error)) = result.take() {
                warn!(%error, "could not finish saving settings and storage");
                if resetting {
                    storage_reset.replace(Some(Err(error)));
                }
            } else {
                info!(
                    elapsed_ms = started_at.elapsed().as_millis(),
                    "playback shutdown finished"
                );
            }
            application.quit();
            glib::ControlFlow::Break
        });
    }

    pub(crate) fn notify_now_playing(self: &Rc<Self>, player: Option<&PlaybackView>) {
        self.observe_now_playing_notification(player, false);
    }

    pub(crate) fn refresh_now_playing_notification(self: &Rc<Self>, player: Option<&PlaybackView>) {
        self.observe_now_playing_notification(player, true);
    }

    fn observe_now_playing_notification(
        self: &Rc<Self>,
        player: Option<&PlaybackView>,
        refresh_current: bool,
    ) {
        let artwork = player.and_then(|player| {
            self.cached_cover(player.transport.current.as_ref()?, THUMB_COVER_SIZE)
        });
        self.desktop.notifications.observe(
            player,
            self.settings.current.borrow().allows_notifications(),
            artwork,
            refresh_current,
        );
    }

    pub(crate) fn withdraw_now_playing_notification(&self) {
        self.desktop.notifications.withdraw();
    }

    /// Keeps the computer awake while music plays, as the session counts playback as idle.
    pub(crate) fn update_suspend_inhibit(&self, player: &PlaybackView) {
        if cfg!(target_os = "windows") && self.quitting.get() {
            return;
        }
        let playing = matches!(
            player.transport.effective_state(),
            TransportStatus::Resolving | TransportStatus::Buffering | TransportStatus::Playing
        );
        let inhibit = &self.desktop.suspend_inhibit;
        match (playing, inhibit.get()) {
            (true, None) => inhibit.set(Some(self.chrome.application.inhibit(
                Some(&self.chrome.window),
                gtk::ApplicationInhibitFlags::SUSPEND,
                Some(&localization::tr("Playing")),
            ))),
            (false, Some(cookie)) => {
                if cookie != 0 {
                    self.chrome.application.uninhibit(cookie);
                }
                inhibit.set(None);
            }
            _ => {}
        }
    }

    pub(crate) fn update_media_controls(&self) {
        self.update_media_controls_after(None);
    }

    pub(crate) fn update_media_controls_after(&self, discontinuity: Option<PositionDiscontinuity>) {
        let playback = self.player_ui.selected_playback();
        let art_url = playback.as_ref().and_then(|playback| {
            playback
                .transport
                .current
                .as_ref()
                .and_then(|media| self.current_art_url(media))
        });
        let lyrics = self
            .player_ui
            .selected_lyrics()
            .and_then(|lyrics| lyrics.projection.borrow().text(0));
        self.desktop
            .media_controls
            .observe(playback.as_deref(), art_url, lyrics, discontinuity);
    }

    pub(crate) fn update_media_controls_position_after(
        &self,
        position_millis: Option<u64>,
        discontinuity: Option<PositionDiscontinuity>,
    ) {
        self.desktop
            .media_controls
            .observe_position(position_millis, discontinuity);
    }

    fn current_art_url(&self, media: &CurrentMedia) -> Option<String> {
        let artwork = self.cached_cover(media, MEDIA_CONTROLS_ARTWORK_SIZE)?;
        glib::filename_to_uri(artwork, None)
            .ok()
            .map(|uri| uri.to_string())
    }

    fn cached_cover(&self, media: &CurrentMedia, size: u32) -> Option<std::path::PathBuf> {
        rufin_core::artwork::cached_cover(
            &self.products.artwork,
            self.settings.current.borrow().artwork_policy(),
            media.row.track.artwork_binding.as_deref()?,
            size,
        )
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn set_tray_enabled(self: &Rc<Self>, enabled: bool) {
        let Some(committed) = self
            .settings
            .set_app_setting("tray setting", enabled, |settings| {
                &mut settings.tray_enabled
            })
        else {
            return;
        };
        self.reconcile_tray_enabled(committed.tray_enabled);
    }

    pub(crate) fn reconcile_tray_enabled(self: &Rc<Self>, enabled: bool) {
        #[cfg(target_os = "windows")]
        {
            let _ = enabled;
            self.refresh_tray_window_policy();
        }
        #[cfg(not(target_os = "windows"))]
        {
            if enabled {
                self.ensure_tray();
            } else {
                // Do not strand a window hidden by a tray preference if that
                // preference is changed while the main window is not visible.
                if !self.chrome.window.is_visible() && !self.quitting.get() {
                    self.present_from_tray();
                }
                self.shutdown_tray();
            }
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    pub(crate) fn set_symbolic_tray_icon(&self, symbolic: bool) {
        if self
            .settings
            .set_app_setting("tray icon setting", symbolic, |settings| {
                &mut settings.symbolic_tray_icon
            })
            .is_some()
        {
            self.refresh_tray();
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn set_keep_running_after_close(self: &Rc<Self>, enabled: bool) {
        let Some(committed) = self.settings.set_app_setting(
            "keep running after close setting",
            enabled,
            |settings| &mut settings.keep_running_after_close,
        ) else {
            return;
        };
        if committed.keep_running_after_close {
            self.ensure_tray();
            self.request_background_access();
        }
    }

    #[cfg(target_os = "linux")]
    fn request_background_access(self: &Rc<Self>) {
        let settings = self.settings.current.borrow();
        if !ashpd::is_sandboxed()
            || (!settings.keep_running_after_close && !settings.start_minimized)
            || matches!(
                self.desktop.background_access.get(),
                BackgroundAccess::Pending | BackgroundAccess::Granted
            )
        {
            return;
        }
        self.desktop
            .background_access
            .set(BackgroundAccess::Pending);
        let shell = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let reason = localization::tr("Keep Rufin running after closing the window");
            let access = match Background::request()
                .reason(reason.as_str())
                .auto_start(false)
                .send()
                .await
                .and_then(|request| request.response())
            {
                Ok(response) if response.run_in_background() => {
                    info!("background access granted");
                    BackgroundAccess::Granted
                }
                Ok(_) => {
                    warn!("background access was not granted");
                    BackgroundAccess::Denied
                }
                Err(error) => {
                    warn!(%error, "could not request background access");
                    BackgroundAccess::Denied
                }
            };
            let Some(shell) = shell.upgrade() else {
                return;
            };
            shell.desktop.background_access.set(access);
            let tray_unavailable = shell.desktop.tray.borrow().is_none();
            if access == BackgroundAccess::Denied
                && shell.settings.current.borrow().keep_running_after_close
                && !shell.chrome.window.is_visible()
                && tray_unavailable
            {
                shell.request_quit("background access denied");
            }
        });
    }

    #[cfg(not(target_os = "linux"))]
    fn request_background_access(self: &Rc<Self>) {}

    #[cfg(target_os = "linux")]
    fn background_access_available(&self) -> bool {
        matches!(
            self.desktop.background_access.get(),
            BackgroundAccess::Pending | BackgroundAccess::Granted
        )
    }

    #[cfg(not(target_os = "linux"))]
    fn background_access_available(&self) -> bool {
        false
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn set_start_minimized_enabled(self: &Rc<Self>, enabled: bool) {
        let Some(committed) =
            self.settings
                .set_app_setting("start minimized setting", enabled, |settings| {
                    &mut settings.start_minimized
                })
        else {
            return;
        };
        if committed.start_minimized {
            self.ensure_tray();
            self.request_background_access();
        }
    }

    fn ensure_tray(self: &Rc<Self>) -> bool {
        if self.quitting.get() {
            return false;
        }
        if self.desktop.tray.borrow().is_some() {
            return true;
        }
        let (private_mode, offline, symbolic) = {
            let settings = self.settings.current.borrow();
            (
                settings.application.private_mode,
                settings.application.offline,
                settings.symbolic_tray_icon,
            )
        };
        let (tray, receiver) =
            match desktop_integration::Tray::start(private_mode, offline, symbolic) {
                Ok(started) => started,
                Err(error) => {
                    warn!(%error);
                    return false;
                }
            };
        *self.desktop.tray.borrow_mut() = Some(tray);
        self.install_tray_command_pump(receiver);
        #[cfg(target_os = "windows")]
        {
            self.refresh_tray_playback();
            self.refresh_tray_audio_outputs();
        }
        true
    }

    fn shutdown_tray(&self) {
        #[cfg(target_os = "windows")]
        {
            *self.desktop.tray_playback.borrow_mut() = None;
            self.close_tray_panel();
        }
        if let Some(source) = self.desktop.tray_command_source.borrow_mut().take() {
            source.remove();
        }
        if let Some(tray) = self.desktop.tray.borrow_mut().take() {
            tray.shutdown();
        }
    }

    pub(crate) fn refresh_tray(&self) {
        #[cfg(target_os = "windows")]
        self.desktop.recognition.privacy_changed(self);
        // Private mode must remove the track text immediately, without waiting
        // for a new playback projection or fetching any metadata.
        #[cfg(target_os = "windows")]
        self.refresh_tray_playback();
        let settings = self.settings.current.borrow();
        if let Some(tray) = self.desktop.tray.borrow().as_ref() {
            tray.update(
                settings.application.private_mode,
                settings.application.offline,
                settings.symbolic_tray_icon,
            );
        }
    }

    #[cfg(target_os = "windows")]
    fn tray_window_open(&self) -> bool {
        use gtk::gdk::{Toplevel, ToplevelState};
        self.chrome.window.is_visible()
            && !self.chrome.window.surface()
                .and_then(|surface| surface.dynamic_cast::<Toplevel>().ok())
                .is_some_and(|surface| surface.state().contains(ToplevelState::MINIMIZED))
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn refresh_tray_window_policy(self: &Rc<Self>) {
        // Defer native shell changes until after GTK state notification (and tray
        // event dispatch). Re-read the actual state, not an obsolete minimize event.
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(shell) = weak.upgrade() else { return };
            shell.reconcile_windows_access();
        });
    }

    #[cfg(target_os = "windows")]
    fn reconcile_windows_access(self: &Rc<Self>) {
        use gtk::gdk::{Toplevel, ToplevelState};
        if self.quitting.get() { return; }
        let minimized = self.chrome.window.surface()
            .and_then(|surface| surface.dynamic_cast::<Toplevel>().ok())
            .is_some_and(|surface| surface.state().contains(ToplevelState::MINIMIZED));
        let mode = self.settings.current.borrow().window_behavior();
        let wants_tray = windows_tray_requested(mode, minimized);
        if wants_tray && self.ensure_tray() {
            if let Some(tray) = self.desktop.tray.borrow().as_ref() {
                tray.update_window(self.tray_window_open());
            }
            // Only suppress the taskbar AFTER a working alternative is installed.
            self.desktop.media_controls.set_taskbar_hidden(true);
        } else if self.desktop.media_controls.set_taskbar_hidden(false) {
            // Restore taskbar access BEFORE removing the transient tray icon.
            // If the shell refuses AddTab, keep the tray as an escape hatch.
            if self.desktop.tray.borrow().is_some() {
                self.shutdown_tray();
            }
        }
        if !self.tray_window_open() {
            self.desktop.recognition.close_anchored(self);
        }
    }

    #[cfg(target_os = "windows")]
    fn toggle_tray_window(&self) {
        if self.quitting.get() { return; }
        if self.tray_window_open() && self.desktop.tray.borrow().is_some() {
            self.close_tray_panel();
            // Do not hide/unmap a fullscreen GTK window. Preserve its actual
            // native allocation and let the normal minimize/restore path run.
            self.chrome.window.minimize();
        } else {
            self.present_from_tray();
        }
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn refresh_tray_playback(&self) {
        let tray = self.desktop.tray.borrow();
        let Some(tray) = tray.as_ref() else { return };
        let private = self.settings.current.borrow().private();
        let view = desktop_integration::TrayPlayback::from_view(
            self.player_ui.selected_playback().as_deref(),
            private,
        );
        let mut previous = self.desktop.tray_playback.borrow_mut();
        if previous.as_ref() != Some(&view) {
            tray.update_playback(&view);
            *previous = Some(view);
        }
        drop(previous);
        self.refresh_tray_audio_outputs();
        self.refresh_tray_panel();
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn identify_music(self: &Rc<Self>) {
        recognition_panel::RecognitionState::open(self);
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn identify_radio_music(self: &Rc<Self>) {
        recognition_panel::RecognitionState::open_radio(self);
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn recognition_history(self: &Rc<Self>) {
        recognition_panel::RecognitionState::open_history(self);
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn allocate_recognition_dock(&self) {
        self.desktop.recognition.place(self);
    }

    #[cfg(target_os = "windows")]
    fn open_tray_panel(self: &Rc<Self>) {
        if self.quitting.get() || self.desktop.tray.borrow().is_none() {
            return;
        }
        let existing = self.desktop.quick_panel.borrow().clone();
        let panel = existing.unwrap_or_else(|| {
            let panel = quick_panel::QuickPanel::new(self);
            *self.desktop.quick_panel.borrow_mut() = Some(Rc::clone(&panel));
            panel
        });
        // Populate before presentation to avoid flashing a previous track.
        panel.refresh(self);
        if panel.window.surface()
            .and_then(|surface| surface.dynamic_cast::<gtk::gdk::Toplevel>().ok())
            .is_some_and(|surface| surface.state().contains(gtk::gdk::ToplevelState::MINIMIZED))
        {
            panel.window.unminimize();
        }
        panel.window.present();
    }

    #[cfg(target_os = "windows")]
    fn close_tray_panel(&self) {
        let panel = self.desktop.quick_panel.borrow_mut().take();
        if let Some(panel) = panel {
            panel.window.destroy();
        }
    }

    #[cfg(target_os = "windows")]
    fn refresh_tray_panel(&self) {
        let panel = self.desktop.quick_panel.borrow().clone();
        if let Some(panel) = panel {
            panel.refresh(self);
        }
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn refresh_tray_panel_position(&self) {
        let panel = self.desktop.quick_panel.borrow().clone();
        if let Some(panel) = panel {
            panel.refresh_position(self);
        }
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn refresh_tray_panel_cover(&self) {
        let panel = self.desktop.quick_panel.borrow().clone();
        if let Some(panel) = panel {
            panel.refresh_cover(self);
        }
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn refresh_tray_audio_outputs(&self) {
        let tray = self.desktop.tray.borrow();
        let Some(tray) = tray.as_ref() else { return };
        let local = matches!(self.products.playback.playback_output(), playback::PlaybackOutput::Local);
        let selected = self.settings.current.borrow().playback.audio_output.clone();
        let choices = crate::player::outputs::local_output_options(
            &self.player_ui.controls.audio_outputs.borrow(),
            selected.as_deref(),
        );
        tray.update_audio_outputs(local, selected, choices);
    }

    #[cfg(target_os = "windows")]
    fn set_tray_rating(&self, rating: Option<u8>) {
        if rating.is_some_and(|rating| !matches!(rating, 2 | 4 | 6 | 8 | 10)) {
            return;
        }
        let private = self.settings.current.borrow().private();
        let target = desktop_integration::TrayPlayback::favorite_target(
            self.player_ui.selected_playback().as_deref(),
            private,
        )
        .map(|(uri, _)| uri.to_owned());
        if let Some(uri) = target {
            self.set_rating(library::FavoriteTarget::Track(uri), rating);
        }
    }

    #[cfg(target_os = "windows")]
    fn toggle_tray_favorite(self: &Rc<Self>) {
        let private = self.settings.current.borrow().private();
        let target = desktop_integration::TrayPlayback::favorite_target(
            self.player_ui.selected_playback().as_deref(),
            private,
        )
        .map(|(uri, favorite)| (uri.to_owned(), favorite));
        if let Some((uri, favorite)) = target {
            self.set_favorite(library::FavoriteTarget::Track(uri), !favorite);
        }
    }

    fn install_tray_command_pump(
        self: &Rc<Self>,
        receiver: Receiver<desktop_integration::TrayIntent>,
    ) {
        if let Some(source) = self.desktop.tray_command_source.borrow_mut().take() {
            source.remove();
        }
        let shell = Rc::clone(self);
        #[cfg(target_os = "windows")]
        let mut clicks = TrayClickState::default();
        let source = glib::timeout_add_local(TRAY_POLL_INTERVAL, move || {
            while let Ok(intent) = receiver.try_recv() {
                match intent {
                    desktop_integration::TrayIntent::Present => shell.present_from_tray(),
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::ToggleWindow => {
                        clicks.cancel();
                        shell.toggle_tray_window();
                    }
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::PrimaryDown => clicks.down(),
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::PrimaryUp => clicks.up(
                        Instant::now(), desktop_integration::Tray::double_click_interval(),
                    ),
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::PrimaryDouble => {
                        clicks.double();
                        shell.toggle_tray_window();
                    }
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::OpenQuickPanel => shell.open_tray_panel(),
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::IdentifyMusic => shell.identify_music(),
                    desktop_integration::TrayIntent::OpenSettings => {
                        #[cfg(target_os = "windows")]
                        clicks.cancel();
                        shell.present_from_tray();
                        crate::preferences::preferences::present_preferences_dialog(&shell);
                    }
                    desktop_integration::TrayIntent::PlayPause => {
                        shell.source_play_pause();
                    }
                    desktop_integration::TrayIntent::PreviousTrack => {
                        shell.source_step(false);
                    }
                    desktop_integration::TrayIntent::NextTrack => {
                        shell.source_step(true);
                    }
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::ToggleFavorite => shell.toggle_tray_favorite(),
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::SetRating(rating) => shell.set_tray_rating(rating),
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::SelectAudioOutput(id) => {
                        crate::player::outputs::select_tray_audio_output(&shell, id);
                    }
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::RefreshAudioOutputs => {
                        crate::player::outputs::warm_audio_output_cache(&shell);
                    }
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::VolumeUp => {
                        crate::shell::shell::actions::adjust_volume(&shell, 1.0);
                    }
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::VolumeDown => {
                        crate::shell::shell::actions::adjust_volume(&shell, -1.0);
                    }
                    #[cfg(target_os = "windows")]
                    desktop_integration::TrayIntent::ToggleMute => {
                        crate::shell::shell::actions::toggle_mute_shortcut(&shell);
                    }
                    desktop_integration::TrayIntent::TogglePrivateMode => {
                        let enabled = !shell.settings.current.borrow().application.private_mode;
                        shell.set_private_mode(enabled);
                    }
                    desktop_integration::TrayIntent::ToggleOffline => {
                        let offline = !shell.settings.current.borrow().application.offline;
                        if let Err(error) = shell.products.source.set_offline_shown(offline) {
                            warn!(%error, "could not switch offline from the tray");
                        }
                    }
                    desktop_integration::TrayIntent::Quit => {
                        shell.request_quit("tray action");
                        return glib::ControlFlow::Break;
                    }
                }
            }
            #[cfg(target_os = "windows")]
            if clicks.take_due(Instant::now()) && !shell.quitting.get() {
                shell.present_from_tray();
            }
            glib::ControlFlow::Continue
        });
        *self.desktop.tray_command_source.borrow_mut() = Some(source);
    }

    fn present_from_tray(&self) {
        if self.quitting.get() {
            return;
        }
        #[cfg(target_os = "windows")]
        self.close_tray_panel();
        crate::shell::application::present_window(&self.chrome.window);
        // Only user-initiated tray presentation requests foreground activation.
        // A background repaint must never raise the window.
        #[cfg(target_os = "windows")]
        window_restore::request_foreground(&self.chrome.window);
    }
}

pub(crate) fn install_desktop_lifecycle(shell: &Rc<Shell>) {
    #[cfg(not(target_os = "windows"))]
    {
        let settings = shell.settings.current.borrow().clone();
        if settings.tray_enabled {
            shell.ensure_tray();
        }
        if settings.keep_running_after_close || settings.start_minimized {
            shell.request_background_access();
        }
    }
    #[cfg(target_os = "windows")]
    {
        attach_taskbar(shell);
        attach_taskbar_window_state(shell);
        window_restore::install(shell);
        desktop_integration::jump_list::publish();
    }
    // Covers explicit hide, close-to-tray and teardown, including while a drag
    // controller's row is recycled. A normal Windows minimize is covered below.
    shell.chrome.window.connect_unmap(|window| {
        crate::widgets::media_drag::cancel_native_media_drag_for_window(window);
    });
    let close_shell = Rc::clone(shell);
    shell
        .chrome
        .window
        .connect_close_request(move |_| close_window(&close_shell));
}

/// The taskbar thumbnail's buttons belong to the window's native handle, which exists once the
/// window is realized.
#[cfg(target_os = "windows")]
fn attach_taskbar(shell: &Rc<Shell>) {
    fn attach(shell: &Rc<Shell>) {
        let Some(surface) = shell.chrome.window.surface() else {
            return;
        };
        let Ok(surface) = surface.downcast::<gdk4_win32::Win32Surface>() else {
            return;
        };
        shell
            .desktop
            .media_controls
            .attach_window(surface.handle().0);
        shell.refresh_tray_window_policy();
    }
    if shell.chrome.window.is_realized() {
        attach(shell);
    }
    let weak = Rc::downgrade(shell);
    shell.chrome.window.connect_realize(move |_| {
        if let Some(shell) = weak.upgrade() {
            attach(&shell);
        }
    });
}

/// Windows access policy is independent of fullscreen and playback state.
#[cfg(any(target_os = "windows", test))]
fn windows_tray_requested(
    mode: rufin_core::settings::app::FreequencyWindowBehavior,
    minimized: bool,
) -> bool {
    use rufin_core::settings::app::FreequencyWindowBehavior as Mode;
    match mode {
        Mode::Standard => false,
        Mode::MinimizeToTray => minimized,
        Mode::TrayOnly => true,
    }
}

/// Native minimize never unmaps the GTK window; cancel outstanding media drags.
#[cfg(any(target_os = "windows", test))]
fn entered_minimized_state(was_minimized: &Cell<bool>, minimized: bool) -> bool {
    !was_minimized.replace(minimized) && minimized
}

#[cfg(target_os = "windows")]
fn attach_taskbar_window_state(shell: &Rc<Shell>) {
    use gtk::gdk::{Toplevel, ToplevelState};

    fn attach(shell: &Rc<Shell>) {
        let Some(toplevel) = shell.chrome.window.surface()
            .and_then(|surface| surface.dynamic_cast::<Toplevel>().ok())
        else {
            return;
        };
        let was_minimized = Cell::new(toplevel.state().contains(ToplevelState::MINIMIZED));
        let weak = Rc::downgrade(shell);
        toplevel.connect_state_notify(move |toplevel| {
            let minimized = toplevel.state().contains(ToplevelState::MINIMIZED);
            let Some(shell) = weak.upgrade() else { return };
            if shell.chrome.window.surface()
                .and_then(|surface| surface.dynamic_cast::<Toplevel>().ok())
                .as_ref() != Some(toplevel) { return; }
            shell.refresh_tray_window_policy();
            if entered_minimized_state(&was_minimized, minimized) {
                crate::widgets::media_drag::cancel_native_media_drag_for_window(&shell.chrome.window);
            }
        });
    }

    if shell.chrome.window.is_realized() {
        attach(shell);
    }
    let weak = Rc::downgrade(shell);
    shell.chrome.window.connect_realize(move |_| {
        if let Some(shell) = weak.upgrade() {
            attach(&shell);
        }
    });
    let weak = Rc::downgrade(shell);
    shell.chrome.window.connect_visible_notify(move |_| {
        if let Some(shell) = weak.upgrade() {
            shell.refresh_tray_window_policy();
        }
    });
    // GTK can set visible before the native window is mapped.
    let weak = Rc::downgrade(shell);
    shell.chrome.window.connect_map(move |_| {
        if let Some(shell) = weak.upgrade() {
            shell.refresh_tray_window_policy();
        }
    });
}

fn close_window(shell: &Rc<Shell>) -> glib::Propagation {
    if cfg!(target_os = "windows") {
        close_without_tray(shell);
        return glib::Propagation::Stop;
    }
    let settings = shell.settings.current.borrow().clone();
    let tray_available = settings.tray_enabled && shell.ensure_tray();
    if settings.keep_running_after_close {
        shell.request_background_access();
    }
    if close_should_hide(
        settings.keep_running_after_close,
        tray_available,
        host_is_sandboxed(),
        shell.background_access_available(),
    ) {
        hide_to_tray(shell);
    } else {
        close_without_tray(shell);
    }
    glib::Propagation::Stop
}

/// The window goes, and on macOS its Dock icon with it: the menu bar item brings both back.
fn hide_to_tray(shell: &Shell) {
    #[cfg(target_os = "windows")]
    shell.desktop.recognition.close_anchored(shell);
    shell.save_window_state();
    crate::widgets::media_drag::cancel_native_media_drag_for_window(&shell.chrome.window);
    shell.chrome.window.set_visible(false);
    #[cfg(target_os = "macos")]
    desktop_integration::show_in_dock(false);
}

/// macOS keeps an app running with its windows closed, in the Dock; elsewhere closing quits.
#[cfg(target_os = "macos")]
fn close_without_tray(shell: &Rc<Shell>) {
    shell.save_window_state();
    if let Err(error) =
        gtk::prelude::WidgetExt::activate_action(&shell.chrome.window, "gtkinternal.hide", None)
    {
        warn!(%error, "could not hide Rufin");
    }
}

#[cfg(not(target_os = "macos"))]
fn close_without_tray(shell: &Rc<Shell>) {
    shell.request_quit("window close");
}

fn close_should_hide(
    keep_running: bool,
    tray_available: bool,
    sandboxed: bool,
    background_access_available: bool,
) -> bool {
    if !keep_running {
        return false;
    }
    if tray_available {
        return true;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        return !sandboxed || background_access_available;
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    {
        let _ = (sandboxed, background_access_available);
        false
    }
}

fn host_is_sandboxed() -> bool {
    #[cfg(target_os = "linux")]
    {
        return ashpd::is_sandboxed();
    }
    #[cfg(not(target_os = "linux"))]
    false
}

pub(crate) fn present_initial_window(shell: &Rc<Shell>, force_visible: bool) {
    if cfg!(target_os = "windows") {
        crate::shell::application::present_window(&shell.chrome.window);
        return;
    }
    let settings = shell.settings.current.borrow().clone();
    let tray_available = settings.tray_enabled && settings.start_minimized && shell.ensure_tray();
    if !force_visible && settings.tray_enabled && settings.start_minimized && tray_available {
        shell.chrome.window.set_visible(false);
        #[cfg(target_os = "macos")]
        desktop_integration::show_in_dock(false);
    } else {
        crate::shell::application::present_window(&shell.chrome.window);
    }
}

#[cfg(test)]
mod tests {
    use super::close_should_hide;

    #[test]
    fn freequency_clean_shutdown_windows_waits_for_storage_without_early_exit() {
        use super::{PendingQuitAction as Action, pending_quit_action};
        let deadline = super::QUIT_TIMEOUT;
        assert_eq!(pending_quit_action(deadline / 2, false, true, false), Action::Wait);
        assert_eq!(pending_quit_action(deadline, false, true, false), Action::ReportSlow);
        assert_eq!(pending_quit_action(deadline * 3, false, true, true), Action::Wait);
        assert_eq!(pending_quit_action(deadline, true, true, false), Action::ReportSlow);
    }

    #[test]
    fn freequency_clean_shutdown_preserves_non_windows_reset_and_deadline_policy() {
        use super::{PendingQuitAction as Action, pending_quit_action};
        let deadline = super::QUIT_TIMEOUT;
        assert_eq!(pending_quit_action(deadline, true, false, false), Action::ReportSlow);
        assert_eq!(pending_quit_action(deadline * 2, true, false, true), Action::Wait);
        assert_eq!(pending_quit_action(deadline, false, false, false), Action::LegacyDeadline);
    }

    #[test]
    fn freequency_minimize_to_tray_access_policy_is_independent_of_window_geometry() {
        use rufin_core::settings::app::FreequencyWindowBehavior as Mode;
        for (mode, normal, minimized) in [
            (Mode::Standard, false, false),
            (Mode::MinimizeToTray, false, true),
            (Mode::TrayOnly, true, true),
        ] {
            assert_eq!(super::windows_tray_requested(mode, false), normal);
            assert_eq!(super::windows_tray_requested(mode, true), minimized);
        }
    }

    #[test]
    fn freequency_minimize_to_tray_replacement_only_cleans_up_on_native_minimize() {
        let state = std::cell::Cell::new(false);
        assert!(!super::entered_minimized_state(&state, false));
        assert!(super::entered_minimized_state(&state, true));
        assert!(!super::entered_minimized_state(&state, true));
        assert!(!super::entered_minimized_state(&state, false));
        assert!(super::entered_minimized_state(&state, true));
    }

    #[test]
    fn freequency_tray_window_click_single_and_double_do_not_duplicate_actions() {
        let now = super::Instant::now();
        let interval = super::Duration::from_millis(500);
        let mut clicks = super::TrayClickState::default();
        clicks.down();
        clicks.up(now, interval);
        assert!(!clicks.take_due(now));
        assert!(clicks.take_due(now + interval));
        assert!(!clicks.take_due(now + interval));
        clicks.down();
        clicks.up(now, interval);
        clicks.double();
        clicks.up(now, interval);
        assert!(!clicks.take_due(now + interval));
        clicks.down();
        clicks.up(now, interval);
        assert!(clicks.take_due(now + interval));
        clicks.down();
        clicks.up(now, interval);
        clicks.cancel();
        assert!(!clicks.take_due(now + interval));
    }

    #[test]
    fn close_setting_off_never_hides() {
        assert!(!close_should_hide(false, true, false, true));
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn unix_without_a_tray_needs_native_or_portal_support() {
        assert!(close_should_hide(true, false, false, false));
        assert!(close_should_hide(true, false, true, true));
        assert!(!close_should_hide(true, false, true, false));
    }
}
