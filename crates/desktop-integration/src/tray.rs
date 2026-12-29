#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TrayIntent {
    Present,
    #[cfg(target_os = "windows")]
    ToggleWindow,
    #[cfg(target_os = "windows")]
    PrimaryDown,
    #[cfg(target_os = "windows")]
    PrimaryUp,
    #[cfg(target_os = "windows")]
    PrimaryDouble,
    OpenSettings,
    #[cfg(target_os = "windows")]
    OpenQuickPanel,
    #[cfg(target_os = "windows")]
    IdentifyMusic,
    PlayPause,
    PreviousTrack,
    NextTrack,
    #[cfg(target_os = "windows")]
    ToggleFavorite,
    #[cfg(target_os = "windows")]
    SetRating(Option<u8>),
    #[cfg(target_os = "windows")]
    SelectAudioOutput(Option<String>),
    #[cfg(target_os = "windows")]
    RefreshAudioOutputs,
    #[cfg(target_os = "windows")]
    VolumeUp,
    #[cfg(target_os = "windows")]
    VolumeDown,
    #[cfg(target_os = "windows")]
    ToggleMute,
    TogglePrivateMode,
    ToggleOffline,
    Quit,
}

/// The tray's offline entry, by whether offline is on.
#[cfg_attr(
    not(any(
        all(unix, not(any(target_os = "android", target_vendor = "apple"))),
        target_os = "macos",
        target_os = "windows"
    )),
    allow(dead_code)
)]
fn offline_label(offline: bool) -> String {
    if offline {
        localization::tr("Go online")
    } else {
        localization::tr("Go offline")
    }
}

#[cfg(all(unix, not(any(target_os = "android", target_vendor = "apple"))))]
mod freedesktop {
    use ksni::blocking::TrayMethods;
    use localization::tr;
    use std::sync::OnceLock;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use tracing::warn;

    use app_identity::{APP_ID, DISPLAY_NAME};

    use super::TrayIntent;

    const TRAY_ICON_SIZES: [i32; 5] = [16, 22, 24, 32, 48];
    const APP_ICON_BYTES: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../resources/icons/hicolor/512x512/apps/local.freequency.player.png"
    ));

    pub struct Tray {
        handle: ksni::blocking::Handle<RufinTray>,
    }

    #[derive(Clone)]
    pub(crate) struct RufinTray {
        sender: Sender<TrayIntent>,
        show_label: String,
        play_pause_label: String,
        previous_label: String,
        next_label: String,
        enable_private_mode_label: String,
        disable_private_mode_label: String,
        settings_label: String,
        quit_label: String,
        private_mode: bool,
        offline: bool,
        symbolic: bool,
    }

    impl RufinTray {
        fn new(
            sender: Sender<TrayIntent>,
            private_mode: bool,
            offline: bool,
            symbolic: bool,
        ) -> Self {
            Self {
                sender,
                show_label: tr("Show Rufin"),
                play_pause_label: tr("Play/Pause"),
                previous_label: tr("Previous Track"),
                next_label: tr("Next Track"),
                enable_private_mode_label: tr("Enable private mode"),
                disable_private_mode_label: tr("Disable private mode"),
                settings_label: tr("Open settings"),
                quit_label: tr("Quit"),
                private_mode,
                offline,
                symbolic,
            }
        }

        fn send_command(&self, command: TrayIntent) {
            let _ = self.sender.send(command);
        }

        fn private_mode_label(&self) -> String {
            if self.private_mode {
                self.disable_private_mode_label.clone()
            } else {
                self.enable_private_mode_label.clone()
            }
        }
    }

    impl ksni::Tray for RufinTray {
        fn id(&self) -> String {
            APP_ID.to_string()
        }

        fn title(&self) -> String {
            DISPLAY_NAME.to_string()
        }

        // The panel tints the themed symbolic icon to match itself; a pixmap would win over it.
        fn icon_name(&self) -> String {
            if self.symbolic {
                format!("{APP_ID}-symbolic")
            } else if tray_icon_pixmaps().is_empty() {
                APP_ID.to_string()
            } else {
                String::new()
            }
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            if self.symbolic {
                Vec::new()
            } else {
                tray_icon_pixmaps().clone()
            }
        }

        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                icon_name: self.icon_name(),
                icon_pixmap: self.icon_pixmap(),
                title: self.title(),
                description: String::new(),
            }
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            self.send_command(TrayIntent::Present);
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::{MenuItem, StandardItem};

            vec![
                StandardItem {
                    label: self.show_label.clone(),
                    activate: Box::new(|tray: &mut RufinTray| {
                        tray.send_command(TrayIntent::Present)
                    }),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: self.play_pause_label.clone(),
                    activate: Box::new(|tray: &mut RufinTray| {
                        tray.send_command(TrayIntent::PlayPause)
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: self.previous_label.clone(),
                    activate: Box::new(|tray: &mut RufinTray| {
                        tray.send_command(TrayIntent::PreviousTrack)
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: self.next_label.clone(),
                    activate: Box::new(|tray: &mut RufinTray| {
                        tray.send_command(TrayIntent::NextTrack)
                    }),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: self.private_mode_label(),
                    activate: Box::new(|tray: &mut RufinTray| {
                        tray.send_command(TrayIntent::TogglePrivateMode)
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: super::offline_label(self.offline),
                    activate: Box::new(|tray: &mut RufinTray| {
                        tray.send_command(TrayIntent::ToggleOffline)
                    }),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: self.settings_label.clone(),
                    activate: Box::new(|tray: &mut RufinTray| {
                        tray.send_command(TrayIntent::OpenSettings)
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: self.quit_label.clone(),
                    activate: Box::new(|tray: &mut RufinTray| tray.send_command(TrayIntent::Quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    impl Tray {
        pub fn start(
            private_mode: bool,
            offline: bool,
            symbolic: bool,
        ) -> Result<(Self, Receiver<TrayIntent>), String> {
            let (sender, receiver) = channel();
            let tray = RufinTray::new(sender, private_mode, offline, symbolic);
            let handle = tray.disable_dbus_name(true).spawn().map_err(|error| {
                format!("failed to create status notifier tray item: {error:?}")
            })?;
            Ok((Self { handle }, receiver))
        }

        pub fn update(&self, private_mode: bool, offline: bool, symbolic: bool) {
            let _updated = self.handle.update(|tray| {
                tray.private_mode = private_mode;
                tray.offline = offline;
                tray.symbolic = symbolic;
            });
        }

        pub fn shutdown(self) {
            // KSNI queues shutdown before returning its completion awaiter.
            let _ = self.handle.shutdown();
        }
    }

    fn tray_icon_pixmaps() -> &'static Vec<ksni::Icon> {
        static ICONS: OnceLock<Vec<ksni::Icon>> = OnceLock::new();
        ICONS.get_or_init(build_tray_icon_pixmaps)
    }

    fn build_tray_icon_pixmaps() -> Vec<ksni::Icon> {
        let source = match artwork::decode_rgba(APP_ICON_BYTES, u32::MAX) {
            Ok(source) => source,
            Err(error) => {
                warn!(%error, "failed to load tray icon pixmap");
                return Vec::new();
            }
        };

        TRAY_ICON_SIZES
            .iter()
            .filter_map(|size| {
                source
                    .resized_exact(u32::try_from(*size).ok()?, u32::try_from(*size).ok()?)
                    .ok()
                    .and_then(|image| tray_icon_from_rgba(&image))
            })
            .collect()
    }

    fn tray_icon_from_rgba(image: &artwork::RgbaImage) -> Option<ksni::Icon> {
        let width = i32::try_from(image.width()).ok()?;
        let height = i32::try_from(image.height()).ok()?;
        let rowstride = usize::try_from(image.row_stride()).ok()?;
        let width_usize = usize::try_from(width).ok()?;
        let height_usize = usize::try_from(height).ok()?;
        let pixels = image.rgba();
        let mut data = Vec::with_capacity(width_usize * height_usize * 4);
        for y in 0..height_usize {
            let row = y.checked_mul(rowstride)?;
            for x in 0..width_usize {
                let offset = row.checked_add(x.checked_mul(4)?)?;
                let end = offset.checked_add(4)?;
                let pixel = pixels.get(offset..end)?;
                data.extend_from_slice(&[pixel[3], pixel[0], pixel[1], pixel[2]]);
            }
        }
        Some(ksni::Icon {
            width,
            height,
            data,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::{RufinTray, TRAY_ICON_SIZES, tray_icon_pixmaps};
        use crate::tray::TrayIntent;
        use ksni::Tray;
        use ksni::menu::MenuItem;
        use std::sync::mpsc::channel;

        #[test]
        fn tray_use_controls() {
            let (sender, _receiver) = channel();
            let tray = RufinTray::new(sender, false, false, false);
            let items = tray.menu();
            let labels = standard_items(&items)
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>();

            assert_eq!(
                labels,
                vec![
                    "Show Rufin",
                    "Play/Pause",
                    "Previous Track",
                    "Next Track",
                    "Enable private mode",
                    "Go offline",
                    "Open settings",
                    "Quit"
                ]
            );
            assert!(
                standard_items(&items)
                    .iter()
                    .all(|item| item.icon_name.is_empty() && item.shortcut.is_empty())
            );
        }

        #[test]
        fn tray_match_state() {
            let (sender, _receiver) = channel();
            let disabled = RufinTray::new(sender.clone(), false, false, false);
            let enabled = RufinTray::new(sender, true, false, false);

            assert!(standard_labels(&disabled.menu()).contains(&"Enable private mode"));
            assert!(standard_labels(&enabled.menu()).contains(&"Disable private mode"));
        }

        #[test]
        fn tray_playback_command() {
            let (sender, receiver) = channel();
            let mut tray = RufinTray::new(sender, false, false, false);
            let mut items = tray.menu();

            activate_standard_item(&mut items, &mut tray, "Play/Pause");
            activate_standard_item(&mut items, &mut tray, "Previous Track");
            activate_standard_item(&mut items, &mut tray, "Next Track");
            activate_standard_item(&mut items, &mut tray, "Enable private mode");
            activate_standard_item(&mut items, &mut tray, "Open settings");

            assert_eq!(receiver.recv().ok(), Some(TrayIntent::PlayPause));
            assert_eq!(receiver.recv().ok(), Some(TrayIntent::PreviousTrack));
            assert_eq!(receiver.recv().ok(), Some(TrayIntent::NextTrack));
            assert_eq!(receiver.recv().ok(), Some(TrayIntent::TogglePrivateMode));
            assert_eq!(receiver.recv().ok(), Some(TrayIntent::OpenSettings));
        }

        #[test]
        fn tray_icon_size() {
            let sizes = tray_icon_pixmaps()
                .iter()
                .map(|icon| (icon.width, icon.height))
                .collect::<Vec<_>>();

            assert_eq!(
                sizes,
                TRAY_ICON_SIZES
                    .iter()
                    .map(|size| (*size, *size))
                    .collect::<Vec<_>>()
            );
        }

        fn standard_items<T>(items: &[MenuItem<T>]) -> Vec<&ksni::menu::StandardItem<T>> {
            items
                .iter()
                .filter_map(|item| match item {
                    MenuItem::Standard(item) => Some(item),
                    _ => None,
                })
                .collect()
        }

        fn standard_labels<T>(items: &[MenuItem<T>]) -> Vec<&str> {
            standard_items(items)
                .iter()
                .map(|item| item.label.as_str())
                .collect()
        }

        fn activate_standard_item(
            items: &mut [MenuItem<RufinTray>],
            tray: &mut RufinTray,
            label: &str,
        ) {
            let item = items
                .iter_mut()
                .find_map(|item| match item {
                    MenuItem::Standard(item) if item.label == label => Some(item),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing tray item {label}"));
            (item.activate)(tray);
        }
    }
}

/// The Windows notification area's icon and the macOS menu bar's.
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod native {
    use parking_lot::Mutex;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Once, OnceLock};

    use app_identity::{APP_ID, DISPLAY_NAME};
    use localization::tr;
    use tray_icon::TrayIconEvent;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    #[cfg(target_os = "windows")]
    use tray_icon::menu::Submenu;
    #[cfg(target_os = "windows")]
    use crate::TrayPlayback;
    #[cfg(target_os = "windows")]
    use std::cell::{Cell, RefCell};
    #[cfg(target_os = "windows")]
    use tray_icon::{MouseButton, MouseButtonState};
    use tray_icon::{TrayIcon, TrayIconBuilder};

    use super::TrayIntent;

    #[cfg(target_os = "windows")]
    const APP_ICON_BYTES: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../resources/icons/hicolor/512x512/apps/local.freequency.player.png"
    ));
    const SYMBOLIC_ICON_SVG: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../resources/icons/hicolor/symbolic/apps/local.freequency.player-symbolic.svg"
    ));
    const SHOW_ID: &str = "rufin-tray-show";
    #[cfg(target_os = "windows")]
    const QUICK_PANEL_ID: &str = "rufin-tray-quick-panel";
    #[cfg(target_os = "windows")]
    const IDENTIFY_MUSIC_ID: &str = "rufin-tray-identify-music";
    const PLAY_PAUSE_ID: &str = "rufin-tray-play-pause";
    const PREVIOUS_ID: &str = "rufin-tray-previous";
    const NEXT_ID: &str = "rufin-tray-next";
    #[cfg(target_os = "windows")]
    const FAVORITE_ID: &str = "rufin-tray-favorite";
    #[cfg(target_os = "windows")]
    const VOLUME_UP_ID: &str = "rufin-tray-volume-up";
    #[cfg(target_os = "windows")]
    const VOLUME_DOWN_ID: &str = "rufin-tray-volume-down";
    #[cfg(target_os = "windows")]
    const MUTE_ID: &str = "rufin-tray-mute";
    #[cfg(target_os = "windows")]
    const RATING_PREFIX: &str = "rufin-tray-rating:";
    #[cfg(target_os = "windows")]
    const DEFAULT_OUTPUT_ID: &str = "rufin-tray-output-default";
    #[cfg(target_os = "windows")]
    const DEVICE_PREFIX: &str = "rufin-tray-device:";
    #[cfg(target_os = "windows")]
    const REFRESH_OUTPUTS_ID: &str = "rufin-tray-refresh-outputs";
    const PRIVATE_MODE_ID: &str = "rufin-tray-private-mode";
    const OFFLINE_ID: &str = "rufin-tray-offline";
    const SETTINGS_ID: &str = "rufin-tray-settings";
    const QUIT_ID: &str = "rufin-tray-quit";

    static INSTALL_EVENT_HANDLERS: Once = Once::new();
    static EVENT_SENDER: OnceLock<Mutex<Option<Sender<TrayIntent>>>> = OnceLock::new();

    #[cfg(target_os = "windows")]
    struct QuickTrayItems {
        summary: MenuItem,
        play_pause: MenuItem,
        favorite: MenuItem,
        rating: Submenu,
        rating_items: Vec<(Option<u8>, MenuItem)>,
        outputs: AudioOutputMenu,
        volume: Submenu,
        mute: MenuItem,
    }

    #[cfg(target_os = "windows")]
    impl QuickTrayItems {
        fn new(play_pause: MenuItem, private: bool) -> Result<Self, String> {
            let summary = MenuItem::new(tr("Nothing playing"), false, None);
            let favorite = MenuItem::with_id(FAVORITE_ID, tr("Favorite"), false, None);
            let rating = Submenu::new(tr("Rating"), false);
            let mut rating_items = Vec::new();
            for stars in 1..=5u8 {
                let value = stars * 2;
                let item = MenuItem::with_id(
                    format!("{RATING_PREFIX}{value}"),
                    format!("{}{}", "★".repeat(stars as usize), "☆".repeat((5 - stars) as usize)),
                    true,
                    None,
                );
                rating.append(&item).map_err(|error| error.to_string())?;
                rating_items.push((Some(value), item));
            }
            let clear = MenuItem::with_id(format!("{RATING_PREFIX}0"), tr("Clear rating"), true, None);
            rating.append(&clear).map_err(|error| error.to_string())?;
            rating_items.push((None, clear));
            let outputs = AudioOutputMenu::new()?;
            let volume = Submenu::new(tr("Volume"), false);
            let up = MenuItem::with_id(VOLUME_UP_ID, tr("Volume Up"), true, None);
            let down = MenuItem::with_id(VOLUME_DOWN_ID, tr("Volume Down"), true, None);
            let mute = MenuItem::with_id(MUTE_ID, tr("Mute"), true, None);
            volume.append_items(&[&up, &down, &mute])
                .map_err(|error| format!("failed to build the tray volume menu: {error}"))?;
            let items = Self { summary, play_pause, favorite, rating, rating_items, outputs, volume, mute };
            items.apply(&TrayPlayback::from_view(None, private));
            Ok(items)
        }

        fn apply(&self, view: &TrayPlayback) {
            // Muda treats ampersands as Windows menu mnemonics; metadata is
            // plain text, never an accelerator.
            self.summary.set_text(view.summary.replace('&', "&&"));
            self.play_pause.set_text(tr(if view.playing && view.live { "Stop" } else if view.playing { "Pause" } else { "Play" }));
            self.favorite.set_text(tr(match view.favorite {
                Some(true) => "Remove from Favorites",
                Some(false) => "Add to Favorites",
                None => "Favorite",
            }));
            self.favorite.set_enabled(view.favorite.is_some());
            self.rating.set_enabled(view.rating.is_some());
            self.rating.set_text(TrayPlayback::rating_label(view.rating.flatten()));
            for (value, item) in &self.rating_items {
                let label = match value {
                    Some(value) => {
                        let stars = usize::from(*value / 2);
                        format!("{}{}", "★".repeat(stars), "☆".repeat(5 - stars))
                    }
                    None => tr("Clear rating"),
                };
                item.set_text(if view.rating == Some(*value) { format!("✓ {label}") } else { label });
            }
            self.volume.set_text(match view.volume_percent {
                Some(percent) => format!("{}: {percent}%", tr("Volume")),
                None => tr("Volume"),
            });
            self.volume.set_enabled(view.volume_percent.is_some());
            self.mute.set_text(tr(if view.muted { "Unmute" } else { "Mute" }));
        }
    }

    // Actual device IDs are encoded in the event ID, never inferred from the
    // label or current list index. A delayed click cannot select a different
    // device after the available list has been reordered.
    #[cfg(target_os = "windows")]
    type OutputChoices = Vec<(Option<String>, String, bool)>;

    #[cfg(target_os = "windows")]
    struct AudioOutputMenu {
        menu: Submenu,
        items: RefCell<Vec<MenuItem>>,
        previous: RefCell<Option<(bool, Option<String>, OutputChoices)>>,
    }

    #[cfg(target_os = "windows")]
    impl AudioOutputMenu {
        fn new() -> Result<Self, String> {
            let menu = Submenu::new(tr("Audio output"), false);
            let refresh = MenuItem::with_id(REFRESH_OUTPUTS_ID, tr("Refresh devices"), true, None);
            menu.append(&refresh).map_err(|error| error.to_string())?;
            Ok(Self { menu, items: RefCell::new(Vec::new()), previous: RefCell::new(None) })
        }

        fn apply(&self, local: bool, selected: Option<String>, choices: OutputChoices) {
            let next = (local, selected, choices);
            if self.previous.borrow().as_ref() == Some(&next) {
                return;
            }
            // On a partial native-menu failure, never cache the old successful
            // state: the next event must be able to retry it.
            *self.previous.borrow_mut() = None;
            let (local, selected, choices) = &next;
            self.menu.set_enabled(*local);
            // Keep refresh present. Rebuild choices only for a changed snapshot.
            let mut items = self.items.borrow_mut();
            while let Some(item) = items.last() {
                if let Err(error) = self.menu.remove(item) {
                    tracing::warn!(%error, "could not refresh tray audio outputs");
                    self.menu.set_enabled(false);
                    return;
                }
                items.pop();
            }
            for (index, (id, title, available)) in choices.iter().enumerate() {
                let id_key = id.as_ref().map_or_else(
                    || DEFAULT_OUTPUT_ID.to_owned(),
                    |id| format!("{DEVICE_PREFIX}{id}"),
                );
                let title = crate::tray_playback::compact_text(title, 70).replace('&', "&&");
                let title = if id == selected { format!("✓ {title}") } else { title };
                let item = MenuItem::with_id(id_key, title, *local && *available, None);
                if let Err(error) = self.menu.insert(&item, index) {
                    tracing::warn!(%error, "could not add tray audio output");
                    self.menu.set_enabled(false);
                    return;
                }
                items.push(item);
            }
            *self.previous.borrow_mut() = Some(next);
        }
    }

    pub struct Tray {
        icon: TrayIcon,
        private_mode_item: MenuItem,
        offline_item: MenuItem,
        #[cfg(target_os = "windows")]
        quick: QuickTrayItems,
        #[cfg(target_os = "windows")]
        window_item: MenuItem,
        #[cfg(target_os = "windows")]
        window_open: Cell<Option<bool>>,
    }

    impl Tray {
        pub fn start(
            private_mode: bool,
            offline: bool,
            symbolic: bool,
        ) -> Result<(Self, Receiver<TrayIntent>), String> {
            install_event_handlers();
            let (sender, receiver) = channel();
            let menu = Menu::new();
            #[cfg(target_os = "macos")]
            let show = MenuItem::with_id(SHOW_ID, tr("Show Rufin"), true, None);
            #[cfg(target_os = "windows")]
            let show = MenuItem::with_id(SHOW_ID, tr("Restore window"), true, None);
            #[cfg(target_os = "windows")]
            let panel = MenuItem::with_id(QUICK_PANEL_ID, tr("Open quick panel"), true, None);
            #[cfg(target_os = "windows")]
            let identify = MenuItem::with_id(IDENTIFY_MUSIC_ID, tr("Identify music"), true, None);
            let play_pause = MenuItem::with_id(PLAY_PAUSE_ID, tr("Play/Pause"), true, None);
            #[cfg(target_os = "windows")]
            let quick = QuickTrayItems::new(play_pause.clone(), private_mode)?;
            let previous = MenuItem::with_id(PREVIOUS_ID, tr("Previous Track"), true, None);
            let next = MenuItem::with_id(NEXT_ID, tr("Next Track"), true, None);
            let private_mode_item = MenuItem::with_id(
                PRIVATE_MODE_ID,
                private_mode_label(private_mode),
                true,
                None,
            );
            let offline_item =
                MenuItem::with_id(OFFLINE_ID, super::offline_label(offline), true, None);
            let settings = MenuItem::with_id(SETTINGS_ID, tr("Open settings"), true, None);
            let quit = MenuItem::with_id(QUIT_ID, tr("Quit"), true, None);
            let separator_one = PredefinedMenuItem::separator();
            let separator_two = PredefinedMenuItem::separator();
            let separator_three = PredefinedMenuItem::separator();
            menu.append_items(&[
                &show,
                #[cfg(target_os = "windows")]
                &quick.summary,
                #[cfg(target_os = "windows")]
                &panel,
                #[cfg(target_os = "windows")]
                &identify,
                &separator_one,
                &play_pause,
                &previous,
                &next,
                #[cfg(target_os = "windows")]
                &quick.favorite,
                #[cfg(target_os = "windows")]
                &quick.rating,
                #[cfg(target_os = "windows")]
                &quick.volume,
                #[cfg(target_os = "windows")]
                &quick.outputs.menu,
                &separator_two,
                &private_mode_item,
                &offline_item,
                &separator_three,
                &settings,
                &quit,
            ])
            .map_err(|error| format!("failed to build the tray menu: {error}"))?;

            let builder = TrayIconBuilder::new()
                .with_id(APP_ID)
                .with_tooltip(DISPLAY_NAME)
                .with_menu(Box::new(menu))
                .with_icon(build_tray_icon(symbolic)?);
            // A menu bar item opens its menu on a click; the notification area's shows Rufin.
            #[cfg(target_os = "macos")]
            let builder = builder
                .with_icon_as_template(true)
                .with_menu_on_left_click(true);
            #[cfg(target_os = "windows")]
            let builder = builder.with_menu_on_left_click(false);
            let icon = builder
                .build()
                .map_err(|error| format!("failed to create the system tray icon: {error}"))?;
            set_event_sender(Some(sender));
            Ok((
                Self {
                    icon,
                    private_mode_item,
                    offline_item,
                    #[cfg(target_os = "windows")]
                    quick,
                    #[cfg(target_os = "windows")]
                    window_item: show,
                    #[cfg(target_os = "windows")]
                    window_open: Cell::new(None),
                },
                receiver,
            ))
        }

        pub fn update(&self, private_mode: bool, offline: bool, symbolic: bool) {
            self.private_mode_item
                .set_text(private_mode_label(private_mode));
            self.offline_item.set_text(super::offline_label(offline));
            match build_tray_icon(symbolic) {
                Ok(icon) => {
                    #[cfg(target_os = "macos")]
                    let _ = self.icon.set_icon_with_as_template(Some(icon), true);
                    #[cfg(target_os = "windows")]
                    let _ = self.icon.set_icon(Some(icon));
                }
                Err(error) => tracing::warn!(%error),
            }
        }

        #[cfg(target_os = "windows")]
        pub fn update_window(&self, open: bool) {
            if self.window_open.replace(Some(open)) != Some(open) {
                self.window_item.set_text(if open {
                    tr("Minimize to tray")
                } else {
                    tr("Restore window")
                });
            }
        }

        #[cfg(target_os = "windows")]
        #[allow(unsafe_code)]
        pub fn double_click_interval() -> std::time::Duration {
            // SAFETY: the Win32 call only reads the user's mouse setting.
            let millis = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
            std::time::Duration::from_millis(u64::from(millis))
        }

        /// Called only when the bounded playback presentation changes.
        #[cfg(target_os = "windows")]
        pub fn update_playback(&self, view: &TrayPlayback) {
            self.quick.apply(view);
        }

        #[cfg(target_os = "windows")]
        pub fn update_audio_outputs(
            &self,
            local: bool,
            selected: Option<String>,
            choices: Vec<(Option<String>, String, bool)>,
        ) {
            self.quick.outputs.apply(local, selected, choices);
        }

        pub fn shutdown(self) {
            let _ = self.icon.set_visible(false);
            set_event_sender(None);
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            set_event_sender(None);
        }
    }

    fn private_mode_label(private_mode: bool) -> String {
        if private_mode {
            tr("Disable private mode")
        } else {
            tr("Enable private mode")
        }
    }

    fn install_event_handlers() {
        INSTALL_EVENT_HANDLERS.call_once(|| {
            MenuEvent::set_event_handler(Some(|event: MenuEvent| {
                if let Some(intent) = menu_intent(event.id.as_ref()) {
                    send_event(intent);
                }
            }));
            #[cfg(target_os = "macos")]
            TrayIconEvent::set_event_handler(Some(|_: TrayIconEvent| {
                // The menu answers clicks; the events would otherwise pile up unread.
            }));
            #[cfg(target_os = "windows")]
            TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| {
                match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Down,
                        ..
                    } => send_event(TrayIntent::PrimaryDown),
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => send_event(TrayIntent::PrimaryUp),
                    TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
                        send_event(TrayIntent::PrimaryDouble);
                    }
                    _ => {}
                }
            }));
        });
    }

    fn event_sender() -> &'static Mutex<Option<Sender<TrayIntent>>> {
        EVENT_SENDER.get_or_init(|| Mutex::new(None))
    }

    fn set_event_sender(sender: Option<Sender<TrayIntent>>) {
        *event_sender().lock() = sender;
    }

    fn send_event(intent: TrayIntent) {
        if let Some(sender) = event_sender().lock().as_ref() {
            let _ = sender.send(intent);
        }
    }

    fn menu_intent(id: &str) -> Option<TrayIntent> {
        #[cfg(target_os = "windows")]
        {
            if let Some(value) = id.strip_prefix(RATING_PREFIX) {
                return match value.parse::<u8>().ok()? {
                    0 => Some(TrayIntent::SetRating(None)),
                    value @ (2 | 4 | 6 | 8 | 10) => Some(TrayIntent::SetRating(Some(value))),
                    _ => None,
                };
            }
            if let Some(device) = id.strip_prefix(DEVICE_PREFIX) {
                return (!device.is_empty()).then(|| TrayIntent::SelectAudioOutput(Some(device.to_owned())));
            }
        }
        Some(match id {
            #[cfg(target_os = "windows")]
            SHOW_ID => TrayIntent::ToggleWindow,
            #[cfg(target_os = "macos")]
            SHOW_ID => TrayIntent::Present,
            #[cfg(target_os = "windows")]
            QUICK_PANEL_ID => TrayIntent::OpenQuickPanel,
            #[cfg(target_os = "windows")]
            IDENTIFY_MUSIC_ID => TrayIntent::IdentifyMusic,
            PLAY_PAUSE_ID => TrayIntent::PlayPause,
            PREVIOUS_ID => TrayIntent::PreviousTrack,
            NEXT_ID => TrayIntent::NextTrack,
            #[cfg(target_os = "windows")]
            FAVORITE_ID => TrayIntent::ToggleFavorite,
            #[cfg(target_os = "windows")]
            VOLUME_UP_ID => TrayIntent::VolumeUp,
            #[cfg(target_os = "windows")]
            VOLUME_DOWN_ID => TrayIntent::VolumeDown,
            #[cfg(target_os = "windows")]
            MUTE_ID => TrayIntent::ToggleMute,
            #[cfg(target_os = "windows")]
            DEFAULT_OUTPUT_ID => TrayIntent::SelectAudioOutput(None),
            #[cfg(target_os = "windows")]
            REFRESH_OUTPUTS_ID => TrayIntent::RefreshAudioOutputs,
            PRIVATE_MODE_ID => TrayIntent::TogglePrivateMode,
            OFFLINE_ID => TrayIntent::ToggleOffline,
            SETTINGS_ID => TrayIntent::OpenSettings,
            QUIT_ID => TrayIntent::Quit,
            _ => return None,
        })
    }

    /// The menu bar draws its items as templates, in its own color, so there it is always the
    /// symbolic glyph.
    #[cfg(target_os = "macos")]
    fn build_tray_icon(_symbolic: bool) -> Result<tray_icon::Icon, String> {
        let rgba = crate::render_symbolic(SYMBOLIC_ICON_SVG, "#000000", 36)?;
        tray_icon::Icon::from_rgba(rgba, 36, 36)
            .map_err(|error| format!("failed to create the menu bar icon: {error}"))
    }

    #[cfg(target_os = "windows")]
    fn build_tray_icon(symbolic: bool) -> Result<tray_icon::Icon, String> {
        if symbolic {
            return build_symbolic_tray_icon();
        }
        let source = artwork::decode_rgba(APP_ICON_BYTES, u32::MAX)
            .map_err(|error| format!("failed to decode the tray icon: {error}"))?;
        let image = source
            .resized_exact(32, 32)
            .map_err(|error| format!("failed to resize the tray icon: {error}"))?;
        let row_stride = usize::try_from(image.row_stride())
            .map_err(|error| format!("invalid tray icon row stride: {error}"))?;
        let row_bytes = usize::try_from(image.width())
            .ok()
            .and_then(|width| width.checked_mul(4))
            .ok_or_else(|| "invalid tray icon width".to_string())?;
        let mut rgba = Vec::with_capacity(row_bytes * usize::try_from(image.height()).unwrap_or(0));
        for row in image.rgba().chunks(row_stride) {
            rgba.extend_from_slice(
                row.get(..row_bytes)
                    .ok_or_else(|| "invalid tray icon pixel rows".to_string())?,
            );
        }
        tray_icon::Icon::from_rgba(rgba, image.width(), image.height())
            .map_err(|error| format!("failed to create the tray icon: {error}"))
    }

    /// Windows draws tray icons as given, so the glyph takes the taskbar's contrast color.
    #[cfg(target_os = "windows")]
    fn build_symbolic_tray_icon() -> Result<tray_icon::Icon, String> {
        let color = if crate::light_taskbar() {
            "#000000"
        } else {
            "#ffffff"
        };
        let rgba = crate::render_symbolic(SYMBOLIC_ICON_SVG, color, 32)?;
        tray_icon::Icon::from_rgba(rgba, 32, 32)
            .map_err(|error| format!("failed to create the symbolic tray icon: {error}"))
    }

    #[cfg(test)]
    mod tests {
        use super::{menu_intent, private_mode_label};
        use crate::tray::TrayIntent;

        #[test]
        fn native_tray_menu_maps_every_command() {
            #[cfg(target_os = "macos")]
            assert_eq!(menu_intent("rufin-tray-show"), Some(TrayIntent::Present));
            #[cfg(target_os = "windows")]
            assert_eq!(menu_intent("rufin-tray-show"), Some(TrayIntent::ToggleWindow));
            assert_eq!(
                menu_intent("rufin-tray-play-pause"),
                Some(TrayIntent::PlayPause)
            );
            assert_eq!(
                menu_intent("rufin-tray-previous"),
                Some(TrayIntent::PreviousTrack)
            );
            assert_eq!(menu_intent("rufin-tray-next"), Some(TrayIntent::NextTrack));
            assert_eq!(
                menu_intent("rufin-tray-private-mode"),
                Some(TrayIntent::TogglePrivateMode)
            );
            assert_eq!(menu_intent("rufin-tray-settings"), Some(TrayIntent::OpenSettings));
            assert_eq!(menu_intent("rufin-tray-offline"), Some(TrayIntent::ToggleOffline));
            assert_eq!(menu_intent("rufin-tray-quit"), Some(TrayIntent::Quit));
            #[cfg(target_os = "windows")]
            {
                assert_eq!(menu_intent("rufin-tray-quick-panel"), Some(TrayIntent::OpenQuickPanel));
                assert_eq!(menu_intent("rufin-tray-identify-music"), Some(TrayIntent::IdentifyMusic));
                assert_eq!(menu_intent("rufin-tray-favorite"), Some(TrayIntent::ToggleFavorite));
                assert_eq!(menu_intent("rufin-tray-volume-up"), Some(TrayIntent::VolumeUp));
                assert_eq!(menu_intent("rufin-tray-volume-down"), Some(TrayIntent::VolumeDown));
                assert_eq!(menu_intent("rufin-tray-mute"), Some(TrayIntent::ToggleMute));
                assert_eq!(menu_intent("rufin-tray-rating:6"), Some(TrayIntent::SetRating(Some(6))));
                assert_eq!(menu_intent("rufin-tray-rating:0"), Some(TrayIntent::SetRating(None)));
                assert_eq!(menu_intent("rufin-tray-rating:11"), None);
                assert_eq!(menu_intent("rufin-tray-rating:3"), None);
                assert_eq!(menu_intent("rufin-tray-output-default"), Some(TrayIntent::SelectAudioOutput(None)));
                assert_eq!(menu_intent("rufin-tray-device:gst-device:abc"), Some(TrayIntent::SelectAudioOutput(Some("gst-device:abc".into()))));
                assert_eq!(menu_intent("rufin-tray-device:"), None);
                assert_eq!(menu_intent("rufin-tray-refresh-outputs"), Some(TrayIntent::RefreshAudioOutputs));
            }
            assert_eq!(menu_intent("another-app"), None);
        }

        #[test]
        fn native_tray_private_mode_label_follows_state() {
            assert_eq!(private_mode_label(false), "Enable private mode");
            assert_eq!(private_mode_label(true), "Disable private mode");
        }
    }
}

#[cfg(not(any(
    target_os = "windows",
    target_os = "macos",
    all(unix, not(any(target_os = "android", target_vendor = "apple")))
)))]
mod unsupported {
    use std::sync::mpsc::Receiver;

    use super::TrayIntent;

    pub struct Tray;

    impl Tray {
        pub fn start(
            _private_mode: bool,
            _offline: bool,
            _symbolic: bool,
        ) -> Result<(Self, Receiver<TrayIntent>), String> {
            Err("system tray integration is unavailable on this platform".to_string())
        }

        pub fn update(&self, _private_mode: bool, _offline: bool, _symbolic: bool) {}

        pub fn shutdown(self) {}
    }
}

#[cfg(all(unix, not(any(target_os = "android", target_vendor = "apple"))))]
pub use freedesktop::Tray;
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub use native::Tray;
#[cfg(not(any(
    target_os = "windows",
    target_os = "macos",
    all(unix, not(any(target_os = "android", target_vendor = "apple")))
)))]
pub use unsupported::Tray;
