//! The Windows tray's compact companion window. It belongs to the existing
//! Shell, not GtkApplication's activation window list, so the Start menu
//! shortcut still opens the real player. No independent playback or timer.
use std::cell::{Cell, RefCell};
use std::io::Read;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use desktop_integration::{TrayPanelMedia, TrayPanelPosition, TrayPlayback};
use gtk::{gdk, glib};
use localization::tr;
use rufin_core::artwork::RgbaImage;
use rufin_core::settings::presentation::format_duration;

use crate::shell::shell::Shell;

const COVER_EDGE: u32 = 192;
const COVER_INPUT_LIMIT: u64 = 16 * 1024 * 1024;

pub(super) struct QuickPanel {
    pub(super) window: gtk::Window,
    title: gtk::Label,
    artist: gtk::Label,
    album: gtk::Label,
    cover: gtk::Picture,
    play: gtk::Button,
    previous: gtk::Button,
    next: gtk::Button,
    favorite: gtk::Button,
    mute: gtk::Button,
    volume: gtk::Scale,
    volume_label: gtk::Label,
    position_box: gtk::Box,
    progress: gtk::ProgressBar,
    elapsed: gtk::Label,
    duration: gtk::Label,
    media: RefCell<Option<TrayPanelMedia>>,
    position: Cell<Option<TrayPanelPosition>>,
    syncing_volume: Cell<bool>,
    cover_generation: Cell<u64>,
    cover_pending: Cell<bool>,
    attempted_cover: RefCell<Option<PathBuf>>,
}

fn icon_button(icon: &str, label: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    let label = tr(label);
    button.set_tooltip_text(Some(&label));
    button.update_property(&[gtk::accessible::Property::Label(&label)]);
    button.add_css_class("flat");
    button.add_css_class("circular");
    button
}

fn bind_action(button: &gtk::Button, shell: &Rc<Shell>, action: impl Fn(&Rc<Shell>) + 'static) {
    let shell = Rc::downgrade(shell);
    button.connect_clicked(move |_| {
        if let Some(shell) = shell.upgrade()
            && !shell.quitting.get()
        {
            action(&shell);
        }
    });
}

fn metadata_label(class: Option<&str>) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(27);
    if let Some(class) = class {
        label.add_css_class(class);
    }
    label
}

impl QuickPanel {
    pub(super) fn new(shell: &Rc<Shell>) -> Rc<Self> {
        // No application() or hidden main-window transient parent: this is a
        // modeless companion, not the app's activation target or a modal dialog.
        let window = gtk::Window::builder()
            .title(format!("FREEQUENCY · {}", tr("Quick panel")))
            .default_width(370)
            .resizable(false)
            .modal(false)
            .build();
        window.add_css_class("freequency-tray-panel");
        let header = gtk::HeaderBar::new();
        window.set_titlebar(Some(&header));

        let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
        root.set_margin_top(14);
        root.set_margin_bottom(16);
        root.set_margin_start(16);
        root.set_margin_end(16);
        let media_row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        media_row.set_hexpand(true);
        let cover_frame = gtk::Overlay::new();
        cover_frame.set_size_request(96, 96);
        cover_frame.set_halign(gtk::Align::Start);
        cover_frame.set_valign(gtk::Align::Center);
        cover_frame.set_overflow(gtk::Overflow::Hidden);
        cover_frame.add_css_class("freequency-tray-cover");
        let placeholder = gtk::Image::from_icon_name("rufin-audio-x-generic-symbolic");
        placeholder.set_pixel_size(36);
        cover_frame.set_child(Some(&placeholder));
        let cover = gtk::Picture::new();
        cover.set_can_shrink(true);
        cover.set_content_fit(gtk::ContentFit::Cover);
        cover.set_halign(gtk::Align::Fill);
        cover.set_valign(gtk::Align::Fill);
        cover_frame.add_overlay(&cover);
        cover_frame.set_measure_overlay(&cover, false);
        cover.set_visible(false);
        media_row.append(&cover_frame);

        let metadata = gtk::Box::new(gtk::Orientation::Vertical, 4);
        metadata.set_hexpand(true);
        metadata.set_valign(gtk::Align::Center);
        let title = metadata_label(Some("title-3"));
        let artist = metadata_label(None);
        let album = metadata_label(Some("dim-label"));
        metadata.append(&title);
        metadata.append(&artist);
        metadata.append(&album);
        media_row.append(&metadata);
        root.append(&media_row);

        let position_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let progress = gtk::ProgressBar::new();
        progress.set_hexpand(true);
        position_box.append(&progress);
        let times = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let elapsed = gtk::Label::new(None);
        elapsed.add_css_class("dim-label");
        let duration = gtk::Label::new(None);
        duration.add_css_class("dim-label");
        elapsed.set_hexpand(true);
        elapsed.set_xalign(0.0);
        duration.set_xalign(1.0);
        times.append(&elapsed);
        times.append(&duration);
        position_box.append(&times);
        root.append(&position_box);

        let transport = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        transport.set_halign(gtk::Align::Center);
        let previous = icon_button("rufin-media-skip-backward-symbolic", "Previous Track");
        let play = icon_button("rufin-media-playback-start-symbolic", "Play");
        play.remove_css_class("flat");
        play.add_css_class("player-play-button");
        play.set_size_request(48, 48);
        let next = icon_button("rufin-media-skip-forward-symbolic", "Next Track");
        let favorite = icon_button(crate::favorites::FAVORITE_ADD_ICON, "Add to Favorites");
        transport.append(&favorite);
        transport.append(&previous);
        transport.append(&play);
        transport.append(&next);
        let open = icon_button("rufin-external-link-symbolic", "Show Rufin");
        transport.append(&open);
        root.append(&transport);

        let volume_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let mute = icon_button("rufin-audio-volume-high-symbolic", "Mute");
        let volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
        volume.set_draw_value(false);
        volume.set_hexpand(true);
        volume.set_valign(gtk::Align::Center);
        volume.set_tooltip_text(Some(&tr("Volume")));
        volume.update_property(&[gtk::accessible::Property::Label(&tr("Volume"))]);
        volume.add_css_class("volume-slider");
        let volume_label = gtk::Label::new(None);
        volume_label.set_width_chars(4);
        volume_label.add_css_class("dim-label");
        volume_row.append(&mute);
        volume_row.append(&volume);
        volume_row.append(&volume_label);
        root.append(&volume_row);

        window.set_child(Some(&root));
        let panel = Rc::new(Self {
            window, title, artist, album, cover, play, previous, next, favorite,
            mute, volume, volume_label, position_box, progress, elapsed, duration,
            media: RefCell::new(None), position: Cell::new(None),
            syncing_volume: Cell::new(false), cover_generation: Cell::new(0),
            cover_pending: Cell::new(false), attempted_cover: RefCell::new(None),
        });

        bind_action(&panel.play, shell, |shell| shell.source_play_pause());
        bind_action(&panel.previous, shell, |shell| shell.source_step(false));
        bind_action(&panel.next, shell, |shell| shell.source_step(true));
        bind_action(&panel.favorite, shell, |shell| shell.toggle_tray_favorite());
        bind_action(&panel.mute, shell, |shell| {
            crate::shell::shell::actions::toggle_mute_shortcut(shell);
        });
        bind_action(&open, shell, |shell| shell.present_from_tray());
        let weak_shell = Rc::downgrade(shell);
        let weak_panel = Rc::downgrade(&panel);
        panel.volume.connect_value_changed(move |scale| {
            if let (Some(shell), Some(panel)) = (weak_shell.upgrade(), weak_panel.upgrade())
                && !shell.quitting.get()
                && !panel.syncing_volume.get()
                && scale.is_sensitive()
            {
                shell.player_ui.apply_user_volume(scale.value() / 100.0);
            }
        });

        let weak_shell = Rc::downgrade(shell);
        panel.window.connect_close_request(move |window| {
            if let Some(shell) = weak_shell.upgrade() {
                let mut current = shell.desktop.quick_panel.borrow_mut();
                if current.as_ref().is_some_and(|panel| &panel.window == window) {
                    *current = None;
                }
            }
            glib::Propagation::Proceed
        });
        let keys = gtk::EventControllerKey::new();
        let weak_window = panel.window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(window) = weak_window.upgrade() {
                    window.close();
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        panel.window.add_controller(keys);
        panel
    }

    pub(super) fn refresh(self: &Rc<Self>, shell: &Shell) {
        let private = shell.settings.current.borrow().private();
        let selected = shell.player_ui.selected_playback();
        let player = selected.as_deref();
        let media = TrayPanelMedia::from_view(player, private);
        let controls = TrayPlayback::from_view(player, private);
        let cover_changed = self.media.borrow().as_ref()
            .is_none_or(|previous| previous.artwork_binding != media.artwork_binding);
        if cover_changed {
            // The old cover must disappear synchronously, including when an
            // asynchronous old decode is still in flight as privacy changes.
            self.cover_generation.set(self.cover_generation.get().wrapping_add(1));
            *self.attempted_cover.borrow_mut() = None;
            self.cover.set_paintable(None::<&gdk::Texture>);
            self.cover.set_visible(false);
        }
        self.title.set_text(&media.title);
        self.artist.set_text(&media.artist);
        self.artist.set_visible(!media.artist.is_empty());
        self.album.set_text(&media.album);
        self.album.set_visible(!media.album.is_empty());
        *self.media.borrow_mut() = Some(media);
        let live = player.and_then(|player| player.transport.current.as_ref()).is_some_and(|media| media.live.is_some());
        self.play.set_icon_name(if controls.playing && controls.live { "rufin-media-playback-stop-symbolic" }
            else if controls.playing { "rufin-media-playback-pause-symbolic" }
            else { "rufin-media-playback-start-symbolic" });
        let play_label = tr(if controls.playing && controls.live { "Stop" } else if controls.playing { "Pause" } else { "Play" });
        self.play.set_tooltip_text(Some(&play_label));
        self.play.update_property(&[gtk::accessible::Property::Label(&play_label)]);
        let radio_step = !private && shell.player_ui.radio_step_allowed(
            player.and_then(|player| player.transport.current.as_ref()));
        self.previous.set_sensitive(player.is_some() && (!live || radio_step));
        self.next.set_sensitive(player.is_some() && (!live || radio_step));
        self.favorite.set_sensitive(controls.favorite.is_some());
        let favorite = controls.favorite == Some(true);
        self.favorite.set_icon_name(if favorite { crate::favorites::FAVORITE_REMOVE_ICON } else { crate::favorites::FAVORITE_ADD_ICON });
        let favorite_label = tr(if favorite { "Remove from Favorites" } else { "Add to Favorites" });
        self.favorite.set_tooltip_text(Some(&favorite_label));
        self.favorite.update_property(&[gtk::accessible::Property::Label(&favorite_label)]);
        self.mute.set_icon_name(if controls.muted { "rufin-audio-volume-muted-symbolic" } else { "rufin-audio-volume-high-symbolic" });
        let mute_label = tr(if controls.muted { "Unmute" } else { "Mute" });
        self.mute.set_tooltip_text(Some(&mute_label));
        self.mute.update_property(&[gtk::accessible::Property::Label(&mute_label)]);
        self.mute.set_sensitive(controls.volume_percent.is_some());
        let fixed = player.and_then(|player| player.transport.current.as_ref())
            .and_then(|media| media.stream.as_ref()).is_some_and(|stream| stream.fixed_volume);
        self.volume.set_sensitive(!fixed && controls.volume_percent.is_some());
        self.volume.set_tooltip_text(Some(&tr(if fixed { "Fixed level" } else { "Volume" })));
        self.syncing_volume.set(true);
        if let Some(percent) = controls.volume_percent {
            self.volume.set_value(f64::from(percent));
            self.volume_label.set_text(&format!("{percent}%"));
        } else {
            self.volume.set_value(0.0);
            self.volume_label.set_text("—");
        }
        self.syncing_volume.set(false);
        self.apply_position(TrayPanelPosition::from_view(player, private));
        drop(selected);
        self.refresh_cover(shell);
    }

    pub(super) fn refresh_position(&self, shell: &Shell) {
        if !crate::player::widget_can_render(&self.window) {
            return;
        }
        let private = shell.settings.current.borrow().private();
        self.apply_position(TrayPanelPosition::from_view(shell.player_ui.selected_playback().as_deref(), private));
    }

    fn apply_position(&self, position: TrayPanelPosition) {
        if self.position.replace(Some(position)) == Some(position) {
            return;
        }
        self.position_box.set_visible(position != TrayPanelPosition::Hidden);
        match position {
            TrayPanelPosition::Hidden => {
                self.elapsed.set_text("");
                self.duration.set_text("");
                self.progress.set_fraction(0.0);
            }
            TrayPanelPosition::Live => {
                self.elapsed.set_text("");
                self.duration.set_text(&tr("Live"));
                self.progress.set_fraction(1.0);
            }
            TrayPanelPosition::Timed { elapsed, duration } => {
                self.elapsed.set_text(&format_duration(elapsed));
                self.duration.set_text(&format_duration(duration));
                self.progress.set_fraction(f64::from(elapsed) / f64::from(duration));
            }
        }
    }

    pub(super) fn refresh_cover(self: &Rc<Self>, shell: &Shell) {
        if shell.settings.current.borrow().private() || self.cover_pending.get()
            || self.cover.paintable().is_some()
        {
            return;
        }
        // Cache only; no new provider lookup, animated artwork or media pipeline.
        let player = shell.player_ui.selected_playback();
        let Some(media) = player.as_deref().and_then(|player| player.transport.current.as_ref()) else { return };
        let binding_matches = self.media.borrow().as_ref().is_some_and(|shown| {
            shown.artwork_binding.is_some() && shown.artwork_binding == media.row.track.artwork_binding
        });
        if !binding_matches { return; }
        let Some(path) = shell.cached_cover(media, super::THUMB_COVER_SIZE) else { return };
        if self.attempted_cover.borrow().as_ref() == Some(&path) { return; }
        *self.attempted_cover.borrow_mut() = Some(path.clone());
        self.cover_pending.set(true);
        let generation = self.cover_generation.get();
        let result = shell.products.runtime.spawn_blocking(move || decode_cached_cover(path));
        let weak_panel = Rc::downgrade(self);
        // Use the Shell's weak reference from the panel's parent UI.
        let weak_shell = shell.player_ui.shell().map(|shell| Rc::downgrade(&shell));
        glib::spawn_future_local(async move {
            let result = result.await;
            let Some(panel) = weak_panel.upgrade() else { return };
            panel.cover_pending.set(false);
            let Some(shell) = weak_shell.and_then(|shell| shell.upgrade()) else { return };
            if shell.quitting.get() || shell.settings.current.borrow().private() { return; }
            if generation != panel.cover_generation.get() {
                panel.refresh_cover(&shell);
                return;
            }
            if let Ok(Some(image)) = result
                && let Some(texture) = texture(image)
            {
                panel.cover.set_paintable(Some(&texture));
                panel.cover.set_visible(true);
            }
        });
    }
}

fn decode_cached_cover(path: PathBuf) -> Option<RgbaImage> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > COVER_INPUT_LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(COVER_INPUT_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > COVER_INPUT_LIMIT {
        return None;
    }
    rufin_core::artwork::decode_cover(&bytes, COVER_EDGE).ok()
}

fn texture(image: RgbaImage) -> Option<gdk::Texture> {
    let width = i32::try_from(image.width()).ok()?;
    let height = i32::try_from(image.height()).ok()?;
    let stride = usize::try_from(image.row_stride()).ok()?;
    let bytes = glib::Bytes::from_owned(image);
    Some(gdk::MemoryTexture::new(width, height, gdk::MemoryFormat::R8g8b8a8, &bytes, stride).upcast())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn freequency_tray_panel_cache_decodes_only_bounded_local_artwork() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../resources/icons/hicolor/512x512/apps/local.freequency.player.png"
        ))).unwrap();
        file.flush().unwrap();
        let image = decode_cached_cover(file.path().to_path_buf()).unwrap();
        assert_eq!(image.width(), COVER_EDGE);
        assert_eq!(image.height(), COVER_EDGE);

        let mut invalid = tempfile::NamedTempFile::new().unwrap();
        invalid.write_all(b"not an image").unwrap();
        assert!(decode_cached_cover(invalid.path().to_path_buf()).is_none());

        let oversized = tempfile::NamedTempFile::new().unwrap();
        oversized.as_file().set_len(COVER_INPUT_LIMIT + 1).unwrap();
        assert!(decode_cached_cover(oversized.path().to_path_buf()).is_none());
    }
}
