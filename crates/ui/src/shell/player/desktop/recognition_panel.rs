//! One on-demand recognition controller for all three entry points. This stage
//! reads active Windows media-session metadata; it does not record audio.
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

use adw::prelude::*;
use desktop_integration::recognition::{ExternalTrack, RecognitionBatch, RecognitionError, identify_external_sessions};
use gtk::{gdk, gio, glib};
use localization::tr;

use crate::shell::shell::Shell;

#[derive(Default)]
pub(super) struct RecognitionState {
    panel: RefCell<Option<Rc<RecognitionPanel>>>,
    running: RefCell<Option<Arc<AtomicBool>>>,
}

struct RecognitionPanel {
    window: gtk::Window,
    status: gtk::Label,
    results: gtk::Box,
    scroller: gtk::ScrolledWindow,
    retry: gtk::Button,
    cancel: gtk::Button,
}

fn blocked(shell: &Shell) -> bool {
    shell.quitting.get() || shell.settings.current.borrow().no_third_parties()
}

impl RecognitionState {
    pub(super) fn open(shell: &Rc<Shell>) {
        if shell.quitting.get() {
            return;
        }
        let state = &shell.desktop.recognition;
        if let Some(panel) = state.panel.borrow().as_ref() {
            panel.window.present();
            return;
        }
        let panel = RecognitionPanel::new(shell);
        *state.panel.borrow_mut() = Some(Rc::clone(&panel));
        Self::start(shell);
        panel.window.present();
    }

    fn start(shell: &Rc<Shell>) {
        let state = &shell.desktop.recognition;
        let Some(panel) = state.panel.borrow().clone() else { return };
        panel.clear_results();
        if blocked(shell) {
            panel.set_status(&tr("Music identification is unavailable in private or offline mode"), false, true);
            return;
        }
        // Reopening immediately after cancel must not create another worker.
        if state.running.borrow().is_some() {
            panel.set_status(&tr("Cancelling identification..."), false, false);
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *state.running.borrow_mut() = Some(Arc::clone(&cancel));
        shell.set_recognition_indicator(true);
        panel.set_status(&tr("Identifying music..."), true, false);
        let worker_cancel = Arc::clone(&cancel);
        let worker = shell.products.runtime.spawn_blocking(move || identify_external_sessions(&worker_cancel));
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        glib::spawn_future_local(async move {
            let result = worker.await.unwrap_or(Err(RecognitionError::Unavailable));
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
            // The only panel allowed to display results is the one that
            // requested them. A closed/reopened panel shows cancellation.
            if cancel.load(Ordering::Relaxed)
                || weak_panel.upgrade().is_none_or(|old| !Rc::ptr_eq(&old, &current))
            {
                current.set_status(&tr("Identification cancelled"), false, true);
                return;
            }
            match result {
                Ok(batch) => current.show_results(&shell, batch),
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
            panel.window.destroy();
        }
    }

    pub(super) fn privacy_changed(&self, shell: &Shell) {
        if blocked(shell) {
            self.close(shell);
        }
    }
}

impl RecognitionPanel {
    fn new(shell: &Rc<Shell>) -> Rc<Self> {
        // Like the tray playback panel, this is not an activation target for
        // the app or a transient of a hidden player.
        let window = gtk::Window::builder()
            .title(format!("FREEQUENCY · {}", tr("Identify music")))
            .default_width(440)
            .resizable(true)
            .build();
        window.add_css_class("freequency-recognition-panel");
        window.set_titlebar(Some(&gtk::HeaderBar::new()));
        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.set_margin_top(16);
        root.set_margin_bottom(16);
        root.set_margin_start(16);
        root.set_margin_end(16);
        let description = gtk::Label::new(Some(&tr("Reads music information shared by active Windows apps. No audio is recorded or uploaded.")));
        description.set_wrap(true);
        description.set_xalign(0.0);
        description.add_css_class("dim-label");
        root.append(&description);
        let status = gtk::Label::new(None);
        status.set_wrap(true);
        status.set_xalign(0.0);
        status.add_css_class("heading");
        root.append(&status);
        let results = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .max_content_height(380)
            .propagate_natural_height(true)
            .child(&results)
            .build();
        scroller.set_visible(false);
        root.append(&scroller);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_halign(gtk::Align::End);
        let cancel = gtk::Button::with_label(&tr("Cancel"));
        let retry = gtk::Button::with_label(&tr("Retry"));
        retry.add_css_class("suggested-action");
        let close = gtk::Button::with_label(&tr("Close"));
        buttons.append(&cancel);
        buttons.append(&retry);
        buttons.append(&close);
        root.append(&buttons);
        window.set_child(Some(&root));
        let panel = Rc::new(Self { window, status, results, scroller, retry, cancel });

        let weak = Rc::downgrade(shell);
        panel.retry.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() { RecognitionState::start(&shell); }
        });
        let weak = Rc::downgrade(shell);
        panel.cancel.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() { shell.desktop.recognition.cancel(&shell); }
        });
        let weak = panel.window.downgrade();
        close.connect_clicked(move |_| {
            if let Some(window) = weak.upgrade() { window.close(); }
        });
        let weak = Rc::downgrade(shell);
        panel.window.connect_close_request(move |window| {
            if let Some(shell) = weak.upgrade() {
                let state = &shell.desktop.recognition;
                let belongs = state.panel.borrow().as_ref().is_some_and(|panel| &panel.window == window);
                if belongs {
                    state.cancel(&shell);
                    *state.panel.borrow_mut() = None;
                }
            }
            glib::Propagation::Proceed
        });
        let keys = gtk::EventControllerKey::new();
        let weak = panel.window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(window) = weak.upgrade() { window.close(); }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        panel.window.add_controller(keys);
        panel
    }

    fn clear_results(&self) {
        while let Some(row) = self.results.first_child() {
            self.results.remove(&row);
        }
        self.scroller.set_visible(false);
    }

    fn set_status(&self, message: &str, running: bool, retry: bool) {
        self.status.set_text(message);
        self.cancel.set_visible(running);
        self.retry.set_sensitive(retry);
    }

    fn show_results(self: &Rc<Self>, shell: &Rc<Shell>, batch: RecognitionBatch) {
        self.clear_results();
        self.set_status(
            &match (batch.tracks.is_empty(), batch.incomplete) {
                (true, true) => tr("No identifiable title. Some media sessions could not be read."),
                (true, false) => tr("No other active media session found"),
                (false, true) => tr("Results from Windows media sessions (partial)"),
                (false, false) => tr("Results from Windows media sessions"),
            },
            false,
            true,
        );
        for track in batch.tracks {
            self.results.append(&self.result_card(shell, track));
        }
        self.scroller.set_visible(self.results.first_child().is_some());
    }

    fn result_card(self: &Rc<Self>, shell: &Rc<Shell>, track: ExternalTrack) -> gtk::Box {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("freequency-recognition-result");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let icon = gtk::Image::from_icon_name("rufin-audio-x-generic-symbolic");
        icon.set_pixel_size(32);
        icon.set_valign(gtk::Align::Center);
        row.append(&icon);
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
        row.append(&metadata);
        card.append(&row);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let search = gtk::Button::with_label(&tr("Search in library"));
        let save = gtk::Button::with_label(&tr("Save discovery"));
        let weak = Rc::downgrade(shell);
        let title = track.title.clone();
        search.connect_clicked(move |_| {
            let Some(shell) = weak.upgrade() else { return };
            if blocked(&shell) { return; }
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
        save.connect_clicked(move |_| {
            let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return };
            if blocked(&shell) { return; }
            let contents = format!("{}\n{}\n{}\n{}\n", track.title, track.artist, track.album, track.source);
            let weak_shell = weak_shell.clone();
            let weak_panel = weak_panel.clone();
            glib::spawn_future_local(async move {
                let chooser = gtk::FileDialog::builder()
                    .title(tr("Save discovery"))
                    .initial_name("FREEQUENCY-descoberta.txt")
                    .build();
                let Ok(file) = chooser.save_future(Some(&panel.window)).await else { return };
                let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade()) else { return };
                let current = shell.desktop.recognition.panel.borrow().as_ref().is_some_and(|current| Rc::ptr_eq(current, &panel));
                if blocked(&shell) || !current || file.path().is_none() { return; }
                let result = file.replace_contents_future(
                    contents.into_bytes(), None, false, gio::FileCreateFlags::REPLACE_DESTINATION,
                ).await;
                if !blocked(&shell) && shell.desktop.recognition.running.borrow().is_none()
                    && shell.desktop.recognition.panel.borrow().as_ref()
                    .is_some_and(|current| Rc::ptr_eq(current, &panel))
                {
                    panel.set_status(&if result.is_ok() { tr("Discovery saved") } else { tr("Could not save discovery") }, false, true);
                }
            });
        });
        actions.append(&search);
        actions.append(&save);
        card.append(&actions);
        card
    }
}
